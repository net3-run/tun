//! `ifaddrmsg` encoding and decoding, plus the address requests.

use itun_trait::Ipv6Cidr;

use super::{
  AF_INET6, IFA_ADDRESS, IFA_F_NODAD, IFA_FLAGS, IFA_LOCAL, IFADDR_MSG_LEN, NLM_F_CREATE,
  NLM_F_EXCL, NlSock, RTM_DELADDR, RTM_GETADDR, RTM_NEWADDR,
  msg::{AttrIter, put_attr, read_u32, read_v6},
};
use crate::Result;

impl NlSock {
  /// Installs one local IPv6 address with duplicate detection off.
  ///
  /// The request uses `NLM_F_CREATE | NLM_F_EXCL`, so an already-present address
  /// fails with `EEXIST` instead of being silently replaced.
  pub(crate) fn add_addr(&mut self, if_idx: u32, cidr: Ipv6Cidr) -> Result<()> {
    let body = addr_body(if_idx, cidr, true)?;
    self.ack(RTM_NEWADDR, NLM_F_CREATE | NLM_F_EXCL, &body)
  }

  /// Removes one local IPv6 address.
  pub(crate) fn del_addr(&mut self, if_idx: u32, cidr: Ipv6Cidr) -> Result<()> {
    let body = addr_body(if_idx, cidr, false)?;
    self.ack(RTM_DELADDR, 0, &body)
  }

  /// Dumps every IPv6 address of interface `if_idx`.
  pub(crate) fn addr_li(&mut self, if_idx: u32) -> Result<Vec<Ipv6Cidr>> {
    let mut body = Vec::with_capacity(IFADDR_MSG_LEN);
    body.extend_from_slice(&[AF_INET6, 0, 0, 0]);
    body.extend_from_slice(&if_idx.to_ne_bytes());
    let frame_li = self.dump(RTM_GETADDR, &body, RTM_NEWADDR)?;
    Ok(
      frame_li
        .iter()
        .filter_map(|payload| parse_addr(payload))
        .filter(|(idx, _)| *idx == if_idx)
        .map(|(_, cidr)| cidr)
        .collect(),
    )
  }
}

/// Encodes one `ifaddrmsg` with its address attributes.
pub(crate) fn addr_body(if_idx: u32, cidr: Ipv6Cidr, nodad: bool) -> Result<Vec<u8>> {
  let mut body = Vec::with_capacity(64);
  let flags = if nodad { IFA_F_NODAD } else { 0 };
  body.extend_from_slice(&[AF_INET6, cidr.prefix(), flags as u8, 0]);
  body.extend_from_slice(&if_idx.to_ne_bytes());
  let addr = cidr.addr().octets();
  put_attr(&mut body, IFA_LOCAL, &addr)?;
  put_attr(&mut body, IFA_ADDRESS, &addr)?;
  put_attr(&mut body, IFA_FLAGS, &flags.to_ne_bytes())?;
  Ok(body)
}

/// Decodes one `ifaddrmsg` into its interface index and IPv6 prefix.
pub(crate) fn parse_addr(payload: &[u8]) -> Option<(u32, Ipv6Cidr)> {
  if payload.len() < IFADDR_MSG_LEN || payload[0] != AF_INET6 {
    return None;
  }
  let prefix = payload[1];
  let if_idx = read_u32(&payload[4..])?;
  let mut local = None;
  let mut address = None;
  for attr in AttrIter::new(&payload[IFADDR_MSG_LEN..]) {
    let (kind, value) = attr.ok()?;
    match kind {
      IFA_LOCAL => local = read_v6(value),
      IFA_ADDRESS => address = read_v6(value),
      _ => {}
    }
  }
  let addr = local.or(address)?;
  // Skip kernel-assigned link-local addresses so address sync never removes them.
  if addr.is_unicast_link_local() {
    return None;
  }
  Some((if_idx, Ipv6Cidr::new(addr, prefix).ok()?))
}
