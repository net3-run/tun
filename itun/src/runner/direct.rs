//! One network per native device queue on the calling core.

use core::future::{Future, pending};

use hio::Either;
use itun_pkt::{PktBatch, PktPool};
use itun_trait::{CtlSink, TunBatch, TunCtl, TunQueue, Vnet, VnetSpec};

use crate::{
  CtlServer, Error, Result,
  runner::{
    SendStop, Turn, TurnLoop,
    ctl::{CloseOnDrop, CoreCtl},
    drain_send, note_egress, poll_egress, preflight, recv_wait, select_biased, serve_core,
  },
};

/// Which half of a direct turn woke the loop.
enum Wait {
  /// Packets received, or `None` when the retry deadline fired.
  Recv(Option<usize>),
  /// Packets produced by `poll_tun_tx`.
  Egress(usize),
}

/// Direct driver: one native queue feeds one network on the same core.
///
/// Receive and transmit are interleaved rather than run in separate tasks,
/// because the [`Vnet`] contract exposes both halves behind one `&mut self`.
pub(super) struct DirectCore<'a, Q> {
  /// Queue bound to this core.
  queue: &'a mut Q,
  /// Receive batch reused every turn.
  rx: PktBatch,
  /// Egress batch reused every turn.
  tx: PktBatch,
  /// Set when egress reported no packets, so polling again would spin.
  egress_idle: bool,
}

impl<'a, Q> DirectCore<'a, Q> {
  /// Validates the geometry and allocates the two turn batches.
  pub(super) fn new(queue: &'a mut Q, pool: PktPool, spec: VnetSpec) -> Result<Self> {
    preflight(&pool, spec.headroom, spec.tailroom, spec.mtu)?;
    Ok(Self {
      queue,
      rx: PktBatch::new(pool.clone()),
      tx: PktBatch::new(pool),
      egress_idle: false,
    })
  }
}

impl<Q, V, H> TurnLoop<V, H> for DirectCore<'_, Q>
where
  Q: TunQueue<Batch = PktBatch>,
  V: Vnet<PktBatch, H>,
  H: CtlSink,
{
  fn rx(&mut self) -> &mut PktBatch {
    &mut self.rx
  }

  async fn turn(&mut self, turn: u32, vnet: &mut V, handle: &H) -> Result<Turn> {
    let Self {
      queue,
      rx,
      tx,
      egress_idle,
    } = self;
    // A device that accepts nothing keeps the packets for the next turn.
    let stuck = drain_send(&mut **queue, tx, || false, pending::<()>()).await? == SendStop::Refused;
    rx.clear();
    // Receive and egress are polled together: a network that awaits its own
    // transport to produce a packet must make progress while the device is
    // silent, and a device that never becomes writable still has the short
    // retry. A network must treat `poll_tun_tx` as cancellable, because an
    // ingress win drops it; packets it already appended stay in `tx` and are
    // sent next turn.
    let recv = async {
      let got = recv_wait(&mut **queue, rx, stuck).await?;
      Ok::<Wait, Error>(Wait::Recv(got))
    };
    let egress = async {
      let cnt = poll_egress(vnet, *egress_idle, tx, handle).await?;
      Ok::<Wait, Error>(Wait::Egress(cnt))
    };
    // Both halves are ready under saturation, and `select` is left-biased:
    // alternate the bias so a busy receive path cannot starve egress.
    let wait = match select_biased(turn.is_multiple_of(2), recv, egress).await {
      Either::Left(wait) | Either::Right(wait) => wait?,
    };
    match wait {
      Wait::Recv(Some(_)) => {
        // An ingress turn is the natural moment to ask for egress again.
        *egress_idle = false;
      }
      // The retry deadline fired: send the batch again next turn.
      Wait::Recv(None) => {}
      // A turn that produced packets loops back to the send block.
      Wait::Egress(cnt) => note_egress(egress_idle, cnt),
    }
    Ok(Turn::Again)
  }
}

/// Drives one queue and one virtual network until `stop` resolves or the
/// network returns an error.
///
/// The packet pool geometry comes from [`Vnet::spec`]: the reservations are
/// validated before the first packet, and the transmit path allocates through
/// the batch, which uses the same pool.
///
/// # Errors
///
/// Returns the first device, network or control failure. `on_detach` still runs
/// on that path, and its failure is reported only when the loop succeeded.
pub async fn serve_local<Q, C, V>(
  queue: &mut Q,
  server: &mut CtlServer<C>,
  pool: PktPool,
  vnet: &mut V,
  stop: impl Future<Output = ()>,
) -> Result<()>
where
  Q: TunQueue<Batch = PktBatch>,
  C: TunCtl,
  V: Vnet<PktBatch, crate::CtlHandle>,
{
  let (ctl, port) = server.split();
  let handle = port.handle();
  let guard = CloseOnDrop(port);
  let driver = DirectCore::new(queue, pool, vnet.spec())?;
  serve_core(
    vnet,
    &handle,
    driver,
    stop,
    Some(CoreCtl {
      ctl,
      port: &mut *guard.0,
    }),
  )
  .await
}
