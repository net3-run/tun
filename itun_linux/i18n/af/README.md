# itun_linux

Linux se inheemse multi-tou- en offload-versnelde TUN-backend.

Bind 'n afsonderlike tou-beskrywer aan elke kern via `IFF_MULTI_QUEUE`, lees en skryf die virtio-offloadkop in plek in die pakketkop se gereserveerde area via `IFF_VNET_HDR`, en bestuur IPv6-adresse en -roetes via inheemse `AF_NETLINK`.

Geskik vir die bou van overlay-netwerke of aanstuurprogramme op Linux met 'n eksklusiewe tou per kern, wat GSO/GRO-offload en lae stelseloproepkoste vereis.

## Prestasie-evaluering

${ ./bench.md }

## Kernvermoëns

### Toestelle en toue

`LinuxTun::open` skep 'n TUN-koppelvlak en gee 'n beheerhandvatsel terug saam met die toue wat volgens die gekonfigureerde aantal oopgemaak is. Die eerste tou skep die koppelvlak en die kern ken die naam toe; die oorblywende toue word by dieselfde koppelvlak aangeheg; die maksimum aantal toue is 256.

Wanneer `vnet_hdr` geaktiveer is, lees en skryf elke tou 'n 10 grepe `virtio_net_hdr` in die pakketkop se gereserveerde area; die kopreservering moet minstens 10 grepe wees.

Offload-vermoëns word beding wanneer die toestel oopgemaak word:

- Versoek `TUN_F_CSUM`, `TUN_F_TSO6` en `TUN_F_USO6`.
- Val terug na slegs TCP-offload wanneer 'n ouer kern `TUN_F_USO6` weier; die toestel kan steeds normaal oopgemaak word; `LinuxTunCtl::udp_gso` rapporteer of UDP-segmenteringsoffload beskikbaar is.
- Wanneer `vnet_hdr` afgeskakel is, stel die toestelvlak-offloadmasker op nul om te verhoed dat 'n volgehoue koppelvlak die vorige proses se konfigurasie oorneem.

Verminder by opening die toestel se samevoegingsperk met `RTM_NEWLINK` + `IFLA_GSO_MAX_SIZE` tot “poelblok − kopreservering − stertreservering”, om te verhoed dat 'n samevoeging naby 64 KiB ná lees geen draer het nie. As 'n ouer kern hierdie eienskap nie aanvaar nie, slaan dit oor; slegs een samevoeging baie naby die perk gaan verlore, wat nie die oopmaak beïnvloed nie.

### Pakketontvangs

Tou-beskrywers word met `O_NONBLOCK` oopgemaak. Elke pakketontvangs probeer een nie-blokkerende lees; 'n leë tou gee die beskrywer aan `hio` se `wait_raw_fd` oor, lees weer sodra dit gereed is, en doen nie 'n besige poll nie.

Wanneer `vnet_hdr` geaktiveer is, word 'n twee-deel `readv` gebruik: die eerste deel lees direk in die pakketkop se gereserveerde area, die tweede deel koppel aan 'n herbruikbare 64 KiB oorloopbuffer. GSO-superpakkette wat die eerste iovec oorskry, word slegs een keer na 'n poelblok wat dit kan hou gekopieer en dan normaal ingedien.

Nadat 'n pakket ontvang is:

- dekodeer die virtio-kop en stroop die 10-grepe raamwerk af; raamwerke wat nie ontleed kan word nie, word dadelik weggegooi.
- Pakkette met 'n GSO-beskrywer word volgens die tou se geometrie in gewone segmente verdeel; as die verdeling misluk, word segmente wat reeds bygevoeg is teruggerol.
- Pakkette met `needs_csum` kry die kontrolesom in plek voltooi en die vlag word skoongemaak.
- Filtreer volgens bestemmingsadres vir skakel-lokaal/multicast, en bereken dan die stroomhash.

Toue wat pas 'n pakket ontvang het, probeer 'n paar bykomende kere onmiddellik weer en skort dan op om te wag, om een skeduleringsretour per bondel te verminder; 'n ledige tou skort op ná die eerste leë lees.

Sonder `hio`-looptyd gee die tou `NotSupported` terug en veroorsaak nie 'n panic nie.

### Pakketversending

Wanneer `vnet_hdr` nie geaktiveer is nie, herskryf GSO- en pakkette wat nog 'n kontrolesom kort eers met `wire_ready` na gewone pakkette wat direk op die draad kan gaan.

Wanneer `vnet_hdr` geaktiveer is:

- Verwyder eers slegte beskrywers wat die kern sal weier, sodat een pakket nie 'n hele skryfronde laat misluk nie.
- Wanneer daar minstens twee pakkette in 'n bondel is, voeg dieselfde stroom saam; klein segmente word tot 'n superpakket saamgevoeg wat die kern in een keer segmenteer.
- UDP-samevoeging word slegs geaktiveer nadat `TUN_F_USO6` suksesvol beding is.
- Elke pakket gebruik 'n blywende 10-grepe scratch-kop vir `writev`, sonder om die oorspronklike pakket te wysig.

By versending, wanneer `EAGAIN` voorkom, word opgeskort en gewag tot skryf gereed is. 'n Kort skryf dui daarop dat sommige grepe reeds op die draad is; die pakket word saam met die fout weggegooi en nie weer probeer nie.

### Beheervlak

`LinuxTunCtl` voeg IPv6-adresse en statiese roetes by of verwyder dit via inheemse `AF_NETLINK`, sonder om `ip` of `ifconfig` te roep.

- Stel `IFA_F_NODAD` in wanneer 'n adres ingevoeg word, om die vertraging van duplikaatadresbespeuring oor te slaan.
- Adres- en roetesnapshots word by oopmaak, koppelvlak-op/af en voorvoegselbotsings verfris; gewone byvoegings word volgens kernbevestiging geboek; ná die verwydering van 'n adres word die roetesnapshot weer gelees, want die kern maak terselfdertyd die voorkeurbron wat aan die roete vasgepen is, los.
- 'n Adres hou slegs een voorvoegsel; 'n ander voorvoegsel vir dieselfde adres word eers verwyder en dan bygevoeg; die verwydering maak die voorkeurbron wat aan die roete vasgepen is, skoon.
- metric `0` word genormaliseer na die kern se verstekprioriteit `1024`.
- Slegs roetes wat in die snapshot aangeteken is, word verwyder; roetes met dieselfde bestemming wat deur die stelsel of ander prosesse gebou is, word nie per ongeluk uitgevee nie.
- Stel die toestelmasker op nul wanneer offload afgeskakel word.

## Gebruik

```rust
use itun_linux::{LinuxTun, LinuxTunQueue};
use itun_pkt::{PktBatch, PktPool};
use itun_trait::{TunCfg, TunCtl, TunQueue};

fn open(cfg: &TunCfg) -> Result<(itun_linux::LinuxTunCtl, Vec<LinuxTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = LinuxTun::open(cfg)?;
  // Adresse en roetes word eers van krag nadat die koppelvlak in die up-toestand is.
  ctl.set_up(true)?;
  if !ctl.udp_gso() {
    // Die kern het nie UDP-segmenteringsoffload beding nie; die versendingskant sal nie UDP-datagramme saamvoeg nie.
  }
  Ok((ctl, queue_li))
}

async fn serve(queue: &mut LinuxTunQueue, batch: &mut PktBatch) -> itun_trait::Result<()> {
  // Elke tou moet aan sy eie kern gebind word; hier word slegs die ontvangsoproep vir 'n enkele tou gedemonstreer.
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

Beheervlak voeg adresse en roetes by of verwyder dit:

```rust
use itun_trait::{Ipv6Cidr, Ipv6Route, TunCtl};

fn configure(ctl: &mut impl TunCtl) -> itun_trait::Result<()> {
  let cidr: Ipv6Cidr = "fd00::1/64".parse()?;
  ctl.add_addr(cidr)?;
  // Die voorkeurbron moet 'n adres wees wat reeds op hierdie koppelvlak verklaar is.
  ctl.add_route(Ipv6Route::new("fd00:1::/64".parse()?, Some(cidr.addr()), 100))?;
  Ok(())
}
```

## Toestemmings

Om `/dev/net/tun` oop te maak, `TUNSETIFF` uit te voer, die koppelvlak se MTU en vlae te wysig, en adresse en roetes via netlink by te voeg of te verwyder, benodig alles `CAP_NET_ADMIN`; dit word gewoonlik as root uitgevoer.

Wanneer toestemmings ontoereikend is, word die bedryfstelselfout na `TunError::PermissionDenied` gekarteer. Die crate verhoog nie self sy voorregte nie; wanneer voorregverhoging of omskakeling na 'n diens nodig is, kan [elev](https://crates.io/crates/elev) saam met die `hot`-funksie van `itun` gebruik word.

## Koppelvlak

### `LinuxTun::open`

Skep 'n toestel en gee `(LinuxTunCtl, Vec<LinuxTunQueue>)` terug. 'n Fout word teruggegee wanneer die konfigurasie ongeldig is, die aantal toue 256 oorskry, die kopreservering nie die virtio-kop kan huisves nie, die geometrie die poelblok oorskry, of 'n bedryfstelseloproep misluk.

### `LinuxTunQueue`

Implementeer `TunQueue<Batch = PktBatch>` en bied `queue_idx`, `recv_batch` en `send_batch`. Toue moet elkeen aan 'n afsonderlike kern gebind word.

### `LinuxTunCtl::set_up`

Gebruik `SIOCGIFFLAGS` / `SIOCSIFFLAGS` om slegs `IFF_UP` te skakel, ander vlae te behou en adres- en roetesnapshots te verfris.

### `LinuxTunCtl::udp_gso`

Rapporteer of die toestel `TUN_F_USO6` aanvaar. Slegs wanneer dit waar is, voeg die versendingskant UDP-segmente saam.

### Die `TunCtl`-implementering van `LinuxTunCtl`

Bied `name`, `if_idx`, `mtu`, `set_mtu`, `add_addr`, `del_addr`, `addr_li`, `add_route`, `del_route`, `route_li`, `norm_route`. MTU mag nie hoër as die oopmaakwaarde wees nie; adres- en roeteverwydering stem met die toestel se identiteit ooreen, en wat reeds nie bestaan nie, word as sukses beskou.

## Afhanklikhede

- [itun_trait](https://crates.io/crates/itun_trait): tou-, beheervlak- en adrestipes.
- [itun_pkt](https://crates.io/crates/itun_pkt): poele, IPv6-ontleding, kontrolesomme en GRO/GSO.
- [hio](https://atomgit.com/net3/hio): wag op die gereedheid van lêerbeskrywers wat deur die `watch`-funksie voorsien word.
- [libc](https://crates.io/crates/libc): TUN ioctl en netlink-stelseloproepe.

## Prestasie-evaluering-besonderhede

${ ./bench/detail.md }
