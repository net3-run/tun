//! Batched receive path of a `utun` queue.
//!
//! A receive turn allocates up to `RECV_MAX` pool packets, points the second
//! `iovec` of each message straight at the packet payload and the first at a
//! four-byte protocol-family scratch slot, then moves the whole batch with one
//! `recvmsg_x`. What the kernel wrote is published without a copy or a clear
//! pass.

use std::{
  io::{Error as IoError, ErrorKind},
  os::fd::AsRawFd,
};

use hio::{IoError as HioIoError, watch::RawPollKind};
use hio_mac::msg_x_unavailable;
use hio_reactor::udp::MsghdrX;
use itun_pkt::{Ipv6View, PktBatch};
use itun_trait::{Result as TunResult, TunBatch, TunError, TunPkt};
use libc::{MSG_TRUNC, c_uint, iovec, recvmsg};

use super::{
  MacTunQueue,
  msg::{UTUN_AF_INET6, UTUN_HDR_LEN, utun_hdr_af},
};

/// Extra non-blocking receive turns a hot queue spends before parking.
///
/// A bursty pipeline keeps feeding the socket while the serving task runs, so
/// a few immediate retries after a delivered batch save one scheduler
/// round trip through the queue's readiness wait per batch. An idle queue
/// never spends them because the retry budget only refills after a delivered
/// batch.
const HOT_SPIN: u32 = 3;

/// Receive turns one `recv_batch` call may spend, bounding the loop even
/// when every datagram is filtered away as noise.
const TURN_MAX: usize = 64;

/// Outcome of one non-blocking receive attempt.
enum Recv {
  /// The kernel reported datagrams; `kept` of them reached the batch.
  Data {
    /// Packets appended to the batch.
    kept: usize,
  },
  /// The socket had nothing queued.
  Empty,
}

impl MacTunQueue {
  /// Reads at most one batch worth of datagrams without blocking.
  fn try_recv(&mut self, batch: &mut PktBatch) -> crate::Result<Recv> {
    // A slot keeps its packet between turns, and one turn usually consumes one
    // or two, so only the emptied slots are refilled: allocating a full batch
    // per turn would charge a pool round trip to every received packet.
    let mut cnt = 0usize;
    for slot in &mut self.slot_li {
      if slot.is_some() {
        cnt += 1;
        continue;
      }
      match batch.alloc_one(self.headroom, self.tailroom, self.mtu) {
        Ok(pkt) => {
          *slot = Some(pkt);
          cnt += 1;
        }
        // Geometry was validated at open time, so only an exhausted pool
        // can fail here.
        Err(_) => break,
      }
    }
    if cnt == 0 {
      return Err(TunError::NoSpace.into());
    }

    {
      let rx_cap = self.rx_cap;
      let Self {
        slot_li,
        hdr_li,
        iov_li,
        msg_li,
        ..
      } = self;
      for idx in 0..cnt {
        let Some(pkt) = slot_li[idx].as_mut() else {
          self.clear_slot_li();
          return Err(TunError::NoSpace.into());
        };
        let Some(rx) = pkt.rx_buf_mut(0) else {
          self.clear_slot_li();
          return Err(TunError::NoSpace.into());
        };
        let iov_at = idx * 2;
        iov_li[iov_at] = iovec {
          iov_base: hdr_li[idx].as_mut_ptr().cast(),
          iov_len: UTUN_HDR_LEN,
        };
        // The slot spans the block after the headroom, tailroom included;
        // capping the length keeps the tailroom reserved even if the
        // interface MTU was raised outside `MacTunCtl`.
        iov_li[iov_at + 1] = iovec {
          iov_base: rx.as_mut_ptr().cast(),
          iov_len: rx.len().min(rx_cap),
        };
        let mut msg = MsghdrX::EMPTY;
        msg.msg_iov = iov_li[iov_at..].as_mut_ptr();
        msg.msg_iovlen = 2;
        msg_li[idx] = msg;
      }
    }

    let got = match self.recv_x {
      Some(recv) => loop {
        // SAFETY: `msg_li[..cnt]` holds initialized headers, each naming
        // two live vectors in `iov_li`, and `fd` is a live control socket.
        let n = unsafe {
          recv(
            self.fd.as_raw_fd(),
            self.msg_li.as_mut_ptr(),
            cnt as c_uint,
            0,
          )
        };
        if n >= 0 {
          break usize::try_from(n).unwrap_or(0);
        }
        let err = IoError::last_os_error();
        if err.kind() == ErrorKind::Interrupted {
          continue;
        }
        if err.kind() == ErrorKind::WouldBlock {
          // The slots keep their empty packets: the next turn rebuilds every
          // header, so nothing is stale, and clearing them here would charge
          // a full batch of pool round trips to each empty spin.
          return Ok(Recv::Empty);
        }
        let hio_err = HioIoError::from(err);
        if msg_x_unavailable(&hio_err) {
          self.recv_x = None;
          break match self.recv_msg_loop(cnt) {
            Ok(0) => return Ok(Recv::Empty),
            Ok(got) => got,
            Err(err) => {
              self.clear_slot_li();
              return Err(err);
            }
          };
        }
        self.clear_slot_li();
        return Err(IoError::from(hio_err).into());
      },
      None => match self.recv_msg_loop(cnt) {
        // The fallback loop already maps end of file to `Closed`, so a zero
        // count here can only mean the socket had nothing queued. A partial
        // read is real data and must reach the batch above.
        Ok(0) => return Ok(Recv::Empty),
        Ok(got) => got,
        Err(err) => {
          self.clear_slot_li();
          return Err(err);
        }
      },
    };
    let got = got.min(cnt);
    if got == 0 {
      // A utun socket never delivers a zero-length datagram, so zero moved
      // messages without an error mean the interface is gone. Treating it
      // as data would spin forever between the empty turn and a watcher
      // that immediately reports ready again.
      self.clear_slot_li();
      return Err(TunError::Closed.into());
    }

    let mut kept = 0usize;
    let msg_li = &self.msg_li[..got];
    let hdr_li = &self.hdr_li[..got];
    let slot_li = &mut self.slot_li[..got];
    for (msg, (hdr, slot)) in msg_li.iter().zip(hdr_li.iter().zip(slot_li.iter_mut())) {
      let total = msg.datalen;
      // XNU does not propagate a per-message truncation flag on the
      // `recvmsg_x` fast path, so this check is belt-and-braces; the
      // declared IPv6 length check below is the guard that rejects a
      // truncated datagram for real.
      let truncated = (msg.msg_flags & MSG_TRUNC) != 0;
      let Some(mut pkt) = slot.take() else {
        continue;
      };
      if truncated || utun_hdr_af(hdr) != UTUN_AF_INET6 {
        continue;
      }
      let Some(payload_len) = total.checked_sub(UTUN_HDR_LEN) else {
        continue;
      };
      // SAFETY: the kernel wrote `total` datagram bytes split over the two
      // vectors of this slot, so the packet buffer holds `payload_len`
      // initialized payload bytes starting at the head offset.
      if !unsafe { pkt.commit_rx(0, payload_len) } {
        continue;
      }
      let Some(view) = Ipv6View::parse(pkt.payload()) else {
        continue;
      };
      if !view.should_keep(self.filter) {
        continue;
      }
      let mut meta = pkt.meta();
      meta.flow_hash = view.flow_hash();
      pkt.set_meta(meta);
      batch.push(pkt);
      kept += 1;
    }
    Ok(Recv::Data { kept })
  }

  /// Reads one datagram per call when the batched symbol is absent.
  ///
  /// Returns how many datagrams it moved; a zero return means the socket had
  /// nothing queued. A `recvmsg` of zero bytes is the utun socket's end of
  /// file, not an empty datagram: the kernel always prepends the four-byte
  /// family header, so zero means the interface was torn down.
  fn recv_msg_loop(&mut self, cnt: usize) -> crate::Result<usize> {
    let fd = self.fd.as_raw_fd();
    let mut got = 0usize;
    for msg in self.msg_li.iter_mut().take(cnt) {
      loop {
        // SAFETY: `msg` names two live vectors, and `fd` is a live control
        // socket; `recvmsg` writes the header back in place.
        let n = unsafe { recvmsg(fd, &raw mut **msg, 0) };
        if n == 0 {
          // Hand the datagrams already read to the caller; the next call
          // reports the closed socket, so a teardown never swallows a
          // delivered batch.
          return if got > 0 {
            Ok(got)
          } else {
            Err(TunError::Closed.into())
          };
        }
        if n > 0 {
          msg.datalen = n as usize;
          got += 1;
          break;
        }
        let err = IoError::last_os_error();
        match err.kind() {
          ErrorKind::Interrupted => continue,
          ErrorKind::WouldBlock => return Ok(got),
          _ => return Err(err.into()),
        }
      }
    }
    Ok(got)
  }

  /// Drops every pooled packet still parked in a scratch slot.
  fn clear_slot_li(&mut self) {
    for slot in &mut self.slot_li {
      *slot = None;
    }
  }

  /// Fills `batch` from the device, parking when it stays empty.
  pub(super) async fn recv_batch_impl(&mut self, batch: &mut PktBatch) -> TunResult<usize> {
    // A delivered batch proves the peer is feeding the socket, so the next
    // batch usually arrives within a few microseconds; retrying without
    // parking avoids one scheduler round trip per batch under load. An idle
    // queue parks after its first empty turn and never spends the budget.
    // The turn bound keeps one call finite even under a filter storm, so the
    // task returns to `stop` and its other futures between batches.
    let mut spin = if self.hot { HOT_SPIN } else { 0 };
    let mut turn = 0usize;
    loop {
      match self.try_recv(batch)? {
        Recv::Data { kept } if kept > 0 => {
          self.hot = true;
          return Ok(kept);
        }
        // Only a zero-kept turn reaches here, because a kept packet returned
        // above; a filtered turn never grants the spin budget.
        Recv::Data { .. } => self.hot = false,
        Recv::Empty => {
          if spin == 0 {
            self.hot = false;
            self.wait_ready(RawPollKind::Read).await?;
          } else {
            spin -= 1;
          }
        }
      }
      turn += 1;
      if turn >= TURN_MAX {
        return Ok(0);
      }
    }
  }
}
