//! Runnable example: custom IPv6 overlay with dynamic control and zero-copy framing.

#![expect(
  clippy::disallowed_macros,
  reason = "the example prints its demo output"
)]

use core::error::Error;
use std::net::Ipv6Addr;

use hio::{Runtime, join, sync::Notify};
use itun::{
  CtlServer,
  mock::{MockSide, MockTunPair},
  serve_local,
};
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, PktBatch, PktPool, udp6};
use itun_trait::{
  CtlSink, Ipv6Cidr, Ipv6Route, Result as TunResult, TunBatch, TunCfg, TunCtl, TunError, TunPkt,
  TunQueue, Vnet,
};

/// Four-byte custom encapsulation trailer appended in tailroom.
const TAG: [u8; 4] = *b"ITUN";

/// Echo virtual network adding/removing IPv6 addresses at runtime.
struct EchoVnet {
  init_addr: Ipv6Cidr,
  dyn_addr: Ipv6Cidr,
  dyn_route: Ipv6Route,
  pending_li: Vec<itun_pkt::PktBuf>,
  /// Whether the first packet already applied the dynamic control change, so a
  /// real device sees three system calls once instead of three per batch.
  did_dyn: bool,
}

impl<C: CtlSink> Vnet<PktBatch, C> for EchoVnet {
  async fn on_attach(&mut self, ctl: &C) -> TunResult<()> {
    ctl.add_addr(self.init_addr).await
  }

  async fn on_tun_rx(&mut self, batch: &mut PktBatch, ctl: &C) -> TunResult<()> {
    while let Some(mut pkt) = batch.pop() {
      // Reserve 4 bytes at the tail without moving payload bytes.
      if let Some(tail) = pkt.spare_tail_mut(TAG.len()) {
        tail.copy_from_slice(&TAG);
        pkt.push_tail(TAG.len());
      }
      self.pending_li.push(pkt);
    }
    if self.did_dyn {
      return Ok(());
    }
    self.did_dyn = true;
    ctl.add_addr(self.dyn_addr).await?;
    ctl.add_route(self.dyn_route).await?;
    ctl.set_mtu(1400).await
  }

  async fn poll_tun_tx(&mut self, batch: &mut PktBatch, _ctl: &C) -> TunResult<usize> {
    let cnt = self.pending_li.len();
    for pkt in self.pending_li.drain(..) {
      batch.push(pkt);
    }
    Ok(cnt)
  }
}

fn main() -> Result<(), Box<dyn Error>> {
  let cfg = TunCfg::new().with_queue_cnt(1);
  let pair = MockTunPair::new(&cfg)?;
  let MockSide { ctl, mut queue_li } = pair.side_a;
  let mut queue = queue_li.pop().ok_or(TunError::NotFound)?;
  let mut peer = pair
    .side_b
    .queue_li
    .into_iter()
    .next()
    .ok_or(TunError::NotFound)?;

  let init_addr: Ipv6Cidr = "2001:db8:1::1/64".parse()?;
  let dyn_addr: Ipv6Cidr = "2001:db8:2::1/64".parse()?;
  let dyn_route = Ipv6Route::new("2001:db8:2::/64".parse()?, Some(dyn_addr.addr()), 50);

  let mut server = CtlServer::new(ctl);
  let mut vnet = EchoVnet {
    init_addr,
    dyn_addr,
    dyn_route,
    pending_li: Vec::new(),
    did_dyn: false,
  };
  let stop = Notify::new();
  let rt = Runtime::new()?;
  rt.block_on(async {
    let srv = serve_local(
      &mut queue,
      &mut server,
      PktPool::new(),
      &mut vnet,
      stop.notified(),
    );
    let cli = async {
      let mut tx = PktBatch::new(PktPool::new());
      let mut pkt = tx.alloc_one(DEF_HEADROOM, DEF_TAILROOM, 64)?;
      let raw = udp6(
        Ipv6Addr::new(0x2001, 0xdb8, 1, 0, 0, 0, 0, 2),
        init_addr.addr(),
        5000,
        5001,
        b"ping",
      );
      if !pkt.put_payload(&raw) {
        return Err(TunError::NoSpace.into());
      }
      tx.push(pkt);
      peer.send_batch(&mut tx).await?;

      let mut rx = PktBatch::new(PktPool::new());
      peer.recv_batch(&mut rx).await?;
      println!(
        "echo len={}, tag={:?}",
        rx.slice()[0].payload().len(),
        &rx.slice()[0].payload()[raw.len()..]
      );
      stop.notify_one();
      Ok::<(), itun::Error>(())
    };
    let (r1, r2) = join(srv, cli).await;
    r1?;
    r2
  })?;

  println!(
    "mtu={}, addrs={:?}",
    server.ctl().mtu(),
    server.ctl().addr_li()
  );
  Ok(())
}
