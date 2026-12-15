//! End-to-end tests of the facade.
//!
//! The mock and mux cases run without privileges on every platform. The
//! real-device cases open a TUN interface and edit the host routing table, so
//! each one is `#[ignore]` and runs only under `sudo ... --run-ignored all`.

#[ctor::ctor(unsafe)]
fn _log_init() {
  log_init::init();
}

/// Shared test helpers for IPv6 packet construction.
#[cfg(feature = "mock")]
#[expect(
  clippy::disallowed_methods,
  reason = "the mock test spawns a real worker thread to wake the control core"
)]
mod mock {
  use std::{
    net::Ipv6Addr,
    pin::pin,
    task::{Context, Poll, Waker},
    thread,
    time::Duration,
  };

  use aok::{OK, Void};
  use hio::{Runtime, chan::oneshot, join, sync::Notify, time::timeout};
  use itun::{CtlHandle, CtlServer, Error, serve_local};
  use itun_mock::{MockSide, MockTunPair};
  use itun_pkt::{PktBatch, PktPool, udp6};
  use itun_trait::{
    CtlSink, Ipv6Cidr, Ipv6Route, PktMeta, Result as TunResult, TunBatch, TunCfg, TunCtl, TunError,
    TunPkt, TunQueue, Vnet, VnetSpec,
  };
  use log::info;

  /// Four-byte marker written before the payload.
  const HEAD_MARK: [u8; 4] = *b"head";
  /// Four-byte marker written after the payload.
  const TAIL_MARK: [u8; 4] = *b"tail";
  /// Source of the request the peer injects.
  const REQ_SRC: Ipv6Addr = Ipv6Addr::new(0x2001, 0xdb8, 0x99, 0, 0, 0, 0, 2);
  /// Destination of the request.
  const REQ_DST: Ipv6Addr = Ipv6Addr::new(0x2001, 0xdb8, 0x99, 0, 0, 0, 0, 1);

  /// Network that echoes one packet and edits the control plane while running.
  struct DemoVnet {
    /// Addresses claimed on attach.
    addr_li: Vec<Ipv6Cidr>,
    /// Address removed on the first received packet.
    del_addr: Ipv6Cidr,
    /// Address added on the first received packet.
    dyn_addr: Ipv6Cidr,
    /// Route installed on the first received packet.
    dyn_route: Ipv6Route,
    /// MTU applied on the first received packet.
    dyn_mtu: u32,
    /// Payloads observed on the receive path.
    rx_byte_li: Vec<Vec<u8>>,
    /// Whether the dynamic control edit already ran.
    dynamic_done: bool,
    /// Whether the transmit path produced its packet.
    tx_done: bool,
    /// Whether the head reservation round trip held.
    head_ok: bool,
    /// Whether the tail reservation round trip held.
    tail_ok: bool,
  }

  impl DemoVnet {
    /// Buffer geometry requested from the runner.
    const SPEC: VnetSpec = VnetSpec {
      headroom: 128,
      tailroom: 32,
      mtu: 1500,
    };
  }

  impl<H: CtlSink> Vnet<PktBatch, H> for DemoVnet {
    fn spec(&self) -> VnetSpec {
      Self::SPEC
    }

    async fn on_attach(&mut self, ctl: &H) -> TunResult<()> {
      for cidr in &self.addr_li {
        ctl.add_addr(*cidr).await?;
      }
      Ok(())
    }

    async fn on_tun_rx(&mut self, batch: &mut PktBatch, ctl: &H) -> TunResult<()> {
      while let Some(mut pkt) = batch.pop() {
        // Strip the encapsulation trailer in place: one pointer-bump edit and
        // no payload move.
        if pkt.payload().ends_with(&TAIL_MARK) {
          self.tail_ok = true;
          if !pkt.pull_tail(TAIL_MARK.len()) {
            return Err(TunError::NoSpace);
          }
        }
        self.rx_byte_li.push(pkt.payload().to_vec());
      }
      if !self.dynamic_done && !self.rx_byte_li.is_empty() {
        self.dynamic_done = true;
        ctl.add_addr(self.dyn_addr).await?;
        ctl.del_addr(self.del_addr).await?;
        ctl.add_route(self.dyn_route).await?;
        ctl.set_mtu(self.dyn_mtu).await?;
      }
      Ok(())
    }

    async fn poll_tun_tx(&mut self, batch: &mut PktBatch, _ctl: &H) -> TunResult<usize> {
      // Echo only after a request arrived, so the peer's reply proves the
      // receive path and the dynamic control edit both ran.
      if self.tx_done || self.rx_byte_li.is_empty() {
        return Ok(0);
      }
      self.tx_done = true;
      let spec = Self::SPEC;
      let mut pkt = batch.alloc_one(spec.headroom.into(), spec.tailroom.into(), 96)?;
      // Reserve a head marker, observe it, then release it: the payload must be
      // untouched and the reservation must fit the requested geometry.
      {
        let head = pkt
          .spare_head_mut(HEAD_MARK.len())
          .ok_or(TunError::NoSpace)?;
        head.copy_from_slice(&HEAD_MARK);
      }
      if !pkt.push_head(HEAD_MARK.len()) {
        return Err(TunError::NoSpace);
      }
      self.head_ok = pkt.payload().starts_with(&HEAD_MARK);
      if !pkt.pull_head(HEAD_MARK.len()) {
        return Err(TunError::NoSpace);
      }
      let body = udp6(REQ_DST, REQ_SRC, 5001, 5000, b"echo");
      if !pkt.put_payload(&body) {
        return Err(TunError::NoSpace);
      }
      // Append the encapsulation trailer through the tailroom and commit it, so
      // the marker really travels on the wire and the receive path strips it.
      {
        let tail = pkt
          .spare_tail_mut(TAIL_MARK.len())
          .ok_or(TunError::NoSpace)?;
        tail.copy_from_slice(&TAIL_MARK);
      }
      if !pkt.push_tail(TAIL_MARK.len()) {
        return Err(TunError::NoSpace);
      }
      pkt.set_meta(PktMeta {
        flow_hash: 1,
        ..PktMeta::default()
      });
      batch.push(pkt);
      Ok(1)
    }
  }

  /// Parses a CIDR literal used by the test.
  fn cidr(text: &str) -> Ipv6Cidr {
    text.parse().expect("test CIDR literal")
  }

  #[test]
  fn a_handle_answers_closed_once_its_run_ends() -> Void {
    let cfg = TunCfg::new().with_queue_cnt(1);
    let pair = MockTunPair::new(&cfg)?;
    let MockSide { ctl, queue_li } = pair.side_a;
    let mut queue = queue_li
      .into_iter()
      .next()
      .ok_or(Error::Tun(TunError::NotFound))?;
    let mut server = CtlServer::new(ctl);
    // Minted before the run, so it belongs to the generation the run consumes.
    let handle = server.handle();
    let mut vnet = IdleVnet;
    let stop = Notify::new();
    let rt = Runtime::new()?;
    rt.block_on(async {
      let serve = serve_local(
        &mut queue,
        &mut server,
        PktPool::new(),
        &mut vnet,
        stop.notified(),
      );
      stop.notify_one();
      serve.await
    })?;
    // Nothing drains the port any more, and the handle must not wait for a
    // reply that can never come.
    let err = rt
      .block_on(handle.set_mtu(1420))
      .expect_err("a finished run must answer Closed");
    assert!(matches!(err, TunError::Closed), "unexpected error: {err}");
    info!("closed control handle answers immediately");
    OK
  }

  #[test]
  fn dynamic_ctl_and_zero_copy() -> Void {
    let cfg = TunCfg::new()
      .with_queue_cnt(1)
      .with_vnet_hdr(false)
      .with_headroom(128)
      .with_tailroom(32);
    let pair = MockTunPair::new(&cfg)?;
    let MockSide { ctl, mut queue_li } = pair.side_a;
    let MockSide {
      queue_li: mut peer_queue_li,
      ..
    } = pair.side_b;
    let mut queue = queue_li.pop().ok_or(Error::Tun(TunError::NotFound))?;
    let mut peer_queue = peer_queue_li.pop().ok_or(Error::Tun(TunError::NotFound))?;

    let a1 = cidr("2001:db8:11::1/64");
    let a2 = cidr("2001:db8:12::1/64");
    let dyn_addr = cidr("2001:db8:13::1/64");
    let dyn_route = Ipv6Route::new(cidr("2001:db8:13::/64"), Some(dyn_addr.addr()), 50);
    let req_body = udp6(REQ_SRC, REQ_DST, 5000, 5001, b"ping");
    let expect_body = udp6(REQ_DST, REQ_SRC, 5001, 5000, b"echo");

    let mut server = CtlServer::new(ctl);
    let mut vnet = DemoVnet {
      addr_li: vec![a1, a2],
      del_addr: a2,
      dyn_addr,
      dyn_route,
      dyn_mtu: 1400,
      rx_byte_li: Vec::new(),
      dynamic_done: false,
      tx_done: false,
      head_ok: false,
      tail_ok: false,
    };
    let notify = Notify::new();
    let rt = Runtime::new()?;
    rt.block_on(async {
      let serve = serve_local(
        &mut queue,
        &mut server,
        PktPool::new(),
        &mut vnet,
        notify.notified(),
      );
      let peer = async {
        let res = async {
          let mut tx = PktBatch::new(PktPool::new());
          // The peer encapsulates its request with the same trailer the network
          // strips; the reply must carry the trailer too.
          let mut wire = req_body.clone();
          wire.extend_from_slice(&TAIL_MARK);
          let mut pkt = tx.pool().alloc_one(128, 32, wire.len())?;
          if !pkt.put_payload(&wire) {
            return Err(Error::Tun(TunError::NoSpace));
          }
          tx.push(pkt);
          assert_eq!(peer_queue.send_batch(&mut tx).await?, 1);

          let mut rx = PktBatch::new(PktPool::new());
          let got = peer_queue.recv_batch(&mut rx).await?;
          assert_eq!(got, 1);
          let want = [expect_body.as_slice(), TAIL_MARK.as_slice()].concat();
          assert_eq!(rx.slice()[0].payload(), want.as_slice());
          Ok::<(), Error>(())
        }
        .await;
        notify.notify_one();
        res
      };
      let (serve_res, peer_res) = join(serve, peer).await;
      serve_res?;
      peer_res?;
      Ok::<(), Error>(())
    })?;

    assert!(vnet.head_ok, "headroom round trip failed");
    assert!(vnet.tail_ok, "tailroom round trip failed");
    assert_eq!(vnet.rx_byte_li.len(), 1);
    assert_eq!(
      vnet.rx_byte_li[0], req_body,
      "receive path strips the trailer"
    );
    assert_eq!(server.ctl().mtu(), 1400);
    let addr_li = server.ctl().addr_li();
    assert!(addr_li.contains(&a1));
    assert!(addr_li.contains(&dyn_addr));
    assert!(!addr_li.contains(&a2));
    assert!(server.ctl().route_li().contains(&dyn_route));
    info!("mock zero-copy and dynamic control ok");
    OK
  }

  /// Minimal network with no traffic, testing cross-thread control wakeup.
  struct IdleVnet;

  impl<H: CtlSink> Vnet<PktBatch, H> for IdleVnet {
    fn spec(&self) -> VnetSpec {
      DemoVnet::SPEC
    }

    async fn on_tun_rx(&mut self, _batch: &mut PktBatch, _ctl: &H) -> TunResult<()> {
      Ok(())
    }

    async fn poll_tun_tx(&mut self, _batch: &mut PktBatch, _ctl: &H) -> TunResult<usize> {
      Ok(0)
    }
  }

  #[test]
  fn inline_control_burst_yields_and_resumes() -> Void {
    let pair = MockTunPair::new(&TunCfg::new().with_queue_cnt(1))?;
    let MockSide { ctl, mut queue_li } = pair.side_a;
    let mut queue = queue_li.pop().ok_or(Error::Tun(TunError::NotFound))?;
    let mut server = CtlServer::new(ctl);
    let addr = cidr("2001:db8:42::1/64");
    // Repeated idempotent commands keep the inline control port ready.
    let mut vnet = DemoVnet {
      addr_li: vec![addr; 256],
      del_addr: addr,
      dyn_addr: addr,
      dyn_route: Ipv6Route::new(addr, None, 50),
      dyn_mtu: 1400,
      rx_byte_li: Vec::new(),
      dynamic_done: false,
      tx_done: false,
      head_ok: false,
      tail_ok: false,
    };
    let limit = vnet.addr_li.len();
    {
      let mut serve = pin!(serve_local(
        &mut queue,
        &mut server,
        PktPool::new(),
        &mut vnet,
        async {},
      ));
      let mut cx = Context::from_waker(Waker::noop());
      assert!(serve.as_mut().poll(&mut cx).is_pending());
      let result = (0..=limit).find_map(|_| match serve.as_mut().poll(&mut cx) {
        Poll::Pending => None,
        Poll::Ready(res) => Some(res),
      });
      result.expect("inline control loop stalled")?;
    }
    assert_eq!(server.ctl().addr_li(), &[addr]);
    OK
  }

  #[test]
  fn remote_ctl_wakes_idle_server_without_traffic() -> Void {
    let cfg = TunCfg::new().with_queue_cnt(1).with_vnet_hdr(false);
    let pair = MockTunPair::new(&cfg)?;
    let MockSide { ctl, mut queue_li } = pair.side_a;
    let mut queue = queue_li.pop().ok_or(Error::Tun(TunError::NotFound))?;
    let mut server = CtlServer::new(ctl);
    let handle: CtlHandle = server.handle();
    let (stop_tx, stop_rx) = oneshot::channel::<()>();
    let rt = Runtime::new()?;
    let target_addr = cidr("2001:db8:42::1/64");
    let worker = thread::spawn(move || -> TunResult<()> {
      thread::sleep(Duration::from_millis(5));
      let worker_rt = Runtime::new().map_err(|_| TunError::Closed)?;
      worker_rt.block_on(async {
        handle.add_addr(target_addr).await?;
        // The staged command must precede the one left in the cross-core FIFO.
        let (first, second) = join(handle.set_mtu(1400), handle.set_mtu(1420)).await;
        first?;
        second
      })?;
      let _ = stop_tx.send(());
      Ok(())
    });

    let mut vnet = IdleVnet;
    rt.block_on(async {
      let serve = serve_local(&mut queue, &mut server, PktPool::new(), &mut vnet, async {
        let _ = stop_rx.await;
      });
      timeout(Duration::from_secs(5), serve).await
    })
    .expect("control loop stalled")?;
    worker.join().expect("worker join")?;
    assert_eq!(server.ctl().mtu(), 1420);
    assert!(server.ctl().addr_li().contains(&target_addr));
    OK
  }
}

#[cfg(all(feature = "mux", feature = "mock"))]
mod mux {
  use std::net::Ipv6Addr;

  use aok::{OK, Void};
  use hio::{Runtime, join, sync::Notify};
  use itun::{CtlServer, Error, serve_local};
  use itun_mock::{MockSide, MockTunPair};
  use itun_mux::{ClaimTable, MuxClaim, MuxRouter};
  use itun_pkt::{PktBatch, PktBuf, PktPool, udp6};
  use itun_trait::{
    CtlSink, Ipv6Cidr, Ipv6Route, NetId, Result as TunResult, TunBatch, TunCfg, TunError, TunPkt,
    TunQueue, Vnet, VnetSpec,
  };
  use log::info;

  /// First virtual network.
  const NET_A: NetId = NetId(1);
  /// Second virtual network.
  const NET_B: NetId = NetId(2);

  /// Parses a CIDR literal used by the test.
  fn cidr(text: &str) -> Ipv6Cidr {
    text.parse().expect("test CIDR literal")
  }

  /// One NIC shared by two independently claimed networks.
  struct MuxVnet {
    /// Packet router that demultiplexes the receive path.
    router: MuxRouter,
    /// Claim of the first network, installed on attach.
    claim_a: MuxClaim,
    /// Claim of the second network, installed on attach.
    claim_b: MuxClaim,
    /// Accepted packets waiting for the first network.
    a_pkt_li: Vec<PktBuf>,
    /// Accepted packets waiting for the second network.
    b_pkt_li: Vec<PktBuf>,
    /// Accepted receive count of the first network.
    a_rx: usize,
    /// Accepted receive count of the second network.
    b_rx: usize,
  }

  impl MuxVnet {
    /// Builds a network pair with disjoint prefixes.
    fn new() -> TunResult<Self> {
      let a_addr = cidr("2001:db8:a::1/64");
      let b_addr = cidr("2001:db8:b::1/64");
      Ok(Self {
        router: MuxRouter::new(),
        claim_a: MuxClaim {
          addr_li: vec![a_addr],
          route_li: vec![Ipv6Route::new(
            cidr("2001:db8:a::/64"),
            Some(a_addr.addr()),
            10,
          )],
          mtu: Some(1500),
        },
        claim_b: MuxClaim {
          addr_li: vec![b_addr],
          route_li: vec![Ipv6Route::new(
            cidr("2001:db8:b::/64"),
            Some(b_addr.addr()),
            10,
          )],
          mtu: None,
        },
        a_pkt_li: Vec::new(),
        b_pkt_li: Vec::new(),
        a_rx: 0,
        b_rx: 0,
      })
    }
  }

  impl<H: CtlSink> Vnet<PktBatch, H> for MuxVnet {
    fn spec(&self) -> VnetSpec {
      VnetSpec {
        headroom: 128,
        tailroom: 32,
        mtu: 1500,
      }
    }

    async fn on_attach(&mut self, ctl: &H) -> TunResult<()> {
      // The claim table rejects overlapping prefixes before anything reaches
      // the device, so both networks stay disjoint by construction. Each
      // change is applied as the delta it reported: a whole-device reconcile
      // would remove the other network's addresses on a shared device.
      let mut table = ClaimTable::new();
      let first = table.upsert(NET_A, self.claim_a.clone())?;
      table.submit(ctl, &first, 1500).await?;
      let second = table.upsert(NET_B, self.claim_b.clone())?;
      table.submit(ctl, &second, 1500).await?;
      self.router.upsert(NET_A, &self.claim_a);
      self.router.upsert(NET_B, &self.claim_b);
      Ok(())
    }

    async fn on_tun_rx(&mut self, batch: &mut PktBatch, _ctl: &H) -> TunResult<()> {
      let Self {
        router,
        a_pkt_li,
        b_pkt_li,
        a_rx,
        b_rx,
        ..
      } = self;
      router.dispatch_rx(batch, &mut |net, pkt| {
        if net == NET_A {
          *a_rx += 1;
          a_pkt_li.push(pkt);
        } else if net == NET_B {
          *b_rx += 1;
          b_pkt_li.push(pkt);
        }
      });
      Ok(())
    }

    async fn poll_tun_tx(&mut self, batch: &mut PktBatch, _ctl: &H) -> TunResult<usize> {
      let Self {
        router,
        a_pkt_li,
        b_pkt_li,
        ..
      } = self;
      let mut made = 0;
      for (net, pkt_li) in [(NET_A, a_pkt_li), (NET_B, b_pkt_li)] {
        if pkt_li.is_empty() {
          continue;
        }
        let mut tx = PktBatch::new(batch.pool().clone());
        for pkt in pkt_li.drain(..) {
          tx.push(pkt);
        }
        let before = batch.len();
        router.collect_tx(net, &mut tx, batch);
        made += batch.len() - before;
      }
      Ok(made)
    }
  }

  #[test]
  fn claim_overlap_is_rejected() -> Void {
    let mut table = ClaimTable::new();
    let _ = table.upsert(
      NET_A,
      MuxClaim {
        addr_li: vec![cidr("2001:db8:aa::1/64")],
        route_li: Vec::new(),
        mtu: None,
      },
    )?;
    let overlap = MuxClaim {
      addr_li: vec![cidr("2001:db8:aa::2/64")],
      route_li: Vec::new(),
      mtu: None,
    };
    assert!(matches!(
      table.upsert(NET_B, overlap),
      Err(TunError::Conflict)
    ));
    OK
  }

  #[test]
  fn two_networks_share_one_nic() -> Void {
    let cfg = TunCfg::new()
      .with_queue_cnt(1)
      .with_vnet_hdr(false)
      .with_headroom(128)
      .with_tailroom(32);
    let pair = MockTunPair::new(&cfg)?;
    let MockSide { ctl, mut queue_li } = pair.side_a;
    let MockSide {
      queue_li: mut peer_queue_li,
      ..
    } = pair.side_b;
    let mut queue = queue_li.pop().ok_or(Error::Tun(TunError::NotFound))?;
    let mut peer_queue = peer_queue_li.pop().ok_or(Error::Tun(TunError::NotFound))?;

    let a_src = Ipv6Addr::new(0x2001, 0xdb8, 0xa, 0, 0, 0, 0, 2);
    let a_dst = Ipv6Addr::new(0x2001, 0xdb8, 0xa, 0, 0, 0, 0, 9);
    let b_src = Ipv6Addr::new(0x2001, 0xdb8, 0xb, 0, 0, 0, 0, 2);
    let b_dst = Ipv6Addr::new(0x2001, 0xdb8, 0xb, 0, 0, 0, 0, 9);
    let c_dst = Ipv6Addr::new(0x2001, 0xdb8, 0xc, 0, 0, 0, 0, 9);
    let expect_li = [
      udp6(a_src, a_dst, 4000, 4001, b"a"),
      udp6(b_src, b_dst, 4010, 4011, b"b"),
    ];
    let send_li = [
      expect_li[0].clone(),
      expect_li[1].clone(),
      // Cross-network source: destination belongs to A but the source does not.
      udp6(b_src, a_dst, 4020, 4021, b"x"),
      // Unknown destination: neither network owns it.
      udp6(a_src, c_dst, 4030, 4031, b"y"),
    ];

    let mut server = CtlServer::new(ctl);
    let mut vnet = MuxVnet::new()?;
    let notify = Notify::new();
    let rt = Runtime::new()?;
    rt.block_on(async {
      let serve = serve_local(
        &mut queue,
        &mut server,
        PktPool::new(),
        &mut vnet,
        notify.notified(),
      );
      let peer = async {
        let res = async {
          let mut tx = PktBatch::new(PktPool::new());
          for body in &send_li {
            let mut pkt = tx.pool().alloc_one(128, 32, body.len())?;
            if !pkt.put_payload(body) {
              return Err(Error::Tun(TunError::NoSpace));
            }
            tx.push(pkt);
          }
          assert_eq!(peer_queue.send_batch(&mut tx).await?, send_li.len());

          let mut got = 0;
          while got < expect_li.len() {
            let mut rx = PktBatch::new(PktPool::new());
            let n = peer_queue.recv_batch(&mut rx).await?;
            for pkt in rx.slice() {
              assert!(got < expect_li.len(), "unexpected extra mux packet");
              assert_eq!(pkt.payload(), expect_li[got].as_slice());
              got += 1;
            }
            assert!(n > 0);
          }
          Ok::<(), Error>(())
        }
        .await;
        notify.notify_one();
        res
      };
      let (serve_res, peer_res) = join(serve, peer).await;
      serve_res?;
      peer_res?;
      Ok::<(), Error>(())
    })?;

    assert_eq!(vnet.a_rx, 1, "network A accepted one packet");
    assert_eq!(vnet.b_rx, 1, "network B accepted one packet");
    info!("mux isolation and demux ok");
    OK
  }
}

#[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
#[expect(
  clippy::disallowed_methods,
  reason = "the real-device test drives a second UDP sender thread and signals it over a std channel"
)]
mod real {
  use std::{
    io::{self, ErrorKind},
    net::{Ipv6Addr, SocketAddr, UdpSocket},
    sync::mpsc::{self, RecvTimeoutError},
    thread,
    time::{Duration, Instant},
  };

  use aok::{OK, Void};
  use hio::{Runtime, join, sync::Notify, time::sleep, topo::Placement};
  use itun::{CtlServer, Error, open_plat, run_pinned, serve_local};
  use itun_pkt::{Ipv6View, PROTO_UDP, PktBatch, PktBuf, PktPool, fill_l4_csum};
  use itun_trait::{
    CtlSink, Ipv6Cidr, Result as TunResult, TunBatch, TunCfg, TunError, TunPkt, Vnet, VnetSpec,
  };
  use log::info;

  /// Turns one core serves before the network ends on its own.
  const TURN_LIMIT: u32 = 4096;

  /// Buffer geometry requested from the runner.
  const SPEC: VnetSpec = VnetSpec {
    headroom: 128,
    tailroom: 32,
    mtu: 1500,
  };

  /// Deadline of a wait loop, so a lost packet fails instead of hanging.
  const WAIT: Duration = Duration::from_secs(20);

  /// Builds an interface name unique to this process and below `IFNAMSIZ`.
  #[cfg(not(target_os = "macos"))]
  fn ifname(tag: &str) -> String {
    use std::process::id;

    format!("it{}{:04x}", tag, id() & 0xffff)
  }

  /// UDP network that swaps a packet's endpoints and writes it back.
  struct EchoVnet {
    /// Address claimed on attach.
    local: Ipv6Addr,
    /// Packets ready to go back to the device.
    echo_li: Vec<PktBuf>,
  }

  impl<H: CtlSink> Vnet<PktBatch, H> for EchoVnet {
    fn spec(&self) -> VnetSpec {
      SPEC
    }

    async fn on_attach(&mut self, ctl: &H) -> TunResult<()> {
      ctl.add_addr(Ipv6Cidr::new(self.local, 64)?).await?;
      Ok(())
    }

    async fn on_tun_rx(&mut self, batch: &mut PktBatch, _ctl: &H) -> TunResult<()> {
      while let Some(mut pkt) = batch.pop() {
        let buf = pkt.payload_mut();
        if buf.len() < 48 || buf[6] != PROTO_UDP {
          continue;
        }
        // Swap the address pair and the port pair, then rebuild the checksum.
        let mut src = [0u8; 16];
        src.copy_from_slice(&buf[8..24]);
        let mut dst = [0u8; 16];
        dst.copy_from_slice(&buf[24..40]);
        buf[8..24].copy_from_slice(&dst);
        buf[24..40].copy_from_slice(&src);
        let mut sport = [0u8; 2];
        sport.copy_from_slice(&buf[40..42]);
        let mut dport = [0u8; 2];
        dport.copy_from_slice(&buf[42..44]);
        buf[40..42].copy_from_slice(&dport);
        buf[42..44].copy_from_slice(&sport);
        if !fill_l4_csum(buf) {
          continue;
        }
        self.echo_li.push(pkt);
      }
      Ok(())
    }

    async fn poll_tun_tx(&mut self, batch: &mut PktBatch, _ctl: &H) -> TunResult<usize> {
      let n = self.echo_li.len();
      for pkt in self.echo_li.drain(..) {
        batch.push(pkt);
      }
      Ok(n)
    }
  }

  /// Network that stops the runner as soon as a packet reaches its peer.
  struct StopVnet {
    /// Address claimed on attach.
    local: Ipv6Addr,
    /// Destination the peer sends to.
    peer: Ipv6Addr,
    /// Turns this core served, so a core whose queue never sees traffic still
    /// ends instead of keeping the runner alive forever.
    turn: u32,
    /// Keeps the background UDP sender alive for the life of the network.
    _sender: SenderGuard,
  }

  impl<H: CtlSink> Vnet<PktBatch, H> for StopVnet {
    fn spec(&self) -> VnetSpec {
      SPEC
    }

    async fn on_attach(&mut self, ctl: &H) -> TunResult<()> {
      ctl.add_addr(Ipv6Cidr::new(self.local, 64)?).await?;
      Ok(())
    }

    async fn on_tun_rx(&mut self, batch: &mut PktBatch, _ctl: &H) -> TunResult<()> {
      for pkt in batch.slice() {
        let Some(view) = Ipv6View::parse(pkt.payload()) else {
          continue;
        };
        if view.dst() == self.peer.octets() && view.next_hdr() == PROTO_UDP {
          // `AlreadyExists` is this test's sentinel for a successful round
          // trip: no runner path produces it, and `join_err` prefers it over
          // the `Closed` a timed-out core reports.
          return Err(TunError::AlreadyExists);
        }
      }
      self.turn = self.turn.wrapping_add(1);
      if self.turn >= TURN_LIMIT {
        // One queue per core means the peer's flow lands on a single queue, so
        // the other cores have to end on their own or the runner would wait for
        // them until the sender stops. This error is only the fallback: the
        // round-trip sentinel above wins in `join_err`.
        return Err(TunError::Closed);
      }
      Ok(())
    }

    async fn poll_tun_tx(&mut self, _batch: &mut PktBatch, _ctl: &H) -> TunResult<usize> {
      Ok(0)
    }
  }

  /// Stops and joins the background sender thread when dropped.
  struct SenderGuard {
    stop: Option<mpsc::Sender<()>>,
    handle: Option<thread::JoinHandle<()>>,
  }

  impl Drop for SenderGuard {
    fn drop(&mut self) {
      self.stop.take();
      if let Some(handle) = self.handle.take() {
        let _ = handle.join();
      }
    }
  }

  /// Sends UDP datagrams to `peer` from `local` until stopped or timed out.
  fn spawn_sender(local: Ipv6Addr, peer: Ipv6Addr) -> SenderGuard {
    let (stop_tx, stop_rx) = mpsc::channel::<()>();
    let handle = thread::spawn(move || {
      let dst = SocketAddr::new(peer.into(), 4000);
      let start = Instant::now();
      while start.elapsed() < WAIT {
        if let Ok(sock) = UdpSocket::bind((local, 0)) {
          let _ = sock.send_to(b"itun-pinned", dst);
        }
        if !matches!(
          stop_rx.recv_timeout(Duration::from_millis(50)),
          Err(RecvTimeoutError::Timeout)
        ) {
          break;
        }
      }
    });
    SenderGuard {
      stop: Some(stop_tx),
      handle: Some(handle),
    }
  }

  /// Opens a nonblocking UDP socket on `local`, waiting until the interface address settles.
  async fn bind_wait(local: Ipv6Addr, start: Instant) -> io::Result<UdpSocket> {
    loop {
      match UdpSocket::bind((local, 0)) {
        Ok(sock) => {
          sock.set_nonblocking(true)?;
          return Ok(sock);
        }
        Err(err) => {
          if start.elapsed() >= WAIT {
            return Err(err);
          }
          sleep(Duration::from_millis(20)).await;
        }
      }
    }
  }

  #[test]
  #[ignore = "requires admin / CAP_NET_ADMIN"]
  fn serve_local_round_trip() -> Void {
    let cfg = TunCfg::new()
      .with_mtu(1500)
      .with_vnet_hdr(cfg!(target_os = "linux"));
    // A macOS `utun` name is only `utun<N>`, so that platform lets the kernel
    // assign a free unit instead of picking one here.
    #[cfg(not(target_os = "macos"))]
    let cfg = cfg.with_name(&ifname("fca"));
    let (ctl, mut queue_li) = open_plat(&cfg)?;
    let mut queue = queue_li.pop().ok_or(Error::Tun(TunError::NotFound))?;

    let local: Ipv6Addr = "fd00:211::1".parse()?;
    let peer: Ipv6Addr = "fd00:211::2".parse()?;
    let mut server = CtlServer::new(ctl);
    let mut vnet = EchoVnet {
      local,
      echo_li: Vec::new(),
    };
    let notify = Notify::new();
    let rt = Runtime::new()?;
    rt.block_on(async {
      let serve = serve_local(
        &mut queue,
        &mut server,
        PktPool::new(),
        &mut vnet,
        notify.notified(),
      );
      let peer_fut = async {
        let res = async {
          let start = Instant::now();
          let sock = bind_wait(local, start).await?;
          let dst = SocketAddr::new(peer.into(), 4000);
          let mut buf = [0u8; 64];
          loop {
            let _ = sock.send_to(b"itun-e2e", dst);
            match sock.recv_from(&mut buf) {
              Ok((n, from)) => {
                assert_eq!(&buf[..n], b"itun-e2e");
                assert_eq!(from.ip(), peer);
                return Ok::<(), Error>(());
              }
              Err(err) if err.kind() == ErrorKind::WouldBlock => {}
              Err(err) => return Err(err.into()),
            }
            if start.elapsed() >= WAIT {
              return Err(io::Error::from(ErrorKind::TimedOut).into());
            }
            sleep(Duration::from_millis(10)).await;
          }
        }
        .await;
        notify.notify_one();
        res
      };
      let (serve_res, peer_res) = join(serve, peer_fut).await;
      serve_res?;
      peer_res?;
      Ok::<(), Error>(())
    })?;
    info!("serve_local real-device round trip ok");
    OK
  }

  /// A network may ask for less geometry than the device reserves but never
  /// more, and the refusal happens before the device opens, so this case runs
  /// without privileges.
  #[test]
  fn run_pinned_refuses_a_spec_wider_than_the_device() -> Void {
    let local: Ipv6Addr = "fd00:213::1".parse()?;
    let mk = |_idx| EchoVnet {
      local,
      echo_li: Vec::new(),
    };
    let narrow_li = [
      TunCfg::new().with_headroom(SPEC.headroom - 1),
      TunCfg::new().with_tailroom(SPEC.tailroom - 1),
      TunCfg::new().with_mtu(SPEC.mtu - 1),
    ];
    for cfg in narrow_li {
      let err = run_pinned(&cfg, Placement::PerfCoreFirst, mk).expect_err("narrow device geometry");
      assert!(
        matches!(err, Error::Tun(TunError::NoSpace)),
        "unexpected runner error: {err}"
      );
    }
    info!("run_pinned geometry preflight ok");
    OK
  }

  #[test]
  #[ignore = "requires admin / CAP_NET_ADMIN"]
  fn run_pinned_round_trip() -> Void {
    // Two cores, one queue each on Linux and one native queue fanned out on
    // macOS: whichever orchestration the backend selects, the network runs on
    // both cores and the runner returns once every core has ended.
    let cfg = TunCfg::new()
      .with_mtu(1500)
      .with_queue_cnt(2)
      .with_vnet_hdr(cfg!(target_os = "linux"));
    #[cfg(not(target_os = "macos"))]
    let cfg = cfg.with_name(&ifname("fcp"));
    let local: Ipv6Addr = "fd00:212::1".parse()?;
    let peer: Ipv6Addr = "fd00:212::2".parse()?;
    let err = run_pinned(&cfg, Placement::PerfCoreFirst, |_idx| StopVnet {
      local,
      peer,
      turn: 0,
      _sender: spawn_sender(local, peer),
    })
    .expect_err("the network stops the runner with the sentinel error");
    assert!(
      matches!(err, Error::Tun(TunError::AlreadyExists)),
      "the round-trip sentinel must win: {err}"
    );
    info!("run_pinned real-device round trip ok");
    OK
  }
}
