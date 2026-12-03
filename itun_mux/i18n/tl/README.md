# itun_mux

Hayaang muling gamitin ng maraming independiyenteng virtual na network ang isang TUN device.

Patunayan muna ng control plane na hindi nagkakapatong ang mga address at route prefix ng bawat network, pagkatapos ay i-compress ang bawat pagbabago sa pinakamaliit na delta; ang data plane ay naghahati ng trapiko ayon sa longest-prefix match sa destination address, at ginagamit ang bounded flow cache para i-pin ang mga na-validate nang flow sa katumbas na network.

Angkop ito sa mga sitwasyong nagpapatakbo ng maraming overlay network sa parehong host, ngunit gustong ibahagi ng lahat ng trapiko ang isang virtual NIC at isang set ng core-pinned na receive/send loop.

## Pagtatasa ng Pagganap

${ ./bench.md }

## Pangunahing Kakayahan

### Mga Eksklusibong Claim

Inilalarawan ng `MuxClaim` ang lokal na address, route, at MTU na sasakupin ng isang network. Ang mga listahan sa magkabilang panig ay pinoproseso bilang set: pinag-uuri-uri at tinatanggalan ng duplicate bago ihambing; hindi nakakaapekto sa delta ang pagkakasunod-sunod na ibinigay ng caller.

Sa loob ng isang claim, pinapanatili lamang para sa parehong address ang pinakamalawak na prefix, at para sa parehong destination prefix ang pinakamababang metric; tumutugma ito sa mga entry na pinapanatili sa huli ng kernel.

Ang `ClaimTable::upsert` ay nagsasagawa muna ng lahat ng validation, pagkatapos ay isang beses na nagko-commit:

- Dapat maaaring i-claim ang address; ang link-local, multicast, loopback, at unspecified address ay nagbabalik ng `NotSupported`.
- Ang preferred source ng route ay dapat kabilang sa mga address ng network na ito; kung hindi, nagbabalik ito ng `Conflict`. Kapag nawala ang address, inaalis ng kernel ang preferred source ng route; kung aalisin ng ibang network ang address na iyon, mananatiling permanente ang claim na ito nang mas nauuna kaysa sa device, at walang kasunod na delta ang makakapag-ayos.
- Hindi dapat magpatong ang bagong claim sa mga address at route prefix ng iba pang network; kung hindi, nagbabalik ito ng `Conflict`; ang tinanggihang claim ay hindi bahagyang naipapatupad.

Kapag nagpalit ng prefix ang address, muling isusulat ito kasama ang mga route na naka-pin dito, para maibalik ang preferred source kapag naibalik ang address; kapag permanente nang inalis ang address, aalisin ng mga route sa network na iyon na naka-pin dito ang preferred source.

### Pinakamaliit na Delta at Pag-aayos ng Pagkabigo

Ang `MuxDelta` ay nagdadala lamang ng mga entry na tunay na nagbago: pagdaragdag/pag-alis ng address, pagdaragdag/pag-alis ng route, bagong minimum na MTU, o ang markang “umalis na ang huling network na nag-claim ng MTU”.

Ang `ClaimTable::sync_ctl` ay nagre-replay ng delta sa synchronous device handle; ang ikatlong parameter ay ang MTU noong binuksan ang device: ito ang ginagamit para i-restore kapag umalis ang huling network na nag-claim ng MTU.

- Bago mag-replay, i-validate muna na tumutugma pa rin ang delta sa kasalukuyang table, kasama ang shared MTU. Kung may bagong claim na gumawa ng delta sa pagitan, ang lumang delta ay nagbabalik ng `Superseded` at hindi ibinabalik ang device sa lumang estado.
- Maipapatupad muna ang mga address at route, at huling ipapadala ang MTU; kapag tinanggihan ng device ang isang MTU, hindi nito sabay na hinaharang ang mga address at route sa parehong delta.
- Nauuna ang pagbubura bago ang pagdaragdag, kaya hindi pansamantalang lilitaw nang dalawang beses ang isang address; nilalaktawan ang mga entry na tugma na sa device, kaya idempotent ang pag-replay ng parehong delta.
- Kapag nagbura ng address, natatanggal ang preferred source ng mga naka-pin na route, kaya binabasa ang route snapshot pagkatapos ng yugto ng address, para maisulat muli ng kasunod na pagdaragdag ang linyang iyon.

Anumang pagkabigo sa kahit aling hakbang ay magmamarka sa table bilang nangangailangan ng pag-aayos. Ang susunod na pagbabago ng claim ay muling mag-uulat ng lahat ng kasalukuyang entry at kokompletuhin ang mga pagbuburang hindi natapos ng nabigong delta; kung hindi, mananatili nang permanente sa device ang mga address o route ng tinanggal nang network.

Ang `ClaimTable::submit` ay nagsusumite sa pamamagitan ng asynchronous na `CtlSink`, gamit ang parehong freshness validation at failure accounting. Ang `MuxDelta::submit` ay bare submit entry point kapag walang table na magagamit: hindi nito maihahambing ang device snapshot o ma-validate kung kasalukuyan pa ang delta, kaya angkop lamang ito sa mga lugar kung saan hindi makukuha ang `ClaimTable`.

### Lock-free na Paghahati ng Trapiko

Ang `MuxRouter` ay gumagawa ng mga hash bucket ayon sa haba ng prefix, at naghahanap mula sa pinakamahabang prefix pababa sa pinakamaikli; kung ang source address ng isang flow ay wala sa destination prefix, kailangan pa rin itong kabilang sa network na naitugma.

Ang receive at send path ay hindi kumukuha ng lock, hindi humahawak ng atomic variable, hindi gumagawa ng per-packet heap allocation, at hindi dumadaan sa intermediate staging batch:

- Pinipili ng `dispatch_rx` ang network ayon sa destination address, vine-validate ang pagmamay-ari ng source address, isinusulat ang `PktMeta::net_id`, at ibinibigay sa callback nang ayon sa orihinal na pagkakasunod-sunod.
- Tanging vine-validate ng `collect_tx` na kabilang ang destination address sa sending network. Ang virtual na network ay same-process code na may hawak ng device handle, kaya ang source-address spoofing ay hindi hangganan na kayang bantayan ng layer na ito; ang pagsuri lamang sa destination ay nagbibigay-daan din sa network na legal na gumamit ng link-local source address.

Ginagamit ng `FlowCache` ang address pair ng `itun_pkt::FlowKey` bilang key, ang `addr_hash` para pumili ng set, at gumagamit ng 4-way set associative na disenyo na may fixed na limitasyong `FLOW_CACHE_LIMIT` (4096 entry); nag-e-expire ang entry kapag hindi nagamit sa loob ng `FLOW_TTL_SEC` (180 segundo). Ang type ay tinukoy ng `itun_pkt`, at hindi na nag-e-export ang `itun_mux` ng type na may parehong pangalan. Ang pag-clear ng buong table ay nagagawa sa constant time sa pamamagitan ng generation number, nang hindi humahawak sa heap.

Ang hot update na hindi nagbabago ang prefix list (halimbawa, pagsasaayos lamang ng MTU) ay nagpapanatili ng flow cache; anumang pagbabago sa prefix ay mag-clear ng cache, dahil maaaring hindi na pag-aari ng network sa cache ang destination address na naka-pin dito.

### Facade

Sabay na hawak ng `Mux` ang `ClaimTable` at `MuxRouter`. Ang isang pagbabago ng claim ay sabay na nag-a-update ng control table, route prefix, at delta, para maiwasan ang pag-update lamang ng table at makalimutan ang route, na magdudulot ng patuloy na pagpapadala ng trapiko sa tinanggal nang network.

Nananatiling magagamit nang hiwalay ang dalawang object: kapag kailangang magpatakbo ng control plane at data plane mula sa magkaibang core, pagsamahin lang nang direkta ang `ClaimTable` at `MuxRouter`.

## Paggamit

Ang sumusunod na daloy ay tumutugma sa `examples/claim_router.rs`: mag-claim ng dalawang prefix na hindi nagkakapatong, i-validate na tinatanggihan ang magkakasalungat na claim, pagkatapos ay ipadala ang packet sa katumbas na network ayon sa destination prefix.

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use itun_mux::{ClaimTable, MuxClaim, MuxRouter};
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, Ipv6Route, NetId, TunBatch, TunError, TunPkt};

/// Gumagawa ng isang IPv6/UDP packet; ang dispatch ay nagbabasa lamang ng address at hindi nagva-validate ng transport-layer checksum.
fn udp_packet(src: Ipv6Addr, dst: Ipv6Addr, payload: &[u8]) -> Vec<u8> {
  let l4_len = 8 + payload.len();
  let mut wire = vec![0_u8; IPV6_HDR_LEN + l4_len];
  wire[0] = 0x60;
  wire[4..6].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[6] = PROTO_UDP;
  wire[7] = 64;
  wire[8..24].copy_from_slice(&src.octets());
  wire[24..40].copy_from_slice(&dst.octets());
  wire[40..42].copy_from_slice(&4000_u16.to_be_bytes());
  wire[42..44].copy_from_slice(&9_u16.to_be_bytes());
  wire[44..46].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[48..].copy_from_slice(payload);
  wire
}

fn main() -> Result<(), Box<dyn Error>> {
  let net_a = NetId(1);
  let net_b = NetId(2);
  let cidr_a: Ipv6Cidr = "2001:db8:a::1/64".parse()?;
  let cidr_b: Ipv6Cidr = "2001:db8:b::1/64".parse()?;
  let claim_a = MuxClaim {
    addr_li: vec![cidr_a],
    route_li: vec![Ipv6Route::new("2001:db8:a::/64".parse()?, Some(cidr_a.addr()), 10)],
    mtu: Some(1500),
  };
  let claim_b = MuxClaim {
    addr_li: vec![cidr_b],
    route_li: vec![Ipv6Route::new("2001:db8:b::/64".parse()?, Some(cidr_b.addr()), 10)],
    mtu: Some(1400),
  };

  let mut table = ClaimTable::new();
  let delta_a = table.upsert(net_a, claim_a.clone())?;
  let delta_b = table.upsert(net_b, claim_b.clone())?;
  println!(
    "net_a +{} address +{} route; net_b +{} address +{} route; effective MTU={:?}",
    delta_a.add_addr_li.len(),
    delta_a.add_route_li.len(),
    delta_b.add_addr_li.len(),
    delta_b.add_route_li.len(),
    table.effective_mtu()
  );

  // Ang isang address o route ay maaaring pag-aari lamang ng isang network; tinatanggihan ang magkakapatong na claim bago pa ito maipatupad.
  let conflict = table.upsert(
    NetId(3),
    MuxClaim {
      addr_li: vec![cidr_a],
      ..MuxClaim::default()
    },
  );
  assert!(conflict.is_err());

  let mut router = MuxRouter::new();
  router.upsert(net_a, &claim_a);
  router.upsert(net_b, &claim_b);

  let mut rx = PktBatch::new(PktPool::new());
  for raw in [
    udp_packet("2001:db8:a::2".parse()?, "2001:db8:a::9".parse()?, b"net-a"),
    udp_packet("2001:db8:b::2".parse()?, "2001:db8:b::9".parse()?, b"net-b"),
  ] {
    let mut pkt = rx.alloc_one(DEF_HEADROOM, DEF_TAILROOM, raw.len())?;
    if !pkt.put_payload(&raw) {
      return Err(TunError::NoSpace.into());
    }
    rx.push(pkt);
  }

  router.dispatch_rx(&mut rx, &mut |net, pkt| {
    println!("Ruta papunta sa {net:?}, payload na {} byte", pkt.payload().len());
  });
  Ok(())
}
```

Kapag ipinapatupad ang delta sa device, gamitin ang synchronous handle:

```rust
use itun_mux::{ClaimTable, MuxClaim};
use itun_trait::{TunCfg, TunCtl};

fn apply(ctl: &mut impl TunCtl, table: &mut ClaimTable, cfg: &TunCfg) -> itun_trait::Result<()> {
  let delta = table.upsert(itun_trait::NetId(1), MuxClaim::default())?;
  // Ang ikatlong parameter ay ang MTU noong binuksan ang device; ito ang ginagamit para i-restore kapag umalis ang huling MTU claim.
  table.sync_ctl(ctl, &delta, cfg.mtu)
}
```

## Interface

### `ClaimTable::upsert`

Pinapalitan ang kumpletong claim ng isang network at ibinabalik ang pinakamaliit na delta. Kapag nabigo ang validation, hindi nagbabago ang table at device.

### `ClaimTable::add_addr` / `del_addr`

Nagdadagdag o nag-aalis ng isang address sa kasalukuyang claim at ibinabalik ang delta. Kung ang address ay nasa claim na o wala na, ibinabalik ang empty delta at walang system call na nagagawa.

### `ClaimTable::add_route` / `del_route`

Nagdadagdag o nag-aalis ng isang route sa kasalukuyang claim at ibinabalik ang delta. Nino-normalize muna ang route ayon sa network address bago ihambing.

### `ClaimTable::remove`

Tinatanggal ang isang network at ibinabalik ang lahat ng address at route na pinakawalan nito.

### `ClaimTable::claim` / `effective_mtu`

Binabasa ang kasalukuyang claim ng isang network, pati na ang minimum na MTU ng lahat ng naka-mount na claim ng network.

### `ClaimTable::sync_ctl`

Ini-replay ang delta sa `TunCtl`. Sinusuri muna ang freshness; kapag nabigo, itinatala ang status na nangangailangan ng pag-aayos; huling ipinapadala ang MTU.

### `ClaimTable::submit`

Isinusumite ang delta nang asynchronous sa pamamagitan ng `CtlSink`; pareho sa `sync_ctl` ang validation at failure accounting.

### `MuxDelta::is_empty`

Tinitiyak kung walang anumang device operation na nilalaman ang delta.

### `MuxDelta::submit`

Direktang isinusumite ang delta kapag walang `ClaimTable`: mag-alis muna, magdagdag, at huling MTU. Hindi ma-validate ang freshness; ang paulit-ulit na pagsusumite ay umaasa lamang sa idempotency ng device operations para mag-converge.

### `MuxRouter::upsert`

Ini-install o pinapalitan ang destination prefix na pag-aari ng isang network. Inihahambing ang prefix list pagkatapos ng normalization; kapag nagbago lamang ang listahan ay muling binubuo ang mga bucket at ginagawang empty ang flow cache.

### `MuxRouter::remove`

Tinatanggal ang network at nililinis ang mga naka-pin na flow.

### `MuxRouter::dispatch_rx`

Naghahanap gamit ang longest-prefix match sa destination address, vine-validate ang pagmamay-ari ng source address, isinusulat ang `net_id`, at ibinibigay sa callback. Itinatapon ang mga packet na hindi tumutugma o hindi kabilang ang source sa network na iyon.

### `MuxRouter::collect_tx`

Pinagsasama-sama sa NIC output batch ang mga packet na kabilang ang destination address sa `net`, at isinusulat ang `net_id`; itinatapon ang ibang packet.

### `MuxRouter::flow_len`

Ibinabalik ang bilang ng mga kasalukuyang naka-pin na flow, para obserbahan ang cache churn.

### `FlowCache::get` / `insert`

Mga pampublikong interface sa pag-query at pag-write ng cache; ang key type ay mula sa `itun_pkt`:

```rust
use itun_mux::FlowCache;
use itun_pkt::FlowKey;
use itun_trait::NetId;

fn pin_flow(cache: &mut FlowCache, src: u128, dst: u128, now_sec: u64) -> Option<NetId> {
  // Key na naglalaman lamang ng address pair; ang ibang field ay internal na implementasyon ng itun_pkt.
  let key = FlowKey::new(src, dst);
  cache.insert(key, NetId(1), now_sec);
  cache.get(key, now_sec)
}
```

Hindi nire-refresh ng `get` ang timestamp; ang `insert` ay nagsasapaw sa expired o pinakalumang entry kapag puno ang set.

### `Mux`

`new`, `upsert`, `remove`, `router_mut`. Sabay na ina-update ng `upsert` ang claim table at route prefix; kapag tinanggihan, hindi gumagalaw ang dalawang bahagi.

## Dependencies

- [itun_trait](https://crates.io/crates/itun_trait): address, route, `TunCtl`, `CtlSink`, at `NetId`.
- [itun_pkt](https://crates.io/crates/itun_pkt): IPv6 parsing, packet batch, at flow cache key na `FlowKey`.
- [ihash](https://crates.io/crates/ihash): hash ng prefix table at flow cache.
- [coarsetime](https://crates.io/crates/coarsetime): coarse-grained na orasan ng flow cache.

## Detalye ng Pagtatasa ng Pagganap

${ ./bench/detail.md }
