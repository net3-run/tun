# itun_linux

Linux-eko ilara-anitzeko eta deskarga bidez azeleratutako TUN atzealde natiboa.

`IFF_MULTI_QUEUE` bidez nukleo bakoitzari ilara-deskriptore independente bat lotzen zaio, `IFF_VNET_HDR` bidez virtio deskarga-goiburua paketearen goiburu-erreserban bertan irakurri eta idazten da, eta `AF_NETLINK` natiboaren bidez IPv6 helbideak eta ibilbideak kudeatzen dira.

Linuxen nukleo bakoitzeko ilara esklusiboak dituzten, GSO/GRO deskarga eta sistema-deien kostu baxua behar dituzten overlay sareak edo birbidaltze-programak eraikitzeko egokia.

## Errendimenduaren ebaluazioa

${ ./bench.md }

## Oinarrizko gaitasunak

### Gailua eta ilarak

`LinuxTun::open`-ek TUN interfaze bat sortzen du, eta kontrol-heldulekua eta konfiguratutako kopuruan irekitako ilarak itzultzen ditu. Lehen ilarak interfazea sortzen du eta kernelak izena esleitzen dio; gainerako ilarak interfaze berari eransten zaizkio. Gehienez 256 ilara onartzen dira.

`vnet_hdr` gaituta dagoenean, ilara bakoitzak 10 byte-ko `virtio_net_hdr` irakurri eta idazten du paketearen goiburu-erreserban, eta goiburu-erreserbak gutxienez 10 byte izan behar ditu.

Gailua irekitzean, deskarga-gaitasunak negoziatzen dira:

- `TUN_F_CSUM`, `TUN_F_TSO6` eta `TUN_F_USO6` eskatzen dira.
- Kernel zaharragoek `TUN_F_USO6` baztertzen dutenean, TCP deskargara bakarrik atzera egiten da eta gailua behar bezala ireki daiteke; `LinuxTunCtl::udp_gso`-k UDP segmentazio-deskarga erabilgarri dagoen jakinarazten du.
- `vnet_hdr` desgaituta dagoenean, gailu-mailako deskarga-maskara zero jartzen da, interfaze iraunkorrak aurreko prozesuaren konfigurazioa erabiltzea saihesteko.

Irekitzean, `RTM_NEWLINK` + `IFLA_GSO_MAX_SIZE` bidez gailuaren agregazio-muga “pool-blokea − goiburu-erreserba − isats-erreserba” baliora murrizten da, 64 KiB-tik gertuko agregazio-irakurketek edukiontzirik ez izatea saihesteko. Kernel zaharragoek atributu hori onartzen ez dutenean saltatzen da; mugatik oso gertuko agregazio bat bakarrik galtzen da, eta irekieran ez du eraginik.

### Paketeak jasotzea

Ilararen deskriptoreak `O_NONBLOCK` moduan irekitzen dira. Jasotze bakoitzean behin irakurketa ez-blokeatzailea saiatzen da; ilara hutsik dagoenean, deskriptorea `hio`-ren `wait_raw_fd`-ri ematen zaio eta prest dagoenean berriro irakurtzen da, errepikakizko kontsultarik egin gabe.

`vnet_hdr` gaituta dagoenean, bi zatiko `readv` erabiltzen da: lehen zatia zuzenean paketearen goiburu-erreserbara irakurtzen da, eta bigarrenak berrerabil daitekeen 64 KiB-ko gainezkatze-bufferrarekin jarraitzen du. Lehen iovec-a gainditzen duen GSO superpaketea behin bakarrik kopiatzen da berai eduki dezakeen pool-bloke batera, eta gero modu arruntean aurkezten da.

Paketea jaso ondoren:

- Virtio goiburua deskodetzen da eta 10 byte-ko markoa kentzen da; analizatu ezin daitezkeen markoak zuzenean baztertzen dira.
- GSO deskriptorea duten paketeak ilararen geometriaren arabera segmentu arruntetan banatzen dira; banaketak huts egiten badu, gehitutako segmentuak desegiten dira.
- `needs_csum` duten paketeen egiaztapen-batura bertan osatzen da eta marka garbitzen da.
- Helburu-helbidearen arabera esteka-lokalaren/bidalketa-anitzaren iragazketa egiten da, eta gero fluxuaren hash-a kalkulatzen da.

Duela gutxi paketeak jaso dituen ilarak berehala saiakera gehigarri batzuk egiten ditu zain geratu aurretik, lote bakoitzeko antolaketa-bidaia bat murrizteko; ilara inaktiboak lehen irakurketa hutsaren ondoren geratzen dira zain.

`hio` exekuzio-ingururik ez dagoenean, ilarak `NotSupported` itzultzen du, eta ez du panic-ik sortzen.

### Paketeak bidaltzea

`vnet_hdr` gaituta ez dagoenean, `wire_ready` bidez GSO duten eta egiaztapen-batura osatu behar duten paketeak zuzenean lineara bidal daitezkeen pakete arrunt bihurtzen dira.

`vnet_hdr` gaituta dagoenean:

- Lehenik, kernelak baztertuko lituzkeen deskriptore okerrak kentzen dira, pakete batek idazketa-erronda osoa hutsaraztea saihesteko.
- Lotean gutxienez bi pakete daudenean, fluxu beraren bateratzea egiten da: segmentu txikiak superpakete batean biltzen dira, eta kernelak behin segmentatzen ditu.
- UDP bateratzea `TUN_F_USO6` behar bezala negoziatu ondoren bakarrik gaitzen da.
- Pakete bakoitzak betirako dagoen 10 byte-ko scratch goiburua erabiltzen du `writev` egiteko, jatorrizko paketea aldatu gabe.

Bidalketan `EAGAIN` aurkitzean, idazteko prest egon arte zain geratzen da. Idazketa partzialak byte batzuk jadanik lineara iritsi direla esan nahi du; pakete hori errorearekin batera baztertzen da eta ez da berriro saiatzen.

### Kontrol-planoa

`LinuxTunCtl`-ek `AF_NETLINK` natiboaren bidez IPv6 helbideak eta ibilbide estatikoak gehitzen eta kentzen ditu, `ip` edo `ifconfig` deitu gabe.

- Helbideak injektatzean `IFA_F_NODAD` gaitzen da, helbide bikoiztuen detekzioaren atzerapena saltzeko.
- Helbideen eta ibilbideen argazkiak irekitzean, interfazea abiaraztean/geltzean eta aurrizkien talkak daudenean freskatzen dira; gehitze arruntak kernelaren berrespenaren arabera erregistratzen dira, eta helbide bat kendu ondoren ibilbideen argazkia berriro irakurtzen da, kernelak ibilbide ainguratuen hobetsitako iturburua ere askatzen duelako.
- Helbide batek aurrizki bakarra mantentzen du; helbide beraren beste aurrizki bat lehen kendu eta gero gehitzen da, eta ezabaketak ibilbide ainguratuen hobetsitako iturburua garbitzen du.
- `0` metrika kernelaren lehenetsitako `1024` lehentasunera normalizatzen da.
- Argazkian erregistratutako ibilbideak bakarrik kentzen dira; sistemak edo beste prozesu batzuek sortutako helburu berako ibilbideak ez dira hutsegitez kentzen.
- Deskarga desgaitzean, gailuaren maskara zero jartzen da.

## Erabilera

```rust
use itun_linux::{LinuxTun, LinuxTunQueue};
use itun_pkt::{PktBatch, PktPool};
use itun_trait::{TunCfg, TunCtl, TunQueue};

fn open(cfg: &TunCfg) -> Result<(itun_linux::LinuxTunCtl, Vec<LinuxTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = LinuxTun::open(cfg)?;
  // Helbideek eta ibilbideek interfazea up egoeran dagoen ondoren bakarrik izango dute eragina.
  ctl.set_up(true)?;
  if !ctl.udp_gso() {
    // Kernelak UDP segmentazio-deskarga negoziatu ez badu, bidaltze-aldeak ez ditu UDP datagramak batuko.
  }
  Ok((ctl, queue_li))
}

async fn serve(queue: &mut LinuxTunQueue, batch: &mut PktBatch) -> itun_trait::Result<()> {
  // Ilara bakoitza bere nukleora lotu behar da; hemen ilara bakar baten jasotze-deia bakarrik erakusten da.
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

Kontrol-planoan helbideak eta ibilbideak gehitu eta kentzea:

```rust
use itun_trait::{Ipv6Cidr, Ipv6Route, TunCtl};

fn configure(ctl: &mut impl TunCtl) -> itun_trait::Result<()> {
  let cidr: Ipv6Cidr = "fd00::1/64".parse()?;
  ctl.add_addr(cidr)?;
  // Hobetsitako iturburua interfaze horretan dagoeneko deklaratutako helbidea izan behar da.
  ctl.add_route(Ipv6Route::new("fd00:1::/64".parse()?, Some(cidr.addr()), 100))?;
  Ok(())
}
```

## Baimenak

`/dev/net/tun` irekitzeak, `TUNSETIFF`-ek, interfazearen MTU eta banderak aldatzeak eta netlink bidez helbideak eta ibilbideak gehitzeak zein kentzeak `CAP_NET_ADMIN` behar dute, eta normalean root gisa exekutatzen da.

Baimen nahikorik ez dagoenean, sistema eragiketaren erroreak `TunError::PermissionDenied` baliora mapatzen dira. Crate-ak ez du berez baimenik handitzen; baimenak handitu edo zerbitzu gisa erabili behar denean, `itun`-en `hot` ezaugarriarekin batera [elev](https://crates.io/crates/elev) erabil daiteke.

## Interfazea

### `LinuxTun::open`

Gailua sortzen du eta `(LinuxTunCtl, Vec<LinuxTunQueue>)` itzultzen du. Konfigurazioa baliogabea bada, ilara-kopurua 256 baino handiagoa bada, goiburu-erreserban virtio goiburua ez bada sartzen, geometria pool-blokea gainditzen badu edo sistema eragiketaren deiek huts egiten badute, errorea itzultzen du.

### `LinuxTunQueue`

`TunQueue<Batch = PktBatch>` inplementatzen du, eta `queue_idx`, `recv_batch` eta `send_batch` eskaintzen ditu. Ilara bakoitza nukleo desberdin bati lotu behar zaio.

### `LinuxTunCtl::set_up`

`SIOCGIFFLAGS` / `SIOCSIFFLAGS` bidez `IFF_UP` bakarrik aldatzen du, gainerako banderak mantentzen ditu eta helbideen eta ibilbideen argazkiak freskatzen ditu.

### `LinuxTunCtl::udp_gso`

Gailuak `TUN_F_USO6` onartzen duen jakinarazten du. Egia denean bakarrik batzen ditu bidaltze-aldeak UDP segmentuak.

### `LinuxTunCtl`-ren `TunCtl` inplementazioa

`name`, `if_idx`, `mtu`, `set_mtu`, `add_addr`, `del_addr`, `addr_li`, `add_route`, `del_route`, `route_li` eta `norm_route` eskaintzen ditu. MTU ezin da irekitako balioa baino handiagoa izan; helbideak eta ibilbideak ezabatzean gailuaren identitatearen arabera bat etortzen dira, eta jada ez badaude, arrakasta bezala jotzen da.

## Mendekotasunak

- [itun_trait](https://crates.io/crates/itun_trait)：ilarak, kontrol-planoa eta helbide-motak.
- [itun_pkt](https://crates.io/crates/itun_pkt)：pool-ak, IPv6 analisia, egiaztapen-baturak eta GRO/GSO.
- [hio](https://atomgit.com/net3/hio)：`watch` ezaugarriak eskaintzen duen fitxategi-deskriptoreen prestasunaren zainketa.
- [libc](https://crates.io/crates/libc)：TUN ioctl eta netlink sistema-deiak.

## Errendimenduaren ebaluazioaren xehetasunak

${ ./bench/detail.md }
