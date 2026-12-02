# itun_mac

macOS `utun` massvektorsändning/-mottagning och inbyggd BSD-kontrollbackend.

Via XNUs `recvmsg_x` / `sendmsg_x` överförs upp till 64 datagram i ett enda systemanrop, och två `iovec`-segment separerar 4-bytes protokollickehuvud från IPv6-payload; mottagningsvägen flyttar eller nollställer inte payloaden.

Kontrollplanet använder BSD `ioctl` och `PF_ROUTE`-rutningsmeddelanden direkt, utan att starta `ifconfig`- eller `route`-processer.

## Prestanda

${ ./bench.md }

## Kernförmågor

### Masssändning/-mottagning

En `utun`-kontrollsocket är en kö, oavsett hur många köer som konfigurerats; vid behov av flerkärnighet utför ögret flödesbaserad hashing på en enda kö.

`MacTunQueue` undersöker de privata symbolerna `recvmsg_x` och `sendmsg_x` vid öppning:

- När symbolerna är tillgängliga flyttas upp till 64 paket i ett anrop.
- När sandlåsan döljer symbolerna faller det automatiskt tillbaka till ett `recvmsg` / `sendmsg` per paket.

Mottagningsfack tilldelas i förväg från poolen; det andra iovec:et pekar direkt mot paketets payload och det första mot 4-bytes protokollicke scratch-område. När kärnan är klar med skrivning återspeglas endast faktisk längd – ingen kopiering, ingen nollställning.

Varje sändningsfack återställer IPv6-familjemarkeringen och sänder sedan med två iovec-segment; en mottagningsrunda överskriver dessa scratch-fack, så varje sändning skriver dem om.

En tom kö suspenderas via `hio`-kqueue-klarhetssignal; en kö som netts mottagit paket utför några omedelbara retryer före suspension. Utan `hio`-körtid returneras `NotSupported`.

Den maximala ramlängd en mottagningsfack rymmer bestäms av poolblock minus huvud- och svansreservering, så `mtu_bound` kan vara mindre än blockstorleken; ramar som överskrider gränsen mottas inte.

### Kontrollplanet

`MacTunCtl` hanterar gränssnitt uppe/nere, MTU, IPv6-adresser och rutter:

- Gränssnittsflaggor och MTU går via `SIOCGIFFLAGS` / `SIOCSIFMTU`.
- Addresser går via `SIOCAIFADDR_IN6` / `SIOCDIFADDR_IN6`, med `IN6_IFF_NODAD` vid tillägg.
- Rutter går via `RTM_ADD` / `RTM_DELETE` på en `PF_ROUTE`-socket.

Vid adressprefixbyte tas den gamla formen bort först och sedan tillägs, eftersom Darwin accepterar ett andra alias men behåller den gamla masken. Att ta bort en adress skriver om inte kärnans ruttningspostar – den tar bara bort den fixade föredragna källan i snapshoten; kärnan behåller posten och låter systemet välja en annan källadress, och att skriva om den riskerar istället att ta bort ruttningen.

Vid adressprefixbyte fångas den fixerade ruttningen först, och installeras igen efter att adressen satt tillbaka:

- Borttagning misslyckades: snapshoten uppdateras till en form utan källa.
- Borttagning lyckades men omtillägg med källa misslyckades: bäst möjliga omtillägg av en ruttning utan källa för att undvika destinations-blackhole; endast om denna fallback också misslyckas tas posten bort från snapshoten.

Ruttnings-snapshoten behåller endast en post per destinationsprefix, eftersom ruttningssocketen matchar på destination plus mask. `EEXIST` vid tillägg betyder att en ruttning med prefixet redan finns, men det är inte säkert att den installerades av detta handtag, så den loggas inte i snapshoten; borttagning sänder endast de destinationer som loggats i snapshoten, för att undvika att borttaga värdens egna rutter.

## Användning

`utun`-enhetsnamn tilldelas av kärnan, så först öppnas kön för att få namnet, och sedan lämnas namn, MTU och köns övre gräns till kontrollplanet:

```rust
use itun_mac::{MacTunCtl, MacTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(MacTunCtl, MacTunQueue), Box<dyn std::error::Error>> {
  let queue = MacTunQueue::open(cfg)?;
  // Kontrollplanet tillämpar MTU först och drar upp gränssnittet.
  let mut ctl = MacTunCtl::open(queue.name(), cfg.mtu, queue.mtu_bound())?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue))
}
```

Sändning och mottagning är konsekvent med andra baksändare:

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

## Rättigheter

Att skapa en `utun`-kontrollsocket, modifiera gränssnittsflaggor och MTU, samt tillägga eller ta bort adresser och rutter kräver root-privilegier.

Vid otillräckliga rättigheter mappas felet till `TunError::PermissionDenied`. Craten höjer inte egna privilegier; vid behov av att köra som systemtjänst eller för privilege-höjning kan den kombineras med `itun`-funsionen `hot` och [elev](https://crates.io/crates/elev).

## Gränssnitt

### `MacTunQueue::open`

Öppnar en `utun`-kö enligt `TunCfg`. Tomt namn eller `utun` låter kärnan tilldela enhet, `utun<N>` begär specifik enhet. Fel returneras vid olaglig konfiguration, mottagningsgeometri som inte ryms i poolblock, eller socket-uppställningsfel; buffertjusteringsfel påverkar inte öppningen.

### `MacTunQueue::name`

Returnerar kärnan tilldelat gränssnittsnamn.

### `MacTunQueue::mtu_bound`

Returnerar max MTU som nuvarande poolblock och förreservering kan motta. Kontrollplanet använder detta för att avvisa MTU som skulle klippas vid mottagning.

### `MacTunCtl::open`

Öppnar kontrollplanet, tillämpar MTU och drar upp gränssnittet. `max_mtu` är vanligtvis `queue.mtu_bound()`; MTU under IPv6-minimum returnerar `InvalidMtu`, över övre gräns returnerar `NoSpace`.

### `MacTunCtl`-implementation av `TunCtl`

Erbjuder `name`, `if_idx`, `mtu`, `set_mtu`, adress- och ruttningstillägg/borttagning samt läsläsning. Adress- och ruttningssborttagningar är idempotenta; rutter matchas på destination.

## Beroenden

- [itun_trait](https://crates.io/crates/itun_trait): kö, kontrollplanet och adresstyper.
- [itun_pkt](https://crates.io/crates/itun_pkt): pool, IPv6-parsning, checksumma och segmentering.
- [hio](https://atomgit.com/net3/hio): kqueue-klarhetssignal från `watch`-funsionen.
- [libc](https://crates.io/crates/libc): Darwin kontrollsocket, ioctl och ruttningsmeddelanden.

## Prestanda i detalj

${ ./bench/detail.md }
