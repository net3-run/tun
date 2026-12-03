# itun_win

Windows Wintun:s delade minnesringar och IP Helper-kontrollbackend.

Laddar `wintun.dll` dynamiskt, kopplar läsningshändelser till IOCP-mekanismen för väntande paket i `hio` och utför en nödvändig kopiering mellan den delade ringen och poolpaketen.

Kontrollplanet anropar IP Helper per gränssnitts-LUID, konfigurerar MTU, stänger av duplicerad adressdetektering och hanterar IPv6-adresser och rutter.

## Prestandautvärdering

${ ./bench.md }

## Kärnfunktioner

### Dynamisk bindning av Wintun

`Wintun` läser in biblioteket vid första användningen och löser upp alla ingångspunkter; hot path anropar endast funktionspekare.

Standardordning för inläsning:

1. Sökvägen som anges av miljövariabeln `ITUN_WINTUN_DLL`.
2. `wintun.dll` i samma katalog som den körbara filen.
3. Systemets standardsökordning.

De två första stegen körs först för att förhindra att skadliga `PATH`-poster kapar DLL-filen via ett bart filnamn; om standardsökningen helt ska undvikas bör distributionen ange miljövariabeln eller placera DLL-filen bredvid den körbara filen.

Om en adapter med samma namn redan finns öppnas den direkt, annars skapas den; adapterns GUID härleds från namnet och identiteten förblir stabil efter omstart.

Wintun har bara ett par delade ringar per adapter, så oavsett hur många `queue_cnt` som konfigureras öppnas endast en kö; flera kärnor sprids av det övre lagret via flödeshashning. En adapter tillåter bara en session; om en adapter med samma namn öppnas av en annan process returneras `AlreadyExists`.

### Paketmottagning

`WinTunQueue` hämtar paket från mottagningsringen, tolkar och filtrerar IPv6 och kopierar sedan till poolpaket, varefter ringplatsen omedelbart frigörs.

När ringen är tom lämnas sessionens read-wait-händelse till IOCP-bryggan för väntande paket i `hio`, utan att uppta en pollningstråd. Synkrona händelser rapporterar inte frånkoppling eller fel, så väntan har en övre gräns på 1 sekund; nästa paketmottagning omvandlar en försvunnen adapter till `ERROR_HANDLE_EOF` och hänger sig inte permanent.

En enskild paketmottagning bearbetar högst 64 omgångar för att undvika att en filtreringsstorm upptar en hel kärna; väntan sker endast om inget paket har erhållits i den aktuella omgången, och om ett paket redan har erhållits återlämnas det omedelbart till anroparen.

### Paketsändning

Wintun har ingen segmentering eller checksummeavlastning; före sändning används `wire_ready` för att dela upp GSO-superpaket i vanliga segment och komplettera checksummorna.

Därefter reserveras en plats i sändningsringen för varje paket, nyttolasten kopieras och paketet committas:

- När ringen är full lämnas exekveringen över några gånger så att adaptertråden får tid att tömma den.
- Om den fortfarande är full sparas de återstående paketen till nästa omgång och antalet skickade paket returneras.
- Paket med tom nyttolast betraktas direkt som förbrukade.

Vid fel hålls redan committade inledande paket kvar utanför batchen; anroparen kastar dessa poster för att undvika dubbletter vid ett nytt försök.

### Kontrollplan

`WinTunCtl` adresserar via gränssnitts-LUID; ett namnbyte på adaptern omdirigerar inte kommandon till ett annat gränssnitt.

Vid öppning ställs gränssnittsraden in på:

- `DadTransmits = 0`, nya adresser behöver inte vänta på duplicerad adressdetektering.
- Stäng av routerannonsering och hanterad/tillståndsfull konfiguration för att undvika att systemet injicerar adresser som tunneln sedan tar bort.
- `NlMtu` använder det konfigurerade värdet.

Adress- och ruttögonblicksbilden seedas från kärnan vid öppning, så att enheten kan öppnas igen på ett idempotent sätt:

- Om en adress redan finns men har ett annat prefix när den läggs till, läses den befintliga raden in och uppdateras till det nya prefixet.
- Att ta bort en icke-existerande adress betraktas som lyckat.
- Rutter adresseras via gränssnitt, destinationsprefix och nästa hopp; endast on-link-rader för `MIB_IPPROTO_NETMGMT` installeras och tas bort.
- Vid borttagning av rutter skickas endast de destinationsprefix som registrerats i ögonblicksbilden, för att undvika att rader som skapats av andra processer efter `open` tas bort av misstag.
- Rader som systemet automatiskt skapar för gränssnittsadresser skrivs inte över och tas inte bort.
- Windows vidarebefordringsrader har inget fält för föredragen källa; `pref_src` deltar endast i cache-differensen; metric skrivs tillbaka till det begärda värdet på motstridiga rader.

## Användning

Öppna med standardsökordningen:

```rust
use itun_win::{WinTunCtl, WinTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(WinTunCtl, Vec<WinTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = itun_win::open(cfg)?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue_li))
}
```

Ange DLL-sökväg:

```rust
use std::path::Path;

use itun_trait::TunCfg;

fn open_with_dll(cfg: &TunCfg, dll: &Path) -> Result<(), Box<dyn std::error::Error>> {
  // Returnerar LibLoad när sökvägen inte finns eller biblioteket inte kan läsas in.
  let (_ctl, _queue_li) = itun_win::open_with_dll(cfg, dll)?;
  Ok(())
}
```

Paketmottagning och paketsändning är samma som för andra backender:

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

## Behörigheter och driftsättning

Att skapa eller öppna en Wintun-adapter samt konfigurera gränssnitt och IP Helper-adresser/rutter kräver administratörsbehörighet.

`wintun.dll` måste distribueras med programmet; om inläsningen misslyckas returneras `Error::LibLoad`, och om en ingångspunkt saknas returneras `Error::Symbol`. Vid otillräckliga behörigheter mappas Win32-status till `TunError::PermissionDenied`.

Craten höjer inte sina egna behörigheter och avinstallerar inte drivrutinspaketet: Wintun-drivrutinen är en maskinövergripande delad resurs som hanteras av den som distribuerar programmet.

## Gränssnitt

### `itun_win::open`

Läser in Wintun med standardsökordningen, öppnar eller skapar en adapter, startar en session och returnerar `(WinTunCtl, Vec<WinTunQueue>)`. Returnerar ett fel om konfigurationen är ogiltig, om geometrin inte får plats i poolblocket, om biblioteksinläsningen misslyckas eller om ett Win32-anrop misslyckas.

### `itun_win::open_with_dll`

Samma som `open`, men läser in DLL-filen från en explicit sökväg; om sökvägen inte är användbar returneras `LibLoad`.

### `DLL_ENV`

Namnet på miljövariabeln som åsidosätter DLL-sökvägen; värdet är `ITUN_WINTUN_DLL`.

### `WinTunQueue`

Implementerar `TunQueue<Batch = PktBatch>`; `queue_idx` är alltid 0. Paketmottagning kopieras till poolpaket, och paketsändning skrivs till den delade ringen efter uppdelning.

### `WinTunCtl`

Implementerar `TunCtl` och tillhandahåller `name`, `if_idx`, `mtu`, `set_mtu` samt tillägg, borttagning och återläsning av adresser och rutter. MTU får inte vara högre än värdet vid öppning; att ta bort en adress eller rutt som inte längre finns betraktas som lyckat.

## Beroenden

- [itun_trait](https://crates.io/crates/itun_trait): köer, kontrollplan och adresstyper.
- [itun_pkt](https://crates.io/crates/itun_pkt): poolar, IPv6-parsning och `wire_ready`-segmentering.
- [hio](https://atomgit.com/net3/hio): IOCP-brygga för väntande paket som tillhandahålls av `watch`-funktionen.
- [windows-sys](https://crates.io/crates/windows-sys): Wintun-inläsning och IP Helper-anrop.

## Detaljer för prestandautvärdering

${ ./bench/detail.md }
