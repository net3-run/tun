//! Receive path: one non-blocking read, virtio framing and GSO splitting.

use std::{
  io::{self, ErrorKind},
  os::fd::AsRawFd,
  ptr,
};

use hio::watch::RawPollKind;
use itun_pkt::{Ipv6View, PktBatch, PktBuf, fill_l4_csum, gso_split_with};
use itun_trait::{GsoKind, PktMeta, Result as TunResult, TunBatch, TunError, TunPkt};

use super::{
  BATCH_MAX, HOT_SPIN, LinuxTunQueue,
  virtio::{VIRTIO_NET_HDR_F_NEEDS_CSUM, VIRTIO_NET_HDR_LEN, VirtioHdr, contract_gso_kind},
};
use crate::{Error, Result};

/// Outcome of one non-blocking receive attempt.
enum ReadState {
  /// The device delivered `0` packets because it held nothing.
  Wait,
  /// A signal interrupted the call; retry immediately.
  Retry,
  /// `n` packets were appended to the batch.
  Packet(usize),
}

impl LinuxTunQueue {
  /// Maps a failed read onto the next receive state.
  ///
  /// An interrupt retries at once, while an empty descriptor parks. Any other
  /// error keeps its `io::Error` and fails the turn.
  fn rx_err(err: io::Error) -> Result<ReadState> {
    match err.kind() {
      ErrorKind::WouldBlock => Ok(ReadState::Wait),
      ErrorKind::Interrupted => Ok(ReadState::Retry),
      _ => Err(Error::Io(err)),
    }
  }

  /// Attempts one non-blocking read and appends whatever it carried.
  fn read_once(&mut self, batch: &mut PktBatch) -> Result<ReadState> {
    let mut pkt = match self.spare.take() {
      Some(pkt) => pkt,
      None => batch
        .alloc_one(self.headroom, self.tailroom, self.rx_cap)
        .map_err(Error::Tun)?,
    };
    let prefix = if self.vnet_hdr { VIRTIO_NET_HDR_LEN } else { 0 };
    if let Some(overflow) = self.gso_overflow.as_deref_mut() {
      let (n, cap_first) = {
        let Some(buf) = pkt.rx_buf_mut(prefix) else {
          return Err(Error::Headroom);
        };
        let mut iov_li = [
          libc::iovec {
            iov_base: buf.as_mut_ptr().cast(),
            iov_len: buf.len(),
          },
          libc::iovec {
            iov_base: overflow.as_mut_ptr().cast(),
            iov_len: overflow.len(),
          },
        ];
        // SAFETY: both `iov_li` entries reference live writable buffers (`pkt`'s
        // backing block and `self.gso_overflow`), and `fd` stays open for the call.
        let n = unsafe { libc::readv(self.fd.as_raw_fd(), iov_li.as_mut_ptr(), 2) };
        if n < 0 {
          let err = io::Error::last_os_error();
          self.park_spare(pkt);
          return Self::rx_err(err);
        }
        (n as usize, buf.len())
      };
      if n == 0 {
        return Err(Error::Tun(TunError::Closed));
      }
      if n <= cap_first {
        // SAFETY: `readv` initialized `n` bytes starting at `rx_buf_mut(prefix)`.
        if !unsafe { pkt.commit_rx(prefix, n) } {
          return Err(Error::InvalidCfg);
        }
        return self.finish_rx(pkt, batch);
      }
      let pay_cap = n.saturating_sub(prefix);
      // A 64 KiB GSO super-packet can exceed even the largest pool block once
      // both reservations are added. The `readv` already consumed the bytes,
      // so the only graceful option is to drop this one packet and keep the
      // receive turn alive instead of failing the whole batch. The fallback may
      // leave no tailroom: this carrier is only ever split by `gso_split_with`,
      // which re-reserves the queue geometry, or dropped before it reaches a
      // caller, so no shortened tailroom escapes.
      let Some(mut big) = batch
        .alloc_one(self.headroom, self.tailroom, pay_cap)
        .or_else(|_| batch.alloc_one(self.headroom, 0, pay_cap))
        .ok()
      else {
        self.park_spare(pkt);
        return Ok(ReadState::Retry);
      };
      {
        let Some(dst) = big.rx_buf_mut(prefix) else {
          return Err(Error::Headroom);
        };
        if dst.len() < n {
          return Err(Error::InvalidCfg);
        }
        let Some(src_first) = pkt.rx_buf_mut(prefix) else {
          return Err(Error::Headroom);
        };
        // SAFETY: `readv` initialized `cap_first` bytes in `src_first` and
        // `n - cap_first` bytes in `overflow`, and `dst` is a disjoint allocation.
        unsafe {
          ptr::copy_nonoverlapping(src_first.as_ptr(), dst.as_mut_ptr(), cap_first);
          ptr::copy_nonoverlapping(
            overflow.as_ptr(),
            dst.as_mut_ptr().add(cap_first),
            n - cap_first,
          );
        }
      }
      self.park_spare(pkt);
      // SAFETY: `dst` now holds `n` initialized bytes at `rx_buf_mut(prefix)`.
      if !unsafe { big.commit_rx(prefix, n) } {
        return Err(Error::InvalidCfg);
      }
      return self.finish_rx(big, batch);
    }

    let Some(buf) = pkt.rx_buf_mut(prefix) else {
      return Err(Error::Headroom);
    };
    // SAFETY: the kernel writes at most `buf.len()` bytes into the block this
    // packet owns, and the descriptor is open for the whole call.
    let n = unsafe { libc::read(self.fd.as_raw_fd(), buf.as_mut_ptr().cast(), buf.len()) };
    if n < 0 {
      let err = io::Error::last_os_error();
      self.park_spare(pkt);
      return Self::rx_err(err);
    }
    let n = n as usize;
    if n == 0 {
      return Err(Error::Tun(TunError::Closed));
    }
    // SAFETY: the successful read initialized exactly `n` bytes beginning at
    // the pointer `rx_buf_mut` returned for the same prefix.
    if !unsafe { pkt.commit_rx(prefix, n) } {
      return Err(Error::InvalidCfg);
    }
    self.finish_rx(pkt, batch)
  }

  /// Classifies one received packet, strips its framing and appends it.
  ///
  /// Every rejection parks the empty packet in `spare` for the next read, so a
  /// filter storm never allocates a fresh pool block per packet. A runt frame
  /// is the exception: its head already moved past the framing, and
  /// [`Self::park_spare`] refuses it so the reservation cannot erode.
  fn finish_rx(&mut self, mut pkt: PktBuf, batch: &mut PktBatch) -> Result<ReadState> {
    let mut meta = PktMeta::default();
    if self.vnet_hdr {
      let Some(hdr) = VirtioHdr::decode(pkt.payload()) else {
        // `commit_rx` already moved the head past the framing, so this packet
        // can no longer serve as an empty receive slot: parking it would shift
        // every later window and erode the promised headroom.
        self.park_spare(pkt);
        return Ok(ReadState::Retry);
      };
      if !pkt.pull_head(VIRTIO_NET_HDR_LEN) {
        self.park_spare(pkt);
        return Ok(ReadState::Retry);
      }
      let Some(kind) = contract_gso_kind(hdr.gso_type) else {
        self.park_spare(pkt);
        return Ok(ReadState::Retry);
      };
      meta.gso_kind = kind;
      meta.gso_size = hdr.gso_size;
      meta.csum_start = hdr.csum_start;
      meta.csum_offset = hdr.csum_offset;
      meta.needs_csum = hdr.flags & VIRTIO_NET_HDR_F_NEEDS_CSUM != 0;
    }
    let Some(view) = Ipv6View::parse(pkt.payload()) else {
      self.park_spare(pkt);
      return Ok(ReadState::Retry);
    };
    if !view.should_keep(self.filter) {
      self.park_spare(pkt);
      return Ok(ReadState::Retry);
    }
    meta.flow_hash = view.flow_hash();
    if meta.gso_kind != GsoKind::None {
      pkt.set_meta(meta);
      // The split validates the descriptor itself: a zero segment size, a
      // malformed transport header or an extreme expansion all fail without
      // dividing, so the receive turn never aborts on one bad packet.
      let base = batch.len();
      return match gso_split_with(&pkt, batch, self.headroom, self.tailroom) {
        // A split always produces at least one segment, so a zero count is not
        // a case this loop can see.
        Ok(cnt) => {
          // The segments are fresh buffers, so the aggregate's carrier can go
          // back to the pool instead of being dropped after one read.
          self.park_spare(pkt);
          Ok(ReadState::Packet(cnt))
        }
        Err(_) => {
          // A failed split may have appended a prefix of the segments; the
          // super-packet is dropped, so those segments must never reach the
          // wire half-formed.
          while batch.len() > base {
            batch.pop();
          }
          self.park_spare(pkt);
          Ok(ReadState::Retry)
        }
      };
    }
    if meta.needs_csum {
      // The checksum is now complete on the wire bytes; leaving `needs_csum`
      // set would mis-flag a forwarded or echoed packet as still incomplete.
      if !fill_l4_csum(pkt.payload_mut()) {
        // Not a transport this crate can finish, so it would be rejected on
        // the way out anyway; dropping it here keeps one bad packet from
        // failing the whole transmit turn.
        self.park_spare(pkt);
        return Ok(ReadState::Retry);
      }
      meta.needs_csum = false;
      meta.csum_start = 0;
      meta.csum_offset = 0;
    }
    pkt.set_meta(meta);
    batch.push(pkt);
    Ok(ReadState::Packet(1))
  }

  /// Runs one receive turn until the device is empty or the budget is spent.
  pub(super) async fn recv_impl(&mut self, batch: &mut PktBatch) -> TunResult<usize> {
    let mut got = 0;
    let mut turn = 0;
    // A delivered batch proves the peer is feeding the descriptor, so the next
    // batch usually arrives within a few microseconds; retrying without
    // parking avoids one scheduler round trip per batch under load. An idle
    // queue parks after its first empty turn and never spends the budget.
    // The turn bound keeps one call finite even under a filter storm, so the
    // task returns to `stop` and its other futures between batches.
    let mut spin = if self.hot { HOT_SPIN } else { 0 };
    loop {
      // One read per turn bounds the syscalls even when every packet is
      // filtered away and never reaches the batch. The budget counts what this
      // call appended, not the caller's existing contents: `Ok(0)` stays the
      // empty-device signal even when the batch arrived non-empty.
      if turn >= BATCH_MAX || got >= BATCH_MAX {
        break;
      }
      turn += 1;
      match self.read_once(batch)? {
        ReadState::Packet(cnt) => got += cnt,
        ReadState::Retry => continue,
        ReadState::Wait => {
          if got > 0 {
            break;
          }
          if spin == 0 {
            // The trailing assignment after the loop clears `hot`; parking is
            // the one place that must also stop claiming a hot queue.
            self.hot = false;
            self.park(RawPollKind::Read).await?;
          } else {
            spin -= 1;
          }
        }
      }
    }
    self.hot = got > 0;
    Ok(got)
  }
}
