//! Minimal `AF_NETLINK`/`NETLINK_ROUTE` wire codec.
//!
//! The backend needs only six request types and two dump parsers, so the wire
//! format is encoded and decoded here instead of pulling in a netlink framework.
//! Fixed headers and integer attributes are native-endian, matching the kernel
//! ABI; IP address attributes keep network-order octets.
//!
//! Every mutation is sent with `NLM_F_ACK` and the error code of the kernel
//! reply is checked, so a rejected address or route never looks successful.

mod addr;
mod msg;
mod route;

use std::{
  io::{self, ErrorKind},
  mem,
  os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd},
  ptr,
  time::Duration,
};

#[cfg(feature = "test-util")]
pub(crate) use addr::{addr_body, parse_addr};
use itun_trait::TunError;
use msg::read_i32;
#[cfg(feature = "test-util")]
pub(crate) use msg::{AttrIter, NLMSG_HDR_LEN};
pub(crate) use msg::{
  FrameIter, NLM_F_ACK, NLM_F_CREATE, NLM_F_DUMP, NLM_F_DUMP_INTR, NLM_F_EXCL, NLM_F_REQUEST,
  NLMSG_DONE, NLMSG_ERROR, encode_msg,
};
#[cfg(feature = "test-util")]
pub(crate) use route::{parse_route, route_body};

use crate::{Error, Result};

/// Change an interface attribute.
const RTM_NEWLINK: u16 = 16;

/// `IFLA_GSO_MAX_SIZE` of `if_link.h`, the largest GSO aggregate the device may
/// hand over.
const IFLA_GSO_MAX_SIZE: u16 = 41;

/// Attempts one dump request gets before a restarting table is reported.
const DUMP_TRY_MAX: usize = 4;

/// Deadline for one netlink reply.
///
/// Control calls run on the core that also serves the device, so a kernel that
/// stops answering must fail the call instead of parking that core forever. The
/// kernel streams the messages of a dump back to back, so the deadline applies
/// to a stall, not to the size of the table.
const RECV_TIMEOUT: Duration = Duration::from_secs(2);

/// Add or replace an address.
pub(crate) const RTM_NEWADDR: u16 = 20;

/// Delete an address.
pub(crate) const RTM_DELADDR: u16 = 21;

/// Dump addresses.
pub(crate) const RTM_GETADDR: u16 = 22;

/// Add or replace a route.
pub(crate) const RTM_NEWROUTE: u16 = 24;

/// Delete a route.
pub(crate) const RTM_DELROUTE: u16 = 25;

/// Dump routes.
pub(crate) const RTM_GETROUTE: u16 = 26;

/// `AF_INET6` as carried by the netlink message byte.
pub(crate) const AF_INET6: u8 = 10;

/// Netlink route protocol number.
const NETLINK_ROUTE: i32 = 0;

/// Main routing table.
pub(crate) const RT_TABLE_MAIN: u8 = 254;

/// Protocol tag of routes this backend installs.
pub(crate) const RTPROT_STATIC: u8 = 4;

/// Scope of a globally routable prefix.
pub(crate) const RT_SCOPE_UNIVERSE: u8 = 0;

/// Unicast route type.
pub(crate) const RTN_UNICAST: u8 = 1;

/// The local address of an interface (`IFA_LOCAL` of `if_addr.h`).
pub(crate) const IFA_LOCAL: u16 = 2;

/// The peer address of an interface (`IFA_ADDRESS` of `if_addr.h`), equal to
/// the local address on a point-to-point-less device such as a TUN.
pub(crate) const IFA_ADDRESS: u16 = 1;

/// Full 32-bit address flags.
pub(crate) const IFA_FLAGS: u16 = 8;

/// Do not run duplicate address detection.
pub(crate) const IFA_F_NODAD: u32 = 0x02;

/// Route destination attribute.
pub(crate) const RTA_DST: u16 = 1;

/// Output interface index attribute.
pub(crate) const RTA_OIF: u16 = 4;

/// Route metric attribute.
pub(crate) const RTA_PRIORITY: u16 = 6;

/// Preferred source address attribute.
pub(crate) const RTA_PREFSRC: u16 = 7;

/// Gateway attribute of a route that is not on-link.
pub(crate) const RTA_GATEWAY: u16 = 5;

/// Multipath attribute of a route with several next hops.
pub(crate) const RTA_MULTIPATH: u16 = 9;

/// Bytes of one `ifaddrmsg`.
pub(crate) const IFADDR_MSG_LEN: usize = 8;

/// Bytes of one `rtmsg`.
pub(crate) const RTMSG_LEN: usize = 12;

/// `IP6_RT_PRIO_USER` of `include/uapi/linux/ipv6_route.h`: the priority the
/// kernel stores for a route that asked for metric `0`.
pub(crate) const IP6_RT_PRIO_USER: u32 = 1024;

/// Receive buffer for one netlink datagram.
const RECV_CAP: usize = 65536;

/// `sockaddr_nl`, the address a `NETLINK_ROUTE` socket is bound to.
#[repr(C)]
struct SockaddrNl {
  /// `AF_NETLINK`.
  family: u16,
  /// Unused padding.
  pad: u16,
  /// Port id; zero lets the kernel assign one.
  pid: u32,
  /// Multicast group mask.
  group: u32,
}

/// Programs the send and receive deadlines on a netlink descriptor.
///
/// Both directions block on the kernel socket: a full receive queue parks
/// `send` and a silent kernel parks `recv`, so both need a deadline.
fn set_timeout(fd: RawFd) -> Result<()> {
  // `time_t` is a deprecated alias on musl builds, so the field type is left
  // to inference instead of naming it.
  let timeout = libc::timeval {
    tv_sec: RECV_TIMEOUT.as_secs() as _,
    tv_usec: 0,
  };
  // SAFETY: `timeout` is a valid `timeval` and the descriptor is open.
  let rc = unsafe {
    libc::setsockopt(
      fd,
      libc::SOL_SOCKET,
      libc::SO_RCVTIMEO,
      ptr::from_ref(&timeout).cast(),
      mem::size_of::<libc::timeval>() as libc::socklen_t,
    )
  };
  if rc < 0 {
    return Err(Error::Io(io::Error::last_os_error()));
  }
  // SAFETY: `timeout` is a valid `timeval` and the descriptor is open.
  let rc = unsafe {
    libc::setsockopt(
      fd,
      libc::SOL_SOCKET,
      libc::SO_SNDTIMEO,
      ptr::from_ref(&timeout).cast(),
      mem::size_of::<libc::timeval>() as libc::socklen_t,
    )
  };
  if rc < 0 {
    return Err(Error::Io(io::Error::last_os_error()));
  }
  Ok(())
}

/// Connected `NETLINK_ROUTE` socket with its own sequence counter.
pub(crate) struct NlSock {
  /// Socket descriptor.
  fd: OwnedFd,
  /// Last used sequence number.
  seq: u32,
  /// Reused receive buffer, sized once instead of per call.
  buf: Vec<u8>,
}

impl NlSock {
  /// Opens a route socket connected to the kernel.
  pub(crate) fn new() -> Result<Self> {
    // SAFETY: `socket(2)` is called with constant protocol arguments and only
    // takes ownership of the descriptor it returns.
    let fd = unsafe {
      libc::socket(
        libc::AF_NETLINK,
        libc::SOCK_RAW | libc::SOCK_CLOEXEC,
        NETLINK_ROUTE,
      )
    };
    if fd < 0 {
      return Err(Error::Io(io::Error::last_os_error()));
    }
    // SAFETY: `fd` is a fresh descriptor returned by `socket(2)` and owned here.
    let fd = unsafe { OwnedFd::from_raw_fd(fd) };
    set_timeout(fd.as_raw_fd())?;
    let addr = SockaddrNl {
      family: libc::AF_NETLINK as u16,
      pad: 0,
      pid: 0,
      group: 0,
    };
    // SAFETY: `addr` is a valid `sockaddr_nl` and the descriptor is open.
    let rc = unsafe {
      libc::connect(
        fd.as_raw_fd(),
        ptr::from_ref(&addr).cast(),
        mem::size_of::<SockaddrNl>() as libc::socklen_t,
      )
    };
    if rc < 0 {
      return Err(Error::Io(io::Error::last_os_error()));
    }
    Ok(Self {
      fd,
      seq: 0,
      buf: vec![0_u8; RECV_CAP],
    })
  }

  /// Reserves the next request sequence number.
  fn next_seq(&mut self) -> u32 {
    self.seq = self.seq.wrapping_add(1);
    self.seq
  }

  /// Sends one datagram to the kernel.
  fn send(&self, msg: &[u8]) -> Result<()> {
    loop {
      // SAFETY: `msg` is a readable slice and the socket descriptor is open.
      let n = unsafe { libc::send(self.fd.as_raw_fd(), msg.as_ptr().cast(), msg.len(), 0) };
      if n < 0 {
        let err = io::Error::last_os_error();
        match err.kind() {
          ErrorKind::Interrupted => continue,
          // A full socket buffer reports `EAGAIN`; naming it `TimedOut` keeps
          // the caller from retrying a request the kernel never accepted.
          ErrorKind::WouldBlock => {
            return Err(Error::Io(io::Error::from(ErrorKind::TimedOut)));
          }
          _ => return Err(Error::Io(err)),
        }
      }
      if n as usize != msg.len() {
        return Err(Error::Io(io::Error::from(ErrorKind::WriteZero)));
      }
      return Ok(());
    }
  }

  /// Receives one datagram into the shared buffer, splitting the descriptor
  /// and buffer borrows so both can come from `self`.
  fn recv_shared(&mut self) -> Result<usize> {
    Self::recv_raw(self.fd.as_raw_fd(), &mut self.buf)
  }

  /// Receives one datagram into `buf` and returns its length.
  ///
  /// `SO_RCVTIMEO` makes the wait bounded, so a deadline surfaces as `EAGAIN`;
  /// it becomes `TimedOut` because the request is dead and a retry would block
  /// the same way.
  fn recv_raw(fd: RawFd, buf: &mut [u8]) -> Result<usize> {
    loop {
      // SAFETY: `buf` is writable for its whole length and the socket is open.
      let n = unsafe { libc::recv(fd, buf.as_mut_ptr().cast(), buf.len(), 0) };
      if n < 0 {
        let err = io::Error::last_os_error();
        match err.kind() {
          ErrorKind::Interrupted => continue,
          ErrorKind::WouldBlock => {
            return Err(Error::Io(io::Error::from(ErrorKind::TimedOut)));
          }
          _ => return Err(Error::Io(err)),
        }
      }
      if n == 0 {
        return Err(Error::Io(io::Error::from(ErrorKind::UnexpectedEof)));
      }
      // A `recv` without `MSG_TRUNC` reports a truncated datagram as a full
      // buffer, and a partial dump table would pass for the whole truth; a
      // message that exactly fills the buffer is refused for the same reason.
      if n as usize == buf.len() {
        return Err(Error::Netlink);
      }
      return Ok(n as usize);
    }
  }

  /// Sends a request and waits for its acknowledgement.
  fn ack(&mut self, ty: u16, flags: u16, body: &[u8]) -> Result<()> {
    let seq = self.next_seq();
    let request = encode_msg(ty, flags | NLM_F_REQUEST | NLM_F_ACK, seq, body)?;
    self.send(&request)?;
    loop {
      let len = self.recv_shared()?;
      for frame in FrameIter::new(&self.buf[..len]) {
        let frame = frame?;
        if frame.seq() != seq {
          continue;
        }
        if frame.ty == NLMSG_ERROR {
          let code = read_i32(frame.payload).ok_or(Error::Netlink)?;
          if code == 0 {
            return Ok(());
          }
          return Err(Error::Io(io::Error::from_raw_os_error(msg::errno(code))));
        }
        if frame.ty == NLMSG_DONE {
          // A terminator instead of an acknowledgement still carries a status;
          // a non-zero one is the failure the kernel could not put in an error
          // message.
          return match read_i32(frame.payload) {
            Some(0) => Ok(()),
            Some(code) => Err(Error::Io(io::Error::from_raw_os_error(msg::errno(code)))),
            None => Err(Error::Netlink),
          };
        }
      }
    }
  }

  /// Sends a dump request and collects every payload of type `want`.
  ///
  /// Frames from another sequence are skipped, so a late reply to an earlier
  /// request can never be mistaken for part of this table. A dump the kernel
  /// interrupted (`NLM_F_DUMP_INTR`) is rejected instead of returning a partial
  /// snapshot that a later reconcile would treat as the whole truth.
  fn dump(&mut self, ty: u16, body: &[u8], want: u16) -> Result<Vec<Vec<u8>>> {
    // A dump the kernel had to restart is not a failure: a control-plane change
    // can be what restarted it, and repeating the request is cheap. Only a dump
    // that keeps restarting past the budget is reported.
    for _ in 0..DUMP_TRY_MAX {
      match self.dump_once(ty, body, want) {
        Err(Error::DumpRestart) => continue,
        Err(err) => {
          // An abandoned dump leaves the kernel callback running on this
          // socket, so every later dump answers `EBUSY`; dropping the
          // descriptor is the only way to cancel it.
          let _ = self.reopen();
          return Err(err);
        }
        other => return other,
      }
    }
    Err(Error::DumpRestart)
  }

  /// Replaces the descriptor after a dump was abandoned part-way.
  ///
  /// The sequence counter is kept: replies to the old socket can no longer
  /// arrive, and reusing the number costs one skipped frame at most.
  fn reopen(&mut self) -> Result<()> {
    let fresh = Self::new()?;
    self.fd = fresh.fd;
    self.buf = fresh.buf;
    Ok(())
  }

  /// Runs one dump request and reports a restarted table separately.
  fn dump_once(&mut self, ty: u16, body: &[u8], want: u16) -> Result<Vec<Vec<u8>>> {
    let seq = self.next_seq();
    let request = encode_msg(ty, NLM_F_REQUEST | NLM_F_DUMP, seq, body)?;
    self.send(&request)?;
    let mut out = Vec::new();
    let mut interrupted = false;
    loop {
      let len = self.recv_shared()?;
      for frame in FrameIter::new(&self.buf[..len]) {
        let frame = frame?;
        if frame.seq() != seq {
          continue;
        }
        // The kernel marks a restart on the frames it resent, not only on the
        // terminator, so the bit is remembered from every frame of our sequence.
        // The dump is still read to its terminator: a dump abandoned halfway
        // stays in progress, and the next request on this socket then fails with
        // `EBUSY` instead of retrying.
        interrupted |= frame.flags() & NLM_F_DUMP_INTR != 0;
        match frame.ty {
          NLMSG_DONE => {
            // A dump that failed halfway ends with a done message that carries
            // the status, not with an error message; treating it as success would
            // hand the caller half a table as if it were the whole one. A done
            // message too short to carry the status is equally unusable: the
            // kernel always writes it, so a missing field means a torn frame.
            match read_i32(frame.payload) {
              Some(0) => {}
              Some(code) => {
                return Err(Error::Io(io::Error::from_raw_os_error(msg::errno(code))));
              }
              None => return Err(Error::Netlink),
            }
            return if interrupted {
              Err(Error::DumpRestart)
            } else {
              Ok(out)
            };
          }
          NLMSG_ERROR => {
            let code = read_i32(frame.payload).ok_or(Error::Netlink)?;
            if code != 0 {
              return Err(Error::Io(io::Error::from_raw_os_error(msg::errno(code))));
            }
          }
          ty if ty == want => out.push(frame.payload.to_vec()),
          _ => {}
        }
      }
    }
  }

  /// Caps the largest GSO aggregate the device may hand over.
  ///
  /// The receive slot of this queue cannot carry a frame larger than one pool
  /// block minus its reservations, so the device is told not to build one; a
  /// near-maximum 64 KiB aggregate would otherwise be dropped after the read.
  pub(crate) fn limit_gso_max(&mut self, if_idx: u32, byte: u32) -> Result<()> {
    let index = i32::try_from(if_idx).map_err(|_| Error::Tun(TunError::InvalidName))?;
    let mut body = Vec::with_capacity(24);
    // `ifinfomsg`: family, padding, type, index, flags, change mask.
    body.push(0);
    body.push(0);
    body.extend_from_slice(&0u16.to_ne_bytes());
    body.extend_from_slice(&index.to_ne_bytes());
    body.extend_from_slice(&0u32.to_ne_bytes());
    body.extend_from_slice(&0u32.to_ne_bytes());
    // One `rtattr`: length, type, value.
    body.extend_from_slice(&8u16.to_ne_bytes());
    body.extend_from_slice(&IFLA_GSO_MAX_SIZE.to_ne_bytes());
    body.extend_from_slice(&byte.to_ne_bytes());
    self.ack(RTM_NEWLINK, 0, &body)
  }
}
