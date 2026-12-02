//! Per-network claims with cross-network overlap protection.

use core::net::Ipv6Addr;

use ihash::HashMap;
use itun_trait::{CtlSink, Ipv6Cidr, Ipv6Route, MIN_MTU, NetId, Result, TunCtl, TunError};

use super::{
  MuxClaim,
  delta::{MuxDelta, sorted_diff},
  push_unique,
};

/// Per-network claims with cross-network overlap protection.
#[derive(Default)]
pub struct ClaimTable {
  /// Current claim of every attached network.
  claim_map: HashMap<NetId, MuxClaim>,
  /// A delta failed part-way, so a later claim change must re-offer every
  /// current entry; `sync_ctl` skips the ones the device already holds.
  dirty: bool,
  /// Deletions a failed delta did not finish. They are re-offered with the
  /// next change, because the table no longer holds them and no later diff
  /// would ever mention them again.
  pending_del_addr_li: Vec<Ipv6Cidr>,
  /// Routes a failed delta did not finish deleting.
  pending_del_route_li: Vec<Ipv6Route>,
  /// Generation of the last reported delta.
  seq: u64,
}

impl ClaimTable {
  /// Creates an empty table with no attached network.
  pub fn new() -> Self {
    Self::default()
  }

  /// Empty delta that still belongs to the current generation.
  fn empty_delta(&self) -> MuxDelta {
    MuxDelta {
      seq: self.seq,
      ..MuxDelta::default()
    }
  }

  /// Current claim of `net`, or `None` when the network is not attached.
  pub fn claim(&self, net: NetId) -> Option<&MuxClaim> {
    self.claim_map.get(&net)
  }

  /// Minimum MTU across every attached network.
  pub fn effective_mtu(&self) -> Option<u32> {
    self.min_mtu(None)
  }

  /// Minimum MTU of every network except `skip`, if it names one.
  fn min_mtu(&self, skip: Option<NetId>) -> Option<u32> {
    self
      .claim_map
      .iter()
      .filter(|(net, _)| Some(**net) != skip)
      .filter_map(|(_, claim)| claim.mtu)
      .min()
  }

  /// Whether any network claims exactly the prefix `cidr`.
  fn addr_exact(&self, cidr: Ipv6Cidr) -> bool {
    self
      .claim_map
      .values()
      .any(|claim| claim.addr_li.contains(&cidr))
  }

  /// Whether any network claims the address of `cidr`.
  fn addr_claimed(&self, cidr: Ipv6Cidr) -> bool {
    self
      .claim_map
      .values()
      .any(|claim| claim.addr_li.iter().any(|have| have.addr() == cidr.addr()))
  }

  /// Whether any network claims exactly `route`.
  fn route_claimed(&self, route: Ipv6Route) -> bool {
    self
      .claim_map
      .values()
      .any(|claim| claim.route_li.contains(&route))
  }

  /// Whether `delta` still describes a transition into the current table.
  ///
  /// The additions must be claimed now and the removals must be free now,
  /// except for an entry the same delta installs as well (a prefix or route
  /// rewrite), which is claimed on purpose.
  fn check_delta(&self, delta: &MuxDelta) -> Result<()> {
    // A delta from an older commit describes a transition the table has
    // already moved past; applying it can undo a newer claim or clear the
    // repair obligation of a failed one.
    if delta.seq != self.seq {
      return Err(TunError::Superseded);
    }
    match (delta.effective_mtu, delta.mtu_released) {
      (Some(mtu), false) => {
        if self.effective_mtu() != Some(mtu) {
          return Err(TunError::Superseded);
        }
      }
      (None, true) => {
        if self.effective_mtu().is_some() {
          return Err(TunError::Superseded);
        }
      }
      (None, false) => {}
      // A delta either raises/lowers the minimum or restores the baseline.
      (Some(_), true) => return Err(TunError::Superseded),
    }
    for cidr in &delta.add_addr_li {
      if !self.addr_exact(*cidr) {
        return Err(TunError::Superseded);
      }
    }
    for cidr in &delta.del_addr_li {
      if delta
        .add_addr_li
        .iter()
        .any(|add| add.addr() == cidr.addr())
      {
        continue;
      }
      if self.addr_claimed(*cidr) {
        return Err(TunError::Superseded);
      }
    }
    for route in &delta.add_route_li {
      if !self.route_claimed(*route) {
        return Err(TunError::Superseded);
      }
    }
    for route in &delta.del_route_li {
      if delta.add_route_li.iter().any(|add| add.dst == route.dst) {
        continue;
      }
      if self
        .claim_map
        .values()
        .any(|claim| claim.route_li.iter().any(|have| have.dst == route.dst))
      {
        return Err(TunError::Superseded);
      }
    }
    Ok(())
  }

  /// Replaces the claim of `net` and reports the minimal change.
  ///
  /// # Errors
  ///
  /// Returns [`TunError::Conflict`] when any address or route of `claim`
  /// overlaps the address space of another network, and
  /// [`TunError::InvalidMtu`] when `claim` asks for an MTU below the IPv6
  /// minimum. The table is left untouched in that case, so a rejected claim
  /// never half-applies.
  pub fn upsert(&mut self, net: NetId, mut claim: MuxClaim) -> Result<MuxDelta> {
    claim.normalize();
    // A claim below the IPv6 minimum would become the table's minimum, and the
    // device would reject every later MTU change instead of naming the network
    // that asked for it.
    if let Some(mtu) = claim.mtu.filter(|&mtu| mtu < MIN_MTU) {
      return Err(TunError::InvalidMtu(mtu));
    }
    // A link-local address belongs to the kernel and every backend refuses it;
    // rejecting it here keeps the table from holding a claim the device never
    // accepted.
    if claim.addr_li.iter().any(|cidr| !cidr.is_claimable()) {
      return Err(TunError::NotSupported);
    }
    // A route may only pin a preferred source this network owns. The kernel
    // depins a route when its source address disappears, and another network
    // removing that address would leave this claim permanently ahead of the
    // device with no delta able to repair it.
    for route in &claim.route_li {
      let Some(src) = route.pref_src else {
        continue;
      };
      if !claim.addr_li.iter().any(|cidr| cidr.addr() == src) {
        return Err(TunError::Conflict);
      }
    }
    self.ensure_disjoint(net, &claim)?;
    Ok(self.commit(net, claim))
  }

  /// Adds one address to `net` and reports the change.
  ///
  /// # Errors
  ///
  /// Returns [`TunError::Conflict`] when `cidr` overlaps another network.
  pub fn add_addr(&mut self, net: NetId, cidr: Ipv6Cidr) -> Result<MuxDelta> {
    let mut claim = self.claim_map.get(&net).cloned().unwrap_or_default();
    if !claim.put_addr(cidr) {
      return Ok(self.empty_delta());
    }
    self.upsert(net, claim)
  }

  /// Removes one address from `net` and reports the change.
  pub fn del_addr(&mut self, net: NetId, cidr: Ipv6Cidr) -> MuxDelta {
    let Some(claim) = self.claim_map.get(&net) else {
      return self.empty_delta();
    };
    // A delete names the address alone, matching the device call.
    if !claim.has_addr(cidr.addr()) {
      return self.empty_delta();
    }
    let mut claim = claim.clone();
    claim.drop_addr(cidr.addr());
    self.commit(net, claim)
  }

  /// Adds one route to `net` and reports the change.
  ///
  /// # Errors
  ///
  /// Returns [`TunError::Conflict`] when the route overlaps another network.
  pub fn add_route(&mut self, net: NetId, route: Ipv6Route) -> Result<MuxDelta> {
    let mut claim = self.claim_map.get(&net).cloned().unwrap_or_default();
    if !claim.put_route(route) {
      return Ok(self.empty_delta());
    }
    self.upsert(net, claim)
  }

  /// Removes one route from `net` and reports the change.
  pub fn del_route(&mut self, net: NetId, route: Ipv6Route) -> MuxDelta {
    let dst = route.masked().dst;
    let Some(claim) = self.claim_map.get(&net) else {
      return self.empty_delta();
    };
    if !claim.has_route(dst) {
      return self.empty_delta();
    }
    let mut claim = claim.clone();
    claim.drop_route(dst);
    self.commit(net, claim)
  }

  /// Detaches `net` and reports every address and route it releases.
  pub fn remove(&mut self, net: NetId) -> MuxDelta {
    if !self.claim_map.contains_key(&net) {
      return self.empty_delta();
    }
    self.commit(net, MuxClaim::default())
  }

  /// Applies `delta` to `ctl` with the fewest device operations.
  ///
  /// `base_mtu` is the MTU the device is expected to carry when no network asks
  /// for one; a delta that released the last claim restores it.
  ///
  /// Removals run before additions so an address is never present twice, and
  /// every operation is skipped when the device already matches the wanted
  /// state, which makes replaying one delta idempotent. Addresses are compared
  /// against the snapshot taken before the address pass; routes are read after
  /// it, because deleting an address drops the preferred source of the routes
  /// that pinned it and a pre-edit route snapshot would hide the row the add
  /// has to rewrite.
  ///
  /// Unlike [`itun_trait::TunCtl::sync_addr_li`], this never reconciles the
  /// device toward one network's list: other networks keep their addresses,
  /// so each delta only edits its own added and removed entries.
  ///
  /// # Errors
  ///
  /// Returns [`TunError::Superseded`] when `delta` no longer matches the
  /// table, which means a newer change reported its own delta in the meantime.
  /// Otherwise stops at the first failing operation and returns its error. A
  /// partially applied delta leaves the table marked dirty, so the next claim
  /// change re-offers every current entry; replaying the same delta while it
  /// is still current also converges.
  pub fn sync_ctl<C: TunCtl>(
    &mut self,
    ctl: &mut C,
    delta: &MuxDelta,
    base_mtu: u32,
  ) -> Result<()> {
    self.check_delta(delta)?;
    let res = self.apply_delta(ctl, delta, base_mtu);
    self.record(delta, res.is_err());
    res
  }

  /// Applies `delta` through an asynchronous control sink.
  ///
  /// This is the [`CtlSink`] counterpart of [`ClaimTable::sync_ctl`]: it runs
  /// the same freshness check and keeps the same failure bookkeeping, so a
  /// later claim change repairs the entries this one missed.
  ///
  /// # Errors
  ///
  /// Returns [`TunError::Superseded`] for a stale delta, otherwise the first
  /// failing submission.
  pub async fn submit<S: CtlSink + ?Sized>(
    &mut self,
    sink: &S,
    delta: &MuxDelta,
    base_mtu: u32,
  ) -> Result<()> {
    self.check_delta(delta)?;
    let res = delta.submit(sink, base_mtu).await;
    self.record(delta, res.is_err());
    res
  }

  /// Records a failed delta's unfinished removals for the next change.
  fn record(&mut self, delta: &MuxDelta, failed: bool) {
    if !failed {
      // Only a delta built after the failure re-offers every current entry;
      // one built before it cannot carry that repair, so a successful replay
      // must not clear the obligation.
      if delta.repair && delta.seq == self.seq {
        self.dirty = false;
        self.pending_del_addr_li.clear();
        self.pending_del_route_li.clear();
      }
      return;
    }
    self.dirty = true;
    for cidr in &delta.del_addr_li {
      push_unique(&mut self.pending_del_addr_li, *cidr);
    }
    for route in &delta.del_route_li {
      push_unique(&mut self.pending_del_route_li, *route);
    }
  }

  /// Applies a checked delta. MTU goes last: a device that rejects the new MTU
  /// must not keep the addresses and routes of the same delta from landing,
  /// because the table already moved and no later delta would re-offer them.
  fn apply_delta<C: TunCtl>(&self, ctl: &mut C, delta: &MuxDelta, base_mtu: u32) -> Result<()> {
    // Addresses are compared against the state before this delta, because the
    // delta was computed from it. Routes are read after the address pass: an
    // address delete clears the preferred source of the routes that pinned it,
    // so a pre-edit route snapshot would hide the row the add has to rewrite.
    let have_addr_li = ctl.addr_li().to_vec();
    for cidr in &delta.del_addr_li {
      // The device names an address alone, so the installed shape is what the
      // call has to carry. A shape this delta installs as well is left alone:
      // that is a replay of a finished delta, not a removal.
      if let Some(have) = have_addr_li.iter().find(|have| have.addr() == cidr.addr()) {
        if delta.add_addr_li.contains(have) {
          continue;
        }
        ctl.del_addr(*have)?;
      }
    }
    for cidr in &delta.add_addr_li {
      if !have_addr_li.contains(cidr) {
        ctl.add_addr(*cidr)?;
      }
    }
    let have_route_li: Vec<Ipv6Route> = ctl
      .route_li()
      .iter()
      .map(|route| ctl.norm_route(*route))
      .collect();
    for route in &delta.del_route_li {
      let route = ctl.norm_route(*route);
      // The device names a route by destination. A source the kernel dropped
      // must not hide the installed row, and the very shape this delta installs
      // is a replay, not a removal.
      if let Some(have) = have_route_li.iter().find(|have| have.dst == route.dst) {
        if delta
          .add_route_li
          .iter()
          .any(|add| ctl.norm_route(*add) == *have)
        {
          continue;
        }
        ctl.del_route(*have)?;
      }
    }
    for route in &delta.add_route_li {
      let route = ctl.norm_route(*route);
      match have_route_li.iter().find(|have| have.dst == route.dst) {
        // A replay: the device already holds exactly this shape.
        Some(have) if *have == route => {}
        // The delete pass removed the destination for this call.
        _ if delta
          .del_route_li
          .iter()
          .any(|del| ctl.norm_route(*del).dst == route.dst) =>
        {
          ctl.add_route(route)?;
        }
        None => ctl.add_route(route)?,
        // Another shape is installed for this destination (an address delete
        // drops its preferred source), so the row is rewritten.
        Some(have) => {
          ctl.del_route(*have)?;
          ctl.add_route(route)?;
        }
      }
    }
    if let Some(mtu) = delta.effective_mtu {
      // The table was accepted without knowing the device geometry; a value
      // above the opening MTU cannot be carried by every backend.
      if mtu > base_mtu {
        return Err(TunError::NoSpace);
      }
      if ctl.mtu() != mtu {
        ctl.set_mtu(mtu)?;
      }
    } else if delta.mtu_released && ctl.mtu() != base_mtu {
      ctl.set_mtu(base_mtu)?;
    }
    Ok(())
  }

  /// Proves `claim` shares no prefix with any network other than `net`.
  ///
  /// Both sides are projected onto `[lo, hi]` 128-bit intervals and checked in
  /// one linear sweep after sorting by start address descending on end address.
  fn ensure_disjoint(&self, net: NetId, claim: &MuxClaim) -> Result<()> {
    let new_cnt = claim.addr_li.len() + claim.route_li.len();
    if new_cnt == 0 || self.claim_map.is_empty() {
      return Ok(());
    }
    let mut span_li: Vec<(u128, u128, bool)> = Vec::with_capacity(new_cnt);
    for cidr in claim.dst_li() {
      span_li.push(span(cidr, true));
    }
    for (other_net, other) in &self.claim_map {
      if *other_net == net {
        continue;
      }
      for cidr in other.dst_li() {
        span_li.push(span(cidr, false));
      }
    }
    if span_li.len() == new_cnt {
      return Ok(());
    }
    span_li.sort_unstable_by(|left, right| left.0.cmp(&right.0).then_with(|| right.1.cmp(&left.1)));
    let mut max_new_hi: Option<u128> = None;
    let mut max_old_hi: Option<u128> = None;
    for (lo, hi, is_new) in span_li {
      if is_new {
        if max_old_hi.is_some_and(|max_hi| max_hi >= lo) {
          return Err(TunError::Conflict);
        }
        max_new_hi = Some(max_new_hi.map_or(hi, |cur| cur.max(hi)));
      } else {
        if max_new_hi.is_some_and(|max_hi| max_hi >= lo) {
          return Err(TunError::Conflict);
        }
        max_old_hi = Some(max_old_hi.map_or(hi, |cur| cur.max(hi)));
      }
    }
    Ok(())
  }

  /// Installs `claim` without validation and reports the difference.
  ///
  /// Callers either validated the claim ([`ClaimTable::upsert`]) or only
  /// removed entries from an already valid claim, so no overlap can appear
  /// here.
  fn commit(&mut self, net: NetId, mut claim: MuxClaim) -> MuxDelta {
    let old = self.claim_map.get(&net).cloned().unwrap_or_default();
    let previous_mtu = self.effective_mtu();
    let (add_addr_li, del_addr_li) = sorted_diff(&old.addr_li, &claim.addr_li);
    // A route cannot keep a preferred source this delta removes for good: the
    // kernel depins it, and no later delta would ever restore the claim. A
    // prefix change of the same address keeps the source (the address is
    // re-installed below), so the check is on the address identity.
    for route in &mut claim.route_li {
      let Some(src) = route.pref_src else {
        continue;
      };
      let gone = del_addr_li.iter().any(|cidr| cidr.addr() == src)
        && !add_addr_li.iter().any(|cidr| cidr.addr() == src);
      if gone {
        route.pref_src = None;
      }
    }
    let (add_route_li, del_route_li) = sorted_diff(&old.route_li, &claim.route_li);
    let mut delta = MuxDelta {
      add_addr_li,
      del_addr_li,
      add_route_li,
      del_route_li,
      effective_mtu: None,
      mtu_released: false,
      seq: 0,
      repair: false,
    };
    let next_mtu = self.min_mtu(Some(net)).into_iter().chain(claim.mtu).min();
    if next_mtu != previous_mtu {
      match next_mtu {
        Some(mtu) => delta.effective_mtu = Some(mtu),
        // The last claimant left: the device goes back to the MTU it was
        // opened with, which only the caller of `sync_ctl` knows.
        None => delta.mtu_released = true,
      }
    }
    // An address this delta installs may be the preferred source of a route the
    // claim keeps: removing that address unpins the route, so it is written
    // again after the address lands. Routes already in the diff are left alone.
    let readded_addr_li: Vec<Ipv6Addr> = delta.add_addr_li.iter().map(|cidr| cidr.addr()).collect();
    if !readded_addr_li.is_empty() {
      for route in &claim.route_li {
        let Some(src) = route.pref_src else {
          continue;
        };
        if !readded_addr_li.contains(&src)
          || delta.del_route_li.contains(route)
          || delta.add_route_li.contains(route)
        {
          continue;
        }
        delta.del_route_li.push(*route);
        delta.add_route_li.push(*route);
      }
      delta.del_route_li.sort_unstable();
      delta.add_route_li.sort_unstable();
    }
    if claim.is_empty() {
      self.claim_map.remove(&net);
    } else {
      self.claim_map.insert(net, claim);
    }
    if self.dirty {
      delta.repair = true;
      // Re-offer unfinished removals first: the table no longer holds them, so
      // no diff will mention them again, while the device may still carry them.
      for cidr in &self.pending_del_addr_li {
        // A re-claim of the same address keeps the delete unless the exact
        // shape is claimed again: another prefix has to replace it, and an
        // asynchronous sink cannot compare the installed shape itself.
        let same = self
          .claim_map
          .values()
          .flat_map(|claim| claim.addr_li.iter())
          .find(|have| have.addr() == cidr.addr());
        if same.is_none_or(|have| have != cidr) {
          push_unique(&mut delta.del_addr_li, *cidr);
        }
      }
      for route in &self.pending_del_route_li {
        // Same for a route: a different shape on the same destination must be
        // deleted before the add, or a sink that treats the add as a no-op
        // keeps the old source.
        let same = self
          .claim_map
          .values()
          .flat_map(|claim| claim.route_li.iter())
          .find(|have| have.dst == route.dst);
        if same.is_none_or(|have| have != route) {
          push_unique(&mut delta.del_route_li, *route);
        }
      }
      delta.del_addr_li.sort_unstable();
      delta.del_route_li.sort_unstable();
      // Re-offer every current entry: a previous delta may have failed after
      // the table moved, so this delta alone would never install the missing
      // items. `apply_delta` skips the ones the device already holds.
      for claim in self.claim_map.values() {
        for cidr in &claim.addr_li {
          push_unique(&mut delta.add_addr_li, *cidr);
        }
        for route in &claim.route_li {
          push_unique(&mut delta.add_route_li, *route);
        }
      }
      delta.add_addr_li.sort_unstable();
      delta.add_route_li.sort_unstable();
      // A failed sync may have stopped at the MTU, where the table already
      // holds the new minimum. Re-offer it even when it did not change again.
      match self.effective_mtu() {
        Some(mtu) => delta.effective_mtu = Some(mtu),
        None => {
          delta.effective_mtu = None;
          delta.mtu_released = true;
        }
      }
    }
    self.seq = self.seq.wrapping_add(1);
    delta.seq = self.seq;
    delta
  }
}

/// Inclusive 128-bit `[lo, hi]` range covered by `cidr`.
fn span(cidr: &Ipv6Cidr, is_new: bool) -> (u128, u128, bool) {
  let lo = cidr.net_u128();
  (lo, lo | !cidr.mask_u128(), is_new)
}
