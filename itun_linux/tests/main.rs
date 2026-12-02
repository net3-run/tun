#![cfg(target_os = "linux")]

//! Real-device integration tests.
//!
//! Every test here creates a TUN interface and edits the host routing table, so
//! each one is `#[ignore]` and only runs under `sudo ... --run-ignored all` on
//! a machine that grants `CAP_NET_ADMIN`.

use std::{
  io, mem,
  net::{Ipv6Addr, SocketAddr, UdpSocket},
  os::fd::{AsRawFd, FromRawFd, OwnedFd},
  process::id,
  ptr,
  time::Duration,
};

use aok::{OK, Void};
use hio::Runtime;
use itun_linux::LinuxTun;
use itun_pkt::{
  IPV6_HDR_LEN, Ipv6View, PROTO_ICMPV6, PROTO_UDP, PktBatch, PktPool, compute_partial_csum,
  csum_fold, fill_l4_csum, inet_csum, ipv6_pseudo_sum,
};
use itun_trait::{
  GsoKind, Ipv6Cidr, Ipv6Route, PktMeta, TunBatch, TunCfg, TunCtl, TunError, TunPkt, TunQueue,
};
use log::info;

#[ctor::ctor(unsafe)]
fn _log_init() {
  log_init::init();
}

/// Builds an interface name unique to this test process and below `IFNAMSIZ`.
fn ifname(tag: &str) -> String {
  format!("it{}{:04x}", tag, id() & 0xffff)
}

#[test]
#[ignore = "requires CAP_NET_ADMIN / sudo"]
fn multi_queue_control_plane() -> Void {
  let name = ifname("mq");
  let cfg = TunCfg::new()
    .with_name(&name)
    .with_queue_cnt(2)
    .with_vnet_hdr(true)
    .with_mtu(1400);
  let (mut ctl, queue_li) = LinuxTun::open(&cfg)?;
  assert_eq!(queue_li.len(), 2);
  assert_eq!(ctl.name(), name);
  assert_eq!(queue_li[0].queue_idx(), 0);
  assert_eq!(queue_li[1].queue_idx(), 1);

  ctl.set_up(true)?;
  assert_eq!(ctl.mtu(), 1400);

  let a1 = Ipv6Cidr::new("fd00:71::1".parse()?, 64)?;
  let a2 = Ipv6Cidr::new("fd00:72::1".parse()?, 64)?;
  ctl.add_addr(a1)?;
  ctl.add_addr(a2)?;
  assert!(ctl.addr_li().contains(&a1));
  assert!(ctl.addr_li().contains(&a2));

  let dst = Ipv6Cidr::new("fd00:79::".parse()?, 64)?;
  let route = Ipv6Route::new(dst, Some(a1.addr()), 100);
  ctl.add_route(route)?;
  assert!(ctl.route_li().contains(&route));

  ctl.del_route(route)?;
  assert!(!ctl.route_li().contains(&route));
  ctl.del_addr(a2)?;
  assert!(!ctl.addr_li().contains(&a2));
  assert!(ctl.addr_li().contains(&a1));

  ctl.set_up(false)?;
  drop(queue_li);
  drop(ctl);
  info!("multi-queue control plane ok");
  OK
}

#[test]
#[ignore = "requires CAP_NET_ADMIN / sudo"]
fn ipv6_udp_round_trip() -> Void {
  let name = ifname("udp");
  let cfg = TunCfg::new().with_name(&name).with_vnet_hdr(true);
  let (mut ctl, mut queue_li) = LinuxTun::open(&cfg)?;
  ctl.set_up(true)?;

  let local: Ipv6Addr = "fd00:73::1".parse()?;
  let peer: Ipv6Addr = "fd00:73::2".parse()?;
  ctl.add_addr(Ipv6Cidr::new(local, 64)?)?;

  let sock = UdpSocket::bind((local, 0))?;
  sock.set_read_timeout(Some(Duration::from_secs(3)))?;
  let local_port = sock.local_addr()?.port();
  let peer_port: u16 = 4000;
  sock.send_to(b"hello tun", (peer, peer_port))?;

  let rt = Runtime::new()?;
  let mut batch = PktBatch::new(PktPool::new());
  let got = rt.block_on(async { queue_li[0].recv_batch(&mut batch).await })?;
  assert_eq!(got, 1);

  {
    let pkt = &mut batch.slice_mut()[0];
    let view = Ipv6View::parse(pkt.payload()).expect("IPv6 packet");
    assert_eq!(view.src(), local.octets());
    assert_eq!(view.dst(), peer.octets());
    assert_eq!(view.next_hdr(), PROTO_UDP);
    assert_eq!(view.src_port(), Some(local_port));
    assert_eq!(view.dst_port(), Some(peer_port));
    assert_eq!(
      &view.as_bytes()[IPV6_HDR_LEN + 8..],
      b"hello tun".as_slice()
    );

    let bytes = pkt.payload_mut();
    let mut src = [0u8; 16];
    src.copy_from_slice(&bytes[8..24]);
    let mut dst = [0u8; 16];
    dst.copy_from_slice(&bytes[24..40]);
    bytes[8..24].copy_from_slice(&dst);
    bytes[24..40].copy_from_slice(&src);
    let mut src_port = [0u8; 2];
    src_port.copy_from_slice(&bytes[40..42]);
    let mut dst_port = [0u8; 2];
    dst_port.copy_from_slice(&bytes[42..44]);
    bytes[40..42].copy_from_slice(&dst_port);
    bytes[42..44].copy_from_slice(&src_port);
    assert!(fill_l4_csum(bytes));
    pkt.set_meta(PktMeta::default());
  }

  let sent = rt.block_on(async { queue_li[0].send_batch(&mut batch).await })?;
  assert_eq!(sent, 1);
  assert!(batch.is_empty());

  let mut buf = [0u8; 2048];
  let (n, from) = sock.recv_from(&mut buf)?;
  assert_eq!(&buf[..n], b"hello tun");
  assert_eq!(from, SocketAddr::new(peer.into(), peer_port));
  info!("IPv6 UDP round trip ok");
  OK
}

#[test]
#[ignore = "requires CAP_NET_ADMIN / sudo"]
fn ipv6_udp_gso_transmit() -> Void {
  let name = ifname("gso");
  let cfg = TunCfg::new().with_name(&name).with_vnet_hdr(true);
  let (mut ctl, mut queue_li) = LinuxTun::open(&cfg)?;
  if !ctl.udp_gso() {
    info!("kernel lacks TUN_F_USO6, skipping the UDP GSO test");
    return OK;
  }
  ctl.set_up(true)?;

  let local: Ipv6Addr = "fd00:74::1".parse()?;
  let peer: Ipv6Addr = "fd00:74::2".parse()?;
  ctl.add_addr(Ipv6Cidr::new(local, 64)?)?;

  let sock = UdpSocket::bind((local, 0))?;
  sock.set_read_timeout(Some(Duration::from_secs(3)))?;
  let local_port = sock.local_addr()?.port();
  let peer_port: u16 = 5000;
  let seg_size = 1200usize;
  let seg_cnt = 3usize;
  let data_len = seg_size * seg_cnt;
  let l4_len = (8 + data_len) as u16;

  let mut bytes = vec![0u8; IPV6_HDR_LEN + usize::from(l4_len)];
  bytes[0] = 0x60;
  bytes[4..6].copy_from_slice(&l4_len.to_be_bytes());
  bytes[6] = PROTO_UDP;
  bytes[7] = 64;
  bytes[8..24].copy_from_slice(&peer.octets());
  bytes[24..40].copy_from_slice(&local.octets());
  bytes[40..42].copy_from_slice(&peer_port.to_be_bytes());
  bytes[42..44].copy_from_slice(&local_port.to_be_bytes());
  bytes[44..46].copy_from_slice(&l4_len.to_be_bytes());
  for (idx, byte) in bytes[IPV6_HDR_LEN + 8..].iter_mut().enumerate() {
    *byte = idx as u8;
  }
  // A GSO datagram carries the IPv6 pseudo-header sum in its checksum field;
  // the kernel turns it into one complete checksum per segment.
  let psum = compute_partial_csum(&peer.octets(), &local.octets(), l4_len, PROTO_UDP);
  bytes[46..48].copy_from_slice(&psum.to_be_bytes());

  let mut batch = PktBatch::new(PktPool::new());
  let mut pkt = batch.alloc_one(128, 32, bytes.len())?;
  assert!(pkt.put_payload(&bytes));
  pkt.set_meta(PktMeta {
    gso_kind: GsoKind::UdpV6,
    gso_size: seg_size as u16,
    csum_start: IPV6_HDR_LEN as u16,
    csum_offset: 6,
    needs_csum: true,
    ..PktMeta::default()
  });
  batch.push(pkt);

  let rt = Runtime::new()?;
  let sent = rt.block_on(async { queue_li[0].send_batch(&mut batch).await })?;
  assert_eq!(sent, 1);
  assert!(batch.is_empty());

  let peer_addr = SocketAddr::new(peer.into(), peer_port);
  for _ in 0..seg_cnt {
    let mut buf = vec![0u8; seg_size + 64];
    let (n, from) = sock.recv_from(&mut buf)?;
    assert_eq!(n, seg_size);
    assert_eq!(from, peer_addr);
  }
  info!("IPv6 UDP GSO transmit ok");
  OK
}

#[test]
#[ignore = "requires CAP_NET_ADMIN / sudo"]
fn ipv6_icmp_echo_round_trip() -> Void {
  let name = ifname("icmp");
  let cfg = TunCfg::new().with_name(&name).with_vnet_hdr(true);
  let (mut ctl, mut queue_li) = LinuxTun::open(&cfg)?;
  ctl.set_up(true)?;

  let local: Ipv6Addr = "fd00:75::1".parse()?;
  let peer: Ipv6Addr = "fd00:75::2".parse()?;
  ctl.add_addr(Ipv6Cidr::new(local, 64)?)?;

  // Prefer a datagram ICMPv6 socket so the kernel owns the id and checksum;
  // fall back to a raw ICMPv6 socket when `net.ipv4.ping_group_range` excludes root.
  // SAFETY: `socket(2)` returns a fresh descriptor or -1.
  let raw = unsafe {
    let fd = libc::socket(
      libc::AF_INET6,
      libc::SOCK_DGRAM | libc::SOCK_CLOEXEC,
      libc::IPPROTO_ICMPV6,
    );
    if fd < 0 && io::Error::last_os_error().kind() == io::ErrorKind::PermissionDenied {
      libc::socket(
        libc::AF_INET6,
        libc::SOCK_RAW | libc::SOCK_CLOEXEC,
        libc::IPPROTO_ICMPV6,
      )
    } else {
      fd
    }
  };
  if raw < 0 {
    return Err(io::Error::last_os_error().into());
  }
  // SAFETY: `raw` is a fresh descriptor owned by the handle.
  let sock = unsafe { OwnedFd::from_raw_fd(raw) };
  // SAFETY: `sockaddr_in6` is plain C storage and all-zero is valid.
  let mut addr: libc::sockaddr_in6 = unsafe { mem::zeroed() };
  addr.sin6_family = libc::AF_INET6 as libc::sa_family_t;
  addr.sin6_addr = libc::in6_addr {
    s6_addr: local.octets(),
  };
  // SAFETY: `addr` is a valid `sockaddr_in6` and the descriptor is open.
  let rc = unsafe {
    libc::bind(
      sock.as_raw_fd(),
      ptr::from_ref(&addr).cast(),
      mem::size_of::<libc::sockaddr_in6>() as libc::socklen_t,
    )
  };
  if rc < 0 {
    return Err(io::Error::last_os_error().into());
  }
  let timeout = libc::timeval {
    tv_sec: 3,
    tv_usec: 0,
  };
  // SAFETY: the option value points at a live `timeval` of the advertised size.
  let rc = unsafe {
    libc::setsockopt(
      sock.as_raw_fd(),
      libc::SOL_SOCKET,
      libc::SO_RCVTIMEO,
      ptr::from_ref(&timeout).cast(),
      mem::size_of::<libc::timeval>() as libc::socklen_t,
    )
  };
  if rc < 0 {
    return Err(io::Error::last_os_error().into());
  }

  let mut request = [0u8; 16];
  request[0] = 128;
  request[4..6].copy_from_slice(&0x1234u16.to_be_bytes());
  request[6..8].copy_from_slice(&1u16.to_be_bytes());
  request[8..12].copy_from_slice(b"ping");
  let mut peer_addr = addr;
  peer_addr.sin6_addr = libc::in6_addr {
    s6_addr: peer.octets(),
  };
  // SAFETY: the buffer and destination address are valid for the whole call.
  let rc = unsafe {
    libc::sendto(
      sock.as_raw_fd(),
      request.as_ptr().cast(),
      request.len(),
      0,
      ptr::from_ref(&peer_addr).cast(),
      mem::size_of::<libc::sockaddr_in6>() as libc::socklen_t,
    )
  };
  if rc < 0 {
    return Err(io::Error::last_os_error().into());
  }

  let rt = Runtime::new()?;
  let mut batch = PktBatch::new(PktPool::new());
  rt.block_on(async {
    let got = queue_li[0].recv_batch(&mut batch).await?;
    if got != 1 {
      return Err(TunError::NotFound);
    }
    let pkt = &mut batch.slice_mut()[0];
    let (reply_src, reply_dst) = {
      let view = Ipv6View::parse(pkt.payload()).ok_or(TunError::NoSpace)?;
      if view.next_hdr() != PROTO_ICMPV6 {
        return Err(TunError::NotSupported);
      }
      (Ipv6Addr::from(view.dst()), Ipv6Addr::from(view.src()))
    };
    let bytes = pkt.payload_mut();
    let mut src = [0u8; 16];
    src.copy_from_slice(&bytes[8..24]);
    let mut dst = [0u8; 16];
    dst.copy_from_slice(&bytes[24..40]);
    bytes[8..24].copy_from_slice(&dst);
    bytes[24..40].copy_from_slice(&src);
    bytes[IPV6_HDR_LEN] = 129;
    bytes[IPV6_HDR_LEN + 1] = 0;
    bytes[IPV6_HDR_LEN + 2] = 0;
    bytes[IPV6_HDR_LEN + 3] = 0;
    let icmp_len = u16::try_from(bytes.len() - IPV6_HDR_LEN).map_err(|_| TunError::NoSpace)?;
    let mut acc = ipv6_pseudo_sum(
      &reply_src.octets(),
      &reply_dst.octets(),
      icmp_len,
      PROTO_ICMPV6,
    );
    acc = inet_csum(&bytes[IPV6_HDR_LEN..], acc);
    let csum = !csum_fold(acc);
    bytes[IPV6_HDR_LEN + 2..IPV6_HDR_LEN + 4].copy_from_slice(&csum.to_be_bytes());
    pkt.set_meta(PktMeta::default());
    let sent = queue_li[0].send_batch(&mut batch).await?;
    if sent != 1 {
      return Err(TunError::NotSupported);
    }
    Ok(())
  })?;

  let mut buf = [0u8; 64];
  let n = loop {
    // SAFETY: `buf` is writable for its whole length and the descriptor is open.
    let n = unsafe { libc::recv(sock.as_raw_fd(), buf.as_mut_ptr().cast(), buf.len(), 0) };
    if n < 0 {
      return Err(io::Error::last_os_error().into());
    }
    let n = n as usize;
    if n >= 12 && buf[0] == 129 && &buf[8..12] == b"ping" {
      break n;
    }
  };
  assert_eq!(buf[0], 129);
  assert_eq!(&buf[8..n.min(12)], b"ping".as_slice());
  info!("IPv6 ICMPv6 echo round trip ok");
  OK
}
