# itun_trait

De contractlaag voor het dataplane- en controlplane van een pure IPv6-virtuele netwerkadapter.

Platformbackends, pakketverwerking- engines en bovenliggende virtuele netwerken zijn uitsluitend afhankelijk van de hier gedefinieerde typen en traits, zodat elke laag slechts één keer hoeft te worden geïmplementeerd en zich geen zorgen hoeft te maken of de onderliggende implementatie Linux TUN, macOS `utun`, Wintun of een gehegesimuleerd apparaat is.

Deze crate houdt geen apparaten, buffers of runtime vast en schrijft niet voor hoe virtuele netwerken de tegenpartij adresseren.

Alle asynchrone methoden retourneren een kale `impl Future` met een expliciete `use<..>`-captuurlijst, zonder `dyn`, boxed future of `Send`-beperkingen: de runtime bezit per thread een exclusieve core, en een future kan een volledig `!Send`-verwijzing vasthouden.

## Kernfuncties

### Zero-copy pakketten en batches

`TunPkt` behoudt een schrijfbaar segment vóór en ná de payload: de verpakkingskop, de AEAD-nonce en het authenticatielabel worden in-place gelezen en geschreven; de payloadbytes worden niet verplaatst.

`TunBatch` draagt pakketten in aankomstvolgorde en hergebruikt de onderliggende vector; de zendpad roept `alloc_one` rechtstreeks aan om uit de pool waartoe de batch behoort te alloceren, zonder de pool zelf aan te raken.

### Asynchrone wachtrijen

`TunQueue` biedt batchzenden en -ontvangen. Ontvangst wordt toegevoegd aan de door de aanroeper overgedragen batch en retourneert het aantal nieuw toegevoegde items; `Ok(0)` betekent dat er momenteel geen pakketten zijn. Het annuleren van de ontvangst-future moet de batch ongewijzigd laten, omdat de runtime deze in wedloop zet met het stopsignaal.

Zending retourneert het aantal leidende items dat het apparaat daadwerkelijk heeft verwerkt; de overige items blijven voor de volgende ronde. De backend kan pakketten van dezelfde stroom samenvoegen, dus dit getal kan kleiner zijn dan het aantal ingevoerde pakketten. Een mislukte zending kan al deels verwerkt zijn; de aanroeper kan alleen de hele batch verwerpen en mag niet opnieuw proberen, om duplicaten op de lijn te voorkomen.

### Controlplane

`TunCtl` is een synchrone handler op de apparaatcore, `CtlSink` is een asynchrone verzendpoort die op willekeurige cores vastgehouden kan worden, en `CtlCmd` is het gedeelde opdrachtenset: adressen en routes toevoegen of verwijderen, tabelsynchronisatie en MTU-aanpassing.

- Een adres behoudt slechts één prefix; verwijderen werkt op basis van de identiteit van het adres, en een reeds ontbrekende item wordt als succes beschouwd.
- Een beheerde bestemmingsprefix behoudt slechts één route; verwijderen werkt op basis van identiteit, en een reeds ontbrekende route wordt eveneens als succes beschouwd.
- Regels die door het systeem zelf zijn aangemaakt worden niet meegenomen door op snapshots gebaseerde verwijderingen; gewone toevoegingen en verwijderingen wijzigen systeemregels evenmin.
- `sync_addr_li` en `sync_route_li` zijn een full-machine reconciliation: vergelijken op adres of bestemmingsprefix en alleen de afwijkingen doorsturen. Wanneer hetzelfde adres meermaals voorkomt, wint de laatste notatie; een prefixwissel is één verwijdering plus één toevoeging.
- Routevergelijking loopt aan beide kanten door `norm_route`. De standaardimplementatie maskert de bestemmingsprefix naar het netwerkadres en vouwt een niet-gespecificeerde preferred source in `None` op; Linux vouwt daarnaast metric `0` om naar de kernel-standaardprioriteit `1024`, dus `metric: 0` op Linux betekent standaardprioriteit, geen wildcard. De implementatie moet idempotent zijn en moet `add_route`, `del_route` en `route_li` dezelfde vorm laten gebruiken.

### Controlplane-snapshot

`CtlCache` bewaart de geïnstalleerde adressen en routes van een apparaat, zodat `TunCtl::addr_li` en `TunCtl::route_li` niet telkens de kernel hoeven te lezen.

Het onderhoudt alleen de snapshot en de identiteitsregels; systeemcalls, errno-idempotentie en de normalisatievorm per platform blijven bij de backend:

- Een adres behoudt slechts één prefix; verwijderen werkt op basis van de identiteit van het adres en wisst alle prefixvormen van dat adres.
- Standaard behoudt één bestemmingsprefix slechts één route; de beheerde routes op Linux worden gedifferentieerd op bestemmingsprefix plus metric, terwijl macOS, Windows en gesimuleerde apparaten dedupliceren op bestemmingsprefix.
- Bij het overschrijven met de volledige kernel-tabellen worden alleen exacte duplicaten verwijderd; routes met dezelfde bestemming maar verschillende metric in de kernel blijven dus zichtbaar totdat de backend de oude regels verwijdert.
- Na het verwijderen van een adres wordt bij routes die dit adres als preferred source hebben alleen de preferred source gewist; de regel zelf blijft behouden.

### Levenscyclus van virtuele netwerken

`Vnet` schrijft vier fasen voor: mounten, ontvangst, zendpolling en unmounten. De controlhandle wordt per aanroep overgedragen en niet in het netwerk opgeslagen, zodat het netwerk geen handler kan vasthouden die langer leeft dan het apparaat.

De header-reservering, trailer-reservering en MTU die `VnetSpec` declareert, mogen alleen kleiner of gelijk zijn aan de configuratiewaarden van `TunCfg`. De geometrie van de ontvangstbuffer wordt door het apparaat bepaald; `run_pinned` weert bredere declaraties af vóór het openen van het apparaat, en `serve_local` heeft geen `TunCfg` waarmee te vergelijken — de aanroeper is daarvoor verantwoordelijk.

### Pakketmetadata en addrestypen

`PktMeta` is vast gezet op maximaal 16 bytes en draagt de stroomhash, `NetId`, GSO-segmentgrootte, checksumpositie en status. GSO-pakketten kennen drie statussen: geen offload met volledige checksum, geen offload maar checksum in te vullen, en segmentoffload aanwezig; bij offload wordt de checksumslot afgeleid uit het offloadtype, en is `needs_csum` niet meer de autoriteit.

`Ipv6Cidr` behoudt de hostbits zoals bij de constructie, omdat adresdeclaraties ongewijzigd naar de kernel moeten worden doorgestuurd; alleen `network` en `Ipv6Route::masked` behandelen het gemaskeerde netwerk als identiteit. `is_claimable` checkt alleen het adres en weert link-lokaal, multicast, loopback en ongespecificeerde adressen af; de prefixlengte wordt door de aanroeper beoordeeld, en de backend retourneert voor deze declaraties uniform `NotSupported`.

`pref_src` van `Ipv6Route` geldt op Linux en macOS; de forward-regel op Windows mist dit veld en telt alleen mee bij cachecorrecties; `metric` geldt op Linux en Windows, de macOS-routestructuur mist dit veld en telt eveneens alleen mee bij cachecorrecties.

De standaardwaarden van `TunCfg` zijn direct bruikbaar om een single-queue IPv6-adapter te openen: MTU 1500, 128 bytes header-reservering, 32 bytes trailer-reservering, filteren van link-lokaal en multicast-ruis, en `vnet_hdr` ingeschakeld. De naam is beperkt tot 15 bytes met alleen letters, cijfers, `_`, `-`, `.`, en mag niet op een punt of spatie eindigen.

## Minimale implementatie

Implementeer een netwerk dat alleen de ontvangstbatch leegmaakt en bij het mounten één adres declareert:

```rust
use itun_trait::{CtlSink, Result, TunBatch, Vnet};

struct Drop;

impl<B: TunBatch, C: CtlSink> Vnet<B, C> for Drop {
  async fn on_attach(&mut self, ctl: &C) -> Result<()> {
    // Schrijf bij het mounten een virtueel IPv6-adres in; bij een fout wordt deze run afgebroken.
    ctl.add_addr("2001:db8::1/64".parse()?).await
  }

  async fn on_tun_rx(&mut self, batch: &mut B, _ctl: &C) -> Result<()> {
    // De batch wordt hergebruikt; het netwerk moet pakketten zelf kopiëren als het ze wil behouden.
    batch.clear();
    Ok(())
  }

  async fn poll_tun_tx(&mut self, _batch: &mut B, _ctl: &C) -> Result<usize> {
    // Retourneert 0 wanneer er geen pakketten te zenden zijn; de zendpad wacht op de volgende apparaat-event alvorens te pollen.
    Ok(0)
  }
}
```

## Interfaces

### `Vnet`

Het enige ingangspunt voor de levenscyclus van het netwerk. `on_attach` en `on_detach` slagen standaard; `on_tun_rx` en `poll_tun_tx` moeten geïmplementeerd worden. De runtime pollt gelijktijdig ontvangst en `poll_tun_tx`; wanneer ontvangst eerst voltooid is, wordt de zendfuture verworpen. Het netwerk kan daarom pakketten vooraf in de batch plaatsen, maar elk pakket dat al in de batch staat moet individueel zendbaar zijn.

### `VnetSpec`

Declareer de vereiste header-reservering, trailer-reservering en maximale pakketgrootte voor het netwerk. De standaardwaarden komen overeen met `TunCfg`.

### `TunQueue`

Apparaatwachtrij. `recv_batch` mag alleen geannuleerd worden tijdens de fase waarin op pakketten wordt gewacht; `send_batch` biedt geen garantie op annuleringssafeheid en wordt alleen weggegooid bij het opbreken van het apparaat.

### `TunCtl`

Synchrone controlhandler. `apply_cmd` dispatcht `CtlCmd` naar de respectieve methoden; `sync_addr_li` en `sync_route_li` bieden minimale differentiereconciliation; `norm_route` definieert de vorm waarin het apparaat routes bewaart.

### `CtlSink`

Asynchrone controlverzendpoort. `submit` verstuurt een enkele opdracht en wordt voltooid nadat het apparaat deze heeft toegepast; de overige methoden zijn handige wrappers om de gelijknamige operaties van `TunCtl`. Tabelsynchronisatie reconcileert eveneens het volledige apparaat; wanneer meerdere netwerken één apparaat delen, moeten wijzigingen één voor één worden toegevoegd of verwijderd.

### `CtlCache`

Gedeelde adres- en routesnapshot voor backends. `addr_li` / `route_li` retourneren gesorteerde, gedupliceerde readonly-lists; `replace_addr_li` / `replace_route_li` overschrijven met de volledige kernel-tabellen; `record_addr` / `forget_addr` onderhouden één prefix per adresidentiteit, `addr` haalt de eerste vorm van dat adres, `contains_addr` test of een exacte vorm aanwezig is; `record_route` / `forget_route` onderhouden één route per bestemmingsprefix, `record_route_at` / `forget_route_at` staan Linux toe per bestemmingsprefix plus metric te onderhouden; `route_other_metric` zoekt oude regels met dezelfde bestemming maar een andere metric; `clear_pref_src` wist de preferred source van vastgezette routes na het verwijderen van een adres. Systeemcalls en errno-verwerking vallen buiten dit type.

### `CtlCmd`

Enum voor controle-opdrachten: `SetMtu`, `AddAddr`, `DelAddr`, `SyncAddrList`, `AddRoute`, `DelRoute`, `SyncRouteList`.

### `TunPkt`

In-place-bewerkingsinterface voor kop en staart van een enkel pakket. Elke operatie slagt of laat het pakket ongewijzigd: bij onvoldoende reservering wordt `false` of `None` geretourneerd, de payload wordt niet afgeknipt.

### `TunBatch`

Geordende batchcontainer: `push`, `pop`, `slice`, `slice_mut`, `drop_front`, `clear`, `alloc_one`. `drop_front` verwijdert de leidende pakketten die het apparaat al heeft ontvangen.

### `TunCfg`

Apparaatconfiguratie. `validate` controleert vóór het openen de minimale MTU, een niet-nul aantal wachtrijen en de validiteit van de interface-naam; het platform kan waarden die dit type accepteert nog steeds afwijzen, wat door de specifieke backend wordt gemeld.

### `Ipv6Cidr`

Adres met prefixlengte. Ondersteunt `FromStr`: een kaal adres wordt geparsed als `/128`, `addr/prefix` als de bijbehorende prefix; een prefix langer dan 128 retourneert `InvalidCidr`. `is_claimable` bepaalt of het adres kan worden gedecleard.

### `Ipv6Route`

Bestemmingsprefix, preferred source en metric. `masked` masqueert de bestemming naar het netwerkadres en vouwt een niet-gespecificeerde preferred source in `None` op.

### `NetId`

Virtuele-netwerkidentificatie die mee met het pakket in `PktMeta` terechtkomt, zodat de traffic splitter netwerken kan onderscheiden zonder de payload te herbewerken.

### `TunError`

Universele contractfout. De backend mapt besturingssysteem-fouten af naar semantische varianten zoals `PermissionDenied`, `AlreadyExists`, `NotFound`, `NotSupported`, `Closed`; fouten die niet in een categorie vallen blijven `Io`.
