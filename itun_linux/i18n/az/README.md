# itun_linux

Linux üçün nativ çoxnövbəli və offload ilə sürətləndirilmiş TUN backend-i.

`IFF_MULTI_QUEUE` vasitəsilə hər nüvəyə ayrıca növbə deskriptoru təyin edir, `IFF_VNET_HDR` vasitəsilə paket başlığının rezerv sahəsində virtio offload başlığını yerində oxuyub yazır və nativ `AF_NETLINK` vasitəsilə IPv6 ünvanları ilə marşrutları idarə edir.

Linux üzərində hər nüvəyə məxsus növbələri olan, GSO/GRO offload və aşağı sistem çağırışı yükü tələb edən overlay şəbəkələri və ya yönləndirmə proqramları qurmaq üçün uyğundur.

## Performans testləri

${ ./bench.md }

## Əsas imkanlar

### Cihaz və növbələr

`LinuxTun::open` TUN interfeysi yaradır, idarəetmə handle-ını və konfiqurasiyada göstərilən sayda açılmış növbələri qaytarır. İlk növbə interfeysi yaradır və ad kernel tərəfindən verilir, qalan növbələr eyni interfeysə qoşulur; növbələrin maksimum sayı 256-dır.

`vnet_hdr` aktiv olduqda hər növbə paket başlığı üçün rezerv edilmiş sahədə 10 baytlıq `virtio_net_hdr` oxuyub yazır və başlıq rezervi ən azı 10 bayt olmalıdır.

Cihaz açılarkən offload imkanları üzrə razılaşma aparılır:

- `TUN_F_CSUM`, `TUN_F_TSO6` və `TUN_F_USO6` tələb edilir.
- Köhnə kernel `TUN_F_USO6`-ı rədd etdikdə yalnız TCP offload rejiminə keçilir və cihaz yenə də normal açılır; `LinuxTunCtl::udp_gso` UDP seqmentasiya offload-ının mövcud olub-olmadığını bildirir.
- `vnet_hdr` söndürüldükdə qalıcı interfeysin əvvəlki prosesin konfiqurasiyasını davam etdirməməsi üçün cihaz səviyyəsindəki offload maskası sıfırlanır.

Açılarkən `RTM_NEWLINK` + `IFLA_GSO_MAX_SIZE` vasitəsilə cihazın aqreqasiya yuxarı limiti “hovuz bloku − başlıq rezervi − sonluq rezervi” səviyyəsinə endirilir ki, 64 KiB-a yaxın aqreqasiya oxunuşu üçün daşıyıcı qalmasın. Köhnə kernel bu atributu qəbul etmədikdə addım buraxılır; bununla yalnız limitə son dərəcə yaxın olan bir aqreqasiya itir və açma əməliyyatına təsir etmir.

### Paketlərin qəbulu

Növbə deskriptorları `O_NONBLOCK` ilə açılır. Hər paket qəbulu cəhdində bir qeyri-bloklayıcı oxunuş edilir; boş növbə deskriptoru `hio`-nun `wait_raw_fd` funksiyasına verilir, hazır olduqdan sonra yenidən oxunur və boş dövrədə sorğulama edilmir.

`vnet_hdr` aktiv olduqda iki hissəli `readv` istifadə olunur: birinci hissə birbaşa paket başlığı üçün rezervə oxuyur, ikinci hissə təkrar istifadə oluna bilən 64 KiB-lıq daşma buferinə bağlanır. İlk iovec-i aşan GSO superpaketi onu sığdıra bilən hovuz blokuna cəmi bir dəfə köçürülür, sonra adi qaydada təqdim edilir.

Paket qəbul edildikdən sonra:

- virtio başlığı dekodlaşdırılır və 10 baytlıq çərçivə çıxarılır; təhlil edilə bilməyən çərçivələr birbaşa atılır.
- GSO deskriptoru olan paketlər növbənin həndəsəsinə uyğun olaraq adi seqmentlərə bölünür, bölgü uğursuz olduqda artıq əlavə edilmiş seqmentlər geri qaytarılır.
- `needs_csum` olan paketlərin yoxlama cəmləri yerində tamamlanır və bayraq təmizlənir.
- Təyinat ünvanına əsasən link-local/multicast filtrasiyası edilir, sonra axın heşi hesablanır.

Bu yaxınlarda paket qəbul etmiş növbələr gözləməyə keçməzdən əvvəl hər partiyaya düşən planlaşdırma gediş-gəlişlərini azaltmaq üçün bir neçə dəfə dərhal yenidən cəhd edir; boş növbələr isə ilk boş oxunuşdan sonra gözləməyə keçir.

`hio` işləmə mühiti olmadıqda növbə `NotSupported` qaytarır və panic baş vermir.

### Paketlərin göndərilməsi

`vnet_hdr` aktiv olmadıqda GSO və yoxlama cəmi tamamlanmalı olan paketlər əvvəlcə `wire_ready` vasitəsilə birbaşa xəttə verilə bilən adi paketlərə çevrilir.

`vnet_hdr` aktiv olduqda:

- Əvvəlcə kernelin rədd edəcəyi qüsurlu deskriptorlar çıxarılır ki, bir paket bütün yazma dövrəsinin uğursuz olmasına səbəb olmasın.
- Partiyada ən azı iki paket olduqda eyni axın üzrə birləşdirmə aparılır, kiçik seqmentlər superpaketdə birləşdirilir və kernel onu bir əməliyyatla seqmentlərə ayırır.
- UDP birləşdirməsi yalnız `TUN_F_USO6` razılaşması uğurla başa çatdıqdan sonra aktivləşdirilir.
- Hər paket üçün daimi 10 baytlıq scratch başlığı ilə `writev` istifadə olunur və orijinal paket dəyişdirilmir.

Göndərmə zamanı `EAGAIN` ilə rastlaşıldıqda yazmanın hazır olması gözlənilmək üçün dayandırılır. Qısa yazma bəzi baytların artıq xəttə ötürüldüyünü göstərir; həmin paket xəta ilə birlikdə atılır və yenidən cəhd edilmir.

### İdarəetmə müstəvisi

`LinuxTunCtl` nativ `AF_NETLINK` vasitəsilə IPv6 ünvanları və statik marşrutlar əlavə edib silir, `ip` və ya `ifconfig` çağırmır.

- Ünvan əlavə edilərkən `IFA_F_NODAD` aktivləşdirilir və dublikat ünvanların aşkarlanması gecikməsi ötürülür.
- Ünvan və marşrut snapshot-ları açılma, interfeysin aktivləşdirilib-deaktivləşdirilməsi və prefiks toqquşması zamanı yenilənir; adi əlavələr kernelin təsdiqinə əsasən uçota alınır, ünvan silindikdən sonra marşrut snapshot-ı yenidən oxunur, çünki kernel eyni zamanda sabitlənmiş marşrutun üstün mənbə ünvanını ayırır.
- Bir ünvan üçün yalnız bir prefiks saxlanılır; eyni ünvanın digər prefiksi üçün əvvəl silmə, sonra əlavə etmə aparılır və silmə əməliyyatı sabitlənmiş marşrutun üstün mənbə ünvanını təmizləyir.
- metric `0` kernelin standart `1024` prioritetinə normallaşdırılır.
- Yalnız snapshot-da qeyd olunan marşrutlar silinir; sistem və ya digər proseslər tərəfindən eyni təyinat üçün yaradılmış marşrutlar səhvən silinmir.
- Offload söndürüldükdə cihaz maskası sıfırlanır.

## İstifadə

```rust
use itun_linux::{LinuxTun, LinuxTunQueue};
use itun_pkt::{PktBatch, PktPool};
use itun_trait::{TunCfg, TunCtl, TunQueue};

fn open(cfg: &TunCfg) -> Result<(itun_linux::LinuxTunCtl, Vec<LinuxTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = LinuxTun::open(cfg)?;
  // Ünvanlar və marşrutlar yalnız interfeys up vəziyyətində olduqdan sonra qüvvəyə minir.
  ctl.set_up(true)?;
  if !ctl.udp_gso() {
    // Kernel UDP seqmentasiya offload-ını razılaşdırmayıbsa, göndərmə tərəfi UDP datagramlarını birləşdirmir.
  }
  Ok((ctl, queue_li))
}

async fn serve(queue: &mut LinuxTunQueue, batch: &mut PktBatch) -> itun_trait::Result<()> {
  // Hər növbə öz nüvəsinə bağlanmalıdır; burada yalnız bir növbə üçün paket qəbulu çağırışı göstərilir.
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

İdarəetmə müstəvisində ünvan və marşrutların əlavə edilməsi və silinməsi:

```rust
use itun_trait::{Ipv6Cidr, Ipv6Route, TunCtl};

fn configure(ctl: &mut impl TunCtl) -> itun_trait::Result<()> {
  let cidr: Ipv6Cidr = "fd00::1/64".parse()?;
  ctl.add_addr(cidr)?;
  // Üstün mənbə ünvanı bu interfeysdə artıq elan edilmiş ünvan olmalıdır.
  ctl.add_route(Ipv6Route::new("fd00:1::/64".parse()?, Some(cidr.addr()), 100))?;
  Ok(())
}
```

## İcazələr

`/dev/net/tun`-un açılması, `TUNSETIFF`, interfeys MTU-sunun və bayraqlarının dəyişdirilməsi, həmçinin netlink vasitəsilə ünvan və marşrutların əlavə edilib silinməsi `CAP_NET_ADMIN` tələb edir və buna görə adətən root kimi işlədilir.

İcazə kifayət etmədikdə əməliyyat sistemi xətası `TunError::PermissionDenied`-ə çevrilir. crate imtiyazları özü yüksəltmir; imtiyaz yüksəltmə və ya xidmət rejimi tələb olunarsa, `itun`-un `hot` xüsusiyyəti ilə [elev](https://crates.io/crates/elev) istifadə edilə bilər.

## İnterfeys

### `LinuxTun::open`

Cihazı yaradır və `(LinuxTunCtl, Vec<LinuxTunQueue>)` qaytarır. Konfiqurasiya etibarsız olduqda, növbələrin sayı 256-nı aşdıqda, başlıq rezervinə virtio başlığı sığmadıqda, həndəsə hovuz blokuna sığmadıqda və ya əməliyyat sistemi çağırışı uğursuz olduqda xəta qaytarılır.

### `LinuxTunQueue`

`TunQueue<Batch = PktBatch>` interfeysini implementasiya edir və `queue_idx`, `recv_batch`, `send_batch` təqdim edir. Növbələrin hər biri ayrıca nüvəyə bağlanmalıdır.

### `LinuxTunCtl::set_up`

`SIOCGIFFLAGS` / `SIOCSIFFLAGS` vasitəsilə yalnız `IFF_UP` dəyişdirilir, digər bayraqlar qorunur və ünvan ilə marşrut snapshot-ları yenilənir.

### `LinuxTunCtl::udp_gso`

Cihazın `TUN_F_USO6`-ı qəbul edib-etmədiyini bildirir. Yalnız bu doğru olduqda göndərmə tərəfi UDP seqmentlərini birləşdirir.

### `LinuxTunCtl`-in `TunCtl` implementasiyası

`name`, `if_idx`, `mtu`, `set_mtu`, `add_addr`, `del_addr`, `addr_li`, `add_route`, `del_route`, `route_li`, `norm_route` təqdim edir. MTU açılış zamanı müəyyən edilmiş dəyərdən yüksək ola bilməz; ünvan və marşrutların silinməsi cihaz kimliyinə görə uyğunlaşdırılır və artıq mövcud olmamaları uğur sayılır.

## Asılılıqlar

- [itun_trait](https://crates.io/crates/itun_trait): növbə, idarəetmə müstəvisi və ünvan tipləri.
- [itun_pkt](https://crates.io/crates/itun_pkt): hovuzlar, IPv6 təhlili, yoxlama cəmləri və GRO/GSO.
- [hio](https://atomgit.com/net3/hio): `watch` xüsusiyyəti ilə təmin olunan fayl deskriptorunun hazır olmasını gözləmə imkanı.
- [libc](https://crates.io/crates/libc): TUN ioctl və netlink sistem çağırışları.

## Performans testlərinin təfərrüatları

${ ./bench/detail.md }
