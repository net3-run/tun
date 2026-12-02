# itun_linux

Linux-native multi-kø og offload-akselerert TUN-backend.

Binder en egen kødeskriptor til hver kjerne via `IFF_MULTI_QUEUE`, leser og skriver virtio-offload-header på stedet i den reserverte delen av pakkehodet via `IFF_VNET_HDR`, og administrerer IPv6-adresser og ruter via native `AF_NETLINK`.

Passer for å bygge overleggsnett eller videresendingsprogrammer på Linux som trenger én dedikert kø per kjerne, GSO/GRO-offload og lav systemkallkostnad.

## Ytelsesvurdering

${ ./bench.md }

## Kjernefunksjoner

### Enhet og køer

`LinuxTun::open` oppretter et TUN-grensesnitt og returnerer et kontrollhåndtak og køene som åpnes i henhold til konfigurert antall. Den første køen er ansvarlig for å opprette grensesnittet og får navnet tildelt av kjernen, mens de øvrige køene knyttes til samme grensesnitt; maksimalt antall køer er 256.

Når `vnet_hdr` er aktivert, leser og skriver hver kø en 10-byte `virtio_net_hdr` i den reserverte delen av pakkehodet; headerreservasjonen må være minst 10 byte.

Når enheten åpnes, forhandles offload-kapasiteter:

- Ber om `TUN_F_CSUM`, `TUN_F_TSO6` og `TUN_F_USO6`.
- Når eldre kjerner avviser `TUN_F_USO6`, faller vi tilbake til kun TCP-offload, og enheten kan fortsatt åpnes normalt; `LinuxTunCtl::udp_gso` rapporterer om UDP-segmentoffload er tilgjengelig.
- Når `vnet_hdr` deaktiveres, nullstilles enhetens offload-maske for å unngå at et vedvarende grensesnitt beholder konfigurasjonen fra en tidligere prosess.

Ved åpning brukes `RTM_NEWLINK` + `IFLA_GSO_MAX_SIZE` til å senke enhetens aggregeringsgrense til «pool-blokk − headerreservasjon − tailreservasjon», slik at et aggregat nær 64 KiB ikke blir uten beholder etter lesing. Hvis eldre kjerner ikke godtar attributtet, hoppes det over; da mister man bare ett aggregat svært nær grensen, og åpningen påvirkes ikke.

### Pakkemottak

Kødeskriptoren åpnes med `O_NONBLOCK`. Hvert pakkemottak forsøker én ikke-blokkerende lesing; ved tom kø overlates deskriptoren til `hio`s `wait_raw_fd`, og det leses først etter at den er klar – uten spinning på polling.

Når `vnet_hdr` er aktivert, brukes `readv` med to segmenter: det første segmentet leses direkte inn i det reserverte området i pakkehodet, og det andre kobles til en gjenbrukbar 64 KiB overløpsbuffer. GSO-superpakker som overskrider den første iovec, kopieres bare én gang til en pool-blokk som kan romme dem, og sendes deretter videre som normalt.

Etter at en pakke er mottatt:

- Dekod virtio-headeren og fjern 10-byte-rammen; rammer som ikke kan tolkes, forkastes direkte.
- Pakker med GSO-deskriptor splittes i vanlige segmenter etter køgeometrien; ved feil under splitting rulles allerede tilføyde segmenter tilbake.
- Pakker med `needs_csum` får sjekksummen komplettert på stedet, og flagget fjernes.
- Filtrer link-local/multicast etter destinasjonsadresse, og beregn deretter flyt-hash.

Køer som nettopp har mottatt en pakke, gjør noen ekstra umiddelbare nye forsøk før de settes på vent, for å redusere én skeduleringsrundtur per batch; ledige køer settes på vent allerede etter første tomme lesing.

Uten `hio`-runtime returnerer køen `NotSupported`, og den panikker ikke.

### Pakkesending

Når `vnet_hdr` ikke er aktivert, brukes først `wire_ready` til å skrive om GSO-pakker og pakker med utestående sjekksum til vanlige pakker som kan sendes direkte på nettet.

Når `vnet_hdr` er aktivert:

- Først fjernes dårlige deskriptorer som kjernen vil avvise, for å unngå at én pakke får hele skriveomgangen til å feile.
- Når en batch inneholder minst to pakker, gjøres same-flow-sammenslåing, der små segmenter kombineres til superpakker som kjernen segmenterer i én operasjon.
- UDP-sammenslåing aktiveres bare etter vellykket forhandling av `TUN_F_USO6`.
- Hver pakke bruker en vedvarende 10-byte scratch-header for `writev`, uten å endre den opprinnelige pakken.

Ved `EAGAIN` under sending settes det på vent til skriving er klar. En kort skriving betyr at noen byte allerede er sendt ut; pakken forkastes sammen med feilen og forsøkes ikke på nytt.

### Kontrollplan

`LinuxTunCtl` legger til og fjerner IPv6-adresser og statiske ruter via native `AF_NETLINK`, uten å kalle `ip` eller `ifconfig`.

- Ved injeksjon av adresser aktiveres `IFA_F_NODAD`, slik at forsinkelsen fra duplisert adressedeteksjon hoppes over.
- Adresse- og rutesnapshots oppdateres ved åpning, ved oppstart/stans av grensesnittet og ved prefikskonflikt; vanlige tillegg bokføres etter kjernebekreftelse. Etter sletting av en adresse leses rutesnapshotet på nytt, fordi kjernen samtidig løser opp den foretrukne kilden som er festet til ruten.
- Én adresse beholder bare ett prefiks; et annet prefiks for samme adresse slettes først og legges deretter til, og slettingen fjerner den foretrukne kilden som ruten er pinnet til.
- metric `0` normaliseres til kjernens standardprioritet `1024`.
- Bare ruter som er registrert i snapshotet, slettes; ruter med samme destinasjon opprettet av systemet eller andre prosesser, slettes ikke ved en feil.
- Når offload deaktiveres, nullstilles enhetsmasken.

## Bruk

```rust
use itun_linux::{LinuxTun, LinuxTunQueue};
use itun_pkt::{PktBatch, PktPool};
use itun_trait::{TunCfg, TunCtl, TunQueue};

fn open(cfg: &TunCfg) -> Result<(itun_linux::LinuxTunCtl, Vec<LinuxTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = LinuxTun::open(cfg)?;
  // Adresser og ruter trer først i kraft når grensesnittet er i up-tilstand.
  ctl.set_up(true)?;
  if !ctl.udp_gso() {
    // Kjernen har ikke forhandlet UDP-segmentoffload, så sendesiden slår ikke sammen UDP-datagrammer.
  }
  Ok((ctl, queue_li))
}

async fn serve(queue: &mut LinuxTunQueue, batch: &mut PktBatch) -> itun_trait::Result<()> {
  // Hver kø bør bindes til sin egen kjerne; her demonstreres bare mottakskallet for én enkelt kø.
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

Kontrollplanet legger til og fjerner adresser og ruter:

```rust
use itun_trait::{Ipv6Cidr, Ipv6Route, TunCtl};

fn configure(ctl: &mut impl TunCtl) -> itun_trait::Result<()> {
  let cidr: Ipv6Cidr = "fd00::1/64".parse()?;
  ctl.add_addr(cidr)?;
  // Den foretrukne kilden må være en adresse som allerede er deklarert på dette grensesnittet.
  ctl.add_route(Ipv6Route::new("fd00:1::/64".parse()?, Some(cidr.addr()), 100))?;
  Ok(())
}
```

## Rettigheter

Å åpne `/dev/net/tun`, `TUNSETIFF`, endre grensesnittets MTU og flagg, og legge til eller fjerne adresser og ruter via netlink krever `CAP_NET_ADMIN`; vanligvis kjøres det som root.

Ved utilstrekkelige rettigheter mappes operativsystemfeilen til `TunError::PermissionDenied`. Crate-en hever ikke privilegier selv; når du trenger økte privilegier eller vil kjøre det som en tjeneste, kan du bruke [elev](https://crates.io/crates/elev) sammen med `itun`s `hot`-funksjon.

## Grensesnitt

### `LinuxTun::open`

Oppretter enheten og returnerer `(LinuxTunCtl, Vec<LinuxTunQueue>)`. Det returneres en feil når konfigurasjonen er ugyldig, antall køer overstiger 256, headerreservasjonen ikke har plass til virtio-headeren, geometrien overstiger pool-blokken, eller et operativsystemkall feiler.

### `LinuxTunQueue`

Implementerer `TunQueue<Batch = PktBatch>` og tilbyr `queue_idx`, `recv_batch` og `send_batch`. Hver kø bør bindes til sin egen kjerne.

### `LinuxTunCtl::set_up`

Bruker `SIOCGIFFLAGS` / `SIOCSIFFLAGS` til å slå bare `IFF_UP` av og på, beholder andre flagg og oppdaterer adresse- og rutesnapshots.

### `LinuxTunCtl::udp_gso`

Rapporterer om enheten godtar `TUN_F_USO6`. Bare når dette er sant, slår sendesiden sammen UDP-segmenter.

### `TunCtl`-implementasjonen for `LinuxTunCtl`

Tilbyr `name`, `if_idx`, `mtu`, `set_mtu`, `add_addr`, `del_addr`, `addr_li`, `add_route`, `del_route`, `route_li`, `norm_route`. MTU kan ikke være høyere enn verdien ved åpning; sletting av adresser og ruter matches mot enhetsidentitet, og det som ikke lenger finnes, regnes som vellykket.

## Avhengigheter

- [itun_trait](https://crates.io/crates/itun_trait): Kø-, kontrollplan- og adressetyper.
- [itun_pkt](https://crates.io/crates/itun_pkt): Pool, IPv6-parsing, sjekksum og GRO/GSO.
- [hio](https://atomgit.com/net3/hio): ventingen på at filbeskrivelser er klare, som `watch`-funksjonen tilbyr.
- [libc](https://crates.io/crates/libc): TUN-ioctl og netlink-systemkall.

## Ytelsesmålingsdetaljer

${ ./bench/detail.md }
