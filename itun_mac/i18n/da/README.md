# itun_mac

macOS `utun` batch til- og -fremsendelse og nativ BSD-kontrollbackend.

Via XNU's `recvmsg_x` / `sendmsg_x` flyttes op til 64 datapakker pr. systemkald, og to `iovec`-segmenter adskiller den 4 bytes lange protokolfamilleheader fra IPv6-payloaden; modtagevejen flytter eller nulstiller ikke payloaden.

Kontrollplanet bruger direkte BSD `ioctl` og `PF_ROUTE`-rutemeldinger uden at starte `ifconfig`- eller `route`-processer.

## Ydeevaluering

${ ./bench.md }

## Kernefunktioner

### Batch til- og fremsendelse

Én `utun`-kontrollsocket svarer til én kø, uanset det konfigurerede antal køer; når multicore kræves, udfører det øverste lag fan-out efter flow-hash over den enkelte kø.

`MacTunQueue` detekterer de private symboler `recvmsg_x` og `sendmsg_x` ved åbning:

- Når symbolerne er tilgængelige, flyttes op til 64 pakker pr. kald.
- Hvis sandkassen skjuler symbolerne, foretages automatisk fallback til `recvmsg` / `sendmsg` pr. pakke.

Modtagepladserne prereserverer poolpakker; den anden iovec peger direkte på pakke-payloaden, den første peger på et 4 bytes protokolfamille-scratch-område. Efter kernens skrivning commit'eres kun den faktiske længde uden kopiering eller nulstilling.

Ved fremsendelse gendannes IPv6-familiemarkeringen for hver plads, hvorefter der sendes med to iovec-segmenter; et modtageronde overskriver disse scratch-pladser, så der skrives på ny ved hver fremsendelse.

En tom kø suspenderes via `hio`'s kqueue-klarhændling; en kø, der netop har modtaget pakker, foretager et par øjeblikkelige forsøg, før den suspenderes. Uden `hio`-køringsmiljø returneres `NotSupported`.

Den maksimale færdet i en modtageplads bestemmes af poolblokken minus header- og trailer-reservationer, så `mtu_bound` kan være mindre end blokstørrelsen; færd over grænsen modtages ikke.

### Kontrollplanet

`MacTunCtl` håndterer grænsefladens start/stop, MTU, IPv6-adresser og ruter:

- Grænseflade-flag og MTU håndteres via `SIOCGIFFLAGS` / `SIOCSIFMTU`.
- Adresser håndteres via `SIOCAIFADDR_IN6` / `SIOCDIFADDR_IN6` med `IN6_IFF_NODAD` ved tilføjelse.
- Ruter håndteres via `RTM_ADD` / `RTM_DELETE` på `PF_ROUTE`-socketen.

Ved skift af adressepræfix slettes den gamle form først, før den nye tilføjes, da Darwin accepterer et sekundært alias, men bevarer den gamle maske. Sletning af en adresse ændrer ikke kernens ruteoppost, men fjerner blot den fastnålede primærkilde i snapshotet: kernen bevarer posten og lader systemet vælge en anden kildeadresse; en omskrivning kan i stedet risikere at slette ruten.

Ved skift af adressepræfix fanges den fastnålede rute først og geninstalleres efter at adressen er geninstalleret:

- Vedslytning fejler: snapshotet ændres til en kilde-løs form.
- Vedslytning lykkes men genmontering med kilde fejler: der forsøges genmontering af en kilde-løs rute for at undgå et destinationssort hul; kun hvis også denne fallback fejler, fjernes opstanden fra snapshotet.

Rute-snapshotet bevarer kun én oppost pr. destinationspræfix, da routesocketen matcher på destination + maske. `EEXIST` ved tilføjelse indikerer, at en rute allerede dækker præfikset, men det er ikke garanteret, at den er installeret af dette håndtag, så den registreres ikke i snapshotet; ved sletning udsendes kun de destinationer, der er registreret i snapshotet, for at undgå at slette værtens egne ruter.

## Brug

`utun`-enhedens navn tildeles af kernen, så køen åbnes først for at hente navnet, hvorefter navn, MTU og køens øvre grænse overdrages til kontrollplanet:

```rust
use itun_mac::{MacTunCtl, MacTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(MacTunCtl, MacTunQueue), Box<dyn std::error::Error>> {
  let queue = MacTunQueue::open(cfg)?;
  // Kontrollplanet anvender først MTU og starter grænsefladen.
  let mut ctl = MacTunCtl::open(queue.name(), cfg.mtu, queue.mtu_bound())?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue))
}
```

Modtagelse og fremsendelse følger det samme mønster som de andre backends:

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

## Rettigheder

Oprettelse af `utun`-kontrollsocket, ændring af grænseflade-flag og MTU samt tilføjelse og sletning af adresser og ruter kræver root-rettigheder.

Ved manglende rettigheder kortlægges fejlen til `TunError::PermissionDenied`. Crate'et forøger ikke selv rettighederne; ved behov for at køre som systemtjeneste eller forøge rettigheder kan [elev](https://crates.io/crates/elev) bruges sammen med `itun`'s `hot`-feature.

## Grænseflade

### `MacTunQueue::open`

Åbner en `utun`-kø efter `TunCfg`. Et tomt navn eller `utun` lader kernen tildele enheden; `utun<N>` anmoder om en specifik enhed. Fejl returneres ved uligelig konfiguration, hvis modtagegeometri ikke passer i poolblokken, eller ved socket-fejl; bufferoptimeringsfejl påvirker ikke åbningen.

### `MacTunQueue::name`

Returnerer grænsefladenavnet tildelt af kernen.

### `MacTunQueue::mtu_bound`

Returnerer den maksimale MTU, der kan modtages under den aktuelle poolblok og reservationer. Kontrollplanet bruger den til at afvise MTU, der ville blive beskåret ved modtagelse.

### `MacTunCtl::open`

Åbner kontrollplanet, anvender MTU og starter grænsefladen. `max_mtu` overgår typisk `queue.mtu_bound()`; MTU under IPv6-minimum giver `InvalidMtu`, over øvre grænse giver `NoSpace`.

### `TunCtl`-implementeringen af `MacTunCtl`

Tilbyder `name`, `if_idx`, `mtu`, `set_mtu`, tilføjelse/sletning af adresser og ruter samt læsning. Sletning af adresser og ruter er idempotent; ruter matches på destination.

## Afhængigheder

- [itun_trait](https://crates.io/crates/itun_trait): Køer, kontrollplanet og addresstyper.
- [itun_pkt](https://crates.io/crates/itun_pkt): Pool, IPv6-parsing, kontrolsummer og segmentering.
- [hio](https://atomgit.com/net3/hio): Kqueue-klarhændling via `watch`-featuret.
- [libc](https://crates.io/crates/libc): Darwin-kontrollsocket, ioctl og rutemeldinger.

## Detaljeret ydeevaluering

${ ./bench/detail.md }
