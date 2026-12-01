#![cfg(target_os = "linux")]

//! Wire-level integration tests.
//!
//! The queue tests drive [`LinuxTunQueue`] over a datagram socket pair, which
//! covers framing, filtering, GSO and checksum completion without a real TUN
//! device. The netlink tests round-trip the request frames the control plane
//! encodes. They need the `test-util` feature, which the workspace test script
//! and the multi-host runner always enable.

use std::{
  io,
  net::Ipv6Addr,
  os::fd::{AsRawFd, FromRawFd, OwnedFd},
};

use aok::{OK, Void};
use itun_linux::{LinuxTunQueue, test_util as nl};
use itun_pkt::{IPV6_HDR_LEN, Ipv6View, PROTO_UDP, PktBatch, PktPool, compute_partial_csum, udp6};
use itun_trait::{
  GsoKind, Ipv6Cidr, Ipv6Route, PktMeta, TunBatch, TunPkt, TunQueue, test_util::block_on,
};
use log::info;

#[ctor::ctor(unsafe)]
fn _log_init() {
  log_init::init();
}

/// Creates a non-blocking datagram socket pair.
fn pair() -> (OwnedFd, OwnedFd) {
  let mut fd_li = [0; 2];
  // SAFETY: `socketpair` writes two descriptors into the array.
  let rc = unsafe {
    libc::socketpair(
      libc::AF_UNIX,
      libc::SOCK_DGRAM | libc::SOCK_CLOEXEC | libc::SOCK_NONBLOCK,
      0,
      fd_li.as_mut_ptr(),
    )
  };
  assert_eq!(rc, 0, "socketpair failed");
  // SAFETY: both descriptors are fresh and owned by the returned handles.
  unsafe {
    (
      OwnedFd::from_raw_fd(fd_li[0]),
      OwnedFd::from_raw_fd(fd_li[1]),
    )
  }
}

/// Sends one datagram.
fn send_fd(fd: &OwnedFd, raw: &[u8]) {
  // SAFETY: `raw` is readable and `fd` is open.
  let n = unsafe { libc::send(fd.as_raw_fd(), raw.as_ptr().cast(), raw.len(), 0) };
  assert_eq!(n as usize, raw.len(), "short send");
}

/// Receives one datagram.
fn recv_fd(fd: &OwnedFd, buf: &mut [u8]) -> io::Result<usize> {
  // SAFETY: `buf` is writable for its whole length and `fd` is open.
  let n = unsafe { libc::recv(fd.as_raw_fd(), buf.as_mut_ptr().cast(), buf.len(), 0) };
  if n < 0 {
    return Err(io::Error::last_os_error());
  }
  Ok(n as usize)
}

#[test]
fn recv_strips_virtio_header_and_restores_headroom() -> Void {
  info!("check vnet header stripping");
  let (ours, peer) = pair();
  let mut queue = LinuxTunQueue::test_queue(ours, true);
  let src: Ipv6Addr = "fd00::1".parse().expect("src");
  let dst: Ipv6Addr = "fd00::2".parse().expect("dst");
  let packet = udp6(src, dst, 1000, 2000, b"hello");
  let mut framed = vec![0_u8; nl::VIRTIO_HDR_BYTE];
  framed.extend_from_slice(&packet);
  send_fd(&peer, &framed);

  let mut batch = PktBatch::new(PktPool::new());
  let got = block_on(queue.recv_batch(&mut batch)).expect("recv");
  assert_eq!(got, 1);
  assert_eq!(batch.len(), 1);
  let pkt = &batch.slice()[0];
  assert_eq!(pkt.payload(), packet.as_slice());
  assert_eq!(pkt.headroom(), 128);
  OK
}

#[test]
fn recv_drops_filtered_noise_and_keeps_the_rest() -> Void {
  info!("check receive filter");
  let (ours, peer) = pair();
  let mut queue = LinuxTunQueue::test_queue(ours, true);
  let src: Ipv6Addr = "fd00::1".parse().expect("src");
  let multicast: Ipv6Addr = "ff02::1".parse().expect("multicast");
  let unicast: Ipv6Addr = "fd00::2".parse().expect("unicast");
  let mut framed = vec![0_u8; nl::VIRTIO_HDR_BYTE];
  framed.extend_from_slice(&udp6(src, multicast, 1, 2, b"noise"));
  send_fd(&peer, &framed);
  let mut framed = vec![0_u8; nl::VIRTIO_HDR_BYTE];
  framed.extend_from_slice(&udp6(src, unicast, 3, 4, b"keep"));
  send_fd(&peer, &framed);

  let mut batch = PktBatch::new(PktPool::new());
  let got = block_on(queue.recv_batch(&mut batch)).expect("recv");
  assert_eq!(got, 1);
  assert_eq!(
    batch.slice()[0].payload(),
    udp6(src, unicast, 3, 4, b"keep").as_slice()
  );
  OK
}

#[test]
fn send_prefixes_virtio_header_without_moving_payload() -> Void {
  info!("check vnet header framing on send");
  let (ours, peer) = pair();
  let mut queue = LinuxTunQueue::test_queue(ours, true);
  let src: Ipv6Addr = "fd00::1".parse().expect("src");
  let dst: Ipv6Addr = "fd00::2".parse().expect("dst");
  let packet = udp6(src, dst, 10, 20, b"payload");
  let mut batch = PktBatch::new(PktPool::new());
  let mut pkt = batch
    .alloc_one(128, 32, packet.len())
    .expect("alloc packet");
  assert!(pkt.put_payload(&packet));
  batch.push(pkt);

  let sent = block_on(queue.send_batch(&mut batch)).expect("send");
  assert_eq!(sent, 1);
  assert!(batch.is_empty());

  let mut buf = vec![0_u8; 4096];
  let n = recv_fd(&peer, &mut buf).expect("peer recv");
  assert_eq!(n, nl::VIRTIO_HDR_BYTE + packet.len());
  assert_eq!(&buf[..nl::VIRTIO_HDR_BYTE], &[0_u8; nl::VIRTIO_HDR_BYTE]);
  assert_eq!(&buf[nl::VIRTIO_HDR_BYTE..n], packet.as_slice());
  OK
}

#[test]
fn send_segments_gso_without_virtio_header() -> Void {
  info!("check software GSO segmentation");
  let (ours, peer) = pair();
  let mut queue = LinuxTunQueue::test_queue(ours, false);
  let src: Ipv6Addr = "fd00::1".parse().expect("src");
  let dst: Ipv6Addr = "fd00::2".parse().expect("dst");
  let seg_size = 100_usize;
  let data = 200_usize;
  let packet = udp6(src, dst, 1, 2, &vec![7_u8; data]);
  let mut batch = PktBatch::new(PktPool::new());
  let mut pkt = batch
    .alloc_one(128, 32, packet.len())
    .expect("alloc packet");
  assert!(pkt.put_payload(&packet));
  pkt.set_meta(PktMeta {
    gso_kind: GsoKind::UdpV6,
    gso_size: seg_size as u16,
    ..PktMeta::default()
  });
  batch.push(pkt);

  let sent = block_on(queue.send_batch(&mut batch)).expect("send");
  assert_eq!(sent, 2);
  assert!(batch.is_empty());

  let mut seg_cnt = 0;
  loop {
    let mut buf = vec![0_u8; 2048];
    match recv_fd(&peer, &mut buf) {
      Ok(n) => {
        let view = Ipv6View::parse(&buf[..n]).expect("ipv6 segment");
        assert_eq!(view.next_hdr(), PROTO_UDP);
        assert_eq!(usize::from(view.payload_len()), 8 + seg_size);
        seg_cnt += 1;
      }
      Err(err) if err.kind() == io::ErrorKind::WouldBlock => break,
      Err(err) => panic!("peer recv failed: {err}"),
    }
  }
  assert_eq!(seg_cnt, 2);
  OK
}

#[test]
fn recv_splits_overflow_gso_super_packet() -> Void {
  info!("check overflow GSO super-packet splitting");
  let (ours, peer) = pair();
  let mut queue = LinuxTunQueue::test_queue(ours, true);
  let src: Ipv6Addr = "fd00::1".parse().expect("src");
  let dst: Ipv6Addr = "fd00::2".parse().expect("dst");
  let seg_size = 1200_u16;
  let packet = udp6(src, dst, 1000, 2000, &[0xab_u8; 3000]);
  assert!(packet.len() > 2048, "must overflow the K2 fast-path block");
  let mut framed = vec![0_u8; nl::VIRTIO_HDR_BYTE];
  framed[1] = nl::GSO_UDP_L4;
  framed[4..6].copy_from_slice(&seg_size.to_ne_bytes());
  framed.extend_from_slice(&packet);
  send_fd(&peer, &framed);

  let mut batch = PktBatch::new(PktPool::new());
  let got = block_on(queue.recv_batch(&mut batch)).expect("recv overflow GSO");
  assert_eq!(got, 3);
  assert_eq!(batch.len(), 3);
  assert_eq!(batch.slice()[0].headroom(), 128);
  OK
}

#[test]
fn recv_clears_needs_csum_after_completion() -> Void {
  info!("check needs-csum completion clears the flag");
  let (ours, peer) = pair();
  let mut queue = LinuxTunQueue::test_queue(ours, true);
  let src: Ipv6Addr = "fd00::1".parse().expect("src");
  let dst: Ipv6Addr = "fd00::2".parse().expect("dst");
  let packet = udp6(src, dst, 1000, 2000, b"csum-clear");
  let mut framed = vec![0_u8; nl::VIRTIO_HDR_BYTE];
  framed[0] = nl::NEEDS_CSUM_FLAG;
  framed[6..8].copy_from_slice(&(IPV6_HDR_LEN as u16).to_ne_bytes());
  framed[8..10].copy_from_slice(&6_u16.to_ne_bytes());
  framed.extend_from_slice(&packet);
  send_fd(&peer, &framed);

  let mut rx_batch = PktBatch::new(PktPool::new());
  let got = block_on(queue.recv_batch(&mut rx_batch)).expect("recv csum");
  assert_eq!(got, 1);
  let pkt = rx_batch.pop().expect("packet");
  let expected_hash = Ipv6View::parse(&packet).expect("view").flow_hash();
  assert_eq!(pkt.meta().flow_hash, expected_hash);
  assert!(!pkt.meta().needs_csum);
  assert_eq!(pkt.meta().csum_start, 0);
  assert_eq!(pkt.meta().csum_offset, 0);

  rx_batch.push(pkt);
  let sent = block_on(queue.send_batch(&mut rx_batch)).expect("echo send");
  assert_eq!(sent, 1);
  let mut out = vec![0_u8; 4096];
  let n = recv_fd(&peer, &mut out).expect("peer recv echoed");
  assert_eq!(&out[..nl::VIRTIO_HDR_BYTE], &[0_u8; nl::VIRTIO_HDR_BYTE]);
  assert_eq!(n, nl::VIRTIO_HDR_BYTE + packet.len());
  OK
}

#[test]
fn request_sequence_survives_the_round_trip() -> Void {
  info!("check the request header words match the kernel layout");
  let cidr = Ipv6Cidr::new("2001:db8::7".parse().expect("addr"), 64).expect("cidr");
  let request = nl::addr_frame(0x5a5a_1234, 5, cidr, true).expect("encode");
  // The four words are checked against `nlmsghdr` itself, not through the
  // decoder: `seq` shares the header with the type and flags, so a reader and a
  // writer that agree on the wrong offset would still pass a round trip, and a
  // real kernel reply would then be dropped as "some other request".
  assert_eq!(&request[0..4], &(request.len() as u32).to_ne_bytes());
  assert_eq!(&request[4..6], &nl::ADDR_MSG_TY.to_ne_bytes());
  assert_eq!(&request[6..8], &0_u16.to_ne_bytes());
  assert_eq!(&request[8..12], &0x5a5a_1234_u32.to_ne_bytes());
  assert_eq!(&request[12..16], &0_u32.to_ne_bytes());
  let (_, _, seq, flags) = nl::header_words(&request).expect("header");
  assert_eq!(seq, 0x5a5a_1234);
  assert_eq!(flags, 0);
  // The interrupted-dump flag lives in the flags word and nowhere else.
  let done = nl::msg_frame(nl::DONE_MSG_TY, nl::DUMP_INTR_FLAG, 9, &0_i32.to_ne_bytes())
    .expect("encode done");
  let (_, _, seq, flags) = nl::header_words(&done).expect("header");
  assert_eq!(seq, 9);
  assert_eq!(flags, nl::DUMP_INTR_FLAG);
  OK
}

#[test]
fn live_netlink_dump_answers() -> Void {
  info!("check a live netlink dump is answered");
  // Interface 1 is the loopback on every Linux host, and its `::1` entry proves
  // the dump request reached the kernel and came back inside the timeout.
  let addr_li = nl::dump_addr_live(1).expect("address dump");
  assert!(
    addr_li.iter().any(|cidr| cidr.addr().is_loopback()),
    "loopback address missing from {addr_li:?}"
  );
  // The route dump has to answer as well, whether or not `lo` owns a route.
  let _ = nl::dump_route_live(1).expect("route dump");
  OK
}

#[test]
fn send_completes_partial_csum_without_vnet_hdr() -> Void {
  info!("check unframed send completes a partial checksum");
  let (ours, peer) = pair();
  let mut queue = LinuxTunQueue::test_queue(ours, false);
  let src: Ipv6Addr = "fd00::1".parse().expect("src");
  let dst: Ipv6Addr = "fd00::2".parse().expect("dst");
  let packet = udp6(src, dst, 1000, 2000, b"partial-csum");
  let l4_len = u16::try_from(packet.len() - IPV6_HDR_LEN).expect("l4 len");
  let partial = compute_partial_csum(&src.octets(), &dst.octets(), l4_len, PROTO_UDP);

  let mut tx = PktBatch::new(PktPool::new());
  let mut pkt = tx
    .pool()
    .alloc_one(128, 32, packet.len())
    .expect("alloc packet");
  assert!(pkt.put_payload(&packet));
  let csum_at = IPV6_HDR_LEN + 6;
  pkt.payload_mut()[csum_at..csum_at + 2].copy_from_slice(&partial.to_be_bytes());
  pkt.set_meta(PktMeta {
    needs_csum: true,
    csum_start: IPV6_HDR_LEN as u16,
    csum_offset: 6,
    ..PktMeta::default()
  });
  tx.push(pkt);

  let sent = block_on(queue.send_batch(&mut tx)).expect("unframed send");
  assert_eq!(sent, 1);
  assert!(tx.is_empty());
  let mut out = vec![0_u8; 4096];
  // No virtio header is framed on an unframed queue, so the peer sees exactly
  // the packet bytes, now carrying the completed checksum.
  let n = recv_fd(&peer, &mut out).expect("peer recv unframed");
  assert_eq!(&out[..n], packet.as_slice());
  OK
}

#[test]
fn address_round_trip_keeps_prefix_and_nodad() -> Void {
  info!("check netlink address frame round trip");
  let cidr = Ipv6Cidr::new("2001:db8::1".parse().expect("addr"), 64).expect("cidr");
  let request = nl::addr_frame(1, 7, cidr, true).expect("encode");
  let (ty, payload) = nl::first_frame(&request)
    .expect("frame")
    .expect("valid frame");
  assert_eq!(ty, nl::ADDR_MSG_TY);
  assert_eq!(nl::parse_addr(&payload), Some((7, cidr)));

  let attr_li = nl::attr_li(&payload[nl::IFADDR_MSG_BYTE..]).expect("attrs");
  assert!(
    attr_li
      .iter()
      .any(|(kind, value)| *kind == nl::ATTR_FLAGS && *value == nl::NODAD.to_ne_bytes())
  );
  OK
}

#[test]
fn route_round_trip_keeps_metric_and_source() -> Void {
  info!("check netlink route frame round trip");
  let dst = Ipv6Cidr::new("fd00:1::".parse().expect("dst"), 48).expect("cidr");
  let src = "fd00:1::1".parse().expect("src");
  let route = Ipv6Route::new(dst, Some(src), 123);
  let request = nl::route_frame(2, 9, &route).expect("encode");
  let (_ty, payload) = nl::first_frame(&request)
    .expect("frame")
    .expect("valid frame");
  assert_eq!(nl::parse_route(&payload), Some((9, route)));
  OK
}

#[test]
fn parse_rejects_truncated_and_short_msg() -> Void {
  info!("check netlink rejection paths");
  assert!(nl::parse_addr(&[10, 64]).is_none());
  assert!(nl::parse_route(&[10]).is_none());
  let mut raw = nl::addr_frame(
    1,
    1,
    Ipv6Cidr::new("2001:db8::".parse().expect("addr"), 64).expect("cidr"),
    false,
  )
  .expect("encode");
  raw[0..4].copy_from_slice(&((nl::NLMSG_HDR_BYTE as u32) - 1).to_ne_bytes());
  assert!(nl::first_frame(&raw).expect("frame").is_err());
  assert!(nl::attr_li(&[3_u8, 0_u8]).is_err());
  OK
}

#[test]
fn send_coalesces_a_same_flow_burst_into_one_super_packet() -> Void {
  info!("check transmit-side GRO over the wire");
  let (ours, peer) = pair();
  let mut queue = LinuxTunQueue::test_queue(ours, true);
  let src: Ipv6Addr = "fd00::1".parse().expect("src");
  let dst: Ipv6Addr = "fd00::2".parse().expect("dst");
  let mut batch = PktBatch::new(PktPool::new());
  for idx in 0..4u16 {
    // One flow: the coalescer merges only segments of the same 5-tuple.
    let packet = udp6(src, dst, 5000, 6000, &[idx as u8; 8]);
    let mut pkt = batch
      .alloc_one(128, 32, packet.len())
      .expect("alloc packet");
    assert!(pkt.put_payload(&packet));
    batch.push(pkt);
  }

  let sent = block_on(queue.send_batch(&mut batch)).expect("send");
  assert_eq!(sent, 1, "four same-flow segments leave in one write");
  assert!(batch.is_empty());

  let mut buf = vec![0_u8; 4096];
  let n = recv_fd(&peer, &mut buf).expect("peer recv");
  assert_eq!(buf[1], nl::GSO_UDP_L4, "the super-packet frames as UDP GSO");
  // The segment size is the single-datagram payload, the invariant the
  // coalescer checks on every merge.
  assert_eq!(&buf[4..6], &8_u16.to_ne_bytes());
  // The aggregate keeps one IPv6 header, one UDP header and every segment's
  // data bytes.
  let payload = &buf[nl::VIRTIO_HDR_BYTE..n];
  assert_eq!(
    payload.len(),
    IPV6_HDR_LEN + 8 + 4 * 8,
    "all four payloads merged"
  );
  OK
}

#[test]
fn send_frames_a_gso_meta_packet_with_a_partial_checksum() -> Void {
  info!("check the virtio scratch framing of a GSO descriptor");
  let (ours, peer) = pair();
  let mut queue = LinuxTunQueue::test_queue(ours, true);
  let src: Ipv6Addr = "fd00::1".parse().expect("src");
  let dst: Ipv6Addr = "fd00::2".parse().expect("dst");
  let seg_size = 100_u16;
  let packet = udp6(src, dst, 1, 2, &[0x5a_u8; 200]);
  let mut batch = PktBatch::new(PktPool::new());
  let mut pkt = batch
    .alloc_one(128, 32, packet.len())
    .expect("alloc packet");
  assert!(pkt.put_payload(&packet));
  pkt.set_meta(PktMeta {
    gso_kind: GsoKind::UdpV6,
    gso_size: seg_size,
    ..PktMeta::default()
  });
  batch.push(pkt);

  let sent = block_on(queue.send_batch(&mut batch)).expect("send");
  assert_eq!(sent, 1);

  let mut buf = vec![0_u8; 4096];
  let n = recv_fd(&peer, &mut buf).expect("peer recv");
  assert!(n > IPV6_HDR_LEN + 8);
  assert_eq!(buf[0], nl::NEEDS_CSUM_FLAG);
  assert_eq!(buf[1], nl::GSO_UDP_L4);
  assert_eq!(
    &buf[2..4],
    &(40_u16 + 8).to_ne_bytes(),
    "hdr_len names the UDP payload start"
  );
  assert_eq!(&buf[6..8], &(IPV6_HDR_LEN as u16).to_ne_bytes());
  assert_eq!(&buf[8..10], &6_u16.to_ne_bytes());
  // The payload rides behind the ten-byte virtio header on the wire.
  let at = nl::VIRTIO_HDR_BYTE + IPV6_HDR_LEN + 6;
  let src_arr: [u8; 16] = packet[8..24].try_into().expect("src");
  let dst_arr: [u8; 16] = packet[24..40].try_into().expect("dst");
  let l4_len = u16::from_be_bytes(packet[4..6].try_into().expect("len"));
  let want = compute_partial_csum(&src_arr, &dst_arr, l4_len, PROTO_UDP);
  assert_eq!(&buf[at..at + 2], &want.to_be_bytes());
  OK
}

#[test]
fn recv_survives_a_runt_frame_without_eroding_the_headroom() -> Void {
  info!("check a runt virtio frame");
  let (ours, peer) = pair();
  let mut queue = LinuxTunQueue::test_queue(ours, true);
  // A frame shorter than the virtio header cannot be decoded; it must be
  // dropped, and the queue must keep its full reservation afterwards. Both
  // datagrams go out first, because the drive below never parks.
  send_fd(&peer, &[0_u8; 4]);
  let src: Ipv6Addr = "fd00::1".parse().expect("src");
  let dst: Ipv6Addr = "fd00::2".parse().expect("dst");
  let packet = udp6(src, dst, 1000, 2000, b"after-runt");
  let mut framed = vec![0_u8; nl::VIRTIO_HDR_BYTE];
  framed.extend_from_slice(&packet);
  send_fd(&peer, &framed);

  let mut batch = PktBatch::new(PktPool::new());
  let got = block_on(queue.recv_batch(&mut batch)).expect("recv after runt");
  assert_eq!(got, 1);
  assert_eq!(batch.slice()[0].payload(), packet.as_slice());
  assert_eq!(
    batch.slice()[0].headroom(),
    128,
    "the promised headroom survives a rejected runt frame"
  );
  OK
}

#[test]
fn recv_drops_a_gso_frame_with_zero_segment_size() -> Void {
  info!("check a GSO frame with a zero segment size");
  let (ours, peer) = pair();
  let mut queue = LinuxTunQueue::test_queue(ours, true);
  let src: Ipv6Addr = "fd00::1".parse().expect("src");
  let dst: Ipv6Addr = "fd00::2".parse().expect("dst");
  // A zero segment size would make the split divide by zero; the frame must be
  // dropped and the queue must keep working.
  let packet = udp6(src, dst, 1000, 2000, &[0x11_u8; 64]);
  let mut framed = vec![0_u8; nl::VIRTIO_HDR_BYTE];
  framed[1] = nl::GSO_UDP_L4;
  framed[4..6].copy_from_slice(&0_u16.to_ne_bytes());
  framed.extend_from_slice(&packet);
  send_fd(&peer, &framed);
  let good = udp6(src, dst, 3000, 4000, b"after");
  let mut framed = vec![0_u8; nl::VIRTIO_HDR_BYTE];
  framed.extend_from_slice(&good);
  send_fd(&peer, &framed);

  let mut batch = PktBatch::new(PktPool::new());
  let got = block_on(queue.recv_batch(&mut batch)).expect("recv survives");
  assert_eq!(got, 1);
  assert_eq!(batch.slice()[0].payload(), good.as_slice());
  assert_eq!(batch.slice()[0].headroom(), 128);
  OK
}
