//! Privileged real TUN cases: `itun` on the platform device and, under the
//! `cmp` feature, the `tun-rs` competitor.

use std::{
  fmt::Display,
  io,
  net::{Ipv6Addr, SocketAddrV6, UdpSocket},
};

use hio::{Runtime, RuntimeBuilder};
use itun::{CtlServer, PlatCtl, PlatQueue, open_plat};
#[cfg(feature = "cmp")]
use itun_pkt::echo_swap;
use itun_pkt::{PktPool, udp6};
use itun_trait::{Ipv6Cidr, TunCfg, TunCtl, TunError};

use super::{
  Backend, EchoCase, EchoVnet, IMP_ITUN, MTU, PKT_BYTE, SCENE_REAL, serve_drive,
  sock::SockWait,
  udp::{bind_retry, drain_sock, drive_udp},
};
#[cfg(feature = "cmp")]
use super::{IN_FLIGHT, TURN_MAX};
use crate::{
  base::{CAL_MAX, Opt, Row, measure, skip_row},
  error::Error as BenchError,
};

/// Local address of the real TUN device.
const LOCAL_ADDR: Ipv6Addr = Ipv6Addr::new(0xfd99, 0x1234, 0, 0, 0, 0, 0, 1);

/// Peer address routed into the real TUN device.
const PEER_ADDR: Ipv6Addr = Ipv6Addr::new(0xfd99, 0x1234, 0, 0, 0, 0, 0, 2);

/// Local UDP port of the real TUN traffic.
const PORT: u16 = 45678;

/// Idle turns tolerated by the synchronous competitor pump.
///
/// That pump yields instead of waiting on a timer, so an idle turn costs a
/// scheduler slot rather than a millisecond and the budget stays large.
#[cfg(feature = "cmp")]
const IDLE_MAX: u32 = 10_000;

/// TUN reads performed per pump turn by the `tun-rs` case.
#[cfg(feature = "cmp")]
const READ_CHUNK: usize = 64;

/// Implementation name of the `tun-rs` row.
#[cfg(feature = "cmp")]
const IMP_TUN_RS: &str = "tun-rs";

/// Wraps a setup failure with the step that produced it.
fn step_err(step: &str, err: impl Display) -> BenchError {
  BenchError::Tun(TunError::Io(io::Error::other(format!("{step}: {err}"))))
}

/// Resolves a custom `wintun.dll` path when running on Windows.
#[cfg(all(target_os = "windows", feature = "cmp"))]
fn wintun_dll_path() -> Option<String> {
  use std::{env, path::Path};

  if let Ok(path) = env::var("ITUN_WINTUN_DLL")
    && !path.is_empty()
  {
    return Some(path);
  }
  let fallback = r"C:\Program Files\Tailscale\wintun.dll";
  if Path::new(fallback).exists() {
    Some(String::from(fallback))
  } else {
    None
  }
}

/// `itun` device, traffic socket and runtime of one real TUN configuration.
struct RealItunBackend {
  /// Device queue handed to `serve_local`.
  queue: PlatQueue,
  /// Control server of the device.
  server: CtlServer<PlatCtl>,
  /// Packet pool of the serving half.
  pool: PktPool,
  /// Echo network.
  vnet: EchoVnet,
  /// Runtime that drives the pipeline.
  rt: Runtime,
  /// Reused socket readability waiter, declared before `sock` so its event
  /// subscription detaches before `sock` closes.
  sock_wait: SockWait,
  /// Local traffic socket.
  sock: UdpSocket,
  /// Wire bytes of one request.
  msg: Vec<u8>,
}

impl RealItunBackend {
  /// Opens one TUN device and installs the local traffic address.
  fn new(vnet_hdr: bool) -> crate::Result<EchoCase<Self>> {
    let cfg = TunCfg::new()
      .with_vnet_hdr(vnet_hdr)
      .with_queue_cnt(1)
      .with_mtu(u32::from(MTU));
    #[cfg(target_os = "windows")]
    let cfg = cfg.with_name("itun_bench");
    // Every step names itself in the failure, because a bare "timed out" in a
    // collected row does not say whether the device, the address or the socket
    // was the one that gave up.
    let (mut ctl, queue_li) = open_plat(&cfg).map_err(|err| step_err("open device", err))?;
    let cidr = Ipv6Cidr::new(LOCAL_ADDR, 64)?;
    ctl
      .add_addr(cidr)
      .map_err(|err| step_err("add address", err))?;
    let queue = queue_li.into_iter().next().ok_or(TunError::NotFound)?;
    let sock = bind_retry(LOCAL_ADDR, PORT).map_err(|err| step_err("bind socket", err))?;
    sock.set_nonblocking(true)?;
    let msg = udp6(LOCAL_ADDR, PEER_ADDR, PORT, 5002, &[0x5a_u8; PKT_BYTE]);
    let byte = msg.len();
    let case = Self {
      queue,
      server: CtlServer::new(ctl),
      pool: PktPool::new(),
      vnet: EchoVnet::new(),
      rt: RuntimeBuilder::new()
        .build()
        .map_err(|err| step_err("build runtime", err))?,
      sock_wait: SockWait::new(&sock)?,
      sock,
      msg,
    };
    let imp = if vnet_hdr { "itun+vnet_hdr" } else { IMP_ITUN };
    Ok(EchoCase::new(case, imp, byte))
  }
}

impl Backend for RealItunBackend {
  fn round_trip(&mut self, target: usize, capture: Option<&mut Vec<u8>>) -> Result<usize, String> {
    self.vnet.reset();
    drain_sock(&self.sock);
    let gate = self.vnet.gate();
    let Self {
      queue,
      server,
      pool,
      vnet,
      rt,
      sock_wait,
      sock,
      msg,
    } = self;
    let peer = SocketAddrV6::new(PEER_ADDR, PORT, 0, 0);
    let prod = drive_udp(sock, sock_wait, peer, msg, gate.clone(), target, capture);
    let (serve_res, recv) = rt.block_on(serve_drive(queue, server, pool, vnet, &gate, prod));
    if let Err(err) = serve_res {
      return Err(format!("{err}"));
    }
    if gate.failed.get() {
      return Err(String::from("traffic path failed"));
    }
    Ok(recv)
  }
}

/// `tun-rs` device and traffic socket of the competitor case.
#[cfg(feature = "cmp")]
struct RealTunRsBackend {
  /// Competitor device.
  dev: tun_rs::SyncDevice,
  /// Local traffic socket.
  sock: UdpSocket,
  /// Wire bytes of one request.
  msg: Vec<u8>,
}

#[cfg(feature = "cmp")]
impl RealTunRsBackend {
  /// Opens one `tun-rs` device and installs the local traffic address.
  fn new() -> crate::Result<EchoCase<Self>> {
    use tun_rs::DeviceBuilder;

    let builder = DeviceBuilder::new().ipv6(LOCAL_ADDR, 64_u8).mtu(MTU);
    #[cfg(target_os = "windows")]
    let builder = builder.name("itun_rs_bench").with(|opt| {
      opt.ring_capacity(0x0040_0000).mtu_v6(MTU);
      if let Some(dll) = wintun_dll_path() {
        opt.wintun_file(dll);
      }
    });
    let dev = builder.build_sync()?;
    #[cfg(unix)]
    dev.set_nonblocking(true)?;
    let sock = bind_retry(LOCAL_ADDR, PORT)?;
    sock.set_nonblocking(true)?;
    let msg = udp6(LOCAL_ADDR, PEER_ADDR, PORT, 5002, &[0x5a_u8; PKT_BYTE]);
    let byte = msg.len();
    Ok(EchoCase::new(Self { dev, sock, msg }, IMP_TUN_RS, byte))
  }

  /// Receives one packet without blocking on the active platform backend.
  fn dev_recv(&self, buf: &mut [u8]) -> io::Result<usize> {
    #[cfg(target_os = "windows")]
    {
      self.dev.try_recv(buf)
    }
    #[cfg(not(target_os = "windows"))]
    {
      self.dev.recv(buf)
    }
  }

  /// Pumps traffic until every round trip completed or the path stalled.
  ///
  /// Returns the echoes received and whether a socket or device call failed. A
  /// short run is left to the measurement shell, which reports the stall.
  fn pump(&mut self, target: usize, mut capture: Option<&mut Vec<u8>>) -> (usize, bool) {
    use std::thread;

    let mut sent = 0_usize;
    let mut recv = 0_usize;
    let mut idle = 0_u32;
    let mut turn = 0_u32;
    let mut failed = false;
    let mut buf = [0_u8; 2048];
    let peer = SocketAddrV6::new(PEER_ADDR, PORT, 0, 0);
    while sent < target || recv < target {
      if idle > IDLE_MAX || turn >= TURN_MAX {
        break;
      }
      let mut progress = false;
      while sent < target && sent.saturating_sub(recv) < IN_FLIGHT {
        match self.sock.send_to(&self.msg, peer) {
          Ok(_) => {
            sent += 1;
            progress = true;
          }
          Err(err) if err.kind() == io::ErrorKind::WouldBlock => break,
          Err(_) => {
            failed = true;
            break;
          }
        }
      }
      loop {
        match self.sock.recv_from(&mut buf) {
          Ok((len, _)) => {
            if let Some(capture) = capture.as_deref_mut()
              && capture.is_empty()
            {
              capture.extend_from_slice(&buf[..len]);
            }
            recv += 1;
            progress = true;
          }
          Err(err) if err.kind() == io::ErrorKind::WouldBlock => break,
          Err(_) => {
            failed = true;
            break;
          }
        }
      }
      for _ in 0..READ_CHUNK {
        match self.dev_recv(&mut buf) {
          Ok(len) => {
            // Kernel neighbor discovery noise is dropped, not echoed, and
            // does not count as progress: only traffic this benchmark can
            // answer should keep the idle watchdog quiet, matching the
            // `itun` side where `EchoVnet` drops ICMP.
            if echo_swap(&mut buf[..len]) {
              if self.dev.send(&buf[..len]).is_err() {
                failed = true;
              }
              progress = true;
            }
          }
          Err(err) if err.kind() == io::ErrorKind::WouldBlock => break,
          Err(_) => {
            failed = true;
            break;
          }
        }
      }
      if failed {
        break;
      }
      turn += 1;
      if progress {
        idle = 0;
      } else {
        idle += 1;
        thread::yield_now();
      }
    }
    (recv, failed)
  }
}

#[cfg(feature = "cmp")]
impl Backend for RealTunRsBackend {
  fn round_trip(&mut self, target: usize, capture: Option<&mut Vec<u8>>) -> Result<usize, String> {
    drain_sock(&self.sock);
    let (recv, failed) = self.pump(target, capture);
    if failed {
      Err(String::from("traffic path failed"))
    } else {
      Ok(recv)
    }
  }
}

/// Runs the privileged real TUN cases.
pub(super) fn suite(opt: &Opt) -> Vec<Row> {
  let mut row_li = Vec::new();
  #[cfg(target_os = "linux")]
  let hdr_li = [true, false];
  // macOS `utun` and Windows Wintun have no vnet header, so `itun` runs plain.
  #[cfg(not(target_os = "linux"))]
  let hdr_li = [false];
  for vnet_hdr in hdr_li {
    let imp = if vnet_hdr { "itun+vnet_hdr" } else { IMP_ITUN };
    if !opt.keep(SCENE_REAL, imp) {
      continue;
    }
    match RealItunBackend::new(vnet_hdr) {
      Ok(mut case) => row_li.push(measure(SCENE_REAL, &mut case, opt, CAL_MAX, "rt")),
      Err(err) => row_li.push(skip_row(SCENE_REAL, imp, "rt", format!("{err}"))),
    }
  }
  #[cfg(feature = "cmp")]
  if opt.keep(SCENE_REAL, IMP_TUN_RS) {
    match RealTunRsBackend::new() {
      Ok(mut case) => row_li.push(measure(SCENE_REAL, &mut case, opt, CAL_MAX, "rt")),
      Err(err) => row_li.push(skip_row(SCENE_REAL, IMP_TUN_RS, "rt", format!("{err}"))),
    }
  }
  row_li
}
