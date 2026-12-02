# itun_linux

Linux yerel çok kuyruklu ve offload hızlandırmalı TUN arkadaşı.

`IFF_MULTI_QUEUE` ile her çekirdeğe bağımsız kuyruk tanımlayıcısı bağlanır, `IFF_VNET_HDR` ile paket başının saklı alanında virtio offload başlığı yerinde okunur/yazılır ve yerel `AF_NETLINK` ile IPv6 adresleri ile rotalar yönetilir.

Linux üzerinde çekirdek başına özel kuyruk kurmak, GSO/GRO offload ve düşük sistem çağrısı maliyeti gerektiren overlay ağ veya yönlendirme programları için uygundur.

## Performans Değerlendirmesi

${ ./bench.md }

## Çekirdek Yetenekler

### Cihaz ve Kuyruklar

`LinuxTun::open` bir TUN arabirimi oluşturur; kontrol sapasını ve yapılandırmadaki sayıya göre açılan kuyrukları döndürür. İlk kuyruk arabirimi oluşturur ve çekirdek tarafından ad atanır; diğer kuyruklar aynı arabirime eklenir. Kuyruk sayısı üst sınırı 256'dır.

`vnet_hdr` etkinleştirildiğinde her kuyruk, paket başının saklı alanında 10 baytlık `virtio_net_hdr` okur/yazar; başlık saklama en az 10 bayt olmalıdır.

Cihaz açıldığında offload yetenekleri müzakere edilir:

- `TUN_F_CSUM`, `TUN_F_TSO6` ve `TUN_F_USO6` istenir.
- Eski çekirdek `TUN_F_USO6`'yı reddettiğinde yalnızca TCP offload'a düşülür, cihaz yine de normal açılır; `LinuxTunCtl::udp_gso`, UDP segmentasyon offload'unun kullanılabilir olup olmadığını raporlar.
- `vnet_hdr` kapatıldığında cihaz düzeyindeki offload maskesi sıfırlanır, böylece kalıcı arabirimin bir önceki sürecin yapılandırmasını sürdürmesi önlenir.

Açılışta `RTM_NEWLINK` + `IFLA_GSO_MAX_SIZE` ile cihaz agregasyon üst sınırı "havuz bloğu − başlık saklama − kuyruk saklama" değerine indirilir; 64 KiB'e yakın toplu okumadan sonra taşıyıcı kalmaması önlenir. Eski çekirdek bu özniteliği kabul etmezse atlanır, yalnızca sınıra çok yakın tek bir agregasyon kaybedilir, açılış etkilenmez.

### Paket Alma

Kuyruk tanımlayıcıları `O_NONBLOCK` ile açılır. Her paket alma denemesinde bir kez bloklayıcı olmayan okuma yapılır; boş kuyruk, tanımlayıcıyı `hio`'nun `wait_raw_fd`'sine verir, hazır olunca tekrar okur, boşta döngüye girmez.

`vnet_hdr` etkinleştirildiğinde iki iovec'li `readv` kullanılır: ilk iovec doğrudan paket başının saklı alanına okur, ikinci iovec yeniden kullanılabilir 64 KiB taşma tamponuna bağlanır. İlk iovec'i aşan GSO süper paketleri yalnızca bir kez kendisini barındıracak havuz bloğuna kopyalanır, ardından normal şekilde işlenir.

Paket alındıktan sonra:

- Virtio başlığı çözümlenir, 10 baytlık çerçeve soyrulur; ayrıştırılamayan çerçeveler doğrudan atılır.
- GSO tanımlayıcısı taşıyan paketler kuyruk geometrisine göre normal segmentlere bölünür; bölme başarısız olduğunda eklenen segmentler geri alınır.
- `needs_csum` paketleri yerinde kontrol toplamı tamamlanır ve işaret temizlenir.
- Hedef adrese göre bağ yerel / yaygın yayın filtrelemesi yapılır, ardından akış karma değeri hesaplanır.

Az önce paket almış kuyruklar birkaç kez ek anında yeniden deneme yapar, ardından bekleme için askıya alınır; bu, her parti başına bir kez zamanlama git-geliğini azaltır. Boşta kuyruklar ilk boş okumadan sonra askıya alınır.

`hio` çalışma zamanı yoksa kuyruk `NotSupported` döndürür, panic oluşmaz.

### Paket Gönderimi

`vnet_hdr` etkinleştirilmemişse, önce `wire_ready` ile GSO ve kontrol toplamı bekleyen paketler doğrudan hatta gönderilebilir normal paketlere dönüştürülür.

`vnet_hdr` etkinleştirildiğinde:

- Önce çekirdeğin reddedeceği bozuk tanımlayıcılar elenir, tek bir paketin tüm yazma turunu başarısız kılması önlenir.
- Partide en az iki paket varsa aynı akış birleştirme yapılır; küçük segmentler süper pakette birleştirilir, çekirdek tarafından tek seferde segmentlenir.
- UDP birleştirme yalnızca `TUN_F_USO6` müzakeresi başarıyla tamamlanınca etkinleştirilir.
- Her paket, kalıcı 10 baytlık çalışma başlığıyla `writev` yapılır; orijinal paket değiştirilmez.

Gönderimde `EAGAIN` ile karşılaşıldığında yazma hazır olana kadar askıya alınır. Kısa yazma, bazı baytların hâlihazırda hatta gönderildiği anlamına gelir; o paket hata ile birlikte atılır, yeniden denenmez.

### Kontrol Düzlemi

`LinuxTunCtl`, yerel `AF_NETLINK` üzerinden IPv6 adreslerini ve statik rotaları ekler/siler; `ip` veya `ifconfig` çağrılmaz.

- Adres enjekte edilirken `IFA_F_NODAD` etkinleştirilir, çakışan adres algılama gecikmesi atlanır.
- Adres ve rota anlık görüntüleri açılışta, arabirimin durdurulması/başlatılması ve önek çakışmasında yenilenir; normal ekleme çekirdek onayına göre işlenir, adres silindikten sonra rota anlık görüntüsü yeniden okunur çünkü çekirdek aynı anda sabitlenmiş rotanın birincil kaynağını çözer.
- Bir adres yalnızca bir önek tutar; aynı adresin farklı bir öneği önce silinip sonra eklenir, silme işlemi sabitlenmiş rotanın birincil kaynağını temizler.
- `0` metriği çekirdeğin varsayılan önceliği `1024`'e normalize edilir.
- Yalnızca anlık görüntüde kayıtlı rotalar silinir; sistem veya diğer süreçler tarafından oluşturulan aynı hedefli rotalar yanlışlıkla silinmez.
- Offload kapatıldığında cihaz maskesi sıfırlanır.

## Kullanım

```rust
use itun_linux::{LinuxTun, LinuxTunQueue};
use itun_pkt::{PktBatch, PktPool};
use itun_trait::{TunCfg, TunCtl, TunQueue};

fn open(cfg: &TunCfg) -> Result<(itun_linux::LinuxTunCtl, Vec<LinuxTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = LinuxTun::open(cfg)?;
  // Adresler ve rotalar yalnızca arabirim up durumundayken geçerli olur.
  ctl.set_up(true)?;
  if !ctl.udp_gso() {
    // Çekirdek UDP segmentasyon offload'unu müzakere etmedi; gönderim tarafı UDP datagramlarını birleştirmez.
  }
  Ok((ctl, queue_li))
}

async fn serve(queue: &mut LinuxTunQueue, batch: &mut PktBatch) -> itun_trait::Result<()> {
  // Her kuyruğun kendi çekirdeğine bağlanması gerekir; burada yalnızca tek kuyruğun paket alma çağrısı gösterilmektedir.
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

Kontrol düzleminde adres ve rota ekleme/silme:

```rust
use itun_trait::{Ipv6Cidr, Ipv6Route, TunCtl};

fn configure(ctl: &mut impl TunCtl) -> itun_trait::Result<()> {
  let cidr: Ipv6Cidr = "fd00::1/64".parse()?;
  ctl.add_addr(cidr)?;
  // Birincil kaynak, bu arabirimde zaten tanımlanmış bir adres olmalıdır.
  ctl.add_route(Ipv6Route::new("fd00:1::/64".parse()?, Some(cidr.addr()), 100))?;
  Ok(())
}
```

## İzinler

`/dev/net/tun`'u açma, `TUNSETIFF`, arabirim MTU'su ve bayraklarını değiştirme, netlink üzerinden adres ve rota ekleme/silme işlemleri için `CAP_NET_ADMIN` gerekir; genellikle root olarak çalıştırılır.

İzin yetersiz olduğunda işletim sistemi hatası `TunError::PermissionDenied` olarak haritalanır. Crate yetki yükseltme yapmaz; yetki yükseltme veya servis olarak çalıştırma gerekiyorsa `itun`'un `hot` özelliğiyle [elev](https://crates.io/crates/elev) kullanılabilir.

## Arabirim

### `LinuxTun::open`

Cihaz oluşturur ve `(LinuxTunCtl, Vec<LinuxTunQueue>)` döndürür. Yapılandırma geçersizse, kuyruk sayısı 256'yı aşarsa, başlık saklama virtio başlığına sığmazsa, geometri havuz bloğunu aşarsa veya işletim sistemi çağrısı başarısız olursa hata döndürülür.

### `LinuxTunQueue`

`TunQueue<Batch = PktBatch>` uygular; `queue_idx`, `recv_batch`, `send_batch` sağlar. Her kuyruk bağımsız bir çekirdeğe bağlanmalıdır.

### `LinuxTunCtl::set_up`

`SIOCGIFFLAGS` / `SIOCSIFFLAGS` yalnızca `IFF_UP`'u değiştirir, diğer bayrakları korur ve adres ile rota anlık görüntülerini yeniler.

### `LinuxTunCtl::udp_gso`

Cihazın `TUN_F_USO6`'yı kabul edip etmediğini raporlar. Yalnızca doğru olduğunda gönderim tarafı UDP segmentlerini birleştirir.

### `LinuxTunCtl`'in `TunCtl` Uygulaması

`name`, `if_idx`, `mtu`, `set_mtu`, `add_addr`, `del_addr`, `addr_li`, `add_route`, `del_route`, `route_li`, `norm_route` sağlar. MTU, açılış değerinin üzerinde olamaz; adres ve rota silme cihaz kimliğine göre eşleşir, zaten yoksa başarılı sayılır.

## Bağımlılıklar

- [itun_trait](https://crates.io/crates/itun_trait): Kuyruklar, kontrol düzlemi ve adres tipleri.
- [itun_pkt](https://crates.io/crates/itun_pkt): Havuz, IPv6 ayrıştırma, kontrol toplamı ve GRO/GSO.
- [hio](https://atomgit.com/net3/hio): `watch` özelliği tarafından sağlanan dosya tanımlayıcı hazır bekleme.
- [libc](https://crates.io/crates/libc): TUN ioctl ve netlink sistem çağrıları.

## Performans Değerlendirmesi Ayrıntıları

${ ./bench/detail.md }
