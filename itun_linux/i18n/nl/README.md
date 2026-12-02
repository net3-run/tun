# itun_linux

Native Linux-TUN-backend met multiqueue-ondersteuning en offloadversnelling.

Via `IFF_MULTI_QUEUE` wordt elke kern aan een eigen wachtrijdescriptor gekoppeld, via `IFF_VNET_HDR` wordt de virtio-offloadheader ter plaatse in de gereserveerde ruimte vóór het pakket gelezen en geschreven, en via native `AF_NETLINK` worden IPv6-adressen en routes beheerd.

Geschikt voor het bouwen van overlaynetwerken of forwardingprogramma's op Linux die exclusieve wachtrijen per kern, GSO/GRO-offload en een lage overhead van systeemaanroepen vereisen.

## Prestatiebenchmarks

${ ./bench.md }

## Kernmogelijkheden

### Apparaat en wachtrijen

`LinuxTun::open` maakt een TUN-interface aan en retourneert een besturingshandle en het geconfigureerde aantal geopende wachtrijen. De eerste wachtrij maakt de interface aan en de kernel wijst de naam toe; de overige wachtrijen worden aan dezelfde interface gekoppeld. Het maximum is 256 wachtrijen.

Bij ingeschakelde `vnet_hdr` leest en schrijft elke wachtrij een `virtio_net_hdr` van 10 bytes in de gereserveerde ruimte vóór het pakket. De headerreservering moet minimaal 10 bytes bedragen.

Bij het openen van het apparaat worden offloadmogelijkheden onderhandeld:

- Er worden `TUN_F_CSUM`, `TUN_F_TSO6` en `TUN_F_USO6` aangevraagd.
- Als een oudere kernel `TUN_F_USO6` weigert, wordt teruggevallen op alleen TCP-offload en kan het apparaat nog steeds normaal worden geopend; `LinuxTunCtl::udp_gso` meldt of UDP-segmentatie-offload beschikbaar is.
- Bij uitgeschakelde `vnet_hdr` wordt het offloadmasker op apparaatniveau gewist, zodat een persistente interface niet de configuratie van het vorige proces blijft gebruiken.

Bij het openen wordt met `RTM_NEWLINK` + `IFLA_GSO_MAX_SIZE` de aggregatielimiet van het apparaat beperkt tot “poolblok − headerreservering − staartreservering”, om te voorkomen dat er na het lezen van een aggregaat van bijna 64 KiB geen geschikt poolblok beschikbaar is. Als een oudere kernel dit attribuut niet accepteert, wordt het overgeslagen; alleen één aggregaat dat uiterst dicht bij de limiet ligt, gaat dan verloren, zonder gevolgen voor het openen.

### Pakketontvangst

Wachtrijdescriptors worden geopend met `O_NONBLOCK`. Bij elke ontvangst wordt één niet-blokkerende leespoging gedaan. Een lege wachtrij geeft de descriptor aan `wait_raw_fd` van `hio`; zodra deze gereed is, wordt opnieuw gelezen, zonder actief te pollen.

Bij ingeschakelde `vnet_hdr` wordt een `readv` met twee segmenten gebruikt: het eerste segment leest rechtstreeks in de gereserveerde ruimte vóór het pakket en het tweede is gekoppeld aan een herbruikbare overloopbuffer van 64 KiB. Een GSO-superpakket dat groter is dan de eerste iovec, wordt slechts één keer naar een voldoende groot poolblok gekopieerd en daarna normaal aangeboden.

Na ontvangst van een pakket:

- De virtio-header wordt gedecodeerd en de framing van 10 bytes wordt verwijderd; pakketten met onparseerbare framing worden direct verworpen.
- Pakketten met een GSO-descriptor worden volgens de geometrie van de wachtrij opgesplitst in gewone segmenten; als dit mislukt, worden de reeds toegevoegde segmenten teruggedraaid.
- Voor pakketten met `needs_csum` wordt de checksum ter plaatse aangevuld en wordt de markering gewist.
- Op basis van het bestemmingsadres worden link-local- en multicastpakketten gefilterd, waarna de flowhash wordt berekend.

Wachtrijen die zojuist pakketten hebben ontvangen, voeren nog enkele onmiddellijke nieuwe pogingen uit voordat ze in wachtstand gaan, om één scheduler-roundtrip per batch te besparen; inactieve wachtrijen gaan al na de eerste lege leespoging in wachtstand.

Zonder een `hio`-runtime retourneert de wachtrij `NotSupported`, zonder panic.

### Pakketverzending

Als `vnet_hdr` niet is ingeschakeld, herschrijft `wire_ready` eerst GSO-pakketten en pakketten waarvan de checksum nog moet worden aangevuld tot gewone pakketten die direct op het netwerk kunnen worden verzonden.

Bij ingeschakelde `vnet_hdr`:

- Eerst worden ongeldige descriptors verwijderd die de kernel zou weigeren, zodat één pakket niet de hele schrijfronde laat mislukken.
- Bij ten minste twee pakketten in een batch worden pakketten uit dezelfde flow samengevoegd; kleine segmenten vormen een superpakket dat de kernel in één keer segmenteert.
- UDP-samenvoeging wordt alleen ingeschakeld nadat `TUN_F_USO6` succesvol is onderhandeld.
- Voor elk pakket wordt `writev` uitgevoerd met een vast toegewezen scratchheader van 10 bytes; het oorspronkelijke pakket wordt niet gewijzigd.

Bij `EAGAIN` tijdens het verzenden wordt in wachtstand gegaan totdat schrijven weer mogelijk is. Een korte schrijfactie betekent dat een deel van de bytes al op het netwerk is verzonden; dat pakket wordt samen met de fout verworpen en niet opnieuw geprobeerd.

### Besturingsvlak

`LinuxTunCtl` voegt via native `AF_NETLINK` IPv6-adressen en statische routes toe en verwijdert deze, zonder `ip` of `ifconfig` aan te roepen.

- Bij het toevoegen van een adres wordt `IFA_F_NODAD` ingeschakeld, zodat de vertraging door de detectie van dubbele adressen wordt overgeslagen.
- Adres- en routesnapshots worden vernieuwd bij het openen, bij het activeren en deactiveren van de interface en bij prefixconflicten. Voor gewone toevoegingen wordt de administratie bijgewerkt zodra de kernel ze bevestigt. Na het verwijderen van een adres wordt de routesnapshot opnieuw gelezen, omdat de kernel tegelijkertijd de voorkeursbron van vastgepinde routes wist.
- Per adres wordt slechts één prefix bewaard. Bij een andere prefix voor hetzelfde adres wordt de oude vermelding eerst verwijderd en daarna opnieuw toegevoegd; de verwijdering wist de voorkeursbron van vastgepinde routes.
- metric `0` wordt genormaliseerd naar de standaard kernelprioriteit `1024`.
- Er worden alleen routes verwijderd die in de snapshot zijn vastgelegd; routes naar dezelfde bestemming die door het systeem of andere processen zijn aangemaakt, worden niet per ongeluk verwijderd.
- Bij het uitschakelen van offload wordt het apparaatmasker gewist.

## Gebruik

```rust
use itun_linux::{LinuxTun, LinuxTunQueue};
use itun_pkt::{PktBatch, PktPool};
use itun_trait::{TunCfg, TunCtl, TunQueue};

fn open(cfg: &TunCfg) -> Result<(itun_linux::LinuxTunCtl, Vec<LinuxTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = LinuxTun::open(cfg)?;
  // Adressen en routes worden pas van kracht nadat de interface up is.
  ctl.set_up(true)?;
  if !ctl.udp_gso() {
    // Als de kernel geen UDP-segmentatie-offload heeft onderhandeld, voegt de verzendzijde geen UDP-datagrammen samen.
  }
  Ok((ctl, queue_li))
}

async fn serve(queue: &mut LinuxTunQueue, batch: &mut PktBatch) -> itun_trait::Result<()> {
  // Elke wachtrij moet aan een eigen kern worden gekoppeld; hier wordt alleen de ontvangstaanroep voor één wachtrij gedemonstreerd.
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

Adressen en routes toevoegen en verwijderen via het besturingsvlak:

```rust
use itun_trait::{Ipv6Cidr, Ipv6Route, TunCtl};

fn configure(ctl: &mut impl TunCtl) -> itun_trait::Result<()> {
  let cidr: Ipv6Cidr = "fd00::1/64".parse()?;
  ctl.add_addr(cidr)?;
  // De voorkeursbron moet een adres zijn dat al op deze interface is gedeclareerd.
  ctl.add_route(Ipv6Route::new("fd00:1::/64".parse()?, Some(cidr.addr()), 100))?;
  Ok(())
}
```

## Rechten

Voor het openen van `/dev/net/tun`, het aanroepen van `TUNSETIFF`, het wijzigen van de MTU en vlaggen van de interface en het toevoegen en verwijderen van adressen en routes via netlink is `CAP_NET_ADMIN` vereist; het programma wordt doorgaans als root uitgevoerd.

Bij onvoldoende rechten worden besturingssysteemfouten omgezet in `TunError::PermissionDenied`. De crate verleent zichzelf geen extra rechten; voor privilege-escalatie of uitvoering als service kan [elev](https://crates.io/crates/elev) worden gebruikt in combinatie met de `hot`-feature van `itun`.

## Interface

### `LinuxTun::open`

Maakt een apparaat aan en retourneert `(LinuxTunCtl, Vec<LinuxTunQueue>)`. Retourneert een fout bij een ongeldige configuratie, meer dan 256 wachtrijen, onvoldoende headerreservering voor de virtio-header, een geometrie die groter is dan het poolblok of een mislukte systeemaanroep van het besturingssysteem.

### `LinuxTunQueue`

Implementeert `TunQueue<Batch = PktBatch>` en biedt `queue_idx`, `recv_batch` en `send_batch`. Elke wachtrij moet aan een afzonderlijke kern worden gekoppeld.

### `LinuxTunCtl::set_up`

Schakelt met `SIOCGIFFLAGS` / `SIOCSIFFLAGS` alleen `IFF_UP` om, behoudt de overige vlaggen en vernieuwt de adres- en routesnapshots.

### `LinuxTunCtl::udp_gso`

Rapporteert of het apparaat `TUN_F_USO6` accepteert. Alleen als dit waar is, voegt de verzendzijde UDP-segmenten samen.

### Implementatie van `TunCtl` voor `LinuxTunCtl`

Biedt `name`, `if_idx`, `mtu`, `set_mtu`, `add_addr`, `del_addr`, `addr_li`, `add_route`, `del_route`, `route_li` en `norm_route`. De MTU mag niet hoger zijn dan de waarde bij het openen. Adressen en routes worden bij het verwijderen op apparaatidentiteit gematcht; als ze niet meer bestaan, wordt dit als geslaagd beschouwd.

## Afhankelijkheden

- [itun_trait](https://crates.io/crates/itun_trait): wachtrijen, besturingsvlak en adrestypen.
- [itun_pkt](https://crates.io/crates/itun_pkt): pools, IPv6-parsing, checksums en GRO/GSO.
- [hio](https://atomgit.com/net3/hio): wachten op gereedheid van bestandsdescriptors via de `watch`-feature.
- [libc](https://crates.io/crates/libc): TUN-ioctl- en netlink-systeemaanroepen.

## Benchmarkdetails

${ ./bench/detail.md }
