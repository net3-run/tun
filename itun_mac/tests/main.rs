use std::net::Ipv6Addr;

use aok::{OK, Void};
use itun_mac::{
  CTLIOCGINFO, Error, MSG_HDR_X_LAYOUT, MSG_HDR_X_SIZE, RT_MSG_HDR_LEN, RouteOp, SOCKADDR_DL_LEN,
  SOCKADDR_IN6_LEN, UTUN_AF_INET6, UTUN_HDR_LEN, encode_route, pad_addr, utun_hdr_af,
  utun_hdr_encode, utun_unit,
};
use itun_trait::{Ipv6Cidr, Ipv6Route};
use log::info;

#[ctor::ctor(unsafe)]
fn _log_init() {
  log_init::init();
}

/// Reads a native-order `i32` field of one encoded route message.
fn read_i32(buf: &[u8], at: usize) -> i32 {
  i32::from_ne_bytes([buf[at], buf[at + 1], buf[at + 2], buf[at + 3]])
}

/// Reads the address of one encoded `sockaddr_in6`.
fn read_in6(buf: &[u8], at: usize) -> [u8; 16] {
  let mut addr = [0u8; 16];
  addr.copy_from_slice(&buf[at + 8..at + 24]);
  addr
}

#[test]
fn utun_header_roundtrip() -> Void {
  info!("> utun header roundtrip");
  let hdr = utun_hdr_encode(UTUN_AF_INET6);
  assert_eq!(hdr, [0, 0, 0, 30]);
  assert_eq!(UTUN_HDR_LEN, hdr.len());
  assert_eq!(utun_hdr_af(&hdr), UTUN_AF_INET6);
  OK
}

#[test]
fn utun_unit_selection() -> Void {
  assert_eq!(utun_unit("")?, 0);
  assert_eq!(utun_unit("utun")?, 0);
  assert_eq!(utun_unit("utun0")?, 1);
  assert_eq!(utun_unit("utun7")?, 8);
  assert!(utun_unit("eth0").is_err());
  assert!(utun_unit("utunx").is_err());
  // The kernel numbers units from one, so the last u32 name would overflow.
  assert!(utun_unit("utun4294967295").is_err());
  OK
}

#[test]
fn control_info_request() -> Void {
  // `_IOWR('N', 3, struct ctl_info)` with a 100-byte request structure.
  assert_eq!(CTLIOCGINFO, 0xC064_4E03);
  OK
}

#[test]
fn msghdr_x_layout() -> Void {
  // A `msghdr` is 48 bytes on 64-bit Darwin; `datalen` follows it.
  assert_eq!(MSG_HDR_X_SIZE, 56);
  assert_eq!(MSG_HDR_X_LAYOUT, [0, 8, 16, 24, 32, 40, 44, 48]);
  OK
}

#[test]
fn route_message_encoding() -> Void {
  let dst: Ipv6Cidr = "2001:db8:1::/64".parse()?;
  let route = Ipv6Route::new(dst, None, 0);

  let mut buf = [0u8; 256];
  let Some(len) = encode_route(&mut buf, RouteOp::Add, &route, 12, "utun12", 100, 7) else {
    return aok::err!("route buffer is too small");
  };
  let node = pad_addr(SOCKADDR_IN6_LEN);
  let link = pad_addr(SOCKADDR_DL_LEN);
  let mask_byte = usize::from(dst.prefix().div_ceil(8));
  let mask_advance = pad_addr(8 + mask_byte);
  assert_eq!(len, RT_MSG_HDR_LEN + node + link + mask_advance);
  assert_eq!(buf[2], 5);
  assert_eq!(buf[3], 1);
  // RTA_DST | RTA_GATEWAY | RTA_NETMASK: the gateway is the interface itself,
  // so no RTA_IFA slot and no RTF_GATEWAY flag.
  assert_eq!(read_i32(&buf, 12), 0x7);
  // RTF_UP | RTF_STATIC.
  assert_eq!(read_i32(&buf, 8), 0x801);
  // `route(8)` leaves the interface index at zero; the gateway names it.
  assert_eq!(read_i32(&buf, 4) & 0xffff, 0);

  let mut at = RT_MSG_HDR_LEN;
  assert_eq!(buf[at], SOCKADDR_IN6_LEN as u8);
  assert_eq!(buf[at + 1], 30);
  assert_eq!(read_in6(&buf, at), dst.net_u128().to_be_bytes());
  at += node;

  // The gateway is the interface itself, in `-interface` style.
  assert_eq!(buf[at], SOCKADDR_DL_LEN as u8);
  assert_eq!(buf[at + 1], 18);
  assert_eq!(u16::from_ne_bytes([buf[at + 2], buf[at + 3]]), 12);
  assert_eq!(buf[at + 5], 6);
  assert_eq!(&buf[at + 8..at + 14], b"utun12");
  at += link;

  // The netmask is a tiny sockaddr carrying just the mask bytes.
  assert_eq!(buf[at], (8 + mask_byte) as u8);
  assert_eq!(buf[at + 1], 30);
  let mask = dst.mask_u128().to_be_bytes();
  assert_eq!(&buf[at + 8..at + 8 + mask_byte], &mask[..mask_byte]);

  // A delete message differs only in its type byte.
  let Some(del_len) = encode_route(&mut buf, RouteOp::Del, &route, 12, "utun12", 100, 8) else {
    return aok::err!("route buffer is too small");
  };
  assert_eq!(del_len, len);
  assert_eq!(buf[3], 2);
  OK
}

#[test]
fn route_message_pref_src_uses_the_ifa_slot() -> Void {
  let dst: Ipv6Cidr = "2001:db8:2::/48".parse()?;
  let src: Ipv6Addr = "2001:db8:2::1".parse()?;
  let route = Ipv6Route::new(dst, Some(src), 5);

  let mut buf = [0u8; 256];
  let Some(len) = encode_route(&mut buf, RouteOp::Add, &route, 3, "utun3", 1, 0) else {
    return aok::err!("route buffer is too small");
  };
  let node = pad_addr(SOCKADDR_IN6_LEN);
  let link = pad_addr(SOCKADDR_DL_LEN);
  let mask_byte = usize::from(dst.prefix().div_ceil(8));
  let mask_advance = pad_addr(8 + mask_byte);
  assert_eq!(len, RT_MSG_HDR_LEN + node + link + mask_advance + node);
  // RTA_DST | RTA_GATEWAY | RTA_NETMASK | RTA_IFA.
  assert_eq!(read_i32(&buf, 12), 0x27);
  // RTF_UP | RTF_STATIC: the preferred source is not a gateway.
  assert_eq!(read_i32(&buf, 8), 0x801);

  assert_eq!(read_in6(&buf, RT_MSG_HDR_LEN), dst.net_u128().to_be_bytes());
  let ifa = RT_MSG_HDR_LEN + node + link + mask_advance;
  assert_eq!(buf[ifa], SOCKADDR_IN6_LEN as u8);
  assert_eq!(read_in6(&buf, ifa), src.octets());

  // A buffer one byte short is rejected instead of truncated.
  let mut small = [0u8; 32];
  assert!(encode_route(&mut small, RouteOp::Add, &route, 3, "utun3", 1, 0).is_none());
  OK
}

#[test]
fn route_message_covers_every_mask_width() -> Void {
  // `/0` and `/1` land in the tiny-sockaddr path, `/128` fills the address
  // field exactly; the padded advance must follow each real length.
  for (prefix, mask_byte) in [(0u8, 0usize), (1, 1), (57, 8), (64, 8), (65, 9), (128, 16)] {
    let dst = Ipv6Cidr::new("2001:db8:9::".parse()?, prefix)?;
    let route = Ipv6Route::new(dst, None, 0);
    let mut buf = [0u8; 256];
    let Some(len) = encode_route(&mut buf, RouteOp::Add, &route, 7, "utun7", 0, 0) else {
      return aok::err!("route buffer is too small");
    };
    let node = pad_addr(SOCKADDR_IN6_LEN);
    let link = pad_addr(SOCKADDR_DL_LEN);
    let mask_advance = pad_addr(8 + mask_byte);
    assert_eq!(
      len,
      RT_MSG_HDR_LEN + node + link + mask_advance,
      "prefix {prefix}"
    );
    let at = RT_MSG_HDR_LEN + node + link;
    assert_eq!(buf[at], (8 + mask_byte) as u8, "prefix {prefix}");
    let mask = dst.mask_u128().to_be_bytes();
    assert_eq!(
      &buf[at + 8..at + 8 + mask_byte],
      &mask[..mask_byte],
      "prefix {prefix}"
    );
  }
  OK
}

#[cfg(target_os = "macos")]
#[expect(
  clippy::disallowed_macros,
  reason = "the ignored root device tests report route failures on stderr"
)]
mod macos {
  use aok::{OK, Void};
  use itun_mac::{MacTunCtl, MacTunQueue};
  use itun_trait::{TunCfg, TunCtl};

  #[test]
  #[ignore = "requires root and a utun device"]
  fn utun_open_and_configure() -> Void {
    use itun_trait::{Ipv6Cidr, Ipv6Route};

    let cfg = TunCfg::new().with_mtu(1400);
    let queue = MacTunQueue::open(&cfg)?;
    let mut ctl = MacTunCtl::open(queue.name(), cfg.mtu, queue.mtu_bound())?;
    assert_eq!(ctl.name(), queue.name());
    ctl.set_mtu(1400)?;
    assert_eq!(ctl.mtu(), 1400);

    // An interface route through the device must be accepted: this is the
    // `RTM_ADD` path whose link-level gateway the kernel requires. The
    // interface needs an address of the family first, or the kernel answers
    // `ENETUNREACH`.
    let local: Ipv6Cidr = "fd99:4000::1/64".parse().expect("cidr");
    ctl.add_addr(local)?;
    // Every prefix width the encoder can emit must be accepted: `/0` becomes a
    // tiny zero mask, `/128` a full host route.
    for prefix in [0_u8, 1, 48, 57, 64, 65, 128] {
      let dst = Ipv6Cidr::new("fd99:5100::".parse().expect("addr"), prefix).expect("cidr");
      let route = Ipv6Route::new(dst, None, 0);
      ctl.add_route(route).map_err(|err| {
        eprintln!("prefix {prefix}: add failed: {err}");
        err
      })?;
      // A prefix the host already routed is adopted without entering the
      // snapshot, because the route socket deletes by destination alone and
      // removing it would break the host; only our own entry is removed.
      if ctl.route_li().contains(&route) {
        ctl.del_route(route).map_err(|err| {
          eprintln!("prefix {prefix}: del failed: {err}");
          err
        })?;
      }
    }
    // A preferred source rides in the RTA_IFA slot; the kernel accepts it for
    // an address that lives on this interface.
    // A preferred source also has to survive the tiny `/0` mask, which is the
    // reason that mask keeps its 8-byte header.
    for dst in [
      Ipv6Cidr::new("fd99:5000::".parse().expect("addr"), 48).expect("cidr"),
      Ipv6Cidr::new("::".parse().expect("addr"), 0).expect("cidr"),
    ] {
      let with_src = Ipv6Route::new(dst, Some(local.addr()), 0);
      ctl.add_route(with_src).map_err(|err| {
        eprintln!("pref_src add failed for {dst:?}: {err}");
        err
      })?;
      if ctl.route_li().contains(&with_src) {
        ctl.del_route(with_src).map_err(|err| {
          eprintln!("pref_src del failed for {dst:?}: {err}");
          err
        })?;
      }
    }
    ctl.refresh_addr_li()?;
    OK
  }

  /// Keeps one address shape at a time and makes a repeated delete converge.
  ///
  /// Darwin accepts a second alias ioctl for a live address but keeps the old
  /// prefix mask, so the backend removes the other shape before the add. Its
  /// delete names the address alone; the snapshot follows both rules, so a
  /// reconcile never removes an address the kernel still needs or keeps a ghost
  /// entry.
  #[test]
  #[ignore = "requires root and a utun device"]
  fn utun_addr_shape_and_delete_are_idempotent() -> Void {
    use std::net::Ipv6Addr;

    use itun_trait::Ipv6Cidr;

    let cfg = TunCfg::new().with_mtu(1400);
    let queue = MacTunQueue::open(&cfg)?;
    let mut ctl = MacTunCtl::open(queue.name(), cfg.mtu, queue.mtu_bound())?;
    let addr: Ipv6Addr = "fd99:4100::1".parse()?;
    let wide = Ipv6Cidr::new(addr, 64)?;
    let narrow = Ipv6Cidr::new(addr, 48)?;
    ctl.add_addr(wide)?;
    assert!(ctl.addr_li().contains(&wide));
    ctl.add_addr(narrow)?;
    // The snapshot follows the kernel, so a fresh read proves the kernel kept
    // one shape rather than the two entries the call would otherwise report.
    ctl.refresh_addr_li()?;
    assert_eq!(
      ctl
        .addr_li()
        .iter()
        .filter(|have| have.addr() == addr)
        .count(),
      1,
      "the kernel replaced the prefix instead of adding a second shape"
    );
    assert!(ctl.addr_li().contains(&narrow));
    ctl.del_addr(narrow)?;
    assert!(!ctl.addr_li().iter().any(|have| have.addr() == addr));
    // An address that is already absent satisfies the request.
    ctl.del_addr(narrow)?;
    OK
  }

  /// Keeps a route alive across a prefix change of the address it preferred.
  ///
  /// Replacing a prefix removes and re-adds the address, and the kernel drops the
  /// route's preferred source when an address disappears. The route must come
  /// back with its source after the add, and lose only the source (not the
  /// destination) when the address is finally removed.
  #[test]
  #[ignore = "requires root and a utun device"]
  fn utun_prefix_change_keeps_a_pinned_route() -> Void {
    use std::net::Ipv6Addr;

    use itun_trait::{Ipv6Cidr, Ipv6Route};

    let cfg = TunCfg::new().with_mtu(1400);
    let queue = MacTunQueue::open(&cfg)?;
    let mut ctl = MacTunCtl::open(queue.name(), cfg.mtu, queue.mtu_bound())?;
    let addr: Ipv6Addr = "fd99:4200::1".parse()?;
    let wide = Ipv6Cidr::new(addr, 64)?;
    let narrow = Ipv6Cidr::new(addr, 48)?;
    let dst: Ipv6Cidr = "fd99:4300::/64".parse()?;
    let route = Ipv6Route::new(dst, Some(addr), 50);
    ctl.add_addr(wide)?;
    ctl.add_route(route)?;
    assert!(ctl.route_li().contains(&route));
    ctl.add_addr(narrow)?;
    assert!(ctl.addr_li().contains(&narrow));
    assert!(
      ctl.route_li().contains(&route),
      "the route gets its preferred source back after the prefix change"
    );
    ctl.del_addr(narrow)?;
    assert!(ctl.addr_li().iter().all(|have| have.addr() != addr));
    let neutral = Ipv6Route::new(dst, None, 50);
    assert!(
      ctl.route_li().contains(&neutral),
      "the destination survives without the source it can no longer name"
    );
    ctl.del_route(neutral)?;
    OK
  }

  /// Drives one full UDP datagram through the real kernel and back.
  ///
  /// A datagram sent from the interface address lands in the utun socket, the
  /// queue hands it over batched, the test swaps the endpoints like a tunnel
  /// would and writes it back, and the kernel delivers the reply to the same
  /// socket. This covers the batched `recvmsg_x` receive, the family-header
  /// restore on send, and the local-delivery path in one round trip.
  #[test]
  #[ignore = "requires root and a utun device"]
  fn utun_udp_round_trip() -> Void {
    use std::{
      io::{Error as IoError, ErrorKind},
      net::{Ipv6Addr, SocketAddrV6, UdpSocket},
      thread,
      time::{Duration, Instant},
    };

    use hio::{Either, RuntimeBuilder, join, select, sync::Notify, time::sleep};
    use itun_pkt::{PktBatch, PktPool, echo_swap};
    use itun_trait::{Ipv6Cidr, TunBatch, TunPkt, TunQueue};
    use log::info;

    /// Local address claimed on the device.
    const LOCAL: Ipv6Addr = Ipv6Addr::new(0xfd99, 0x4000, 0, 0, 0, 0, 0, 1);
    /// Peer address routed into the device.
    const PEER: Ipv6Addr = Ipv6Addr::new(0xfd99, 0x4000, 0, 0, 0, 0, 0, 2);
    /// Local UDP port of the reply.
    const PORT: u16 = 45680;

    let cfg = TunCfg::new().with_mtu(1500);
    let mut queue = MacTunQueue::open(&cfg)?;
    let mut ctl = MacTunCtl::open(queue.name(), cfg.mtu, queue.mtu_bound())?;
    ctl.add_addr(Ipv6Cidr::new(LOCAL, 64)?)?;

    // Bind once the kernel finished installing the address and its route.
    let mut sock = None;
    let bind_at = Instant::now();
    while sock.is_none() {
      match UdpSocket::bind(SocketAddrV6::new(LOCAL, 0, 0, 0)) {
        Ok(bound) => sock = Some(bound),
        Err(err) => {
          if bind_at.elapsed() > Duration::from_secs(5) {
            return Err(err.into());
          }
          thread::sleep(Duration::from_millis(20));
        }
      }
    }
    let sock = sock.expect("bound socket");
    sock.set_nonblocking(true)?;

    let body = b"itun-mac-e2e";
    let rt = RuntimeBuilder::new().build()?;
    // The echo half parks on the utun descriptor while the reply half polls
    // the UDP socket, so neither wait can starve the other and the deadline
    // always stays reachable.
    let stop = Notify::new();
    let echo = async {
      let pool = PktPool::new();
      let mut rx = PktBatch::new(pool.clone());
      let mut tx = PktBatch::new(pool);
      loop {
        match select(queue.recv_batch(&mut rx), stop.notified()).await {
          Either::Left(res) => {
            res?;
          }
          Either::Right(()) => return Ok::<(), itun_mac::Error>(()),
        }
        while let Some(mut pkt) = rx.pop() {
          if echo_swap(pkt.payload_mut()) {
            tx.push(pkt);
          }
        }
        if !tx.is_empty() {
          queue.send_batch(&mut tx).await?;
        }
        // A noisy device keeps `recv_batch` and `send_batch` ready on every
        // turn, and this echo loop has no other suspension point; without a
        // yield the reply half on the same core would never be polled.
        hio::yield_now().await;
      }
    };
    let reply = async {
      let mut buf = [0u8; 64];
      let start = Instant::now();
      loop {
        match sock.recv_from(&mut buf) {
          Ok((n, from)) => {
            assert_eq!(n, body.len());
            assert_eq!(from.ip(), PEER);
            stop.notify_one();
            return Ok::<(), itun_mac::Error>(());
          }
          Err(err) if err.kind() == ErrorKind::WouldBlock => {}
          Err(err) => return Err(err.into()),
        }
        if start.elapsed() > Duration::from_secs(20) {
          return Err(IoError::from(ErrorKind::TimedOut).into());
        }
        sleep(Duration::from_millis(5)).await;
      }
    };
    rt.block_on(async {
      sock
        .send_to(body, SocketAddrV6::new(PEER, PORT, 0, 0))
        .expect("send into the device");
      let (echo_res, reply_res) = join(echo, reply).await;
      echo_res?;
      reply_res?;
      Ok::<(), itun_mac::Error>(())
    })?;
    info!("utun real-device UDP round trip ok");
    OK
  }

  /// Probes the route path call by call to identify the kernel's rejection.
  #[test]
  #[ignore = "requires root and a utun device"]
  fn utun_route_probe() -> Void {
    use std::{thread, time::Duration};

    use itun_trait::{Ipv6Cidr, Ipv6Route};
    let cfg = TunCfg::new().with_mtu(1400);
    let queue = MacTunQueue::open(&cfg)?;
    let mut ctl = MacTunCtl::open(queue.name(), cfg.mtu, queue.mtu_bound())?;
    let local: Ipv6Cidr = "fd99:4000::1/64".parse().expect("cidr");
    ctl.add_addr(local).map_err(|err| {
      eprintln!("add_addr failed: {err}");
      err
    })?;
    eprintln!("interface {} is live, addr added", queue.name());
    // The kernel resolves a route's owning ifaddr only once the address left
    // the tentative state, so give DAD a moment before the first add.
    thread::sleep(Duration::from_millis(300));
    // Every prefix width the encoder can emit must be accepted: `/0` becomes a
    // tiny zero mask, `/128` a full host route.
    for prefix in [0_u8, 1, 48, 57, 64, 65, 128] {
      let dst = Ipv6Cidr::new("fd99:5100::".parse().expect("addr"), prefix).expect("cidr");
      let route = Ipv6Route::new(dst, None, 0);
      ctl.add_route(route).map_err(|err| {
        eprintln!("prefix {prefix}: add failed: {err}");
        err
      })?;
      // A prefix the host already routed is adopted without entering the
      // snapshot, because the route socket deletes by destination alone and
      // removing it would break the host; only our own entry is removed.
      if ctl.route_li().contains(&route) {
        ctl.del_route(route).map_err(|err| {
          eprintln!("prefix {prefix}: del failed: {err}");
          err
        })?;
      }
    }
    // A preferred source rides in the RTA_IFA slot; the kernel accepts it for
    // an address that lives on this interface.
    // A preferred source also has to survive the tiny `/0` mask, which is the
    // reason that mask keeps its 8-byte header.
    for dst in [
      Ipv6Cidr::new("fd99:5000::".parse().expect("addr"), 48).expect("cidr"),
      Ipv6Cidr::new("::".parse().expect("addr"), 0).expect("cidr"),
    ] {
      let with_src = Ipv6Route::new(dst, Some(local.addr()), 0);
      ctl.add_route(with_src).map_err(|err| {
        eprintln!("pref_src add failed for {dst:?}: {err}");
        err
      })?;
      if ctl.route_li().contains(&with_src) {
        ctl.del_route(with_src).map_err(|err| {
          eprintln!("pref_src del failed for {dst:?}: {err}");
          err
        })?;
      }
    }
    ctl.refresh_addr_li()?;
    OK
  }
}

#[test]
fn route_message_rejects_an_out_of_range_index() -> Void {
  let dst: Ipv6Cidr = "2001:db8:3::/48".parse()?;
  let route = Ipv6Route::new(dst, None, 0);
  let mut buf = [0u8; 256];
  assert!(encode_route(&mut buf, RouteOp::Add, &route, u32::MAX, "utun12", 1, 0).is_none());
  OK
}

#[test]
fn missing_route_reports_not_found() -> Void {
  use std::io::{Error as IoError, ErrorKind};

  use itun_trait::TunError;
  // Darwin answers ESRCH for a route that is not in the table, which `std`
  // does not fold into `NotFound`; the backend maps it explicitly.
  let err = Error::Io(IoError::from_raw_os_error(3));
  assert!(matches!(TunError::from(err), TunError::NotFound));
  // Built from the portable kind so the assertion also holds on Windows, where
  // errno 1 is not `EPERM`.
  let denied = Error::Io(IoError::new(ErrorKind::PermissionDenied, "denied"));
  assert!(matches!(TunError::from(denied), TunError::PermissionDenied));
  OK
}
