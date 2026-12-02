//! Readability waiter for the real-TUN traffic socket.
//!
//! Unix re-arms a one-shot poll on every wait; Windows bridges the edge
//! triggered WinSock `FD_READ` event to the same `hio` raw-handle wait. Both
//! paths drive one type, so the traffic driver never branches on the platform.

#[cfg(target_os = "windows")]
use std::os::windows::io::AsRawSocket as _;
use std::{
  io::{Error as IoError, Result as IoResult},
  net::UdpSocket,
};

use hio::{
  Either, select,
  watch::{RawPollKind, wait_raw_fd},
};
#[cfg(target_os = "windows")]
use windows_sys::Win32::Networking::WinSock::{
  FD_READ, SOCKET, WSA_INVALID_EVENT, WSACloseEvent, WSACreateEvent, WSAEVENT,
  WSAEnumNetworkEvents, WSAEventSelect, WSANETWORKEVENTS,
};

use super::Gate;

/// Platform socket readability waiter paired with an explicit `before_recv`
/// reset.
///
/// On Windows the fields keep the subscribed handle and event; on Unix the
/// waiter is zero-sized because every wait re-arms a fresh one-shot filter.
pub(super) struct SockWait {
  /// Socket the event stays subscribed to until this guard drops.
  #[cfg(target_os = "windows")]
  sock: SOCKET,
  /// Manual-reset `FD_READ` event.
  #[cfg(target_os = "windows")]
  event: WSAEVENT,
}

impl SockWait {
  /// Builds the waiter.
  ///
  /// Unix readiness backends register a fresh one-shot filter per wait, so
  /// there is no lingering edge state to reset.
  pub(super) fn new(sock: &UdpSocket) -> IoResult<Self> {
    #[cfg(unix)]
    {
      let _ = sock;
      Ok(Self {})
    }
    #[cfg(target_os = "windows")]
    {
      // SAFETY: `WSACreateEvent` creates a standalone event object owned by this guard.
      let event = unsafe { WSACreateEvent() };
      if event == WSA_INVALID_EVENT {
        return Err(IoError::last_os_error());
      }
      let raw_sock = sock.as_raw_socket() as SOCKET;
      // SAFETY: `raw_sock` is owned by the enclosing case and stays open until
      // after `SockWait::drop` detaches `event`.
      if unsafe { WSAEventSelect(raw_sock, event, FD_READ as i32) } != 0 {
        // SAFETY: `event` is valid and not shared; clean up before failing.
        unsafe { WSACloseEvent(event) };
        return Err(IoError::last_os_error());
      }
      Ok(Self {
        sock: raw_sock,
        event,
      })
    }
  }

  /// Clears pending `FD_READ` state before draining `recv_from` so no arrival
  /// between `WouldBlock` and waiting is lost.
  pub(super) fn before_recv(&self) {
    #[cfg(unix)]
    {
      let _ = self;
    }
    #[cfg(target_os = "windows")]
    {
      let mut net = WSANETWORKEVENTS::default();
      // SAFETY: `sock` and `event` remain valid while `self` lives and `net` is writable.
      let _ = unsafe { WSAEnumNetworkEvents(self.sock, self.event, &raw mut net) };
    }
  }

  /// Parks until the socket is readable or `gate.served_wake` fires.
  ///
  /// Returns the readiness failure so the caller can fail the row instead of
  /// waiting out the stall watchdog on a dead descriptor.
  pub(super) async fn wait(&self, sock: &UdpSocket, gate: &Gate) -> IoResult<()> {
    #[cfg(unix)]
    let handle = {
      use std::os::fd::AsRawFd as _;

      sock.as_raw_fd()
    };
    #[cfg(target_os = "windows")]
    let handle = {
      use std::os::windows::io::RawHandle;

      let _ = sock;
      self.event as RawHandle
    };
    match select(
      wait_raw_fd(handle, RawPollKind::Read),
      gate.served_wake.notified(),
    )
    .await
    {
      Either::Left(ready) => ready.map(|_| ()).map_err(IoError::from),
      Either::Right(()) => Ok(()),
    }
  }
}

#[cfg(target_os = "windows")]
impl Drop for SockWait {
  fn drop(&mut self) {
    // SAFETY: Detach `event` from `sock` before closing `event` while `sock` lives.
    unsafe {
      let _ = WSAEventSelect(self.sock, WSA_INVALID_EVENT, 0);
      let _ = WSACloseEvent(self.event);
    }
  }
}
