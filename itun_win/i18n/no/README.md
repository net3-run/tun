# itun_win

Windows Wintun delte minneringer og IP Helper-kontrollbackend.

Laster `wintun.dll` dynamisk, kobler lesehendelsen inn i IOCP-ventepakkemekanismen i `hio` og utfører én nødvendig kopi mellom deltringen og pool-pakken.

Kontrollplanet kaller IP Helper etter grensesnittets LUID, konfigurerer MTU, slår av duplikatadressedeteksjon og administrerer IPv6-adresser og ruter.

## Ytelsesmåling

${ ./bench.md }

## Kjernefunksjoner

### Dynamisk binding av Wintun

`Wintun` laster biblioteket og løser opp alle inngangspunkter ved første bruk; den varme stien kaller bare funksjonspekere.

Standard lastingsrekkefølge:

1. Stien angitt av miljøvariabelen `ITUN_WINTUN_DLL`.
2. `wintun.dll` i samme mappe som den kjørbare filen.
3. Systemets standard søkerekkefølge.

De to første trinnene utføres først for å hindre at ondsinnede `PATH`-oppføringer kaprer DLL-en via et bart filnavn; når standardsøket må unngås helt, bør utrullingen sette miljøvariabelen eller legge DLL-en ved siden av den kjørbare filen.

Hvis en adapter med samme navn allerede finnes, åpnes den direkte; ellers opprettes den. Adapter-GUID-en utledes fra navnet, slik at identiteten forblir stabil etter omstart.

Wintun har bare ett par delte ringer per adapter, så uansett hvilken `queue_cnt` som er konfigurert, åpnes bare én kø; flerkjernebruk fordeles av det øvre laget etter flythash. Det er bare tillatt med én økt per adapter; når en adapter med samme navn åpnes av en annen prosess, returneres `AlreadyExists`.

### Pakkemottak

`WinTunQueue` henter pakker fra mottaksringen, analyserer og filtrerer IPv6, kopierer til pool-pakken og frigjør deretter ringplassen umiddelbart.

Når ringen er tom, overlates øktens read-wait-hendelse til IOCP-ventepakkebroen i `hio`, uten å oppta en pollingstråd. Synkrone hendelser rapporterer ikke frakobling eller feil, så ventingen har en øvre grense på 1 sekund; neste pakkemottak gjør en forsvunnet adapter om til `ERROR_HANDLE_EOF` og henger ikke permanent.

Ett pakkemottak behandler maksimalt 64 runder for å unngå at en filterstorm okkuperer en hel kjerne; det ventes bare når denne runden ennå ikke har fått en pakke, og hvis en pakke allerede er hentet, returneres den umiddelbart til kalleren.

### Pakkesending

Wintun har ingen segmentering eller sjekksumavlasting; før sending brukes `wire_ready` til å dele GSO-superpakker i vanlige segmenter og fullføre sjekksummen.

Deretter reserveres senderingplass for hver pakke, nyttelasten kopieres og pakken sendes inn:

- Når ringen er full, slippes kjøretiden noen ganger for at adaptertråden skal få tid til å tømme den.
- Hvis den fortsatt er full, beholdes de resterende pakkene til neste runde, og antallet som er sendt, returneres.
- Pakker med tom nyttelast betraktes direkte som forbrukt.

Ved feil holdes de allerede innsendte ledende pakkene utenfor batchen, og kalleren forkaster disse oppføringene for å unngå duplikater ved nye forsøk.

### Kontrollplan

`WinTunCtl` adresserer etter grensesnittets LUID, slik at en navneendring på adapteren ikke omdirigerer kommandoer til et annet grensesnitt.

Ved åpning settes grensesnittraden til:

- `DadTransmits = 0`, nye adresser trenger ikke vente på duplikatadressedeteksjon.
- Slår av ruterannonsering og administrert/stateful konfigurasjon, for å unngå at systemet injiserer adresser som tunnelen senere vil slette.
- `NlMtu` bruker den konfigurerte verdien.

Adresse- og ruteøyeblikksbilder seedes fra kjernen ved åpning, slik at gjenåpning av enheten fortsatt er idempotent:

- Når en adresse legges til og den allerede finnes men med et annet prefiks, leses den eksisterende raden for å oppdatere den til det nye prefikset.
- Sletting av en adresse som ikke finnes, betraktes som vellykket.
- Ruter adresseres etter grensesnitt, destinasjonsprefiks og neste hopp; bare on-link-rader med `MIB_IPPROTO_NETMGMT` installeres og slettes.
- Ved sletting av ruter sendes bare destinasjonsprefikser som er registrert i øyeblikksbildet, for å unngå utilsiktet sletting av rader som andre prosesser opprettet etter `open`.
- Rader som systemet oppretter automatisk for grensesnittadresser, blir ikke skrevet om eller slettet.
- Windows-videresendingsrader har ikke noe foretrukket kildefelt; `pref_src` inngår bare i cache-forskjeller; metric skrives tilbake til den forespurte verdien på motstridende rader.

## Bruk

Åpne med standard søkerekkefølge:

```rust
use itun_win::{WinTunCtl, WinTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(WinTunCtl, Vec<WinTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = itun_win::open(cfg)?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue_li))
}
```

Angi DLL-sti:

```rust
use std::path::Path;

use itun_trait::TunCfg;

fn open_with_dll(cfg: &TunCfg, dll: &Path) -> Result<(), Box<dyn std::error::Error>> {
  // Returnerer LibLoad når stien ikke finnes eller biblioteket ikke kan lastes.
  let (_ctl, _queue_li) = itun_win::open_with_dll(cfg, dll)?;
  Ok(())
}
```

Pakkemottak og pakkesending er som for andre backender:

```rust
use itun_pkt::{PktBatch, PktPool};
use itun_trait::TunQueue;
use itun_win::WinTunQueue;

async fn serve(queue: &mut WinTunQueue) -> itun_trait::Result<()> {
  let mut batch = PktBatch::new(PktPool::new());
  queue.recv_batch(&mut batch).await?;
  queue.send_batch(&mut batch).await?;
  Ok(())
}
```

## Tillatelser og utrulling

Oppretting eller åpning av Wintun-adaptere, konfigurering av grensesnitt og IP Helper-adresser/ruter krever administratorrettigheter.

`wintun.dll` må distribueres sammen med programmet; lastingsfeil returnerer `Error::LibLoad`, og manglende inngangspunkt returnerer `Error::Symbol`. Når tillatelsene ikke er tilstrekkelige, mappes Win32-status til `TunError::PermissionDenied`.

crate-en hever ikke rettighetene selv og avinstallerer ikke driverpakken: Wintun-driveren er en delt ressurs på maskinnivå som forvaltes av distributøren.

## Grensesnitt

### `itun_win::open`

Laster Wintun med standard søkerekkefølge, åpner eller oppretter en adapter, starter en økt og returnerer `(WinTunCtl, Vec<WinTunQueue>)`. Returnerer feil ved ugyldig konfigurasjon, når geometrien ikke passer i poolblokken, ved lastingsfeil for biblioteket eller ved mislykket Win32-kall.

### `itun_win::open_with_dll`

Samme som `open`, men DLL-en lastes fra en eksplisitt sti; når stien ikke er tilgjengelig, returneres `LibLoad`.

### `DLL_ENV`

Navnet på miljøvariabelen som overstyrer DLL-stien; verdien er `ITUN_WINTUN_DLL`.

### `WinTunQueue`

Implementerer `TunQueue<Batch = PktBatch>`; `queue_idx` er alltid 0. Pakker ved mottak kopieres til pool-pakken, og ved sending splittes pakker og skrives til deltringen.

### `WinTunCtl`

Implementerer `TunCtl` og tilbyr `name`, `if_idx`, `mtu`, `set_mtu`, tillegging, sletting og tilbakelesing av adresser og ruter. MTU kan ikke være høyere enn verdien ved åpning; sletting av adresser eller ruter som ikke finnes, betraktes som vellykket.

## Avhengigheter

- [itun_trait](https://crates.io/crates/itun_trait): køtyper, kontrollplantyper og adressetyper.
- [itun_pkt](https://crates.io/crates/itun_pkt): pool, IPv6-parsing og `wire_ready`-segmentering.
- [hio](https://atomgit.com/net3/hio): IOCP-ventepakkebroen som tilbys av `watch`-funksjonen.
- [windows-sys](https://crates.io/crates/windows-sys): Wintun-lasting og IP Helper-kall.

## Detaljer for ytelsesmåling

${ ./bench/detail.md }
