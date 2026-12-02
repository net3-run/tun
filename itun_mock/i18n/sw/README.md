# itun_mock

Msimulishaji wa kadi ya mtandao ya utambuzi mwelekeo mbili bila haki za msimamizi.

Inaunganisha njia mbili za utambuzi ndani ya kumbukumbu, bila haki za msimamizi, dreiva ya kiini, au kifaa halisi, inawezesha michakato kamili ya kupokea paketu, kuchuja, kusambusha, shinikizo la kufyatua na uso wa udhibiti.

Inatumika kwa majaribio ya kipekee, mifano na seti za kiwango, na inaweza kutekelezwa chini ya Miri.

## Uwezo Mkuu

### Jozi ya Mwisho

`MockTunPair::new` inajenga mizingi miwili kulingana na `TunCfg`. Kila mwisho una uso wake wa udhibiti na kuseti `queue_cnt`; jina tupu likitumika, mizingi hutajwa `mock0` na `mock1` tofauti, jina likipangwa mizingi hushiriki jina moja kwa sababu inaelezea njia moja ya utambuzi.

Kuseti zimeundwa kulingana na `Rc<RefCell<..>>`, kitu chote ni `!Send`, sawa na mzunguko wa uendeshaji wa mstari mmoja unaoingizwa badala yake, na lazima ishike kwenye mstari ulioiunda.

### Uso wa Data

Paketu zinazotumwa kwenye mwisho kwanza hutumika kuchuja kelele na MTU ya mwisho huo, kisha zinazamishwa kwenye kuseti ya mwisho wa kinyume kwa hash ya seti tano ya IPv6, zikichanganya tabia ya RSS ya kadi halisi yenye kuseti nyingi.

Vikubwa vya pozi hujitolewa moja kwa moja kati ya mizingi; safu ya kufunga na kurudi inahamisha ishara moja tu, isiikodhi baita za mizigo; mwenyeji wa mwisho wa kikubwa akikitoa, hurudi kwenye pozi ya awali.

Kila kuseti inaweza kuhifadhi paketu hadi `QUEUE_CAP` (64):

- `send_batch` inachukua mfululizo wa awali ambao unaweza kushikwa na umesambuliwa kwa mpangilio; paketu ya kwanza isikaweza kushikwa, inarudisha 0, zilizopouwa husalia kwenye mkutano.
- `recv_batch` inanunuika kwenye kuseti tupu hadi mwisho wa kinyume andae na kufungua, inatumika kuthibitisha shinikizo la kufyatua na usalama wa kufuta.

Upande wa kutuma na upande wa kupokea wote hufanya kuchuja kelele na zaidi ya MTU; mzunguko halisi hufanya kuchuja upande wa kupokea tu, msimulishaji ni mkali zaidi.

Kupokea paketu kunatumia tena `PktMeta` ya mtumiaji, ikiwemo `net_id` na maelezo ya GSO, isiichanganyiki maelezo ya kifaa halisi. Majaribio yanayotegemea data ya kielekeo ya kifaa huwa sahihi kwa msimulishaji tu.

Idadi ya kuseti kila upande ni sawa na `queue_cnt` kwa makini, kwa hivyo matukio ya kusambusha kuseti nyingi ni ya kipekee kwa Linux; mizunguko halisi ya macOS na Windows hufungua kuseti moja tu.

### Uso wa Udhibiti

`MockTunCtl` inatunza MTU, anasha za IPv6 za utambuzi na jedwali la njia ndani ya kumbukumbu, na inaweza kutazamwa tena kwa wakati kweli ili kuthibitisha matokeo ya udhibiti wa kina. Maana inalingana na mizunguko halisi:

- Anasha moja kiingizi kimoja, kiingiji cha lengo kimoja njia moja, kufuta kinafanya kazi kwa utambulisho.
- Anasha ya mahali paa njia, ya kusambaza kwa vichwa, ya kuzungusha na zisizooamuliwa zinarudisha `NotSupported`.
- Kufuta anasha hufuta chanzo kinachopendelewa cha njia iliyounganishwa.
- `add_route` inabadilisha safu tu wakati metri haifanani, sawa na Linux na Windows; macOS inashikilia safu ya zamani, kubadilisha metri huhitaji kufuta mmoja na kuongeza mmoja wa `sync_route_li`.
- `del_route` inafuta kwa kiingiji cha lengo, sawa na macOS na Windows; Linux inafuta kwa lengo pamoja na metri na inafuta safu ya picha tu.
- Kubadilisha kiingiji hakufuti chanzo kinachopendelewa, sawa na macOS na Windows; Linux hufuta.
- `norm_route` inapinda metri `0` kuwa `1024` kulingana na Linux.

Msimulishaji hutumia kanuni ya kupinda metri ya Linux, ili maelezo ya awali yalingane kwenye mizunguko mitatu; `del_addr` hufuta chanzo kinachopendelewa cha njia iliyounganishwa, sawa na Linux na macOS. Ili kuhitaji maana ya kufuta njia ya Linux kwa makini, tumia kifaa cha msimulishaji kwenye majaribio ya mux.

Ukifungua, inathibitisha nafasi ya awali ya baita 10 za `vnet_hdr` na kiwango cha juu cha kuseti 256, kikilinganishwe na Linux. `set_mtu` inakataa thamni ndogo ya chini ya kiwango cha chini cha IPv6 au kubwa ya juu ya MTU ya kufungwa: dirishia la kupokea limeamuliwa tangu ufunguaji, kama kifaa halisi lazima ufungue upya ili kuongeza.

## Matumizi

Mchakato hapa chini unalingana na `examples/pair_echo.rs`: ongeza anasha mwisho mmoja, tuma paketu moja ya IPv6/UDP kutoka mwisho wa kinyume, kisha upokee upande wa kinyume na utazame tena uso wa udhibiti.

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use hio::Runtime;
use itun_mock::MockTunPair;
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, TunBatch, TunCfg, TunCtl, TunError, TunPkt, TunQueue};

/// Jenga paketu moja ya IPv6/UDP; kifaa cha msimulishoki huchuja na kusambua kwa kichwa cha IPv6 tu.
fn udp_packet(src: Ipv6Addr, dst: Ipv6Addr, payload: &[u8]) -> Vec<u8> {
  let l4_len = 8 + payload.len();
  let mut wire = vec![0_u8; IPV6_HDR_LEN + l4_len];
  wire[0] = 0x60;
  wire[4..6].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[6] = PROTO_UDP;
  wire[7] = 64;
  wire[8..24].copy_from_slice(&src.octets());
  wire[24..40].copy_from_slice(&dst.octets());
  wire[40..42].copy_from_slice(&5000_u16.to_be_bytes());
  wire[42..44].copy_from_slice(&5001_u16.to_be_bytes());
  wire[44..46].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[48..].copy_from_slice(payload);
  wire
}

fn main() -> Result<(), Box<dyn Error>> {
  let cfg = TunCfg::new().with_queue_cnt(1).with_mtu(1500);
  let MockTunPair {
    mut side_a,
    mut side_b,
  } = MockTunPair::new(&cfg)?;
  let local: Ipv6Cidr = "2001:db8:1::1/64".parse()?;
  side_a.ctl.add_addr(local)?;

  let mut server = side_a.queue_li.remove(0);
  let mut client = side_b.queue_li.remove(0);
  let peer: Ipv6Addr = "2001:db8:1::2".parse()?;
  let rt = Runtime::new()?;

  rt.block_on(async {
    let raw = udp_packet(peer, local.addr(), b"ping");
    let mut tx = PktBatch::new(PktPool::new());
    let mut pkt = tx.alloc_one(DEF_HEADROOM, DEF_TAILROOM, raw.len())?;
    if !pkt.put_payload(&raw) {
      return Err(TunError::NoSpace.into());
    }
    tx.push(pkt);
    let sent = client.send_batch(&mut tx).await?;

    // Mwisho wa kinyume unasambua kwa hash ya seti tano ya IPv6, kuseti moja inahitaji kusonga kwenye kuseti hii tu.
    let mut rx = PktBatch::new(PktPool::new());
    let got = server.recv_batch(&mut rx).await?;
    println!(
      "Imetumwa paketu {sent}, imepokea paketu {got}, mizigo ya kwanza {} baita",
      rx.slice().first().map_or(0, |pkt| pkt.payload().len())
    );
    Ok::<(), itun_mock::Error>(())
  })?;

  println!("MTU={}, anasha={:?}", side_a.ctl.mtu(), side_a.ctl.addr_li());
  Ok(())
}
```

## Ufuku

### `MockTunPair::new`

Inajenga mizingi miwili kulingana na mwelekeo. Mwelekeo si sahihi, jiometri ya kupokea isishiki kwenye kikubwa cha pozi, nafasi ya awali ya `vnet_hdr` chini ya baita 10, au idadi ya kuseti 0 au zaidi ya 256, inarudisha hitilafu, isiisiache kitu chingine kilichojengwa nusu.

### `MockSide`

Sehemu mbili zinazoonekana za mwisho: `ctl` ni uso wa udhibiti, `queue_li` ni kuseti zilizopangwa kwa mpangilio wa `queue_idx`.

### `MockTunQueue::rx_len`

Inarudisha idadi ya paketu zinarasimamwa sasa kwenye kuseti hii. Majaribio yanaweza kuthibitisha kuseti si tupu kabla ya `recv_batch` kuinunuika.

### `QUEUE_CAP`

Nguvu ya kuseti moja ya kupokea, imeshikiliwa kuwa 64.

### `MockTunCtl`

Inatekeleza `TunCtl`, ikitoa `name`, `if_idx`, `mtu`, `set_mtu`, kuongeza na kufuta anasha na njia pamoja na kutazama tena, na `norm_route`. Kuongeza na kufuta zote ni bora, `sync_addr_li` na `sync_route_li` hazihitaji hatua maalum ili kukamilika.

## Viungo

- [itun_trait](https://crates.io/crates/itun_trait): kifaa, kuseti, uso wa udhibiti na mkataba wa mtandao wa utambuzi.
- [itun_pkt](https://crates.io/crates/itun_pkt): vikubwa vya pozi, uchambuzi wa IPv6 na kuchuja kelele.
- [hio](https://atomgit.com/net3/hio): mazingira ya `sync` yanayotoa misingi ya kufungua ya mstari mmoja.
