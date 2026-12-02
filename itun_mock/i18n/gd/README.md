# itun_mock

Simidiliche grèidh lìonra ciallach dà-thaobhach gun phrìobhaid.

A' ceangal dà cheangal ciallach ann an cuimhne, gun fheum air prìobhaid mhanaidsear, draibhear cridhe, no inneal fìor, a' ruith a' phròiseis slàn de ghlacadh pacaid, sgaoileadh, roinneadh, cuideam-air-ais is smachd-làr.

Freagarrach airson teisteanasan aonaid, eisimpleirean is seataichean bunaiteach, is faodar e a ruith fo Miri cuideachd.

## Comasan cridhe

### Crìochan paidhir

Tha `MockTunPair::new` a' togal an dà cheann a rèir `TunCfg`. Tha gach ceann a' cumail smachd-làr eaconomach is `queue_cnt` cuairtean; nuair a tha an t-ainm bàn, cuiridh e ainm `mock0` is `mock1` air an dà cheann fa leth, ach nuair a tha ainm air a shuidheachadh, roinnidh an dà cheann an aon ainm, oir tha iad a' mìneachadh an aon cheangail chiallach.

Tha cuairtean stèidhichte air `Rc<RefCell<..>>`, 's an t-òbairt gu lèir `!Send`, co-chosnail ri a' phròiseas aon-làin a bha e a' caitheamh, is feumaidh e fuireach air an làin a chruthaich e.

### Dàta-làr

Tha gach pacaid air a chur gu ceann a' dol tron sgaoileadh sàbhailte is MTU an ceinn fhèin an toiseach, an uairsin air a lìbhrigeadh gu cuairt an ceann eile a rèir hash còig-phaidhir IPv6, a' caitheamh iomairt RSS grèidh lìonra ioma-chuairt fìor.

Tha blocaichean a' phoil air an cur air falbh gu dìreach eadar an dà cheann; chan eil an turas a' gluasad ach aon phuingeadair, gun a bhith a' dùblachadh bith a' mhaoine; nuair a dh'fhuasglas an cumadair mu dheireannach an bhloca, thèid e air ais don phoil thùsail.

Faodaidh gach cuairt suim `QUEUE_CAP` (64) pacaidean a ghlanadh:

- Gabhaidh `send_batch` ris an t-eadar-dhealachadh fa leth a tha a' gabhail a-steach is air a shuidheachadh gu òrdugh; nuair nach gabh a' chiad phacad a chur, tilleidh e 0, is fàgaidh e a' mhòr-chuid san t-sèist.
- Cuiridh `recv_batch` stad air cuairt fhalamh, gus am bi an ceann eile a' sgrìobhag is a' caitheamh, is faodar e a chleachdadh airson cuideam-air-ais is tèarainteachd cur-às a dhearbhadh.

Tha sgaoileadh sàbhailte is thar MTU air an dà thaobh glacadh is cur; chan eil cùl-ghabhail fìor a' sgaoileadh ach air an taobh glacadh, 's e a' phlana eile a th' ann a tha nas teinne.

Tha ghlacadh pacaid a' cleachdadh `PktMeta` an curair gu dìreach, a' gabhail a-steach `net_id` is tuairgsean GSO, gun a bhith a' mìneachadh inneal fìor a' togail tuairgsean a-rithist. Tha teisteanasan a tha an urra ri meata-dhàta eadar-innealan ceart don phlana eile a-mhàin.

Tha àireamh nan cuairtean air gach taobh co-ionann gu slat ri `queue_cnt`, mar sin chan eil cùis ioma-chuairt ach a' ciallachadh Linux; chan eil cùl-ghabhail fìor macOS is Windows a' fosgladh ach cuairt aon.

### Smachd-làr

Tha `MockTunCtl` a' cumail smachd air MTU, seòlaidhean IPv6 ciallach is clàr-slèibhte ann an cuimhne, is faodar ath-ghlacadh beò a dhèanamh gus buaidh smachd dinmis a dhearbhadh. Tha an ciall co-ionann ri cùl-ghabhail fìor:

- Aon sheòladh aon ro-shuidheachaidh, aon ro-shuidheachaidh amas aon slèibhte, is bidh toir-bàs ag obair a rèir aithne.
- Tha seòlaidhean ceangail-fhànais, iomairt, luathphaidh agus neo-shònraichte a' tilleadh `NotSupported`.
- Bidh toir-bàs seòlaidh a' glanadh an tùs-rathaid sgrìona a bha air a chòdadh.
- Tha `add_route` a' caitheamh an loidhne a-mhàin nuair nach eil an t-suimeadh co-ionann, co-ionann ri Linux is Windows; cumaidh macOS an loidhne seann, is feumaidh atharrachadh suimeadh aon toir-bàs is aon cur-a-steach tro `sync_route_li`。
- Bidh `del_route` a' toir air falbh a rèir ro-shuidheachaidh amas, co-ionann ri macOS is Windows; bidh Linux a' toir air falbh a rèir amas is suimeadh, ach chan eil e a' toir air falbh ach loidhnean snasaid.
- Chan eil atharrachadh ro-shuidheachaidh a' glanadh an tùs-rathaid sgrìona, co-ionann ri macOS is Windows; glanaidh Linux。
- Bidh `norm_route` a' lùbadh suimeadh `0` gu `1024` a rèir Linux。

Gheibh an plana eile riaghailt lùbachaidh suimeadh Linux, gus an aon mhìneachadh a bhith co-ionann air na trì cùl-ghabhalan; bidh `del_addr` a' glanadh an tùs-rathaid sgrìona, co-ionann ri Linux is macOS. Nuair a tha feum air ciall toir-bàs slèibhte Linux slat, cleachd an inneal eile san teisteanas mux。

Nuair a bhios e fosgaichte, dearbhaichidh e ris na 10 bhitir ceann `vnet_hdr` is cearcall 256 do àireamh nan cuairtean, co-ionann ri Linux. Cuiridh `set_mtu` an aghaidh luach gu h-ìosal na as ìsle IPv6 no gu h-àrd na MTU nuair a bha e fosgaichte: tha uinneag ghlacadh air a dhearbhadh nuair a bhios e fosgaichte, is chan urrainn ach ath-ghluasad a leudachadh, mar inneal fìor.

## Cleachdadh

Tha a' phròiseas gu h-ìosal co-ionann ri `examples/pair_echo.rs`: cuir seòladh ris aon cheann, cuir pacaid IPv6/UDP bhon cheann eile, an uairsin ghabh e air an taobh eile is ath-ghlacadh smachd-làr.

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use hio::Runtime;
use itun_mock::MockTunPair;
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, TunBatch, TunCfg, TunCtl, TunError, TunPkt, TunQueue};

/// A' togal pacaid IPv6/UDP; chan eil an t-inneal eileil a' sgaoileadh is a' roinneadh ach a rèir ceann IPv6.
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

    // Bidh an ceann eile a' lìbhrigeadh a rèir hash còig-phaidhir IPv6; le cuairt aon, thèid e an-còrd gu dearbh ris a' chuairt shin.
    let mut rx = PktBatch::new(PktPool::new());
    let got = server.recv_batch(&mut rx).await?;
    println!(
      "Cur {sent} pacaidean, glacadh {got} pacaidean, ciad mhaoin {} bitir",
      rx.slice().first().map_or(0, |pkt| pkt.payload().len())
    );
    Ok::<(), itun_mock::Error>(())
  })?;

  println!("MTU={}, seòladh={:?}", side_a.ctl.mtu(), side_a.ctl.addr_li());
  Ok(())
}
```

## Eadar-aghaidh

### `MockTunPair::new`

Togaidh e an dà cheann a rèir an t-suidheachaidh. Thilleidh mearachd nuair nach eil an t-suidheachadh dligheach, nach gabh geoimèatrì ghlacadh a chur ann am bloca poile, nach eil ceann `vnet_hdr` a' cumail 10 bhitir, no nuair a tha àireamh nan cuairtean 0 no thar 256, gun a bhith a' fàgail ìomhaigh leath-bhogha.

### `MockSide`

Dà fhaidhle fosgailte aig aon cheann: `ctl` 's e smachd-làr a th' ann, is `queue_li` 's e cuairtean air an sùigh a rèir `queue_idx` a th' ann.

### `MockTunQueue::rx_len`

Tilleidh e àireamh nan pacaidean a tha a' feitheamh san fhiainnse aig a' mhòimheadh. Faodaidh teisteanas dearbhadh gu bheil a' chuairt neo-fhalamh mus tèid `recv_batch` a chur gu stad.

### `QUEUE_CAP`

Comas aon chùis glacadh, air a shuidheachadh aig 64.

### `MockTunCtl`

Tha e a' cur an gnìomh `TunCtl`, a' toirt `name`, `if_idx`, `mtu`, `set_mtu`, cur-ris is toir-bàs seòlaidhean is slèibhtean is ath-ghlacadh, is `norm_route`. Tha cur-ris is toir-bàs idempotent, 's chan eil feum air cùisean sònraichte airson `sync_addr_li` is `sync_route_li` a chonverged.

## Earbsan

- [itun_trait](https://crates.io/crates/itun_trait): innealan, cuairtean, smachd-làr is conar nan lìonraichean ciallach.
- [itun_pkt](https://crates.io/crates/itun_pkt): blocaichean poile, pàrseadh IPv6 is sgaoileadh sàbhailte.
- [hio](https://atomgit.com/net3/hio): an toiseach-eileamaid caitheamh aon-làin a th' anns an fhart `sync`.
