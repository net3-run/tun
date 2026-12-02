# itun_linux

Linux natīvais daudzkāršu rindu un offload paātrinājuma TUN aizmugure.

Ar `IFF_MULTI_QUEUE` katram kodolam tiek saistīts neatkarīgs rindu apraksts, ar `IFF_VNET_HDR` virtio offload galviņa tiek lasīta un rakstīta uz vietas paketa galviņas rezervētajā zonā, un ar natīvo `AF_NETLINK` tiek vadītas IPv6 adreses un maršruti.

Piemērots Linux vidē, lai izveidotu katram kodolam ekskluzīvas rindas, kurām nepieciešams GSO/GRO offload un zemas sistēmu izsaukumu izmaksas, pārklājuma tīkla vai pārraides programmu veidošanai.

## Veiktspējas novērtējums

${ ./bench.md }

## Pamatfunkcionalitāte

### Ierīces un rindas

`LinuxTun::open` izveido TUN saskarni un atgriež vadības rokturi kopā ar rindām, kuras atvērtas saskaņā ar konfigurēto skaitu. Pirmā rinda izveido saskarni, un kodols tai piešķir nosaukumu, pārējās rindas tiek pievienotas tai pašai saskarnei; rindu skaita limits ir 256.

Ieslēdzot `vnet_hdr`, katra rinda lasa un raksta 10 baitu `virtio_net_hdr` paketa galviņas rezervētajā zonā; galviņas rezervē jābūt vismaz 10 baiži.

Ierīces atvēršanas laikā tiek vienošanos offload spējas:

- Tiek pieprasīti `TUN_F_CSUM`, `TUN_F_TSO6` un `TUN_F_USO6`.
- Ja vecais kodols noraida `TUN_F_USO6`, notiek atkāpšanās tikai uz TCP offload, ierīce joprojām tiek normāli atvērta; `LinuxTunCtl::udp_gso` ziņo, vai UDP segmentācijas offload ir pieejams.
- Atslēdzot `vnet_hdr`, ierīces līmeņa offload maska tiek nulleota, lai pastāvīgā saskarne neturpinātu izmantot iepriekšējā procesa konfigurāciju.

Atvēršanas laikā ar `RTM_NEWLINK` + `IFLA_GSO_MAX_SIZE` ierīces agregācijas limits tiek samazināts līdz "poola bloks − galviņas rezerve − astes rezerve", lai izvairītos no situācijas, kad gandrīz 64 KiB liela agregāta lasīšanas nav nesējs. Ja vecais kodols nepieņem šo atribūtu, tas tiek izlaists, zaudējot tikai vienu agregātu ļoti tuvu limitam, neietekmējot atvēršanu.

### Paketu saņemšana

Rindu apraksti tiek atvērti ar `O_NONBLOCK`. Katra pakets saņemšanas mēģinājums veic vienu neblokējošu lasīšanu; tukša rinda nodod aprakstu `hio` `wait_raw_fd`, un pēc gatavības atkal lasa, bez tukšas polingšanas.

Ieslēdzot `vnet_hdr`, tiek izmantots divu segmentu `readv`: pirmais segments tieši lasa paketa galviņas rezervētajā zonā, otrais savieno ar atkārtoti izmantojamu 64 KiB pārpilnības buferi. GSO superpakets, kas pārsniedz pirmo iovec, tiek kopēts tikai vienu reizi poola blokā, kur tas ietilpst, un pēc tam parasti iekļauts.

Pēc paketa saņemšanas:

- Tiek dekodēta virtio galviņa, atņemti 10 baitu karkass; nederīgus karkusus tiek tieši izmesti.
- Paketi ar GSO aprakstu, saskaņā ar rindas ģeometriju, tiek sadalīta parastos segmentos; ja sadalījums neizdodas, tiek atgriezti jau pievienotie segmenti.
- Pakete ar `needs_csum` uz vietas tiek pabeigta summu kontrole un notīrīts apzīmējums.
- Pēc mērķa adreses tiek veikta saiknes lokālā/vairviļo filtrēšana, pēc tam aprēķināta plūsmas hess.

Rinda, kas tikko saņēmusi paketus, veic dažus papildu nekavējoties atkārtotus mēģinājumus pirms pārejas gaidā, lai samazinātu katras partijas planēšanas pāreju; tukša rinda pāriet gaidā pēc pirmās tukšās lasīšanas.

Bez `hio` runtime rinda atgriež `NotSupported`, neizraisot paniku.

### Paketu sūtīšana

Neieslēdzot `vnet_hdr`, vispirms ar `wire_ready` GSO un pārliecināties par summu kontroli paketi tiek pārrakstītas par parastu paketu, ko var tieši nosūtīt uz vadu.

Ieslēdzot `vnet_hdr`:

- Vispirms tiek noņemti slikti apraksti, ko kodols noraidīs, lai viena pakete neizraisītu visa rakstīšanas cikla kļūdu.
- Ja partijā ir vismaz divi paketi, tiek veikta plūsmas sapulcināšana — mazie segmenti tiek apvienoti superpaketā, un kodols to vienu reizi segmentē.
- UDP sapulcināšana tiek ieslēgta tikai pēc `TUN_F_USO6` vienošanās panākumiem.
- Katrai paketei tiek izmantots pastāvīgs 10 baitu scratch galviņa `writev` izpildei, oriģinālā pakete netiek mainīta.

Ja sūtīšana saskaras ar `EAGAIN`, tiek gaidīts rakstīšanas gatavība. Īsa rakstīšana nozīmē, ka daļa baišu jau ir nosūtīti, šī pakete tiek izmesta kopā ar kļūdu, netiek atkārtota.

### Vadības plāna

`LinuxTunCtl` ar natīvo `AF_NETLINK` pievieno un dzēš IPv6 adreses un statiskos maršrutus, neizsaucot `ip` vai `ifconfig`.

- Ievietojot adresi, tiek ieslēgts `IFA_F_NODAD`, lai izlaistu dubultu adreses detekcijas aizkavējumu.
- Adreses un maršrutu spragām tiek atsvaidzinātas atvēršanas, saskarnes ieslēgšanas/izslēgšanas un prefixa konflikta laikā; parastu pievienošanu tiek uzskaitīta pēc kodola apstiprinājuma, adreses dzēšanas laikā maršrutu spragām tiek pārlasītas, jo kodols vienlaikus atsaista piesaistīta maršruta pirmssavienojuma avotu.
- Viena adrese saglabā tikai vienu prefixu; tā paša adreses cits prefixs tiek vispirms dzēsts un pēc tam pievienots, dzēšana izdzēš piesaistīta maršruta pirmssavienojuma avotu.
- Metriks `0` tiek normalizēts uz kodola noklusēto prioritāti `1024`.
- Tiek dzesti tikai spragā reģistrētie maršruti; sistēmas vai citu procesu izveidotie maršruti ar to pašu mērķi netiek nejauši dzesti.
- Atslēdzot offload, ierīces maska tiek nulleota.

## Lietošana

```rust
use itun_linux::{LinuxTun, LinuxTunQueue};
use itun_pkt::{PktBatch, PktPool};
use itun_trait::{TunCfg, TunCtl, TunQueue};

fn open(cfg: &TunCfg) -> Result<(itun_linux::LinuxTunCtl, Vec<LinuxTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = LinuxTun::open(cfg)?;
  // Adreses un maršruti kļūst derīgi tikai pēc tam, kad saskarne ir up stāvoklī.
  ctl.set_up(true)?;
  if !ctl.udp_gso() {
    // Kods nav vienošanos par UDP segmentācijas offload, pārraides puse nesapulcinās UDP datagrammas.
  }
  Ok((ctl, queue_li))
}

async fn serve(queue: &mut LinuxTunQueue, batch: &mut PktBatch) -> itun_trait::Result<()> {
  // Katrai rindai jāsaista ar sava kodolu; šeit parādīts tikai vienas rindas paketu saņemšanas izsaukums.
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

Vadības plāna adreses un maršrutu pievienošana un dzēšana:

```rust
use itun_trait::{Ipv6Cidr, Ipv6Route, TunCtl};

fn configure(ctl: &mut impl TunCtl) -> itun_trait::Result<()> {
  let cidr: Ipv6Cidr = "fd00::1/64".parse()?;
  ctl.add_addr(cidr)?;
  // Pirmssavienojuma avotam jābūt jau šajā saskarnē deklarētai adresei.
  ctl.add_route(Ipv6Route::new("fd00:1::/64".parse()?, Some(cidr.addr()), 100))?;
  Ok(())
}
```

## Tiesības

`/dev/net/tun` atvēršana, `TUNSETIFF`, saskarnes MTU un karogu maiņa, adresu un maršrutu pievienošana un dzēšana caur netlink — visam vajadzīgs `CAP_NET_ADMIN`, parasti darbojas kā root.

Ja tiesību nav pietiekami, operētājsistēmas kļūda tiek kartēta uz `TunError::PermissionDenied`. Crate pats neatgūst tiesības; ja vajadzīgas papildu tiesības vai pakalpojuma režīms, var izmantot kopā ar `itun` `hot` īpašību [elev](https://crates.io/crates/elev).

## Saskarne

### `LinuxTun::open`

Izveido ierīci un atgriež `(LinuxTunCtl, Vec<LinuxTunQueue>)`. Ja konfigurācija ir nederīga, rindu skaits pārsniedz 256, galviņas rezerve neietilpst virtio galvītei, ģeometrija pārsniedz poola bloku vai operētājsistēmas izsaukums neizdodas, tiek atgriezta kļūda.

### `LinuxTunQueue`

Implementē `TunQueue<Batch = PktBatch>`, sniedz `queue_idx`, `recv_batch`, `send_batch`. Rindām jāsaista katram ar neatkarīgu kodolu.

### `LinuxTunCtl::set_up`

Ar `SIOCGIFFLAGS` / `SIOCSIFFLAGS` tiek pārslēgta tikai `IFF_UP`, citi karogi tiek saglabāti, un adreses un maršrutu spragām tiek atsvaidzinātas.

### `LinuxTunCtl::udp_gso`

Ziņo, vai ierīce pieņem `TUN_F_USO6`. Tikai ja patiesi, pārraides puse sapulcinās UDP segmentus.

### `LinuxTunCtl` `TunCtl` implementācija

Sniedz `name`, `if_idx`, `mtu`, `set_mtu`, `add_addr`, `del_addr`, `addr_li`, `add_route`, `del_route`, `route_li`, `norm_route`. MTU nevar pārsniegt atvēršanas vērtību; adreses un maršrutu dzēšana tiek piemērota pēc ierīces identitātes, ja jau neeksistē, tiek uzskatīts par veiksmi.

## Atkarības

- [itun_trait](https://crates.io/crates/itun_trait): rindas, vadības plāna un adreses tipi.
- [itun_pkt](https://crates.io/crates/itun_pkt): pooli, IPv6 dekodēšana, summu kontrole un GRO/GSO.
- [hio](https://atomgit.com/net3/hio): `watch` īpašības sniegto failu aprakstu gatavības gaidīšanu.
- [libc](https://crates.io/crates/libc): TUN ioctl un netlink sistēmas izsaukumi.

## Veiktspējas novērtējuma detaļas

${ ./bench/detail.md }
