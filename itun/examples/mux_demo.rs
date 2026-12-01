//! Runnable example: sharing one virtual NIC across multiple IPv6 overlays.

#![expect(
  clippy::disallowed_macros,
  reason = "the example prints its demo output"
)]

use core::error::Error;

use itun::{
  mock::MockTunPair,
  mux::{ClaimTable, MuxClaim, MuxRouter},
};
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, PktBatch, PktPool, udp6};
use itun_trait::{Ipv6Cidr, Ipv6Route, NetId, TunBatch, TunCfg, TunError, TunPkt};

fn main() -> Result<(), Box<dyn Error>> {
  let net_a = NetId(1);
  let net_b = NetId(2);
  let cidr_a: Ipv6Cidr = "2001:db8:a::1/64".parse()?;
  let cidr_b: Ipv6Cidr = "2001:db8:b::1/64".parse()?;

  let claim_a = MuxClaim {
    addr_li: vec![cidr_a],
    route_li: vec![Ipv6Route::new(
      "2001:db8:a::/64".parse()?,
      Some(cidr_a.addr()),
      10,
    )],
    mtu: Some(1500),
  };
  let claim_b = MuxClaim {
    addr_li: vec![cidr_b],
    route_li: vec![Ipv6Route::new(
      "2001:db8:b::/64".parse()?,
      Some(cidr_b.addr()),
      10,
    )],
    mtu: Some(1400),
  };

  let cfg = TunCfg::new();
  let mut table = ClaimTable::new();
  let mut pair = MockTunPair::new(&cfg)?;
  let delta_a = table.upsert(net_a, claim_a.clone())?;
  table.sync_ctl(&mut pair.side_a.ctl, &delta_a, cfg.mtu)?;
  let delta_b = table.upsert(net_b, claim_b.clone())?;
  table.sync_ctl(&mut pair.side_a.ctl, &delta_b, cfg.mtu)?;

  let mut router = MuxRouter::new();
  router.upsert(net_a, &claim_a);
  router.upsert(net_b, &claim_b);

  let pool = PktPool::new();
  let mut rx = PktBatch::new(pool);
  for raw in [
    udp6(
      "2001:db8:a::2".parse()?,
      "2001:db8:a::9".parse()?,
      4000,
      9,
      b"net-a",
    ),
    udp6(
      "2001:db8:b::2".parse()?,
      "2001:db8:b::9".parse()?,
      4000,
      9,
      b"net-b",
    ),
  ] {
    let mut pkt = rx.alloc_one(DEF_HEADROOM, DEF_TAILROOM, raw.len())?;
    if !pkt.put_payload(&raw) {
      return Err(TunError::NoSpace.into());
    }
    rx.push(pkt);
  }

  router.dispatch_rx(&mut rx, &mut |net, pkt| {
    println!("routed to {:?}, len={}", net, pkt.payload().len());
  });
  Ok(())
}
