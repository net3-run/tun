//! Downstream virtual network contract.

use core::future::{Future, ready};

use crate::{
  CtlSink, Result, TunBatch,
  cfg::{DEF_HEADROOM, DEF_MTU, DEF_TAILROOM},
};

/// Buffer geometry a virtual network needs from the device.
///
/// A network that prepends its own encapsulation header asks for that much
/// headroom here and then writes in place instead of copying the payload. Each
/// core owns its own pool, so the network does not size one; the runner only
/// verifies this geometry against the device before the first packet.
///
/// [`crate::TunCfg`] stays authoritative for the receive buffers, because the
/// device reserves that geometry when it opens. A network may ask for less than
/// the configured reservation, never for more: the core-pinned runner rejects
/// such a network instead of handing it a narrower block than promised. A
/// single-queue entry point has no `TunCfg` to compare against, so its caller
/// owns that check.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VnetSpec {
  /// Bytes reserved before the payload.
  pub headroom: u16,
  /// Bytes reserved after the payload, for an AEAD tag and trailer.
  pub tailroom: u16,
  /// Largest IPv6 packet the network will hand over.
  pub mtu: u32,
}

impl VnetSpec {
  /// Default geometry, matching the [`crate::TunCfg`] defaults.
  pub const fn new() -> Self {
    Self {
      headroom: DEF_HEADROOM,
      tailroom: DEF_TAILROOM,
      mtu: DEF_MTU,
    }
  }
}

impl Default for VnetSpec {
  fn default() -> Self {
    Self::new()
  }
}

/// One virtual network riding on the IPv6 NIC.
///
/// The runner drives the lifecycle exactly once: [`Vnet::on_attach`], then the
/// receive and transmit halves on every loop turn, then [`Vnet::on_detach`].
/// The control sink is passed per call rather than stored, so a network holds
/// no handle to the device and cannot outlive it.
pub trait Vnet<B: TunBatch, C: CtlSink> {
  /// Geometry this network needs; defaults to [`VnetSpec::new`].
  fn spec(&self) -> VnetSpec {
    VnetSpec::new()
  }

  /// Runs before the first packet, typically to claim local IPv6 addresses and
  /// routes through `ctl`.
  fn on_attach<'a>(
    &'a mut self,
    _ctl: &'a C,
  ) -> impl Future<Output = Result<()>> + use<'a, Self, B, C> {
    ready(Ok(()))
  }

  /// Handles one batch received from the device.
  ///
  /// The runner reuses the batch for the next turn, so a network copies out
  /// whatever it keeps instead of holding on to the packets.
  fn on_tun_rx<'a>(
    &'a mut self,
    batch: &'a mut B,
    ctl: &'a C,
  ) -> impl Future<Output = Result<()>> + use<'a, Self, B, C>;

  /// Fills `batch` with packets to send and reports how many were produced.
  ///
  /// The runner calls this with an empty batch, so `Ok(n)` appends exactly `n`
  /// packets and `batch.len()` equals `n` when the future resolves. Returning
  /// `Ok(0)` leaves the transmit path idle until the next device packet (or a
  /// worker reply on a fan-out device) re-arms it.
  ///
  /// The runner polls this concurrently with device receive, and drops the
  /// future when a packet arrives first. A network may therefore append
  /// packets before its final poll, but every packet already in the batch must
  /// be sendable on its own: the runner sends that prefix before polling again.
  /// A fan-out worker's uplink ring is lossy, so a full ring drops that prefix.
  fn poll_tun_tx<'a>(
    &'a mut self,
    batch: &'a mut B,
    ctl: &'a C,
  ) -> impl Future<Output = Result<usize>> + use<'a, Self, B, C>;

  /// Runs after the last packet, typically to release what [`Vnet::on_attach`]
  /// claimed.
  fn on_detach<'a>(
    &'a mut self,
    _ctl: &'a C,
  ) -> impl Future<Output = Result<()>> + use<'a, Self, B, C> {
    ready(Ok(()))
  }
}
