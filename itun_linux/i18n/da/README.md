# itun_linux

Linux-native TUN-backend med multi-queue og offload-accelerering.

Via `IFF_MULTI_QUEUEeducer` bindes en uafhængig kødeskriptor til hver kerne; via `IFF_VNET_HDR` læses og skrives virtio-offload-header in-place i pakkehovedets reserverede område; og via native `AF_NETLINK` administreres IPv6-adresser og ruter.

Velegnet til at bygge overlay-netværk eller videresendelsesprogrammer på Linux med dedikerede køer pr. kerne, hvor der er behov for GSO/GRO-offload og lav systemkaldsoverhead.

## Ydelsesmåling

${ ./bench.md }

## Centrale egenskaber

### Enhed og køer

`LinuxTun::open` opretter et TUN-interface og returnerer et kontrolhåndtag samt det konfigurerede antal åbnede køer. Den første kø opretter interfacet og får navnet tildelt af kernen; de øvrige køer tilknyttes samme interface. Maksimalt antal køer er 256.

Når `vnet_hdr` er aktiveret, læser og skriver hver kø en 10-byte `virtio_net_hdr` i pakkehovedets reserverede område; headerreservationen skal være mindst 10 byte.

Ved åbning af enheden forhandles offload-kapaciteter:

- Der anmodes om `TUN_F_CSUM`, `TUN_F_TSO6` og `TUN_F_USO6`.
- Hvis en ældre kerne afviser `TUN_F_USO6`, falder man tilbage til kun TCP-offload, og enheden kan stadig åbnes normalt; `LinuxTunCtl::udp_gso` rapporterer, om UDP-segmentoffload er tilgængelig.
- Når `vnet_hdr` deaktiveres, nulstilles enhedens offload-maske, så en persistent interface ikke genbruger konfigurationen fra en tidligere proces.

Ved åbning bruges `RTM_NEWLINK` + `IFLA_GSO_MAX_SIZE` til at sænke enhedens aggregationsgrænse til “poolblok − headerreservation − tailreservation”, så en aggregation tæt på 64 KiB ikke læses uden en bærende blok. Hvis en ældre kerne ikke accepterer denne attribut, springes den over; kun én aggregation meget tæt på grænsen går tabt, og åbningen påvirkes ikke.

### Pakkemodtagelse

Kødeskriptorer åbnes med `O_NONBLOCK`. Ved hver pakkemodtagelse forsøges ét ikke-blokerende læs; en tom kø giver deskriptoren til `hio`s `wait_raw_fd`, læser igen, når den er klar, og undgår busy-polling.

Når `vnet_hdr` er aktiveret, bruges et to-delt `readv`: første del læses direkte ind i pakkehovedets reserverede område, anden del går til en genanvendelig 64 KiB-overløbsbuffer. GSO-superpakker, der overskrider den første iovec, kopieres kun én gang til en poolblok, der kan rumme dem, og indsendes derefter normalt.

Efter modtagelse af en pakke:

- Afkod virtio-headeren, og fjern 10-byte-rammen; rammer, der ikke kan fortolkes, kasseres direkte.
- Pakker med GSO-deskriptorer opdeles efter køgeometrien i almindelige segmenter; hvis opdelingen mislykkes, rulles de allerede tilføjede segmenter tilbage.
- For pakker med `needs_csum` færdiggøres kontrolsummen på stedet, og flaget ryddes.
- Der filtreres efter destinationsadresse for link-local/multicast, og derefter beregnes flow-hashen.

Køer, der netop har modtaget en pakke, foretager et par ekstra øjeblikkelige genforsøg og går derefter i dvale og venter, hvilket sparer en scheduleringsrunde pr. batch; ledige køer går i dvale efter det første tomme læs.

Uden en `hio`-runtime returnerer køen `NotSupported` i stedet for at udløse panic.

### Pakkeafsendelse

Når `vnet_hdr` ikke er aktiveret, bruges først `wire_ready` til at omskrive GSO-pakker og pakker med afventende kontrolsum til almindelige pakker, der kan sendes direkte på nettet.

Når `vnet_hdr` er aktiveret:

- Først fjernes dårlige deskriptorer, som kernen vil afvise, så én pakke ikke får en hel skriveomgang til at mislykkes.
- Når der er mindst to pakker i en batch, foretages sammenslægning for samme flow; små segmenter sammensættes til en superpakke, som kernen segmenterer én gang.
- UDP-sammenslægning aktiveres kun, når `TUN_F_USO6` er forhandlet med succes.
- For hver pakke bruges en vedvarende 10-byte scratch-header til `writev`, uden at den oprindelige pakke ændres.

Ved `EAGAIN` under afsendelse suspenderes der og ventes på skriveberedskab. En kort skrivning betyder, at nogle bytes allerede er sendt på nettet; pakken kasseres sammen med fejlen og forsøges ikke igen.

### Kontrolplan

`LinuxTunCtl` tilføjer og fjerner IPv6-adresser og statiske ruter via native `AF_NETLINK` uden at kalde `ip` eller `ifconfig`.

- Når der injiceres adresser, aktiveres `IFA_F_NODAD`, så forsinkelsen fra detektion af duplikatadresser springes over.
- Adresse- og routesnapshots opdateres ved åbning, når interfacet aktiveres/deaktiveres, og ved præfikskonflikter; almindelige tilføjelser bogføres efter kernens bekræftelse, og efter sletning af en adresse genlæses routesnapshotet, fordi kernen samtidig frigør den foretrukne kilde, der er pinnet til ruten.
- Der bevares kun ét præfiks pr. adresse; et andet præfiks på samme adresse slettes først og tilføjes derefter, og sletningen fjerner den foretrukne kilde, der er pinnet til ruten.
- metric `0` normaliseres til kernens standardprioritet `1024`.
- Kun ruter, der er registreret i snapshotet, slettes; ruter med samme destination, som er oprettet af systemet eller andre processer, slettes ikke ved en fejl.
- Når offload deaktiveres, nulstilles enhedsmasken.

## Brug

```rust
use itun_linux::{LinuxTun, LinuxTunQueue};
use itun_pkt::{PktBatch, PktPool};
use itun_trait::{TunCfg, TunCtl, TunQueue};

fn open(cfg: &TunCfg) -> Result<(itun_linux::LinuxTunCtl, Vec<LinuxTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = LinuxTun::open(cfg)?;
  // Adresser og ruter træder først i kraft, når interfacet er i up-tilstand.
  ctl.set_up(true)?;
  if !ctl.udp_gso() {
    // Hvis kernen ikke har forhandlet UDP-segmentoffload, sammenslår afsendelsessiden ikke UDP-datagrammer.
  }
  Ok((ctl, queue_li))
}

async fn serve(queue: &mut LinuxTunQueue, batch: &mut PktBatch) -> itun_trait::Result<()> {
  // Hver kø bør bindes til sin egen kerne; her vises kun modtagelseskaldet for en enkelt kø.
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

Kontrolplan: tilføj og fjern adresser og ruter:

```rust
use itun_trait::{Ipv6Cidr, Ipv6Route, TunCtl};

fn configure(ctl: &mut impl TunCtl) -> itun_trait::Result<()> {
  let cidr: Ipv6Cidr = "fd00::1/64".parse()?;
  ctl.add_addr(cidr)?;
  // Den foretrukne kilde skal være en adresse, der allerede er erklæret på dette interface.
  ctl.add_route(Ipv6Route::new("fd00:1::/64".parse()?, Some(cidr.addr()), 100))?;
  Ok(())
}
```

## Rettigheder

Åbning af `/dev/net/tun`, `TUNSETIFF`, ændring af interface-MTU og interface-flag samt tilføjelse/fjernelse af adresser og ruter via netlink kræver `CAP_NET_ADMIN` og køres normalt som root.

Ved utilstrækkelige rettigheder mapper operativsystemfejlen til `TunError::PermissionDenied`. Crate'et hæver ikke rettigheder selv; hvis der er behov for rettighedsforhøjelse eller servicebaseret kørsel, kan [elev](https://crates.io/crates/elev) bruges sammen med `itun`s `hot`-feature.

## Interface

### `LinuxTun::open`

Opretter en enhed og returnerer `(LinuxTunCtl, Vec<LinuxTunQueue>)`. Der returneres en fejl, hvis konfigurationen er ugyldig, antallet af køer overstiger 256, headerreservationen ikke kan rumme virtio-headeren, geometrien overstiger poolblokken, eller et OS-kald mislykkes.

### `LinuxTunQueue`

Implementerer `TunQueue<Batch = PktBatch>` og tilbyder `queue_idx`, `recv_batch`, `send_batch`. Køerne bør hver bindes til en separat kerne.

### `LinuxTunCtl::set_up`

Bruger `SIOCGIFFLAGS` / `SIOCSIFFLAGS` til kun at skifte `IFF_UP`, bevare øvrige flag og opdatere adresse- og routesnapshots.

### `LinuxTunCtl::udp_gso`

Rapporterer, om enheden accepterer `TUN_F_USO6`. Kun når dette er sandt, sammenslår afsendelsessiden UDP-segmenter.

### `TunCtl`-implementering for `LinuxTunCtl`

Tilbyder `name`, `if_idx`, `mtu`, `set_mtu`, `add_addr`, `del_addr`, `addr_li`, `add_route`, `del_route`, `route_li`, `norm_route`. MTU kan ikke være højere end værdien ved åbning; sletning af adresser og ruter matches efter enhedsidentitet, og hvis de ikke længere findes, betragtes det som succes.

## Afhængigheder

- [itun_trait](https://crates.io/crates/itun_trait): køer, kontrolplan og adressetyper.
- [itun_pkt](https://crates.io/crates/itun_pkt): pools, IPv6-parsning, kontrolsummer og GRO/GSO.
- [hio](https://atomgit.com/net3/hio): afventning af filbeskrivelsesberedskab via `watch`-featuren.
- [libc](https://crates.io/crates/libc): TUN ioctl og netlink-systemkald.

## Detaljer for ydelsesmåling

${ ./bench/detail.md }
