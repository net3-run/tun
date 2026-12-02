# itun_mock

Neprivilegia bidirekcia imita retpaŭto-simulaĵo.

En la memoro ĝi kunligas du virtualajn ligojn; sen administracia privilegio, kerna gvidilo aŭ vera ilo, ĝi funkcigas la plenan procezon de paketo-ricevo, filtrado, disigo, kontraŭpremo kaj kontrolplano.

Taŭgas por unuopaj testoj, ekzemploj kaj bazliniaj kolektivoj; ankaŭ funkcias sub Miri.

## Ĉefaj kapabloj

### Paretaj finpunktoj

`MockTunPair::new` establigas du finojn laŭ `TunCfg`. Ĉiu fino havas sendependan kontrolplanon kaj `queue_cnt` vicojn; kiam la nomo estas malplena, la du finoj nomiĝas respektive `mock0` kaj `mock1`; kiam nomo estas agordita, ambaŭ finoj kompartas saman nomon, ĉar ili priskribas la saman virtualan ligon.

Vicoj baziĝas sur `Rc<RefCell<..>>`; la tuta objekto estas `!Send`, kongruanta kun la unufadena efektiviga medio kion ĝi anstataŭas; ĝi devas resti en la fadeno kiu ĝin kredis.

### Datoplano

Paketoj senditaj al unu fino unue trapasas la propran bruo- kaj MTU-filtradon de tiu fino, poste distribuiĝas al iu vico de la kontraŭa fino laŭ IPv6-kvinopa haŝo, imitante la RSS-konduton de veraj multivicaj retpaŭtoj.

Pula bloko rekute transiras inter la du finoj; ronde iri-postuli movas nur unu montraĵon, sen kopii ŝarĝajn bajtojn; kiam la lasta tenanto de la bloko ĝin liberigas, ĝi reiras al la originala poolo.

Ĉiu vico tenas plej `QUEUE_CAP` (64) paketojn:

- `send_batch` akceptas nur prefiksojn kiuj enluas kaj estas enorde direktitaj; kiam eĉ la unua paketo ne enluas, revenas 0, la cetero restas en la grupo.
- `recv_batch` suspendas sur malplena vico ĝis la kontraŭa fino skribas kaj vekas ĝin; uzebla por verifiki kontraŭpremon kaj nuligan sekurecon.

Ambaŭ senda kaj ricevanta flankoj faras bruon kaj super-MTU-filtradon; veraj malantaŭoj filtras nur sur la ricevanta flanko; la fiksaĵo estas pli strikta.

Ricevo reuzas la sendan `PktMeta`n, inkluzive `net_id`n kaj GSO-deskriptorojn; ne imitas verajn ilojn rekstrui deskriptorojn. Testoj dependaj de transilaj metadatumoj validas nur por la fiksaĵo.

La vica nombro ĉe ĉiu flanko strikte egalas `queue_cnt`, do multivica disiga kazo reprezentas nur Linux-on; la veraj macOS- kaj Windows-malantaŭoj malfermas nur unu vicon.

### Kontrolplano

`MockTunCtl` en la memoro prizorgas MTU-n, virtualajn IPv6-adresojn kaj routtablojn; dinamika kontrola efiko verifeble per realtempa releĝo. Semantiko kongruas kun veraj malantaŭoj:

- Unu adreson unu prefikso, unu celan prefikson unu ruttonon, forigo efikas laŭ identeco.
- Ligan-lokajn, grupsendajn, cirkaŭvoajn kaj nespecifitajn adresojn oni respondas per `NotSupported`.
- Adresan forigon forigas la preferitan fonton de fiksitaj rotuoj.
- `add_route` anstataŭas linion nur kiam metrico malsamas, kongrua kun Linux kaj Windows; macOS konservas la malnovan linion, ŝanĝi metricon postulas unu forigon kaj unu aldonon de `sync_route_li`.
- `del_route` forigas laŭ cela prefikso, kongrua kun macOS kaj Windows; Linux forigas laŭ celo pluse metrico kaj forigas nur snapshot-liniojn.
- Prefiksan ŝanĝon ne forigas la preferitan fonton, kongrua kun macOS kaj Windows; Linux ĝin forigas.
- `norm_route` laŭ Linux faldas metricon `0` en `1024`.

La fiksaĵo prenas la Linux metric-faldan regulon, tiel ke la sama deklaro estas relative konsista sur tri malantaŭoj; `del_addr` forigas la preferitan fonton de fiksitaj rotuoj, kongrua kun Linux kaj macOS. Kiam striktaj Linux-rota foriga semantiko bezonas, uzu la ilan fiksaĵon en la mux-testo.

Ĉe malfermo kontrolas la `vnet_hdr`-an 10-bajan kaprezervon kaj la viclimon de 256, kongrua kun Linux. `set_mtu` rifuzas valoron sub la IPv6-minimumo aŭ super la malfermomomenta MTU: la riceva fenestro estas difinita ĉe malfermo; kiel veraj iloj, ĝi povas larĝiĝi nur per remalfermo.

## Uzado

La sekvanta procezo kongruas kun `examples/pair_echo.rs`: aldonu adreson al unu fino, sendu IPv6/UDP-paketon de la alia fino, poste ricevu ĝin ĉe la kontraŭa fino kaj re-legu la kontrolplanon.

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use hio::Runtime;
use itun_mock::MockTunPair;
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, TunBatch, TunCfg, TunCtl, TunError, TunPkt, TunQueue};

/// Kreu IPv6/UDP-paketon; la imita ilo filtradas kaj dividas nur laŭ IPv6-kapo.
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

    // La kontraŭa fino distribuas laŭ IPv6-kvinopa haŝo; kun unu vico, ĝi nepre alvenas en ĉi-tiu vico.
    let mut rx = PktBatch::new(PktPool::new());
    let got = server.recv_batch(&mut rx).await?;
    println!(
      "Sendis {sent} paketojn, ricevis {got} paketojn, unua ŝarĝo {} bajtoj",
      rx.slice().first().map_or(0, |pkt| pkt.payload().len())
    );
    Ok::<(), itun_mock::Error>(())
  })?;

  println!("MTU={}, adreso={:?}", side_a.ctl.mtu(), side_a.ctl.addr_li());
  Ok(())
}
```

## Interfaco

### `MockTunPair::new`

Establigas du finojn laŭ la agordo. Kiam la agordo estas nevalida, riceva geometrio ne enluas pulan blokon, `vnet_hdr`-a kaprezervo estas sub 10 bajtoj, aŭ vicnombro estas 0 aŭ super 256, revenas eraro, sen lasi duonkonstruitan objekton.

### `MockSide`

Du publikaj kampoj de unu fino: `ctl` estas la kontrolplano, `queue_li` estas vicoj ordigitaj laŭ `queue_idx`.

### `MockTunQueue::rx_len`

Revenas la nuntempan nombro de atendantaj paketoj en ĉi vico. Testoj povas konfirmi la vicon ne-malplenan antaŭ ol `recv_batch` suspendas.

### `QUEUE_CAP`

Kapaco de unuopriceva vico, fiksita ĉe 64.

### `MockTunCtl`

Realigas `TunCtl`, donas `name`, `if_idx`, `mtu`, `set_mtu`, aldonon/forigon kaj releĝon de adresoj kaj rotuoj, kaj `norm_route`. Aldonoj kaj forigoj estas idepotaj; `sync_addr_li` kaj `sync_route_li` konverĝas sen specialaj kazoj.

## Dependoj

- [itun_trait](https://crates.io/crates/itun_trait): ilo-, vico-, kontrolplano- kaj virtuala-reta kontraktoj.
- [itun_pkt](https://crates.io/crates/itun_pkt): pula bloko, IPv6-analizo kaj bruofiltriĝo.
- [hio](https://atomgit.com/net3/hio): unufadena veka primumo provizita de la `sync`-trayto.
