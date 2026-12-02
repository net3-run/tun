# itun_pkt

Pökkufjöldir, hausgreining, hvernun, kassaumsögn og GRO/GSO-hnykil sem snýst við hreinlega IPv6-virtuelum nettengjörð.

Platform-efrið notar það sem berð á inntöku og útgefinni, virtuel netið notar það til að framkvæma hvor og skiptingu; báðir aðilarnir deila sömu buffer-hlutfallfræði og forðast þannig að flytja eða núllstilla gögn á heitum leiðum.

Eðri-kjarnari minnisfjöldi byggður á [hio_buf](https://crates.io/crates/hio_buf), úthlutað eftir síðu-jöfnuðum blokkum í stigum.

## Arðmæti-evaluering

${ ./bench.md }

## Kjarnaeiginleikar

### Núll-afnúllstillt buffer

`PktPool` þrengir `hio_buf::BufPool` niður í fjórar stærðarstigar sem pakkarnir þurfa, og `alloc_one` útbýr einu skrefi.

`PktBuf` heldur utan um byrjunarstað, lengd og stofnað bil `init_lo..init_hi`. Nýir blokkir eru ekki núlstildir, aðeins þegar API þarf að sýna óstofnaðar byrtir sem `&[u8]` er viðeigandi mörk að fjölgað, þannig að inntaksleið getur alveg forðast núllstillingu.

Bæði haus- og hleðsluvarir eru vísisfrávik: breytingar á `push_head` / `pull_head`, `push_tail` / `pull_tail` flytja ekki gögn, `spare_head_mut` og `spare_tail_mut` skrifa beint í varsvæðið áður en skilað er.

Sjálfgefin hausvar er 128 byrtur, hleðsluvar er 32 byrtur, og ein umsjón úthlutar 64 slóðir. `block_byte` gefur til baka stærð pökkublokksins sem gefin hlutfallfræði fellur í, `block_cap` gefur til baka gögnagetu sama blokk eftir frátekt haus- og hleðsluvára, `cfg_fits_block` metur hvort inntakshlutfallfræði passi í stærsta pökkublokk (með staðlaðum IPv6-haus), og `max_block_byte` gefur pökkublokkþakmörk.

### Greining og sía

`Ipv6View::parse` gerir mörksgreiðslu á staðlaðum IPv6-hausi og klippir sýn eftir gögnalengd sem tilkynnt er í hausnum; ef útgáfan er ekki 6 eða tilkynnd lengd fer yfir bufferið er `None` gert.

`flow_hash` heasnar aðeins þætti sem breytast ekki milli pakka: straumurmerkt, upptöku-/afstöðumörkun, næsti haus, og TCP/UDP/SCTP gáttir rétt eftir staðlaða haus. Gögnalengd, straumurflokkur og skrefatala taka ekki þátt, þannig að pakkastærðir frá sama straumi enda í sama kötu.

Gáttalesa krefst þess að flutningslagshaus sé rétt eftir staðlaðan haus; með útvíkkunshausum returna `src_port` og `dst_port` `None`, enginn hausferli er framkvæmdur.

`should_keep` sía aðeins eftir afstöðumörkun, því afstöðumörkun ákvarðar hvort pakkur fari á þessa vél. `FilterCfg::strict` hendir bæði `fe80::/10` og `ff00::/8`; ó-IPv6 pakkir eru alltaf hendir.

### Straumurauðkenning

`FlowKey` er straumurauðkenning sem GRO og mux deila. `FlowKey::new(src, dst)` smið lykil af tveimur `u128` mörkunum sem inniheldur aðeins magnara, `addr_hash` gefur til baka hash af magnara, mux straumurumsjón notar til að velja hóp. Þættir eru innri framkvæmd, ekki í opinberu viðmóti.

### Kassaumsögn

Kassaumsögnin er framkvæmd samkvæmt RFC 1071 með upprunalegri endaordir sem 32-bita stafir í 8 samhliða `u64` samanlagnar og síðan felld í 16 bita, til að forðast langa samræðikerfi og auðvelda sjálfvirkri vektöðun.

- `inet_csum` lagar bitakerfi við upphafssummu sem kalliandi gefur.
- `ipv6_pseudo_sum` samanleggur IPv6 ósvipaðan haus; `compute_partial_csum` gefur til baka hlutasummu sem afleðsluvél getur beint haldað að.
- `fill_l4_csum` tekur við TCP/UDP pakkum með staðlaðum IPv6, núllstillir kassaumsagnarþáttinn á staðnum og skrifar fullkominnu gildið; ef haus er klipptur, lengdarþættir mótstæða eða samskiptakerfið er óstyrt er `false` gert og pakki óbreyttur.
- Þegar útkoma er 0 er `0xffff` skráð, til að forðast að móttökurnar túlki núllþáttinn sem „kassaumsögn óvirk".

### Inntakslegging

`GroTable::coalesce` sameinar línulega samskiptareiti (með `NetId`) innan einnar umsjónar, haldar upprunalegri röð lifandi pakka, og gefur til baka fjölda sameigin.

Aðeins TCP ACK bitar með gögnum eru sameinað; höndun, upplausn og bitar með öðrum merkjum taka ekki þátt. UDP er ekki sameinað sjálfgefið, `coalesce_with(batch, true)` virkjar það, til notkunar í sendingarleiðir sem hafa samkomnað UDP skiptingu.

Leggingin virðir IPv6 16-bita gögnalengdarskilyrði og pökkublokk skilyrði: þegar skilyrði er yfirgengin stendur rannsóknin, eftirfarandi bitar verða ný rannsóknarhaus. Hver breytt legging er endurreiknuð flutningslagskassaumsögn aðeins þegar umsjónin er lokad, óbreyttir pakkir halda upprunalegri kassaumsögn.

`UDP_GSO_SEG_MAX` er hámark bita sem kjarnið tekur við í einum UDP GSO yfirpökki (eldri kjarnar: 64), sendingarlegging má ekki yfirganga það.

### Sendingarskipting

`gso_split` skiptir TCP/UDP yfirpökk í bita samkvæmt `PktMeta::gso_size` og bæti við útgefinni umsjón, síðasti biti tekur eftirstandandi byrtir; hver biti erfiðir `net_id` og `flow_hash` frá upprunapökkunum og eyðir GSO lýsingunni. `gso_split_with` leyfir að tilgreina haus- og hleðsluvörð fyrir hvern bita, til að kötu geti uppfyllt eigin hlutfallfræði-yrðingu.

`GSO_SEG_MAX` takmörkar fjölda bita í einni útpakki, til að forðast að mjög lítill `gso_size` stækki pakk í túsundir úthlutaðra. Nýlgögn yfirpakki framleiðir samt eðla pakk. TCP skipting eykur röðunartölu og haldar aðeins `FIN`/`PSH` í síðasta bita; fyrsti biti heldur `CWR`.

Ef skipting mistekst, lágbitarnir sem eru allri í útgefinni umsjón eru enn til, kalliandi verður að afturkalla eða henda umsjóninni og má ekki senda hálfgæða vöru.

`wire_ready` breytir allri umsjón í form sem afleðsluvél getur sent beint: yfirpakkarnir eru skipt út í bita í upprunalegri röð, og kassaumsagnir sem bíða eftir uppfyllingu eru gerðar á staðnum. Pakkar sem ekki er hægt að breyta eru tekinn úr umsjóninni, í stað þess að hafa alla umsjónin mistekist, því hver eftirstandandi pakkur verður að kunnast í upprunalegu formi. Þegar engir afleðslupakkir eru í umsjóninni er aðeins skráð ein lýsingarleið, engin gögn snert.

### Prufaværi

`test-util` eiginleikur gefur fram kassaumsögnarréttar `udp6`, `udp6_flow`, `tcp6` pakkauppbyggju og `echo_swap` sem skiptir um mörkun og gáttir og endurtekur kassaumsögn, til deildar í prófunum, dæmum og staðgögnahópi.

## Notkun

Flæðið hér að neðan er samræmt `examples/pkt_pool.rs`: úthluta pakk úr pökkinum, skrifra IPv6/UDP gögn, lesa haus, og fylla kassaumsögn.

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
    let view = Ipv6View::parse(pkt.payload()).ok_or("Ekki IPv6-pakk")?;
    (view.flow_hash(), view.payload_len(), view.dst_port())
  };

  // Kassaumsagnarþáturinn er upphaflega núll, fill_l4_csum fullnælir á staðnum.
  if !fill_l4_csum(pkt.payload_mut()) {
    return Err("Kassaumsögn reikningur mistókst".into());
  }
  println!(
    "flow_hash={flow_hash:#x}, payload_len={payload_len}, dst_port={dst_port:?}, headroom={}, tailroom={}",
    pkt.headroom(),
    pkt.tailroom()
  );
  Ok(())
}
```

## Viðmót

### `PktPool::alloc_one`

Velið minnstu fáanlega stærðarstíga samkvæmt `headroom + tailroom + cap` og úthlauta tóman pakk. Ef allir þrír eru núll, samlagning yfirflýtur, eða enginn stígur rúmast þegar `NoSpace` gert. Stærðarstígur getur verið stærra en beiðin, og leif er bætt við hleðsluvar.

### `PktBuf::rx_buf_mut`

Gefur til baka ritanlegt glugga frá `head - prefix` til blokk enda, byrtir halda „ekki endilega stofnað" ástandi. Efið setur kjarnalesa vísi beint í þennan glugga án fyrstu núllstillingu.

### `PktBuf::commit_rx`

Eftir að inntakskall kemur til baka, samþykktu raunverulega skrifuð `total` byrtir sem gögn, og færra byrjunarstað `prefix` fram. Þetta er `unsafe` aðferð: þegar `true` er gert, verður kjarnið að hafa núna stofnað fyrstu `total` byrtir gluggans.

### `PktBuf::put_payload`

Bæti við byrðabliki á hleðsluenda, skrif beint í marksvæðið án upphafs núllstillingu. Ef pláss vantar er `false` gert og pakki óbreyttur.

### `PktBatch`

`new` úthlitar umsjón af slóðum fyrirfram, `with_capacity` tilgreinir eigin getu; `drain` og `drain_prefix` halda neðri vigri og tømja stök; `retain` heldur pökkum sem uppfylla skilyrði á staðnum. Umsjónin framkvæmir einnig `TunBatch`, þannig að `alloc_one` geti beint úthlutað úr þeim pökki sem hún tilheyra.

### `Ipv6View::parse`

Lesa staðlaða IPv6-haus og staðfesta lýstr gögnalengd. Snúa sýnin lánar forsíð pakksins, síðari les-og-skrafskjöl eiga að klára lán sem fyrst.

### `Ipv6View::should_keep`

Ákvarða hvort pakki eigi að halda eftir afstöðumörkun. Samsvarandi sjálfstæðri `should_keep(pkt, cfg)`, sem er bara samanstæð úr greiningu og ákvörðun.

### `Ipv6View::flow_hash`

Gefur til baka straumurhash, notað til að velja kötu og halda straumsviðsi. Útvíkkunshaus mistekst ekki, en gáttaþátur er meðhöndlaður sem ólesanlegur.

### `FlowKey`

Straumurauðkenning sem GRO og mux deila. `FlowKey::new(src, dst)` smið lykil af tveimur `u128` mörkunum sem inniheldur aðeins magnara, `addr_hash` gefur til baka hash af magnara, notað af mux straumurumsjón til að skipta í búkur. Þættir eru innri framkvæmd og tilheyra ekki opinberu viðmóti.

### `fill_l4_csum`

Fullnæl kassaumsögn fyrir TCP/UDP pakk með staðlaðum IPv6. Þegar aðeins flutningslagshaus sem þessi crate getur í heilu lagi lesið er tekin; önnur samskiptakerfi eða ranggerðir pakkir gera `false`.

### `GroTable::coalesce`

Sameina á staðnum og gefa til baka fjölda sameigin. `coalesce_with(batch, udp)` stýrir hvort UDP eigi að vera sameinað; sendingarleiðir án samkomnaðrar UDP skiptingu eiga að senda `false`.

### `gso_split` / `gso_split_with`

Skipta yfirpakk í bita samkvæmt lýsingu og bæta við útgefinni umsjón. Sjálfgefið eru notað 128/32 byrðar varir; þegar kötu lofa um öðru hlutfallfræði er `gso_split_with` notað.

### `GSO_SEG_MAX`

Hámark bita í einni `gso_split` útpakki, fastsett í 2048.

### `wire_ready`

Breyta öllum pökkum í umsjón sem hafa GSO eða bíða eftir kassaumsögn í eðla pakk sem má beint senda. Þegar engir afleðslupakkir eru, er kostnaður aðeins ein lýsingarleið fyrir hvern pakk.

### Kassaumsagnarstoðafall

- `inet_csum(data, initial)`: Laga byrðablikið samkvæmt RFC 1071 við 64-bita upphafssummu kallarans.
- `csum_fold(acc)`: Fell 64-bita samanlagnara niður í 16-bita einu-komplettssummu.
- `ipv6_pseudo_sum(src, dst, l4_len, proto)`: Hlutasumma af IPv6 ósvipaðum haus.
- `compute_partial_csum(...)`: Gefa til baka kassaumsögnfræði sem afleðsluvél getur beint haldað að.

### Samskiptakerfastöðuværi

`IPV6_HDR_LEN` er 40; `PROTO_TCP`, `PROTO_UDP`, `PROTO_ICMPV6` eru 6, 17, 58 að sömu, notað í pakkauppbyggingu og greiningu.

### Hlutfallfræði og sía stoðafall

- `block_byte(headroom, tailroom, mtu)`: Gefa til baka byrðatala pökkublokksins sem þessi hlutfallfræði fellur í, `None` ef hún passar ekki.
- `block_cap(headroom, tailroom, mtu)`: Gefa til baka gögnagetu pökkublokksins eftir að haus- og hleðsluvörð eru frátekin, `None` ef hún passar ekki.
- `cfg_fits_block(headroom, tailroom, mtu)`: Metur hvort inntakshlutfallfræði passi í stærsta pökkublokk, með staðlaðum IPv6 hausum meðtöldum.
- `max_block_byte()`: Pökkublokkþakmörk.
- `should_keep(pkt, cfg)`: Lesa og ákvarða hvort pakkur eigi að halda; `FilterCfg::strict()` hendir tengiðis- og mögnunarafstöðumörkun.

### Prófunarpakkauppbyggja

`test-util` eiginleikur flytur út `udp6`, `udp6_flow`, `tcp6` og `echo_swap`. Þau framleiða kassaumsögnarrétt pakk, notað í prófunum, dæmum og staðgögnahópi, en koma ekki inn í útgáfuuppbyggingu.

## Háður

- [itun_trait](https://crates.io/crates/itun_trait): Samningur fyrir pakk og umsjón, `PktMeta` og `TunError`.
- [hio_buf](https://crates.io/crates/hio_buf): Síðu-jöfnuður pökkublokkur með stærðarstigum.
- [ihash](https://crates.io/crates/ihash): Straumurhash.

## Arðmæti-evaluering nánar

${ ./bench/detail.md }
