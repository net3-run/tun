use aok::{OK, Void};
use itun_trait::TunError;
use itun_win::Error;
use log::info;

#[ctor::ctor(unsafe)]
fn _log_init() {
  log_init::init();
}

#[test]
fn win32_status_maps_to_contract() -> Void {
  info!("checking wintun error mapping");
  let denied = TunError::from(Error::Win32 {
    call: "SetIpInterfaceEntry",
    code: 5,
  });
  assert!(matches!(denied, TunError::PermissionDenied));

  let missing = TunError::from(Error::Win32 {
    call: "DeleteUnicastIpAddressEntry",
    code: 1168,
  });
  assert!(matches!(missing, TunError::NotFound));

  let duplicate = TunError::from(Error::Win32 {
    call: "CreateIpForwardEntry2",
    code: 5010,
  });
  assert!(matches!(duplicate, TunError::AlreadyExists));

  // A missing symbol has no Win32 status, so it cannot borrow a device error.
  let unsupported = TunError::from(Error::Symbol {
    name: "WintunNotExported",
  });
  assert!(matches!(unsupported, TunError::NotSupported));

  // A load failure carries its own status and goes through the same mapping.
  let load_denied = TunError::from(Error::LibLoad { code: 5 });
  assert!(matches!(load_denied, TunError::PermissionDenied));

  let closed = TunError::from(Error::Closed);
  assert!(matches!(closed, TunError::Closed));
  OK
}

#[cfg(target_os = "windows")]
#[test]
fn open_rejects_invalid_config_before_touching_wintun() {
  use itun_trait::TunCfg;

  let cfg = TunCfg::new().with_mtu(1);
  assert!(matches!(
    itun_win::open(&cfg),
    Err(Error::Tun(TunError::InvalidMtu(1)))
  ));
}

#[cfg(target_os = "windows")]
mod real {
  use std::{
    env, io,
    net::{Ipv6Addr, SocketAddr, UdpSocket},
    path::PathBuf,
    process, thread,
    time::{Duration, Instant},
  };

  use aok::{OK, Void};
  use hio::Runtime;
  use itun_pkt::{IPV6_HDR_LEN, Ipv6View, PROTO_UDP, PktBatch, PktPool, fill_l4_csum};
  use itun_trait::{
    Ipv6Cidr, Ipv6Route, PktMeta, TunBatch, TunCfg, TunCtl, TunError, TunPkt, TunQueue,
  };
  use itun_win::Error as ItunWinError;
  use log::info;

  /// Resolves `wintun.dll` from the crate's override or the standard Tailscale
  /// path.
  fn wintun_dll_path() -> PathBuf {
    env::var_os(itun_win::DLL_ENV)
      .filter(|val| !val.is_empty())
      .map(PathBuf::from)
      .unwrap_or_else(|| PathBuf::from(r"C:\Program Files\Tailscale\wintun.dll"))
  }

  /// Opens a real Wintun adapter with the given name prefix and MTU.
  fn open_real(
    tag: &str,
    mtu: u32,
  ) -> itun_win::Result<(itun_win::WinTunCtl, itun_win::WinTunQueue)> {
    let dll = wintun_dll_path();
    let cfg = TunCfg::new()
      .with_name(&format!("itun_{tag}_{}", process::id() % 100_000))
      .with_mtu(mtu);
    let (ctl, mut queue_li) = if dll.exists() {
      itun_win::open_with_dll(&cfg, &dll)?
    } else {
      itun_win::open(&cfg)?
    };
    let queue = queue_li
      .pop()
      .ok_or(ItunWinError::Tun(TunError::NotFound))?;
    Ok((ctl, queue))
  }

  /// Binds a UDP socket on a newly assigned interface address, retrying briefly.
  fn bind_retry(addr: Ipv6Addr) -> io::Result<UdpSocket> {
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
      match UdpSocket::bind((addr, 0)) {
        Ok(sock) => return Ok(sock),
        Err(_) if Instant::now() < deadline => thread::sleep(Duration::from_millis(20)),
        Err(err) => return Err(err),
      }
    }
  }

  #[test]
  #[ignore = "requires admin and wintun.dll"]
  fn real_adapter_ipv6_control_plane() -> Void {
    let (mut ctl, _queue) = open_real("ctl", 1400)?;

    let a1: Ipv6Cidr = "fd00:91::1/64".parse()?;
    let route = Ipv6Route::new("fd00:92::/64".parse()?, Some(a1.addr()), 100);
    ctl.add_addr(a1)?;
    assert!(ctl.addr_li().contains(&a1));
    ctl.add_route(route)?;
    assert!(ctl.route_li().contains(&route));
    // A reopened adapter keeps the route, so a repeated claim is a no-op that
    // must not fail the sync; the requested metric is written back with
    // `SetIpForwardEntry2`, and the cache keeps the requested shape.
    ctl.add_route(route)?;
    assert_eq!(ctl.route_li().len(), 1);
    // A later claim with another metric is written back through
    // `SetIpForwardEntry2` instead of being ignored.
    let tuned = Ipv6Route::new(route.dst, route.pref_src, 200);
    ctl.add_route(tuned)?;
    assert!(ctl.route_li().contains(&tuned));
    // A spelling with host bits names the same managed row.
    let spelled = Ipv6Route::new("fd00:92::42/64".parse()?, None, 200);
    ctl.del_route(spelled)?;
    assert!(!ctl.route_li().contains(&tuned));
    // A repeated delete reaches the same end state and reports success, like
    // the other backends.
    ctl.del_route(tuned)?;
    ctl.del_addr(a1)?;
    assert!(!ctl.addr_li().contains(&a1));
    // One prefix per address: a second add rewrites the live row, and a
    // repeated delete converges instead of reporting the missing entry.
    ctl.add_addr(a1)?;
    let narrow: Ipv6Cidr = "fd00:91::1/48".parse()?;
    ctl.add_addr(narrow)?;
    assert!(ctl.addr_li().contains(&narrow));
    assert!(!ctl.addr_li().contains(&a1));
    ctl.del_addr(narrow)?;
    ctl.del_addr(narrow)?;
    assert!(!ctl.addr_li().contains(&narrow));

    // Adding an address makes the kernel install its on-link route. A claim for
    // that prefix succeeds (the destination is already routed) but the system
    // row never enters the snapshot, so a later reconcile does not remove it.
    let local: Ipv6Cidr = "fd00:94::1/64".parse()?;
    ctl.add_addr(local)?;
    let on_link = Ipv6Route::new(local.network(), None, 0);
    ctl.add_route(on_link)?;
    assert!(!ctl.route_li().iter().any(|have| have.dst == on_link.dst));
    ctl.del_addr(local)?;
    info!("windows real adapter control plane ok");
    OK
  }

  #[test]
  #[ignore = "requires admin and wintun.dll"]
  fn real_adapter_ipv6_udp_round_trip() -> Void {
    let (mut ctl, mut queue) = open_real("udp", 1500)?;
    let local: Ipv6Addr = "fd00:93::1".parse()?;
    let peer: Ipv6Addr = "fd00:93::2".parse()?;
    ctl.add_addr(Ipv6Cidr::new(local, 64)?)?;

    let sock = bind_retry(local)?;
    sock.set_read_timeout(Some(Duration::from_secs(3)))?;
    let local_port = sock.local_addr()?.port();
    let peer_port: u16 = 4000;
    sock.send_to(b"hello wintun", (peer, peer_port))?;

    let rt = Runtime::new()?;
    let pool = PktPool::new();
    let mut rx = PktBatch::new(pool.clone());
    let mut tx = PktBatch::new(pool);

    rt.block_on(async {
      let deadline = Instant::now() + Duration::from_secs(5);
      while Instant::now() < deadline {
        rx.clear();
        let got = queue.recv_batch(&mut rx).await?;
        if got == 0 {
          continue;
        }
        while let Some(mut pkt) = rx.pop() {
          let Some(view) = Ipv6View::parse(pkt.payload()) else {
            continue;
          };
          if view.src() != local.octets()
            || view.dst() != peer.octets()
            || view.next_hdr() != PROTO_UDP
            || view.src_port() != Some(local_port)
            || view.dst_port() != Some(peer_port)
          {
            continue;
          }
          assert_eq!(pkt.meta().flow_hash, view.flow_hash());
          assert_eq!(
            &view.as_bytes()[IPV6_HDR_LEN + 8..],
            b"hello wintun".as_slice()
          );

          let raw = pkt.payload_mut();
          let mut src = [0_u8; 16];
          src.copy_from_slice(&raw[8..24]);
          let mut dst = [0_u8; 16];
          dst.copy_from_slice(&raw[24..40]);
          raw[8..24].copy_from_slice(&dst);
          raw[24..40].copy_from_slice(&src);
          let mut src_port = [0_u8; 2];
          src_port.copy_from_slice(&raw[40..42]);
          let mut dst_port = [0_u8; 2];
          dst_port.copy_from_slice(&raw[42..44]);
          raw[40..42].copy_from_slice(&dst_port);
          raw[42..44].copy_from_slice(&src_port);
          assert!(fill_l4_csum(raw));
          pkt.set_meta(PktMeta::default());
          tx.push(pkt);
          let sent = queue.send_batch(&mut tx).await?;
          assert_eq!(sent, 1);
          assert!(tx.is_empty());
          return Ok::<(), ItunWinError>(());
        }
      }
      Err(ItunWinError::Tun(TunError::Io(io::Error::from(
        io::ErrorKind::TimedOut,
      ))))
    })?;

    let mut buf = [0_u8; 2048];
    let (n, from) = sock.recv_from(&mut buf)?;
    assert_eq!(&buf[..n], b"hello wintun");
    assert_eq!(from, SocketAddr::new(peer.into(), peer_port));
    info!("windows real adapter IPv6 UDP round trip ok");
    OK
  }
}
