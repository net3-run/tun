# itun_mux

Permitir que varias redes virtuais independentes reutilicen o mesmo dispositivo TUN.

O plano de control primeiro demostra que os enderezos e prefixos de encamiñamento de cada rede son mutuamente disxuntos e despois comprime cada cambio nun incremento mínimo; o plano de datos clasifica por correspondencia do prefixo máis longo do enderezo de destino e usa un caché de fluxos limitado para fixar os fluxos validados na rede correspondente.

Aplícase en escenarios onde se executan varias redes de superposición no mesmo anfitrión e deséase que todo o tráfico comparta unha única tarxeta de rede virtual e un conxunto de bucles de envío e recepción vinculados a núcleos.

## Avaliación de rendemento

${ ./bench.md }

## Capacidades centrais

### Declaracións de mutua exclusión

`MuxClaim` describe os enderezos locais, os encamiñamentos e o MTU que unha rede vai ocupar. Os listados de ambos os lados trátanse como conxuntos: ordénanse, elimínanse duplicados e despois compáranse; a orde que fornece o chamador non afecta ao incremento.

Dentro da mesma declaración, dun mesmo enderezo só se conserva o prefixo máis amplo e dun mesmo prefixo de destino só se conserva a métrica máis baixa; isto coincide coas entradas que o kernel finalmente conserva.

`ClaimTable::upsert` realiza todas as validacións antes de enviar nunha soa chamada:

- O enderezo debe ser declarable; os enderezos locais de ligazón, multidifusión, bucle e sin especificar devolven `NotSupported`.
- A fonte preferida do encamiñamento debe pertencer aos enderezos desta rede; caso contrario devólvese `Conflict`. O kernel desasocia a fonte preferida do encamiñamento cando o enderezo desaparece; se outra rede elimina ese enderezo, esta declaración quedará permanentemente por diante do dispositivo e ningún incremento posterior podería reparalo.
- A nova declaración non debe solaparse cos enderezos nin cos prefixos de encamiñamento das demais redes; en caso contrario devólvese `Conflict`; unha declaración rexeitada non se aplica de forma parcial.

Cambiar o prefixo dun enderezo reescribe os encamiñamentos que o teñen anclado para que a fonte preferida se restableza cando o enderezo se reinstale; cando un enderezo se elimina de forma permanente, os encamiñamentos desta rede que o anclan borran a fonte preferida.

### Incremento mínimo e reparación de fallos

`MuxDelta` só transporta as entradas que realmente cambiaron: engadir ou eliminar enderezos, engadir ou eliminar encamiñamentos, un novo MTU mínimo ou o marcador de «a última rede que declaraba o MTU xa saiu».

`ClaimTable::sync_ctl` reproduce o incremento no manexidor síncrono do dispositivo; o terceiro parámetro é o MTU co que se abriu o dispositivo e úsase para restauralo cando a última rede que declaraba o MTU sae.

- Antes da reprodución verifícase que o incremento segue a corresponder á táboa actual, incluído o MTU compartido. Se mentres tanto unha nova declaración xerou un incremento, o antigo devolve `Superseded` e non empurra o dispositivo a un estado anterior.
- Os enderezos e encamiñamentos aplícanse primeiro e o MTU envíase ao final; se o dispositivo rexeita un MTU, non se bloquean en cadea os enderezos e encamiñamentos do mesmo incremento.
- As eliminacións preceden ás adicións, polo que ningún enderezo aparece dous instantes; as entradas que o dispositivo xa ten coincidentes omitense, polo que a reprodución do mesmo incremento é idempotente.
- Eliminar un enderezo borra a fonte preferida dos encamiñamentos anclados, polo que a instantánea dos encamiñamentos léese despois da fase de enderezos para que as adicións seguintes poidan reescribir esa liña.

Se calquera paso falla, a táboa márcase como pendente de reparación. O seguinte cambio de declaración volverá a informar de todas as entradas actuais e completará as eliminacións incompletas do incremento fallido; de contrario, os enderezos ou encamiñamentos dunha rede xa retirada quedarían no dispositivo de forma permanente.

`ClaimTable::submit` envía a través dun `CtlSink` asíncrono, reutilizando o mesmo conxunto de validacións de frescura e rexistro de fallos. `MuxDelta::submit` é unha entrada de envío en bruto sen táboa dispoñible: non pode comparar a instantánea do dispositivo nin verificar se o incremento segue sendo o actual; só é axeitado onde non se ten acceso a un `ClaimTable`.

### Clasificación sen bloqueos

`MuxRouter` constrúe cubos de hash segundo a lonxitude do prefixo, consultando do prefixo máis longo ao máis curto; se o enderezo de orixe dun fluxo non está dentro do prefixo de destino, debe ademais pertencer á rede que coincide.

Ningunha das rutas de envío e recepción toma bloqueos, nin toca variables atómicas, nin fai asignacións de montón por paquete, nin pasa por lotes intermedios de almacenamento:

- `dispatch_rx` escolle a rede polo enderezo de destino, verifica a pertenza do enderezo de orixe, escribe `PktMeta::net_id` e logo entrega o paquete ao chamador seguindo a orde orixinal.
- `collect_tx` só verifica que o enderezo de destino pertence á rede emisora. As redes virtuais son código no mesmo proceso que detenta o manexidor do dispositivo; o suplantamento de enderezo de orixe non é unha fronte que esta capa poida defender; comprobar só o destino tamén permite que as redes usen enderezos de orixe locais de ligazón de forma legal.

`FlowCache` usa o par de enderezos de `itun_pkt::FlowKey` como chave, selecciona o grupo mediante `addr_hash`, emprega unha asociación de 4 vías cun límite fixo de `FLOW_CACHE_LIMIT` (4096 entradas) e as entradas caducan despois de `FLOW_TTL_SEC` (180 segundos) sen uso. O tipo defíneo `itun_pkt`; `itun_mux` xa non exporta un tipo co mesmo nome. O baleirado completo da táboa faise mediante un número de xeración en tempo constante, sen tocar o montón.

As actualizacións en quente que non cambian a lista de prefixos (por exemplo, só axustar o MTU) conservan o caché de fluxos; calquera cambio de prefixos baleira o caché, porque unha rede no caché podería xa non ter o enderezo de destino que a anclaba.

### Fachada

`Mux` detén simultaneamente `ClaimTable` e `MuxRouter`. Un cambio de declaración actualiza ao mesmo tempo a táboa de control, os prefixos de encamiñamento e o incremento, evitando actualizar só a táboa e esquecer os encamiñamentos, o cal faría que o tráfico seguíase a enviar a redes xa retiradas.

Ambos os obxectos tamén poden usarse de forma independente: cando sexa necesario pilotar o plano de control e o plano de datos desde núcleos distintos, basta con combinar `ClaimTable` e `MuxRouter` directamente.

## Uso

O fluxo seguinte é coherente con `examples/claim_router.rs`: decláranse dous prefixos non solapados, verifícase que unha declaración en conflito se rexeita e logo os paquetes entréganse á rede correspondente segundo o prefixo de destino.

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use itun_mux::{ClaimTable, MuxClaim, MuxRouter};
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, Ipv6Route, NetId, TunBatch, TunError, TunPkt};

/// Constrúe un paquete IPv6/UDP; a clasificación só le os enderezos, non valida a suma de comprobación de capa de transporte.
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
    "net_a +{} enderezos +{} encamiñamentos; net_b +{} enderezos +{} encamiñamentos; MTU efectivo={:?}",
    delta_a.add_addr_li.len(),
    delta_a.add_route_li.len(),
    delta_b.add_addr_li.len(),
    delta_b.add_route_li.len(),
    table.effective_mtu()
  );

  // Un enderezo ou un encamiñamento só pode pertencer a unha rede; as declaracións solapadas rexeítanse antes de aplicar.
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
    println!("Encamiñado a {net:?}, carga {} bytes", pkt.payload().len());
  });
  Ok(())
}
```

Cando se aplique un incremento ao dispositivo, úsese o manexidor síncrono:

```rust
use itun_mux::{ClaimTable, MuxClaim};
use itun_trait::{TunCfg, TunCtl};

fn apply(ctl: &mut impl TunCtl, table: &mut ClaimTable, cfg: &TunCfg) -> itun_trait::Result<()> {
  let delta = table.upsert(itun_trait::NetId(1), MuxClaim::default())?;
  // O terceiro parámetro é o MTU co que se abriu o dispositivo; úsase para restauralo cando a última declaración de MTU sae.
  table.sync_ctl(ctl, &delta, cfg.mtu)
}
```

## Interface

### `ClaimTable::upsert`

Substitúe a declaración completa dunha rede e devolve o incremento mínimo. Se a validación falla, nin a táboa nin o dispositivo cambian.

### `ClaimTable::add_addr` / `del_addr`

Engade ou elimina un enderezo nunha declaración existente e devolve o incremento. Se o enderezo xa estaba na declaración ou xa non existía, devólvese un incremento baleiro sen xerar chamadas de sistema.

### `ClaimTable::add_route` / `del_route`

Engade ou elimina un encamiñamento nunha declaración existente e devolve o incremento. O encamiñamento normalízase primeiro segundo os enderezos da rede antes de participar na comparación.

### `ClaimTable::remove`

Retira unha rede e devolve todos os enderezos e encamiñamentos que libera.

### `ClaimTable::claim` / `effective_mtu`

Lê a declaración actual dunha rede, así como o MTU mínimo declarado por todas as redes montadas.

### `ClaimTable::sync_ctl`

Reproduce o incremento en `TunCtl`. Verifícase primeiro a frescura; en caso de fallo rexístrase o estado pendente de reparación; o MTU envíase ao final.

### `ClaimTable::submit`

Envia o incremento de forma asíncrona a través de `CtlSink`, coas mesmas validacións e rexistro de fallos que `sync_ctl`.

### `MuxDelta::is_empty`

Determina se o incremento non contén ningunha operación de dispositivo.

### `MuxDelta::submit`

Sen `ClaimTable` dispoñible, envía o incremento directamente: eliminar primeiro, engadir despois, MTU ao final. Non se pode verificar a frescura; os envíos repetidos só converxen grazas á idempotencia das operacións de dispositivo.

### `MuxRouter::upsert`

Instala ou substitúe os prefixos de destino que pertencen a unha rede. A lista de prefixos compárase despois de normalizar; só se reconstrúen os cubos e se baleira o caché de fluxos cando a lista cambia.

### `MuxRouter::remove`

Retira a rede e baleira os fluxos anclados.

### `MuxRouter::dispatch_rx`

Corrésponse polo prefixo máis longo do enderezo de destino, verifica a pertenza do enderezo de orixe, escribe `net_id` e entrega ao chamador. Os paquetes sen correspondencia ou cuxa orixe non pertence á rede escártanse.

### `MuxRouter::collect_tx`

Fusiona no lote de saída da tarxeta de rede os paquetes cuxo enderezo de destino pertence a `net` e escribe `net_id`; o resto escártese.

### `MuxRouter::flow_len`

Devolve o número actual de fluxos anclados, útil para observar a oscilación do caché.

### `FlowCache::get` / `insert`

Interface pública de consulta e escrita do caché; o tipo de chave provén de `itun_pkt`:

```rust
use itun_mux::FlowCache;
use itun_pkt::FlowKey;
use itun_trait::NetId;

fn pin_flow(cache: &mut FlowCache, src: u128, dst: u128, now_sec: u64) -> Option<NetId> {
  // Chave que só contén o par de enderezos; os demais campos son implementació interna de itun_pkt.
  let key = FlowKey::new(src, dst);
  cache.insert(key, NetId(1), now_sec);
  cache.get(key, now_sec)
}
```

`get` non actualiza marcas temporais; `insert`, cando o grupo está cheo, sobreescribe a entrada caducada ou a máis antiga.

### `Mux`

`new`, `upsert`, `remove`, `router_mut`. `upsert` actualiza simultaneamente a táboa de declaracións e os prefixos de encamiñamento; se se rexeita, nin unha nin outra se modifican.

## Dependencias

- [itun_trait](https://crates.io/crates/itun_trait): enderezos, encamiñamentos, `TunCtl`, `CtlSink` e `NetId`.
- [itun_pkt](https://crates.io/crates/itun_pkt): análise IPv6, lotes de paquetes e a chave de caché de fluxos `FlowKey`.
- [ihash](https://crates.io/crates/ihash): hash da táboa de prefixos e do caché de fluxos.
- [coarsetime](https://crates.io/crates/coarsetime): reloxo de grosa granularidade para o caché de fluxos.

## Detalles da avaliación de rendemento

${ ./bench/detail.md }
