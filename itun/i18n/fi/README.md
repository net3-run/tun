# itun

[hio](https://atomgit.com/net3/hio):n pohjainen monialustainen IPv6-virtuaalikortin vaikutuskirjasto.

Piilota sovelluskoodilta Linux-, macOS- ja Windows-käyttöjärjestelmien ydinrajapintojen erot ja tarjoa ydiniin sidotut lähetys- ja vastaanottosyklit, ydiniukohtaiset pakkikerrat, ajonaikaiset osoite- ja reitityshallinnat sekä mahdollisuus käyttää yhtä virtuaalista verkkokorttia useiden virtuaaliverkkojen kantamiseen.

Verkon, tunnelin ja siirrotason protokollatoteutukset vaativat vain tämän craten; alustan backendiä ei tarvitse valita suoraan.

## Suorituskykytestit

${ ./bench.md }

## Moduulirakenne

- [itun_trait](https://crates.io/crates/itun_trait): IPv6-laitteen ohjaus, dynaamiset osoite- ja reititysmuutokset, `TunQueue` ja `Vnet` asynkroniset sopimukset.
- [itun_pkt](https://crates.io/crates/itun_pkt): nollattu yksiydin `PktPool` (oletuksena 128 tavun otsikonvaraus ja 32 tavun perävaraus), IPv6-jäsennys ja -suodatus, RFC 1071 -tarkistussumma sekä GRO/GSO-moottori.
- [itun_linux](https://crates.io/crates/itun_linux): `IFF_MULTI_QUEUE` yksittäinen jono per ydin, `IFF_VNET_HDR` TCP/UDP GSO/GRO-kehyyksiä, `AF_NETLINK`-ohjaus ja `IFA_F_NODAD`.
- [itun_mac](https://crates.io/crates/itun_mac): `utun` yhdessä `recvmsg_x` / `sendmsg_x` erikokoisten vektoroitujen lähetys- ja vastaanotto-operaatioiden kanssa sekä BSD `ioctl` / `PF_ROUTE`.
- [itun_win](https://crates.io/crates/itun_win): Wintun jaettu muistirenkaali IOCP-tapahtumakuittaukseen, IP Helper -konfiguraatio `DadTransmits = 0`.
- [itun_mock](https://crates.io/crates/itun_mock): etuoikeudetollinen deterministinen kaksisuuntainen simuloitu kortti.
- [itun_mux](https://crates.io/crates/itun_mux): edustan päällekkäisyyden tarkistus, minimaalinen ohjausmuutos ja yksiydin virtauksen välimuistitusjakelija (käytössä oletuksena `mux`-ominaisuudella).
- [elev](https://crates.io/crates/elev) / [hotup](https://crates.io/crates/hotup): monialustainen etuoikeuksien nosto ja järjestelmäpalvelu, dynaamisten kirjastojen ja suoritettavien ohjelmien kuumapäivityksen valvonta sekä vanhojen versioiden asynkroninen siivoaminen (käytössä `hot`-ominaisuudella).

Alustan backendi valitaan käännösaikaisilla aliaseilla `PlatCtl`, `PlatQueue`, `open_plat`; paketin ja ohjauksen poluilla ei ole `dyn`-jakelua.

## Suhde hio:hin

Ajonaikainen runtime, kanavat ja signaalinkäsittely on yhdistetty [hio](https://atomgit.com/net3/hio):hin, lohkuallokointi [hio_buf](https://crates.io/crates/hio_buf):hin.

Tämä crate käyttää hion `chan`- ja `signal`-ominaisuuksia:

- `CtlHandle` käyttää `hio::chan`:n lukotonta MPMC-kanavaa ja kertaluontoista vastausyksikköä, joka vie ohjauskomennon mielivaltaisesta ydinstä laiteydinlle.
- `stop::ctrl_c` käyttää `hio::signal`:n kertaluontoista pysäytysvalvontaa, joka jakaa saman lukan prosessin signaali-alustan kanssa.

Jokainen alustan backendi käyttää `watch`-ominaisuutta ja `hio::watch::wait_raw_fd`-funktioa odottaakseen TUN-tarkasteluvirran, ohjausliittymän tai Wintun-tapahtuman valmiutta, ei tyhjän pyöritystä.

Liiketoimintakoodi riippuu vain `itun`:sta; hion alustakuskia ei tarvitse valita tai konfiguroida suoraan.

## Suoritustavat

`run_pinned` vastaanottaa `&TunCfg` ja suljetun lauseen, joka luo virtuaaliverkon indeksillä; `serve_local` vastaanottaa avatut jonot, ohjauspuolen, paketipoolin ja virtuaaliverkon.

### `serve_local`

Nykyinen kierto hallitsee yksinään jonon, vastaanotto ja lähetys tapahtuvat samassa kierroksessa vuorotellen, sopii yksiydin siirtoon, testaukseen tai tilanteisiin, joissa kutsuja hallitsee kierrot itse.

Ohjauskanava ajetaan samalla ydintä, joten sekä paikalliset että ydinten väliset ohjauskomenot herättävät ohjausydin, ei riipu aikataulutetusta pyörityksestä.

### `run_pinned`

Suoritus sitoo ydinten `queue_cnt` määrän mukaan. Jokaisen ydin virtuaaliverkon luo suljettu lause indeksiin; lause kutsutaan kahdesti: ennen laitteen avausta luetaan vain `Vnet::spec` hylätäkseen mahdoton geometria, sitten luodaan todellinen toimiva instanssi kyseiselle ydintä. Rakentajafunktio ei voi omata erikoistuvia resursseja, koska koeinstanssi hylättään välittömästi.

Jonojen ja ydinten määräsuhteet:

- Kun backendin palauttama jonojen määrä on yhtä suuri kuin ydinten määrä, jokainen ydin hallitsee yhtä jonoa ja ajaa laitetta suoraan.
- Kun backendi palauttaa vain yhden jonon (`utun`, Wintun), ydin 0 hallitsee laitetta ja hajottaa paketit muihin ydiniin virtauksen haun perusteella.
- Jos jonojen määrä ei ole ydinten määrää eikä 1 (0, tai enemmän kuin yksi mutta ei ydinten määrää), tulkitaan backendin tuen puuttumiseksi ja palautetaan virhe suoraan, eikä pakoteta jäljelle jääviä jonoja jaettavaksi usealle ydintä.

Hajotuksen reitityksen avain on yksisuuntainen viiden alikontrollin haun, saman yhteyden kaksi suuntaa osuu eri ydiniin, joten virtauksen tila on pidettävä suunta-erikseen.

Kun hajotuskanava on täynnä, käsitellään kortin pakketojana, ei estä ohjausydin. Ylälähetys vastaa enintään noin `64 - 64/(ydinten_määrä+1)` per erä, jätetään tilaa omalle ydinlähdeelle.

Suoraan kytketyn, hajotuksen omistajan ja työsuo ydinlähteiden lähdöt pyörivät rinnakkaista paketin vastaanoton/ylälähetyksen kanssa: `poll_tun_tx` voi pysyä `Pending`-tilassa pitkään ja silti vastaanottaa paketteja sekä reagoida pysäytykseen; sen on oltava peruutettavissa. Palautuksen `Ok(0)` jälkeen uudelleenpyöritys tapahtuu vasta seuraavan paketin vastaanoton, vastauksen tai ylälähetystapahtuman jälkeen.

### Geometrian tarkistus

Vastaanottopuskurin geometria määräytyy `TunCfg`:sta, `Vnet::spec` voi vaatia vain pienempää. Jos otsikkovaraus, perävaraus tai MTU ylittää asetetun arvon, `run_pinned` hylkää verkon ennen laitteen avausta, ei anna siinä luvattua kapeampaa lohkua.

`serve_local` ei saa `TunCfg`-olioa, tämä vertailu on kutsujan vastuulla.

### Pysäytys ja virheet

Mikä tahansa ydin lopettaessaan (virhe tai stop) levittää pysäytysilmoituksen muille ydiniin; suora ja hajotus toimivat samalla tavalla.

Kaikkien loputtua palautetaan pienimmän indeksin epäonnistuneen ydin virhe, ei aikaisempi; `Closed` toimii varautuksena, todellisen virheen olemassaollessa palautetaan todellinen virhe。

`run_pinned` ei omanaan ota pysäytysparameteriä, stop-lähde ei koskaan valmis, joten se voi päättyä vain virheellä. Puhtaan pysäytyksen tarvittaessa käytä `run_pinned_with_stop`-funktiota; lopussa jokainen ydin suorittaa normaalin `on_detach`-käsittelyn ja palauttaa `Ok(())`.

## Siisti pysäytys

`run_pinned_with_stop` vastaanottaa pysäytysvalmistajan. Valmistaja kutsutaan kerran per ydin, mutta jos **mikä tahansa** future valmis, runner levittää pysäytystapahtuman muille ydiniin; `Notify::notify_one` varastolupa riittää kattamaan ikkuna, jossa ei vielä olla pyöritetty, mutta `notify_waiters` menettää tapahtuman ilman odottajia.

`itun::stop::ctrl_c` valmis ensimmäisellä Ctrl+C:llä ja vastaa Unixilla myös `SIGTERM`:iin. Sen on varustettava hion runtimeen sisällä ensimmäisessä pyörityksessä; backendit ilman signaaliajattelua pitävät futuren pysyvänä, jotta laite jatkaa toimintaansa, ei tulkita puuttuvaa signaalijärjestelmää hiljaiseksi pysäytykseksi.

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
  // Valmistaja kutsutaan kerran per ydin; mikä tahansa future valmis pysäyttää kaikki ydinnet.
  run_pinned_with_stop(&cfg, Placement::default(), ctrl_c, |_core| Idle)
}
```

Ohjauspuoli on vain ydintä, joka hallitsee ohjauslisän. Se käsittelee komentoja kunnes muiden ydin `on_detach` päättyy; portin sulkemisen odotus on 5 sekunnin rajalla, joten jokainen ydin voi siivota osoitteet ja reititykset detach-käsittelyssä. Kutsun palautus riippuu kuitenkin ydin futureiden päättymisestä; verkko, joka ei itse palaudu, ei pakoteta peruutettavaksi.

`serve_local` vastaanottaa myöskin `stop`-futureen. Täydellinen paikallinen simulaation pysäytyskuvio on tiedostossa `examples/ctrl_c.rs`.

Kun renderointikiertoon vaaditaan pyöritystä ilman futureen odottamista, käytä [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c):n `CtrlC`-lukkua:

```rust
use hio_ctrl_c::CtrlC;

fn render_loop() {
  let sig = CtrlC::new();
  // Varusta Ctrl+C ja Unix SIGTERM hion runtimeen sisällä.
  if !sig.watch_shutdown() {
    // Nykyinen kierto ei ole hion runtimeen sisällä, signaali ei varustettu.
    return;
  }
  loop {
    // Renderoi yksi kehä; kehä koossa vain yksi atomiluku, ei luo futureen.
    if sig.hit() {
      break;
    }
  }
}
```

`itun::stop::ctrl_c` ja `hio_ctrl_c` jakavat saman signaali-alustan. Jos `watch` / `watch_shutdown` ei kutsuta, lukan hallinta ei asenna prosessin signaalinkäsittelijää eikä tuota globaaleja sivuvaikutuksia.

## Dynaaminen ohjaus

Jokainen sisäänkäynti antaa kopioitavan `CtlHandle` virtuaaliverkolla. Alavirran tehtävät voivat lisätä tai poistaa virtuaalisia IPv6-osoitteita ja reitityksiä laitteen toimiessa tai säätää MTUa.

Lisä lähettää ohjauskomennon ja odottaa ohjausydin soveltavan: koko polku on lukotonta, komento siirretään ei kopioitu, jono varataan vain laajennuksessa.

- Jo lopettuneelle suoritukselle luotu lisä palauttaa `Closed` välittömästi.
- Lisä, joka luodaan ilman, että runner hallitsee ohjauspalvelua, odottaa seuraavaa suoritusta, sillä silloin ohjausyden on olemassa ja käsittelee komentoja.
- Ohjauspalvelu sulkee nykyisen sukupolven lopussa ja avaa tyhjän uuden, joten kilpailutilanteessa myöhässä tuleva toimitus saa `Closed`:in, ei ikuisen vastauksen puutetta.

## Käyttökuvio

### Määritetty virtuaaliverkko ja dynaaminen ohjaus

Toteuta `Vnet` käsitelläksesi ydinlähtöisiä IPv6-paketteja, ja käytä `CtlSink`:iä ajonaikaiseen osoitteiden ja reititysten lisäämiseen/poistoon tai MTU:n säätöön:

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
    // Kirjoita alkuperäinen virtuaalinen IPv6-osoite kiinnitäessä.
    ctl.add_addr(self.init_addr).await
  }

  async fn on_tun_rx(&mut self, batch: &mut PktBatch, ctl: &C) -> TunResult<()> {
    while let Some(mut pkt) = batch.pop() {
      // Lisää kassitunniste perävaraukseen paikan päällä, ei tarvitse siirtää kuormaa.
      if let Some(tail) = pkt.spare_tail_mut(TAG.len()) {
        tail.copy_from_slice(&TAG);
        pkt.push_tail(TAG.len());
      }
      self.pending_li.push(pkt);
    }
    // Ensimmäisessä paketissa lisää osoitteet, reititykset ja säädä MTU kerralla; myöhemmät erät eivät toista järjestelmäkutsuja.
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

Täydellinen suoritettava kuvio on tiedostossa `examples/echo_mock.rs`.

### Paikallinen suoritus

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

`MockTunPair` on moduulissa `itun::mock`, eikä sitä luoda uudelleen craten juuressa; `CtlServer`, `serve_local` ja `run_pinned_with_stop` tuodaan suoraan `itun`:n juuresta.

### Useiden virtuaaliverkkojen jakelija yhdellä kortilla

Oletuksena käytössä oleva `mux`-moduuli käyttää `ClaimTable`iä edustan päällekkäisyyden tarkistukseen ja minimaalien ohjausmuutosten lähettämiseen, ja `MuxRouter`:ta virtauksen välimuistituksen perusteella jaettavaksi vastaaviin virtuaaliverkkoihin:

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
  // Kolmas parametri on laitteen oma MTU: viimeisen MTU:n ilmoittaneen verkon poistuessa sillä palautetaan alkutila.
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

Täydellinen kuvio on tiedostossa `examples/mux_demo.rs`.

## Liittymä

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

Aja yhdellä jonolla ja virtuaaliverkolla nykyisellä ydintä. Tarkista ensin, että `Vnet::spec` mahtuu pooklohkoon, kiinnitä verkko, vuorottele vastaanottoa ja lähetystä, suorita `on_detach` pysäytyksen tai virheen jälkeen. Kiertovirhe raportoidaan ensin, muuten irrotusvirhe.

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

Suoritus sitoo ydinten `queue_cnt` määrän mukaan, yksi virtuaaliverkko per ydin. `Placement` valitsee CPU:n, oletuksena suosii fyysisiä suorituskykyydiniä. Ilman pysäytyslähteitä palautus tapahtuu vain laitteen virheessä tai hajotustyöydin lopussa.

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

Sama kuin `run_pinned`, mutta jokainen ydin saa pysäytysfutureen; mikä tahansa valmis levittää pysäytyksen ja palauttaa `Ok(())`. Ydinten määrä, topologia ja geometria tarkistetaan ennen laitteen avausta.

### `CtlServer::new`

Kapseloi avattu synkroninen laitteen ohjauslisä. Jokaisella laiteydintä on vain yksi palveluinstanssi.

### `CtlServer::handle`

Luo `CtlHandle` nykyinen ohjaussukupolviin. Suorituksen lopussa lisä palauttaa `Closed` komennon lähettämiseen; ennen suoritusta luotu lisä odottaa seuraavaa suoritusta.

### `CtlServer::ctl`

Laina palvelun hallitsemaa synkronista laitteen lisä, käytettävissä ennen suoritusta konfigurointiin tai jälkeen luetteluun.

### `CtlHandle`

Toteuta `CtlSink`, `'static + Send + Sync + Clone`. `submit` lähettää `CtlCmd` lukottomaan jonoon ja valmis kun ohjausyden soveltaa; osoitteiden, reititysten ja MTU:n lyhenteet tarjoaa `CtlSink`.

### `stop::ctrl_c`

Odottaa ensimmäistä Ctrl+C:a, Unixilla myös `SIGTERM`iä. Käytetään `run_pinned_with_stop`:n valmistajana tai `serve_local`:n stop futureena. Ilman signaali-alustaa pysyvänä.

### `open_plat`

Avaa laite kohdealustan mukaan ja palauta `(PlatCtl, Vec<PlatQueue>)`. Linux nostaa liitäntymän; macOS avaa ensin jonot ja luo ohjauspuolen nimen perusteella; Windows avaa tai luo Wintun-muuntimen ja istunnon.

### `PlatCtl` / `PlatQueue`

Käännösaikaisena valitut alustan ohjauslisä ja jono-tyypit: Linux `LinuxTunCtl` / `LinuxTunQueue`, macOS `MacTunCtl` / `MacTunQueue`, Windows `WinTunCtl` / `WinTunQueue`. Ne toteuttavat erikseen `TunCtl` ja `TunQueue<Batch = PktBatch>`.

### `Error`

Vaikutuskerrosvirheet: `Tun(TunError)` siirtää sopimusvirheet, `Io(std::io::Error)` siirtää runtime- tai laitteen järjestelmävirheet.

### `Result`

`Result<T>` on alias `std::result::Result<T, Error>`, jota `serve_local`, `run_pinned` ja `run_pinned_with_stop` käyttävät.

## Valinnaiset ominaisuudet

- `mux` (oletus): uudelleenvie `itun_mux` nimellä `itun::mux` ja käyttää yhtä verkkokorttia useiden virtuaaliverkkojen kantamiseen.
- `mock`: luo uudelleen `itun_mock`:n nimellä `itun::mock`, tarjoaa etuoikeudetollisen testilaitteen. `MockTunPair` voidaan tuoda vain täältä.
- `hot`: luo `elev`:n sellaisenaan; luo `hotup`:n nimellä `itun::hot` ja `hotup::abi`:n nimellä `itun::abi`, etuoikeuksien nostoon, järjestelmäpalveluun, dynaamisten kirjastojen ja suoritettavien ohjelmien kuumapäivitykseen.
- `full`: ottaa käyttöön `mux`-, `hot`- ja `mock`-ominaisuudet samanaikaisesti.

## Suorituskykytestien yksityiskohdat

${ ./bench/detail.md }
