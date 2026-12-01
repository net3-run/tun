//! UDP traffic driver and socket setup shared by the real TUN cases.

use core::{mem::size_of, pin::pin};
use std::{
  io::{ErrorKind, Result as IoResult},
  net::{Ipv6Addr, SocketAddrV6, UdpSocket},
  thread,
  time::{Duration, Instant},
};

use hio::{Either, select, time::sleep};

use super::{Gate, IN_FLIGHT, sock::SockWait};

/// Wait the UDP echo path parks on between drain attempts. Long enough that a
/// healthy pipeline fills the next ring before the timer fires, short enough
/// that a dead peer costs a bounded part of a sample.
const UDP_STALL: Duration = Duration::from_secs(2);

/// Receive and send socket buffer size applied to real-TUN traffic sockets.
const SOCK_BUF_BYTE: i32 = 1 << 20;

/// How long setup waits for an address to leave the tentative state.
const BIND_WAIT: Duration = Duration::from_secs(4);

/// Delay between two bind attempts.
const BIND_TICK: Duration = Duration::from_millis(20);

/// Enlarges the UDP receive and send buffers so `IN_FLIGHT` replies do not
/// overflow the default socket buffer.
fn tune_sock_buf(sock: &UdpSocket) {
  let val = SOCK_BUF_BYTE;
  #[cfg(unix)]
  {
    use std::os::fd::AsRawFd as _;

    let raw = sock.as_raw_fd();
    let len = size_of::<i32>() as libc::socklen_t;
    for opt in [libc::SO_RCVBUF, libc::SO_SNDBUF] {
      // SAFETY: `raw` is a live socket descriptor and `val` stays live across the call.
      let _ = unsafe { libc::setsockopt(raw, libc::SOL_SOCKET, opt, (&raw const val).cast(), len) };
    }
  }
  #[cfg(target_os = "windows")]
  {
    use std::os::windows::io::AsRawSocket as _;

    use windows_sys::Win32::Networking::WinSock::{
      SO_RCVBUF, SO_SNDBUF, SOCKET, SOL_SOCKET, setsockopt,
    };

    let raw = sock.as_raw_socket() as SOCKET;
    let len = size_of::<i32>() as i32;
    for opt in [SO_RCVBUF, SO_SNDBUF] {
      // SAFETY: `raw` is a live WinSock handle and `val` stays live across the call.
      let _ = unsafe { setsockopt(raw, SOL_SOCKET, opt, (&raw const val).cast::<u8>(), len) };
    }
  }
}

/// Binds the local traffic socket, retrying while duplicate detection runs.
pub(super) fn bind_retry(addr: Ipv6Addr, port: u16) -> IoResult<UdpSocket> {
  let sock_addr = SocketAddrV6::new(addr, port, 0, 0);
  let deadline = Instant::now() + BIND_WAIT;
  loop {
    match UdpSocket::bind(sock_addr) {
      Ok(sock) => {
        tune_sock_buf(&sock);
        return Ok(sock);
      }
      Err(err) => {
        if Instant::now() >= deadline {
          return Err(err);
        }
        thread::sleep(BIND_TICK);
      }
    }
  }
}

/// Drains replies left over from an earlier run.
pub(super) fn drain_sock(sock: &UdpSocket) {
  let mut buf = [0_u8; 2048];
  while sock.recv_from(&mut buf).is_ok() {}
}

/// Sends UDP requests and drains replies until the target or a stall.
#[expect(
  clippy::too_many_arguments,
  reason = "one UDP probe needs the socket, its watcher, peer, payload and capture sink"
)]
pub(super) async fn drive_udp(
  sock: &UdpSocket,
  sock_wait: &SockWait,
  peer: SocketAddrV6,
  msg: &[u8],
  gate: Gate,
  target: usize,
  mut capture: Option<&mut Vec<u8>>,
) -> usize {
  let mut sent = 0_usize;
  let mut recv = 0_usize;
  let mut buf = [0_u8; 2048];
  let mut stall = pin!(sleep(UDP_STALL));
  while sent < target || recv < target {
    if gate.served.get() {
      break;
    }
    let mut progress = false;
    while sent < target && sent.saturating_sub(recv) < IN_FLIGHT {
      match sock.send_to(msg, peer) {
        Ok(_) => {
          sent += 1;
          progress = true;
        }
        Err(err) if err.kind() == ErrorKind::WouldBlock => break,
        Err(_) => {
          gate.failed.set(true);
          break;
        }
      }
    }
    if !gate.failed.get() {
      sock_wait.before_recv();
      loop {
        match sock.recv_from(&mut buf) {
          Ok((len, _)) => {
            if let Some(capture) = capture.as_deref_mut()
              && capture.is_empty()
            {
              // The fingerprint is taken from what the device actually
              // delivered, so a device that echoes the wrong bytes cannot
              // share a digest with one that echoes the right ones.
              capture.extend_from_slice(&buf[..len]);
            }
            recv += 1;
            progress = true;
          }
          Err(err) if err.kind() == ErrorKind::WouldBlock => break,
          Err(_) => {
            gate.failed.set(true);
            break;
          }
        }
      }
    }
    if gate.failed.get() || recv >= target {
      break;
    }
    if progress {
      stall.set(sleep(UDP_STALL));
    }
    if !progress || sent >= target || sent.saturating_sub(recv) >= IN_FLIGHT {
      if gate.served.get() {
        break;
      }
      match select(sock_wait.wait(sock, &gate), stall.as_mut()).await {
        // A readiness failure means the socket is gone; fail the row instead
        // of parking until the stall watchdog fires.
        Either::Left(res) => {
          if res.is_err() {
            gate.failed.set(true);
            break;
          }
        }
        Either::Right(()) => {
          gate.failed.set(true);
          break;
        }
      }
    }
  }
  gate.done.set(true);
  gate.stop.notify_one();
  recv
}
