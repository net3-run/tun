//! Process shutdown sources for pinned and local runs.
//!
//! [`ctrl_c`] resolves on the first Ctrl+C (`SIGINT`) and, on Unix, on
//! `SIGTERM`. It is a one-shot watch owned by the current core's hio runtime,
//! so pass it to [`run_pinned_with_stop`](crate::run_pinned_with_stop) through a
//! factory or to [`serve_local`](crate::serve_local) directly.
//!
//! A caller that renders between packets and cannot await a future can poll
//! `hio_ctrl_c::CtrlC::hit` instead; both paths share the same signal backend.

use core::future::pending;

use hio::{current_driver, signal::shutdown};

/// Resolves once the process receives Ctrl+C or, on Unix, `SIGTERM`.
///
/// The watch is armed when this future is first polled, so it must run inside
/// an hio runtime. A backend that cannot arm the watch leaves the future
/// pending forever, which keeps the device running instead of turning a missing
/// signal facility into a silent shutdown.
///
/// ```
/// # use hio::topo::Placement;
/// # use itun::{run_pinned_with_stop, stop::ctrl_c};
/// # use itun_pkt::PktBatch;
/// # use itun_trait::{CtlSink, Result, TunBatch, TunCfg, Vnet};
/// # struct Idle;
/// # impl<C: CtlSink> Vnet<PktBatch, C> for Idle {
/// #   async fn on_tun_rx(&mut self, batch: &mut PktBatch, _ctl: &C) -> Result<()> {
/// #     batch.clear();
/// #     Ok(())
/// #   }
/// #   async fn poll_tun_tx(&mut self, _batch: &mut PktBatch, _ctl: &C) -> Result<usize> {
/// #     Ok(0)
/// #   }
/// # }
/// # fn demo() -> itun::Result<()> {
/// let cfg = TunCfg::new().with_queue_cnt(2);
/// // 工厂每核调用一次；任一 future 完成就会停止全部核心。
/// run_pinned_with_stop(&cfg, Placement::default(), ctrl_c, |_| Idle)
/// # }
/// ```
pub async fn ctrl_c() {
  let driver = current_driver();
  if shutdown(&*driver).await.is_err() {
    pending::<()>().await;
  }
}
