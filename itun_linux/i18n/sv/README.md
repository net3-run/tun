# itun_linux

Inbyggd Linux-multikö- och offload-accelererad TUN-bakände.

Genom `IFF_MULTI_QUEUE` bindes en egen ködeskriptor per kärna, genom `IFF_VNET_HDR` läs- och skrivs virtio-offload-huvudet på plats i paketets reserverade huvudområde, och genom inbyggt `AF_NETLINK` hanteras IPv6-adresser och rutter.

Lämplig för per-kärna-exklusiva köer på Linux, där GSO/GRO-offload och låg systemsamtalskostnad krävs för overlay-nätverk eller forwardningsprogram.

## Prestandamätning

${ ./bench.md }

## Kärnfunktioner

### Enhet och köer

`LinuxTun::open` skapar ett TUN-gränssnitt och returnerar ett kontrollhandtag samt de köer som öppnats enligt konfigurationen. Första kön skapar gränssnittet och kärnan tilldelar namnet; övriga köer kopplas till samma gränssnitt. Maximum antal köer är 256.

Vid aktiverad `vnet_hdr` läs- och skrivs ett 10-byte-långt `virtio_net_hdr` i varje kös reserverade huvudområde. Huvudreserveringen måste vara minst 10 byte.

Vid öppning förhandlas offload-förmågor:

- Anropas `TUN_F_CSUM`, `TUN_F_TSO6` och `TUN_F_USO6`.
- När en äldre kärna avvisar `TUN_F_USO6` ställs det tillbaka till endast TCP-offload; enheten kan fortfarande öppnas normalt. `LinuxTunCtl::udp_gso` rapporterar om UDP-segmenterings-offload är tillgänglig.
- När `vnet_hdr` är inaktiverad nollställs enhetsnivåns offload-mask för att undvika att ett persistent gränssnitt behåller en tidigare process konfiguration.

Vid öppning sätts enhetens aggregationsgräns via `RTM_NEWLINK` + `IFLA_GSO_MAX_SIZE` till "poolblock − huvudreservering − anslutningsspolj", för att undvika att en aggregation nära 64 KiB saknar bärare. Om en äldre kärna inte accepterar egenskapen hoppas den över; bara en aggregation mycket nära gränsen förloras, utan att påverka öppningen.

### Mottagning

Ködeskriptorerna öppnas med `O_NONBLOCK`. Vid varje mottagningsförsök görs ett icke-blockerande läsläsning; tom kö lämnas till `hio` `wait_raw_fd` och läsning försöks igen vid tillgänglighet, ingen tom spolling.

Vid aktiverad `vnet_hdr` används tvåstegs `readv`: första steget läser direkt in i huvudreserveringen, andra steget tar emot i en återanvändbar 64 KiB-överskottspolst. GSO-superpaket som överskrider första iovec kopieras en gång till en poolblock som rymmer det, sedan skickas det normalt.

Efter mottagen paket:

- Virtio-huvudet decodeas och 10-byte-rammen skalas bort; oräkningsbara ramar kassas direkt.
- Paket med GSO-deskriptorer delas upp i vanliga segment enligt köns geometri; vid misslyckad delning rullas tillagda segment tillbaka.
- Paket med `needs_csum` kompletteras med kontrollsumma på plats och markeringen rensas.
- Destinationsadressfiltering för länkslokal/multicast utförs, sedan beräknas flödeshash.

Ett kö som just mottagit paket gör några omedelbara återförsök innan det sätts i väntläge, för att minska en planeringstraff per batch. Inaktivt kö sätts i väntläge efter första tomma läsningen.

Utan `hio`-körsning returnerar kön `NotSupported` och panikeras inte.

### Sändning

När `vnet_hdr` inte är aktiverat omvandlas GSO-paket och paket med ofullständig kontrollsumma till nätverksklara vanliga paket via `wire_ready` först.

När `vnet_hdr` är aktiverat:

- Först tas bort deskriptorer som kärnan skulle avvisa, så att ett enda paket inte får hela skrivomgången att misslyckas.
- Vid minst två paket i en batch görs samesammanslagning; små segment bildas till superpaket som kärnan segmenterar i en gång.
- UDP-sammanslagning aktiveras endast efter lyckad förhandling av `TUN_F_USO6`.
- Varje paket använder en permanent 10-byte scratch-huvud för `writev` och ändrar inte originalet.

Vid `EAGAIN` vid sändning sätts i väntläge till skrivning är redo. Kort skrivning betyder att del av byte redan är ute i nätverket; paketet kassas tillsammans med felet, ingen återförsök.

### Kontrollplan

`LinuxTunCtl` lägger till och tar bort IPv6-adresser och statiska rutter via inbyggt `AF_NETLINK` utan att anropa `ip` eller `ifconfig`.

- Vid adressinjektion aktiveras `IFA_F_NODAD` för att hoppa över duplikatadressdetektering fördröjning.
- Adress- och ruttsnapshot uppdateras vid öppning, gränssnitt uppe/nere och prefixkonflikt. Vanliga tillägg stämmer med kärnans bekräftelse, och efter att en adress tagits bort läses ruttsnapshot om eftersom kärnan åtar spikad ruttens primärkälla samtidigt.
- En adress behåller bara ett prefix; ett annat prefix för samma adress tas bort och läggs till igen, borttag rensar spikad ruttens primärkälla.
- Metric `0` normaliseras till kärnans standardprioritet `1024`.
- Endast rutter som är registrerade i snapshot tas bort; rutter med samma destination som skapats av systemet eller andra processer tas inte bort felaktigt.
- När offload stängs av nollställs enhetsmasken.

## Användning

```rust
use itun_linux::{LinuxTun, LinuxTunQueue};
use itun_pkt::{PktBatch, PktPool};
use itun_trait::{TunCfg, TunCtl, TunQueue};

fn open(cfg: &TunCfg) -> Result<(itun_linux::LinuxTunCtl, Vec<LinuxTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = LinuxTun::open(cfg)?;
  // Adresser och rutter gäller först när gränssnittet är uppe.
  ctl.set_up(true)?;
  if !ctl.udp_gso() {
    // Kärnan har inte förhandlat UDP-segmenterings-offload; sändsidan sammanslår inte UDP-datagram.
  }
  Ok((ctl, queue_li))
}

async fn serve(queue: &mut LinuxTunQueue, batch: &mut PktBatch) -> itun_trait::Result<()> {
  // Varje kö bör bindas till sin egen kärna; här visas bara mottagningsanrop för en enda kö.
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

Kontrollplan lägger till och tar bort adresser och rutter:

```rust
use itun_trait::{Ipv6Cidr, Ipv6Route, TunCtl};

fn configure(ctl: &mut impl TunCtl) -> itun_trait::Result<()> {
  let cidr: Ipv6Cidr = "fd00::1/64".parse()?;
  ctl.add_addr(cidr)?;
  // Primärkällan måste vara en adress som redan är deklarerad på detta gränssnitt.
  ctl.add_route(Ipv6Route::new("fd00:1::/64".parse()?, Some(cidr.addr()), 100))?;
  Ok(())
}
```

## Behörighet

Att öppna `/dev/net/tun`, `TUNSETIFF`, ändra gränssnitt MTU och flaggor samt lägga till/tar bort adresser och rutter via netlink kräver `CAP_NET_ADMIN`; körs vanligtvis som root.

Vid otillräcklig behörighet kartläggs operativsystemet fel som `TunError::PermissionDenied`. Crate höjer inte behörighet själv; vid behov av behörighetsupphöjning eller tjänststyrning kan [elev](https://crates.io/crates/elev) användas tillsammans med `itun` `hot`-egenheten.

## Gränssnitt

### `LinuxTun::open`

Skapar enheten och returnerar `(LinuxTunCtl, Vec<LinuxTunQueue>)`. Fel returneras vid ogiltig konfiguration, fler än 256 köer, huvudreservering rymmer inte virtio-huvud, geometri överskrider poolblock eller operativsystemsanrop misslyckas.

### `LinuxTunQueue`

Implementerar `TunQueue<Batch = PktBatch>` med `queue_idx`, `recv_batch`, `send_batch`. Köer bör vara bundna till egna kärnor.

### `LinuxTunCtl::set_up`

Använder `SIOCGIFFLAGS` / `SIOCSIFFLAGS` för att bara växla `IFF_UP`, behåller övriga flaggor och uppdaterar adress- och ruttsnapshot.

### `LinuxTunCtl::udp_gso`

Rapporterar om enheten accepterar `TUN_F_USO6`. Endast vid sant sammanslå sändsidan UDP-segment.

### `LinuxTunCtl` implementation av `TunCtl`

Tillhandahåller `name`, `if_idx`, `mtu`, `set_mtu`, `add_addr`, `del_addr`, `addr_li`, `add_route`, `del_route`, `route_li`, `norm_route`. MTU kan inte vara högre än vid öppning; adress- och ruttborttag matchas på enhetsidentitet, ej existerande räknas som lyckat.

## Beroenden

- [itun_trait](https://crates.io/crates/itun_trait): Köer, kontrollplan och adresstyper.
- [itun_pkt](https://crates.io/crates/itun_pkt): Pooler, IPv6-tolkning, kontrollsummor och GRO/GSO.
- [hio](https://atomgit.com/net3/hio): Filbeskrivare-tillgänglighetsvänta via `watch`-egenheten.
- [libc](https://crates.io/crates/libc): TUN-ioctl och netlink-systemsamtal.

## Prestandamätning – detaljer

${ ./bench/detail.md }
