# itun_mux

Bir neçə müstəqil virtual şəbəkə eyni bir TUN cihazını paylaşsın.

İdarəetmə müstəvisi əvvəlcə hər şəbəkənin ünvan və marşrut prefikslərinin bir-biri ilə üst-üstə düşmədiyini təsdiqləyir, sonra hər dəyişikliyi minimum artıma sıxır; məlumat müstəvisi təyinat ünvanına görə ən uzun prefiks uyğunluğu ilə paylayır və məhdud axın keşi ilə təsdiqlənmiş axınları müvafiq şəbəkəyə bərkidir.

Eyni hostda bir neçə örtük şəbəkəsi işlədib bütün trafikin bir virtual şəbəkə kartını və bir dəst nüvəyə bərkidilmiş qəbul/göndərmə dövrəsini paylaşmasını istədiyiniz ssenarilər üçün uyğundur.

## Performans qiymətləndirməsi

${ ./bench.md }

## Əsas imkanlar

### Qarşılıqlı istisna iddiası

`MuxClaim` bir şəbəkənin tutacağı yerli ünvanları, marşrutları və MTU-nu təsvir edir. Hər iki tərəfin siyahıları çoxluq kimi işlənir: çeşidlənir, təkrarlar çıxarılır və sonra müqayisə edilir; çağıranın verdiyi sıra artıma təsir etmir.

Eyni bəyanat daxilində eyni ünvan üçün yalnız ən geniş prefiks, eyni təyinat prefiksi üçün yalnız ən aşağı metric saxlanılır; bu, kernelin nəticədə saxladığı qeydlərlə uyğundur.

`ClaimTable::upsert` əvvəlcə bütün yoxlamaları aparır, sonra bir dəfəyə təqdim edir:

- Ünvan bəyan edilə bilən olmalıdır; link-local, multicast, loopback və təyin edilməmiş ünvanlar `NotSupported` qaytarır.
- Marşrutun üstünlük verilən mənbəyi bu şəbəkənin ünvanına aid olmalıdır, əks halda `Conflict` qaytarılır. Kernel ünvan yox olduqda marşrutun üstünlük verilən mənbəyini açır; başqa şəbəkə həmin ünvanı sildikdə bu bəyanat cihazdan daim irəlidə qalır və sonrakı heç bir artım bunu düzəldə bilməz.
- Yeni bəyanat qalan şəbəkələrin ünvanları və marşrut prefiksləri ilə üst-üstə düşməməlidir, əks halda `Conflict` qaytarılır; rədd edilən bəyanat yarımçıq tətbiq olunmur.

Ünvan prefiks dəyişdikdə onu bərkidən marşrutlarla birlikdə yenidən yazılır ki, ünvan geri qaytarıldıqdan sonra üstünlük verilən mənbə bərpa olunsun; ünvan birdəfəlik silindikdə həmin şəbəkənin onu bərkidən marşrutları üstünlük verilən mənbəni təmizləyir.

### Minimum artım və uğursuzluq bərpası

`MuxDelta` yalnız həqiqətən dəyişən qeydləri daşıyır: ünvan əlavə etmə/silmə, marşrut əlavə etmə/silmə, yeni minimum MTU və ya “MTU bəyan edən sonuncu şəbəkə ayrıldı” işarəsi.

`ClaimTable::sync_ctl` artımı sinxron cihaz handle-inə tətbiq edir; üçüncü parametr cihaz açılarkən olan MTU-dur: MTU bəyan edən sonuncu şəbəkə ayrıldıqda onunla bərpa edilir.

- Tətbiqdən əvvəl artımın hələ də cari cədvələ uyğun olduğu yoxlanılır, o cümlədən paylaşılan MTU. Bu müddətdə yeni bəyanat artım yaradıbsa, köhnə artım `Superseded` qaytarır və cihazı köhnə vəziyyətə qaytarmır.
- Ünvanlar və marşrutlar əvvəlcə tətbiq olunur, MTU ən sonda göndərilir; cihaz hansısa MTU-nu rədd etdikdə eyni artımdakı ünvanlar və marşrutlar buna görə ilişib qalmır.
- Silmə əlavə etmədən əvvəl gəlir, ünvan qısa müddət ərzində iki dəfə görünmür; cihazın artıq uyğunlaşdırdığı qeydlər atlanır, buna görə eyni artımın təkrar tətbiqi idempotentdir.
- Ünvanın silinməsi onu bərkidən marşrutun üstünlük verilən mənbəyini təmizləyir, buna görə marşrut snapşotu ünvan mərhələsindən sonra oxunur ki, sonrakı əlavə həmin sətri yenidən yaza bilsin.

Hər hansı addımın uğursuzluğu cədvəli təmir gözləyən kimi işarələyir. Növbəti bəyanat dəyişikliyi cari bütün qeydləri yenidən bildirəcək və uğursuz artımın tamamlanmamış silmələrini tamamlayacaq; əks halda çıxarılmış şəbəkənin ünvanları və ya marşrutları cihazda daimi qalacaq.

`ClaimTable::submit` asinxron `CtlSink` vasitəsilə təqdim edir və eyni yenilik yoxlaması və uğursuzluq uçotunu təkrar istifadə edir. `MuxDelta::submit` cədvəlin mövcud olmadığı xam təqdimat girişidir: o, cihaz snapşotunu müqayisə edə və ya artımın hələ də cari olub-olmadığını yoxlaya bilmir; yalnız `ClaimTable` əldə edilə bilməyən yerlər üçün uyğundur.

### Kilidsiz yönləndirmə

`MuxRouter` prefiks uzunluğuna görə heş qabları qurur və ən uzun prefiksdən ən qisaya doğru sorğulayır; eyni axının mənbə ünvanı təyinat prefiksi daxilində deyilsə, həm də uyğun gələn şəbəkəyə aid olmalıdır.

Qəbul və göndərmə yolları heç bir kilid götürmür, atom dəyişənlərə toxunmur, hər paket üçün heap ayırması etmir və aralıq müvəqqəti partiyadan keçmir:

- `dispatch_rx` təyinat ünvanına görə şəbəkə seçir, mənbə ünvanının aidiyyətini yoxlayır, `PktMeta::net_id`-yə yazır və sonra orijinal sıra ilə callback-ə ötürür.
- `collect_tx` yalnız təyinat ünvanının göndərən şəbəkəyə aid olduğunu yoxlayır. Virtual şəbəkə cihaz handle-ini saxlayan eyni prosesin kodu olduğundan, mənbə ünvanı saxtalaşdırması bu qatın qoruya biləcəyi sərhəd deyil; yalnız təyinatın yoxlanması şəbəkəyə link-local mənbə ünvanından qanuni şəkildə istifadə etməyə də imkan verir.

`FlowCache` `itun_pkt::FlowKey`-in ünvan cütünü açar kimi istifadə edir, `addr_hash` ilə qrup seçir, 4 yollu set-assosiativdir, sabit yuxarı hədd `FLOW_CACHE_LIMIT` (4096 qeyd), qeydlər `FLOW_TTL_SEC` (180 saniyə) istifadəsiz qaldıqdan sonra vaxtı keçmiş olur. Tip `itun_pkt` tərəfindən təyin edilir, `itun_mux` artıq eyni adlı tipi ixrac etmir. Bütün cədvəlin təmizlənməsi nəsil nömrəsi vasitəsilə sabit vaxtda tamamlanır və heap-ə toxunmur.

Prefiks siyahısı dəyişməyən isti yeniləmə (məsələn, yalnız MTU-nun tənzimlənməsi) axın keşini saxlayır; istənilən prefiks dəyişikliyi keşi təmizləyir, çünki keşdəki şəbəkə onu bərkidən təyinat ünvanına artıq sahib olmaya bilər.

### Fasad

`Mux` eyni vaxtda `ClaimTable` və `MuxRouter`-i saxlayır. Bir bəyanat dəyişikliyi idarəetmə cədvəlini, marşrut prefikslərini və artımı birlikdə yeniləyir; yalnız cədvəlin yenilənib marşrutların unudulmasının qarşısını alır ki, trafik çıxarılmış şəbəkəyə göndərilməyə davam etməsin.

İki obyekt də ayrıca istifadə oluna bilən qalır: idarəetmə müstəvisini və məlumat müstəvisini fərqli nüvələrdən idarə etmək lazım olduqda, `ClaimTable` ilə `MuxRouter`-i birbaşa birləşdirmək kifayətdir.

## İstifadə

Aşağıdakı axın `examples/claim_router.rs` ilə eynidir: iki üst-üstə düşməyən prefiks bəyan edilir, ziddiyyətli bəyanatın rədd edildiyi yoxlanılır, sonra paketlər təyinat prefiksinə görə uyğun şəbəkəyə verilir.

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use itun_mux::{ClaimTable, MuxClaim, MuxRouter};
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, Ipv6Route, NetId, TunBatch, TunError, TunPkt};

/// IPv6/UDP paketi qurur; yönləndirmə yalnız ünvanları oxuyur, nəqliyyat qatının yoxlama cəmini yoxlamır.
fn udp_packet(src: Ipv6Addr, dst: Ipv6Addr, payload: &[u8]) -> Vec<u8> {
  let l4_len = 8 + payload.len();
  let mut wire = vec![0_u8; IPV6_HDR_LEN + l4_len];
  wire[0] = 0x60;
  wire[4..6].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[6] = PROTO_UDP;
  wire[7] = 64;
  wire[8..24].copy_from_slice(&src.octets());
  wire[24..40].copy_from_slice(&dst.octets());
  wire[40..42].copy_from_slice(&4000_u16.to_be_bytes());
  wire[42..44].copy_from_slice(&9_u16.to_be_bytes());
  wire[44..46].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[48..].copy_from_slice(payload);
  wire
}

fn main() -> Result<(), Box<dyn Error>> {
  let net_a = NetId(1);
  let net_b = NetId(2);
  let cidr_a: Ipv6Cidr = "2001:db8:a::1/64".parse()?;
  let cidr_b: Ipv6Cidr = "2001:db8:b::1/64".parse()?;
  let claim_a = MuxClaim {
    addr_li: vec![cidr_a],
    route_li: vec![Ipv6Route::new("2001:db8:a::/64".parse()?, Some(cidr_a.addr()), 10)],
    mtu: Some(1500),
  };
  let claim_b = MuxClaim {
    addr_li: vec![cidr_b],
    route_li: vec![Ipv6Route::new("2001:db8:b::/64".parse()?, Some(cidr_b.addr()), 10)],
    mtu: Some(1400),
  };

  let mut table = ClaimTable::new();
  let delta_a = table.upsert(net_a, claim_a.clone())?;
  let delta_b = table.upsert(net_b, claim_b.clone())?;
  println!(
    "net_a +{} ünvan +{} marşrut; net_b +{} ünvan +{} marşrut; qüvvədə olan MTU={:?}",
    delta_a.add_addr_li.len(),
    delta_a.add_route_li.len(),
    delta_b.add_addr_li.len(),
    delta_b.add_route_li.len(),
    table.effective_mtu()
  );

  // Bir ünvan və ya marşrut yalnız bir şəbəkəyə aid ola bilər; üst-üstə düşən bəyanat tətbiqdən əvvəl rədd edilir.
  let conflict = table.upsert(
    NetId(3),
    MuxClaim {
      addr_li: vec![cidr_a],
      ..MuxClaim::default()
    },
  );
  assert!(conflict.is_err());

  let mut router = MuxRouter::new();
  router.upsert(net_a, &claim_a);
  router.upsert(net_b, &claim_b);

  let mut rx = PktBatch::new(PktPool::new());
  for raw in [
    udp_packet("2001:db8:a::2".parse()?, "2001:db8:a::9".parse()?, b"net-a"),
    udp_packet("2001:db8:b::2".parse()?, "2001:db8:b::9".parse()?, b"net-b"),
  ] {
    let mut pkt = rx.alloc_one(DEF_HEADROOM, DEF_TAILROOM, raw.len())?;
    if !pkt.put_payload(&raw) {
      return Err(TunError::NoSpace.into());
    }
    rx.push(pkt);
  }

  router.dispatch_rx(&mut rx, &mut |net, pkt| {
    println!("Marşrut {net:?}, yük {} bayt", pkt.payload().len());
  });
  Ok(())
}
```

Artımı cihaza tətbiq edərkən sinxron handle istifadə edin:

```rust
use itun_mux::{ClaimTable, MuxClaim};
use itun_trait::{TunCfg, TunCtl};

fn apply(ctl: &mut impl TunCtl, table: &mut ClaimTable, cfg: &TunCfg) -> itun_trait::Result<()> {
  let delta = table.upsert(itun_trait::NetId(1), MuxClaim::default())?;
  // Üçüncü parametr cihaz açılarkən olan MTU-dur; MTU bəyan edən sonuncu şəbəkə ayrıldıqda onunla bərpa olunur.
  table.sync_ctl(ctl, &delta, cfg.mtu)
}
```

## İnterfeys

### `ClaimTable::upsert`

Bir şəbəkənin tam bəyanatını əvəz edir və minimum artım qaytarır. Yoxlama uğursuz olduqda nə cədvəl, nə də cihaz dəyişir.

### `ClaimTable::add_addr` / `del_addr`

Mövcud bəyanata bir ünvan əlavə edir və ya onu silir və artım qaytarır. Ünvan artıq bəyanatdadırsa və ya artıq mövcud deyilsə, boş artım qaytarılır və sistem çağırışı yaranmır.

### `ClaimTable::add_route` / `del_route`

Mövcud bəyanata bir marşrut əlavə edir və ya onu silir və artım qaytarır. Marşrut əvvəlcə şəbəkə ünvanına görə normallaşdırılır, sonra müqayisəyə qatılır.

### `ClaimTable::remove`

Bir şəbəkəni çıxarır və onun azad etdiyi bütün ünvanları və marşrutları qaytarır.

### `ClaimTable::claim` / `effective_mtu`

Bir şəbəkənin cari bəyanatını və bütün qoşulmuş şəbəkə bəyanatlarının minimum MTU-sunu oxuyur.

### `ClaimTable::sync_ctl`

Artımı `TunCtl`-ə tətbiq edir. Əvvəlcə yeniliyi yoxlayır, uğursuzluqda təmir gözləyən vəziyyəti qeyd edir; MTU ən sonda göndərilir.

### `ClaimTable::submit`

Artımı `CtlSink` vasitəsilə asinxron təqdim edir; yoxlama və uğursuzluq uçotu `sync_ctl` ilə eynidir.

### `MuxDelta::is_empty`

Artımın heç bir cihaz əməliyyatı ehtiva etmədiyini müəyyən edir.

### `MuxDelta::submit`

`ClaimTable` olmadıqda artımı birbaşa təqdim edir: əvvəlcə silir, sonra əlavə edir, ən sonda MTU. Yenilik yoxlana bilmir; təkrar təqdimat yalnız cihaz əməliyyatlarının idempotentliyinə əsaslanaraq yekunlaşır.

### `MuxRouter::upsert`

Bir şəbəkəyə məxsus təyinat prefikslərini quraşdırır və ya əvəz edir. Prefiks siyahısı normallaşdırıldıqdan sonra müqayisə edilir; yalnız siyahı dəyişdikdə qablar yenidən qurulur və axın keşi təmizlənir.

### `MuxRouter::remove`

Şəbəkəni çıxarır və bərkidilmiş axınları təmizləyir.

### `MuxRouter::dispatch_rx`

Təyinat ünvanına görə ən uzun prefiks uyğunluğu ilə seçir, mənbə ünvanının aidiyyətini yoxlayır, `net_id`-yə yazdıqdan sonra callback-ə ötürür. Uyğun gəlməyən və ya mənbəyi həmin şəbəkəyə aid olmayan paketlər atılır.

### `MuxRouter::collect_tx`

Təyinat ünvanı `net`-ə aid olan paketləri şəbəkə kartının çıxış partiyasına birləşdirir və `net_id`-yə yazır; qalan paketlər atılır.

### `MuxRouter::flow_len`

Cari bərkidilmiş axınların sayını qaytarır; keş titrəməsini müşahidə etmək üçündür.

### `FlowCache::get` / `insert`

Açıq keş sorğusu və yazma interfeysləri; açar tipi `itun_pkt`-dən gəlir:

```rust
use itun_mux::FlowCache;
use itun_pkt::FlowKey;
use itun_trait::NetId;

fn pin_flow(cache: &mut FlowCache, src: u128, dst: u128, now_sec: u64) -> Option<NetId> {
  // Yalnız ünvan cütünü ehtiva edən açar; qalan sahələr itun_pkt-in daxili implementasiyasıdır.
  let key = FlowKey::new(src, dst);
  cache.insert(key, NetId(1), now_sec);
  cache.get(key, now_sec)
}
```

`get` zaman damğasını yeniləmir; `insert` qrup dolduqda vaxtı keçmiş qeydi və ya ən köhnə qeydi əvəz edir.

### `Mux`

`new`, `upsert`, `remove`, `router_mut`. `upsert` bəyanat cədvəlini və marşrut prefikslərini eyni vaxtda yeniləyir; rədd edildikdə hər iki tərəf də dəyişmir.

## Asılılıqlar

- [itun_trait](https://crates.io/crates/itun_trait): ünvanlar, marşrutlar, `TunCtl`, `CtlSink` və `NetId`.
- [itun_pkt](https://crates.io/crates/itun_pkt): IPv6 analizi, paket partiyası və axın keşi açarı `FlowKey`.
- [ihash](https://crates.io/crates/ihash): prefiks cədvəli və axın keşi heşi.
- [coarsetime](https://crates.io/crates/coarsetime): axın keşi üçün qaba dənəli saat.

## Performans qiymətləndirməsi təfərrüatları

${ ./bench/detail.md }
