# itun_mux

Ļauj vairākiem neatkarīgiem virtuālajiem tīkliem atkalizmantot vienu un to pašu TUN ierīci。

Vadības plakne vispirms pierāda, ka atsevišķo tīklu adreses un maršrutēšanas prefiksi nepārklājas, un pēc tam katru izmaiņu samazina līdz minimālajam incrementam; datu plakne veic maršrutēšanu pēc garākā prefiksa atbilstības galamērķa adresei un ar ierobežotu plūsmu kešatmiņu piesaista validētās plūsmas attiecīgajam tīklam。

Piemērots scenārijam, kad vienā resursdatorā tiek darbināti vairāki pārklājuma tīkli un visam trafikam jāizmanto viena virtuālā tīkla karte un viens uz kodoliem piesaistīts sūtīšanas/uztveršanas cikls。

## Veiktspējas novērtējums

${ ./bench.md }

## Galvenās iespējas

### Savstarpēji izslēdzoša deklarācija

`MuxClaim` apraksta lokālās adreses, maršrutus un MTU, ko tīkls vēlas aizņemt. Abu pušu saraksti tiek apstrādāti kā kopas: pirms salīdzināšanas tiek kārtoti un atkārtotie izmesti; izsaucēja dotā secība incrementu neietekmē。

Vienā deklarācijā vienai adresei tiek saglabāts tikai platākais prefikss, bet vienam galamērķa prefiksam — tikai zemākais metric; tas atbilst ierakstiem, ko kodols galu galā saglabā。

`ClaimTable::upsert` vispirms veic visas pārbaudes un pēc tam iesniedz vienā reizē:

- Adresei jābūt deklarējamai; saites lokālās, multiraides, loopback un nenorādītās adreses atgriež `NotSupported`。
- Maršruta vēlamajam avotam jāpieder šī tīkla adresēm, pretējā gadījumā tiek atgriezts `Conflict`. Kodols atsaista maršruta vēlamo avotu, kad adrese pazūd; ja cits tīkls noņem šo adresi, šī deklarācija pastāvīgi būs priekšā ierīcei, un neviens turpmāks increments to nevarēs izlabot。
- Jaunās deklarācijas adreses un maršrutēšanas prefiksi nedrīkst pārklāties ar pārējo tīklu adresēm un prefiksiem, pretējā gadījumā tiek atgriezts `Conflict`; noraidītā deklarācija netiek daļēji piemērota。

Adreses prefiksa maiņa tiek pārrakstīta kopā ar maršrutiem, kas to piesaista, lai pēc adreses atgriešanas vēlamais avots atjaunotos; kad adrese tiek neatgriezeniski noņemta, tīkla maršruti, kas to piesaista, notīra vēlamo avotu。

### Minimālais increments un kļūdu labošana

`MuxDelta` pārnēsā tikai patiesi mainītos ierakstus: pievienotās/dzēstās adreses, pievienotos/dzēstos maršrutus, jauno minimālo MTU vai atzīmi “tīkls, kas pēdējais deklarēja MTU, ir aizgājis”。

`ClaimTable::sync_ctl` piemēro incrementu sinhronajam ierīces rokturim; trešais parametrs ir MTU, kāds bija ierīces atvēršanas brīdī: to izmanto atjaunošanai, kad aiziet pēdējais tīkls, kas deklarēja MTU。

- Pirms piemērošanas pārbauda, vai increments joprojām atbilst pašreizējai tabulai, tostarp koplietotajam MTU. Ja starplaikā jauna deklarācija jau ir radījusi incrementu, vecais increments atgriež `Superseded` un ierīce netiek atgriezta vecajā stāvoklī。
- Adreses un maršruti tiek piemēroti vispirms, MTU tiek nodots pēdējais; ja ierīce noraida kādu MTU, tas nebloķē tā paša incremeta adreses un maršrutus。
- Dzēšana notiek pirms pievienošanas, tāpēc adrese īslaicīgi neparādās divreiz; ierīcē jau atbilstošie ieraksti tiek izlaisti, tāpēc viena un tā paša incremeta atkārtota piemērošana ir idempotenta。
- Adreses dzēšana notīra to piesaistošo maršrutu vēlamo avotu, tāpēc maršrutu momentuzņēmums tiek nolasīts pēc adrešu posma, lai turpmākā pievienošana varētu pārrakstīt šo rindu。

Jebkura soļa neizdošanās atzīmē tabulu kā labojamu. Nākamā deklarācijas maiņa atkārtoti paziņos visus pašreizējos ierakstus un pabeigs neizdevušā incremeta neizpildītās dzēšanas; pretējā gadījumā noņemtā tīkla adreses vai maršruti paliks ierīcē neatgriezeniski。

`ClaimTable::submit` iesniedz asinhroni caur `CtlSink`, atkalizmantojot to pašu svaiguma pārbaudi un kļūdu uzskaiti. `MuxDelta::submit` ir tiešas iesniegšanas ieeja bez pieejamas tabulas: tā nevar salīdzināt ierīces momentuzņēmumu vai pārbaudīt, vai increments joprojām ir aktuāls, un ir piemērota tikai vietās, kur `ClaimTable` nav pieejama。

### Maršrutēšana bez slēdzenēm

`MuxRouter` pēc prefiksa garuma izveido jaucējkausus un vaicā no garākā prefiksa uz īsāko; ja vienas plūsmas avota adrese nav galamērķa prefiksā, tai joprojām jāpieder atrastajam tīklam。

Sūtīšanas un saņemšanas ceļi neņem slēdzenes, neaiztiek atomu mainīgos, neveic kaudzes atmiņas piešķiri katrai paketei un neiet caur starpposma pagaidu partijām:

- `dispatch_rx` pēc galamērķa adreses izvēlas tīklu, pārbauda avota adreses piederību, ieraksta `PktMeta::net_id` un pēc tam nodod atzvanīšanas funkcijai sākotnējā secībā。
- `collect_tx` pārbauda tikai to, vai galamērķa adrese pieder sūtošajam tīklam. Virtuālais tīkls ir kods tajā pašā procesā, kam pieder ierīces rokturis, un avota adreses viltošana nav robeža, ko šis slānis var aizsargāt; pārbaudot tikai galamērķi, tīklam arī tiek ļauts likumīgi izmantot saites lokālo avota adresi。

`FlowCache` kā atslēgu izmanto `itun_pkt::FlowKey` adrešu pāri, ar `addr_hash` izvēlas grupu, izmanto 4 virzienu kopu asociatīvo kešatmiņu un fiksētu limitu `FLOW_CACHE_LIMIT` (4096 ieraksti); ieraksti noveco pēc tam, kad `FLOW_TTL_SEC` (180 sekundes) nav lietoti. Tipu definē `itun_pkt`, un `itun_mux` vairs neeksportē tāda paša nosaukuma tipu. Visas tabulas notīrīšana ar paaudzes numuru tiek veikta konstantā laikā, neaiztiekot kaudzi。

Karstā atjaunināšana, kurā prefiksu saraksts nav mainījies (piemēram, koriģēts tikai MTU), saglabā plūsmu kešatmiņu; jebkuras prefiksa izmaiņas notīra kešatmiņu, jo kešatmiņā esošajam tīklam var vairs nepiederēt to piesaistošā galamērķa adrese。

### Fasāde

`Mux` vienlaikus satur `ClaimTable` un `MuxRouter`. Viena deklarācijas maiņa vienlaikus atjaunina vadības tabulu, maršrutēšanas prefiksus un incrementu, izvairoties no tā, ka tiek atjaunināta tikai tabula, bet maršruti aizmirsti, kā rezultātā trafiks turpinātu iet uz jau noņemtu tīklu。

Abi objekti joprojām ir izmantojami neatkarīgi: ja vadības plakne un datu plakne jādarbina no dažādiem kodoliem, pietiek vienkārši kombinēt `ClaimTable` un `MuxRouter`。

## Lietošana

Turpmākā plūsma atbilst `examples/claim_router.rs`: deklarē divus nepārklājošus prefiksus, pārbauda, ka konfliktējošā deklarācija tiek noraidīta, un pēc tam nodod paketes attiecīgajam tīklam pēc galamērķa prefiksa。

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use itun_mux::{ClaimTable, MuxClaim, MuxRouter};
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, Ipv6Route, NetId, TunBatch, TunError, TunPkt};

/// Konstruē IPv6/UDP paketi; maršrutēšana nolasa tikai adreses un nepārbauda transporta slāņa kontrolsummu。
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
    "net_a +{} adreses +{} maršruti; net_b +{} adreses +{} maršruti; spēkā esošais MTU={:?}",
    delta_a.add_addr_li.len(),
    delta_a.add_route_li.len(),
    delta_b.add_addr_li.len(),
    delta_b.add_route_li.len(),
    table.effective_mtu()
  );

  // Viena adrese vai maršruts var piederēt tikai vienam tīklam; pārklājošās deklarācijas tiek noraidītas pirms piemērošanas。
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
    println!("Maršruts uz {net:?}, lietderīgā slodze {} baiti", pkt.payload().len());
  });
  Ok(())
}
```

Lai piemērotu incrementu ierīcei, izmanto sinhrono rokturi:

```rust
use itun_mux::{ClaimTable, MuxClaim};
use itun_trait::{TunCfg, TunCtl};

fn apply(ctl: &mut impl TunCtl, table: &mut ClaimTable, cfg: &TunCfg) -> itun_trait::Result<()> {
  let delta = table.upsert(itun_trait::NetId(1), MuxClaim::default())?;
  // Trešais parametrs ir MTU, kāds bija ierīces atvēršanas brīdī; to izmanto atjaunošanai, kad aiziet pēdējā MTU deklarācija。
  table.sync_ctl(ctl, &delta, cfg.mtu)
}
```

## Saskarne

### `ClaimTable::upsert`

Aizstāj viena tīkla pilnu deklarāciju un atgriež minimālo incrementu. Validācijas neizdošanās gadījumā tabula un ierīce nemainās。

### `ClaimTable::add_addr` / `del_addr`

Pievieno vai dzēš vienu adresi esošajā deklarācijā un atgriež incrementu. Ja adrese jau ir deklarācijā vai jau neeksistē, atgriež tukšu incrementu un neveic sistēmas izsaukumus。

### `ClaimTable::add_route` / `del_route`

Pievieno vai dzēš vienu maršrutu esošajā deklarācijā un atgriež incrementu. Maršruts vispirms tiek normalizēts pēc tīkla adreses un pēc tam piedalās salīdzināšanā。

### `ClaimTable::remove`

Noņem tīklu un atgriež visas tā atbrīvotās adreses un maršrutus。

### `ClaimTable::claim` / `effective_mtu`

Nolasa attiecīgā tīkla pašreizējo deklarāciju un visu pievienoto tīklu deklarēto minimālo MTU。

### `ClaimTable::sync_ctl`

Piemēro incrementu `TunCtl`. Vispirms pārbauda svaigumu; neizdošanās gadījumā reģistrē labošanas stāvokli; MTU tiek nodots pēdējais。

### `ClaimTable::submit`

Asinhroni iesniedz incrementu caur `CtlSink`; validācija un kļūdu uzskaite ir tāda pati kā `sync_ctl`。

### `MuxDelta::is_empty`

Nosaka, vai increments nesatur nevienu ierīces darbību。

### `MuxDelta::submit`

Tieši iesniedz incrementu, ja nav pieejama `ClaimTable`: vispirms dzēš, pēc tam pievieno, visbeidzot MTU. Svaigumu nav iespējams pārbaudīt; atkārtota iesniegšana paļaujas tikai uz ierīces darbību idempotenci, lai nonāktu stabilā stāvoklī。

### `MuxRouter::upsert`

Instalē vai aizstāj galamērķa prefiksu, kas pieder tīklam. Prefiksu saraksts tiek normalizēts pirms salīdzināšanas; tikai saraksta izmaiņu gadījumā pārbūvē kausus un notīra plūsmu kešatmiņu。

### `MuxRouter::remove`

Noņem tīklu un notīra piesaistītās plūsmas。

### `MuxRouter::dispatch_rx`

Pēc garākā prefiksa atbilstības galamērķa adresei pārbauda avota adreses piederību, ieraksta `net_id` un pēc tam nodod atzvanīšanas funkcijai. Paketes, kas neatbilst vai kuru avots nepieder attiecīgajam tīklam, tiek izmestas。

### `MuxRouter::collect_tx`

Apvieno paketes, kuru galamērķa adrese pieder `net`, ar tīkla kartes izejas partiju un ieraksta `net_id`; pārējās paketes izmet。

### `MuxRouter::flow_len`

Atgriež pašlaik piesaistīto plūsmu skaitu, lai novērotu kešatmiņas svārstības。

### `FlowCache::get` / `insert`

Publiskā kešatmiņas vaicāšanas un ierakstīšanas saskarne; atslēgas tips nāk no `itun_pkt`:

```rust
use itun_mux::FlowCache;
use itun_pkt::FlowKey;
use itun_trait::NetId;

fn pin_flow(cache: &mut FlowCache, src: u128, dst: u128, now_sec: u64) -> Option<NetId> {
  // Atslēga, kas satur tikai adrešu pāri; pārējie lauki ir itun_pkt iekšējā implementācija。
  let key = FlowKey::new(src, dst);
  cache.insert(key, NetId(1), now_sec);
  cache.get(key, now_sec)
}
```

`get` neatsvaidzina laika zīmogu; `insert`, kad grupa ir pilna, pārraksta novecojušu vai visvecāko ierakstu。

### `Mux`

`new`, `upsert`, `remove`, `router_mut`. `upsert` vienlaikus atjaunina deklarāciju tabulu un maršrutēšanas prefiksus; noraidīšanas gadījumā abas puses netiek mainītas。

## Atkarības

- [itun_trait](https://crates.io/crates/itun_trait): adreses, maršruti, `TunCtl`, `CtlSink` un `NetId`。
- [itun_pkt](https://crates.io/crates/itun_pkt): IPv6 parsēšana, pakešu partijas un plūsmu kešatmiņas atslēga `FlowKey`。
- [ihash](https://crates.io/crates/ihash): prefiksu tabulas un plūsmu kešatmiņas jaucēšana。
- [coarsetime](https://crates.io/crates/coarsetime): plūsmu kešatmiņas rupjgraudains pulkstenis。

## Veiktspējas novērtējuma detaļas

${ ./bench/detail.md }
