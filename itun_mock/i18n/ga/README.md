# itun_mock

Simléir neamhphríobail do chárta líonra fíor dhá-threorch.

Cuirtear dhá ngrád fíor ina n-aon i gcuimhne, gan chead riaracháin, gan tiocóir cearnail, agus gan gléas fíor, chun na sruthanna iomlána glacaidh, scagaithe, scartha, brú cúl agus cionn rialaithe a chur i rith.

Oiriúnach do thástálacha aonaid, do shamplaí agus do chomhthéarmacha bunlíne; is féidir é a rith faoi Miri freisin.

## Príomhchumais

### Pontanna Céibh

`MockTunPair::new` a bhfoirmíonn an dá phointe de réir `TunCfg`. Tá cionn rialaithe neamhspleách agus `queue_cnt` cúil ag gach pointe; nuair atá an t-ainm folamh, cuirtear `mock0` agus `mock1` orthu faoi leith, agus nuair a bhíonn ainm socraithe, roinneann an dá phointe an t-ainm céanna, toisc go gcuireann siad síos ar an ngrád fíor chéanna.

Tá na cúile bunaithe ar `Rc<RefCell<..>>`; is `!Send` an oibiacht uile, comhoibritheach leis an rithréimse aon fhreamh a mhalairteann sí, agus ní mór dúi fanacht ar an mbráite ar a cruthaíodh.

### Cionn Sonraí

Réitítear cainbhéid a sheoltar chuig pointe amháin trí scagadh tor agus MTU an phointe sin ar dtús, ansin déiltear leo trí hash cínche IPv6 chuig cúil amháin ar an eip, ag imiobhú iompar RSS cárta líonra ilchúil fíor.

Iompraítear bloic phoile go díreach idir na héip; níl ach pointeoir amháin á ghluaiseacht ar shiúl agus ar ais, gan báit íoslódáil a athbhailiú; nuair a scaoileann an t-úsáideoir deireanach an bhloc, téann sé ar ais chuig an phoile bhunaidh.

Is `QUEUE_CAP` (64) uisc an t-uasmhéid cainbhéid a stórálfar i ngach cúil:

- Ghlacann `send_batch` an réamhán a chloiseann agus a rítear i gclár amháin; nuair nach bhfuil an chéad cainbhéad féin in áit, filltear 0, agus fanann an chuid eile sa bhaird.
- Féadaigh `recv_batch` ar chúil folamh go dtí go scríobhann an eip agus go gclaithíonn; is féidir é a úsáid chun brú cúl agus cinnteacht cealacha a bheachan.

Déanann scagadh tor agus uas-MTU ar an dá thaobh; ní dhéanann cúl-freastalaí fíor ach scagadh ar an taobh glacaidh, agus is níos dainge an stáitse.

Úsáideann glacadh `PktMeta` an seoltóra go díreach, lena n-áirítear `net_id` agus dearscriobhach GSO, gan dearscriobhacha a athchruthú ar an ngléas fíor. Ní bhíonn tástálacha a bhfuil baint acu le meiteashonraí trasghléas ann ach ar an stáitse.

Is `queue_cnt` go beacht líon na gcúl ar gach taobh, mar sin níl cásanna scartha ilchúil ach ag lonnú i Linux; ní osclaíonn cúl-freastalaí fíor macOS agus Windows ach cúil amháin.

### Cionn Rialaithe

Coimeádann `MockTunCtl` MTU, seoltáin IPv6 fhíor, agus tábla rúinte i gcuimhne, in ann athchloinn in am fíor chun éifeachtaí rialaithe dinimiciúil a bheachan. Tá an teicnícíochtaí comhthuiteach leis an gcúl-freastalaí fíor:

- Tá comhartha amháin ag seoladh amháin, tá rúint amháin ag comhartha sprioc amháin, agus bíonn scriobhadh éifeachtach de réir aithintí.
- Filltear `NotSupported` do sheoltáin áitiúla ghráda, chomhlachaithe, luaimh, agus neamhshonraithe.
- Scaoileann scriobhadh seolta an fhoinsí is fearr do na rúinte aistrithe.
- Athraíonn `add_route` an líne ach nuair atá an t-iméad difriúil, comhthuiteach le Linux agus Windows; coimeádann macOS an t-líne seo, agus tá gá le scriobhadh amháin agus le cur amháin trí `sync_route_li` chun an t-iméad a athrú.
- Scaoileann `del_route` de réir comhartha sprioc, comhthuiteach le macOS agus Windows; scriobhann Linux de réir sprioc in aghaidh iméad agus ní scaoileann sé ach línte snáipdhe.
- Ní scrios athrú comhartha an fhoinsí is fearr, comhthuiteach le macOS agus Windows; scriosann Linux é.
- Laghdúnn `norm_route` an t-iméad `0` go `1024` de réir Linux.

Ghlacann an stáitse rialacha lúbadh iméad Linux, ionas go mbeidh an t-earráis céanna réamhshonraithe ar na trí chúl-freastalaí; scriosann `del_addr` an fhoinsí is fearr do na rúinte aistrithe, comhthuiteach le Linux agus macOS. Nuair a theastaíonn teicnícíochtaí scrioite Linux do rúinte a scríobhadh, úsáide an stáitse ghéara sa tástáil mhux.

Ar oscradh, deimhnítear an t-ionad 10 bhaint den cheann `vnet_hdr` agus uasphointe 256 cúil, chun a bheith comhthuiteach le Linux. Dhiúltaíonn `set_mtu` luach níos ísle ná íosluach IPv6 nó níos airde ná MTU ag an oscradh: tá an fuinneog glacaidh sainithe cheana ag an oscradh, agus ar an mbealach céanna leis an ngléas fíor, ní féidir ach a athoscnu chun an fhuinneog a leathnú.

## Úsáid

Tá an tsreabhadh thíos comhthuiteach le `examples/pair_echo.rs`: cuir seoladh le pointe amháin, seol cainbhéad IPv6/UDP ón eip eile, ansin glacadh agus athchloinn cionn rialaithe ar an taobh eile.

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use hio::Runtime;
use itun_mock::MockTunPair;
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, TunBatch, TunCfg, TunCtl, TunError, TunPkt, TunQueue};

/// Cruthaíonn cainbhéad IPv6/UDP; ní dhéanann an gléas stáitse ach scagadh agus scarthóis de réir chinn IPv6.
fn udp_packet(src: Ipv6Addr, dst: Ipv6Addr, payload: &[u8]) -> Vec<u8> {
  let l4_len = 8 + payload.len();
  let mut wire = vec![0_u8; IPV6_HDR_LEN + l4_len];
  wire[0] = 0x60;
  wire[4..6].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[6] = PROTO_UDP;
  wire[7] = 64;
  wire[8..24].copy_from_slice(&src.octets());
  wire[24..40].copy_from_slice(&dst.octets());
  wire[40..42].copy_from_slice(&5000_u16.to_be_bytes());
  wire[42..44].copy_from_slice(&5001_u16.to_be_bytes());
  wire[44..46].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[48..].copy_from_slice(payload);
  wire
}

fn main() -> Result<(), Box<dyn Error>> {
  let cfg = TunCfg::new().with_queue_cnt(1).with_mtu(1500);
  let MockTunPair {
    mut side_a,
    mut side_b,
  } = MockTunPair::new(&cfg)?;
  let local: Ipv6Cidr = "2001:db8:1::1/64".parse()?;
  side_a.ctl.add_addr(local)?;

  let mut server = side_a.queue_li.remove(0);
  let mut client = side_b.queue_li.remove(0);
  let peer: Ipv6Addr = "2001:db8:1::2".parse()?;
  let rt = Runtime::new()?;

  rt.block_on(async {
    let raw = udp_packet(peer, local.addr(), b"ping");
    let mut tx = PktBatch::new(PktPool::new());
    let mut pkt = tx.alloc_one(DEF_HEADROOM, DEF_TAILROOM, raw.len())?;
    if !pkt.put_payload(&raw) {
      return Err(TunError::NoSpace.into());
    }
    tx.push(pkt);
    let sent = client.send_batch(&mut tx).await?;

    // Déiltear go hash cínche IPv6 ar an eip; nuair atá cúil amháin ann, caithfidh sé titim sa chuíl sin.
    let mut rx = PktBatch::new(PktPool::new());
    let got = server.recv_batch(&mut rx).await?;
    println!(
      "Seoladh {sent} cainbhéad, glacadh {got} cainbhéad, an chéad íoslódáil {} baint",
      rx.slice().first().map_or(0, |pkt| pkt.payload().len())
    );
    Ok::<(), itun_mock::Error>(())
  })?;

  println!("MTU={}, seoladh={:?}", side_a.ctl.mtu(), side_a.ctl.addr_li());
  Ok(())
}
```

## Comhéagán

### `MockTunPair::new`

Foirmítear an dá phointe de réir an chomhshuite. Filltear earráid nuair atá an comhshuite neamhghnách, nuair nach féadfaí geomeadracht glacaidh a chur isteach i mbloc poile, nuair atá ionad cinn `vnet_hdr` níos lú ná 10 mbheadán, nó nuair atá líon na gcúl 0 nó níos mó ná 256; ní fhanann aon oibiacht leathfhoirmithe.

### `MockSide`

Dhá réimse poiblí ar phointe amháin: `ctl` an cionn rialaithe, `queue_li` na cúile a shocrítear de réir `queue_idx`.

### `MockTunQueue::rx_len`

Filltear líon na gcainbhéad atá ag feitheamh sa chuíl seo faoi láthair. Is féidir le tástáil a dheimhniú nach bhfuil an chúil folamh sula féadaigh `recv_batch`.

### `QUEUE_CAP`

Taslagacht chúil glacaidh amháin, socraithe ag 64.

### `MockTunCtl`

Cinn `TunCtl` ar fáil, a sholáthraíonn `name`, `if_idx`, `mtu`, `set_mtu`, curtu agus scriobhadh seoltáin agus rúinte, agus athchloinn, ina mhaith sin `norm_route`. Tá gach curtas agus scriobhadh idimiginteach; ní gá le `sync_addr_li` agus `sync_route_li` aon chás ar leith chun comhghabháil a bhaint.

## Bríonna

- [itun_trait](https://crates.io/crates/itun_trait): comhairimne do ghléas, cúile, cionn rialaithe agus líonra fíor.
- [itun_pkt](https://crates.io/crates/itun_pkt): bloic phoile, parsáil IPv6 agus scagadh tor.
- [hio](https://atomgit.com/net3/hio): príosaith arbhraite aon fhreamh a sholáthraíonn an ghné `sync`.
