# itun_linux

Linux: nativní vícefrontový TUN backend s offload akcelerací.

Pomocí `IFF_MULTI_QUEUE` se každému jádru přiřadí nezávislý deskriptor fronty, pomocí `IFF_VNET_HDR` se virtio offload hlavička čte a zapisuje in-place do rezervované oblasti hlavičky rámu a pomocí nativního `AF_NETLINK` se spravují adresy a trasy IPv6.

Vhodné pro výstavbu overlay sítí nebo forwardovacích aplikací v Linuxu s exkluzivními frontami na jádro, offloadem GSO/GRO a nízkou režijní zátěží systémových volání.

## Výkonnostní testy

${ ./bench.md }

## Klíčové schopnosti

### Zařízení a fronty

`LinuxTun::open` vytvoří TUN rozhraní a vrátí ovládací úchop a fronty otevřené v konfigurovaném počtu. První fronta zodpovídá za vytvoření rozhraní a přiřazení jména jádrem, zbývající fronty se přiřadí ke stejnému rozhraní; horní limit počtu front je 256.

Když je `vnet_hdr` zapnuté, každá fronta čte a zapisuje 10bajtovou strukturu `virtio_net_hdr` do rezervované oblasti hlavičky rámu; rezervace hlavičky musí mít alespoň 10 bajtů.

Při otevírání zařízení se vyjednávají offload schopnosti:

- Požadují se `TUN_F_CSUM`, `TUN_F_TSO6` a `TUN_F_USO6`.
- Když starší jádro odmítne `TUN_F_USO6`, provede se zpáteční přepnutí pouze na TCP offload; zařízení se i tak otevře bez problémů. `LinuxTunCtl::udp_gso` hlásí, zda je offload segmentace UDP dostupný.
- Když je `vnet_hdr` vypnuté, vymaže se offload maska na úrovni zařízení, aby trvalé rozhraní nepoužívalo konfiguraci předchozího procesu.

Při otevírání se pomocí `RTM_NEWLINK` + `IFLA_GSO_MAX_SIZE` horní limit agregace zařízení nastaví na „block poolu − headroom − tailroom“, aby se předešlo chybě nosiče po agregovaném čtení blízkém 64 KiB. Starší jádro, které tuto vlastnost nepřijme, se přeskočí; ztratí se jen jedna agregace těsně pod limitem, otevírání není ovlivněno.

### Přijímání rámu

Deskriptory front se otevřou s `O_NONBLOCK`. Při každém přijímání se zkusí jedno neblokující čtení; prázdná fronta předá deskriptor funkci `wait_raw_fd` z knihovny `hio` a čte až po nahlášení připravenosti, bez prázdného kolotočení.

Když je `vnet_hdr` zapnuté, používají se dva úseky `readv`: první čte přímo do rezervované oblasti hlavičky rámu, druhý úsek napojuje na opakovaně použitelnou 64 KiB přeplovnou paměť. GSO superrám překračující první iovec se zkopíruje pouze jednou do poolového bloku, který ho pojme, a poté se standardně odevzdá.

Po přijetí rámu:

- Rozkoduje virtio hlavičku a odstraní 10bajtový rám; nerozpoznatelný rám se okamžitě zahodí.
- Ramy s GSO deskriptorem se podle geometrie fronty rozloží na běžné úseky; při selhání rozkladu se zruší již přidané úseky.
- Ramy s příznakem `needs_csum` se in-place doplní o kontrolní součet a příznak se smaže.
- Podle cílové adresy provede filtrace linkových lokálních a multicast adres, poté se vypočítá hash toku.

Fronty, které právě přijaly rám, provedou navíc několik okamžitých opakování a pak se pozastaví do čekání, což snižuje počet výměn při plánování na jednu na dávku; prázdné fronty se pozastaví již po prvním prázdném čtení.

Bez běžícího prostředí `hio` vrací fronta `NotSupported`, nedojde k panice.

### Odesílání rámu

Když není `vnet_hdr` zapnuté, rámy s GSO a čekající na kontrolní součet se předem přepíšou funkcí `wire_ready` na běžné rámy připravené k odeslání.

Když je `vnet_hdr` zapnuté:

- Nejprve se odstraří nesprávné deskriptory, které jádro zamítne, aby jeden rám nezpůsobil selhání celého cyklu zápisu.
- Pokud dávka obsahuje alespoň dva rámy, provede se slučování rámu stejného toku: malé úseky se spojí do superrámu, který jádro jednou segmentuje.
- Slučování UDP se povolí až po úspěšném vyjednání `TUN_F_USO6`.
- Každý rám se zapisuje pomocí `writev` s trvalou 10bajtovou pracovní hlavičkou, původní rám se nemění.

Při odesílání v případě `EAGAIN` se pozastaví do čekání na připravenost zápisu. Krátký zápis znamená, že část bajtů již odešla; tento rám se společně s chybou zahodí a neopakuje se.

### Ovládací rovina

`LinuxTunCtl` přidává a odebírá adresy IPv6 a statické trasy přes nativní `AF_NETLINK`, bez volání `ip` ani `ifconfig`.

- Při přidání adresy se zapne `IFA_F_NODAD`, čímž se vynechá prodleva detekce duplicitních adres.
- Snímky adres a tras se obnoví při otevření, přepnutí rozhraní a konfliktu prefixu; běžné přidání se eviduje podle potvrzení jádra, po smazání adresy se snímek tras přečte znovu, protože jádro současně uvolní preferovaný zdroj připnutých tras.
- Jedna adresa si ponechá pouze jeden prefix; jiný prefix téže adresy se nejprve smaže a pak přidá, smazání uvolní preferovaný zdroj připnutých tras.
- Metric `0` se normalizuje na výchozí prioritu jádra `1024`.
- Odebírají se pouze trasy zapsané ve snímku; trasy se stejným cílem vytvořené systémem nebo jiným procesem se neodeberou omylem.
- Vypnutím offload se maska zařízení vynuluje.

## Použití

```rust
use itun_linux::{LinuxTun, LinuxTunQueue};
use itun_pkt::{PktBatch, PktPool};
use itun_trait::{TunCfg, TunCtl, TunQueue};

fn open(cfg: &TunCfg) -> Result<(itun_linux::LinuxTunCtl, Vec<LinuxTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = LinuxTun::open(cfg)?;
  // Adresy a trasy se projeví až po přepnutí rozhraní do stavu up.
  ctl.set_up(true)?;
  if !ctl.udp_gso() {
    // Jádro nevyjednalo offload segmentace UDP, odesílající strana sloučení datagramů UDP neprovádí.
  }
  Ok((ctl, queue_li))
}

async fn serve(queue: &mut LinuxTunQueue, batch: &mut PktBatch) -> itun_trait::Result<()> {
  // Každá fronta by se měla přiřadit k vlastnímu jádru; zde je ukázáno pouze přijímání na jedné frontě.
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

Přidávání a odebírání adres a tras na ovládací rovině:

```rust
use itun_trait::{Ipv6Cidr, Ipv6Route, TunCtl};

fn configure(ctl: &mut impl TunCtl) -> itun_trait::Result<()> {
  let cidr: Ipv6Cidr = "fd00::1/64".parse()?;
  ctl.add_addr(cidr)?;
  // Preferovaný zdroj musí být adresa již dříve deklarovaná na tomto rozhraní.
  ctl.add_route(Ipv6Route::new("fd00:1::/64".parse()?, Some(cidr.addr()), 100))?;
  Ok(())
}
```

## Oprávnění

Otevření `/dev/net/tun`, `TUNSETIFF`, změna MTU a příznaků rozhraní i přidávání a odebírání adres a tras přes netlink vyžadují `CAP_NET_ADMIN`, obvykle se tedy spouští jako root.

Při nedostatečném oprávnění se chyba OS mapuje na `TunError::PermissionDenied`. Crate se sám nepovažuje; pokud je třeba povýšení oprávnění nebo spouštění jako služba, lze v kombinaci s vlastností `hot` knihovny `itun` použít [elev](https://crates.io/crates/elev).

## Rozhraní

### `LinuxTun::open`

Vytvoří zařízení a vrátí `(LinuxTunCtl, Vec<LinuxTunQueue>)`. Chybu vrátí, je-li konfigurace neplatná, počet front přesahuje 256, headroom nestačí na virtio hlavičku, geometrie překročí block poolu nebo selže systémové volání.

### `LinuxTunQueue`

Implementuje `TunQueue<Batch = PktBatch>` a poskytuje `queue_idx`, `recv_batch` a `send_batch`. Každá fronta by se měla přiřadit k samostatnému jádru.

### `LinuxTunCtl::set_up`

Pomocí `SIOCGIFFLAGS` / `SIOCSIFFLAGS` se přepíná pouze `IFF_UP`, ostatní příznaky se zachovají a snímky adres a tras se obnoví.

### `LinuxTunCtl::udp_gso`

Hlásí, zda zařízení přijímá `TUN_F_USO6`. Slučování segmentace UDP na odesílající straně probíhá pouze, je-li hodnota pravdivá.

### Implementace `TunCtl` pro `LinuxTunCtl`

Poskytuje `name`, `if_idx`, `mtu`, `set_mtu`, `add_addr`, `del_addr`, `addr_li`, `add_route`, `del_route`, `route_li` a `norm_route`. MTU nesmí přesáhnout hodnotu při otevření; odebírání adres a tras se porovnává podle identifikátoru zařízení, neexistující položka se počítá jako úspěch.

## Závislosti

- [itun_trait](https://crates.io/crates/itun_trait): fronty, ovládací rovina a typy adres.
- [itun_pkt](https://crates.io/crates/itun_pkt): pool, parsování IPv6, kontrolní součty a GRO/GSO.
- [hio](https://atomgit.com/net3/hio): čekání na připravenost deskriptoru souboru prostřednictvím vlastnosti `watch`.
- [libc](https://crates.io/crates/libc): ioctl TUN a systémová volání netlink.

## Podrobnosti výkonnostního testování

${ ./bench/detail.md }
