//! Multi-queue TUN device and its zero-copy packet path.
//!
//! Every queue owns one `/dev/net/tun` descriptor opened with `O_NONBLOCK`. An
//! empty queue hands the descriptor to the `hio` watcher and resumes when the
//! kernel reports readiness, which avoids the `-EAGAIN` spin of a raw
//! `IORING_OP_READ` loop on a TUN descriptor.
//!
//! With `IFF_VNET_HDR` the ten-byte virtio header is read directly into the
//! packet's headroom and stripped with a pointer bump, so neither receive nor
//! transmit ever moves or clears the payload.

mod open;
mod rx;
mod tx;
mod virtio;

use std::{
  io::{self, ErrorKind},
  mem::MaybeUninit,
  os::fd::{AsRawFd, OwnedFd},
};

use hio::{
  try_current_driver,
  watch::{RawPollKind, wait_raw_fd},
};
use itun_pkt::{FilterCfg, GroTable, PktBatch, PktBuf, block_cap, max_block_byte};
use itun_trait::{Result as TunResult, TunCfg, TunError, TunPkt, TunQueue};
pub use open::LinuxTun;
pub(crate) use virtio::VIRTIO_NET_HDR_LEN;
#[cfg(feature = "test-util")]
pub(crate) use virtio::{VIRTIO_NET_HDR_F_NEEDS_CSUM, VIRTIO_NET_HDR_GSO_UDP_L4};

use crate::{Error, Result};

/// Packets one receive or send turn moves before returning to the caller.
const BATCH_MAX: usize = 64;

/// Extra non-blocking receive turns a hot queue spends before parking.
///
/// A delivered batch proves the peer is feeding the descriptor, so the next
/// batch usually arrives within a few microseconds; a few immediate retries
/// after an empty read save one scheduler round trip through `wait_raw_fd` per
/// batch. Raising the budget further showed no measurable gain on the real
/// device benchmark, so it stays small: an idle queue parks on its first empty
/// turn because the budget only refills after a delivered batch.
const HOT_SPIN: u32 = 3;

/// Headroom of the test queue, matching [`TunCfg::new`].
#[cfg(feature = "test-util")]
const TEST_HEADROOM: u16 = 128;

/// Tailroom of the test queue, matching [`TunCfg::new`].
#[cfg(feature = "test-util")]
const TEST_TAILROOM: u16 = 32;

/// MTU of the test queue, matching [`TunCfg::new`].
#[cfg(feature = "test-util")]
const TEST_MTU: u32 = 1500;

/// One receive and send queue of a Linux TUN device.
pub struct LinuxTunQueue {
  /// Queue descriptor opened with `O_NONBLOCK`.
  fd: OwnedFd,
  /// Queue index among the device queues.
  idx: u16,
  /// Whether the virtio header is framed on every packet.
  vnet_hdr: bool,
  /// Bytes reserved before the payload.
  headroom: usize,
  /// Bytes reserved after the payload.
  tailroom: usize,
  /// Single-packet receive capacity (`K2` class when `headroom + tailroom + rx_cap <= 2048`).
  rx_cap: usize,
  /// Whether the kernel accepted `TUN_F_USO6`, which gates UDP TX coalescing.
  udp_gso: bool,
  /// Transmit-side coalescer that merges same-flow segments into super-packets
  /// so one writev moves a whole burst and the kernel re-segments it in one
  /// pass, exactly like the vhost path it feeds.
  gro: GroTable,
  /// Reusable 64 KiB overflow buffer for GSO super-packets larger than the
  /// MTU-sized fast slot when `vnet_hdr` is set.
  gso_overflow: Option<Box<[MaybeUninit<u8>]>>,
  /// Scratch virtio header handed to `writev`, so a transmit never mutates
  /// the packet it frames.
  hdr: [u8; VIRTIO_NET_HDR_LEN],
  /// Categories of received noise to drop.
  filter: FilterCfg,
  /// Recycled empty receive packet kept across `-EAGAIN` or dropped packets.
  spare: Option<PktBuf>,
  /// Whether the last receive turn delivered a packet, which grants the
  /// hot-spin budget of [`HOT_SPIN`] turns before the next park.
  hot: bool,
}

impl LinuxTunQueue {
  /// Builds one queue around an already configured descriptor.
  ///
  /// `udp_gso` reports whether the device-wide offload negotiation accepted
  /// `TUN_F_USO6`; only then may transmit coalescing merge UDP datagrams.
  fn new(fd: OwnedFd, idx: u16, cfg: &TunCfg, udp_gso: bool) -> Result<Self> {
    let headroom = usize::from(cfg.headroom);
    let tailroom = usize::from(cfg.tailroom);
    if cfg.vnet_hdr && headroom < VIRTIO_NET_HDR_LEN {
      return Err(Error::Headroom);
    }
    if !itun_pkt::cfg_fits_block(cfg.headroom, cfg.tailroom, cfg.mtu) {
      return Err(Error::InvalidCfg);
    }
    let rx_cap = block_cap(cfg.headroom, cfg.tailroom, cfg.mtu).ok_or(Error::InvalidCfg)?;
    let gso_overflow = cfg
      .vnet_hdr
      .then(|| Box::new_uninit_slice(max_block_byte()));
    Ok(Self {
      fd,
      idx,
      vnet_hdr: cfg.vnet_hdr,
      headroom,
      tailroom,
      rx_cap,
      udp_gso,
      gro: GroTable::new(),
      gso_overflow,
      hdr: [0; VIRTIO_NET_HDR_LEN],
      filter: FilterCfg {
        drop_link_local: cfg.drop_link_local,
        drop_multicast: cfg.drop_multicast,
      },
      spare: None,
      hot: false,
    })
  }

  /// Builds a queue around a caller-owned descriptor without a real TUN device.
  ///
  /// Test-only: ships behind the `test-util` feature so the integration tests
  /// can drive the packet path over a datagram socket pair.
  #[cfg(feature = "test-util")]
  pub fn test_queue(fd: OwnedFd, vnet_hdr: bool) -> Self {
    Self {
      fd,
      idx: 0,
      vnet_hdr,
      headroom: usize::from(TEST_HEADROOM),
      tailroom: usize::from(TEST_TAILROOM),
      rx_cap: block_cap(TEST_HEADROOM, TEST_TAILROOM, TEST_MTU)
        .expect("the default test geometry fits one block"),
      udp_gso: vnet_hdr,
      gro: GroTable::new(),
      gso_overflow: vnet_hdr.then(|| Box::new_uninit_slice(max_block_byte())),
      hdr: [0; VIRTIO_NET_HDR_LEN],
      filter: FilterCfg::strict(),
      spare: None,
      hot: false,
    }
  }

  /// Keeps `pkt` for the next receive turn when it still has its full
  /// headroom, and lets it return to the pool otherwise.
  ///
  /// A packet whose headroom already moved cannot serve as an empty receive
  /// slot: the next read would start shifted and the reservation would shrink
  /// with every rejected packet.
  fn park_spare(&mut self, pkt: PktBuf) {
    // `commit_rx` rewrites the payload length on the next read, so only the
    // head offset has to be intact for the packet to serve as an empty slot.
    if pkt.headroom() == self.headroom {
      self.spare = Some(pkt);
    }
  }

  /// Parks the queue on its descriptor until `kind` reports readiness.
  ///
  /// The `hio` watcher needs an installed driver; without one the queue reports
  /// the same unsupported state as the other backends instead of panicking
  /// inside the watch registration. A hang-up with no matching readiness is the
  /// device closing under us.
  pub(super) async fn park(&self, kind: RawPollKind) -> Result<()> {
    if try_current_driver().is_none() {
      return Err(Error::Tun(TunError::NotSupported));
    }
    let ready = wait_raw_fd(self.fd.as_raw_fd(), kind)
      .await
      .map_err(|err| Error::Io(err.into()))?;
    if ready.err {
      return Err(Error::Io(io::Error::from(ErrorKind::ConnectionAborted)));
    }
    let live = match kind {
      RawPollKind::Read => ready.readable,
      RawPollKind::Write => ready.writable,
      RawPollKind::ReadWrite => ready.readable || ready.writable,
    };
    if ready.hup && !live {
      return Err(Error::Tun(TunError::Closed));
    }
    Ok(())
  }
}

impl TunQueue for LinuxTunQueue {
  type Batch = PktBatch;

  fn queue_idx(&self) -> u16 {
    self.idx
  }

  async fn recv_batch(&mut self, batch: &mut Self::Batch) -> TunResult<usize> {
    self.recv_impl(batch).await
  }

  async fn send_batch(&mut self, batch: &mut Self::Batch) -> TunResult<usize> {
    self.send_impl(batch).await
  }
}
