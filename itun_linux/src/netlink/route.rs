//! `rtmsg` encoding and decoding, plus the route requests.

use std::net::Ipv6Addr;

use itun_trait::{Ipv6Cidr, Ipv6Route};

use super::{
  AF_INET6, IP6_RT_PRIO_USER, NLM_F_CREATE, NLM_F_EXCL, NlSock, RT_SCOPE_UNIVERSE, RT_TABLE_MAIN,
  RTA_DST, RTA_GATEWAY, RTA_MULTIPATH, RTA_OIF, RTA_PREFSRC, RTA_PRIORITY, RTM_DELROUTE,
  RTM_GETROUTE, RTM_NEWROUTE, RTMSG_LEN, RTN_UNICAST, RTPROT_STATIC,
  msg::{AttrIter, put_attr, read_u32, read_v6},
};
use crate::Result;

impl NlSock {
  /// Installs one IPv6 route.
  ///
  /// The request uses `NLM_F_CREATE | NLM_F_EXCL`, so an already-present route
  /// fails with `EEXIST` instead of being silently replaced.
  pub(crate) fn add_route(&mut self, if_idx: u32, route: Ipv6Route) -> Result<()> {
    let body = route_body(if_idx, &route)?;
    self.ack(RTM_NEWROUTE, NLM_F_CREATE | NLM_F_EXCL, &body)
  }

  /// Removes one IPv6 route installed by this backend.
  pub(crate) fn del_route(&mut self, if_idx: u32, route: Ipv6Route) -> Result<()> {
    let body = route_body(if_idx, &route)?;
    self.ack(RTM_DELROUTE, 0, &body)
  }

  /// Dumps the static IPv6 routes owned by interface `if_idx`.
  pub(crate) fn route_li(&mut self, if_idx: u32) -> Result<Vec<Ipv6Route>> {
    let mut body = Vec::with_capacity(RTMSG_LEN);
    body.extend_from_slice(&[AF_INET6, 0, 0, 0, 0, 0, 0, 0]);
    body.extend_from_slice(&0_u32.to_ne_bytes());
    let frame_li = self.dump(RTM_GETROUTE, &body, RTM_NEWROUTE)?;
    Ok(
      frame_li
        .iter()
        .filter_map(|payload| parse_route(payload))
        .filter(|(idx, _)| *idx == if_idx)
        .map(|(_, route)| route)
        .collect(),
    )
  }
}

/// Encodes one `rtmsg` with its route attributes.
pub(crate) fn route_body(if_idx: u32, route: &Ipv6Route) -> Result<Vec<u8>> {
  let mut body = Vec::with_capacity(96);
  body.extend_from_slice(&[
    AF_INET6,
    route.dst.prefix(),
    0,
    0,
    RT_TABLE_MAIN,
    RTPROT_STATIC,
    RT_SCOPE_UNIVERSE,
    RTN_UNICAST,
  ]);
  body.extend_from_slice(&0_u32.to_ne_bytes());
  if route.dst.prefix() != 0 {
    put_attr(&mut body, RTA_DST, &route.dst.network().addr().octets())?;
  }
  put_attr(&mut body, RTA_OIF, &if_idx.to_ne_bytes())?;
  put_attr(&mut body, RTA_PRIORITY, &route.metric.to_ne_bytes())?;
  if let Some(src) = route.pref_src {
    put_attr(&mut body, RTA_PREFSRC, &src.octets())?;
  }
  Ok(body)
}

/// Decodes one `rtmsg` into its output index and route entry.
pub(crate) fn parse_route(payload: &[u8]) -> Option<(u32, Ipv6Route)> {
  if payload.len() < RTMSG_LEN || payload[0] != AF_INET6 {
    return None;
  }
  // Only the main-table unicast static routes this backend installs are
  // tracked: the write path always uses that table and scope, so anything else
  // (policy routing, link-scope entries) must not enter the snapshot or a later
  // reconcile would try to delete an entry it cannot address.
  if payload[4] != RT_TABLE_MAIN
    || payload[6] != RT_SCOPE_UNIVERSE
    || payload[5] != RTPROT_STATIC
    || payload[7] != RTN_UNICAST
    // A source-specific route matches on a source prefix this backend never
    // writes, so a delete built from the snapshot would miss or hit the wrong
    // entry.
    || payload[2] != 0
  {
    return None;
  }
  let dst_len = payload[1];
  let mut dst = None;
  let mut oif = None;
  // The kernel always writes `RTA_PRIORITY`, so the default only covers a
  // malformed frame; it still has to name the value `norm_route` returns.
  let mut metric = IP6_RT_PRIO_USER;
  let mut pref_src = None;
  for attr in AttrIter::new(&payload[RTMSG_LEN..]) {
    let (kind, value) = attr.ok()?;
    match kind {
      RTA_DST => dst = Some(read_v6(value)?),
      RTA_OIF => oif = read_u32(value),
      RTA_PRIORITY => metric = read_u32(value)?,
      RTA_PREFSRC => pref_src = Some(read_v6(value)?),
      // This backend only installs on-link routes without a next hop, so a
      // gateway or multipath entry belongs to someone else: keeping it in the
      // snapshot would let a reconcile delete a route it cannot reproduce.
      RTA_GATEWAY | RTA_MULTIPATH => return None,
      _ => {}
    }
  }
  let cidr = Ipv6Cidr::new(dst.unwrap_or(Ipv6Addr::UNSPECIFIED), dst_len).ok()?;
  let if_idx = oif?;
  Some((if_idx, Ipv6Route::new(cidr, pref_src, metric)))
}
