# itun_pkt

Poll phacáid, parsáil ceannróin, scagadh torainne, checksum agus inneal GRO/GSO do NIC fíorúil IPv6 glan.

Úsáideann an cúige cúige é chun seoladh agus glacadh phacáid a iompar, agus úsáideann an líonra fíorúil é chun incapsúil agus codáil a chur i bhfeidhm; roinneann an dá thaobh geoiméadracht na mbearnanna céanna, chun iomú nó nialású uachtair a sheachaint ar an bpath te.

Poll cuimhne aonchairne bunaithe ar [hio_buf](https://crates.io/crates/hio_buf), á mháil i n-iolrú bloic mhalraithe le leathanaigh.

## Meascán Peirfóimse

${ ./bench.md }

## Cumais Lárnúcha

### Bearnaí Gan Nialású

Dhallann `PktPool` `hio_buf::BufPool` go ceithre iolrú méide atá ag teastáil ó phacáil, agus taitníonn aon ghaith `alloc_one` le déanamh an t-iarratais.

Taifeadann `PktBuf` túsphointe an uachtair, a fhad agus an eagrán túsaithe `init_lo..init_hi`. Ní nialaítear bloic nua; ní mhúnlaítear teorainne comhfhreagairte ach amháin nuair is gá don API bithíonta neamhníonta a nochtadh mar `&[u8]`, mar sin ní chruthaíonn slí glactha phacáid aon straim nialásaithe ar chor ar bith.

Is suimeanna comharthaí iad réigiúin forghéilte ceannráin agus deiridh araon: ní iomanna na leagananna `push_head` / `pull_head`, `push_tail` / `pull_tail` an t-uachtar, agus scríobhann `spare_head_mut` agus `spare_tail_mut` go díreach isteach sa réigiún forghéilte roimh ghearrtáil.

Go réamhshocraithe, réigiún forghéilte ceannráin 128 bít agus réigiún forghéilte deiridh 32 bít, agus 64 suíomh á n-máil go réamh-mhalairteach i mbhard. Filleann `block_byte` méid na bloice sa pholl a bhuaileann an geoiméadracht shonraithe, filleann `block_cap` cumas uachtair na bloice céanna tar éis ceannrán agus réigiún deiridh forghéilte a bhaint, cinníonn `cfg_fits_block` an féidir geoiméadracht glactha le pacáil a chur isteach sa bhloc is mó sa pholl (lena n-áirítear ceannrán tairiseach IPv6), agus tugann `max_block_byte` teorainn uachair na mblóca sa pholl.

### Parsáil agus Scagadh

Déanann `Ipv6View::parse` seiceáil teorainne amháin ar cheannrán tairiseach IPv6, agus dhúnnann sé an t-amharc de réir fhad an uachtair atá curtha i gcáineadh sa cheannrán; filleann `None` má níl an leagan 6 nó má théann an fad curtha i gcáineadh thar an mbearna.

Ní dhéanann `flow_hash` ach hasa ar réimseanna nach n-athraíonn le haon phacáil aonair: lipéad an tsrutha, seachadhaí/soicéad, an chéad cheannrán eile, agus ceithre TCP/UDP/SCTP díreach tar éis an cheannráin thairiseach. Ní bhíonn fad an uachtair, aicme srutha nó líon sceál ag baint leis, mar sin tagann pacáil de chuid an tsrutha chéanna le méideanna éagsúla isteach san rian céanna.

Tá gáireacht port ag teastáil ó cheannrán an scéim churtha i gcluaise a bheith díreach tar éis an cheannráin tairiseach; nuair atá ceannrán leathnaithe ann, filleann `src_port` agus `dst_port` `None`, gan turas ceannráin a dhéanamh.

Scagann `should_keep` de réir seachadhaí amháin, mar is é an seachadhaí a chinníonn an seoláil chuig an nód seo. Scartann `FilterCfg::strict` `fe80::/10` agus `ff00::/8` araon; scartar pacáil neamh-IPv6 i gcónaí.

### Aitheantas an tSrutha

Is é `FlowKey` aitheantas an tsrutha atá co-roinnte idir GRO agus mux. Tógann `FlowKey::new(src, dst)` eochair ina n-áirítear péire seachadhaí amháin ó dhá theagmhas `u128`, filleann `addr_hash` hasa an phéir, agus úsáideann taidme srutha mux é chun grúpa a roghnú. Tá na réimseanna i gcomhtháthú inmhiúil, agus ní thagann siad isteach sa chumarsc phoiblí.

### Checksum

Déanann an t-impléad checksum suimeáil ar 8 cainéal comhairim `u64` in ord dúchúil 32 bhit de réir RFC 1071, ansin iad a fhuilseáil go 16 bhit, chun slabhraí brionglais fada a sheachaint agus chun veicshreabhadh uathoibríoch a dhéanamh níos áisiúla.

- Cumhdaíonn `inet_csum` sraith bíteanna isteach san tsuim tosaigh a sholáthraíonn an t-urúdar.
- Cumhdaíonn `ipv6_pseudo_sum` ceannrán neamh-réalta IPv6; filleann `compute_partial_csum` suim chuidiúcháin is féidir le gléas dí-ualú a leanúint go díreach.
- Glacann `fill_l4_csum` pacáil TCP/UDP le ceannrán tairiseach IPv6, nialaíonn an réimse checksum áitiúil agus scríobhann an luach iomlán; filleann `false` gan athrú ar an bpacáil má ghearrtar an ceannrán, má tá an réimse fada i gcomhréir, nó má níl an prótacal taca.
- Nuair a bhíonn toradh an ríomhaireachta 0, scríobhtar `0xffff` chun cosc a chur ar an taobh eile an réimse nialas a mhíniú mar "checksum neamhchoscáilte".

### Comhshuimiú Glacaidh

I mbhard amháin, chomhcheanglaíonn `GroTable::coalesce` codanna an tsrutha chéanna go líneach de réir sheisiúinéire (lena n-áirítear `NetId`), coinníonn an t-ord bunaidh na bpacáil bheo, agus filleann líon na gcódán a chomhcheanglaíodh.

Ní chomhcheanglaítear ach codanna TCP ACK le sonra; ní bhíonn lámhchruithneacht, scaoibhriseadh nó codanna le bratacha eile ag baint leis. Ní chomhcheanglaítear UDP go réamhshocraithe, agus ní chuirtear i bhfeidhm é ach le `coalesce_with(batch, true)`, do na slíthe seolta a rinne comhcheangal dí-ualú codáil UDP.

Coinníonn an chomhshuimiú teorainn fhada 16 bhit uachtair IPv6 agus teorainn uachair na mblóca sa pholl: nuair a bhíonn an teorainn caite, críochnaíonn an chomhshuimiú reatha agus éiríonn na codanna ina dhiaidh sin ina bpríomh-chomhshuim nua. Ní dhéantar checksum an scéim churtha i gcluaise a athrú ach uair amháin ag deireadh na bhartha do gach comhshuim athraithe; coinníonn pacáil neamh-athraithe a checksum bunaidh.

Is é `UDP_GSO_SEG_MAX` an teorainn uachair ar líon na gcódán a ghlacann an crois i bpacáil uathúil GSO UDP aonair (64 ar chroisacha sean), agus níor cheart go dteastaigfeadh an chomhshuimiú seolta thar sin.

### Codáil Seolta

Deighlidh `gso_split` phacáil uathúil TCP/UDP de réir `PktMeta::gso_size` agus cuireann é leis sa bhard aschuir, ghlacann an codán deireanach na bithe fágtha; léiríonn gach codán `net_id` agus `flow_hash` an phacáil bhunaidh, agus glanann sé an t-eiscéipteach GSO. Ligann `gso_split_with` ceannrán agus foirgneamh deiridh a shainiú do gach codán, chun go mbeadh féidir leis an rian a bhfolú geoiméadrach féin a chomhlíonadh.

Teorann `GSO_SEG_MAX` líon na gcódán a fhorghlaítear ag an am céanna, chun `gso_size` an-bheag a chosc ó phacáil a mhéadú go mílte leabhair. Cruthaíonn pacáil uathúil gan uachtar phacáil ghinearálta fós. Méadaíonn codáil TCP uimhir sheicheimh, agus coinnítear `FIN`/`PSH` sa chodán deireanach amháin; coinníonn an chodán tosaigh `CWR`.

Má theip ar an gcodáil, tá na codanna tosaigh atá curtha leis sa bhard aschuir ann fós, agus caithfeadh an t-urúdar an bhard a phionta nó a scartadh; ní féidir leath-chríochnaithe a chur i ngleic.

Athscríobhann `wire_ready` an bhard iomlán go struchtúr is féidir le gléas gan dí-ualú a sheoladh go díreach: de ghnáth-ord na gcódán in áit na bpacáil uathúile, agus checksumanna le líonadh a chomhlíonadh áitiúil. Baintear pacáil nach féidir a athscríobh ón mbard, in ionad an chomhlacht ar fad a theip, mar gheall ar gá le gach pacáil fágtha dul i ngleic mar atá. Nuair nach bhfuil pacáil dí-ualaithe sa bhard, ní dhéantar ach seiceáil eiscéipteacha amháin, gan na sonraí a bhuail.

### Uirlisí Tástála

Soláthraíonn gné `test-util` tógálaithe pacáid `udp6`, `udp6_flow`, `tcp6` le checksum ceart, in aith le `echo_swap` a mhalartaíonn seachadhaí agus ceithre agus a athrú checksumanna, chomhroinnte do thástálacha, samplaí agus gluthain bhaisil.

## Úsáid

Tá an chur síos thíos comhsheasmhaithe le `examples/pkt_pool.rs`: aon phacáil a mháil ón bpoll, uachtar IPv6/UDP a scríobh, ceannrán a pharsáil, ansin checksum a chomhlánú.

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
    let view = Ipv6View::parse(pkt.payload()).ok_or("Ní pacáil IPv6 í")?;
    (view.flow_hash(), view.payload_len(), view.dst_port())
  };

  // Is nialas a bhí sa réimse checksum bunaidh, comhlánóidh fill_l4_csum é áitiúil.
  if !fill_l4_csum(pkt.payload_mut()) {
    return Err("Theip ar ríomh an checksum".into());
  }
  println!(
    "flow_hash={flow_hash:#x}, payload_len={payload_len}, dst_port={dst_port:?}, headroom={}, tailroom={}",
    pkt.headroom(),
    pkt.tailroom()
  );
  Ok(())
}
```

## Comhéagarscáid

### `PktPool::alloc_one`

Roghnaíonn sé an t-iolrú méide is lú a úsáideann `headroom + tailroom + cap` agus málaíonn pacáil fholamh. Filleann `NoSpace` má tá an trí ranga nialas, má tharlaíonn tras-tharfeacht cur le chéile, nó má níl iolrú ann a ghlacfaidh. D'fhéadfadh an t-iolrú méide a bheith níos mó ná a iarradh, agus cuirtear an méid fágtha leis an bhfoirgneamh deiridh.

### `PktBuf::rx_buf_mut`

Filleann fínneán scríofa ó `head - prefix` go deireadh na bloice, coinnítear na bithe i stát "b'fhéidir nach bhfuil túsaithe". Cuireann an cúige cúige pointeáil lúcháin an choirse go díreach isteach sa fhínneán seo, gan nialású tosaigh.

### `PktBuf::commit_rx`

Tar éis glacadh gléas a fhilleadh, géarthaítear na `total` bít atá scríofa go deimhin mar uachtar, agus bogtar an túsphointe `prefix` chun tosaigh. Is modh `unsafe` é seo: nuair a fhilleann `true`, caithfeadh an crois na `total` bít tosaigh den fhínneán sin a bheith túsaithe.

### `PktBuf::put_payload`

Cuireann sraith bíteanna leis an deireadh an uachtair, scríobhann go díreach isteach sa réigiún sprioc gan nialású réamh. Filleann `false` má bhíonn spás míchobhsaí, fanann an bpacáil mar atá.

### `PktBatch`

Réamh-mhalaíonn `new` aon bhard de shuíomhanna, saincheapann `with_capacity` cumas; coinníonn `drain` agus `drain_prefix` an veictear bunaidh agus glanann siad na huilithí; coinníonn `retain` pacáil a shásaíonn na coinníollacha áitiúil. Soláthraíonn an bhard `TunBatch` freisin, mar sin féadfaidh `alloc_one` aon phacáil a mháil go díreach ón bpoll a bhaineann leis.

### `Ipv6View::parse`

Parsáil ceannrán tairiseach IPv6 agus seiceáil fad an uachtair atá curtha i gcáineadh. Bíonn an t-amharc filleadh ag emmneach aghaidh an phacáil, ba chóir do léamh/scríobh ina dhiaidh sin an emmneacht a chríochnú choitíne.

### `Ipv6View::should_keep`

Cinneann sé de réir seachadhaí an coinneáil. Coibhéiseach leis an `should_keep(pkt, cfg)` neamhspleách, nach gciallaíonn an ceann deireanach ach parsáil plus cinneadh.

### `Ipv6View::flow_hash`

Filleann hasa an tsrutha, le haghaidh rian a roghnú agus comhghluaiseacht an tsrutha a choimeád. Ní chuirfeadh ceannrán leathnaithe earráid, ní áireofar ceann port mar neamhléamh.

### `FlowKey`

Aitheantas an tsrutha a roinneann GRO agus mux. Tógann `FlowKey::new(src, dst)` eochair ina n-áirítear péire seachadhaí amháin ó dhá theagmhas `u128`, filleann `addr_hash` hasa an phéir, chun iolrú buicéil i gcumasc srutha mux. Tá na réimseanna i gcomhtháthú inmhiúil, agus ní bhaineann siad leis an gcomhéagarscáid phoiblí.

### `fill_l4_csum`

Líonann sé checksum ar son pacáil TCP/UDP le ceannrán tairiseach IPv6. Glacann sé ceannráin scéim churtha i gcluaise ar féidir leis an gciste seo a bhriseadh go hiomlán; filleann `false` do phrótacail eile nó pacáil miotaire.

### `GroTable::coalesce`

Comhcheanglaíonn sé áitiúil agus filleann líon na n-athruithe. Rialaíonn `coalesce_with(batch, udp)` an comhcheangal UDP; ba chóir do shlíthe seolta nach dtabhairt comhcheangal codáil UDP `false` a chur isteach.

### `gso_split` / `gso_split_with`

Deighlidh sé an pacáil uathúil de réir an eiscéipteic agus cuireann sé leis sa bhard aschuir. Úsáideann sé 128/32 bít foirgnimh go réamhshocraithe; úsáid `gso_split_with` nuair a dhéanann an rian iomrá ar gheoiméadracht eile.

### `GSO_SEG_MAX`

Teorainn uachair ar líon na gcódán a fhorghlaítear i n-`gso_split` aonair, seasta ag 2048.

### `wire_ready`

Athscríobhann gach pacáil sa bhard a bhfuil GSO nó checksum le líonadh orthu ina bpacáil ghinearálta is féidir a chur i ngleic go díreach. Nuair nach bhfuil pacáil dí-ualaithe ann, is é costas seiceáil eiscéipteic amháin in aghaidh gach pacáil é.

### Feidhmeanna Cúitigh Checksum

- `inet_csum(data, initial)`: cumhdaíonn sraith bíteanna isteach san tsuim tosaigh 64 bhit a sholáthraíonn an t-urúdar, de réir RFC 1071.
- `csum_fold(acc)`: fuilseálann acumalaí 64 bhit go suim táscaí 16 bhit.
- `ipv6_pseudo_sum(src, dst, l4_len, proto)`: suim chuidiúcháin ceannrán neamh-réalta IPv6.
- `compute_partial_csum(...)`: filleann síol checksum is féidir le gléas dí-ualú a leanúint go díreach.

### Tairisigh Phrótacail

40 atá ag `IPV6_HDR_LEN`; 6, 17, 58 atá ag `PROTO_TCP`, `PROTO_UDP`, `PROTO_ICMPV6` fa seasamh, chun úsáid a bhaint as ag tógáil agus parsáil pacáid.

### Feidhmeanna Cúitigh Geoiméadrachta agus Scagthe

- `block_byte(headroom, tailroom, mtu)`: filleann líon na mbithe a théann an geoiméadracht seo isteach ina mbloc sa pholl; filleann `None` má níl ann ach áit mhéadaithe.
- `block_cap(headroom, tailroom, mtu)`: filleann cumas uachtair an bhloice sa pholl tar éis ceannrán agus réigiún deiridh forghéilte a bhaint; filleann `None` má níl ann ach áit mhéadaithe.
- `cfg_fits_block(headroom, tailroom, mtu)`: cinneann an féidir geoiméadracht glactha le pacáil a chur isteach sa bhloc is mó sa pholl, le ceannrán tairiseach IPv6 san áireamh.
- `max_block_byte()`: teorainn uachair na mblóca sa pholl.
- `should_keep(pkt, cfg)`: parsáil agus cinne an chaithfeá pacáil a choinneáil; scartann `FilterCfg::strict()` seachadhaí áitiúil nasc agus grúpa-scéití.

### Tógálaithe Tástála Pacáid

Easpórtáil gné `test-util` `udp6`, `udp6_flow`, `tcp6` agus `echo_swap`. Cruthaíonn siad pacáil le checksum ceart, chun iad a aistriú do thástálacha, samplaí agus gluthain bhaisil, gan iad a chur isteach i gclár soláthair.

## Spleáigh

- [itun_trait](https://crates.io/crates/itun_trait): conradh pacáid agus bhard, `PktMeta` agus `TunError`.
- [hio_buf](https://crates.io/crates/hio_buf): poll bloic mhalraithe le leathanaigh agus iolrú méide.
- [ihash](https://crates.io/crates/ihash): hasa srutha.

## Mionsonraí Peirfóimse

${ ./bench/detail.md }
