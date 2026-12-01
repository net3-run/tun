//! Per-queue packet ingress and egress.

use core::future::Future;

use crate::{Result, TunBatch};

/// One receive and send queue of the virtual NIC.
///
/// A queue belongs to exactly one core thread, so its future never has to be
/// `Send`. The owner passes the batch in: the pool allocation behind it is
/// reused on every turn instead of being recreated per call.
pub trait TunQueue {
  /// Batch this queue fills and drains.
  type Batch: TunBatch;

  /// Index of this queue among the device queues.
  fn queue_idx(&self) -> u16;

  /// Receives one batch from the device.
  ///
  /// Appends to whatever `batch` already holds and resolves with the number of
  /// packets appended, so a caller that wants a fresh batch clears it before
  /// this call and reads the count as the delta. `Ok(0)` means the queue holds
  /// nothing right now, which is the only signal a backend reports for an empty
  /// device.
  ///
  /// Cancellation safe: dropping this future before it resolves must leave
  /// `batch` exactly as it was. A runner selects this future against a stop
  /// signal, and a losing branch is dropped mid-flight.
  fn recv_batch<'a>(
    &'a mut self,
    batch: &'a mut Self::Batch,
  ) -> impl Future<Output = Result<usize>> + use<'a, Self>;

  /// Sends one batch to the device.
  ///
  /// Resolves with the number of leading batch entries the device consumed;
  /// the rest stays in `batch` for the next turn. A backend may merge entries
  /// into one submission before sending, so this can be smaller than the
  /// number of packets the caller handed in: in that case an entry of the
  /// remaining batch may represent several merged packets.
  ///
  /// # Errors
  ///
  /// A failure means the batch may already have been partially consumed: the
  /// packets the device accepted are gone, and what remains is unspecified. The
  /// caller must drop the batch instead of retrying it, which is what every
  /// in-tree backend assumes, so a failure never repeats a packet on the wire.
  ///
  /// Cancellation safety does not apply: a dropped send may already have moved
  /// packets, so the caller only drops this future when it is tearing the
  /// device down.
  fn send_batch<'a>(
    &'a mut self,
    batch: &'a mut Self::Batch,
  ) -> impl Future<Output = Result<usize>> + use<'a, Self>;
}
