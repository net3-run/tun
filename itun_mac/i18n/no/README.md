# itun_mac

macOS `utun` batchbasert vektor-I/O og innebygd BSD-kontrollbakende.

Gjennom XNUs `recvmsg_x` / `sendmsg_x` flyttes inntil 64 datapakker med ett systemkall, og to `iovec`-segmenter brukes til å skille 4-byte protokollfamiliehead fra IPv6-last. Mottaksveien hverken flytter eller nullstiller lasten.

Kontrollplanet bruker direkte BSD `ioctl` og `PF_ROUTE`-rutingsmeldinger, uten å starte `ifconfig`- eller `route`-prosesser.

## Ytelsesvurdering

${ ./bench.md }

## Sentrale evner

### Batchbasert veksling

Én `utun`-kontrollsokkel er én kø, uavhengig av antall konfigurerte køer; når flerkjerne kreves, vifter det øverste laget ut over den enkelte køen basert på strøm-hash.

`MacTunQueue` leter etter de private symbolene `recvmsg_x` og `sendmsg_x` ved åpning:

- Når symbolene er tilgjengelige, flyttes inntil 64 pakker per kall.
- Når sandkassen skjuler symbolene, tilbakestilles automatisk til ett `recvmsg` / `sendmsg` per pakke.

Mottaksstillinger forallokerer poolpakker; den andre iovec-en peker direkte på pakkelasten, den første på et 4-byte protokollfamilie-scratch-område. Etter at kjernen har skrevet, committes kun den faktiske lengden—ingen kopiering, ingen nullstilling.

Ved sending gjenopprettes IPv6-familiesmerket for hver stilling, og sendes med to iovec-segmenter; en mottaksrunde skriver over disse scratch-stillingene, så hver sending skriver dem på nytt.

Tomme køer suspenderes via `hio`-s kqueue-klarvent; køer som nettopp mottok pakker gjør noen umiddelbare nyprøver før de suspenderes. Uten `hio`-kjøretid returneres `NotSupported`.

Rammens lengde en mottaksstilling kan romme bestemmes av poolblokken fratatt head- og beinreserver, så `mtu_bound` kan være mindre enn blokkstørrelsen; rammer som overskrider grensen mottas ikke.

### Kontrollplanet

`MacTunCtl` håndterer grensesnitt opp/ned, MTU, IPv6-adresser og ruter:

- Grensesnittflagg og MTU håndteres via `SIOCGIFFLAGS` / `SIOCSIFMTU`.
- Adresser håndteres via `SIOCAIFADDR_IN6` / `SIOCDIFADDR_IN6`, med `IN6_IFF_NODAD` ved oppretting.
- Ruter håndteres via `RTM_ADD` / `RTM_DELETE` på `PF_ROUTE`-sokkelen.

Prefixbytting av adresse sletter først den gamle oppføringen før den nye legges til, fordi Darwin godtar en sekundær alias men beholder den gamle masken. Fjerning av adresse endrer ikke kjernens ruterposter, den rydder bare den festede foretrukne kildeadressen i snapshotet: kjernen beholder posten og lar systemet velge en annen kildeadresse; å omskrive den kan tvert imot slette ruten.

Ved prefixbytting av adresse fanges ruter festet til den først, og installeres på nytt når adressen er restaurert:

- Sletting feilet: snapshot endres til form uten kildeadresse.
- Sletting lyktes men nyopptak med kildeadresse feilet: besteforsøk for nyopptak av en rute uten kildeadresse for å unngå destinasjonssvart hull; bare hvis også denne tilbakeslåingen feiler, fjernes oppføringen fra snapshotet.

Rutersnapshotet beholder kun én oppføring per destinasjonsprefix, fordi ruteroskelen samsvarer med destinasjon pluss maske. Oppretting som møter `EEXIST` betyr at en rute allerede eier prefixet, men det er ikke garantert at den er installert av denne håndtere, så den logges ikke i snapshotet; sletting sender kun de destinasjonene som er registrert i snapshotet, for å unngå utilsiktet sletting av verts egen rute.

## Bruk

`utun`-enhetsnavn tildeles av kjernen, så åpn først køen for å få navnet, deretter overlever du navnet, MTU og køens øvre grense til kontrollplanet:

```rust
use itun_mac::{MacTunCtl, MacTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(MacTunCtl, MacTunQueue), Box<dyn std::error::Error>> {
  let queue = MacTunQueue::open(cfg)?;
  // Kontrollplanet anvender først MTU og får grensesnittet opp.
  let mut ctl = MacTunCtl::open(queue.name(), cfg.mtu, queue.mtu_bound())?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue))
}
```

Sending og mottak av pakker følger samme mønster som andre bakender:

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

## Tillatelser

Oppretting av `utun`-kontrollsokkel, endring av grensesnittflagg og MTU, samt oppretting og sletting av adresser og ruter krever alle root-tillatelser.

Ved utilstrekkelige tillatelser mappes feilen til `TunError::PermissionDenied`. Crate-en hever ikke tillatelsene selv; ved behov for å kjøre som systemtjeneste eller forhøyet privilegering, kan `itun`-s `hot`-egenskap kombineres med [elev](https://crates.io/crates/elev).

## Grensesnitt

### `MacTunQueue::open`

Åpne en `utun`-kø iht. `TunCfg`. Tomt navn eller `utun` lar kjernen tildele en enhet; `utun<N>` ber om en spesifikk enhet. Returnerer feil ved ugyldig konfigurasjon, mottaksgeometri som ikke passer i poolblokk, eller feil ved sokkeltopping; feil ved bufferjustering påvirker ikke åpning.

### `MacTunQueue::name`

Returnerer grensesnittnavnet tildelt av kjernen.

### `MacTunQueue::mtu_bound`

Returnerer maksimum MTU som kan mottas gitt gjeldende poolblokk og reserver. Kontrollplanet bruker dette til å avvise MTU-er som ville bli kuttet ved mottak.

### `MacTunCtl::open`

Åpne kontrollplanet, anvend MTU og få grensesnittet opp. `max_mtu` overføres typisk som `queue.mtu_bound()`; MTU under IPv6-minimum returnerer `InvalidMtu`, over øvre grense returnerer `NoSpace`.

### `MacTunCtl`-implementasjon av `TunCtl`

Tilbyr `name`, `if_idx`, `mtu`, `set_mtu`, oppretting/sletting av adresser og ruter og lestilbake. Sletting av adresser og ruter er begge idempotente; ruter samsvarer etter destinasjon.

## Avhengigheter

- [itun_trait](https://crates.io/crates/itun_trait): Kø, kontrollplanet og addrestyper.
- [itun_pkt](https://crates.io/crates/itun_pkt): Pool, IPv6-parsning, kontrollsum og fragmentering.
- [hio](https://atomgit.com/net3/hio): kqueue-klarvent levert av `watch`-egenskapen.
- [libc](https://crates.io/crates/libc): Darwin-kontrollsokkel, ioctl og rutingsmeldinger.

## Ytelsesvurdering i detalj

${ ./bench/detail.md }
