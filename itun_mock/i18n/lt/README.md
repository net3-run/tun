# itun_mock

Privilegijų nereikalaujantis dvikryptis virtualaus tinklo plokštės emuliatorius.

Atmintyje susieja dvi virtualias kanalus – nereikia administracinių teisių, branduolio draiverių ar realaus įrenginio – ir leidžia vykdyti pilnius paketų gavimo, filtravimo, paskirstymo, atgalinio slėgio bei valdymo plokštės procesus.

Tinka vienetiniams testams, pavyzdžiams ir referenciniams testų rinkiniams, veikia ir Miri aplinkoje.

## Pagrindiniai gebėjimai

### Porinės galūnės

`MockTunPair::new` pagal `TunCfg` sukuria abu galus. Kiekvienas galas turi nepriklausomą valdymo plokštę ir `queue_cnt` eilių; tuščio vardo atveju galai priskiriami vardai `mock0` ir `mock1`, o nustačius vardą – abu galai dalijasi tuo pačiu vardu, nes aprašomas tas pats virtualus kanalas.

Eilės pagrįstos `Rc<RefCell<..>>`, visas objektas yra `!Send`, atitinka pakeičiamą vienos gijos veikimo laiką – turi likti toje gijoje, kuri jį sukūrė.

### Duomenų plokštė

Iš vieno galo siunčiami paketai pirmiausia praeina per to galo triukšmo ir MTU filtrus, tada pagal IPv6 penkiarūšių hašą išsiunčiami į priešingo galo eilę, imituodami realios daugiaeilės tinklo plokštės RSS elgseną.

Basmės blokai tarp galų perduodami tiesiogiai; ten ir atgal persikelia tik viena rodyklė, apkrovos baitai nėra kopijuojami; kai paskutinis bloko laikytojas jį atleidžia, jis grįžta į pirminę basmę.

Kiekviena eilė talpina ne daugiau kaip `QUEUE_CAP` (64) paketų:

- `send_batch` priima tik pakelių prefiksą, kuris tilpa ir yra išdėliotas pagal maršrutą; jei net pirmas paketas netilpa, grąžinamas 0, o likę lieka partijoje.
- `recv_batch` sustingtuoja tuščioje eilėje, kol priešingas galas parašo ir pabudina; tinka atgalinio slėgio ir atšaukimo saugumo patikrinimui.

Siuntimo ir gavimo pusėse atliekamas triukšmo ir MTU viršijimo filtravimas; realus galinis galojimas filtruoja tik gavimo pusėje – imitacija yra griežtesnė.

Paketų gavimas tiesiogiai naudoja siųstujo `PktMeta`, įskaitant `net_id` ir GSO deskriptorius, neimituodamas realaus įrenginio deskriptorių atkūrimo. Testai, priklausantys nuo tarpįrenginių metaduomenų, galioja tik imitacijoje.

Kiekvieno galo eilių skaičius griežtai lygus `queue_cnt`, todėl daugiaeilės paskirstymo atvejai atstovauja tik Linux; macOS ir Windows realūs galiniai galojimai atidaro tik vieną eilę.

### Valdymo plokštė

`MockTunCtl` atmintyje tvarko MTU, virtualius IPv6 adresus ir maršrutų lentelę; galima realiuoju laiku perskaityti, norint patikrinti dinaminio valdymo poveikį. Semantika atitinka realius galinius galojimus:

- Vienam adresui – vienas priešdėlis, vienam tikslinio priešdėlio – vienas maršrutas; šalinimas taikomas pagal identitetą.
- Kanalų vietiniai, daugiabučiai, grįžtamojojo ir nenurodyti adresai grąžina `NotSupported`.
- Adreso šalinimas išvalo pritvirtinto maršruto pagrindinį šaltinį.
- `add_route` pakeičia eilutę tik kai metrika skiriasi – atitinka Linux ir Windows; macOS palieka seną eilutę, metrikos keitimui `sync_route_li` reikia vieno šalinimo ir vieno pridėjimo.
- `del_route` šalina pagal tikslinį priešdėlį – atitinka macOS ir Windows; Linux šalina pagal tikslinį priešdėlį ir metriką bei šalina tik snapšoto eilutes.
- Priešdėlio keitimas neišvalo pagrindinio šaltinio – atitinka macOS ir Windows; Linux išvalo.
- `norm_route` pagal Linux sulenkia metriką `0` į `1024`.

Imitacija naudoja Linux metrikos sulenkimo taisyklę, kad tas pats aprašymas būtų palyginti nuoseklus trijuose galiniuose galojimuose; `del_addr` išvalo pritvirtinto maršruto pagrindinį šaltinį – atitinka Linux ir macOS. Reikalingos griežtos Linux maršruto šalinimo savybės – naudokite mux testuose esantį įrenginio imitatorių.

Atidarant patikrinama `vnet_hdr` 10 baitų antraštės rezervacija ir eilių skaičiaus viršutinė riba 256 – atitinka Linux. `set_mtu` atmeta reikšmes, mažesnes už IPv6 minimumą arba didesnes už atidarymo MTU: gavimo langas jau nustatomas atidarant ir, kaip realaus įrenginio atveju, gali būti plečiamas tik atidarinant iš naujo.

## Naudojimas

Žemiau pateikiama eiga atitinka `examples/pair_echo.rs`: vienam galui pridedamas adresas, iš kito galo siunamas IPv6/UDP paketas, tada priešingoje pusėje priimamas ir perskaityta valdymo plokštė.

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use hio::Runtime;
use itun_mock::MockTunPair;
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, TunBatch, TunCfg, TunCtl, TunError, TunPkt, TunQueue};

/// Sukurti IPv6/UDP paketą; emuliacinis įrenginys filtruoja ir paskirsto tik pagal IPv6 antraštę.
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

    // Priešingas galas išsiunčia pagal IPv6 penkiarūšių hašą; esant vienai eilei, paketas būtinai nukris į šią eilę.
    let mut rx = PktBatch::new(PktPool::new());
    let got = server.recv_batch(&mut rx).await?;
    println!(
      "Išsiųsta {sent} paketų, gauta {got} paketų, pirmoji apkrova {} baitų",
      rx.slice().first().map_or(0, |pkt| pkt.payload().len())
    );
    Ok::<(), itun_mock::Error>(())
  })?;

  println!("MTU={}, adresas={:?}", side_a.ctl.mtu(), side_a.ctl.addr_li());
  Ok(())
}
```

## Interfeisas

### `MockTunPair::new`

Pagal konfigūraciją sukuriama abu galai. Klaida grąžinama, kai konfigūracija netinkama, gavimo geometrija netilpa į basmės blokelį, `vnet_hdr` antraštės rezervacija mažesnė nei 10 baitų, arba eilių skaičius lygus 0 ar didesnis nei 256 – neli liekama pusiau sukurtų objektų.

### `MockSide`

Vieno galo du vieši laukai: `ctl` – valdymo plokštė, `queue_li` – pagal `queue_idx` išdėliotos eilės.

### `MockTunQueue::rx_len`

Grąžina šioje eilėje šiuo metu laukiančių paketų skaičių. Testai prieš `recv_batch` sustingtuojimą gali patikrinti, ar eilė netyščia.

### `QUEUE_CAP`

Vienos gavimo eilės talpa, fiksuota 64.

### `MockTunCtl`

Įgyvendina `TunCtl`, siūlo `name`, `if_idx`, `mtu`, `set_mtu`, adresų ir maršrutų pridėjimą, šalinimą ir perskaitymą, taip pat `norm_route`. Pridėjimas ir šalinimas yra idempotentiški; `sync_addr_li` ir `sync_route_li` konverguoja be specialių atvejų.

## Priklausomybės

- [itun_trait](https://crates.io/crates/itun_trait): įrenginio, eilių, valdymo plokštės ir virtualaus tinklo sutartys.
- [itun_pkt](https://crates.io/crates/itun_pkt): basmės blokai, IPv6 skaidymas ir triukšmo filtravimas.
- [hio](https://atomgit.com/net3/hio): `sync` savybė suteikia vienos gijos pabudimo pirminį.
