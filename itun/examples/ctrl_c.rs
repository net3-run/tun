//! Runnable example: stop a local device cleanly on Ctrl+C.
//!
//! No traffic is generated: the point is the shutdown path. `serve_local`
//! parks on the mock queue, and the signal watch resolves the stop future, so
//! the network's `on_detach` runs before the call returns.

#![expect(
  clippy::disallowed_macros,
  reason = "the example prints its demo output"
)]

use core::error::Error;

use hio::Runtime;
use itun::{CtlServer, mock::MockTunPair, serve_local, stop::ctrl_c};
use itun_pkt::{PktBatch, PktPool};
use itun_trait::{CtlSink, Result as TunResult, TunBatch, TunCfg, TunCtl, TunError, Vnet};

/// Virtual network that drops every packet and only exercises lifecycle.
struct IdleVnet;

impl<C: CtlSink> Vnet<PktBatch, C> for IdleVnet {
  async fn on_tun_rx(&mut self, batch: &mut PktBatch, _ctl: &C) -> TunResult<()> {
    batch.clear();
    Ok(())
  }

  async fn poll_tun_tx(&mut self, _batch: &mut PktBatch, _ctl: &C) -> TunResult<usize> {
    Ok(0)
  }
}

fn main() -> Result<(), Box<dyn Error>> {
  let cfg = TunCfg::new().with_queue_cnt(1);
  let pair = MockTunPair::new(&cfg)?;
  let mut queue = pair
    .side_a
    .queue_li
    .into_iter()
    .next()
    .ok_or(TunError::NotFound)?;
  let mut server = CtlServer::new(pair.side_a.ctl);
  let mut vnet = IdleVnet;
  let rt = Runtime::new()?;

  println!("serving an idle mock device; press Ctrl+C to stop");
  rt.block_on(serve_local(
    &mut queue,
    &mut server,
    PktPool::new(),
    &mut vnet,
    ctrl_c(),
  ))?;
  println!("stopped cleanly, mtu={}", server.ctl().mtu());
  Ok(())
}
