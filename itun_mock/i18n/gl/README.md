# itun_mock

Simulador dunha tarxeta de rede virtual bidireccional sen privilexios.

Acopla dúas ligazóns virtuais en memoria e permite executar o fluxo completo de recepción, filtrado, reparto, contrapresión e plano de control, sen permisos de administrador, sen controladores de kernel e sen dispositivos reais.

Apto para probas unitarias, exemplos e suites de referencia; tamén funciona baixo Miri.

## Capacidades centrais

### Endpoints emparellados

`MockTunPair::new` crea dous extremos segundo `TunCfg`. Cada extremo ten o seu propio plano de control e `queue_cnt` filas; cando o nome está baleiro, os dous extremos chámanse `mock0` e `mock1` respectivamente, mentres que cando se configura un nome, ambos comparten o mesmo porque describen a mesma ligazón virtual.

As filas baseanse en `Rc<RefCell<..>>`; o obxecto completo é `!Send`, consistente co tempo de execución monofío que substitúe, polo que debe permanecer no fío que o creou.

### Plano de datos

Os paquetes enviados a un extremo pasan primeiro polo filtrado de ruído e MTU dese extremo, e despois encamiñanse mediante un hash da 5-tupla IPv6 a unha fila do outro extremo, simulando o comportamento RSS dunha tarxeta real multifila.

Os bloques do pool transfírense directamente entre extremos; un viaxe ida-e-volta só move un punteiro sen copiar bytes da carga; cando o último poseinte dun bloque o solta, volve ao pool orixinario.

Cada fila almacena como máximo `QUEUE_CAP` (64) paquetes:

- `send_batch` só acepta o prefixo que cabe e que xa foi encamiñado por orde; se o primeiro paquete non cabe, devolve 0 e os demais permanecen no lote.
- `recv_batch` queda suspenso nunha fila baleira ata que o outro extremo escribe e o desperta; útil para validar contrapresión e seguridade de cancelación.

Os dous lados (emisión e recepción) aplican filtrado de ruído e de sobrepaso de MTU; os fondos reais só filtran no lado de recepción, polo que o substituto é máis estrito.

A recepción reutiliza directamente o `PktMeta` do emisor, incluído `net_id` e os descritores GSO, sen simular a reconstrución de descritores por dispositivos reais. As probas que dependen de metadatos entre dispositivos só valen para o substituto.

O número de filas de cada lado é estritamente igual a `queue_cnt`; polo tanto, os casos de uso de reparto multifila só representan Linux; os fondos reais de macOS e Windows abren unha soa fila.

### Plano de control

`MockTunCtl` mantén en memoria o MTU, enderezos IPv6 virtuais e a táboa de rutas, permitindo a lectura en tempo real para validar os efectos do control dinámico. A semántica aliñase co fondo real:

- Un enderezo por prefixo, unha ruta por prefixo de destino; a eliminación actúa por identidade.
- Enderezos de ligazón local, multicast, bucle e non especificado devolven `NotSupported`.
- A eliminación dun enderezo limpa a fonte preferida das rutas atadas.
- `add_route` só substitúe a liña cando a métrica difire, co mesmo comportamento que Linux e Windows; macOS conserva a liña antiga, e cambiar a métrica require unha eliminación máis unha adición en `sync_route_li`.
- `del_route` elimina por prefixo de destino, como en macOS e Windows; Linux elimina por destino máis métrica e só elimina as liñas da instantánea.
- Cambiar o prefixo non limpa a fonte preferida, como en macOS e Windows; Linux sí limpa.
- `norm_route` dobra a métrica `0` a `1024` segundo Linux.

O substituto adopta a regra de dobrado de métrica de Linux, facendo que unha mesma declaración sexa comparativamente consistente nos tres fondos; `del_addr` limpa a fonte preferida das rutas atadas, como en Linux e macOS. Cando se requira a semántica estrita de eliminación de rutas de Linux, úsese o substituto de dispositivo das probas de mux.

Á apertura valídase a reserva de cabeceira de 10 bytes de `vnet_hdr` e o límite superior de 256 filas, mantendo a consistencia con Linux. `set_mtu` rexeita valores por baixo do mínimo de IPv6 ou por riba do MTU de apertura: a fiestra de recepción xa está determinada á apertura, e como cun dispositivo real só se pode pechar e volver abrir para ensanala.

## Uso

O fluxo seguinte coincide con `examples/pair_echo.rs`: engádese un enderezo a un extremo, envíese un paquete IPv6/UDP dende o outro, e despois reciba no extremo contrario e relea o plano de control.

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use hio::Runtime;
use itun_mock::MockTunPair;
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, TunBatch, TunCfg, TunCtl, TunError, TunPkt, TunQueue};

/// Constrúe un paquete IPv6/UDP; o dispositivo simulado só filtra e reparte segundo a cabeceira IPv6.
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

    // O extremo contrario encamiña mediante un hash da 5-tupla IPv6; cunha fila única, cae sempre nesta fila.
    let mut rx = PktBatch::new(PktPool::new());
    let got = server.recv_batch(&mut rx).await?;
    println!(
      "Enviaronse {sent} paquetes, recibiaronse {got} paquetes, primeira carga de {} bytes",
      rx.slice().first().map_or(0, |pkt| pkt.payload().len())
    );
    Ok::<(), itun_mock::Error>(())
  })?;

  println!("MTU={}, enderezo={:?}", side_a.ctl.mtu(), side_a.ctl.addr_li());
  Ok(())
}
```

## Interface

### `MockTunPair::new`

Crea dous extremos segundo a configuración. Devolve erro cando a configuración é illécita, a xeometría de recepción non cabe nun bloque do pool, a reserva de cabeceira de `vnet_hdr` é inferior a 10 bytes, ou o número de filas é 0 ou superior a 256, sen deixar obxectos medio construídos.

### `MockSide`

Os dous campos públicos dun extremo: `ctl` é o plano de control, e `queue_li` son as filas ordenadas por `queue_idx`.

### `MockTunQueue::rx_len`

Devolve o número de paquetes que agarda actualmente esta fila. As probas poden confirmar que a fila non está baleira antes de suspender en `recv_batch`.

### `QUEUE_CAP`

Capacidade dunha fila de recepción individual, fixa en 64.

### `MockTunCtl`

Implementa `TunCtl`, ofrecendo `name`, `if_idx`, `mtu`, `set_mtu`, adición/eliminación e lectura de enderezos e rutas, así como `norm_route`. A adición e a eliminación son idempotentes, e `sync_addr_li` e `sync_route_li` converxen sen casos especiais.

## Dependencias

- [itun_trait](https://crates.io/crates/itun_trait): contratos de dispositivo, fila, plano de control e rede virtual.
- [itun_pkt](https://crates.io/crates/itun_pkt): bloques do pool, análise de IPv6 e filtrado de ruído.
- [hio](https://atomgit.com/net3/hio): primitivas de desperte de fío único proporcionadas pola característica `sync`.
