# itun_pkt

Təmiz IPv6 virtual şəbəkə adapterləri üçün paket hovuzu, başlıq ayrışdırma, səs-küy filtri, kontrol cəmi və GRO/GSO mühərrikləri.

Platforma backendi ondan paket göndərmək və qəbul etmək üçün istifadə edir, virtual şəbəkə isə ondan enkapsulyasiya və parçalanma üçün istifadə edir; hər iki tərəf eyni bufer həndəsəsini paylaşır, istilik yolunda yükləməni köçürməkdən və ya sıfırlamaqdan qaçınmaq üçün.

[hio_buf](https://crates.io/crates/hio_buf) əsaslı tək-çəkir yaddaş hovuzu, səhifə düzülüşü bloklarına görə qatlı təyinat.

## Performans qiymətləndirməsi

${ ./bench.md }

## Əsas qabiliyyətlər

### Sıfırsız buferlər

`PktPool` `hio_buf::BufPool`-u paketin tələb etdiyi dörd həcm qatına daraldır, tələbatı tək `alloc_one` ilə tamamlayır.

`PktBuf` yükləmənin başlanğıcını, uzunluğunu və təsdiqlənmiş intervalı `init_lo..init_hi` qeyd edir. Yeni blok sıfırlanmır, yalnız API təsdiqlənmiş olmayan baytları `&[u8]` kimi ifadə etməli olduqda uyğun sərhədlər tamamlanır, buna görə paket qəbul yolu heç bir sıfırlama axını yaratmır.

Başlıq və quyşaq rezervləri hər ikisi də imlək offset-dir: `push_head` / `pull_head`, `push_tail` / `pull_tail` redaktələri yükləməni köçürmür, `spare_head_mut` və `spare_tail_mut` təsdiqlənməzdən əvvəl birbaşa rezerv sahəsinə yazılır.

Standart başlıq rezervi 128 bayt, quyşaq rezervi 32 bayt, bir partiyada 64 yuva öncədən təyin olunur. `block_byte` verilmiş həndəsənin düşdüyü hovuz blokunun ölçüsünü qaytarır, `block_cap` eyni blokda başlıq və quyşaq rezervlər çıxarıldıqdan sonra yükləmə tutumunu qaytarır, `cfg_fits_block` paket qəbul həndəsəsinin maksimum hovuz blokuna (IPv6 sabit uzunluq başlığı daxil) sığub-sığmadığını yoxlayır, `max_block_byte` hovuz blokunun yuxarı sərhədini verir.

### Ayrışdırma və filtrasiya

`Ipv6View::parse` sabit uzunluqlu IPv6 başlığı üzərində bir sərhəd yoxlaması aparır və başlıqda elan edilmiş yükləmə uzunluğuna görə görünüşü kəsir; versiya 6 deyilsə və ya elan olunmuş uzunluq buferdən böyükdürsə `None` qaytarır.

`flow_hash` yalnız tək paketlə dəyişməyən sahələri həşəkləyir: axın etiketi, mənbə/məqsəd ünvanları, növbəti başlıq və sabit uzunluq başlığını dərhal davam etdirən TCP/UDP/SCTP portları. Yükləmə uzunluğu, axın kateqoriyası və hop sayı iştirak etmir, beləliklə eyni axının fərqli ölçülü paketləri eyni növbəyə düşür.

Port oxuma nəqliyyat qatı başlığının sabit uzunluq başlığına birbaşa qonşu olmasını tələb edir; genişləndirmə başlıqları olduqda `src_port` və `dst_port` `None` qaytarır, başlıqda gəzmə aparılmır.

`should_keep` yalnız məqsəd ünvanına görə filtr edir, çünki məqsəd ünvanı paketin bu maşına göndərilib-göndərilməyəcəyini müəyyən edir. `FilterCfg::strict` həm `fe80::/10`, həm də `ff00::/8`-i atır; qeyri-IPv6 paketlər həmişə atılır.

### Axın kimliyi

`FlowKey` GRO və mux üçün ortaq axın kimliyidir. `FlowKey::new(src, dst)` iki `u128` ünvanla yalnız ünvan cütündən ibarət açar yaradır, `addr_hash` ünvan cütünün həşəyi qaytarır, mux axın keşi onu qrup seçimi üçün istifadə edir. Sahələr daxili realləşməyə aiddir və ictimai interfeysə daxil deyil.

### Kontrol cəmi

Kontrol cəmi realləşməsi RFC 1071-ə əsasən yerli qəp-qaymaq ardıcıllığındakı 32-bit sözləri 8 parallel `u64` cəmləmə kanalında toplayıb 16 bitə qatlayır, uzun asılılıq zəncirlərindən qaçır və avtomatik vektorlamaya şərait yaradır.

- `inet_csum` bir bayt bloğunu çağırıcı tərəfindən verilən ilkin cəmə əlavə edir.
- `ipv6_pseudo_sum` IPv6 pseudo-başlığının cəminə əlavə edir; `compute_partial_csum` offload cihazının birbaşa davam etdirməyə imkan verən qismən cəmi qaytarır.
- `fill_l4_csum` sabit uzunluqlu IPv6 TCP/UDP paketlərini qəbul edir, yerində kontrol cəmi sahəsini sıfırlayıb tam qiyməti yazır; başlıq kəsilib, uzunluq sahəsi ziddiyyətli və ya protokal dəstəklənmirsə `false` qaytarır və paketi dəyişdirmir.
- Hesab nəticəsi 0 olduqda `0xffff` yazılır, qarşı tərəfin sıfır sahəsini "kontrol cəmi aktiv deyil" kimi təfsir etməsindən qaçınmaq üçün.

### Qəbul birləşdirməsi

`GroTable::coalesce` bir partiyada altılı (`NetId` daxil) əsasən eyni axının parçalarını xətt üzrə birləşdirir, qalan paketlərin ilkin ardıcıllığını qoruyub birləşdirilən sayı qaytarır.

Yalnız məlumat daşıyan TCP ACK segmentləri birləşdirilir; əl sıxma, bağlantının kəsilməsi və digər bayraqlı segmentlər iştirak etmir. UDP əsasən birləşdirilmir, `coalesce_with(batch, true)` ilə aktivləşdirilir, razılaşdırılmış UDP parçalanma offload göndərmə yolu üçün istifadə olunur.

Birləşdirmə IPv6 16-bit yükləmə uzunluğu yuxarı sərhədini və hovuz blok yuxarı sərhədini nəzərə alır: sərhəd keçəndə cari birləşmə sona çatır, ardıcı parçalar yeni birləşmə başlığı olur. Hər dəyişdirilmiş birləşmə yalnız partiya sona çatanda nəqliyyat qatı kontrol cəmini bir dəfə yenidən hesablayır, dəyişdirilməyən paketlər ilkin kontrol cəmini qoruyur.

`UDP_GSO_SEG_MAX` nüvənin tək bir UDP GSO süper-paketində qəbul etdiyi parça yuxarı sərhədini göstərir (köhnə nüvələrdə 64 idi), göndərən tərəfdəki birləşdirmə bu sərhədi keçməməlidir.

### Göndərmə parçalanması

`gso_split` bir TCP/UDP süper-paketini `PktMeta::gso_size` əsasınca parçalayıb çıxış partiyasına əlavə edir, son parça qalan baytları götürür; hər parça mənbə paketinin `net_id` və `flow_hash`-ini irs qəbul edir və GSO deskriptorunu təmizləyir. `gso_split_with` hər parça üçün baş və quyşaq rezervlərini təyin etməyə imkan verir, növbənin öz həndəsi sözlərini yerinə yetirməsi üçün.

`GSO_SEG_MAX` bir dəfə açılan parça sayını məhdudlaşdırır, ki, çox kiçik `gso_size` bir paketi on minlərlə təyinataya çevirməsin. Sıfır yükləməli süper-paket hələ də bir adi paket yaradır. TCP parçalanması sıra nömrəsini artırır və yalnız son parçada `FIN`/`PSH`-i saxlayır; ilk parça `CWR`-i saxlayır.

Parçalanma uğursuz olduqda, çıxış partiyasına artıq əlavə edilmiş ön parçalar mövcud qalır, çağırıcı həmin partiyayı geri çəkməli və ya atmalıdır, yarım hazır məhsulu xətə buraxa bilməz.

`wire_ready` bütün partiyanı offload cihazı olmadan birbaşa göndərməyə uyğun formada dəyişdirir: süper-paketlər ilkin ardıcıllıqla parçalarla əvəz olunur, çölənməli kontrol cəmləri yerində tamamlanır. Dəyişdirilməyən paketlər partiyadan çıxarılır, bütün turun uğursuz olmasına icazə verilmir, çünki qalan hər paket olduğu kimi xətə buraxıla bilməlidir. Partiyada offload paketi olmadıqda yalnız bir dəfə deskriptor yoxlanışı aparılır, məlumatlara toxunulmur.

### Test alətləri

`test-util` xüsusu kontrol cəmi düzgün olan `udp6`, `udp6_flow`, `tcp6` paket qurucuları, eləcə də ünvan və portları mübadilə edib kontrol cəmini yenidən hesablayan `echo_swap` təmin edir; test, nümunə və standart kitablara ortaq istifadə üçün.

## İstifadə

Aşağıdakı axın `examples/pkt_pool.rs`-i ilə uyğundur: hovuzdan bir paket təyin et, IPv6/UDP yükləməsini yaz, başlığı ayrışdır, sonra kontrol cəmini tamamla.

```rust
use itun_pkt::{
  DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, Ipv6View, PROTO_UDP, PktPool, fill_l4_csum,
};
use itun_trait::{TunError, TunPkt};

const SRC: [u8; 16] = [0x20, 0x01, 0x0d, 0xb8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2];
const DST: [u8; 16] = [0x20, 0x01, 0x0d, 0xb8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1];

fn udp_packet(payload: &[u8]) -> Vec<u8> {
  let l4_len = 8 + payload.len();
  let mut wire = vec![0_u8; IPV6_HDR_LEN + l4_len];
  wire[0] = 0x60;
  wire[4..6].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[6] = PROTO_UDP;
  wire[7] = 64;
  wire[8..24].copy_from_slice(&SRC);
  wire[24..40].copy_from_slice(&DST);
  wire[40..42].copy_from_slice(&5000_u16.to_be_bytes());
  wire[42..44].copy_from_slice(&5001_u16.to_be_bytes());
  wire[44..46].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[48..].copy_from_slice(payload);
  wire
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
  let raw = udp_packet(b"hello itun");
  let pool = PktPool::new();
  let mut pkt = pool.alloc_one(DEF_HEADROOM, DEF_TAILROOM, raw.len())?;
  if !pkt.put_payload(&raw) {
    return Err(TunError::NoSpace.into());
  }

  let (flow_hash, payload_len, dst_port) = {
    let view = Ipv6View::parse(pkt.payload()).ok_or("IPv6 paketi deyil")?;
    (view.flow_hash(), view.payload_len(), view.dst_port())
  };

  // Kontrol cəmi sahəsi ilkin olaraq sıfırdır, fill_l4_csum yerində tamamlayacaq.
  if !fill_l4_csum(pkt.payload_mut()) {
    return Err("Kontrol cəmi hesablaması uğursuz oldu".into());
  }
  println!(
    "flow_hash={flow_hash:#x}, payload_len={payload_len}, dst_port={dst_port:?}, headroom={}, tailroom={}",
    pkt.headroom(),
    pkt.tailroom()
  );
  Ok(())
}
```

## İnterfeys

### `PktPool::alloc_one`

`headroom + tailroom + cap` əsasınca minimal boş ölçə qatı seçilib tək boş paket təyin olunur. Üçü də sıfırdır, toplama overflow olur və ya sığacaq qat yoxdursa `NoSpace` qaytarılır. Ölçə qatı tələb olunanndan böyük ola bilər, artıq quyşaq rezervinə əlavə olunur.

### `PktBuf::rx_buf_mut`

`head - prefix`-dən blokun sonunadək yazıla bilən pəncərə qaytarır, baytlar "mümkün ki, təsdiqlənmiş deyil" vəziyyətində qalır. Backend nüvə oxuma imlecini birbaşa bu pəncərəyə qoyur, əvvəl sıfırlamır.

### `PktBuf::commit_rx`

Qəbul çağırışı qayıtdıqdan sonra, həqiqətən yazılmış `total` bayt yükləmə kimi təsdiqlənir və başlanğıc `prefix` qədər irəli süzülür. Bu `unsafe` metoddur: `true` qayıtdıqda, nüvə həmin pəncərənin ilk `total` baytını artıq təsdiqləməli olur.

### `PktBuf::put_payload`

Bir bayt bloğunu yükləmənin sonuna əlavə edir, hədəf sahəyə birbaşa yazır, əvvəlcədən sıfırlamır. Məkan çatmazsa `false` qaytarılır, paket dəyişdirmir.

### `PktBatch`

`new` bir partiya yuvanı öncədən təyin edir, `with_capacity` tutumu fərdiləşdirir; `drain` və `drain_prefix` alt vektoru qoruyub elementləri təmizləyir; `retain` yerində şərtlərə uyğun paketləri saxlayır. Partiya eyni zamanda `TunBatch`-i realləşdirir, buna görə `alloc_one` birbaşa məxsus olduğu hovuzdan təyin edə bilər.

### `Ipv6View::parse`

Sabit uzunluqlu IPv6 başlığını ayrışdırıb elan olunmuş yükləmə uzunluğunu yoxlayır. Qayıtdılan görünüş paketin prefiksini ibrət götürür, sonrakı oxuma/yazma mümkün qədər tez ibrəti bitirməlidir.

### `Ipv6View::should_keep`

Məqsəd ünvanına görə saxlanılıb-saxlanılmayacağını müəyyən edir. Müstəqil `should_keep(pkt, cfg)`-ya ekvivalentdir, sonuncu sadəcə ayrışdırma və qərarın birləşməsidir.

### `Ipv6View::flow_hash`

Axın həşəyi qaytarır, növbə seçimi və axın təfavünü qorumaq üçün istifadə olunur. Genişləndirmə başlıqları xəta verməz, yalnız port sahəsi oxunmaz kimi qəbul edilir.

### `FlowKey`

GRO və mux üçün ortaq axın kimliyi. `FlowKey::new(src, dst)` iki `u128` ünvanla yalnız ünvan cütündən ibarət açar yaradır, `addr_hash` ünvan cütünün həşəyi qaytarır, mux axın keşi üçün qutu seçimi təmin edir. Sahələr daxili realləşmədir, ictimai interfeysə aid deyil.

### `fill_l4_csum`

Sabit uzunluqlu IPv6 TCP/UDP paketlərini kontrol cəmi ilə tamamlayır. Yalnız bu crate-da tam dekodlaşdırıla bilən nəqliyyat qatı başlıqlarını qəbul edir; digər protokollar və ya deformasiya olunmuş paketlər `false` qaytarır.

### `GroTable::coalesce`

Yerdə birləşdirir və birləşdirilən sayı qaytarır. `coalesce_with(batch, udp)` UDP-nin birləşdirilib-birləşdirilməyəcəyini idarə edir; UDP parçalanma offload təsdiqlənməmiş göndərmə yolları `false` ötməlidir.

### `gso_split` / `gso_split_with`

Deskriptora görə süper-paketni parçalayıb çıxış partiyasına əlavə edir. Standart olaraq 128/32 bayt rezerv istifadə olunur; növbə digər həndəsə sözü verirsə `gso_split_with` istifadə olunur.

### `GSO_SEG_MAX`

Tək `gso_split` açılışında parça yuxarı sərhədi, 2048-də qatılaşdırılıb.

### `wire_ready`

Partiyada bütün GSO və ya kontrol cəmi çölənməli paketləri birbaşa xətə buraxıla bilən adi paketlərə çevirir. Offload paketi olmadıqda xərc yalnız hər paket üçün bir deskriptor yoxlanışı olur.

### Kontrol cəmi köməkçi funksiyaları

- `inet_csum(data, initial)`: Bir bayt bloğunu RFC 1071 əsasınca çağırıcının 64-bit ilkin cəminə əlavə edir.
- `csum_fold(acc)`: 64-bit cəmləyicini 16-bit əks cəm formasına qatlayır.
- `ipv6_pseudo_sum(src, dst, l4_len, proto)`: IPv6 pseudo-başlığının qismən cəmi.
- `compute_partial_csum(...)`: Offload cihazının birbaşa davam etdirməsi üçün kontrol cəmi toxumunu qaytarır.

### Protokol sabitləri

`IPV6_HDR_LEN` 40-dır; `PROTO_TCP`, `PROTO_UDP`, `PROTO_ICMPV6` müvafiq olaraq 6, 17, 58-dir, paket qurulumu və ayrışdırma qərarları üçün istifadə olunur.

### Həndəsə və filtrasiya köməkçi funksiyaları

- `block_byte(headroom, tailroom, mtu)`: Həmin həndəsənin düşdüyü hovuz blokunun bayt sayını qaytarır, sığmazsa `None` qaytarır.
- `block_cap(headroom, tailroom, mtu)`: Həmin hovuz blokundan baş və quyşaq rezervlər çıxarıldıqdan sonra yükləmə tutumunu qaytarır, sığmazsa `None` qaytarır.
- `cfg_fits_block(headroom, tailroom, mtu)`: Paket qəbul həndəsəsinin maksimal hovuz blokuna sığub-sığmadığını yoxlayır, IPv6 sabit başlığı nəzərə alınmışdır.
- `max_block_byte()`: Hovuz blokunun yuxarı sərhədi.
- `should_keep(pkt, cfg)`: Bir paketin ayrışdırıb saxlanılıb-saxlanmaması barədə qərar verir; `FilterCfg::strict()` kanal-lokal və qrup yayım məqsəd ünvanlarını atır.

### Test paket qurucuları

`test-util` xüsüsu `udp6`, `udp6_flow`, `tcp6` və `echo_swap`-i ixrac edir. Onlar kontrol cəmi düzgün paketlər yaradır, test, nümunə və standart kitablara yenidən istifadə üçün; buraxılış quruluşuna daxil deyil.

## Asılılıqlar

- [itun_trait](https://crates.io/crates/itun_trait): Paket və partiya müqaviləsi, `PktMeta` və `TunError`.
- [hio_buf](https://crates.io/crates/hio_buf): Səhifə düzülüşü blok hovuzu və ölçə qatları.
- [ihash](https://crates.io/crates/ihash): Axın həşəyi.

## Performans qiymətləndirməsi ətraflı

${ ./bench/detail.md }
