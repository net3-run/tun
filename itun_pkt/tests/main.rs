use itun_pkt::{
  DEF_HEADROOM, DEF_TAILROOM, FilterCfg, GroTable, IPV6_HDR_LEN, Ipv6View, PROTO_TCP, PROTO_UDP,
  PktBatch, PktBuf, PktError, PktPool, csum_fold, fill_l4_csum, gso_split, inet_csum,
  ipv6_pseudo_sum, should_keep, wire_ready,
};
use itun_trait::{GsoKind, NetId, PktMeta, TunBatch, TunPkt};
use log::info;

/// TCP ACK flag of the generated segments.
const TCP_FLAG_ACK: u8 = 0x10;

#[ctor::ctor(unsafe)]
fn _log_init() {
  log_init::init();
}

const SRC: [u8; 16] = [
  0x20, 0x01, 0x0d, 0xb8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x01,
];

const DST: [u8; 16] = [
  0x20, 0x01, 0x0d, 0xb8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x02,
];

const TCP_HDR_LEN: usize = 20;

const UDP_HDR_LEN: usize = 8;

fn fill_ipv6(pkt: &mut [u8], next_hdr: u8) {
  pkt[0] = 0x60;
  let payload_len = (pkt.len() - IPV6_HDR_LEN) as u16;
  pkt[4..6].copy_from_slice(&payload_len.to_be_bytes());
  pkt[6] = next_hdr;
  pkt[7] = 64;
  pkt[8..24].copy_from_slice(&SRC);
  pkt[24..40].copy_from_slice(&DST);
}

fn fill_payload(raw: &mut [u8]) {
  for (idx, byte) in raw.iter_mut().enumerate() {
    *byte = (idx % 251) as u8 + 1;
  }
}

fn tcp_packet(data_len: usize, seq: u32) -> Vec<u8> {
  let mut pkt = vec![0u8; IPV6_HDR_LEN + TCP_HDR_LEN + data_len];
  fill_ipv6(&mut pkt, PROTO_TCP);
  let tcp = IPV6_HDR_LEN;
  pkt[tcp..tcp + 2].copy_from_slice(&1234u16.to_be_bytes());
  pkt[tcp + 2..tcp + 4].copy_from_slice(&443u16.to_be_bytes());
  pkt[tcp + 4..tcp + 8].copy_from_slice(&seq.to_be_bytes());
  pkt[tcp + 12] = 5 << 4;
  pkt[tcp + 13] = 0x18;
  fill_payload(&mut pkt[IPV6_HDR_LEN + TCP_HDR_LEN..]);
  assert!(fill_l4_csum(&mut pkt));
  pkt
}

fn udp_packet(data_len: usize) -> Vec<u8> {
  let mut pkt = vec![0u8; IPV6_HDR_LEN + UDP_HDR_LEN + data_len];
  fill_ipv6(&mut pkt, PROTO_UDP);
  let udp = IPV6_HDR_LEN;
  pkt[udp..udp + 2].copy_from_slice(&5353u16.to_be_bytes());
  pkt[udp + 2..udp + 4].copy_from_slice(&53u16.to_be_bytes());
  let udp_len = (UDP_HDR_LEN + data_len) as u16;
  pkt[udp + 4..udp + 6].copy_from_slice(&udp_len.to_be_bytes());
  fill_payload(&mut pkt[IPV6_HDR_LEN + UDP_HDR_LEN..]);
  assert!(fill_l4_csum(&mut pkt));
  pkt
}

/// Builds one TCP segment with explicit flags, source port and payload seed.
fn tcp_seg(data_len: usize, seq: u32, flags: u8, sport: u16, seed: u8) -> Vec<u8> {
  let mut pkt = vec![0u8; IPV6_HDR_LEN + TCP_HDR_LEN + data_len];
  fill_ipv6(&mut pkt, PROTO_TCP);
  let tcp = IPV6_HDR_LEN;
  pkt[tcp..tcp + 2].copy_from_slice(&sport.to_be_bytes());
  pkt[tcp + 2..tcp + 4].copy_from_slice(&443u16.to_be_bytes());
  pkt[tcp + 4..tcp + 8].copy_from_slice(&seq.to_be_bytes());
  pkt[tcp + 12] = 5 << 4;
  pkt[tcp + 13] = flags;
  for (idx, byte) in pkt[IPV6_HDR_LEN + TCP_HDR_LEN..].iter_mut().enumerate() {
    *byte = seed.wrapping_add((idx % 200) as u8);
  }
  assert!(fill_l4_csum(&mut pkt));
  pkt
}

/// Builds one UDP datagram with an explicit source port and payload seed.
fn udp_seg(data_len: usize, sport: u16, seed: u8) -> Vec<u8> {
  let mut pkt = vec![0u8; IPV6_HDR_LEN + UDP_HDR_LEN + data_len];
  fill_ipv6(&mut pkt, PROTO_UDP);
  let udp = IPV6_HDR_LEN;
  pkt[udp..udp + 2].copy_from_slice(&sport.to_be_bytes());
  pkt[udp + 2..udp + 4].copy_from_slice(&53u16.to_be_bytes());
  let udp_len = (UDP_HDR_LEN + data_len) as u16;
  pkt[udp + 4..udp + 6].copy_from_slice(&udp_len.to_be_bytes());
  for (idx, byte) in pkt[IPV6_HDR_LEN + UDP_HDR_LEN..].iter_mut().enumerate() {
    *byte = seed.wrapping_add((idx % 200) as u8);
  }
  assert!(fill_l4_csum(&mut pkt));
  pkt
}

fn csum_ok(pkt: &[u8], proto: u8) -> bool {
  let Some(view) = Ipv6View::parse(pkt) else {
    return false;
  };
  let l4_len = usize::from(view.payload_len());
  let mut acc = ipv6_pseudo_sum(&view.src(), &view.dst(), view.payload_len(), proto);
  acc = inet_csum(&pkt[IPV6_HDR_LEN..IPV6_HDR_LEN + l4_len], acc);
  csum_fold(acc) == u16::MAX
}

fn packet_in(pool: &PktPool, raw: &[u8], meta: PktMeta) -> PktBuf {
  let mut pkt = pool
    .alloc_one(DEF_HEADROOM, DEF_TAILROOM, raw.len())
    .expect("pool allocates one packet");
  assert!(pkt.push_tail(raw.len()));
  pkt.payload_mut().copy_from_slice(raw);
  pkt.set_meta(meta);
  pkt
}

#[test]
fn head_and_tail_edits_keep_the_block() {
  let pool = PktPool::new();
  let mut pkt = pool
    .alloc_one(DEF_HEADROOM, DEF_TAILROOM, 1400)
    .expect("one block fits");
  assert_eq!(pkt.headroom(), DEF_HEADROOM);
  assert!(pkt.tailroom() >= DEF_TAILROOM);
  let base = pkt.raw_buf_mut().as_ptr();

  pkt.spare_tail_mut(4).expect("tail spare")[..].copy_from_slice(&[1, 2, 3, 4]);
  assert!(pkt.push_tail(4));
  assert_eq!(pkt.payload(), &[1, 2, 3, 4]);

  pkt.spare_head_mut(2).expect("head spare")[..].copy_from_slice(&[8, 9]);
  assert!(pkt.push_head(2));
  assert_eq!(pkt.payload(), &[8, 9, 1, 2, 3, 4]);
  assert_eq!(pkt.headroom(), DEF_HEADROOM - 2);
  assert_eq!(pkt.raw_buf_mut().as_ptr(), base);

  assert!(pkt.set_payload_len(3));
  assert_eq!(pkt.payload(), &[8, 9, 1]);
  assert!(pkt.pull_head(1));
  assert_eq!(pkt.payload(), &[9, 1]);
  assert!(pkt.pull_tail(1));
  assert_eq!(pkt.payload(), &[9]);
  assert_eq!(pkt.raw_buf_mut().as_ptr(), base);

  assert!(!pkt.pull_tail(2));
  let room = pkt.tailroom();
  assert!(pkt.push_tail(room));
  assert!(!pkt.push_tail(1));
  let too_much_head = pkt.headroom() + 1;
  let too_much_tail = pkt.tailroom() + 1;
  assert!(pkt.spare_head_mut(too_much_head).is_none());
  assert!(pkt.spare_tail_mut(too_much_tail).is_none());
}

#[test]
fn ipv6_view_and_filter() {
  let raw = tcp_packet(120, 7);
  let view = Ipv6View::parse(&raw).expect("valid fixed header");
  assert_eq!(view.src(), SRC);
  assert_eq!(view.dst(), DST);
  assert_eq!(view.next_hdr(), PROTO_TCP);
  assert_eq!(usize::from(view.payload_len()), raw.len() - IPV6_HDR_LEN);
  assert_eq!(view.src_port(), Some(1234));
  assert_eq!(view.dst_port(), Some(443));

  let mut same_flow = tcp_packet(240, 99);
  same_flow[7] = 17;
  assert_eq!(
    view.flow_hash(),
    Ipv6View::parse(&same_flow)
      .expect("same flow across payload_len and hop_limit")
      .flow_hash()
  );

  let diff_port = tcp_seg(120, 7, 0x18, 4321, 1);
  assert_ne!(
    view.flow_hash(),
    Ipv6View::parse(&diff_port)
      .expect("different source port")
      .flow_hash()
  );

  let cfg = FilterCfg::strict();
  assert!(should_keep(&raw, cfg));
  assert!(!should_keep(&[0x45; IPV6_HDR_LEN], cfg));

  let mut link_local = tcp_packet(0, 1);
  link_local[24..40].copy_from_slice(&[0xfe, 0x80, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1]);
  assert!(!should_keep(&link_local, cfg));
  assert!(should_keep(&link_local, FilterCfg::default()));

  let mut multicast = tcp_packet(0, 1);
  multicast[24] = 0xff;
  multicast[25] = 0x02;
  assert!(!should_keep(&multicast, cfg));
}

#[test]
fn checksums_verify_and_repeat() {
  let tcp = tcp_packet(300, 1);
  assert!(csum_ok(&tcp, PROTO_TCP));
  let mut again = tcp.clone();
  assert!(fill_l4_csum(&mut again));
  assert_eq!(again, tcp);

  let udp = udp_packet(300);
  assert!(csum_ok(&udp, PROTO_UDP));
  let mut again = udp.clone();
  assert!(fill_l4_csum(&mut again));
  assert_eq!(again, udp);
}

#[test]
fn tcp_gso_split_and_gro_roundtrip() {
  let raw = tcp_packet(3500, 1000);
  let pool = PktPool::new();
  let meta = PktMeta {
    gso_kind: GsoKind::TcpV6,
    gso_size: 1000,
    net_id: NetId(9),
    flow_hash: 0x1234_5678,
    ..PktMeta::default()
  };
  let src = packet_in(&pool, &raw, meta);
  let mut batch = PktBatch::new(pool);

  let seg_cnt = gso_split(&src, &mut batch).expect("split succeeds");
  assert_eq!(seg_cnt, 4);
  for seg in batch.slice() {
    assert_eq!(seg.meta().net_id, NetId(9));
    assert_eq!(seg.meta().flow_hash, 0x1234_5678);
    assert_eq!(seg.meta().gso_kind, GsoKind::None);
    assert!(csum_ok(seg.payload(), PROTO_TCP));
  }

  let mut gro = GroTable::new();
  let merged = gro.coalesce(&mut batch).expect("coalesce succeeds");
  assert_eq!(merged, seg_cnt - 1);
  assert_eq!(batch.len(), 1);
  assert_eq!(batch.slice()[0].payload(), raw.as_slice());
  assert_eq!(batch.slice()[0].meta().net_id, NetId(9));
  assert_eq!(batch.slice()[0].meta().flow_hash, 0x1234_5678);
  assert_eq!(batch.slice()[0].meta().gso_kind, GsoKind::TcpV6);
  assert_eq!(batch.slice()[0].meta().gso_size, 1000);
}

#[test]
fn tcp_gro_merges_a_batch_whose_first_segment_carries_psh() {
  let raw = tcp_packet(3500, 1000);
  let pool = PktPool::new();
  let meta = PktMeta {
    gso_kind: GsoKind::TcpV6,
    gso_size: 1000,
    ..PktMeta::default()
  };
  let src = packet_in(&pool, &raw, meta);
  let mut batch = PktBatch::new(pool);
  assert_eq!(gso_split(&src, &mut batch).expect("split"), 4);
  // A write boundary marks every queued frame with PSH on localhost-style
  // traffic; the first segment carrying it must not stop coalescing.
  for seg in batch.slice_mut() {
    seg.payload_mut()[IPV6_HDR_LEN + 13] |= 0x08;
    assert!(fill_l4_csum(seg.payload_mut()));
  }
  let mut gro = GroTable::new();
  assert_eq!(gro.coalesce(&mut batch).expect("coalesce"), 3);
  assert_eq!(batch.len(), 1);
  assert_eq!(batch.slice()[0].meta().gso_kind, GsoKind::TcpV6);
  assert_ne!(batch.slice()[0].payload()[IPV6_HDR_LEN + 13] & 0x08, 0);
}

#[test]
fn udp_gso_split_and_gro_roundtrip() {
  let raw = udp_packet(2600);
  let pool = PktPool::new();
  let meta = PktMeta {
    gso_kind: GsoKind::UdpV6,
    gso_size: 800,
    net_id: NetId(3),
    flow_hash: 0x0bad_f00d,
    ..PktMeta::default()
  };
  let src = packet_in(&pool, &raw, meta);
  let mut batch = PktBatch::new(pool);

  let seg_cnt = gso_split(&src, &mut batch).expect("split succeeds");
  assert_eq!(seg_cnt, 4);
  for seg in batch.slice() {
    assert_eq!(seg.meta().net_id, NetId(3));
    assert!(csum_ok(seg.payload(), PROTO_UDP));
  }

  let mut gro = GroTable::new();
  let merged = gro.coalesce(&mut batch).expect("coalesce succeeds");
  assert_eq!(merged, seg_cnt - 1);
  assert_eq!(batch.len(), 1);
  assert_eq!(batch.slice()[0].payload(), raw.as_slice());
  assert_eq!(batch.slice()[0].meta().gso_kind, GsoKind::UdpV6);
}

#[test]
fn gso_split_refuses_an_amplifying_descriptor() {
  let raw = udp_packet(4000);
  let pool = PktPool::new();
  let meta = PktMeta {
    gso_kind: GsoKind::UdpV6,
    gso_size: 1,
    ..PktMeta::default()
  };
  let src = packet_in(&pool, &raw, meta);
  let mut batch = PktBatch::new(pool);
  assert!(matches!(
    gso_split(&src, &mut batch),
    Err(PktError::TooMany)
  ));
  assert!(batch.is_empty(), "a refused split must not leave segments");
}

#[test]
fn udp_gro_never_exceeds_the_kernel_segment_cap() {
  let raw = udp_packet(640);
  let pool = PktPool::new();
  let meta = PktMeta {
    gso_kind: GsoKind::UdpV6,
    gso_size: 8,
    ..PktMeta::default()
  };
  let src = packet_in(&pool, &raw, meta);
  let mut batch = PktBatch::new(pool);
  let seg_cnt = gso_split(&src, &mut batch).expect("split succeeds");
  assert_eq!(seg_cnt, 80);

  let mut gro = GroTable::new();
  let merged = gro.coalesce(&mut batch).expect("coalesce succeeds");
  assert!(merged < seg_cnt);
  // The kernel rejects a UDP super-packet past 64 segments, so the flow is
  // split into several aggregates instead of one over-long one.
  assert_eq!(batch.len(), 2);
  for pkt in batch.slice() {
    let meta = pkt.meta();
    assert_eq!(meta.gso_kind, GsoKind::UdpV6);
    assert!(pkt.payload().len() - IPV6_HDR_LEN - UDP_HDR_LEN <= usize::from(meta.gso_size) * 64);
  }
}

#[test]
fn a_failed_echo_swap_leaves_the_packet_untouched() {
  use itun_pkt::echo_swap;
  let raw = udp_packet(24);
  // The UDP length field is made to disagree with the IPv6 header, which the
  // checksum step rejects only after the addresses and ports were swapped, so
  // this is exactly where a partial edit would show.
  let mut broken = raw.clone();
  broken[IPV6_HDR_LEN + 4..IPV6_HDR_LEN + 6].copy_from_slice(&9_u16.to_be_bytes());
  let before = broken.clone();
  assert!(!echo_swap(&mut broken), "a broken length must be rejected");
  assert_eq!(broken, before, "a rejected swap must not touch the packet");
}

#[test]
fn wire_ready_rewrites_offloaded_packets_in_place() {
  let pool = PktPool::new();
  let plain_raw = udp_packet(40);
  let super_raw = udp_packet(2600);
  let partial_raw = udp_packet(40);
  let plain = packet_in(&pool, &plain_raw, PktMeta::default());
  let super_pkt = packet_in(
    &pool,
    &super_raw,
    PktMeta {
      gso_kind: GsoKind::UdpV6,
      gso_size: 800,
      ..PktMeta::default()
    },
  );
  // A packet whose checksum field holds only the pseudo-header sum is the
  // shape a backend without checksum offload has to finish.
  let mut partial = packet_in(
    &pool,
    &partial_raw,
    PktMeta {
      needs_csum: true,
      csum_start: IPV6_HDR_LEN as u16,
      csum_offset: 6,
      ..PktMeta::default()
    },
  );
  let pseudo = ipv6_pseudo_sum(
    &SRC,
    &DST,
    (partial_raw.len() - IPV6_HDR_LEN) as u16,
    PROTO_UDP,
  );
  partial.payload_mut()[IPV6_HDR_LEN + 6..IPV6_HDR_LEN + 8]
    .copy_from_slice(&csum_fold(pseudo).to_be_bytes());

  let mut batch = PktBatch::new(pool.clone());
  batch.push(plain);
  batch.push(super_pkt);
  batch.push(partial);
  wire_ready(&mut batch, DEF_HEADROOM, DEF_TAILROOM);

  // The plain packet keeps its slot, the super-packet becomes four segments in
  // its original place, and the partial checksum is now complete.
  assert_eq!(batch.len(), 6);
  assert_eq!(batch.slice()[0].payload(), plain_raw.as_slice());
  for seg in &batch.slice()[1..5] {
    assert_eq!(seg.meta().gso_kind, GsoKind::None);
    assert!(csum_ok(seg.payload(), PROTO_UDP));
  }
  let last = batch.slice()[5].meta();
  assert!(!last.needs_csum);
  assert_eq!(last.csum_start, 0);
  assert!(csum_ok(batch.slice()[5].payload(), PROTO_UDP));
  assert_eq!(batch.slice()[5].payload(), partial_raw.as_slice());
}

#[test]
fn wire_ready_keeps_a_header_only_super_packet() {
  let pool = PktPool::new();
  // A pure ACK: headers only, no payload, still described as a GSO segment.
  let raw = tcp_packet(0, 7);
  let mut batch = PktBatch::new(pool.clone());
  batch.push(packet_in(
    &pool,
    &raw,
    PktMeta {
      gso_kind: GsoKind::TcpV6,
      gso_size: 1000,
      ..PktMeta::default()
    },
  ));
  wire_ready(&mut batch, DEF_HEADROOM, DEF_TAILROOM);
  // It has to reach the wire as one ordinary packet, not disappear.
  assert_eq!(batch.len(), 1);
  let pkt = &batch.slice()[0];
  assert_eq!(pkt.payload(), raw.as_slice());
  assert_eq!(pkt.meta().gso_kind, GsoKind::None);
  assert_eq!(pkt.meta().gso_size, 0);
  assert!(csum_ok(pkt.payload(), PROTO_TCP));
}

#[test]
fn wire_ready_is_a_no_op_without_offload() {
  let pool = PktPool::new();
  let raw = udp_packet(20);
  let mut batch = PktBatch::new(pool.clone());
  batch.push(packet_in(&pool, &raw, PktMeta::default()));
  batch.push(packet_in(&pool, &raw, PktMeta::default()));
  wire_ready(&mut batch, DEF_HEADROOM, DEF_TAILROOM);
  assert_eq!(batch.len(), 2);
  assert_eq!(batch.slice()[0].payload(), raw.as_slice());
}

#[test]
fn wire_ready_drops_an_unfixable_packet_and_keeps_the_rest() {
  let pool = PktPool::new();
  let raw = udp_packet(400);
  let mut batch = PktBatch::new(pool.clone());
  batch.push(packet_in(&pool, &raw, PktMeta::default()));
  // A zero segment size names no segment length, so the packet can never reach
  // the wire; it leaves the batch while its neighbours stay in order.
  batch.push(packet_in(
    &pool,
    &raw,
    PktMeta {
      gso_kind: GsoKind::UdpV6,
      gso_size: 0,
      ..PktMeta::default()
    },
  ));
  batch.push(packet_in(&pool, &raw, PktMeta::default()));
  wire_ready(&mut batch, DEF_HEADROOM, DEF_TAILROOM);
  assert_eq!(batch.len(), 2);
  assert_eq!(batch.slice()[0].payload(), raw.as_slice());
  assert_eq!(batch.slice()[1].payload(), raw.as_slice());
}

#[test]
fn batch_moves_packets_in_order() {
  let pool = PktPool::new();
  let mut batch = PktBatch::new(pool.clone());
  for idx in 0..3u8 {
    let mut pkt = batch
      .alloc_one(DEF_HEADROOM, DEF_TAILROOM, 8)
      .expect("one block fits");
    assert!(pkt.push_tail(1));
    pkt.payload_mut()[0] = idx;
    batch.push(pkt);
  }
  assert_eq!(batch.len(), 3);
  let order = batch
    .slice()
    .iter()
    .map(|pkt| pkt.payload()[0])
    .collect::<Vec<_>>();
  assert_eq!(order, [0, 1, 2]);
  assert_eq!(batch.pop().expect("last packet").payload()[0], 2);
  assert_eq!(batch.len(), 2);

  let mut src = PktBatch::new(PktPool::new());
  for idx in 0..5u8 {
    let mut pkt = src
      .alloc_one(DEF_HEADROOM, DEF_TAILROOM, 8)
      .expect("one block fits");
    assert!(pkt.put_payload(&[idx]));
    src.push(pkt);
  }
  src.drop_front(0);
  assert_eq!(src.len(), 5);
  src.drop_front(2);
  assert_eq!(
    src
      .slice()
      .iter()
      .map(|pkt| pkt.payload()[0])
      .collect::<Vec<_>>(),
    [2, 3, 4]
  );
  src.drop_front(1);
  assert_eq!(
    src
      .slice()
      .iter()
      .map(|pkt| pkt.payload()[0])
      .collect::<Vec<_>>(),
    [3, 4]
  );
  src.drop_front(99);
  assert!(src.is_empty());
}

#[test]
fn trim_idle_reports_released_arena() {
  let pool = PktPool::new();
  {
    let pkt = pool
      .alloc_one(DEF_HEADROOM, DEF_TAILROOM, 1500)
      .expect("one block fits");
    info!("held packet of {} bytes", pkt.cap());
  }
  assert_eq!(pool.trim_idle_rss(1_000_000_000), 0);
  assert_eq!(pool.trim_idle_rss(2_000_000_000), 1);
}

#[test]
fn edges_are_initialized_only_when_exposed() {
  let pool = PktPool::new();
  let mut pkt = pool
    .alloc_one(DEF_HEADROOM, DEF_TAILROOM, 128)
    .expect("one block fits");
  assert!(pkt.payload().is_empty());

  // Spare windows and length changes read as zero before any write.
  assert!(
    pkt
      .spare_head_mut(6)
      .expect("head spare")
      .iter()
      .all(|&b| b == 0)
  );
  assert!(
    pkt
      .spare_tail_mut(5)
      .expect("tail spare")
      .iter()
      .all(|&b| b == 0)
  );
  assert!(pkt.set_payload_len(7));
  assert_eq!(pkt.payload(), &[0u8; 7]);
  assert!(pkt.pull_head(7));
  assert!(pkt.push_tail(3));
  assert_eq!(pkt.payload(), &[0u8; 3]);

  // A raw view covers the whole block, including both reservations.
  let cap = pkt.cap();
  assert_eq!(pkt.raw_buf_mut().len(), cap);
  assert!(pkt.raw_buf_mut().iter().all(|&b| b == 0));

  // `put_payload` appends without a clear pass and later tail growth still
  // reads as zero.
  assert!(pkt.set_payload_len(0));
  assert!(pkt.put_payload(&[1, 2, 3]));
  assert!(pkt.put_payload(&[4, 5]));
  assert_eq!(pkt.payload(), &[1, 2, 3, 4, 5]);
  assert!(pkt.push_tail(2));
  assert_eq!(pkt.payload(), &[1, 2, 3, 4, 5, 0, 0]);

  // A copy that cannot fit leaves the payload untouched.
  let too_long = vec![0xFFu8; cap + 1];
  assert!(!pkt.put_payload(&too_long));
  assert_eq!(pkt.payload(), &[1, 2, 3, 4, 5, 0, 0]);
}

#[test]
fn rx_commit_exposes_kernel_bytes_without_clearing() {
  let pool = PktPool::new();
  let mut pkt = pool
    .alloc_one(DEF_HEADROOM, DEF_TAILROOM, 128)
    .expect("one block fits");
  let prefix = 4;
  let cap = pkt.cap();
  {
    let view = pkt.rx_buf_mut(prefix).expect("headroom covers the prefix");
    assert_eq!(view.len(), cap - (DEF_HEADROOM - prefix));
    for (idx, slot) in view[..20].iter_mut().enumerate() {
      slot.write((idx as u8) + 1);
    }
  }
  // SAFETY: the loop above initialized exactly the 20 committed bytes.
  assert!(unsafe { pkt.commit_rx(prefix, 20) });
  assert_eq!(pkt.headroom(), DEF_HEADROOM - prefix);
  assert_eq!(pkt.payload(), (1..=20u8).collect::<Vec<_>>().as_slice());

  // Out-of-range requests are rejected without touching the packet.
  assert!(pkt.rx_buf_mut(DEF_HEADROOM + 1).is_none());
  // SAFETY: rejected commits never trust the reported bytes.
  assert!(!unsafe { pkt.commit_rx(0, cap + 1) });
  assert_eq!(pkt.payload().len(), 20);
}

#[test]
fn gro_handles_interleaved_and_discontinuous_streams() {
  let pool = PktPool::new();
  let meta = PktMeta {
    net_id: NetId(7),
    ..PktMeta::default()
  };
  let a1 = tcp_seg(100, 1000, 0x10, 1111, 1);
  let a2 = tcp_seg(100, 1100, 0x18, 1111, 2);
  let a3 = tcp_seg(100, 5000, 0x10, 1111, 3);
  let a4 = tcp_seg(100, 5100, 0x18, 1111, 4);
  let b1 = tcp_seg(80, 7000, 0x10, 2222, 5);
  let b2 = tcp_seg(80, 7080, 0x18, 2222, 6);

  let mut batch = PktBatch::new(pool.clone());
  for raw in [&a1, &b1, &a2, &b2, &a3, &a4] {
    batch.push(packet_in(&pool, raw, meta));
  }

  let merged = GroTable::new()
    .coalesce(&mut batch)
    .expect("coalesce succeeds");
  // A2 joins A1, B2 joins B1, A4 joins A3; the sequence gap keeps A3 apart.
  assert_eq!(merged, 3);
  assert_eq!(batch.len(), 3);

  let agg_a = &batch.slice()[0];
  assert_eq!(agg_a.payload().len(), IPV6_HDR_LEN + TCP_HDR_LEN + 200);
  assert_eq!(
    &agg_a.payload()[IPV6_HDR_LEN + TCP_HDR_LEN..][..100],
    &a1[IPV6_HDR_LEN + TCP_HDR_LEN..]
  );
  assert_eq!(
    &agg_a.payload()[IPV6_HDR_LEN + TCP_HDR_LEN + 100..],
    &a2[IPV6_HDR_LEN + TCP_HDR_LEN..]
  );
  assert_eq!(
    u16::from_be_bytes([agg_a.payload()[4], agg_a.payload()[5]]),
    220
  );
  assert_eq!(agg_a.payload()[IPV6_HDR_LEN + 13], 0x18);
  assert_eq!(agg_a.meta().gso_kind, GsoKind::TcpV6);
  assert_eq!(agg_a.meta().gso_size, 100);
  assert_eq!(agg_a.meta().net_id, NetId(7));
  assert!(csum_ok(agg_a.payload(), PROTO_TCP));

  let agg_b = &batch.slice()[1];
  assert_eq!(agg_b.payload().len(), IPV6_HDR_LEN + TCP_HDR_LEN + 160);
  assert_eq!(agg_b.meta().gso_size, 80);
  assert!(csum_ok(agg_b.payload(), PROTO_TCP));

  let agg_a2 = &batch.slice()[2];
  assert_eq!(agg_a2.payload().len(), IPV6_HDR_LEN + TCP_HDR_LEN + 200);
  assert_eq!(
    u32::from_be_bytes(
      agg_a2.payload()[IPV6_HDR_LEN + 4..IPV6_HDR_LEN + 8]
        .try_into()
        .unwrap()
    ),
    5000
  );
  assert!(csum_ok(agg_a2.payload(), PROTO_TCP));
}

#[test]
fn gro_interleaves_two_udp_flows_and_rebuilds_each_checksum() {
  let pool = PktPool::new();
  let meta = PktMeta::default();
  let p1 = udp_seg(100, 1111, 1);
  let q1 = udp_seg(50, 2222, 2);
  let p2 = udp_seg(100, 1111, 3);
  let q2 = udp_seg(50, 2222, 4);

  let mut batch = PktBatch::new(pool.clone());
  for raw in [&p1, &q1, &p2, &q2] {
    batch.push(packet_in(&pool, raw, meta));
  }

  let merged = GroTable::new()
    .coalesce(&mut batch)
    .expect("coalesce succeeds");
  assert_eq!(merged, 2);
  assert_eq!(batch.len(), 2);

  let agg_p = &batch.slice()[0];
  assert_eq!(agg_p.payload().len(), IPV6_HDR_LEN + UDP_HDR_LEN + 200);
  assert_eq!(
    u16::from_be_bytes([
      agg_p.payload()[IPV6_HDR_LEN + 4],
      agg_p.payload()[IPV6_HDR_LEN + 5]
    ]),
    208
  );
  assert_eq!(agg_p.meta().gso_kind, GsoKind::UdpV6);
  assert!(csum_ok(agg_p.payload(), PROTO_UDP));

  let agg_q = &batch.slice()[1];
  assert_eq!(agg_q.payload().len(), IPV6_HDR_LEN + UDP_HDR_LEN + 100);
  assert!(csum_ok(agg_q.payload(), PROTO_UDP));
}

#[test]
fn gro_starts_a_fresh_aggregate_past_the_ipv6_length_bound() {
  let pool = PktPool::new();
  let meta = PktMeta::default();
  // Fifty 1400-byte datagrams of one flow exceed the 16-bit IPv6 payload
  // length, so the walk must roll into a second aggregate instead of failing.
  let raw = udp_seg(1400, 3333, 7);
  let mut batch = PktBatch::with_capacity(pool.clone(), 50);
  for _ in 0..50 {
    batch.push(packet_in(&pool, &raw, meta));
  }
  let merged = GroTable::new()
    .coalesce(&mut batch)
    .expect("the bound opens a new aggregate instead of erroring");
  assert_eq!(merged, 48);
  // Every aggregate stays within the IPv6 payload bound and checksums rebuild.
  for pkt in batch.slice() {
    assert!(pkt.payload().len() - IPV6_HDR_LEN <= u16::MAX as usize);
    assert!(csum_ok(pkt.payload(), PROTO_UDP));
  }
  // 50 * 1400 fits 46 per aggregate, so the roll produces exactly two heads.
  assert_eq!(batch.len(), 2);
}

#[test]
fn gro_tcp_also_flushes_at_the_pool_block_bound() {
  let pool = PktPool::new();
  let meta = PktMeta::default();
  // Adjacent ACK segments of one stream exceed the 16-bit payload length, so
  // the TCP path must roll into a second aggregate exactly like UDP.
  let mut batch = PktBatch::with_capacity(pool.clone(), 50);
  for idx in 0..50 {
    let raw = tcp_seg(1400, (idx * 1400) as u32, TCP_FLAG_ACK, 6666, 3);
    batch.push(packet_in(&pool, &raw, meta));
  }
  let merged = GroTable::new()
    .coalesce(&mut batch)
    .expect("the bound opens a new aggregate instead of erroring");
  assert_eq!(merged, 48);
  assert_eq!(batch.len(), 2);
  for pkt in batch.slice() {
    assert!(pkt.payload().len() - IPV6_HDR_LEN <= u16::MAX as usize);
    assert!(csum_ok(pkt.payload(), PROTO_TCP));
  }
}

#[test]
fn gro_can_gate_udp_merging_for_kernels_without_uso() {
  let pool = PktPool::new();
  let meta = PktMeta::default();
  let raw = udp_seg(200, 4444, 9);
  let mut batch = PktBatch::new(pool.clone());
  for _ in 0..3 {
    batch.push(packet_in(&pool, &raw, meta));
  }
  let merged = GroTable::new()
    .coalesce_with(&mut batch, false)
    .expect("gated coalesce succeeds");
  assert_eq!(merged, 0);
  assert_eq!(batch.len(), 3);
  // The same batch merges fully once UDP coalescing is enabled again.
  let merged = GroTable::new()
    .coalesce_with(&mut batch, true)
    .expect("enabled coalesce succeeds");
  assert_eq!(merged, 2);
  assert_eq!(batch.len(), 1);
}

#[test]
fn gro_rejects_a_corrupt_appended_segment() {
  let pool = PktPool::new();
  let meta = PktMeta::default();
  let first = tcp_seg(100, 4000, 0x10, 3333, 1);
  let mut corrupt = tcp_seg(100, 4100, 0x18, 3333, 2);
  corrupt[IPV6_HDR_LEN + TCP_HDR_LEN] ^= 0xff;

  let mut batch = PktBatch::new(pool.clone());
  batch.push(packet_in(&pool, &first, meta));
  batch.push(packet_in(&pool, &corrupt, meta));

  let merged = GroTable::new()
    .coalesce(&mut batch)
    .expect("coalesce succeeds");
  assert_eq!(merged, 0);
  assert_eq!(batch.len(), 2);
  assert_eq!(batch.slice()[0].payload(), first.as_slice());
  assert_eq!(batch.slice()[1].payload(), corrupt.as_slice());
}

/// Patches the acknowledgment number of a built segment and refreshes the
/// checksum, mirroring what a real stack sends when reverse-direction data
/// advances the acknowledgement between two segments of one burst.
fn with_ack_seq(mut pkt: Vec<u8>, ack_seq: u32) -> Vec<u8> {
  pkt[IPV6_HDR_LEN + 8..IPV6_HDR_LEN + 12].copy_from_slice(&ack_seq.to_be_bytes());
  assert!(fill_l4_csum(&mut pkt));
  pkt
}

#[test]
fn gro_flushes_when_ack_seq_or_window_differs() {
  // Linux `tcp_gro_receive` flushes unless the flag word outside FIN|PSH and
  // `ack_seq` match: the aggregate keeps only the head's copy of both, so
  // merging a tail would silently drop its acknowledgement or window update.
  let pool = PktPool::new();
  let meta = PktMeta::default();
  let mut batch = PktBatch::new(pool.clone());
  batch.push(packet_in(
    &pool,
    &with_ack_seq(tcp_seg(100, 1000, 0x10, 3333, 1), 100),
    meta,
  ));
  batch.push(packet_in(
    &pool,
    &with_ack_seq(tcp_seg(100, 1100, 0x10, 3333, 1), 200),
    meta,
  ));

  let merged = GroTable::new()
    .coalesce(&mut batch)
    .expect("coalesce succeeds");
  assert_eq!(merged, 0);
  assert_eq!(batch.len(), 2);

  // The same holds for a tail advertising a different receive window.
  let mut tail = tcp_seg(100, 1100, 0x10, 3333, 1);
  tail[IPV6_HDR_LEN + 14..IPV6_HDR_LEN + 16].copy_from_slice(&1000u16.to_be_bytes());
  assert!(fill_l4_csum(&mut tail));
  let mut batch = PktBatch::new(pool.clone());
  batch.push(packet_in(&pool, &tcp_seg(100, 1000, 0x10, 3333, 1), meta));
  batch.push(packet_in(&pool, &tail, meta));

  let merged = GroTable::new()
    .coalesce(&mut batch)
    .expect("coalesce succeeds");
  assert_eq!(merged, 0);
  assert_eq!(batch.len(), 2);
}

#[test]
fn csum_matches_reference_across_lengths_and_odd_gro_roundtrip() {
  for len in (0..=260).chain([1500]) {
    let mut pkt = tcp_seg(len, 100, 0x10, 4444, (len & 0xff) as u8);
    assert!(fill_l4_csum(&mut pkt));
    assert!(csum_ok(&pkt, PROTO_TCP), "tcp len={len}");
    let mut upkt = udp_seg(len, 5555, (len & 0xff) as u8);
    assert!(fill_l4_csum(&mut upkt));
    assert!(csum_ok(&upkt, PROTO_UDP), "udp len={len}");
  }

  let pool = PktPool::new();
  let meta = PktMeta::default();
  let odd_size = 101;
  let mut batch = PktBatch::new(pool.clone());
  for idx in 0..4 {
    let raw = tcp_seg(
      odd_size,
      1000 + (idx * odd_size) as u32,
      0x10,
      7777,
      idx as u8,
    );
    batch.push(packet_in(&pool, &raw, meta));
  }
  let mut gro = GroTable::new();
  assert_eq!(gro.coalesce(&mut batch).expect("odd gro"), 3);
  assert_eq!(batch.len(), 1);
  assert!(csum_ok(batch.slice()[0].payload(), PROTO_TCP));

  let mut split = PktBatch::new(pool.clone());
  assert_eq!(
    gso_split(&batch.slice()[0], &mut split).expect("odd gso"),
    4
  );
  for seg in split.slice() {
    assert!(csum_ok(seg.payload(), PROTO_TCP));
  }

  let mut buf_pkt = pool
    .alloc_one(DEF_HEADROOM, DEF_TAILROOM, 64)
    .expect("alloc");
  // The spare window reads as zero before the head pointer claims it.
  assert!(
    buf_pkt
      .spare_head_mut(DEF_HEADROOM)
      .expect("spare")
      .iter()
      .all(|&b| b == 0)
  );
  assert!(buf_pkt.push_head(10));
  assert_eq!(buf_pkt.payload(), &[0u8; 10]);
  assert!(!buf_pkt.push_head(DEF_HEADROOM));

  assert_eq!(split.drain_prefix(2).count(), 2);
  assert_eq!(split.len(), 2);
  assert_eq!(split.drain().count(), 2);
  assert!(split.is_empty());
}

#[test]
fn gro_flushes_at_the_pool_block_bound_instead_of_failing() {
  // 45 full segments of 1440 bytes pass the 16-bit length bound once a short
  // tail segment of 600 bytes arrives (45 * 1440 + 600 = 65400 <= 65535), but
  // the merged aggregate no longer fits the 64 KiB pool block with its
  // reservations. The merge must flush and start a fresh aggregate instead of
  // failing the whole batch.
  let pool = PktPool::new();
  let meta = PktMeta {
    net_id: NetId(7),
    ..PktMeta::default()
  };
  let mut batch = PktBatch::new(pool.clone());
  let mut seq = 1000_u32;
  for idx in 0..45 {
    batch.push(packet_in(
      &pool,
      &tcp_seg(1440, seq, 0x10, 1111, idx as u8 + 1),
      meta,
    ));
    seq += 1440;
  }
  let tail = tcp_seg(600, seq, 0x10, 1111, 46);
  batch.push(packet_in(&pool, &tail, meta));

  let merged = GroTable::new()
    .coalesce(&mut batch)
    .expect("the block bound flushes, it never fails");
  assert_eq!(
    batch.len(),
    2,
    "one full aggregate plus the fresh tail head"
  );
  assert_eq!(merged, 44);
  let agg = &batch.slice()[0];
  assert_eq!(agg.payload().len(), IPV6_HDR_LEN + TCP_HDR_LEN + 45 * 1440);
  assert!(csum_ok(agg.payload(), PROTO_TCP));
  assert!(csum_ok(batch.slice()[1].payload(), PROTO_TCP));
}

#[test]
fn gso_split_reports_every_bad_descriptor() {
  let pool = PktPool::new();
  let mut batch = PktBatch::new(pool.clone());
  let raw = tcp_seg(200, 1000, 0x10, 1111, 1);

  // A packet without a descriptor is not a segmentation request.
  let not_gso = packet_in(&pool, &raw, PktMeta::default());
  let mut out = PktBatch::new(PktPool::new());
  assert!(matches!(
    gso_split(&not_gso, &mut out).expect_err("no descriptor"),
    PktError::NotGso
  ));
  assert!(out.is_empty());

  // A zero gso_size names no segment length and fails the descriptor.
  let mut pkt = packet_in(&pool, &raw, PktMeta::default());
  pkt.set_meta(PktMeta {
    gso_kind: GsoKind::TcpV6,
    gso_size: 0,
    ..PktMeta::default()
  });
  batch.push(pkt);
  let mut out = PktBatch::new(PktPool::new());
  assert!(matches!(
    gso_split(&batch.pop().expect("pkt"), &mut out).expect_err("bad descriptor"),
    PktError::BadGsoSize
  ));

  // A packet without an offload descriptor is not a segmentation request.
  let plain = packet_in(&pool, &raw, PktMeta::default());
  batch.push(plain);
  let mut out = PktBatch::new(PktPool::new());
  assert!(matches!(
    gso_split(&batch.pop().expect("pkt"), &mut out).expect_err("no descriptor"),
    PktError::NotGso
  ));
}

#[test]
fn gro_keeps_unparseable_packets_in_place() {
  // A batch mixing same-flow segments with a non-IPv6 packet: the noise
  // packet survives untouched while the flow still merges.
  let pool = PktPool::new();
  let meta = PktMeta {
    net_id: NetId(7),
    ..PktMeta::default()
  };
  let a1 = tcp_seg(100, 1000, 0x10, 1111, 1);
  let a2 = tcp_seg(100, 1100, 0x18, 1111, 2);
  let mut batch = PktBatch::new(pool.clone());
  batch.push(packet_in(&pool, &a1, meta));
  batch.push(packet_in(&pool, &[0x45, 0u8, 0x60], meta));
  batch.push(packet_in(&pool, &a2, meta));

  let merged = GroTable::new()
    .coalesce(&mut batch)
    .expect("coalesce succeeds");
  assert_eq!(merged, 1);
  assert_eq!(batch.len(), 2);
  // The compaction pass puts surviving aggregates first and the noise packet
  // last; both contents stay untouched.
  let agg = &batch.slice()[0];
  assert_eq!(agg.payload().len(), IPV6_HDR_LEN + TCP_HDR_LEN + 200);
  assert!(csum_ok(agg.payload(), PROTO_TCP));
  let noise = &batch.slice()[1];
  assert_eq!(noise.payload(), &[0x45, 0, 0x60]);
}

#[test]
fn gro_never_treats_a_gso_super_packet_as_an_aggregate_head() {
  // A super-packet's transport payload is one burst, so using it as an
  // aggregate head would advertise a segment size equal to the whole burst.
  let pool = PktPool::new();
  let meta = PktMeta {
    net_id: NetId(7),
    ..PktMeta::default()
  };
  let super_pkt = tcp_seg(1200, 1000, 0x10, 1111, 1);
  let follow = tcp_seg(100, 2200, 0x10, 1111, 2);
  let mut batch = PktBatch::new(pool.clone());
  let mut head = packet_in(&pool, &super_pkt, meta);
  head.set_meta(PktMeta {
    gso_kind: GsoKind::TcpV6,
    gso_size: 1200,
    ..meta
  });
  batch.push(head);
  batch.push(packet_in(&pool, &follow, meta));

  let merged = GroTable::new()
    .coalesce(&mut batch)
    .expect("coalesce succeeds");
  assert_eq!(
    merged, 0,
    "a segmented packet is never a coalescing candidate"
  );
  assert_eq!(batch.len(), 2);
  assert_eq!(batch.slice()[0].meta().gso_kind, GsoKind::TcpV6);
  assert_eq!(batch.slice()[0].meta().gso_size, 1200);
}

#[test]
fn gro_grows_into_a_larger_class_with_a_promised_headroom() {
  // A queue may promise a headroom far above the default; the aggregate must
  // still grow into a bigger class instead of failing the merge, and it must
  // keep that promised headroom.
  let pool = PktPool::new();
  let headroom = 512;
  let meta = PktMeta {
    net_id: NetId(7),
    ..PktMeta::default()
  };
  let seg = |len: usize, seq: u32, seed: u8| {
    let raw = tcp_seg(len, seq, 0x10, 1111, seed);
    let mut pkt = pool
      .alloc_one(headroom, 32, raw.len())
      .expect("packet allocation");
    assert!(pkt.put_payload(&raw));
    pkt.set_meta(meta);
    pkt
  };
  let mut batch = PktBatch::new(pool.clone());
  // 200-byte segments: 300 of them overflow the 2 KiB class but fit a larger
  // one, which forces the growth path.
  let mut seq = 1000_u32;
  for idx in 0..12u8 {
    batch.push(seg(200, seq, idx + 1));
    seq += 200;
  }

  let merged = GroTable::new()
    .coalesce(&mut batch)
    .expect("coalesce succeeds");
  assert_eq!(merged, 11);
  assert_eq!(batch.len(), 1);
  let agg = &batch.slice()[0];
  assert_eq!(agg.payload().len(), IPV6_HDR_LEN + TCP_HDR_LEN + 12 * 200);
  assert_eq!(
    agg.headroom(),
    headroom,
    "the promised headroom survives growth"
  );
  assert!(csum_ok(agg.payload(), PROTO_TCP));
  assert_eq!(agg.meta().gso_size, 200);
}
