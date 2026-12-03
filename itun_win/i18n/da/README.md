# itun_win

Windows Wintun delt hukommelsesring og IP Helper kontrol-backend.

Indlæser `wintun.dll` dynamisk, kobler læsebegivenheder ind i `hio`s IOCP-ventepakke-mekanisme og udfører en nødvendig kopi mellem den delte ring og puljepakken.

Kontrolplanen kalder IP Helper pr. grænseflade-LUID, konfigurerer MTU, deaktiverer adressedobbelse og administrerer IPv6-adresser og ruter.

## Ydelsesbænkprøvning

${ ./bench.md }

## Kernefunktioner

### Dynamisk binding af Wintun

`Wintun` indlæser biblioteket ved første brug og opløser alle indgangspunkter; den varme sti kalder kun funktionspiger.

Standardindlæsningsrækkefølge:

1. Stien angivet af miljøvariablen `ITUN_WINTUN_DLL`.
2. `wintun.dll` i samme mappe som kørbare fil.
3. Systemets standardsøgerækkefølge.

De første to trin udføres forud for at undgå, at ondsindte `PATH`-poster kaprer DLL'en via et blott filnavn; vil man helt undgå standardsøgning, bør udrullingen sætte miljøvariablen eller placere DLL'en ved siden af kørbare fil.

Hvis en adapter med samme navn allerede findes, åbnes den direkte; ellers oprettes en ny. Adapterens GUID afledes fra navnet, så identiteten forbliver stabil efter genstart.

Wintun har kun et par delte ringe pr. adapter, uanset hvor mange `queue_cnt` er konfigureret åbnes derfor kun én kø, og flerkerneløsning foregår i det øverste lag via strømmhash-fanout. En adapter tillader kun én session, og åbnes en adapter med samme navn af en anden proces, returneres `AlreadyExists`.

### Pakkeoptagelse

`WinTunQueue` henter pakker fra modtageringen, parser og filtrerer IPv6, kopierer til puljepakke og frigiver straks ringslottet.

Når ringen er tom, overdrages sessionens read-wait-begivenhed til `hio`s IOCP-ventepakke-bro, så ingen polling-tråd optages. Synkrone begivenheder rapporterer hverken afslutning eller fejl, derfor har ventetiden en grænse på 1 sekund; næste pakkeoptagelse konverterer en forsvundet adapter til `ERROR_HANDLE_EOF` og undgår permanent ophæng.

En enkelt pakkeoptagelse behandler højest 64 runder for at undgå, at en filterstorm optager hele kernen; der venter kun, hvis der endnu ikke er modtaget pakker i den givende runde, ellers returneres straks til kalderen.

### Pakkesending

Wintun understøtter hverken segmentering eller checksum-aflasting, derfor bruges `wire_ready` før sending til at opdele GSO-superpakker i almindelige segmenter og fuldføre checksums.

Herefter reserveres et sendslot i ringen for hver pakke, payload kopieres og committes:

- Når ringen er fuld, afleveres eksekveringsretten et par gange for at give adaptertråden tid til at dræne.
- Er den stadig fuld, beholdes de resterende pakker til næste runde, og antallet af sendte pakker returneres.
- Pakker med tom payload betragtes direkte som forbrugt.

Ved fejl beholdes de allerede committede førende pakker uden for batchen, og kalderen kasserer disse poster for at undgå duplicering ved genforsøg.

### Kontrolplan

`WinTunCtl` adresserer pr. grænseflade-LUID, så omdøbning af adapteren ikke omdirigerer kommandoer til en anden grænseflade.

Ved åbning sættes grænsefladerækken til:

- `DadTransmits = 0`, så nyoprettede adresser ikke behøver at vente på adressedobbelse.
- Routerannoncering samt forvaltet/tilstandsbaseret konfiguration deaktiveres for at undgå, at systemet injecterer tunnel-adresser, der herefter slettes.
- `NlMtu` bruger den konfigurerede værdi.

Adresser og ruter snapshot sås fra kernen ved åbning, så genåbning af enheden forbliver idempotent:

- Ved tilføjelse af en adresse, der allerede findes med et andet præfiks, læses den eksisterende række og opdateres til det nye præfiks.
- Sletning af en ikke-eksisterende adresse betragtes som vellykket.
- Ruter adresseres pr. grænseflade, destinationspræfiks og næste hop; kun on-link-rækker for `MIB_IPPROTO_NETMGMT` installeres og slettes.
- Rutesletning udsender kun de destinationspræfikser, som snapshot har registreret, for at undgå utilsigtet sletning af rækker, som andre processer har oprettet efter `open`.
- Rækker, som systemet automatisk opretter for grænsefladeadresser, overskrives eller slettes ikke.
- Windows' fremskrivningsrækker har intet foretrukken-kildefelt; `pref_src` indgår kun i cache-differens. Metric skriver den anmodede værdi tilbage på konflikt-rækker.

## Brug

Åbn fra standardsøgerækkefølgen:

```rust
use itun_win::{WinTunCtl, WinTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(WinTunCtl, Vec<WinTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = itun_win::open(cfg)?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue_li))
}
```

Angiv DLL-sti:

```rust
use std::path::Path;

use itun_trait::TunCfg;

fn open_with_dll(cfg: &TunCfg, dll: &Path) -> Result<(), Box<dyn std::error::Error>> {
  // Returnerer LibLoad, hvis stien ikke findes eller biblioteket ikke kan indlæses.
  let (_ctl, _queue_li) = itun_win::open_with_dll(cfg, dll)?;
  Ok(())
}
```

Pakkeoptagelse og -sending er ens med andre backends:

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

## Rettigheder og udrulling

Oprettelse eller åbning af Wintun-adapters, konfiguration af grænseflader samt IP Helper-adresser/-ruter kræver administratorrettigheder.

`wintun.dll` skal udrulles sammen med programmet; ved indlæsningsfejl returneres `Error::LibLoad`, ved manglende indgangspunkt returneres `Error::Symbol`. Ved utilstrækkelige rettigheder mapperes Win32-status til `TunError::PermissionDenied`.

Crate'et forøger ikke selv rettigheder, noch afinstallerer driverpakken: Wintun-driveren er en maskinniveau-delt resource, som udrullingsparten administrerer.

## Grænseflade

### `itun_win::open`

Indlæser Wintun fra standardsøgerækkefølgen, åbner eller opretter adapteren, starter sessionen og returnerer `(WinTunCtl, Vec<WinTunQueue>)`. Returnerer fejl ved ugyldig konfiguration, geometri der ikke passer i puljeblokken, indlæsningsfejl eller Win32-kald-fejl.

### `itun_win::open_with_dll`

Samme som `open`, men indlæser DLL'en fra en eksplicit sti; returnerer `LibLoad`, hvis stien er utilgængelig.

### `DLL_ENV`

Miljøvariabelnavn til at overstyre DLL-stien; værdien er `ITUN_WINTUN_DLL`.

### `WinTunQueue`

Implementerer `TunQueue<Batch = PktBatch>`, hvor `queue_idx` altid er 0. Pakkeoptagelse kopierer til puljepakker, pakkesending opdeles og skrives til den delte ring.

### `WinTunCtl`

Implementerer `TunCtl` med `name`, `if_idx`, `mtu`, `set_mtu`, tilføjelse/sletning af adresser og ruter samt læsning tilbage. MTU må ikke overstige åbningsværdien; sletning af en allerede ikke-eksisterende adresse eller rute betragtes som vellykket.

## Afhængigheder

- [itun_trait](https://crates.io/crates/itun_trait): køer, kontrolplan og adresse-typer.
- [itun_pkt](https://crates.io/crates/itun_pkt): pulje, IPv6-parsing og `wire_ready`-segmentering.
- [hio](https://atomgit.com/net3/hio): IOCP-ventepakke-bro fra `watch`-egenskaben.
- [windows-sys](https://crates.io/crates/windows-sys): Wintun-indlæsning og IP Helper-kald.

## Ydelsesbænkprøvning – detaljer

${ ./bench/detail.md }
