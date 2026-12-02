# itun_mac

macOS `utun` batchvector I/O en native BSD-controlebackend.

Via `recvmsg_x` / `sendmsg_x` van XNU verplaatst één systeemcall maximaal 64 pakketten, waarbij twee `iovec`-segmenten de 4-byte protocolfamiliekop van de IPv6-belasting scheiden; het ontvangstpad verplaatst de belasting niet en nulvult deze ook niet.

Het controlevlak gebruikt rechtstreeks BSD `ioctl` en `PF_ROUTE`-routeberichten, zonder `ifconfig`- of `route`-processen te starten.

## Prestatietest

${ ./bench.md }

## Kernfuncties

### Batch I/O

Eén `utun`-controlesocket is één wachtrij, ongeacht het aantal geconfigureerde wachtrijen; voor multicore verspreidt de bovenliggende laag per stroomhash over één wachtrij.

`MacTunQueue` detecteert bij het openen de private symbolen `recvmsg_x` en `sendmsg_x`:

- Als de symbolen beschikbaar zijn, verplaatst één aanroep maximaal 64 pakketten.
- Als de sandbox de symbolen verbergt, valt het automatisch terug op één `recvmsg` / `sendmsg` per pakket.

Ontvangstsloten pre-alloceren poolpakketten; de tweede iovec wijst direct naar de pakketbelasting, de eerste naar het 4-byte protocolfamilie-scratchgebied. Na het schrijven door de kernel wordt alleen de daadwerkelijke lengte doorgegeven — geen kopie, geen nulvullen.

Bij het zenden herstelt elke slot de IPv6-familieteken en wordt er met twee iovec-segmenten gezonden; een ontvangstronde overschrijft deze scratchsloten, dus elke zending schrijft ze opnieuw.

Een lege wachtrij wordt opgeschort via de kqueue-klaar-wacht van `hio`; een wachtrij die zojuist pakketten heeft ontvangen, probeert eerst een paar onmiddellijke herhaallocaties voordat ze wordt opgeschort. Zonder de `hio`-runtime wordt `NotSupported` teruggegeven.

De framegrootte die een ontvangstslot kan bevatten wordt bepaald door het poolblok minus kop- en staalreserves, dus `mtu_bound` kan kleiner zijn dan de blokmaat; frames die de grens overschrijden worden niet ontvangen.

### Controlevlak

`MacTunCtl` beheert interface op/af, MTU, IPv6-adressen en routes:

- Interfacevlaggen en MTU lopen via `SIOCGIFFLAGS` / `SIOCSIFMTU`.
- Adressen lopen via `SIOCAIFADDR_IN6` / `SIOCDIFADDR_IN6`, met `IN6_IFF_NODAD` bij toevoegen.
- Routes lopen via `RTM_ADD` / `RTM_DELETE` op de `PF_ROUTE`-socket.

Bij het wijzigen van een adresvoorvoegsel wordt eerst de oude vorm verwijderd en daarna een nieuwe toegevoegd, omdat Darwin een tweede alias accepteert maar het oude masker behoudt. Een adres verwijderen herschrijft de kernelrouteregel niet, maar wist alleen de eraan vastgezette bijvoorkeurgewens bron in de snapshot: de kernel behoudt de regel en laat het systeem een ander bronadres kiezen; herschrijven zou de route juist kunnen verwijderen.

Bij het wijzigen van een adresvoorvoegsel wordt de eraan vastgezette route eerst vastgepakt en na het herstellen van het adres opnieuw geïnstalleerd:

- Verwijderen mislukt: de snapshot wordt gewijzigd naar een bronloze vorm.
- Verwijderen geslaagd maar opnieuw toevoegen met bron mislukt: zo mogelijk een bronloze route opnieuw toevoegen om een bestemmings-zwart gat te vermijden; pas als ook deze terugval mislukt, wordt de entry uit de snapshot verwijderd.

De routesnapshot behoudt per bestemmingsvoorvoegsel slechts één entry, omdat de routesocket matcht op bestemming plus masker. `EEXIST` bij toevoegen betekent dat er al een route die het voorvoegsel bezit, maar het is niet gegarandeerd dat deze door dit handle is geïnstalleerd, dus wordt het niet in de snapshot opgenomen; bij verwijderen worden alleen de in de snapshot vastgelegde bestemmingen doorgestuurd, om per ongeluk de eigen routes van de host niet te verwijderen.

## Gebruik

`utun`-eenheidsnamen worden door de kernel toegekend, dus eerst de wachtrij openen om de naam te krijgen, en daarna de naam, MTU en de bovengrens die de wachtrij kan verwerken aan het controlevlak doorgeven:

```rust
use itun_mac::{MacTunCtl, MacTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(MacTunCtl, MacTunQueue), Box<dyn std::error::Error>> {
  let queue = MacTunQueue::open(cfg)?;
  // Het controlevlak past MTU toe en zet de interface aan.
  let mut ctl = MacTunCtl::open(queue.name(), cfg.mtu, queue.mtu_bound())?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue))
}
```

Pakketten I/O is consistent met de andere backends:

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

## Rechten

Het aanmaken van een `utun`-controlesocket, wijzigen van interfacevlaggen en MTU, en toevoegen/verwijderen van adressen en routes vereisen allemaal root-rechten.

Bij onvoldoende rechten wordt de fout afgebeeld op `TunError::PermissionDenied`. De crate verhoogt de rechten niet zelf; als er als systeemdienst moet worden gedraaid of escalatie nodig is, kan de `hot`-feature van `itun` in combinatie met [elev](https://crates.io/crates/elev) worden gebruikt.

## Interface

### `MacTunQueue::open`

Opent een `utun`-wachtrij volgens `TunCfg`. Een lege naam of `utun` laat de kernel een eenheid toekennen; `utun<N>` vraagt om een specifieke eenheid. Geeft een fout als de configuratie ongeldig is, de ontvangstgeometrie niet in het poolblok past, of de socket-instelling faalt; een mislukte bufferafstemming beïnvloedt het openen niet.

### `MacTunQueue::name`

Geeft de door de kernel toegewezen interfacenaam terug.

### `MacTunQueue::mtu_bound`

Geeft de maximale MTU terug die gegeven het huidige poolblok en de reserves kan worden ontvangen. Het controlevlak gebruikt dit om MTU's te weigeren die bij ontvangst zouden worden afgekapt.

### `MacTunCtl::open`

Opent het controlevlak, past MTU toe en zet de interface aan. `max_mtu` wordt doorgaans doorgegeven als `queue.mtu_bound()`; MTU onder het IPv6-minimum geeft `InvalidMtu` terug, boven de bovengrens geeft `NoSpace`.

### `TunCtl`-implementatie van `MacTunCtl`

Biedt `name`, `if_idx`, `mtu`, `set_mtu`, adres- en route-toevoeging/verwijdering en teruglezen. Adres- en routeverwijdering zijn beide idempotent; routes matchen op bestemming.

## Afhankelijkheden

- [itun_trait](https://crates.io/crates/itun_trait): wachtrijen, controlevlak en addresstypen.
- [itun_pkt](https://crates.io/crates/itun_pkt): pool, IPv6-parsing, controlesommen en fragmentatie.
- [hio](https://atomgit.com/net3/hio): kqueue-klaar-wacht aangeboden door de `watch`-feature.
- [libc](https://crates.io/crates/libc): Darwin-controlesocket, ioctl en routeberichten.

## Prestatietestdetails

${ ./bench/detail.md }
