//! Batched packet queue over a Darwin `utun` control socket.
//!
//! One XNU control socket is one queue at any `queue_cnt`: the facade compares
//! the returned queue count with the requirement and fans the multi-core load
//! out from this single queue.
//!
//! `msg` holds the wire header and the batched-call structures, `sock` opens
//! the control socket and probes the private symbols, and `rx` / `tx` carry
//! the receive and transmit paths. Every Darwin system call sits behind
//! `#[cfg(target_os = "macos")]`; the wire-format helpers compile and are
//! tested on every platform.

#[cfg(any(target_os = "macos", feature = "test-util"))]
pub(crate) mod msg;

#[cfg(target_os = "macos")]
mod rx;
#[cfg(target_os = "macos")]
mod sock;
#[cfg(target_os = "macos")]
mod tx;

#[cfg(target_os = "macos")]
use std::{
  array::from_fn,
  io::Error as IoError,
  os::fd::{AsRawFd, OwnedFd},
  ptr::null_mut,
};

#[cfg(target_os = "macos")]
use hio::{
  try_current_driver,
  watch::{RawPollKind, wait_raw_fd},
};
#[cfg(target_os = "macos")]
use hio_mac::{RecvX, SendX, msg_x};
#[cfg(target_os = "macos")]
use hio_reactor::udp::MsghdrX;
#[cfg(target_os = "macos")]
use itun_pkt::{FilterCfg, PktBatch, PktBuf};
#[cfg(target_os = "macos")]
use itun_trait::{Result as TunResult, TunCfg, TunError, TunQueue};
#[cfg(target_os = "macos")]
use libc::iovec;

#[cfg(target_os = "macos")]
use self::msg::{RECV_MAX, UTUN_AF_INET6, UTUN_HDR_LEN, utun_hdr_encode, utun_unit};
#[cfg(target_os = "macos")]
use self::sock::{open_utun, utun_name};

/// Empty scatter/gather entry used to prefill [`MacTunQueue::iov_li`].
#[cfg(target_os = "macos")]
const IOV_EMPTY: iovec = iovec {
  iov_base: null_mut(),
  iov_len: 0,
};

/// One receive and send queue of a `utun` device.
///
/// All scratch tables are preallocated: a steady-state turn allocates only
/// pool packets, never heap memory.
#[cfg(target_os = "macos")]
pub struct MacTunQueue {
  /// Open control socket.
  fd: OwnedFd,
  /// Interface name the kernel assigned.
  name: String,
  /// Payload capacity of one packet.
  mtu: usize,
  /// Bytes reserved before every payload.
  headroom: usize,
  /// Bytes reserved after every payload.
  tailroom: usize,
  /// Noise categories dropped on receive.
  filter: FilterCfg,
  /// Four-byte family header of every receive and send slot.
  hdr_li: [[u8; UTUN_HDR_LEN]; RECV_MAX],
  /// Two vector entries per slot: family header then payload.
  iov_li: [iovec; RECV_MAX * 2],
  /// One message header per slot.
  msg_li: [MsghdrX; RECV_MAX],
  /// Pool packets prepared for the current receive turn.
  slot_li: [Option<PktBuf>; RECV_MAX],
  /// Resolved `recvmsg_x`, or `None` for the per-message fallback.
  recv_x: Option<RecvX>,
  /// Resolved `sendmsg_x`, or `None` for the per-message fallback.
  send_x: Option<SendX>,
  /// Whether the last receive turn saw datagrams, which grants the hot-spin
  /// budget of `rx::HOT_SPIN` turns before the next park.
  hot: bool,
  /// Largest datagram one receive slot can hold with the open geometry.
  rx_cap: usize,
}

#[cfg(target_os = "macos")]
impl MacTunQueue {
  /// Opens one `utun` queue described by `cfg`.
  ///
  /// An empty name or `utun` lets the kernel assign the unit; `utun<N>` asks
  /// for a specific one.
  ///
  /// # Errors
  ///
  /// Returns the configuration rejection, the control-socket failure, or the
  /// failure of any socket option that must hold for the queue to work. Buffer
  /// and pending-packet tuning is best effort and never fails the open.
  pub fn open(cfg: &TunCfg) -> crate::Result<Self> {
    cfg.validate()?;
    // The geometry check runs before the interface exists, so a rejected
    // reservation never leaves a freshly created utun behind.
    if !itun_pkt::cfg_fits_block(cfg.headroom, cfg.tailroom, cfg.mtu) {
      return Err(TunError::InvalidMtu(cfg.mtu).into());
    }
    let unit = utun_unit(&cfg.name)?;
    let fd = open_utun(unit)?;
    let name = utun_name(&fd)?;
    let mtu = usize::try_from(cfg.mtu).map_err(|_| TunError::InvalidMtu(cfg.mtu))?;
    // A receive slot spans the whole block after the headroom, but the last
    // `tailroom` bytes stay reserved for whatever the pipeline appends, so the
    // block class decides how large a frame this queue can carry.
    let rx_cap = itun_pkt::block_cap(cfg.headroom, cfg.tailroom, cfg.mtu)
      .ok_or(TunError::InvalidMtu(cfg.mtu))?;
    let mx = msg_x();
    Ok(Self {
      fd,
      name,
      mtu,
      headroom: usize::from(cfg.headroom),
      tailroom: usize::from(cfg.tailroom),
      filter: FilterCfg {
        drop_link_local: cfg.drop_link_local,
        drop_multicast: cfg.drop_multicast,
      },
      hdr_li: [utun_hdr_encode(UTUN_AF_INET6); RECV_MAX],
      iov_li: [IOV_EMPTY; RECV_MAX * 2],
      msg_li: [MsghdrX::EMPTY; RECV_MAX],
      slot_li: from_fn(|_| None),
      recv_x: mx.recv,
      send_x: mx.send,
      hot: false,
      rx_cap,
    })
  }

  /// Interface name the kernel assigned.
  #[inline]
  pub fn name(&self) -> &str {
    &self.name
  }

  /// Largest MTU this queue can receive while keeping the tailroom reserved.
  ///
  /// A slot reads into the whole block after the headroom, so a larger frame
  /// is only truncated past `block - headroom`; the bound is tighter than that
  /// because a frame that runs into the tailroom would break the reservation
  /// the pipeline makes for whatever it appends.
  #[inline]
  pub fn mtu_bound(&self) -> u32 {
    u32::try_from(self.rx_cap).unwrap_or(u32::MAX)
  }

  /// Waits until the control socket is ready in `kind`, or reports teardown.
  ///
  /// # Errors
  ///
  /// Returns [`TunError::NotSupported`] without a hio runtime, mirroring the
  /// other backends: a caller driving the queue by hand gets a clean exit
  /// instead of an `Ok(0)` that would spin the runner forever.
  async fn wait_ready(&self, kind: RawPollKind) -> TunResult<()> {
    if try_current_driver().is_none() {
      return Err(TunError::NotSupported);
    }
    let ready = wait_raw_fd(self.fd.as_raw_fd(), kind)
      .await
      .map_err(|err| TunError::Io(IoError::from(err)))?;
    // The watcher reports a torn-down utun as EOF or error readiness; a
    // caller that ignores it would park and wake forever.
    let ready_dir = match kind {
      RawPollKind::Write => ready.writable,
      _ => ready.readable,
    };
    if ready.err || (ready.hup && !ready_dir) {
      return Err(TunError::Closed);
    }
    Ok(())
  }
}

#[cfg(target_os = "macos")]
impl TunQueue for MacTunQueue {
  type Batch = PktBatch;

  #[inline]
  fn queue_idx(&self) -> u16 {
    0
  }

  async fn recv_batch(&mut self, batch: &mut PktBatch) -> TunResult<usize> {
    self.recv_batch_impl(batch).await
  }

  async fn send_batch(&mut self, batch: &mut PktBatch) -> TunResult<usize> {
    self.send_batch_impl(batch).await
  }
}
