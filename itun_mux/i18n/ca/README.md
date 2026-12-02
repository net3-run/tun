# itun_mux

Permet que múltiples xarxes virtuals independents reutilitzin el mateix dispositiu TUN.

El pla de control primer demostra que les adreces i els prefixos de ruteig de cada xarxa no se solapen entre si, i després comprimeix cada canvi en el mínim incremental; el pla de dades distribueix per correspondència del prefix més llarg de l'adreça de destí, i utilitza una memòria cau de fluxos acotada per fixar les direccions verificades a la xarxa corresponent.

Apte per a escenaris en què es despleguin múltiples xarxes de superposició al mateix host i es vulgui que tot el trànsig comparteixi una única targeta de xarxa virtual i un conjunt de bucles de transmissió i recepció ancorats a nuclis.

## Avaliació de rendiment

${ ./bench.md }

## Capacitats essencials

### Declaracions excloents

`MuxClaim` descriu les adreces locals, les rutes i el MTU que una xarxa vol ocupar. Les llistes d'ambdós costats es tracten com a conjunts: s'ordenen, es dedupliquen i després es comparen; l'ordre que doni el cridant no afecta l'incremental.

Dins d'una mateixa declaració, per a una mateixa adreça només es conserva el prefix més ampli, i per a un mateix prefix de destí només es conserva la mètrica mínima; això coincideix amb les entrades que el nucli conserva finalment.

`ClaimTable::upsert` primer executa totes les validacions i després compromet en una sola operació:

- Les adreces han de ser declarables; les adreces de nivell de enllaç local, de difusió múltiple, de bucle i no especificades tornen `NotSupported`.
- La font preferida d'una ruta ha de pertànyer a les adreces d'aquesta xarxa, altrament es torna `Conflict`. El nucli desvincula la font preferida de la ruta quan l'adreça desapareix; si una altra xarxa elimina aquesta adreça, aquesta declaració quedarà permanentment desfasada respecte al dispositiu, i cap incremental posterior no la podrà corregir.
- Les adreces i els prefixos de ruteig de la nova declaració no han de solapar-se amb els de les altres xarxes, altrament es torna `Conflict`; una declaració rebutjada no es queda mig aplicada.

Canviar el prefix d'una adreça juga a reescriure les rutes que la tenen com a font preferida, de manera que la font preferida es recuperi quan l'adreça es torni a instal·lar; quan l'adreça s'elimina permanentment, les rutes d'aquesta xarxa que la fixaven es netegen de la font preferida.

### Incrementals mínims i recuperació d'errors

`MuxDelta` només porta les entrades realment modificades: afegir o eliminar adreces, afegir o eliminar rutes, un nou MTU mínim, o el marcador de «la darrera xarxa que declarava el MTU ha marxat».

`ClaimTable::sync_ctl` reprodueix l'incremental al gestor de dispositiu síncron; el tercer paràmetre és el MTU amb què s'obrí el dispositiu: s'usa per restaurar-lo quan la darrera xarxa que declarava el MTU marxa.

- Abans de reproduir, es verifica que l'incremental encara correspongui a la taula actual, incloent-hi el MTU compartit. Si durant el procés s'ha generat un incremental nou a partir d'una declaració, l'antic incremental torna `Superseded` i no retrocedeix el dispositiu a un estat anterior.
- Les adreces i les rutes s'apliquen primer i el MTU es baixa al final; si el dispositiu rebutja un MTU, el fracàs no s'arrossega a les adreces i rutes del mateix incremental.
- Les eliminacions precedeixen les afegides, de manera que cap adreça no apareix dos vegades temporalment; les entrades ja coincidents al dispositiu s'ometen, per la qual cosa la reproducció del mateix incremental és idempotent.
- Eliminar una adreça neteja la font preferida de les rutes que la tenen fixada, per això la instantani de rutes es llegeix després de la fase d'adreces, de manera que les afegides posteriors puguin reescriure aquella fila.

Qualsevol pas que falli marca la taula com a pendent de reparació. El següent canvi de declaració reaplica totes les entrades actuals i completa les eliminacions pendents del incremental fallit; altrament, les adreces o rutes d'una xarxa ja extreta quedarien permanentment al dispositiu.

`ClaimTable::submit` compromet mitjançant un `CtlSink` asíncron, reutilitzant el mateix conjunt de verificacions de frescor i registre d'errors. `MuxDelta::submit` és una entrada de compromís nu sense taula: no pot comparar la instantani del dispositiu ni verificar que l'incremental segueixi sent actual, i només és adequada per a llocs on no s'hi té accés a `ClaimTable`.

### Distribució sense bloquejos

`MuxRouter` construeix contenidors de hash segons la longitud del prefix i consulta del prefix més llarg cap al més curt; si la adreça d'origen d'un flux no cau dins del prefix de destí, també ha de pertànyer a la xarxa coincidida.

Ni el camí de recepció ni el de transmissió adquireixen bloquejos, no toquen variables atòmiques, no fan assignacions de magatzem per paquet ni passen per lots intermedis:

- `dispatch_rx` selecciona la xarxa per adreça de destí, verifica l'afiliació de l'adreça d'origen, escriu a `PktMeta::net_id` i l'entrega al callback en l'ordre original.
- `collect_tx` només verifica que l'adreça de destí pertanyi a la xarxa emissora. Les xarxes virtuals són codi del mateix procés que manté el gestor del dispositiu; el falsificament de l'adreça d'origen no és un límit que aquesta capa pugui garantir; verificar només el destí també permet que les xarxes utilitzin adreces d'origen de nivell de enllaç local de manera legítima.

`FlowCache` fa servir el parell d'adreces de `itun_pkt::FlowKey` com a clau, utilitza `addr_hash` per seleccionar el grup, empra associativitat de grups de 4 vies, amb un límit fix de `FLOW_CACHE_LIMIT` (4096 entrades), i les entrades caduquen després de `FLOW_TTL_SEC` (180 segons) sense ús. El tipus el defineix `itun_pkt`; `itun_mux` ja no exporta un tipus del mateix nom. La neteja completa de la taula es fa mitjançant un número de generació en temps constant, sense tocar el magatzem.

Una actualització en calent amb la llista de prefixos immutada (per exemple, només s'ajusta el MTU) conserva la memòria cau de fluxos; qualsevol canvi de prefixos es buida la memòria cau, perquè la xarxa emmagatzemada pot haver perdut ja l'adreça de destí que la fixava.

### Fachada

`Mux` manté simultàniament `ClaimTable` i `MuxRouter`. Un canvi de declaració actualitza al mateix temps la taula de control, els prefixos de ruteig i l'incremental, evitant actualitzar només la taula i oblidar el ruteig, cosa que farien que el trànsig continués enviant-se a una xarxa ja extreta.

Els dos objectes es mantenen utilitzables de manera independent: quan calgui fer funcionar el pla de control i el pla de dades des de nuclis diferents, només cal combinar directament `ClaimTable` i `MuxRouter`.

## Ús

El següent flux coincideix amb `examples/claim_router.rs`: declarar dos prefixos no solapats, verificar que una declaració en conflicte sigui rebutjada, i aleshores enllestir els paquets a la xarxa corresponent segons el prefix de destí.

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use itun_mux::{ClaimTable, MuxClaim, MuxRouter};
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, Ipv6Route, NetId, TunBatch, TunError, TunPkt};

/// Construeix un paquet IPv6/UDP; la distribució només llegeix les adreces, no verifica el control de sumes de la capa de transmissió.
fn udp_packet(src: Ipv6Addr, dst: Ipv6Addr, payload: &[u8]) -> Vec<u8> {
  let l4_len = 8 + payload.len();
  let mut wire = vec![0_u8; IPV6_HDR_LEN + l4_len];
  wire[0] = 0x60;
  wire[4..6].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[6] = PROTO_UDP;
  wire[7] = 64;
  wire[8..24].copy_from_slice(&src.octets());
  wire[24..40].copy_from_slice(&dst.octets());
  wire[40..42].copy_from_slice(&4000_u16.to_be_bytes());
  wire[42..44].copy_from_slice(&9_u16.to_be_bytes());
  wire[44..46].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[48..].copy_from_slice(payload);
  wire
}

fn main() -> Result<(), Box<dyn Error>> {
  let net_a = NetId(1);
  let net_b = NetId(2);
  let cidr_a: Ipv6Cidr = "2001:db8:a::1/64".parse()?;
  let cidr_b: Ipv6Cidr = "2001:db8:b::1/64".parse()?;
  let claim_a = MuxClaim {
    addr_li: vec![cidr_a],
    route_li: vec![Ipv6Route::new("2001:db8:a::/64".parse()?, Some(cidr_a.addr()), 10)],
    mtu: Some(1500),
  };
  let claim_b = MuxClaim {
    addr_li: vec![cidr_b],
    route_li: vec![Ipv6Route::new("2001:db8:b::/64".parse()?, Some(cidr_b.addr()), 10)],
    mtu: Some(1400),
  };

  let mut table = ClaimTable::new();
  let delta_a = table.upsert(net_a, claim_a.clone())?;
  let delta_b = table.upsert(net_b, claim_b.clone())?;
  println!(
    "net_a +{} adreces +{} rutes; net_b +{} adreces +{} rutes; MTU en vigor={:?}",
    delta_a.add_addr_li.len(),
    delta_a.add_route_li.len(),
    delta_b.add_addr_li.len(),
    delta_b.add_route_li.len(),
    table.effective_mtu()
  );

  // Una adreça o ruta només pot pertànyer a una xarxa; les declaracions solapades es rebutjen abans d'aplicar-se.
  let conflict = table.upsert(
    NetId(3),
    MuxClaim {
      addr_li: vec![cidr_a],
      ..MuxClaim::default()
    },
  );
  assert!(conflict.is_err());

  let mut router = MuxRouter::new();
  router.upsert(net_a, &claim_a);
  router.upsert(net_b, &claim_b);

  let mut rx = PktBatch::new(PktPool::new());
  for raw in [
    udp_packet("2001:db8:a::2".parse()?, "2001:db8:a::9".parse()?, b"net-a"),
    udp_packet("2001:db8:b::2".parse()?, "2001:db8:b::9".parse()?, b"net-b"),
  ] {
    let mut pkt = rx.alloc_one(DEF_HEADROOM, DEF_TAILROOM, raw.len())?;
    if !pkt.put_payload(&raw) {
      return Err(TunError::NoSpace.into());
    }
    rx.push(pkt);
  }

  router.dispatch_rx(&mut rx, &mut |net, pkt| {
    println!("Ruta cap a {net:?}, càrrega de {} bytes", pkt.payload().len());
  });
  Ok(())
}
```

En aplicar l'incremental al dispositiu, s'usa el gestor síncron:

```rust
use itun_mux::{ClaimTable, MuxClaim};
use itun_trait::{TunCfg, TunCtl};

fn apply(ctl: &mut impl TunCtl, table: &mut ClaimTable, cfg: &TunCfg) -> itun_trait::Result<()> {
  let delta = table.upsert(itun_trait::NetId(1), MuxClaim::default())?;
  // El tercer paràmetre és el MTU amb què s'obrí el dispositiu; es fa servir per restaurar-lo quan la darrera declaració de MTU marxa.
  table.sync_ctl(ctl, &delta, cfg.mtu)
}
```

## Interfície

### `ClaimTable::upsert`

Substitueix la declaració completa d'una xarxa i retorna l'incremental mínim. En cas de fallada de validació, ni la taula ni el dispositiu canvien.

### `ClaimTable::add_addr` / `del_addr`

Afegiu o elimineu una adreça en la declaració existent i retorna l'incremental. Si l'adreça ja hi és a la declaració o ja no hi és, retorna un incremental buit, sense generar crides al sistema.

### `ClaimTable::add_route` / `del_route`

Afegiu o elimineu una ruta en la declaració existent i retorna l'incremental. La ruta primer es normalitza segons les adreces de la xarxa abans de participar en la comparació.

### `ClaimTable::remove`

Extreu una xarxa i retorna totes les adreces i rutes que allibera.

### `ClaimTable::claim` / `effective_mtu`

Llegeix la declaració actual d'una xarxa, així com el MTU mínim declarat per totes les xarxes muntades.

### `ClaimTable::sync_ctl`

Reprodueix l'incremental a `TunCtl`. Primer comprova la frescor; en cas d'error, registra l'estat pendent de reparació; el MTU es baixa al final.

### `ClaimTable::submit`

Compromet l'incremental de manera asíncrona mitjançant `CtlSink`, amb les mateixes validacions i registre d'errors que `sync_ctl`.

### `MuxDelta::is_empty`

Determina si l'incremental no conté cap operació sobre el dispositiu.

### `MuxDelta::submit`

Compromet l'incremental directament quan no hi ha `ClaimTable`: primer elimina, després afegeix i finalment el MTU. No es pot verificar la frescor; la repetició de compromisos només convergeix gràcies a la idempotència de les operacions del dispositiu.

### `MuxRouter::upsert`

Instal·la o substitueix els prefixos de destí d'una xarxa. La llista de prefixos es compara després de normalitzar; només un canvi a la llista reconstrueix els contenidors i es buida la memòria cau de fluxos.

### `MuxRouter::remove`

Extreu la xarxa i es buiden els fluxos fixats.

### `MuxRouter::dispatch_rx`

Correspon per prefix més llarg de l'adreça de destí, verifica l'afiliació de l'adreça d'origen, escriu `net_id` i l'entrega al callback. Els paquets que no coincideixen o whose adreça d'origen no pertany a la xarxa es descarten.

### `MuxRouter::collect_tx`

Combina els paquets la seva adreça de destí pertanyi a `net` al lot de sortida de la targeta de xarxa, escriu `net_id`; els demés paquets es descarten.

### `MuxRouter::flow_len`

Retorna la quantitat de fluxos actualment fixats, per observar l'agitació de la memòria cau.

### `FlowCache::get` / `insert`

Interfície pública de consulta i escriptió de la memòria cau; el tipus de clau prové de `itun_pkt`:

```rust
use itun_mux::FlowCache;
use itun_pkt::FlowKey;
use itun_trait::NetId;

fn pin_flow(cache: &mut FlowCache, src: u128, dst: u128, now_sec: u64) -> Option<NetId> {
  // Clau que només conté el parell d'adreces; els altres camps són implementació interna d'itun_pkt.
  let key = FlowKey::new(src, dst);
  cache.insert(key, NetId(1), now_sec);
  cache.get(key, now_sec)
}
```

`get` no refresca el segell temporal; `insert`, quan el grup està ple, sobrescribeix l'element caducat o el més antic.

### `Mux`

`new`, `upsert`, `remove`, `router_mut`. `upsert` actualitza simultàniament la taula de declaracions i els prefixos de ruteig; en ser rebutjada, ni la meitat de la taula ni la del ruteig canvien.

## Dependències

- [itun_trait](https://crates.io/crates/itun_trait): adreces, rutes, `TunCtl`, `CtlSink` i `NetId`.
- [itun_pkt](https://crates.io/crates/itun_pkt): anàlisi d'IPv6, lots de paquets i clau de memòria cau de fluxos `FlowKey`.
- [ihash](https://crates.io/crates/ihash): hash per a taules de prefixos i memòria cau de fluxos.
- [coarsetime](https://crates.io/crates/coarsetime): rellotge de gra gruixut per a la memòria cau de fluxos.

## Detall de l'avaluació de rendiment

${ ./bench/detail.md }
