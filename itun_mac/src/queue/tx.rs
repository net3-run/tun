//! Batched transmit path of a `utun` queue.
//!
//! A send turn restores the IPv6 family header of every slot, points the two
//! `iovec` entries at that header and the payload, then moves the batch with
//! one `sendmsg_x`. Without the batched symbol it sends one datagram per call.

use std::{
  io::{Error as IoError, ErrorKind},
  os::fd::AsRawFd,
};

use hio::{IoError as HioIoError, watch::RawPollKind};
use hio_mac::msg_x_unavailable;
use hio_reactor::udp::MsghdrX;
use itun_pkt::{PktBatch, wire_ready};
use itun_trait::{Result as TunResult, TunBatch, TunPkt};
use libc::{c_uint, iovec, sendmsg};

use super::{
  MacTunQueue,
  msg::{RECV_MAX, UTUN_AF_INET6, UTUN_HDR_LEN, utun_hdr_encode},
};
use crate::Error;

impl MacTunQueue {
  /// Sends the leading packets of `batch`, reporting how many left and any
  /// failure so the caller drops the accepted prefix before propagating it.
  fn send_once(&mut self, batch: &mut PktBatch) -> (usize, Option<Error>) {
    let cnt = batch.len().min(RECV_MAX);
    if cnt == 0 {
      return (0, None);
    }
    {
      let Self {
        hdr_li,
        iov_li,
        msg_li,
        ..
      } = self;
      let pkt_li = batch.slice_mut();
      for ((pkt, hdr), (iov, msg)) in pkt_li.iter_mut().take(cnt).zip(hdr_li.iter_mut()).zip(
        iov_li
          .as_chunks_mut::<2>()
          .0
          .iter_mut()
          .zip(msg_li.iter_mut()),
      ) {
        let payload = pkt.payload_mut();
        // A receive turn overwrites these slots with whatever family the
        // kernel reported, so every send restores the IPv6 tag.
        *hdr = utun_hdr_encode(UTUN_AF_INET6);
        iov[0] = iovec {
          iov_base: hdr.as_mut_ptr().cast(),
          iov_len: UTUN_HDR_LEN,
        };
        iov[1] = iovec {
          iov_base: payload.as_mut_ptr().cast(),
          iov_len: payload.len(),
        };
        let mut entry = MsghdrX::EMPTY;
        entry.msg_iov = iov.as_mut_ptr();
        entry.msg_iovlen = 2;
        *msg = entry;
      }
    }

    // XNU reports no per-message progress once `sendmsg_x` fails with an
    // error outside its restartable set, so the failure counts as zero sent
    // and the caller keeps the whole batch; a teardown-bound caller never
    // retries it, while a hand-driven one prefers a visible error over
    // guessing which datagrams already left.
    let (sent, failed) = match self.send_x {
      Some(send) => loop {
        // SAFETY: `msg_li[..cnt]` holds initialized headers naming two live
        // vectors each, and `fd` is a connected control socket.
        let n = unsafe { send(self.fd.as_raw_fd(), self.msg_li.as_ptr(), cnt as c_uint, 0) };
        if n >= 0 {
          break (n as usize, None);
        }
        let err = IoError::last_os_error();
        if err.kind() == ErrorKind::Interrupted {
          continue;
        }
        if err.kind() == ErrorKind::WouldBlock {
          // Hand the condition to the async wrapper, which parks on write
          // readiness like the Linux backend instead of reporting progress.
          break (0, Some(IoError::from(ErrorKind::WouldBlock).into()));
        }
        let hio_err = HioIoError::from(err);
        if msg_x_unavailable(&hio_err) {
          self.send_x = None;
          break self.send_msg_loop(cnt);
        }
        break (0, Some(IoError::from(hio_err).into()));
      },
      None => self.send_msg_loop(cnt),
    };
    (sent.min(cnt), failed)
  }

  /// Sends one datagram per call when the batched symbol is absent.
  ///
  /// Returns the number of datagrams that left and, on a mid-batch failure,
  /// the error itself so the caller can drop the accepted prefix instead of
  /// silently treating the failure as progress.
  fn send_msg_loop(&mut self, cnt: usize) -> (usize, Option<Error>) {
    let fd = self.fd.as_raw_fd();
    let mut sent = 0usize;
    for msg in self.msg_li.iter().take(cnt) {
      loop {
        // SAFETY: `msg` names two live vectors, and `fd` is a live connected
        // control socket.
        let n = unsafe { sendmsg(fd, &raw const **msg, 0) };
        if n >= 0 {
          sent += 1;
          break;
        }
        let err = IoError::last_os_error();
        match err.kind() {
          ErrorKind::Interrupted => continue,
          ErrorKind::WouldBlock => {
            return (sent, Some(IoError::from(ErrorKind::WouldBlock).into()));
          }
          _ => return (sent, Some(err.into())),
        }
      }
    }
    (sent, None)
  }

  /// Sends `batch` to the device, parking on backpressure.
  pub(super) async fn send_batch_impl(&mut self, batch: &mut PktBatch) -> TunResult<usize> {
    // `utun` carries no segmentation or checksum offload, so an offloaded
    // packet is rewritten into wire-ready segments before the first
    // `sendmsg_x`; a super-packet would otherwise leave far past the MTU and
    // a partial checksum would reach the wire half-filled.
    wire_ready(batch, self.headroom, self.tailroom);
    // Each round consumes a prefix of the original batch, so the count the
    // caller sees is the total accepted, not just the last round's slice.
    let mut total = 0usize;
    loop {
      let (sent, failed) = self.send_once(batch);
      batch.drop_front(sent);
      total += sent;
      match failed {
        None => return Ok(total),
        // The Linux backend parks on write readiness instead of handing
        // an `Ok(0)` back, so a caller that loops on send batches gets
        // the same cross-platform backpressure.
        Some(Error::Io(err)) if err.kind() == ErrorKind::WouldBlock => {
          self.wait_ready(RawPollKind::Write).await?;
        }
        Some(err) => return Err(err.into()),
      }
    }
  }
}
