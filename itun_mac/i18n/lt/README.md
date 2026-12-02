# itun_mac

macOS `utun` masinio vektorinio siuntimo ir priėmimo bei natyvaus BSD valdymo plokštrumos backendas.

Per XNU `recvmsg_x` / `sendmsg_x` vieno sistemos kvietimo perkeliami iki 64 duomenų paketų, o dviem `iovec` segmentais atskiriama 4 baitų protokolo šeimos antraštė nuo IPv6 duomenų; priėmimo kelias duomenų neperkėlia ir neišvaloma.

Valdymo plokštuma tiesiogiai naudoja BSD `ioctl` ir `PF_ROUTE` maršrutų žinutes, nepaleidžia `ifconfig` ar `route` procesų.

## Daržliškumo vertinimas

${ ./bench.md }

## Pagrindinės galimybės

### Masinis siuntimas ir priėmimas

Vienas `utun` valdymo lizdas yra viena eilė, nepriklausomai nuo sukonfigūruotų eilių skaičiaus; kai reikalinga daugiabranduolė, aukštesnis lygis vienoje eilėje išplatina srautus pagal srauto hrašą.

`MacTunQueue` atidarymo metu tiria privapius simbolius `recvmsg_x` ir `sendmsg_x`:

- Kai simboliai prieinami, vienas kvietimas perkelia iki 64 paketų.
- Kai sandbox slėpiai simbolius, automatiškai pereinama į vieną `recvmsg` / `sendmsg` kiekvienam paketui.

Priėmimo langai išankstiniai priskiria poolo paketų; antrasis iovec rodo tiesiai į paketo duomenis, pirmasis – į 4 baitų protokolo šeimos laikinąją sritį. Po branduolio rašymo įteikiamas tik faktinis ilgis, nekopijuojama, neišvaloma.

Siuntimas atstato IPv6 šeimos žymę kiekvienam langui, tada siunčia dviem iovec segmentais; vienas priėmimo ratas persideda šiuos laikinuosius langus, todėl kiekvienas siuntimas juos iš naujo užrašo.

Tuščios eilės sustabdžiamos per `hio` kqueue pasirengimo laukimą; eilės, kurios ką tik gavo paketų, pirmiausia daro kelis nedelsiamus kartojimus, tada sustabdomos. Be `hio` vykdytojo grąžinamas `NotSupported`.

Priėmimo lango talpinamą rėmo ilgį lemia poolo blokas atėmus galvos ir uodegos rezerves, todėl `mtu_bound` gali būti mažesnis už bloko dydį; rėmai, viršijantys ribą, nėra priimami.

### Valdymo plokštuma

`MacTunCtl` valdo sąsajos įjungimą ir išjungimą, MTU, IPv6 adresus ir maršrutus:

- Sąsajos ženkliukai ir MTU vykdomi per `SIOCGIFFLAGS` / `SIOCSIFMTU`.
- Adresai vykdomi per `SIOCAIFADDR_IN6` / `SIOCDIFADDR_IN6`, pridėtant su `IN6_IFF_NODAD`.
- Maršrutai vykdomi per `RTM_ADD` / `RTM_DELETE` ant `PF_ROUTE` lizdo.

Keičiant adreso prefiksą, pirmiausia šalinama sena forma, tada pridedama, nes Darwin priima antrinį alias, bet išlaiko seną maską. Adreso šalinimas neperkera branduolio maršruto įrašo, tik snapshote išvalo fiksuotą pirmenybės šaltinį: branduolys išlaiko įrašą ir leidžia sistemai pasirinkti kitą šaltinio adresą; perkūrimas gali ištrinti maršrutą.

Keičiant adreso prefiksą, fiksuojantis jį maršrutas pirmiausia užfiksuojamas, o po to, atstatžius adresą, iš naujo įrengiamas:

- Šalinimas nepavyko: snapshot pakeičiamas į be šaltinio formą.
- Šalinimas sėkmingas, bet šaltinio pridedimas nepavyko: stengiamasi pridėti be šaltinio maršrutą, išvengiant paskirties juodoji duobė; tik jei ir šis atsinaujinimas nepavyksta, įrašas pašalinamas iš snapshoto.

Maršrutų snapshote kiekvienam paskirties prefiksui išlaikoma tik viena įrašas, nes maršrutų lizdas atitinka pagal paskirtį ir maską. Pridėjus susiduriant su `EEXIST`, tai reiškia, kad maršrutą su tuo prefiksu jau turi koks nors, bet negalima garantuoti, kad jį įrengė šis rankenis, todėl į snapshotą neįrašomas; šalinimas taip pat nukreipiamas tik snapshote užfiksuotoms paskirtims, išvengiant atsitiktinai pašalinti sistemos savo maršrutus.

## Naudojimas

`utun` vienetų pavadinimus priskiria branduolys, todėl pirmiausia atidaryta eilė gauna pavadinimą, o tada pavadinimas, MTU ir eilės viršutinė riba perduodami valdymo plokštumai:

```rust
use itun_mac::{MacTunCtl, MacTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(MacTunCtl, MacTunQueue), Box<dyn std::error::Error>> {
  let queue = MacTunQueue::open(cfg)?;
  // Valdymo plokštuma pirmiausia taiko MTU ir paleidžia sąsają.
  let mut ctl = MacTunCtl::open(queue.name(), cfg.mtu, queue.mtu_bound())?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue))
}
```

Paketų siuntimas ir priėmimas sutampa su kitais backendais:

```rust
use itun_mac::MacTunQueue;
use itun_pkt::{PktBatch, PktPool};
use itun_trait::TunQueue;

async fn serve(queue: &mut MacTunQueue) -> itun_trait::Result<()> {
  let mut batch = PktBatch::new(PktPool::new());
  queue.recv_batch(&mut batch).await?;
  queue.send_batch(&mut batch).await?;
  Ok(())
}
```

## Leidimai

`utun` valdymo lizdų kūrimas, sąsajos ženklelių ir MTU keitimas, adresų ir maršrutų pridėjimas/šalinimas – viskam reikia root teisių.

Kai teisių nepakanka, klaidos supažindinamos kaip `TunError::PermissionDenied`. Crate pats neaukšlina teisių; kai reikia vykdyti su didesniais teisėmis arba kaip sistemos paslauga, galima naudoti [elev](https://crates.io/crates/elev) kartu su `itun` `hot` funkcija.

## Sąsaja

### `MacTunQueue::open`

Pagal `TunCfg` atidaryta viena `utun` eilė. Tuščias pavadinimas arba `utun` leidžia branduoliui priskirti vienetą; `utun<N>` prašo specifinį vienetą. Klaidos grąžinamos, kai konfigūracija negalioja, priėmimo paketo geometrija netelpa į poolo bloką, ar lizdo nustatymai nepavyksta; buferio derinimo nepavykimas neveikia atidarymo.

### `MacTunQueue::name`

Grąžina branduolio priskirtą sąsajos pavadinimą.

### `MacTunQueue::mtu_bound`

Grąžina maksimalų MTU, kurį galima priimti esamu poolo bloku ir rezervėmis。Valdymo plokštuma jį naudoja, kad atmestų MTU, kuris priėmimo metu būtų apkirtas。

### `MacTunCtl::open`

Atidaro valdymo plokštumą, taiko MTU ir paleidžia sąsają. `max_mtu` paprastai perduodama `queue.mtu_bound()`; MTU žemiau IPv6 minimumo grąžina `InvalidMtu`, virš viršutinės ribos – `NoSpace`.

### `MacTunCtl` `TunCtl` įgyvendinimas

Suteikia `name`, `if_idx`, `mtu`, `set_mtu`, adresų ir maršrutų pridėjimą/šalinimą ir perskaitymą. Adresų ir maršrutų šalinimas yra idempotinis; maršrutai atitinkami pagal paskirtį.

## Priklausomybės

- [itun_trait](https://crates.io/crates/itun_trait): eilės, valdymo plokštuma ir adresų tipai.
- [itun_pkt](https://crates.io/crates/itun_pkt): poolas, IPv6 skaidymas, kontrolinė suma ir fragmentavimas.
- [hio](https://atomgit.com/net3/hio): kqueue pasirengimo laukimas, kurį suteikia `watch` funkcija.
- [libc](https://crates.io/crates/libc): Darwin valdymo lizdai, ioctl ir maršrutų žinutės.

## Daržliškumo vertinimo detalės

${ ./bench/detail.md }
