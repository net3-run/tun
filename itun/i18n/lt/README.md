# itun

Prie [hio](https://atomgit.com/net3/hio) pagrįsta tarpplatforminė IPv6 virtualaus tinklo adapterio fasado biblioteka.

Slepia Linux, macOS ir Windows branduolio sąsajos skirtumus nuo verslo kodų, suteikia branduoliui priskirtą siuntimo ir priėmimo ciklą, vieno branduolio paketų poolą, vykdymo metu adresų ir maršrutų valdymą bei galimybę vienam virtualiam tinklo adapteriui aptarnauti kelis virtualius tinklus.

Tinklo, tunelio ir perdavimo protokolų implementacijoms tereikia priklausyti nuo šio crate, nereikia tiesiogiai rinktis platformos backend'ą.

## Darbingumo vertinimas

${ ./bench.md }

## Modulių struktūra

- [itun_trait](https://crates.io/crates/itun_trait): IPv6 įrenginio valdymas, dinamiški adresų/maršrutų pakeitimai, `TunQueue` ir `Vnet` asinchroninės sutartys.
- [itun_pkt](https://crates.io/crates/itun_pkt): nulio inicializavimo vieno branduolio `PktPool` (numatytoji 128 baitų antraštinė ir 32 baitų uodegos rezervo), IPv6 parskaitymo filtravimas, RFC 1071 kontrolinė suma ir GRO/GSO variklis.
- [itun_linux](https://crates.io/crates/itun_linux): `IFF_MULTI_QUEUE` nepriklausomos eilutės kiekvienam branduoliui, `IFF_VNET_HDR` TCP/UDP GSO/GRO atlikimas, `AF_NETLINK` valdymas ir `IFA_F_NODAD`.
- [itun_mac](https://crates.io/crates/itun_mac): `utun` su `recvmsg_x` / `sendmsg_x` masinio vektorinio siuntimo ir priėmimo bei BSD `ioctl` / `PF_ROUTE`.
- [itun_win](https://crates.io/crates/itun_win): Wintun bendro atminties žiedo prisijungimas prie IOCP laukiančių paketų, IP Helper sukonfigūruotas `DadTransmits = 0`.
- [itun_mock](https://crates.io/crates/itun_mock): be privilegijų deterministinis dvikryptis imitacinis tinklo adapteris.
- [itun_mux](https://crates.io/crates/itun_mux): prefiksų persidengimo patikrinimo lentelė, minimalūs valdymo inkrementsai ir vieno branduolio srautų kešas su skirstytuvu (numatyta, įjungta kartu su `mux` savybe).
- [elev](https://crates.io/crates/elev) / [hotup](https://crates.io/crates/hotup): tarpplatforminis privilegijų keitimas ir sistemos paslaugos, dinaminių bibliotekų ir vykdomųjų failų karščio atnaujinimo priežiūra bei senų versijų asinchroninis išvalymas (įjungta kartu su `hot` savybe).

Platformos backend'ą renkasi kompiliavimo laikas per aliasius `PlatCtl`, `PlatQueue`, `open_plat`; paketų takas ir valdymo takas neturi `dyn` platinimo.

## Santykis su hio

Vykdymo laikas, kanalai ir signalų apdorojimas sujungti į [hio](https://atomgit.com/net3/hio), paketų bloko priskyrimas sujungtas į [hio_buf](https://crates.io/crates/hio_buf).

Šis crate įjunkina hio `chan` ir `signal` savybes:

- `CtlHandle` naudoja `hio::chan` be užrakto MPMC kanalą ir vienkartinį atsakymo vienetą, kad išsiųstų valdymo komandas iš bet kurio branduolio į įrenginio branduolį.
- `stop::ctrl_c` naudoja `hio::signal` vienkartinį sustojimo stebėjimą, dalijasi tuo pačiu lanku su proceso signalų backend'u.

Kiekviena platformos backend'as įjunkina `watch` savybę ir naudoja `hio::watch::wait_raw_fd`, kad palauktų, kol TUN deskriptorius, valdymo soketas arba Wintun įvykis bus paruošti, be tuščio buksavimo.

Verslo kodas priklauso tik nuo `itun`, nereikia tiesiogiai rinktis ar konfigūruoti hio platformos driverio.

## Paleidimo būdai

`run_pinned` priima `&TunCfg` ir uždarymą, kuris „kuria virtualų tinklą pagal indeksą"; `serve_local` priima jau atidarytą eilę, valdymo pusę, paketų poolą ir vieną virtualų tinklą.

### `serve_local`

Dabartinė gija exclusyviai valdo vieną eilę, siuntimas ir priėmimas krypta tame pačiame rate – tinka vieno branduolio perkėlimui, testavimui arba scenarijams, kai kvietimas pats valdo gijas.

Vadymo kanalas veikia konkuruojantiai tame pačiame branduolyje, todėl vietinės ar tarpbranduoliai pateikto valdymo komandos pabunda valdymo branduolį, nepriklauso nuo laiko ciklinio tikrinimo.

### `run_pinned`

Veikimas pagal `queue_cnt` priskiriant branduolius. Kiekvieno branduolio virtualus tinklas kuriamas uždaro pagal indeksą; uždarymas šaukiamas du kartus: prieš atidarant įrenginį skaitoma tik `Vnet::spec`, kad atmesti netinkamą geometriją, tada tame branduolyje sukuriama tikroji veikianti instancija. Konstruktoriaus negalima užimti exclusyvių išteklių, nes tyrimo instancija bus nedelsiant atmesta.

Eilių skaičiaus ir branduolių skaičiaus atitikmenybė:

- Kai backend'as grąžina eilių skaičių, lygį branduolių skaičiui, kiekvienas branduolys exclusyviai valdo po eilę ir tiesiogiai veikia įrenginį.
- Kai backend'as atskleidžia tik vieną eilę (`utun`, Wintun), 0 numerio branduolys laiko įrenginį ir pagal srauto hasą paskirsto paketus į likusius branduolius.
- Kai eilių skaičius nei branduolių skaičius, nei 1 (0, arba daugiau nei viena, bet nelygi branduolių skaičiui), laikoma, kad backend'as nepalaiko – tiesiog grąžinama klaida, o ne likusios eilės skaitinamos keliems branduoliams.

Paskirstymo maršruto raktas yra vienkryptis pentos hasas – tos pačios ryšio dvi kryptys pakliūsta į skirtingus branduolius, todėl kiekvieno srauto būsena turi būti atskira pagal kryptį.

Kai paskirstymo grandinės kanalas pilnas, paketas metamas kaip tinklo adapterio nuostolis – valdymo branduolys neblokuojamas. Išeigos atsakymas kiekvienoje partijoje užima daugiausiai apie `64 - 64/(branduolių skaičius+1)`, palikant vietą šio branduolio išėjimui.

Tiesioginio prisijungimo, paskirstymo savininko ir darbo branduolių išėjimai konkuruojantiai apdoroja kartu su paketo priėmimu / žemyn taku: `poll_tun_tx` ilgai `Pending` metu vis galima priimti paketus ir reaguoti į sustojimą; jis turi būti atšaukiamas. Grąžius `Ok(0)`, reikia palaukti kito paketo priėmimo, atsakymo ar žemyn įvykio, kad vėl pradėtų apdorojimą.

### Geometrijos patikrinimas

Paketo buferio geometriją nustato `TunCfg`, `Vnet::spec` gali prašyti tik mažiau. Kai antraštinė rezervo, uodegos rezervo ar MTU vertės viršija konfigūracijos vertes, `run_pinned` atmėša tinklą dar prieš atidarant įrenginį – nebeduoda jam mažesnio bloko nei pažadėta.

`serve_local` negauna `TunCfg`, šį palyginimą atlieka kvietimas.

### Sustojimas ir klaidos

Bet kurio branduolio pabaiga (klaida ar stop) platina sustojimą likusiems branduoliams – tiesioginio ir paskirstymo elgsena identiška.

Visai pasibaigus grąžinama mažiausiu indeksu ženkluoto nesėkmingo branduolio klaida, o ne ankstybiausia laikiniu požiūriu; `Closed` tarnauja tik kaip atsarga – esant realiai klaidai grąžinama realioji klaida.

`run_pinned` pats neturi sustojimo parametro – stop šaltinis niekada nepasibaigia, todėl baigiasi tik klaida. Reikiant tvarkaus sustojimo naudokite `run_pinned_with_stop`, pasibaigus kiekvienas branduolys eina per normalų `on_detach` ir grąžina `Ok(())`.

## Tinkamai sustojimas

`run_pinned_with_stop` priima sustojimo fabriką. Fabrikas šaukiamas kartą per branduolį, bet kai **bet kuris** future pasibaigia, runner išplatina sustojimo įvykį likusiems branduoliams; `Notify::notify_one` saugomas leidimas pakanka padengti „dar neapdorotą" langą, o `notify_waiters` neturint laukiančiųjų praranda įvykį.

`itun::stop::ctrl_c` pasibaigia pirmojo Ctrl+C metu, Unix'o aplinkoje vienu metu reaguoja į `SIGTERM`. Jis turi būti suaktyvintas pirmojo poll hio vykdymo laike; backend'as, negalintis suaktyvinti signalų, palieka future amžinai pakabinti – taip išlaikant įrenginį veikiančiu, o ne paverčiant trūkstamą signalų infrastruktūrą tylią sustojimą.

```rust
use hio::topo::Placement;
use itun::{run_pinned_with_stop, stop::ctrl_c};
use itun_pkt::PktBatch;
use itun_trait::{CtlSink, Result, TunBatch, TunCfg, Vnet};

struct Idle;

impl<C: CtlSink> Vnet<PktBatch, C> for Idle {
  async fn on_tun_rx(&mut self, batch: &mut PktBatch, _ctl: &C) -> Result<()> {
    batch.clear();
    Ok(())
  }

  async fn poll_tun_tx(&mut self, _batch: &mut PktBatch, _ctl: &C) -> Result<usize> {
    Ok(0)
  }
}

fn main() -> Result<(), itun::Error> {
  let cfg = TunCfg::new().with_queue_cnt(2);
  // Fabrikas šaukiamas kartą per branduolį; kai bet kuris future pasibaigia, sustabdomi visi branduoliai.
  run_pinned_with_stop(&cfg, Placement::default(), ctrl_c, |_core| Idle)
}
```

Vadymo pusė egzistuoja tik branduolyje, laikančiame valdymo rankenėlę. Šis branduolys tęsia komandų apdorojimą, kol likusių branduolių `on_detach` pasibaigs; laukimas porto uždarimo turi 5 sekundžių limitą, todėl kiekvienas branduolys gali išvalyti adresus ir maršrutus detache. Bet kvietimo grąžinimas vis tiek priklauso nuo to, ar kiekvieno branduolio future pasibaigė – tinklas pats niekada grąžinant, nebus prastumtas.

`serve_local` taip pat priima `stop` future. Pilnas vietinio imitacinio sustojimo pavyzdys – `examples/ctrl_c.rs`.

Kai reikalingas apdorojimas vaizdavimo cikle be future laukimo, naudokite [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c) `CtrlC` lanką:

```rust
use hio_ctrl_c::CtrlC;

fn render_loop() {
  let sig = CtrlC::new();
  // hio vykdymo laike suaktyvinti Ctrl+C ir Unix SIGTERM.
  if !sig.watch_shutdown() {
    // Dabartinė gija nėra hio vykdymo laike, signalas nesuaktyvintas.
    return;
  }
  loop {
    // Pavaizduoti kadrą; kiekvienne kadrą atlikti tik vieną atomarinį skaitymą, nesukurti future.
    if sig.hit() {
      break;
    }
  }
}
```

`itun::stop::ctrl_c` ir `hio_ctrl_c` dalijasi tuo pačiu signalų backend'u. Tik kol nesukraunamas `watch` / `watch_shutdown`, lanko turėjimas pats nerenka proceso apdailojo ir nesukelia globalių šalutinių efektų.

## Dinaminis valdymas

Kiekviena įėjimo taško vieta perduoda klonuojamą `CtlHandle` virtualiam tinklui. Žemyniniai uždaviniai gali įrenginio veikimo metu papildyti ar pašalinti virtualius IPv6 adresus ir maršrutus, arba reguliuoti MTU.

Rankenėlė pateikia komandą ir laukia, kol valdymo branduolys ją pritaikys: viso laikotarpio be užrakto, pati komanda perkeliamas, o ne kopijuojamas, eilė skiriama tik išplečiant.

- Rankenėlė, sukurta jau baigtam vykdymui, nedelsiant grąžina `Closed`.
- Rankenėlė, sukurta, kai dar joks runner neturi valdymo paslaugos, laukia kito veikimo, nes tada egzistuoja valdymo branduolys ir apdoroja komandas.
- Vadymo paslauga veikimo pabaigoje uždaro dabartinę kartą ir atidaro tuščią naują kartą, todėl lenktynėse vėluojanti pateikimas gaus `Closed`, o ne amžiną tyliąją.

## Naudojimo demonstracija

### Pasirinktinis virtualus tinklas ir dinaminis valdymas

Implementuokite `Vnet`, norint apdoroti branduolio IPv6 duomenų paketus, ir per `CtlSink` vykdykite adresų ir maršrutų papildymą ar šalinimą, arba MTU reguliavimą vykdymo metu:

```rust
use itun_pkt::{PktBatch, PktBuf};
use itun_trait::{
  CtlSink, Ipv6Cidr, Ipv6Route, Result as TunResult, TunBatch, TunPkt, Vnet,
};

const TAG: [u8; 4] = *b"ITUN";

struct EchoVnet {
  init_addr: Ipv6Cidr,
  dyn_addr: Ipv6Cidr,
  dyn_route: Ipv6Route,
  pending_li: Vec<PktBuf>,
  did_dyn: bool,
}

impl<C: CtlSink> Vnet<PktBatch, C> for EchoVnet {
  async fn on_attach(&mut self, ctl: &C) -> TunResult<()> {
    // Pridedant įrašyti pradinį virtualų IPv6 adresą.
    ctl.add_addr(self.init_addr).await
  }

  async fn on_tun_rx(&mut self, batch: &mut PktBatch, ctl: &C) -> TunResult<()> {
    while let Some(mut pkt) = batch.pop() {
      // Rezervuotoje uodegoje vietoje pridėti kapsuvinimo žymą, neperkeliant duomenų apkrovos.
      if let Some(tail) = pkt.spare_tail_mut(TAG.len()) {
        tail.copy_from_slice(&TAG);
        pkt.push_tail(TAG.len());
      }
      self.pending_li.push(pkt);
    }
    // Pirmame pakete vienu metu pridėti adresą, maršrutą ir reguliuoti MTU – vėlesnėse partijose nekartoti sistemos kvietimo.
    if self.did_dyn {
      return Ok(());
    }
    self.did_dyn = true;
    ctl.add_addr(self.dyn_addr).await?;
    ctl.add_route(self.dyn_route).await?;
    ctl.set_mtu(1400).await
  }

  async fn poll_tun_tx(&mut self, batch: &mut PktBatch, _ctl: &C) -> TunResult<usize> {
    let cnt = self.pending_li.len();
    for pkt in self.pending_li.drain(..) {
      batch.push(pkt);
    }
    Ok(cnt)
  }
}
```

Pilnas vykdomas pavyzdys – `examples/echo_mock.rs`.

### Vietinis paleidimas

```rust
use hio::Runtime;
use itun::{CtlServer, mock::MockTunPair, serve_local, stop::ctrl_c};
use itun_pkt::{PktBatch, PktPool};
use itun_trait::{
  CtlSink, Result as TunResult, TunBatch, TunCfg, TunError, Vnet,
};

struct Idle;

impl<C: CtlSink> Vnet<PktBatch, C> for Idle {
  async fn on_tun_rx(&mut self, batch: &mut PktBatch, _ctl: &C) -> TunResult<()> {
    batch.clear();
    Ok(())
  }

  async fn poll_tun_tx(&mut self, _batch: &mut PktBatch, _ctl: &C) -> TunResult<usize> {
    Ok(0)
  }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
  let cfg = TunCfg::new().with_queue_cnt(1);
  let pair = MockTunPair::new(&cfg)?;
  let mut queue = pair
    .side_a
    .queue_li
    .into_iter()
    .next()
    .ok_or(TunError::NotFound)?;
  let mut server = CtlServer::new(pair.side_a.ctl);
  let mut vnet = Idle;
  Runtime::new()?.block_on(serve_local(
    &mut queue,
    &mut server,
    PktPool::new(),
    &mut vnet,
    ctrl_c(),
  ))?;
  Ok(())
}
```

`MockTunPair` yra `itun::mock`, crate šaknys neeksportuoja; `CtlServer`, `serve_local`, `run_pinned_with_stop` tiesiogiai importuojami iš `itun` šaknies.

### Daugelio virtualių tinklų vieno tinklo adapterio bendravlavimas

Numatytai įjungtas `mux` modulis naudoja `ClaimTable`, patikrina prefiksų persidengimą ir platina minimalius valdymo inkrementus, per `MuxRouter` pagal srautų kešą paskirsto į atitinkamą virtualų tinklą:

```rust
use itun::{
  mock::MockTunPair,
  mux::{ClaimTable, MuxClaim, MuxRouter},
};
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, Ipv6Route, NetId, TunBatch, TunCfg, TunCtl, TunError, TunPkt};

fn demo(raw_li: &[Vec<u8>]) -> Result<(), Box<dyn std::error::Error>> {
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

  let cfg = TunCfg::new();
  let mut table = ClaimTable::new();
  let mut pair = MockTunPair::new(&cfg)?;
  let delta_a = table.upsert(NetId(1), claim_a.clone())?;
  // Trečiasis parametras yra pats įrenginio MTU: paskutinis tinklas, deklaravęs MTU, jais atstaugo išeidamas.
  table.sync_ctl(&mut pair.side_a.ctl, &delta_a, cfg.mtu)?;
  let delta_b = table.upsert(NetId(2), claim_b.clone())?;
  table.sync_ctl(&mut pair.side_a.ctl, &delta_b, cfg.mtu)?;

  let mut router = MuxRouter::new();
  router.upsert(NetId(1), &claim_a);
  router.upsert(NetId(2), &claim_b);

  let mut rx = PktBatch::new(PktPool::new());
  for raw in raw_li {
    let mut pkt = rx.alloc_one(DEF_HEADROOM, DEF_TAILROOM, raw.len())?;
    if !pkt.put_payload(raw) {
      return Err(TunError::NoSpace.into());
    }
    rx.push(pkt);
  }
  router.dispatch_rx(&mut rx, &mut |net, pkt| {
    println!("routed to {:?}, len={}", net, pkt.payload().len());
  });
  Ok(())
}
```

Pilnas pavyzdys – `examples/mux_demo.rs`.

## Sąsajos

### `serve_local`

```rust
pub async fn serve_local<Q, C, V>(
  queue: &mut Q,
  server: &mut CtlServer<C>,
  pool: PktPool,
  vnet: &mut V,
  stop: impl Future<Output = ()>,
) -> itun::Result<()>
```

Veikia dabartiniame branduolyje su viena eile ir vienu virtualiu tinklu. Pirmiausia patikrina, ar `Vnet::spec` galima laikyti poolo bloke, tada prijungia tinklą, krypta siuntimą ir priėmimą, sustojus ar paklydus vykdo `on_detach`. Ciko klaida pranešama pirmiausia, kitaip – atjungimo klaida.

### `run_pinned`

```rust
pub fn run_pinned<V, F>(
  cfg: &TunCfg,
  place: hio::topo::Placement,
  mk_vnet: F,
) -> itun::Result<()>
where
  F: Fn(usize) -> V + Sync,
  V: Vnet<PktBatch, CtlHandle>;
```

Veikia pagal `queue_cnt` priskiriant branduolius – vieną virtualų tinklą per branduolį. `Placement` renka CPU, numatyta – fiziniai našumo branduoliai. Neturint sustojimo šaltinio grąžinama tik esant įrenginio klaidai ar paskirstymo darbo branduolio pabaigoje.

### `run_pinned_with_stop`

```rust
pub fn run_pinned_with_stop<V, F, S, St>(
  cfg: &TunCfg,
  place: hio::topo::Placement,
  stop: S,
  mk_vnet: F,
) -> itun::Result<()>
where
  F: Fn(usize) -> V + Sync,
  V: Vnet<PktBatch, CtlHandle>,
  S: Fn() -> St + Send + Sync,
  St: Future<Output = ()> + Send;
```

Toks pats kaip `run_pinned`, bet kiekvienas branduolys gauna vieną sustojimo future; bet kurio pasibaigus platina sustojimą ir baigia su `Ok(())`. Branduolių skaičius, topologija ir geometrija patikrinami prieš atidarant įrenginį.

### `CtlServer::new`

Apveria jau atidarytą sinchroninį įrenginio valdymo rankenėlę. Kiekviename įrenginio branduolyje turi būti tik viena paslaugos instancija.

### `CtlServer::handle`

Sukuria `CtlHandle`, nukreiptą į dabartinę valdymo kartą. Po veikimo pabaigos šios rankenėlės pateikta komanda grąžina `Closed`; prieš veikimą sukurtos rankenėlės laukia kito veikimo.

### `CtlServer::ctl`

Pasiima paslaugos laikomą sinchroninį įrenginio rankenėlę – naudojama konfigūracijai prieš veikimą ar skaitymui po veikimo.

### `CtlHandle`

Implementuoja `CtlSink`, `'static + Send + Sync + Clone`. `submit` įdeda `CtlCmd` į be užrakto eilę ir pasibaigia po to, kai valdymo branduolys ją pritaikė; adresų, maršrutų ir MTU trumpiniai metodai teikiami per `CtlSink`.

### `stop::ctrl_c`

Laukia pirmojo Ctrl+C, Unix'o aplinkoje vienu metu laukia `SIGTERM`. Naudojamas kaip `run_pinned_with_stop` fabrikas arba `serve_local` stop future. Neturint signalų backend'o amžinai pakabinamas.

### `open_plat`

Atidaro įrenginį pagal tikslinę platformą ir grąžina `(PlatCtl, Vec<PlatQueue>)`. Linux pakelia sąsają; macOS pirmiausia atidaro eilę, tada pagal pavadinimą sukuria valdymo pusę; Windows atidaro ar sukuria Wintun adapterį ir sesiją.

### `PlatCtl` / `PlatQueue`

Kompiliavimo laiku renkama platformos valdymo rankenėlės ir eilės tipas: Linux – `LinuxTunCtl` / `LinuxTunQueue`, macOS – `MacTunCtl` / `MacTunQueue`, Windows – `WinTunCtl` / `WinTunQueue`. Atitinkamai implementuoja `TunCtl` ir `TunQueue<Batch = PktBatch>`.

### `Error`

Fasado sluoksio klaidos: `Tun(TunError)` – sutarties perdavimo klaida, `Io(std::io::Error)` – vykdymo laiko ar įrenginio OS klaida.

### `Result`

`Result<T>` yra `std::result::Result<T, Error>` aliasas – `serve_local`, `run_pinned` ir `run_pinned_with_stop` jį naudoja.

## Pasirenkamos savybės

- `mux` (numatyta): eksportuoja `itun_mux` kaip `itun::mux` – vienu tinklo adapteriu aptarnauja kelis virtualius tinklus.
- `mock`: eksportuoja `itun_mock` kaip `itun::mock`, suteikia be privilegijų testavimo įrenginį. `MockTunPair` galima importuoti tik iš čia.
- `hot`: eksportuoja `elev` be pakeitimų; eksportuoja `hotup` kaip `itun::hot`, `hotup::abi` kaip `itun::abi` – skirta privilegijų keitimui, sistemos paslaugoms, dinaminių bibliotekų ir vykdomųjų failų karštam atnaujinimui.
- `full`: vienu metu įjunkina `mux`, `hot` ir `mock`.

## Darbingumo vertinimo detalės

${ ./bench/detail.md }
