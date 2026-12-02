# itun_mock

Simulador de xarxa virtual bidireccional sense privilegis.

Connecta dos enllaços virtuals en memòria; sense permisos d'administrador, controladors de nucli ni dispositius reals, es pot executar el flux complet de rebuda, filtrat, distribució, contrapressió i pla de control.

Adequat per a proves unitàries, exemples i suïtes de referència; també pot executar-se sota Miri.

## Capacitats principals

### Extrems en parella

`MockTunPair::new` crea els dos extrems segons `TunCfg`. Cadascun té un pla de control propi i `queue_cnt` cues; amb un nom buit, els dos extrems es denominen `mock0` i `mock1` respectivament; amb un nom configurat, tots dos comparteixen el mateix nom, ja que descriuen el mateix enllaç virtual.

Les cues es basen en `Rc<RefCell<..>>`; l'objecte sencer és `!Send`, coherent amb l'entorn d'execució monohill que substitueix, i ha de romandre a la fila que el va crear.

### Pla de dades

Els paquets enviats a un extrem primerpassen pel propi filtrat de soroll i MTU d'aquest extrem, a continuació es lliuren per hash de la 5-tupla IPv6 a una cua del contraextrem, simulant el comportament RSS d'una xarxa multicleua real.

Els blocs de la piscina es transfereixen directament entre els extrems; el viatge deida només mou un punter, sense copiar bytes de càrrega; quan l'últim tenedor del bloc el allibera, torna a la piscina original.

Cada cua emmagatzema com a màxim `QUEUE_CAP` (64) paquets:

- `send_batch` només accepta el prefix que hi cap i ja està ordenat per encaminament; si el primer paquet ja no hi cap, retorna 0 i la resta queda al lot.
- `recv_batch` queda aturat en una cua buida fins que el contraextrem hi escriu i el desperta; serveix per validar la contrapressió i la seguretat de cancel·lació.

Tant l'enviament com la rebuda fan filtrat de soroll i de sobre MTU; els extrems reals només filtran al costat de rebuda, el doble és més estricte.

La rebuda reutilitza directament el `PktMeta` de l'enviadó, incloent-hi `net_id` i el descriptor GSO, sense simular la reconstrucció del descriptor d'un dispositiu real. Les proves que depenen de metadades entre dispositius només són vàlides per al doble.

El nombre de cues per costat és estricament igual a `queue_cnt`; per tant, els casos de distribució multicua només representen Linux; els extrems reals de macOS i Windows només obren una cua.

### Pla de control

`MockTunCtl` manté en memòria el MTU, les adreces IPv6 virtuals i la taula de routes, permetent relectura en temps real per validar l'efecte del control dinàmic. La semàntica és coherent amb els extrems reals:

- Una adreça, un prefix; un prefix de destinació, una ruta; la supressió s'aplica per identitat.
- Les adreces de link-local, multicast, loopback i no especificades retornen `NotSupported`.
- Suprimir una adreça esborra l'origen preferit de les routes ancorades.
- `add_route` només substitueix la fila quan el mètric difereix, coherent amb Linux i Windows; macOS conserva la fila antiga; per canviar el mètric cal una supressió i una addició amb `sync_route_li`.
- `del_route` suprimeix pel prefix de destinació, coherent amb macOS i Windows; Linux ho fa per destinació més mètric i només suprimeix la fila de la instantània.
- Canviar el prefix no esborra l'origen preferit, coherent amb macOS i Windows; Linux sí que l'esborra.
- `norm_route` plega el mètric `0` a `1024` segons Linux.

El doble adopta la regla de plegat de mètric de Linux, de manera que la mateixa declaració és comparadament coherent en els tres extrems; `del_addr` esborra l'origen preferit de les routes ancorades, coherent amb Linux i macOS. Quan calgui la semàntica estricta de supressió de routes de Linux, feu servir el doble de dispositiu de les proves de mux.

En obrir-se, es valida la reserva de capçalera de 10 bytes de `vnet_hdr` i el límit de 256 cues, coherent amb Linux. `set_mtu` rebutja valors per sota del mínim IPv6 o per sobre del MTU d'obertura: la finestra de rebuda ja està determinada en obrir-se; com en un dispositiu real, només es pot reobrir per ampliar-la.

## Ús

El flux següent és coherent amb `examples/pair_echo.rs`: s'afegeix una adreça a un extrem, s'envia un paquet IPv6/UDP des de l'altre, i després es rep al contraextrem i es rellig el pla de control.

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use hio::Runtime;
use itun_mock::MockTunPair;
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, TunBatch, TunCfg, TunCtl, TunError, TunPkt, TunQueue};

/// Construeix un paquet IPv6/UDP; el dispositiu simulat només filtra i distribueix per capçalera IPv6.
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

    // El contraextrem lliura per hash de la 5-tupla IPv6; amb una sola cua, hi cau necessàriament en aquesta cua.
    let mut rx = PktBatch::new(PktPool::new());
    let got = server.recv_batch(&mut rx).await?;
    println!(
      "S'han enviat {sent} paquets, s'han rebut {got} paquets, càrrega inicial {} bytes",
      rx.slice().first().map_or(0, |pkt| pkt.payload().len())
    );
    Ok::<(), itun_mock::Error>(())
  })?;

  println!("MTU={}, adreces={:?}", side_a.ctl.mtu(), side_a.ctl.addr_li());
  Ok(())
}
```

## Interfície

### `MockTunPair::new`

Crea els dos extrems segons la configuració. Retorna un error si la configuració és invàlida, si la geometria de rebuda no entra en un bloc de piscina, si la reserva de capçalera de `vnet_hdr` és inferior a 10 bytes, o si el nombre de cues és 0 o supera 256, sense deixar objectes mig construïts.

### `MockSide`

Dos camps públics d'un extrem: `ctl` és el pla de control, `queue_li` són les cues ordenades per `queue_idx`.

### `MockTunQueue::rx_len`

Retorna el nombre de paquets que esperen actualment en aquesta cua. Les proves poden confirmar que la cua no és buida abans que `recv_batch` s'aturi.

### `QUEUE_CAP`

Capacitat d'una cua de rebuda individual, fixa en 64.

### `MockTunCtl`

Implementa `TunCtl`, prové `name`, `if_idx`, `mtu`, `set_mtu`, addició i supressió d'adreces i routes amb relectura, i `norm_route`. Les operacions d'addició i supressió són idempotents; `sync_addr_li` i `sync_route_li` convergen sense casos especials.

## Dependències

- [itun_trait](https://crates.io/crates/itun_trait): contractes de dispositiu, cues, pla de control i xarxa virtual.
- [itun_pkt](https://crates.io/crates/itun_pkt): blocs de piscina, anàlisi IPv6 i filtrat de soroll.
- [hio](https://atomgit.com/net3/hio): primitiva de despertar monohill proporcionada per la característica `sync`.
