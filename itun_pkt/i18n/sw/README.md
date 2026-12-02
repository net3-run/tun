# itun_pkt

Injini ya jito la bete, uchambuzi wa kichwa, upenyezaji wa kelele, checksum, na GRO/GSO kwa NIC mtakatka ya IPv6 tulie.

Mgundimishaji wa jukwaa kiitumie kupokea na kutuma bete, mtandao mtakatka kiitumie kupakia ndani na kugawanya sehemu; pande zote mbili zinawakiana jiometri moja ya buffer, ikizuia kusukuma au kufuta sifuri ya data kwenye njia ya joto.

Jito la kumbukumbu la kiini kimoja kinachotegemea [hio_buf](https://crates.io/crates/hio_buf), kigawanyika kwa mabara ya sehemu zilizosawazishwa kwa kurasa.

## Mapitio ya Utendaji

${ ./bench.md }

## Uwezo Mkuu

### Buffer Isiyoopishwa Sifuri

`PktPool` inanyusuhisha `hio_buf::BufPool` kuwa sehemu nne za ukubwa zinazohitajika na bete; ombi moja la `alloc_one` linakamilisha.

`PktBuf` hurekodi mwanzo wa data, urefu, na eneo linalofafanuliwa `init_lo..init_hi`. Sehemu mpya haifutwi sifuri; tu API inapofaa kufikisha baiti zisizofafanuliwa kama `&[u8]` pekee halifinisha mipaka inayolingana, hivyo njia ya kupokea bete inaweza kutoleta chakula chochote cha kufuta sifuri.

Usafirishaji wa kichwa na mwisho ni nyuso za pointer: urekebishaji wa `push_head` / `pull_head` na `push_tail` / `pull_tail` husukumi data; `spare_head_mut` na `spare_tail_mut` huliandika moja kwa moja kwenye eneo la usafirishaji kabla ya kuhakikisha.

Kichwa kina usafirishaji wa chaguo-msingi wa baiti 128, mwisho baiti 32, na mkusanyiko mmoja unaweza kuhifadhi nafasi 64. `block_byte` inarudisha ukubwa wa sehemu ya jito inayolingana na jiometri iliyotolewa; `block_cap` inarudisha uwezo wa data wa sehemu hiyo baada ya kutoa usafirishaji wa kichwa na mwisho; `cfg_fits_block` inahitimisha kama jiometri ya kupokea inaweza kuingia kwenye sehemu kubwa zaidi ya jito (ikiwa na kichwa cha urefu wa kudumu cha IPv6); `max_block_byte` inatoa ukubwa wa juu wa sehemu ya jito.

### Uchambuzi na Upenyezaji

`Ipv6View::parse` hufanya ukaguzi wa mipaka mara moja kwa kichwa cha IPv6 cha urefu wa kudumu, na kutatua mwonekano kulingana na urefu wa data ulioelezwa kwenye kichwa; inarudisha `None` ikiwa toleo si 6 au urefu ulioelezwa unatoka nje ya buffer.

`flow_hash` huhesha vipengele vinavyobadilika si kwa bete moja: lebo ya mtiririko, anwani ya chanzo/lengo, kichwa kifuatao, na madirisha ya TCP/UDP/SCTP yanayofuata kichwa cha urefu wa kudumu. Urefu wa data, aina ya mtiririko na idadi ya hatua hazihesabishwi, hivyo bete zenye ukubwa tofauti za mtiririko mmoja zinaingia kwenye wiko moja.

Soma la madirisha linahitaji kichwa cha tabaka la usafirishaji liwasiliane na kichwa cha urefu wa kudumu; wakati kuna vichwa vilivyong'anywa, `src_port` na `dst_port` zinarudisha `None`, na kutafanya kusafiri kati ya vichwa.

`should_keep` inachuja kwa anwani ya lengo tu, kwa maana anwani ya lengo inahusisha kama bete inatumiwa kwa kumbukumbu hizi. `FilterCfg::strict` inakataa `fe80::/10` na `ff00::/8` pamoja; bete zisizo IPv6 zinakataliwa daima.

### Utambulisho wa Mtiririko

`FlowKey` ni utambulisho wa mtiririko unaochaguliwa pamoja na GRO na mux. `FlowKey::new(src, dst)` inajenga ufunguo unaoonyesha jozi ya anwani tu kwa anwani mbili za `u128`; `addr_hash` inarudisha hesha ya jozi ya anwani, ambayo hifadhi ya mux inaihusisha kufungua pande. Vipengele ni uwekaji wa ndani, haziingii kwenye kiungo cha umma.

### Checksum

Kutekelezwa kwa checksum kufuatilia RFC 1071 kunatumia neno la 32-biti la mtiririko asilia wa kifaa kwenye njia 8 zinazoshikiana za kujumlisha `u64`, kisha kufunga kuwa 16-biti, ikizuia mnyororo mrefu wa utegemezi na kukufaa kwa kuelekeza otomatiki.

- `inet_csum` inajumlisha sehemu ya baiti kwenye jumla ya mwanzo iliyoandikwa na mkaribu.
- `ipv6_pseudo_sum` inajumlisha kichwa cha IPv6 kilichoitwa; `compute_partial_csum` inarudisha jumla sehemu inayoweza kufuatilishwa moja kwa moja na kifaa cha kuhamishwa.
- `fill_l4_csum` inakubali bete za TCP/UDP zenye kichwa cha urefu wa kudumu cha IPv6; inafuta sifuri uhusika wa checksum kwenye nafasi zake na kuandika thamani ya kamili; inarudisha `false` ikiwa kichwa kimekatwa, uhusika wa urefu unakinzana, au protokoli haikubali, bila kubadilisha bete.
- Ikiwa matokeo ya hesabu ni 0, inauandikia `0xffff`, ikiwaepuka mpenzi kufafanua uhusika wa sifuri kama "checksum haijasindikizwa".

### Kujumlisha kwa Kupokea

`GroTable::coalesce` inajumlisha sehemu za mtiririko mmoja kwa mstari kwenye mkusanyiko mmoja kulingana na namba sita (ikiwa na `NetId`), inashikilia mpangilio wa awali wa bete zilizobaki, na inarudisha idadi ya iliyofanyika kufanyika.

Inajumlisha sehemu za TCP ACK zenye data tu; msimamo, kupataa na sehemu zenye alama nyingine hazishiriki. UDP kwa chaguo-msingi haitumii; `coalesce_with(batch, true)` ndi inayozifungua, kwa njia za kutuma ambazo zimekubaliana kuhamisha ushikilishi wa sehemu za UDP.

Kujumlisha kunazingatia kipimo cha juu cha urefu wa data cha 16-biti cha IPv6 na kipimo cha juu cha sehemu ya jito: wakati kipimo kinatizwa, ujumbe uliopo unaimia, sehemu zifuatao zinakuwa kichwa kipya cha ujumbe. Kila ujumbe uliobadilika unahesabiwa upya checksum ya tabaka la usafirishaji mara moja tu mwishoni mwa mkusanyiko; bete zisizobadilishwa zinabaki na checksum zao za awali.

`UDP_GSO_SEG_MAX` ni kipimo cha juu cha sehemu ambacho kiini kinakubali kwenye bete moja kuu ya GSO ya UDP (kiini za zamani ni 64); kujumlisha upande wa kutuma linapaswa kuzidi.

### Ushawishi wa Kutuma

`gso_split` inagawanya bete moja kuu ya TCP/UDP kwa `PktMeta::gso_size` na kuongeza kwenye mkusanyiko wa mtiririko; sehemu ya mwisho inachukua baiti zilizobaki; kila sehemu inaritha `net_id` na `flow_hash` ya bete ya chanzo, na kufuta muandishi wa GSO. `gso_split_with` inaruhusu kutelema usafirishaji wa kichwa na mwisho wa kila sehemu, kwa wiko kutelema ahadi zake za jiometri.

`GSO_SEG_MAX` inaweka mipaka ya idadi ya sehemu zinazotengenekezwa mara moja, ikiwaepuka `gso_size` ndogo sana igawanye bete moja kuwa maelfu ya maombi. Bete kuu isiyo na data bado inatengeneza bete ya kawaida. Sehemu za TCP zinazidisha nambari ya mpangilio, na kuokoa `FIN`/`PSH` sehemu ya mwisho tu; sehemu ya kwanza inaokoa `CWR`.

Ikiwa uwagani umeshindwa, sehemu zinazofuata ambazo zimeongezwa kwenye mkusanyiko wa mtiririko bado zipo; mkaribu lazima aondoe au aletee mkusanyiko huo, haiwezekani kufikisha nusu-jambo kwenye mtandao.

`wire_ready` inabadilisha mkusanyiko wote kuwa umbo ambalo kifaa cha kuhamishwa kinaweza kutuma moja kwa moja: bete kuu zinabadilishwa kwa sehemu kwa mpangilio wa awali, checksum zilizosubiriwa zikamilishwa mahali pa awali. Bete zisizoweza kubadilishwa zinatolewa kutoka mkusanyikon, si kushindwa kwa mzunguko wote, kwa maana kila bete iliyobaki inapaswa ifikishwe kama inavyo. Ikiwa hakuna bete za kuhamishwa mkusanyikon, kinafanya ukaguzi wa muandishi mara moja tu, bila kugusa data.

### Zana za Jaribio

Kipengele cha `test-util` kinautoa vifungashio vya bete vya `udp6`, `udp6_flow`, `tcp6` vilivyo na checksum sahihi, pamoja na `echo_swap` inayobadilisha anwani na port na kughania checksum upya, kwa kutumika katika jaribio, mifano na seti za kulinganisha.

## Matumizi

Mwendo uliopo hapa chini unaalingana na `examples/pkt_pool.rs`: kugawa bete kutoka kwenye jito, kuandika data ya IPv6/UDP, kutatua kichwa, na kujaza checksum.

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
    let view = Ipv6View::parse(pkt.payload()).ok_or("si bete ya IPv6")?;
    (view.flow_hash(), view.payload_len(), view.dst_port())
  };

  // Uhusika wa checksum ulikuwa sifuri awali, fill_l4_csum utakamilisha mahali pa awali.
  if !fill_l4_csum(pkt.payload_mut()) {
    return Err("checksum imekosa kuhesabiwa".into());
  }
  println!(
    "flow_hash={flow_hash:#x}, payload_len={payload_len}, dst_port={dst_port:?}, headroom={}, tailroom={}",
    pkt.headroom(),
    pkt.tailroom()
  );
  Ok(())
}
```

## Kiungo

### `PktPool::alloc_one`

Inachagua sehemu ndogo zaidi zinazopatikana kwa `headroom + tailroom + cap` na kugawa bete tupu. Ikiwa zote tatu ni sifuri, ongezeko la kujumlisha linatoka nje, au hakuna sehemu inayoshikilia, inarudisha `NoSpace`. Sehemu inaweza kuwa kubwa kuliko ombi; tofauti inajiunganishwa na usafirishaji wa mwisho.

### `PktBuf::rx_buf_mut`

Inarudisha dirisha linaloweza kuandikwa kutoka `head - prefix` hadi mwisho wa sehemu; baiti zinabaki katika hali ya "zinaweza kukosa utengenezaji". Mgundimishaji anaingiza kiashiria cha kusoma cha kiini moja kwa moja kwenye dirisha hili, bila kufuta sifuri awali.

### `PktBuf::commit_rx`

Baada ya mwakilisho wa kupokea kurodisha, baiti za `total` zilizoundwa kwa kweli zikubalike kama data, na mwanzo uhamishwe mbele kwa `prefix`. Hii ni njia ya `unsafe`: ikiwa inarudisha `true`, kiini lazima kimetengaisha sehemu ya kwanza ya `total` ya baiti ndani ya dirisha hili.

### `PktBuf::put_payload`

Inaongeza sehemu ya baiti mwishoni mwa data; inauandikia eneo la lengo moja kwa moja bila kufuta sifuri awali. Ikiwa nafasi haishasti, inarudisha `false`, bete inabaki ile ile.

### `PktBatch`

`new` huhifadhi nafasi kati hizi; `with_capacity` hutegemea uwezo; `drain` na `drain_prefix` zinakataa vekta ya chini na kufuta vipengele; `retain` inakataa bete zinazotimiza masharti mahali pa awali. Mkusanyiko pia unatekeleza `TunBatch`, hivyo `alloc_one` inaweza kugawa moja kwa moja kutoka kwenye jito lenye uhusiano.

### `Ipv6View::parse`

Inatatua kichwa cha IPv6 cha urefu wa kudumu na kuthibitisha urefu wa data ulioelezwa. Mwonekano uliokutanishwa unabeba mwezi wa bete; soma na andika zifuatao zinasitaisha mwezi hapo mapema.

### `Ipv6View::should_keep`

Inaamua kama inashikika kwa anwani ya lengo. Inalingana na `should_keep(pkt, cfg)` aliyojengwa; kifungu kimoja ni mchanganyiko wa kutatua na kuliaamua.

### `Ipv6View::flow_hash`

Inarudisha hesha ya mtiririko, kwa uchaguzi wa wiko na kudumisha upendeleo wa mtiririko. Kichwa kilichoongezwa hakisababishi kosa, lakini sehemu ya madirisha huibaki kama isiyoandikwa.

### `FlowKey`

Utambulisho wa mtiririko unaochaguliwa pamoja na GRO na mux. `FlowKey::new(src, dst)` inajenga ufunguo unaoonyesha jozi ya anwani tu kwa anwani mbili za `u128`; `addr_hash` inarudisha hesha ya jozi ya anwani, kwa hifadhi ya mux kutumia kutegeneza pande. Vipengele ni uwekaji wa ndani, si kipengele cha kiungo cha umma.

### `fill_l4_csum`

Inakamilisha checksum ya bete za TCP/UDP zenye kichwa cha urefu wa kudumu cha IPv6. Inakubali vichwa vya tabaka la usafirishaji ambavyo crate hii inaweza kufichua kwa kamili; protokoli nyingine au bete vilivionjwa marudio inarudisha `false`.

### `GroTable::coalesce`

Inajumlisha mahali pa awali na kurodisha idadi ya iliyofanyika. `coalesce_with(batch, udp)` inahudumia kama UDP inajumlishwa; njia za kutuma ambazo hazijakubaliana kuhamisha ushikilishi wa sehemu za UDP zipaswa kutumia `false`.

### `gso_split` / `gso_split_with`

Inagawanya bete kuu kulingana na muandishi na kuongeza kwenye mkusanyiko wa mtiririko. Kwa chaguo-msingi inatumia usafirishaji wa baiti 128/32; ikiwa wiko linaahidi jiometri nyingine tumia `gso_split_with`.

### `GSO_SEG_MAX`

Kipimo cha juu cha sehemu zinazotengenekezwa mara moja kwa `gso_split`, kwa kudumu ni 2048.

### `wire_ready`

Inabadilisha bete zote zikiwa na GSO au checksum inayotarajiwa kwenye mkusanyiko kuwa bete za kawaida zinazoweza kufikiwa moja kwa moja. Ikiwa hakuna bete za kuhamishwa, gharama ni ukaguzi wa muandishi mara moja tu kwa kila bete.

### Vichakula vya Msaada vya Checksum

- `inet_csum(data, initial)`: inajumlisha sehemu ya baiti kulingana na RFC 1071 kwenye jumla ya mwanzo ya biti 64 ya mkaribu.
- `csum_fold(acc)`: inafunga kifizizi cha biti 64 kuwa jumla ya mbadala wa biti 16.
- `ipv6_pseudo_sum(src, dst, l4_len, proto)`: jumla sehemu ya kichwa cha IPv6 kilichoitwa.
- `compute_partial_csum(...)`: inarudisha mbegu ya checksum ambayo kifaa cha kuhamishwa kinaweza kufuatilisha moja kwa moja.

### Vilele vya Protokoli

`IPV6_HDR_LEN` ni 40; `PROTO_TCP`, `PROTO_UDP`, `PROTO_ICMPV6` ni 6, 17, 58 kisha, kwa kuzalisha bete na kutatua.

### Vichakula vya Msaada vya Jiometri na Upenyezaji

- `block_byte(headroom, tailroom, mtu)`: inarudisha idadi ya baiti za sehemu ya jito ambayo jiometri hii inaingia; inarudisha `None` ikiwa haishikili.
- `block_cap(headroom, tailroom, mtu)`: inarudisha uwezo wa data wa sehemu hii ya jito baada ya kutoa usafirishaji wa kichwa na mwisho; inarudisha `None` ikiwa haishikili.
- `cfg_fits_block(headroom, tailroom, mtu)`: inaamua kama jiometri ya kupokea inaweza kuingia kwenye sehemu kubwa zaidi ya jito, ikiwa imehesabiwa kichwa cha urefu wa kudumu cha IPv6.
- `max_block_byte()`: kipimo cha juu cha sehemu ya jito.
- `should_keep(pkt, cfg)`: inatatua na kuamua kama bete inapaswa kuokolewa; `FilterCfg::strict()` inakataa anwani za lengo za ndani ya mtandao na za hadithi ya kikundi.

### Vifungashio vya Jaribio

Kipengele cha `test-util` kinatoa `udp6`, `udp6_flow`, `tcp6` na `echo_swap`. Zinatengeneza bete zenye checksum sahihi, kwa kutumika katika jaribio, mifano na seti za kulinganisha; haziingii kwenye ujenga wa marekebisho.

## Vitegemvye

- [itun_trait](https://crates.io/crates/itun_trait): amri ya bete na mkusanyiko, `PktMeta` na `TunError`.
- [hio_buf](https://crates.io/crates/hio_buf): jito la sehemu zilizosawazishwa kwa kurasa na mabara ya ukubwa.
- [ihash](https://crates.io/crates/ihash): hesha ya mtiririko.

## Mafanikio ya Utendaji

${ ./bench/detail.md }
