# itun_pkt

Pool bargoedd, dadansoddi pen, hidlo sŵn, sumo gwirio a modwl GRO/GSO ar gyfer cerdyn rhwydwaith gweithredol pur IPv6.

Mae cefndyr y platfform yn ei ddefnyddio i gario derbyn a chanu bargoedd; mae'r rhwydwaith gweithredol yn ei ddefnyddio i amgáu a rhannu; rhannir yr un geometreg buffer ar y ddwy ochr, gan osgoi symud neu glirio naill ar y llwybr poeth.

Pool atgof un-nwcleu ar sail [hio_buf](https://crates.io/crates/hio_buf), wedi'i ddosbarthu mewn graddfeydd blociau aliniad tudalennau.

## Gwerthusiad Perfformiad

${ ./bench.md }

## Gallfa Sefirol

### Buffer Heb Glirio

Mae `PktPool` yn tynnu `hio_buf::BufPool` i'r pedr gradd faint sydd ei hangen ar fargodau, gyda `alloc_one` unigol yn cwblhau'r cais.

Mae `PktBuf` yn cofnodi dechrau naill, ei hyd a'r cyfnod wedi'i ddechrau `init_lo..init_hi`. Ni cha glirir blociau newydd; dim ond pan fydd API'n gorfod datgelu bythiau heb eu ddechrau fel `&[u8]` y cae ffiniau perthyn yn cael eu cwblhau, felly gall llwybr derbyn bargoedd osgoi llif glirio o'r cyfan.

Mae paratoi pen a gwl iâ yn gollyngiadau pwyntydd: nid yw golygiadau `push_head` / `pull_head`, `push_tail` / `pull_tail` yn symud naill, ac mae `spare_head_mut` a `spare_tail_mut` yn ysgrifennu'n uniongyrchol i'r ffin paratoi cyn cyflwyno.

Paratoi pen 128 byt a gwl iâ 32 byt, ac un lott o 64 slot wedi'u haddos yn y blaen. Mae `block_byte` yn dychwelyd maint y bloc pool i mewn yrwydd geometreg a roddir iddo, mae `block_cap` yn dychwelyd cynhwysedd naill yr un bloc ar ôl tynnu paratoi pen a gwl iâ, mae `cfg_fits_block` yn penderfynu a allant geometreg derbyn fargodau ffitio mewn i'r bloc pool mwyaf (gan gynnwys pen sefydlog IPv6), ac mae `max_block_byte` yn rhoi terfyn bloc pool.

### Dadansoddi a Hidlo

Mae `Ipv6View::parse` yn gwirio ffin y pen sefydlog IPv6 unwaith ac yn torri'r golwg yn unol â hyd naill a ddatganir yn y pen; os nad yw'r fersiwn yn 6 neu os yw'r hyd a ddatganir yn mynd dros derfyn y buffer, yn dychwelyd `None`.

Mae `flow_hash` yn hashio dim ond y meysydd sydd heb newid gyda phob bargoed: label llif, cyfeiriadau ffynhonnell/targed, pen nesaf, a phorthau TCP/UDP/SCTP sy'n dilyn y pen sefydlog. Nid yw hyd naill, dosbarth llif na nifer saith yn cymryd rhan, felly mae bargoedd o faint gwahanol o'r un llif yn dod i mewn i'r un ciw.

Mae darllen porthau yn gofyn bod pen haen trosglwyddo yn dilyn y pen sefydlog; os oedd pen ehangiad ar gael, mae `src_port` a `dst_port` yn dychwelyd `None`, heb symud pen.

Mae `should_keep` yn hidlo yn unig yn ôl cyfeiriad targed, gan fod cyfeiriad targed yn penderfynu a yw'r bargoed yn cael ei hanfon at y peiriant lleol. Mae `FilterCfg::strict` yn cais `fe80::/10` a `ff00::/8` ar yr un pryd; caiff bargoedd naill ai IPv6 eu cais bob amser.

### Hunaniaeth Llif

Mae `FlowKey` yn hunaniaeth llif gyffredin i GRO a mux. Mae `FlowKey::new(src, dst)` yn adeiladu allwedd sy'n cynnwys pâr cyfeiriadau yn unig drwy dau gyfeiriad `u128`, mae `addr_hash` yn dychwelyd hash y pâr cyfeiriadau, a chafon llif mux yn defnyddio hyn i ddewis grŵp. Mae meysydd yn rhan o weithrediad mewnol, heb fynegiad i'r rhyngwyneb cyhoeddus.

### Sum Gwirio

Mae gweithrediad y sum gwirio yn cyfrifo ar 8 gair 32-bit trefn enwog ar 8 cannal adio `u64` cydlynol yn ôl RFC 1071, wedyn ei blygu i 16 bit, gan osgoi cadena ddibyniaeth hir ac yn galluogi newid auto.

- Mae `inet_csum` yn adio trwydd o fythiau i'r swm dechreuol a roddir gan y galw.
- Mae `ipv6_pseudo_sum` yn adio pen pseud IPv6; mae `compute_partial_csum` yn dychwelyd rhif sum a all dyfais gollyngiad ei chychwynnu arno yn uniongyrchol.
- Mae `fill_l4_csum` yn derbyn bargoedd TCP/UDP o IPv6 sefydlog, yn glirio maes sum gwirio yn y lle ac yn ysgrifennu'r gwerth llawn; os yw'r pen wedi'i droi, os yw maes hyd yn gwrth-wreiddiol neu os nad yw'r protocol wedi'i gefnogi, yn dychwelyd `false` heb newid y bargoed.
- Os yw'r canlyniad cyfrifo yn 0, ysgrifennir `0xffff` i atal y pen arall rhag dehonglo maes sero fel "sum gwirio heb ei haniblu".

### Cynyddu Derbyn

Mae `GroTable::coalesce` yn cyfuno rhannau un llif mewn lott drwy chweh (gan gynnwys `NetId`), gan gadw trefen wreiddiol bargoedd byw, ac yn dychwelyd nifer a gyfunwyd.

Dim ond rhannau TCP ACK sydd â naill a gant eu cyfuno; nid yw llawcyfnewid, torri cadena na rhannau gyda baner eraill yn cymryd rhan. Nid yw UDP yn cael ei gyfuno diofyn; dim ond `coalesce_with(batch, true)` sy'n ei haniblu, ar gyfer llwybrau anfon sydd wedi cael cymdeithaseb gollyngiad rhannu UDP.

Mae cynyddu'n dilyn terfyn hyd naill 16-bit IPv6 a tharfyn bloc pool: os oedd terfyn yn cael ei dorri, mae'r cynyddu presennol yn gorffennu a phob rhan dilynol yn dod yn pen cynyddu newydd. Dim ond unwaith ar ddiwedd y lott y cae sum gwirio haen trosglwyddo ei ailgyfrifo ar gyfer pob cynyddu wedi'i newid; gadewir bargoedd heb eu newid eu gwreiddiol sum gwirio.

Mae `UDP_GSO_SEG_MAX` yn terfyn y rhannau mae crwn yn eu derbyn mewn un super-bargoed UDP GSO (64 mewn crwniau hyn), ac ni ddylai cynyddu ochr anfon groesio hyn.

### Rhannu Anfon

Mae `gso_split` yn rhannu super-bargoed TCP/UDP yn ôl `PktMeta::gso_size` a'i chychwanegu i'r lott allbwn; mae'r rhan ddiwedd yn cymryd y bythiau sydd ar ôl; mae pob rhan yn etrog `net_id` a `flow_hash` y bargoed ffynhonnell, ac yn glirio disgrifiadur GSO. Mae `gso_split_with` yn caniatáu nodi paratoi pen a gwl ar gyfer pob rhan, i ganiatáu i ciwau wneud eu cytuniant geometreg ei hun.

Mae `GSO_SEG_MAX` yn cyfyngu nifer y rhannau a ddadfyddir mewn un gweithred, gan atal `gso_size` byth chweil o ehangu bargoed i ddegusau miloedd o ados. Mae super-bargoed naill sero yn dal i gynhyrchu un bargoed arferol. Mae rhannu TCP yn cynyddu rhif dilyniant, a dim ond yr un rhan yn cadw `FIN`/`PSH`; mae'r rhan gyntaf yn cadw `CWR`.

Os yw rhannu yn methu, mae rhannau arwain a chychwanegwyd i'r lott allbwn yn dal yn bodoli; rhaid i'r galw gwrthdroi neu cau'r lott hynny, ac ni ellir rhoddi hanner-wedi'i gwblhau yn eich gweithrediad.

Mae `wire_ready` yn ailysgrifennu'r lott gyfan i ffurf gall dyfais heb gollyngiad ei hanfon yn uniongyrchol: mae super-bargoedd yn cael eu disodli â rhannau mewn trefen wreiddiol, ac mae sumo gwirio ar y gwaith yn cael eu cwblhau yn y lle. Tynnir bargoedd na allant eu hailysgrifennu o'r lott, yn hytrach na chael y lott cyfan yn methu, oherwydd rhaid i bob bargoed sydd ar ôl allu cael ei hanfon fel y maen nhw. Pan nad oedd bargoedd gollyngiad yn y lott, dim ond un gwrthddir disgrifiadur fesul bargoed a wneir, heb gysylltu â naill.

### Offer Profi

Mae'r nodwedd `test-util` yn darparu bargoed-greolyddion `udp6`, `udp6_flow`, `tcp6` gyda sum gwirio cywir, a `echo_swap` sy'n newid cyfeiriadau a phorthau ac yn ailgyfrifo sum gwirio, i'w rhannu gan brofion, enghreifftiau a setiau sail.

## Defnydd

Mae'r proses ganlynol yn gyson â `examples/pkt_pool.rs`: gosodwch un bargoed o'r pool, ysgrifennwch naill IPv6/UDP, dadansoddwch y pen, ac yna cwblhewch y sum gwirio.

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
    let view = Ipv6View::parse(pkt.payload()).ok_or("nid yw bargoed IPv6")?;
    (view.flow_hash(), view.payload_len(), view.dst_port())
  };

  // Roedd maes sum gwirio yn dechrau fel sero; bydd fill_l4_csum yn ei gwblhau yn y lle.
  if !fill_l4_csum(pkt.payload_mut()) {
    return Err("methiant cyfrifo sum gwirio".into());
  }
  println!(
    "flow_hash={flow_hash:#x}, payload_len={payload_len}, dst_port={dst_port:?}, headroom={}, tailroom={}",
    pkt.headroom(),
    pkt.tailroom()
  );
  Ok(())
}
```

## Rhyngwyneb

### `PktPool::alloc_one`

Dewis y gradd faint lleiaf sydd ar gael yn ôl `headroom + tailroom + cap` ac adoswch un bargoed wag. Os yw pob un yn sero, os oes gorgyfaint adio neu dim gradd yn gallu ei gynnal, yn dychwelyd `NoSpace`. Gall y gradd faint fod yn fwy na'r cais; mae'r arbed yn cael ei ychwanegu at paratoi gwl iâ.

### `PktBuf::rx_buf_mut`

Dychwelyd y ffenest ysgrifennadwy o `head - prefix` i ben y bloc, gyda bythiau yn parhau mewn cyflwr "posib heb eu ddechrau". Mae cefndyr y platfform yn gosod pwyntydd darllen y crwn uniongyrchol i mewn i'r ffenest hon, heb glirio yn y blaen.

### `PktBuf::commit_rx`

Ar ôl i galw derbyn ddychwelyd, cyflwyno'r `total` byt a ysgrifennwyd go iawn fel naill, a symud y dechrau ymlaen `prefix`. Mae hyn yn dull `unsafe`: pan fydd `true` yn cael ei ddychwelyd, rhaid i'r crwn fod wedi ddechrau'r `total` byt cyntaf o'r ffenest hon.

### `PktBuf::put_payload`

Cychwanegu trwydd o fythiau at ben y naill, gan ysgrifennu'n uniongyrchol i'r targed heb glirio yn y blaen. Os nad oes digon o le, yn dychwelyd `false`, ac nid yw'r bargoed yn cael ei newid.

### `PktBatch`

Mae `new` yn ados lott o slotiau, mae `with_capacity` yn addasu cynhwysedd; mae `drain` a `drain_prefix` yn cadw'r vector gwreiddiol ac yn clirio elfennau; mae `retain` yn cadw bargoedd sy'n cyd-fynd â'r amod yn lleol. Mae'r lott hefyd yn gallu `TunBatch`, felly gall `alloc_one` dros y pool amlaf ei haddos yn uniongyrchol.

### `Ipv6View::parse`

Dadansoddi pen sefydlog IPv6 a gwirio hyd naill a ddatganir. Mae'r golwg a dychweliwyd yn bori rhagosod y bargoed; dyleai darllen/ysgrifennu dilynol orffennu'r bori cyn bosib.

### `Ipv6View::should_keep`

Penderfynu a ddylir cadw yn ôl cyfeiriad targed. Cywerth â `should_keep(pkt, cfg)` annibynol, sef cyfuno dadansoddi a phenderfynu yn unig.

### `Ipv6View::flow_hash`

Dychwelyd hash llif, ar gyfer dewis ciw a chadw cydgymeredwydd llif. Nid yw pen ehangiad yn codi gwall; dim ond bod rhan porthau yn cael ei trin fel anarwyg.

### `FlowKey`

Hunaniaeth llif gyffredin i GRO a mux. Mae `FlowKey::new(src, dst)` yn adeiladu allwedd sy'n cynnwys pâr cyfeiriadau yn unig drwy dau gyfeiriad `u128`, mae `addr_hash` yn dychwelyd hash y pâr cyfeiriadau, ar gyfer cadon llif mux. Mae meysydd yn weithrediad mewnol, heb fod yn rhan o'r rhyngwyneb cyhoeddus.

### `fill_l4_csum`

Cwblhau sum gwirio ar gyfer bargoedd TCP/UDP o IPv6 sefydlog. Dim ond pen haen trosglwyddo y gall y crate hwn ei dadcodio'n llawn; protocol eraill neu bargoedd gwallus yn dychwelyd `false`.

### `GroTable::coalesce`

Cyfuno yn lleol a dychwelyd nifer cyfuno. Mae `coalesce_with(batch, udp)` yn rheoli a gyfunir UDP; dylai llwybrau anfon sydd heb gymdeithaseb gollyngiad rhannu UDP bario `false`.

### `gso_split` / `gso_split_with`

Rhannu super-bargoed yn ôl y disgrifiadur a'i chychwanegu i'r lott allbwn. Defnyddir 128/32 byt paratoi diofyn; pan fo ciw'n cytuno geometreg arall, defnyddiwch `gso_split_with`.

### `GSO_SEG_MAX`

Terfyn rhannau a ddadfyddir mewn un `gso_split`, sefydlog ar 2048.

### `wire_ready`

Ailysgrifennu pob bargoed yn y lott sydd â GSO neu sum gwirio ar y gwaith i bargoedd arferol sy'n barod ar y rhwyd. Pan nad oedd bargoedd gollyngiad, dim ond gwrthddir disgrifiadur fesul bargoed a wneir.

### Ffwythiannau Help Sum Gwirio

- `inet_csum(data, initial)`: adio trwydd o fythiau i swm dechreuol 64-bit y galw yn ôl RFC 1071.
- `csum_fold(acc)`: plygu accumulator 64-bit i swm cydbwyso un 16-bit.
- `ipv6_pseudo_sum(src, dst, l4_len, proto)`: rhif sum pen pseud IPv6.
- `compute_partial_csum(...)`: dychwelyd cysur sum gwirio a all dyfais gollyngiad ei chychwynnu arno yn uniongyrchol.

### Cysonion Protocol

Mae `IPV6_HDR_LEN` yn 40; mae `PROTO_TCP`, `PROTO_UDP`, `PROTO_ICMPV6` yn 6, 17, 58 yn unig, ar gyfer penderfynu adeiladu a dadansoddi bargoedd.

### Ffwythiannau Help Geometreg a Hidlo

- `block_byte(headroom, tailroom, mtu)`: dychwelyd nifer bythiau'r bloc pool i mewn yrwydd y geometreg; os nad yw'n ffitio, yn dychwelyd `None`.
- `block_cap(headroom, tailroom, mtu)`: dychwelyd cynhwysedd naill y bloc pool ar ôl tynnu paratoi pen a gwl; os nad yw'n ffitio, yn dychwelyd `None`.
- `cfg_fits_block(headroom, tailroom, mtu)`: penderfynu a allant geometreg derbyn fargodau ffitio mewn i'r bloc pool mwyaf, wedi ystyried pen sefydlog IPv6.
- `max_block_byte()`: terfyn bloc pool.
- `should_keep(pkt, cfg)`: dadansoddi a phenderfynu a ddylir cadw bargoed; mae `FilterCfg::strict()` yn cais cyfeiriadau targed lleol cysyn a grŵp-ychannu.

### Bargoed-greolydd Profi

Mae'r nodwedd `test-util` yn allforio `udp6`, `udp6_flow`, `tcp6` a `echo_swap`. Maen nhw'n cynhyrchu bargoedd gyda sum gwirio cywir, ar gyfer cais arferol, enghreifftiau a setiau sail, heb fynegiad i'r adeilad cyhoeddus.

## Dibyniaethau

- [itun_trait](https://crates.io/crates/itun_trait): contract bargoedd a lotiau, `PktMeta` a `TunError`.
- [hio_buf](https://crates.io/crates/hio_buf): pool blociau aliniad tudalennau a graddfeydd maint.
- [ihash](https://crates.io/crates/ihash): hash llif.

## Manylebau Gwerthusiad Perfformiad

${ ./bench/detail.md }
