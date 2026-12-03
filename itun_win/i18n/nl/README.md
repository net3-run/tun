# itun_win

Windows Wintun gedeelde-geheugenring en IP Helper-besturingsbackend.

Laadt dynamisch `wintun.dll`, koppelt de leesgebeurtenis aan het IOCP-wachtpakketmechanisme van `hio` en voert één noodzakelijke kopie uit tussen de gedeelde ring en poolpakketten.

Het besturingsvlak roept IP Helper aan op basis van de interface-LUID, configureert de MTU, schakelt detectie van dubbele adressen uit en beheert IPv6-adressen en -routes.

## Prestatie-evaluatie

${ ./bench.md }

## Kernmogelijkheden

### Dynamische binding aan Wintun

`Wintun` laadt de bibliotheek en lost alle entrypoints op bij het eerste gebruik; het hot path roept alleen functiepointers aan.

Standaard laadvolgorde:

1. Het pad opgegeven door de omgevingsvariabele `ITUN_WINTUN_DLL`.
2. `wintun.dll` in dezelfde map als het uitvoerbare bestand.
3. De standaard zoekvolgorde van het systeem.

De eerste twee stappen worden eerst uitgevoerd om te voorkomen dat een kwaadwillende `PATH`-vermelding via een kale bestandsnaam de DLL kaapt; als de standaardzoekactie volledig moet worden vermeden, dient de uitrol de omgevingsvariabele in te stellen of de DLL naast het uitvoerbare bestand te plaatsen.

Als een gelijknamige adapter al bestaat, wordt deze direct geopend; anders wordt er een aangemaakt. De adapter-GUID wordt van de naam afgeleid, zodat de identiteit na een herstart stabiel blijft.

Wintun heeft per adapter slechts één paar gedeelde ringen; daarom wordt ongeacht de `queue_cnt`-configuratie slechts één wachtrij geopend, en zorgt de bovenlaag via flow-hashing voor fan-out over meerdere cores. Een adapter staat slechts één sessie toe; wordt een gelijknamige adapter door een ander proces geopend, dan wordt `AlreadyExists` geretourneerd.

### Pakketontvangst

`WinTunQueue` haalt pakketten uit de ontvangst-ring, parseert en filtert IPv6, kopieert ze naar poolpakketten en geeft de ringsleuf onmiddellijk vrij.

Wanneer de ring leeg is, wordt de read-wait-gebeurtenis van de sessie aan de IOCP-wachtpakketbrug van `hio` overgedragen, zonder een pollingthread te bezetten. Een synchrone gebeurtenis rapporteert geen hangup of fout, dus de wachttijd heeft een bovengrens van 1 seconde; de volgende pakketontvangst zet een verdwenen adapter om in `ERROR_HANDLE_EOF`, zodat er niet permanent wordt gehangen.

Per ontvangst worden maximaal 64 rondes verwerkt om te voorkomen dat een filterstorm een hele core bezet houdt; er wordt alleen gewacht als in deze ronde nog geen pakket is verkregen, en zodra er een pakket is verkregen, wordt dit onmiddellijk aan de aanroeper teruggegeven.

### Pakketverzending

Wintun heeft geen segmentatie- of checksum-offload; vóór het verzenden wordt eerst met `wire_ready` het GSO-superpakket in normale segmenten opgesplitst en worden de checksums aangevuld.

Daarna wordt voor elk pakket een verzendringslot gereserveerd, de payload gekopieerd en ingediend:

- Als de ring vol is, wordt de uitvoering een paar keer afgestaan om de adapterthread tijd te geven de ring leeg te maken.
- Is de ring dan nog vol, dan worden de resterende pakketten voor de volgende ronde bewaard en wordt het aantal verzonden pakketten geretourneerd.
- Pakketten met een lege payload worden direct als verbruikt beschouwd.

Bij een fout blijven de al ingediende voorafgaande pakketten buiten de batch; de aanroeper gooit deze items weg om te voorkomen dat een nieuwe poging duplicaten veroorzaakt.

### Besturingsvlak

`WinTunCtl` adresseert op interface-LUID; het hernoemen van een adapter zal opdrachten niet naar een andere interface omleiden.

Bij openen wordt de interfaceregel ingesteld op:

- `DadTransmits = 0`; nieuwe adressen hoeven niet op DAD te wachten.
- Routeradvertenties en beheerde/stateful configuratie worden uitgeschakeld om te voorkomen dat het systeem adressen injecteert die de tunnel later weer verwijdert.
- `NlMtu` gebruikt de geconfigureerde waarde.

De momentopname van adressen en routes wordt bij het openen vanuit de kernel gevuld, zodat het opnieuw openen van het apparaat idempotent blijft:

- Bij het toevoegen van een adres wordt, als het al bestaat maar met een andere prefix, de bestaande regel gelezen om deze naar de nieuwe prefix bij te werken.
- Het verwijderen van een niet-bestaand adres wordt als geslaagd beschouwd.
- Routes worden geadresseerd op interface, bestemmingsprefix en next hop; alleen on-link-regels met `MIB_IPPROTO_NETMGMT` worden geïnstalleerd en verwijderd.
- Bij het verwijderen van een route worden alleen de bestemmingsprefixen uit de momentopname opgegeven, om te voorkomen dat regels die na `open` door andere processen zijn aangemaakt per ongeluk worden verwijderd.
- Regels die het systeem automatisch voor interfaceadressen aanmaakt, worden niet overschreven of verwijderd.
- Windows forward-regels hebben geen veld voor voorkeursbron; `pref_src` speelt alleen mee in het cacheverschil; op conflicterende regels wordt de metric teruggeschreven naar de gevraagde waarde.

## Gebruik

Openen volgens de standaard zoekvolgorde:

```rust
use itun_win::{WinTunCtl, WinTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(WinTunCtl, Vec<WinTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = itun_win::open(cfg)?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue_li))
}
```

Geef het DLL-pad op:

```rust
use std::path::Path;

use itun_trait::TunCfg;

fn open_with_dll(cfg: &TunCfg, dll: &Path) -> Result<(), Box<dyn std::error::Error>> {
  // Retourneert LibLoad wanneer het pad niet bestaat of de bibliotheek niet kan worden geladen.
  let (_ctl, _queue_li) = itun_win::open_with_dll(cfg, dll)?;
  Ok(())
}
```

Verzenden en ontvangen werken hetzelfde als bij andere backends:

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

## Machtigingen en uitrol

Het maken of openen van een Wintun-adapter en het configureren van interface- en IP Helper-adressen/routes vereisen beheerdersrechten.

`wintun.dll` moet samen met het programma worden uitgerold; bij een laadfout wordt `Error::LibLoad` geretourneerd, bij een ontbrekend entrypoint `Error::Symbol`. Bij onvoldoende rechten wordt de Win32-status omgezet naar `TunError::PermissionDenied`.

De crate verhoogt de rechten niet zelf en verwijdert het stuurprogrammapakket niet: het Wintun-stuurprogramma is een gedeelde bron op machineniveau en wordt beheerd door de partij die de uitrol beheert.

## Interface

### `itun_win::open`

Laadt Wintun volgens de standaard zoekvolgorde, opent of maakt de adapter, start de sessie en retourneert `(WinTunCtl, Vec<WinTunQueue>)`. Retourneert een fout wanneer de configuratie ongeldig is, de geometrie niet in een poolblok past, het laden van de bibliotheek mislukt of een Win32-aanroep mislukt.

### `itun_win::open_with_dll`

Zelfde als `open`, maar laadt de DLL vanaf een expliciet pad; retourneert `LibLoad` als het pad niet beschikbaar is.

### `DLL_ENV`

Naam van de omgevingsvariabele die het DLL-pad overschrijft; de waarde is `ITUN_WINTUN_DLL`.

### `WinTunQueue`

Implementeert `TunQueue<Batch = PktBatch>`; `queue_idx` is altijd 0. Ontvangen kopieert naar poolpakketten; verzenden splitst pakketten en schrijft ze naar de gedeelde ring.

### `WinTunCtl`

Implementeert `TunCtl` en biedt `name`, `if_idx`, `mtu`, `set_mtu`, toevoegen/verwijderen en teruglezen van adressen en routes. De MTU mag niet hoger zijn dan de waarde bij openen; het verwijderen van een niet-bestaand adres of niet-bestaande route wordt als geslaagd beschouwd.

## Afhankelijkheden

- [itun_trait](https://crates.io/crates/itun_trait): typen voor wachtrijen, besturingsvlak en adressen.
- [itun_pkt](https://crates.io/crates/itun_pkt): pool, IPv6-parsering en `wire_ready`-segmentatie.
- [hio](https://atomgit.com/net3/hio): IOCP-wachtpakketbrug geleverd door de `watch`-feature.
- [windows-sys](https://crates.io/crates/windows-sys): laden van Wintun en IP Helper-aanroepen.

## Details van de prestatie-evaluatie

${ ./bench/detail.md }
