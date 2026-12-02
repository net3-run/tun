# itun_pkt

Poola pakêta, analîza serê, parastina berhevokê, checksum û motorê GRO/GSO ji bo kartên tora nîşanbar ên tenê IPv6.

Backenda platformê ew bikar tîne bo barkirina pakên şandin û wergirtinê, tora nîşanbar jî ew bikar tîne ji bo pakekirin û parçekirinê; her du alî geometrîya heman bufferê parve dikin, da ku li ser rêyên germ barê nêçîn an sifir nekin.

Poola bîramê ya yek-hîzekî li ser [hio_buf](https://crates.io/crates/hio_buf), belavbûna qatkirî li gorî blokên hevwecûha-penajeyî.

## Nirxandina performansê

${ ./bench.md }

## Hêzên bingehîn

### Buffera bê-sifirkirin

`PktPool` `hio_buf::BufPool` kêm dike bo çar qatên mezinayiyê yên pakêt pêwîst in, xweşbûnê bi yek `alloc_one` temam dike.

`PktBuf` destpêka barê, dirêjahî û navbera sazkirî `init_lo..init_hi` tomar dike. Blokên nû nêçîn sifir nabin; tenê dema API divê baytên ne-sazkirî wek `&[u8]` nîşan bide, sînorê li hember tê tijîkirin, lewma rêya wergirtina pakêta bi temamî nikare qezenca sifirkirinê çêbike.

Cihê ser û cihê paş her du nîşandera nîşanker in: guherandinên `push_head` / `pull_head`, `push_tail` / `pull_tail` barê nêçînin, `spare_head_mut` û `spare_tail_mut` berî belavkirinê rasterast li qada jiyanî dinivîsin.

Bi awayê xwebê, cihê ser 128 byte e, cihê paş 32 byte e, yek kom 64 cih pêş-ve dide. `block_byte` mezinahiya bloka poolê ya ku geometrîya dayî lû dibe vedigere, `block_cap` kapasîteya barê heman blokê piştî jêbirina ciha ser û paş vedigere, `cfg_fits_block` dinirxîne ka geometrîya wergirtinê dikeve bloka herî mezin a poolê (bi serê fîkseyî yê IPv6) an na, `max_block_byte` sînorê bloka poolê dide.

### Analîz û parastin

`Ipv6View::parse` yek kontrola sînorê li ser serê fîkseyî yê IPv6 dike, û li gorî dirêjahiya barê ya li ser de hatiye deklarkirin dîtina birêve; dema versiyon ne 6 be an dirêjahiya deklare ji bufferê derbas bibe, `None` vedigere.

`flow_hash` tenê beşên ku bi paketa tenê naguherin hash dike: nîşana lêranê, navnîşeya çavkanî/merasîmê, serê piştre, û portên TCP/UDP/SCTP yên li serî serê fîkseyî. Dirêjahiya barê, kategoriya meylê û hejmara pêlşê beşdar nabin, lewma pakên cûda-mezinayî yên heman lêranê di heman rêzikê de diçin.

Xwendina portan ji serê qata veguhastinê pêwîst e ku tenê li serî serê fîkseyî be; dema serên firehkirî hebin, `src_port` û `dst_port` `None` vedigerin, li ser serê nêçîn nakin.

`should_keep` tenê li gorî navnîşeya meresî parastin dike, ji ber ku navnîşeya meresî diyar dike ka pakêt bo ev makîneyê hate şandin yan na. `FilterCfg::strict` hem `fe80::/10` û hem jî `ff00::/8` vedide; pakên ne-IPv6 her dem tên avdan.

### Nasyona lêranê

`FlowKey` nasyona lêranê ya ku GRO û mux parve dikin e. `FlowKey::new(src, dst)` bi du navnîşeyên `u128` kîjanekê çêdike ku tenê cûpaya navnîşeyan dihewîne, `addr_hash` hashê cûpaya navnîşeyan vedigere, cache'ya lêranê ya mux ew bikar tîne ji bo hilbijartina komê. Beş bi belavbûna navxweyî ne, nêçîn di rûyê giştî de.

### Checksum

Encamandina checksum li gorî RFC 1071 bi peyva 32-bit yên endiya xweyî li ser 8 kanala paralel a `u64` kom dike, paşê dikişîne 16-bit, zincîrên bijartina dirêj hêl dike û vekirinê xweber hêsan dike.

- `inet_csum` komek baytan di koma destpêkê ya ku bixerêker dayî de kom dike.
- `ipv6_pseudo_sum` serê safsarî yê IPv6 kom dike; `compute_partial_csum` koma nîvê ya ku amûra derxistinê dikare rasterast kom bikin vedigere.
- `fill_l4_csum` pakên TCP/UDP bi serê fîkseyî yê IPv6 qebûl dike, qada checksumê li cihê xwe sifir dike û nirxa temam dinivîse; dema ser hate birandin, qada dirêjahiyê xwe-berxweber be an protokola nehatiye piştgirîkirin, `false` vedigere û pakêta naguhêre.
- Dema encama hesabkirî 0 be, `0xffff` dinivîse, da ku aliyê din qada sifirê wek "checksum nehatiye çalakkirin" fêm neke.

### Civîna wergirtinê

`GroTable::coalesce` di nav yek komê de parçeyên heman lêranê bi cûçeyê şeş (bi `NetId`) bi awayê xêzikî yek dike, rêza aslî ya pakên zindî dihêle, hejmara yekkirî vedigere.

Tenê parçeyên TCP ACK bi dayî têne yekirin; destpak, têkçûna zincîrê û parçeyên bi nîşaneên din beşdar nabin. UDP bi xweber nayê yekirin, `coalesce_with(batch, true)` wê çalak dike, ji bo rêyên şandinê yên ku derxistina parçeyên UDP lê hatiye danîştin.

Civîn sînorê dirêjahiya 16-bit ya barê IPv6 û sînorê bloka poolê bi rê ve dibe: dema sînor ji der bibe, civîna niha dawî dibe, parçeyên paş serê civîna nû dibin. Her civîna guhêrî li dawiya komê tenê yek car checksumê qata veguhastinê ji nû ve hesibandin dike, pakên neguhêr checksuma xwe ya aslî diparêzin.

`UDP_GSO_SEG_MAX` sînorê parçejenê ye ku kernel di pakêta mezin a UDP GSO ya tenê de qebûl dike (kernelên kevn 64 e), civîna aliyê şandinê nikare jorî wê derbas bibe.

### Parçekirina şandinê

`gso_split` pakêta mezin a TCP/UDP bi `PktMeta::gso_size` dike parçe û li komê derketinê zêde dike, parçeya dawî baytên mayî digire; her parçe `net_id` û `flow_hash` a pakêta çavkanî dixe miacê, û nîşandera GSO paqij dike. `gso_split_with` destûrê dide ku cihê ser û paş ji bo her parçeyê diyar bide, da ku rêzik peymanê xweya geometrîk pêk bîne.

`GSO_SEG_MAX` hejmara parçejenên yekcarê sînor dike, ji bo ku `gso_size` pir biçûk yek pakêta neke dehan hezaran xweşbûnê. Pakêta mezin a bê-bar hîn jî yek pakêta asayî çêdike. Parçeyên TCP hejmara rêzikê zêde dikin, û tenê parçeya dawî `FIN`/`PSH` diparêze; parçeya yekem `CWR` diparêze.

Dema parçekirin tune be, parçeyên pêşî yên ji ber xwe zêde bûne li komê derketinê hîn jî hene; bixerêker divê komê vegerîne an avê bide, nikare nîv-karê xistav bibe.

`wire_ready` komê tevahî guherîne biçêzeka ku bê amûra derxistinê rasterast dikare bê şandin: pakên mezin li gorî rêza aslî bi parçeyan tên guhartin, checksumên mayî li cihê xwe temam dibin. Pakên ku naguherin ji komê tên derxistin, ne ku tevahî car bikeve, ji ber ku her pakêta mayî divê wekî xwe bi ser bikeve. Dema komê de pakên derxistinê nebin, tenê yek kontrola nîşanderê tê kirin, daneyên neginê.

### Amûrên ceribandinê

Taybetmendiya `test-util` avakerên pakêta `udp6`, `udp6_flow`, `tcp6` bi checksumê rast pêşkêş dike, û `echo_swap` ku navnîşe û portan biguherîne û checksumê ji nû ve hesibîne, ji bo komên ceribandinê, nimûne û benchmarkê parve dike.

## Bikaranîn

Rêjeya jêr bi `examples/pkt_pool.rs` veqetsiya: yek pakêt ji poolê xweşbîne, barê IPv6/UDP binivîse, serê şirove bike, paşê checksumê temam bike.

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
    let view = Ipv6View::parse(pkt.payload()).ok_or("Ne pakêta IPv6 e")?;
    (view.flow_hash(), view.payload_len(), view.dst_port())
  };

  // Qada checksumê di destpêkê de sifir e, fill_l4_csum wê li cihê xwe temam dike.
  if !fill_l4_csum(pkt.payload_mut()) {
    return Err("Hesabkirina checksumê tune bû".into());
  }
  println!(
    "flow_hash={flow_hash:#x}, payload_len={payload_len}, dst_port={dst_port:?}, headroom={}, tailroom={}",
    pkt.headroom(),
    pkt.tailroom()
  );
  Ok(())
}
```

## Rûyê

### `PktPool::alloc_one`

Li gorî `headroom + tailroom + cap` qata mezinayiyê ya herî biçûk a gihîştî hilbijêre û yek pakêta vala xweşbîne. Dema her sif sifir bin, zêdebûna zêdkirinê an jî qat neyê gihîştin, `NoSpace` vedigere. Qat dikare ji daxwazê mezintir be, mayî tê dîtin bi cihê paşê ve tê yekirin.

### `PktBuf::rx_buf_mut`

Jînala nivîsbarî ji `head - prefix` heta dawî bloka vedigere, bayt di rewşa "dibeke ne-sazkirî" de dimînin. Backend nîşandera xwendina kernelê rasterast dixe nav vê jînale, berê nêçîn nake.

### `PktBuf::commit_rx`

Piştî bixerandina wergirtinê vedigere, `total` baytên rastîn ên hatine nivîsandin wek barê tên dayîn, û destpêk `prefix` pêş dike. Ev rêbaza `unsafe` ye: dema `true` vedigere, kernel divê ji ber xwe `total` baytên jîna vê jînale sazkirî bin.

### `PktBuf::put_payload`

Komek baytan li dawî barê zêde dike, rasterast li qada armancê dinivîse bêyî sifirkirina berê. Dema cih neyê gihîştin `false` vedigere, pakêt naguherê.

### `PktBatch`

`new` yek koma cihên pêş-xweşbûyî dide, `with_capacity` kapasîteya xwe diyar dike; `drain` û `drain_prefix` vektora bingehîn diparêzin û xalên vala dikin; `retain` pakên ku şertan pêk tînin li cihê xwe diparêze. Kom herwiha `TunBatch` jî pêk tîne, lewma `alloc_one` dikare rasterast ji poolê xwe xweş bike.

### `Ipv6View::parse`

Serê fîkseyî yê IPv6 şirove dike û dirêjahiya barê ya deklare kontrol dike. Dîtina vegerandî pêşgira pakêtê bixê ye, xwendin û nivîsên paşê divê xêlîna wekî pêkanî dawî bînin.

### `Ipv6View::should_keep`

Li gorî navnîşeya meresî diyar dike ka were parastin an na. Bi `should_keep(pkt, cfg)` ya serbixwe wekhev e, ya dawî tenê kombûna şirovekirinê û xwestinê ye.

### `Ipv6View::flow_hash`

Hashê lêranê vedigere, ji bo hilbijartina rêzikê û parastina nêzîkbûna lêranê tê bikaranîn. Serên firehkirî xebarê nadin, tenê beşa portan wek nê-xwendin tê hesibandin.

### `FlowKey`

Nasyona lêranê ya ku GRO û mux parve dikin. `FlowKey::new(src, dst)` bi du navnîşeyên `u128` kîjanekê çêdike ku tenê cûpaya navnîşeyan dihewîne, `addr_hash` hashê cûpaya navnîşeyan vedigere, ji bo bucket-ên cache'ya lêranê ya mux. Beş bi belavbûna navxweyî ne, di rûyê giştî de nînin.

### `fill_l4_csum`

Ji bo pakên TCP/UDP bi serê fîkseyî yê IPv6 checksumê temam dike. Tenê serên qata veguhastinê yên ku ev crate dikare bi temamî şirove bike qebûl dike; protokolan yên din an pakên xerab `false` vedigerin.

### `GroTable::coalesce`

Li cihê xwe yek dike û hejmara yekbûnê vedigere. `coalesce_with(batch, udp)` kontrol dike ka UDP were yekirin an na; rêyên şandinê yên bê danîştina derxistina parçeyên UDP divê `false` bide.

### `gso_split` / `gso_split_with`

Li gorî nîşanderê pakêta mezin dike parçe û li komê derketinê zêde dike. Bi xweber 128/32 byte jiyaneya bikar tîne; dema rêzik geometrîya dinê peyman dike, `gso_split_with` bikar bîne.

### `GSO_SEG_MAX`

Sînorê parçejenê ji bo yek car `gso_split`, sabît e 2048.

### `wire_ready`

Hemû pakên komê yên bi GSO an jî checksuma mayî guherîne bo pakên asayî yên ku rasterast dikarin bi ser bikevin. Dema pakên derxistinê nebin, erabûnê tenê yek kontrola nîşanderê ji bo her pakêtê ye.

### Fonksiyonên alîkar ên checksum

- `inet_csum(data, initial)`: komek baytan li gorî RFC 1071 di koma destpêkê ya 64-bit a bixerêkerê de kom dike.
- `csum_fold(acc)`: kombûna 64-bit dikişîne komkirina 16-bit a yek-berxweberî.
- `ipv6_pseudo_sum(src, dst, l4_len, proto)`: koma nîvê serê safsarî yê IPv6.
- `compute_partial_csum(...)`: tohma checksumê ya ku amûra derxistinê dikare rasterast kom bikin vedigere.

### Sabîtên protokolan

`IPV6_HDR_LEN` 40 e; `PROTO_TCP`, `PROTO_UDP`, `PROTO_ICMPV6` bi rêz 6, 17, 58 in, ji bo avakirin û şirovekirina pakêta bikaranînê.

### Fonksiyonên alîkar ên geometrî û parastinê

- `block_byte(headroom, tailroom, mtu)`: hejmara baytên bloka poolê ya ku ev geometrî lê dikeve vedigere, dema nêçîn nabe `None` vedigere.
- `block_cap(headroom, tailroom, mtu)`: kapasîteya barê bloka poolê piştî jêbirina ciha ser û paş vedigere, dema nêçîn nabe `None` vedigere.
- `cfg_fits_block(headroom, tailroom, mtu)`: diyar dike ka geometrîya wergirtinê di bloka herî mezin a poolê de dikeve an na, serê fîkseyî yê IPv6 di navberê de hatiye hesibandin.
- `max_block_byte()`: sînorê bloka poolê.
- `should_keep(pkt, cfg)`: şirove dike û diyar dike ka pakêt divê bê parastin an na; `FilterCfg::strict()` navnîşeyên meresî yên herêmî û koma-pirî vedide.

### Avakerên pakêta ceribandinê

Taybetmendiya `test-util` `udp6`, `udp6_flow`, `tcp6` û `echo_swap` derdixe. Ew pakên bi checksumê rast çêdikin, ji bo dînkaranîna komên ceribandinê, nimûne û benchmarkê, nêçîn di nav avakirina belavkirinê de.

## Girêdayî

- [itun_trait](https://crates.io/crates/itun_trait): peymanê pakêta û komê, `PktMeta` û `TunError`.
- [hio_buf](https://crates.io/crates/hio_buf): poola blokên hevwecûha-penajeyî û rêzkirina mezinayiyê.
- [ihash](https://crates.io/crates/ihash): hashê lêranê.

## Detayên nirxandina performansê

${ ./bench/detail.md }
