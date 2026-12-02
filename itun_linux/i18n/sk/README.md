# itun_linux

Natívny TUN backend pre Linux s viacfrontovou architektúrou a offload akceleráciou.

Pomocou `IFF_MULTI_QUEUE` sa každému jadru priradi nezávislý deskriptor fronty, cez `IFF_VNET_HDR` sa virtio offload hlavička číta a zapisuje na mieste v rezervovanej oblasti hlavičky paketu a cez natívne `AF_NETLINK` sa spravujú IPv6 adresy a trasy.

Vhodné pre stavbu overlay sietí alebo forwardovacích programov v Linuxe, kde je potrebná exkluzívna fronta na jadro, offload GSO/GRO a nízka nákladnosť systémových volaní.

## Meranie výkonu

${ ./bench.md }

## Základné možnosti

### Zariadenie a fronty

`LinuxTun::open` vytvorí TUN rozhranie a vráti ovládaciu rukoväť aj fronty otvorené podľa konfigurácie. Prvá fronta zodpovedá za vytvorenie rozhrania a priradenie názvu jadrom, ostatné fronty sa pripoja k rovnakému rozhraniu; maximálny počet front je 256.

Pri zapnutí `vnet_hdr` každá fronta číta a zapisuje 10-bajtovú `virtio_net_hdr` v rezervovanej oblasti hlavičky; rezervácia hlavičky musí mať aspoň 10 bajtov.

Pri otvorení zariadenia sa dohodnú offload schopnosti:

- Požiadajú sa `TUN_F_CSUM`, `TUN_F_TSO6` a `TUN_F_USO6`.
- Ak staršie jadro odmieta `TUN_F_USO6`, systém sa vracia len na TCP offload a zariadenie sa stále otvorí normálne; `LinuxTunCtl::udp_gso` hlási, či je offload segmentácie UDP dostupný.
- Pri vypnutí `vnet_hdr` sa offload maska na úrovni zariadenia vynuluje, aby trvalé rozhranie nepoužívalo konfiguráciu predchádzajúceho procesu.

Pri otvorení sa pomocou `RTM_NEWLINK` + `IFLA_GSO_MAX_SIZE` obmedzí maximálna veľkosť agregácie zariadenia na „blok poolu − hlavičková rezervácia − chvostová rezervácia", aby sa predišlo situácii, kde agregované čítanie blízke 64 KiB nemá nosič. Ak staršie jadro tento atribút nepodporuje, preskočí sa; stratí sa len jedna agregácia veľmi blízko limitu, čo neovplyvní otvorenie.

### Prijímanie paketov

Deskriptory front sa otvoria s `O_NONBLOCK`. Každý pokus o prijatie vykoná jeden neblokovací čítací pokus; prázdna fronta odovzdá deskriptor funkcii `wait_raw_fd` z `hio`, po pripravenosti sa číta ďalej, bez prázdneho kolieskovania.

Pri zapnutí `vnet_hdr` sa používajú dva segmenty `readv`: prvý číta priamo do rezervovanej oblasti hlavičky, druhý nadväzuje na opätovne použiteľný 64 KiB prelayout buffer. GSO supernetový paket presahujúci prvý iovec sa skopíruje len raz do bloku poolu, ktorý ho zvládne, a potom sa normálne odovzdá.

Po prijatí paketu:

- Dekódovanie virtio hlavičky a odstránenie 10-bajtového rámca; neparsovaný rámec sa zahodí.
- Pakety s GSO deskriptorom sa rozdelia na bežné segmenty podľa geometrie fronty; pri zlyhaní rozdeľovania sa odvolajú už pridané segmenty.
- Pakety s `needs_csum` sa na mieste doplnia o kontrolný súčet a označenie sa odstráni.
- Filtrácia podľa cieľovej adresy (link-local/multicast) a následný výpočet tokového hashu.

Fronty, ktoré práve prijali pakety, pred zavesením vykonajú niekoľko okamžitých opakovaných pokusov, čím sa znižuje počet plánovacích zájazdov na partiu; neaktívne fronty sa zaviažu po prvej prázdnej čítaní.

Bez `hio` runtime vracajú fronty `NotSupported` a nedochádza k panicu.

### Odosielanie paketov

Bez zapnutého `vnet_hdr` sa najprv pomocou `wire_ready` GSO a pakety s chýbajúcim kontrolným súčtom prevezú na bežné pakety pripravené na prenos.

Pri zapnutí `vnet_hdr`:

- Najprv sa odstránia chybné deskriptory, ktoré jadro odmietne, aby jeden paket nezoškrtil celý zápisový kolobeh.
- Ak partia obsahuje aspoň dva pakety, vykoná sa zlučovanie rovnakého toku – menšie segmenty sa skombinujú do supernetov, ktoré jadro raz segmentuje.
- UDP zlučovanie sa zapne až po úspešnom dohodu `TUN_F_USO6`.
- Každý paket sa odosiela cez `writev` s perzistentnou 10-bajtovou scratch hlavičkou, pričom originálny paket sa nemení.

Pri stretnutí s `EAGAIN` pri odosielaní sa front zaviaže a čaká na pripravenosť zápisu. Krátky zápis znamená, že časť bajtov už odišla; tento paket sa zahodí spolu s chybou a neopakuje sa.

### Ovládacia rovina

`LinuxTunCtl` pomocou natívneho `AF_NETLINK` pridáva a odstraňuje IPv6 adresy a statické trasy, bez volania `ip` alebo `ifconfig`.

- Pri vložení adresy sa zapne `IFA_F_NODAD`, čím sa preskočí meškanie detekcie duplicity adresy.
- Snapshoty adries a trás sa obnovia pri otvorení, zapnutí/vypnutí rozhrania a konflikte prefixu; bežné pridávanie sa eviduje podľa potvrdenia jadra, po odstránení adresy sa prečíta snapshot trás, lebo jadro zároveň uvoľní preferovaný zdroj pridaných trás.
- Každá adresa si udržiava len jeden prefix; iný prefix pre rovnakú adresu sa najprv odstráni a potom prida, odobratie zruší preferovaný zdroj pridaných trás.
- Metrika `0` sa normalizuje na výchoziu prioritu jadra `1024`.
- Odstránia sa len trasy zaznamenané v snapshot; trasy so rovnakou cieľovou adresou vytvorené systémom alebo inými procesmi sa nenamátočne neodstránia.
- Pri vypnutí offloadu sa maska zariadenia vynuluje.

## Použitie

```rust
use itun_linux::{LinuxTun, LinuxTunQueue};
use itun_pkt::{PktBatch, PktPool};
use itun_trait::{TunCfg, TunCtl, TunQueue};

fn open(cfg: &TunCfg) -> Result<(itun_linux::LinuxTunCtl, Vec<LinuxTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = LinuxTun::open(cfg)?;
  // Adresy a trasy platia až po zapnutí rozhrania (IFF_UP).
  ctl.set_up(true)?;
  if !ctl.udp_gso() {
    // Jadro nedohodlo offload UDP segmentácie, odosielacia strana nezlučuje UDP datagramy.
  }
  Ok((ctl, queue_li))
}

async fn serve(queue: &mut LinuxTunQueue, batch: &mut PktBatch) -> itun_trait::Result<()> {
  // Každá fronta by mala byť viazaná na vlastné jadro; tu je ukázaný len príjem pre jednu frontu.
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

Ovládacia rovina – pridávanie a odstraňovanie adries a trás:

```rust
use itun_trait::{Ipv6Cidr, Ipv6Route, TunCtl};

fn configure(ctl: &mut impl TunCtl) -> itun_trait::Result<()> {
  let cidr: Ipv6Cidr = "fd00::1/64".parse()?;
  ctl.add_addr(cidr)?;
  // Preferovaný zdroj musí byť adresa už deklarováná na tomto rozhraní.
  ctl.add_route(Ipv6Route::new("fd00:1::/64".parse()?, Some(cidr.addr()), 100))?;
  Ok(())
}
```

## Oprávnenia

Otvorenie `/dev/net/tun`, `TUNSETIFF`, úprava MTU a vlámok rozhrania a pridávanie/odstraňovanie adries a trás cez netlink vyžadujú `CAP_NET_ADMIN`, zvyčajne sa beží ako root.

Pri nedostatku oprávnení sa chyby operačného systému mapujú na `TunError::PermissionDenied`. Crate sa neposilňuje sám; ak je potrebné zvýšiť oprávnenia alebo bežať ako služba, dá sa použiť v kombinácii s `hot` funkciou `itun` a [elev](https://crates.io/crates/elev).

## Rozhranie

### `LinuxTun::open`

Vytvorí zariadenie a vráti `(LinuxTunCtl, Vec<LinuxTunQueue>)`. Chybu vráti pri neplatnej konfigurácii, počte front nad 256, nedostatočnej rezervácii hlavičky pre virtio header, geometrii presahujúcej blok poolu alebo zlyhaní systémového volania.

### `LinuxTunQueue`

Implementuje `TunQueue<Batch = PktBatch>`, ponúka `queue_idx`, `recv_batch`, `send_batch`. Každá fronta by mala byť viazaná na nezávislé jadro.

### `LinuxTunCtl::set_up`

Pomocou `SIOCGIFFLAGS` / `SIOCSIFFLAGS` prepína len `IFF_UP`, iné vložky sa zachovávajú a obnovia sa snapshoty adries a trás.

### `LinuxTunCtl::udp_gso`

Hlásí, či zariadenie prijíma `TUN_F_USO6`. Len pri true odosielacia strana zlučuje UDP segmenty.

### Implementácia `TunCtl` pre `LinuxTunCtl`

Ponúka `name`, `if_idx`, `mtu`, `set_mtu`, `add_addr`, `del_addr`, `addr_li`, `add_route`, `del_route`, `route_li`, `norm_route`. MTU nemôže byť vyššie ako hodnota pri otvorení; odstraňovanie adries a trás sa páruje podľa identity zariadenia, neexistujúca položka sa považuje za úspech.

## Závislosti

- [itun_trait](https://crates.io/crates/itun_trait): fronty, ovládacia rovina a typy adries.
- [itun_pkt](https://crates.io/crates/itun_pkt): pool, analýza IPv6, kontrolné súčty a GRO/GSO.
- [hio](https://atomgit.com/net3/hio): čakanie na pripravenosť deskriptorov súborov cez funkciu `watch`.
- [libc](https://crates.io/crates/libc): TUN ioctl a netlink systémové volania.

## Detaily merania výkonu

${ ./bench/detail.md }
