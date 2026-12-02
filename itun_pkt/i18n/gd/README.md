# itun_pkt

Sgeilpean pacaid, parseadh cinn, sgàthadh fuaim, seiceamaichean agus einnsinnan GRO/GSO airson càrtaichean lìonra viorcail IPv6.

Bidh cùl-taic an t-siostaim a' cur seachad 's a' ghabhail a-steach pacaidean leis; bidh lìonra viorcal a' cur an gnìomh cuigeil 's roinneadh leis. Co-roinnidh an dà thaobh an aon gheoimeadrachd buafair, a' seachnadh gluasad no neoniachadh na cuideachd air an t-slighe theann.

Sgeilp cuimhne ni-nuair stèidhichte air [hio_buf](https://crates.io/crates/hio_buf), roinneadh a rèir blocaichean co-chòrdail le duilleag.

## Tomhasan coileantachd

${ ./bench.md }

## Comasan cridhe

### Buafairean gun neoniachadh

`PktPool` a' cuingealachadh `hio_buf::BufPool` gu ceithir ìrean meud a tha riatanach do phacaidean, aon `alloc_one` a' crìochnachadh an iarraidh.

`PktBuf` a' toirt a-steach toiseach na cuideachd, fad agus an raon air a dheagh-ghnàthachadh `init_lo..init_hi`. Chan eil blocaichean ùra air an neoniachadh; chan eil na crìochan freagairteach air an lìonadh ach nuair a dh'fheumas API na bhiotaichean neo-ghnàthach a chur an cèill mar `&[u8]`, agus mar sin chan eil slighe a' ghabhail a-steach a' gineadh sam bith de shruth neoniachaidh.

Tha fo-sgaoileadh cinn 's deireadh nan dà chuid mar eadar-dhealachaidhean comharran: chan eil na deasaichean le `push_head` / `pull_head`, `push_tail` / `pull_tail` a' gluasad na cuideachd; sgrìobhaidh `spare_head_mut` 's `spare_tail_mut` gu dìreach do na roinn fo-sgaoilidh ro dheidheadh.

Fo-sgaoileadh cinn 128 bhiot, fo-sgaoileadh deireadh 32 bhiot, agus 64 suidheachan ro-ghnàthach ann an aon bhatach. Bidh `block_byte` a' tilladh meud a' bhloc-sgeilp a tha a' gheoimeadrachd shònraichte a' bualadh; bidh `block_cap` a' tilladh comas-làimhseachaidh na cuideachd air a' bhloc sin às deidh fo-sgaoileadh cinn 's deireadh a thogail; bidh `cfg_fits_block` a' dearbhadh a bheil gheoimeadrachd a' ghabhail a-steach a-fallaid anns a' bhloc-sgeilp as motha (còmhla ri cheann fad-sheasmhach IPv6); bidh `max_block_byte` a' toirt àrd-ìre a' bhloc-sgeilp.

### Parseadh 's sgàthadh

Bidh `Ipv6View::parse` a' dèanamh sgrùdadh crìochnaich aon uair air ceann fad-sheasmhach IPv6, agus a' gearradh an t-seallaidh a rèir fhad na cuideachd air a mhìneachadh sa cheann; bidh e a' till `None` ma chan e 6 an tionndadh no ma tha an fhad mìn nas motha na an t-slabhraid.

Chan eil `flow_hash` a' hasheadh ach na raonnan nach athraich le gach pacaid: label-sreatha, seòlaidhean tùs/adarra, an ceann ath-th, agus pòrainn TCP/UDP/SCTP dìreach às deidh a' cheann sheasmhaich. Chan eil fad na cuideachd, seòrsa-srutha no crìoch-stagaidh an coisrig; mar sin bidh pacaidean de mheudan eadar-dhealaichte san aon shreath a' bualadh sa chèirn-cuairt aon.

Feumaidh leughadh pòrainn gu bheil ceann còmhdail a' leantainn a' cheann sheasmhaich; le ceann leudachaidh, bidh `src_port` 's `dst_port` a' till `None`, gun shiubhal cinn.

Bidh `should_keep` a' sgàthadh a rèir seòladh adarra a-mhàin, oir 's e an seòladh adarra a bheireas co-dhùnadh a bheil am pacaid air a chur gu an ìre. Bidh `FilterCfg::strict` a' tilgeal `fe80::/10` 's `ff00::/8` a' chèile; tilgidhear pacaidean neo-IPv6 an-còmhnaidh.

### Aithne-sreatha

`FlowKey` 's e aithne-sreatha a cho-roinnidh GRO is mux. Bidh `FlowKey::new(src, dst)` a' togail euchd le dà sheòladh `u128` a thaghas dìreach an dreach seòlaidh; bidh `addr_hash` a' tilladh hasheadh an dreac-shèilbhe, agus bidh earron-sreatha mux ga chleachdadh airson taghadh ghrùpa. Tha na raonnan mar chudromachd a-staigh, chan eil iad anns an API fosgailte.

### Seiceamaichean

Tha gineadh seiceamaich a' cur cunntas fhaclan 32-bit ann an òrdugh tùsail air 8 slighean cunntaidh `u64` parallel a rèir RFC 1071, an uairsin a' faighinn sìos gu 16-bit, a' seachnadh slabhraidhean cùmhaing fhad is a' cur air dòcha vectorachadh fèin-ghnàthach.

- Bidh `inet_csum` a' cur raon bhiot a chunntas gu ìomhaigh-tòiseach a bheir an gairmiche.
- Bidh `ipv6_pseudo_sum` a' cur cunntas ceann-phseud IPv6; bidh `compute_partial_csum` a' tilladh cunntas-ìre a bheil an uirsgeul unloading a' leantainn gu dìreach.
- Ghabhaidh `fill_l4_csum` pacaidean TCP/UDP le ceann fad-sheasmhach IPv6, a' neoniachadh raon seiceamaich air an àite agus a' sgrìobhadh an luach lom; bidh e a' till `false` gun a bhith ag atharrachadh a' phacaaid nuair a bhios an ceann gearraichte, nuair a tha raon fad a' cur an aghaidh fhèin no nach eil a' phrotacol air a chleachdadh.
- Nuair a bhios an toradh cunntais 0, sgrìobhair `0xffff` gus an co-dhèanamh le an co-choigreach gun mhìneachadh na buan 0 mar "seiceamaich mì-chleachdte."

### Cruinneachadh a' ghabhail a-steach

Bidh `GroTable::coalesce` a' cruinneachadh seòrsaichean an aon shreatha ann an aon bhatach a rèir dreach-sìth (còmhla ri `NetId`) gu sreathach, a' cumail òrdugh tùsail nan pacaidean beò, agus a' tilladh an àireamh a chaidh a chruinneachadh air falbh.

Chan eil ach seòrsaichean TCP ACK le dàta air an cruinneachadh; chan eil clàr-àite, briseadh ceangail no seòrsaichean le comharran eile an coisrig. Chan eil UDP air a chruinneachadh le ìre, `coalesce_with(batch, true)` a thaghas sin, airson slighean cur a-mach le unloading roinneadh UDP conal-litreach.

Tha an cruinneachadh a' leantainn crìoch fhad 16-bit IPv6 's crìoch a' bhloc-sgeilp: nuair a thèid thairis, crìochnaich an cruinneachadh làithreach agus bidh seòrsaichean nas fhaide na ùr a' tòiseachadh. Chan eil ach aon ath-luachadh seiceamaich còmhdail a dhèanamh airson gach cruinneachadh air atharrachadh aig deireadh a' bhatach; bhoichidh pacaidean neo-atharrachaidh an seiceamaich tùsail aca.

`UDP_GSO_SEG_MAX` 's e crìoch seòrsaichean a ghabh an niùclas ann an aon phacaid-mòr UDP GSO (64 air niùclasannan nas sine); chan fheum cruinneachadh taobh a' chur a-mach a dhol thairis.

### Roinneadh a' chur a-mach

Bidh `gso_split` a' roinneadh pacaid-mòr TCP/UDP a rèir `PktMeta::gso_size` agus ga chur ris a' bhatach a-mach; ghabhaidh an t-seòrsa mu dheireadh na bhiotaichean a dh'fhuirich; leanaidh gach seòrsa `net_id` 's `flow_hash` an phacaid tùsail, agus thèid an neach-tasgaidh GSO a ghlanadh. Leigidh `gso_split_with` fo-sgaoileadh cinn/deireadh a ghairmeachadh airson gach seòrsa, airson càrn-cuairt a chur an gnìomh dheimhneachd geoimeadrachd fhèin.

`GSO_SEG_MAX` a' cuingealachadh àireamh seòrsaichean aig aon leudachadh, a' seachnadh `gso_size` glè bheag a' leudachadh pacaid aon gu deichean mhìle sgaoileadh. Gabhaidh pacaid-mòr gun chuideachd aon phacaid àbhaisteach fhathast. Bidh seòrsaichean TCP a' cur sìos àireamh-rud, agus chan eil `FIN`/`PSH` ann ach sa chasan mu dheireadh; cumaidh a' chiad chasan `CWR`.

Nuair a theip air an roinneadh, bidh seòrsaichean ceann a chaidh a chur ris a' bhatach a-mach fhathast ann; feumaidh an gairmiche a dh'fhalbh air ais no an batach a thilgeil — chan urrainn toradh leantainn a bhith air a chur air an lìonra.

Bidh `wire_ready` a' ath-sgrìobhadh a' bhataich gu foirm a ghabhar a chur sa bhad gun uirsgeul unloading: cuirtear pacaidean-mòr an àite le seòrsaichean san òrdugh tùsail, seiceamaichean fann air an cur an gnìomh air an àite. Thèid pacaidean nach urrainn ath-sgrìobhadh air an toir air falbh oir a' bhataich seach an ùine gu lèir a dh'fhailligeadh, oir feumaidh gach pacaid a dh'fhalbh a bhith a' cur sa bhad mar a tha e. Gun phacaidean unloading sa bhatach, chan eil ach aon sgrùdadh neach-tasgaidh, gun bhiot a bhuannachd.

### Uisglean deuchainn

Bidh an feart `test-util` a' toirt seachad togalaichean `udp6`, `udp6_flow`, `tcp6` le seiceamaichean ceart, 's `echo_swap` a' cur seòlaidhean 's pòrainn an aghaidh a chèile agus seiceamaichean ath-luachadh, air an co-roinneadh le deuchainnean, eisimpleirean is seataichean tomhais.

## Cleachdadh

Tha an siostam gu h-ìosal co-ionann ri `examples/pkt_pool.rs`: pacaid a sgaoileadh bhon sgeilp, cuideachd IPv6/UDP a sgrìobhadh, ceann a pharsachadh, an uairsin seiceamaich a chrìochnachadh.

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
    let view = Ipv6View::parse(pkt.payload()).ok_or("Chan e pacaid IPv6")?;
    (view.flow_hash(), view.payload_len(), view.dst_port())
  };

  // Bha an raon seiceamaich an toiseach 0; lìonaidh fill_l4_csum e air an àite.
  if !fill_l4_csum(pkt.payload_mut()) {
    return Err("Theip air cunntas seiceamaich".into());
  }
  println!(
    "flow_hash={flow_hash:#x}, payload_len={payload_len}, dst_port={dst_port:?}, headroom={}, tailroom={}",
    pkt.headroom(),
    pkt.tailroom()
  );
  Ok(())
}
```

## API

### `PktPool::alloc_one`

Taghaidh an t-ìre mheud as lugha a tha rim faighinn a rèir `headroom + tailroom + cap` agus pacaid fhalamh a sgaoileadh. Thillidh `NoSpace` nuair a bhios an triùr uile 0, nuair a dh'fhuasglas an cur-ris no nach eil ìre a ghabh e a-steach. 'S dòcha gu bheil an t-ìre nas motha na an t-iarraidh; thèid an t-eadar-dhealachadh a chur ris an fhò-sgaoileadh deireadh.

### `PktBuf::rx_buf_mut`

Thillidh einneachd sgrìobhail bhon t-seòladh `head - prefix` gu deireadh a' bhloc; bhoichidh na bhiotaichean ann an stàit "gu b' fhiach nach eil iad air an deagh-ghnàthachadh." Cuiridh an cùl-taic comharra a' leughaidh niùclas gu dìrect anns an einneachd sin, gun neoniachadh roimhe.

### `PktBuf::commit_rx`

Às deidh dhan gairm gabhail a-steach tilleadh, cuiridh na bhiotaichean `total` a chaidh a sgrìobhadh air fìor a-steach mar chuideachd, agus ghabhaidh an toiseach a-dhart `prefix`. 'S e modh `unsafe` a th' ann: nuair a thilleas `true`, feumaidh an niùclas a bhith air deagh-ghnàthachadh na `total` bhiotaichean a' chiad uair den einneachd sin.

### `PktBuf::put_payload`

Cuiridh e raon bhiot ris an deireadh na cuideachd, a' sgrìobhadh gu dìreach don raon targaid gun neoniachadh roimhe. Thillidh `false` ma tha àite leac; chan atharraich e am pacaid.

### `PktBatch`

Ro-ghnàthaich `new` batach de shuidheachan; ghabhaidh `with_capacity` comas; cumaidh `drain` 's `drain_prefix` an veactar bunasach agus falamhaich iad na h-eileamaidean; cumaidh `retain` pacaidean a' freagairt air an àite. Tha `TunBatch` air a chur an gnìomh leis a' bhatach cuideachd, agus mar sin faodaidh `alloc_one` a sgaoileadh gu dìrect bhon sgeilp aige.

### `Ipv6View::parse`

Parsaidh e ceann fad-sheasmhach IPv6 agus dearbhaichidh e fad na cuideachd a chaidh a mhìneachadh. Tha an sealladh a thilleas a' faigh aghaidh oirseach a' phacaich; bu chòir leughadh/sgrìobhadh nas fhaide a chur an cionn an aghaidh cho luath 's as urrainn.

### `Ipv6View::should_keep`

Co-dhùinidh e a bheil a' chumail stèidhichte air an t-seòladh adarra. Co-ionann ris `should_keep(pkt, cfg)` neoni, nach eil ach co-chruinneachadh parseadh is co-dhùnaidh.

### `Ipv6View::flow_hash`

Thillidh e hasheadh-sreatha, airson càrn-cuairt a thaghadh is aithne-sreatha a chumail. Chan eil ceann leudachaidh a' cur earráid ris; chan eil ach an earrann-phòrainn air a mheas neo-leughail.

### `FlowKey`

Aithne-sreatha a cho-roinnidh GRO is mux. Bidh `FlowKey::new(src, dst)` a' togail euchd le dà sheòladh `u128` a thaghas dìreach an dreach seòlaidh; bidh `addr_hash` a' tilladh hasheadh an dreac-shèilbhe, airson earron-sreatha mux a ghnàthachadh. Tha na raonnan mar chudromachd a-staigh, chan e pàirt den API fosgailte.

### `fill_l4_csum`

Lìonaidh e seiceamaichean pacaidean TCP/UDP le ceann fad-sheasmhach IPv6. Gabhaidh e a-mhàin cinn còmhdail a ghabh an crate seo a pharsachadh gu lom; thillidh e `false` airson protacolan eile no pacaidean mil.

### `GroTable::coalesce`

Cruinneachaidh e air an àite agus thillidh e an àireamh cruinneachaidh. Bidh `coalesce_with(batch, udp)` a' smachd a' cur an cèill a bheil UDP air a chruinneachadh; bu chòir do shlighean cur a-mach gun unloading roinneadh UDP conal-litreach `false` a chur.

### `gso_split` / `gso_split_with`

Roinnidh e pacaid-mòr a rèir an neach-tasgaidh agus cuiridh e ris a' bhatach a-mach. Cleachdaidh e fo-sgaoileadh 128/32 bhiot le ìre; cleachd `gso_split_with` ma tha càrn-cuairt a' cur an cèill geoimeadrachd eile.

### `GSO_SEG_MAX`

Crìoch seòrsaichean aig aon leudachadh `gso_split`, stèidhte aig 2048.

### `wire_ready`

Ath-sgrìobhaidh e a h-uile pacaid sa bhatach le GSO no seiceamaich fann gu pacaidean àbhaisteach deiseil airson an lìonra. Gun phacaidean unloading, chan eil ach aon sgrùdadh neach-tasgaidh gach pacaid.

### Gnìomhairean seiceamaich

- `inet_csum(data, initial)`: cuiridh raon bhiot a chunntas gu ìomhaigh-tòiseach 64-bit an gairmiche a rèir RFC 1071.
- `csum_fold(acc)`: faighidh e cunntadair 64-bit sìos gu suim aon-àiteach 16-bit.
- `ipv6_pseudo_sum(src, dst, l4_len, proto)`: cunntas-ìre ceann-phseud IPv6.
- `compute_partial_csum(...)`: thillidh siùbhsal seiceamaich a bheil uirsgeul unloading ga leantainn gu dìreach.

### Cunbhalachdan protacail

`IPV6_HDR_LEN` = 40; `PROTO_TCP`, `PROTO_UDP`, `PROTO_ICMPV6` = 6, 17, 58 fa leth, airson togail 's parseadh pacaidean.

### Gnìomhairean geoimeadrachd 's sgàthaidh

- `block_byte(headroom, tailroom, mtu)`: thillidh meud a' bhloc-sgeilp airson a' gheoimeadrachd sin; thillidh `None` ma chan eil e a-fallaid.
- `block_cap(headroom, tailroom, mtu)`: thillidh comas na cuideachd air a' bhloc sin às deidh fo-sgaoileadh cinn 's deireadh; thillidh `None` ma chan eil e a-fallaid.
- `cfg_fits_block(headroom, tailroom, mtu)`: dearbhaichidh a bheil gheoimeadrachd a' ghabhail a-steach a-fallaid sa bhloc-sgeilp as motha, ceann fad-sheasmhach IPv6 mu thràth ann.
- `max_block_byte()`: àrd-ìre a' bhloc-sgeilp.
- `should_keep(pkt, cfg)`: parsaidh 's co-dhùin a bheil pacaid a' cumail; tilgidh `FilterCfg::strict()` seòlaidhean adarra ceangail-eadar-àiteach is grùpa-sgaoilidh.

### Togalaichean deuchainn

Bidh an feart `test-util` a' toirt a-mach `udp6`, `udp6_flow`, `tcp6` 's `echo_swap`. Nì iad pacaidean le seiceamaichean ceart airson deuchainnean, eisimpleirean 's seataichean tomhais, nach eil iad a' dhol a-steach don t-sgaoileadh.

## Leasachaidhean

- [itun_trait](https://crates.io/crates/itun_trait): conradh pacaidean 's bataichean, `PktMeta` 's `TunError`.
- [hio_buf](https://crates.io/crates/hio_buf): sgeilp blocaichean co-chòrdail le duilleag 's ìrean meud.
- [ihash](https://crates.io/crates/ihash): hasheadh-sreatha.

## Mion-fhoillsreachd tomhais coileantachd

${ ./bench/detail.md }
