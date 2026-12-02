# itun_linux

TUN-backend for Linux med native fleirkøar og avlastingsakselerasjon.

Med `IFF_MULTI_QUEUE` får kvar kjerne ein eigen kødeskriptor, med `IFF_VNET_HDR` kan virtio-avlastingshovudet lesast og skrivast direkte i det reserverte området i pakkehovudet, og IPv6-adresser og ruter blir handsama direkte med `AF_NETLINK`.

Passar for overlay-nettverk eller vidaresendingsprogram på Linux som har éi eksklusiv kø per kjerne og treng GSO/GRO-avlasting og låg kostnad for systemkall.

## Ytelsesmåling

${ ./bench.md }

## Kjernefunksjonar

### Einingar og køar

`LinuxTun::open` opprettar eit TUN-grensesnitt og returnerer eit kontrollhandtak og så mange opna køar som konfigurert. Den fyrste køen opprettar grensesnittet og får namn tildelt av kjernen; dei andre køane blir knytte til same grensesnitt. Øvste grense er 256 køar.

Når `vnet_hdr` er aktivert, les og skriv kvar kø eit 10 byte langt `virtio_net_hdr` i det reserverte området i pakkehovudet. Hovudreserven må vere minst 10 byte.

Når eininga blir opna, blir avlastingskapasitetane forhandla fram:

- Ber om `TUN_F_CSUM`, `TUN_F_TSO6` og `TUN_F_USO6`.
- Dersom eldre kjernar avviser `TUN_F_USO6`, fell eininga tilbake til berre TCP-avlasting og kan framleis opnast normalt. `LinuxTunCtl::udp_gso` melder om UDP-segmenteringsavlasting er tilgjengeleg.
- Når `vnet_hdr` er slått av, blir avlastingsmaska på eininganivå nullstilt, slik at eit vedvarande grensesnitt ikkje arvar konfigurasjonen frå førre prosess.

Ved opning blir `RTM_NEWLINK` + `IFLA_GSO_MAX_SIZE` brukt til å setje aggregeringsgrensa for eininga til “pool-blokk − hovudreserve − halereserve”, slik at det finst ein blokk som kan ta imot ei aggregerert lesing nær 64 KiB. Dersom eldre kjernar ikkje godtek attributtet, blir det hoppa over. Ein går da berre glipp av éi aggregering svært nær grensa, og opninga blir ikkje påverka.

### Mottak av pakkar

Kødeskriptorane blir opna med `O_NONBLOCK`. Kvart mottak prøver éi ikkje-blokkerande lesing. Ei tom kø gjev deskriptoren til `wait_raw_fd` i `hio` og les når han er klar, utan aktiv polling.

Med `vnet_hdr` aktivert blir `readv` brukt i to steg: Det fyrste les direkte inn i det reserverte området i pakkehovudet, og det andre er kopla til ein 64 KiB stor overflytsbuffer som kan brukast om att. Ein GSO-superpakke som går ut over den fyrste iovec-en, blir berre kopiert éin gong til ein pool-blokk som er stor nok, og deretter levert som vanleg.

Etter at ein pakke er motteke:

- Dekod virtio-hovudet og fjern 10 byte med innramming. Innramming som ikkje kan tolkast, blir forkasta direkte.
- Pakkar med GSO-deskriptor blir delte i vanlege segment etter køgeometrien. Dersom oppdelinga mislukkast, blir segmenta som alt er lagde til, rulla tilbake.
- Pakkar med `needs_csum` får sjekksummen fullført på staden, og merket blir fjerna.
- Filtrerer lenkjelokale pakkar og multicast-pakkar etter destinasjonsadresse, og reknar deretter ut flythash.

Ei kø som nettopp har motteke pakkar, prøver nokre ekstra gonger med det same før ho suspenderer og ventar, for å spare ein planleggingsrundtur per batch. Ei kø i tomgang suspenderer etter den fyrste tomme lesinga.

Viss det ikkje finst nokon `hio`-runtime, returnerer køa `NotSupported` utan panic.

### Sending av pakkar

Når `vnet_hdr` ikkje er aktivert, blir `wire_ready` fyrst brukt til å skrive om GSO-pakkar og pakkar med sjekksum som må fullførast, til vanlege pakkar som kan sendast direkte på nettet.

Når `vnet_hdr` er aktivert:

- Fyrst blir ugyldige deskriptorar som kjernen ville avvist, fjerna, slik at ikkje éin pakke får heile skriverunden til å mislukkast.
- Når ein batch inneheld minst to pakkar, blir pakkar i same flyt slåtte saman. Små segment blir samla til superpakkar som kjernen segmenterer i éin operasjon.
- UDP-samanslåing blir berre aktivert etter at `TUN_F_USO6` er forhandla fram.
- Kvar pakke blir skriven med `writev` og det faste scratch-hovudet på 10 byte, utan at originalpakken blir endra.

Ved `EAGAIN` under sending suspenderer sendaren og ventar på skriveklarheit. Ei kort skriving tyder at nokre byte alt er sende på nettet. Pakken blir da forkasta med feilen og ikkje prøvd på nytt.

### Kontrollplan

`LinuxTunCtl` bruker `AF_NETLINK` direkte til å legge til og fjerne IPv6-adresser og statiske ruter, utan å kalle `ip` eller `ifconfig`.

- Ved injisering av adresser blir `IFA_F_NODAD` aktivert, slik at forseinkinga frå deteksjon av duplikatadresser blir hoppa over.
- Øyeblikksbileta av adresser og ruter blir oppdaterte ved opning, når grensesnittet går opp eller ned, og ved prefikskonfliktar. Vanlege tillegg blir bokførte etter stadfesting frå kjernen. Etter at ei adresse er sletta, blir ruteøyeblikksbildet lest på nytt, fordi kjernen samstundes fjernar den føretrekte kjeldadressa til ruter som er festa.
- Ei adresse har berre eitt prefiks. Viss same adresse får eit anna prefiks, blir det gamle fyrst sletta og det nye lagt til. Slettinga fjernar den føretrekte kjeldadressa til ruter som er festa.
- Metrikk `0` blir normalisert til standardprioriteten `1024` i kjernen.
- Berre ruter som er registrerte i øyeblikksbildet, blir sletta. Ruter til same destinasjon som er oppretta av systemet eller andre prosessar, blir ikkje sletta ved eit mistak.
- Når avlasting blir slått av, blir maska for eininga nullstilt.

## Bruk

```rust
use itun_linux::{LinuxTun, LinuxTunQueue};
use itun_pkt::{PktBatch, PktPool};
use itun_trait::{TunCfg, TunCtl, TunQueue};

fn open(cfg: &TunCfg) -> Result<(itun_linux::LinuxTunCtl, Vec<LinuxTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = LinuxTun::open(cfg)?;
  // Adresser og ruter gjeld fyrst etter at grensesnittet er i up-tilstand.
  ctl.set_up(true)?;
  if !ctl.udp_gso() {
    // Dersom kjernen ikkje har forhandla fram UDP-segmenteringsavlasting, slår ikkje sendesida saman UDP-datagram.
  }
  Ok((ctl, queue_li))
}

async fn serve(queue: &mut LinuxTunQueue, batch: &mut PktBatch) -> itun_trait::Result<()> {
  // Kvar kø bør bindast til sin eigen kjerne; her viser vi berre mottakskallet for éi kø.
  queue.recv_batch(batch).await?;
  Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
  let cfg = TunCfg::new().with_queue_cnt(4).with_vnet_hdr(true);
  let (_ctl, mut queue_li) = open(&cfg)?;
  let mut batch = PktBatch::new(PktPool::new());
  let _queue = queue_li.first_mut();
  let _ = &mut batch;
  Ok(())
}
```

Legg til og fjern adresser og ruter med kontrollplanet:

```rust
use itun_trait::{Ipv6Cidr, Ipv6Route, TunCtl};

fn configure(ctl: &mut impl TunCtl) -> itun_trait::Result<()> {
  let cidr: Ipv6Cidr = "fd00::1/64".parse()?;
  ctl.add_addr(cidr)?;
  // Den føretrekte kjeldadressa må vere ei adresse som alt er erklært på dette grensesnittet.
  ctl.add_route(Ipv6Route::new("fd00:1::/64".parse()?, Some(cidr.addr()), 100))?;
  Ok(())
}
```

## Løyve

Å opne `/dev/net/tun`, bruke `TUNSETIFF`, endre MTU og flagg på grensesnittet og legge til eller fjerne adresser og ruter via netlink krev `CAP_NET_ADMIN`. Vanlegvis køyrer ein derfor som root.

Ved utilstrekkelege løyve blir operativsystemfeil mappa til `TunError::PermissionDenied`. Craten hevar ikkje løyve sjølv. Viss du treng løyveheving eller køyring som teneste, kan `hot`-funksjonen i `itun` brukast saman med [elev](https://crates.io/crates/elev).

## Grensesnitt

### `LinuxTun::open`

Opprettar eininga og returnerer `(LinuxTunCtl, Vec<LinuxTunQueue>)`. Returnerer feil ved ugyldig konfigurasjon, meir enn 256 køar, for liten hovudreserve til virtio-hovudet, geometri som ikkje får plass i pool-blokka, eller mislukka operativsystemkall.

### `LinuxTunQueue`

Implementerer `TunQueue<Batch = PktBatch>` og tilbyr `queue_idx`, `recv_batch` og `send_batch`. Kvar kø bør bindast til sin eigen kjerne.

### `LinuxTunCtl::set_up`

Bruker `SIOCGIFFLAGS` / `SIOCSIFFLAGS` til berre å slå `IFF_UP` av eller på, bevarer dei andre flagga og oppdaterer øyeblikksbileta av adresser og ruter.

### `LinuxTunCtl::udp_gso`

Melder om eininga godtek `TUN_F_USO6`. Sendesida slår berre saman UDP-segment når dette er sant.

### Implementasjonen av `TunCtl` for `LinuxTunCtl`

Tilbyr `name`, `if_idx`, `mtu`, `set_mtu`, `add_addr`, `del_addr`, `addr_li`, `add_route`, `del_route`, `route_li` og `norm_route`. MTU kan ikkje vere høgare enn verdien då eininga vart opna. Sletting av adresser og ruter blir matcha på eininga si identitet, og det blir rekna som vellukka om dei ikkje finst frå før.

## Avhengigheiter

- [itun_trait](https://crates.io/crates/itun_trait): Køar, kontrollplan og adressetypar.
- [itun_pkt](https://crates.io/crates/itun_pkt): Poolar, IPv6-parsing, sjekksummar og GRO/GSO.
- [hio](https://atomgit.com/net3/hio): Venting på at fildeskriptorar blir klare, via `watch`-funksjonen.
- [libc](https://crates.io/crates/libc): TUN-ioctl- og netlink-systemkall.

## Detaljar om ytelsesmåling

${ ./bench/detail.md }
