//! Transmit path: coalescing, virtio framing and write backpressure.

use std::{
  io::{self, ErrorKind},
  os::fd::AsRawFd,
};

use hio::watch::RawPollKind;
use itun_pkt::{PktBatch, PktBuf, wire_ready};
use itun_trait::{Result as TunResult, TunBatch, TunError, TunPkt};

use super::{
  LinuxTunQueue,
  virtio::{VIRTIO_NET_HDR_LEN, gso_kernel_ok, virtio_scratch},
};
use crate::Error;

impl LinuxTunQueue {
  /// Runs one transmit turn over `batch`.
  pub(super) async fn send_impl(&mut self, batch: &mut PktBatch) -> TunResult<usize> {
    if self.vnet_hdr {
      // A descriptor from the virtual network is not trusted: the kernel
      // rejects a UDP aggregate past its segment cap, and one rejected
      // descriptor would fail the whole write and end this queue. Invalid
      // packets are removed before coalescing, for a single-packet batch as
      // well as a multi-packet one.
      batch.retain(gso_kernel_ok);
    }
    if !self.vnet_hdr {
      // Without the virtio header the kernel neither segments nor completes a
      // checksum, so offloaded packets become wire-ready here.
      wire_ready(batch, self.headroom, self.tailroom);
    } else if batch.len() >= 2 {
      // Transmit coalescing: merge same-flow segments into super-packets so
      // one writev moves the whole burst and the kernel re-segments it in one
      // pass. UDP merges only when the device negotiated `TUN_F_USO6`, and a
      // flow that outgrows the 16-bit payload length simply starts a fresh
      // aggregate, so the batch stays wire-correct whatever the burst size.
      // A failure means some packets were already folded into aggregates, so
      // the caller could never resend them: drop the batch instead of leaving
      // poisoned contents behind.
      if let Err(err) = self.gro.coalesce_with(batch, self.udp_gso) {
        batch.clear();
        return Err(Error::Pkt(err).into());
      }
    }
    // With coalescing active `sent` counts device submissions (super-packets),
    // not the packets the caller handed in; the batch is empty exactly when
    // every submission was accepted, which is the property callers rely on.
    let mut sent = 0;
    // Entries accepted or dropped, including the packets a bad descriptor
    // removed; the caller compares this with zero to tell an empty batch from
    // backpressure.
    let mut consumed = 0;
    while sent < batch.len() {
      let total = batch.slice_mut()[sent].payload().len();
      let framed = self.vnet_hdr;
      // A zero-length payload is a framing failure, not backpressure. The same
      // goes for a descriptor this backend cannot frame: both are malformed
      // input from the virtual network, so the packet leaves the batch and the
      // rest of the turn stays alive. Packets accepted before it are already
      // on the wire, so they leave with it.
      let ready = total > 0
        && (!framed || {
          let pkt = &mut batch.slice_mut()[sent];
          let meta = pkt.meta();
          virtio_scratch(meta, pkt.payload_mut(), &mut self.hdr).is_ok()
        });
      if !ready {
        batch.drop_front(sent + 1);
        consumed += sent + 1;
        sent = 0;
        continue;
      }
      match self
        .write_pkt(&mut batch.slice_mut()[sent], framed, total)
        .await
      {
        Ok(()) => {
          sent += 1;
          consumed += 1;
        }
        Err(err) => {
          // The accepted prefix is gone. A short write also put part of the
          // failing packet on the wire, so that packet leaves with it; any
          // other failure never started it.
          let drop_cnt = sent + usize::from(is_short_write(&err));
          batch.drop_front(drop_cnt);
          return Err(err);
        }
      }
    }
    batch.drop_front(sent);
    Ok(consumed)
  }

  /// Writes one framed packet, parking until the descriptor accepts it.
  ///
  /// `writev` frames the payload with the per-queue scratch header, so a
  /// failure anywhere leaves the packet untouched and a retried packet never
  /// carries a second virtio header. Backpressure parks through the same
  /// helper the receive path uses; the caller drops the unaccepted prefix when
  /// the park itself fails.
  async fn write_pkt(&mut self, pkt: &mut PktBuf, framed: bool, total: usize) -> TunResult<()> {
    loop {
      // SAFETY: the scratch header and the initialized payload stay alive for
      // the call and the descriptor stays open. An unframed queue writes the
      // payload directly, which saves the kernel one iovec walk.
      let n = unsafe {
        let payload = pkt.payload_mut();
        if framed {
          let mut iov = [
            libc::iovec {
              iov_base: self.hdr.as_mut_ptr().cast(),
              iov_len: VIRTIO_NET_HDR_LEN,
            },
            libc::iovec {
              iov_base: payload.as_mut_ptr().cast(),
              iov_len: payload.len(),
            },
          ];
          libc::writev(self.fd.as_raw_fd(), iov.as_mut_ptr(), 2)
        } else {
          libc::write(
            self.fd.as_raw_fd(),
            payload.as_mut_ptr().cast(),
            payload.len(),
          )
        }
      };
      if n >= 0 {
        let expect = if framed {
          total + VIRTIO_NET_HDR_LEN
        } else {
          total
        };
        if n as usize != expect {
          // The datagram was written only in part, so it must not be retried.
          return Err(TunError::Io(io::Error::from(ErrorKind::WriteZero)));
        }
        return Ok(());
      }
      let err = io::Error::last_os_error();
      match err.kind() {
        ErrorKind::Interrupted => continue,
        ErrorKind::WouldBlock => self.park(RawPollKind::Write).await?,
        _ => return Err(TunError::Io(err)),
      }
    }
  }
}

/// Whether `err` reports a write the device accepted only in part.
///
/// Such a packet is already half on the wire and must not be retried, unlike an
/// error raised before the syscall moved any byte.
fn is_short_write(err: &TunError) -> bool {
  matches!(err, TunError::Io(io) if io.kind() == ErrorKind::WriteZero)
}
