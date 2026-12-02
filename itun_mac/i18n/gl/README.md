# itun_mac

macOS `utun`: I/O en lotes por vectores e backend de control nativo BSD.

Mediante `recvmsg_x` / `sendmsg_x` de XNU, despraza ata 64 paquetes nunha única chamada ao sistema e emprega dous `iovec` para separar a cabeceira de 4 bytes da familia de protocolos da carga IPv6; a ruta de recepción non despraza nin zera a carga.

O plano de control utiliza directamente `ioctl` de BSD e mensaxes de enrutamento `PF_ROUTE`, sen lanzar procesos de `ifconfig` ou `route`.

## Avaliación de rendemento

${ ./bench.md }

## Capacidades principais

### I/O en lotes

Unha única socket de control de `utun` é unha fila, independentemente do número de filas configuradas; cando se precisa multicore, a capa superior fai un abanico por hash de fluxo nunha única fila.

`MacTunQueue` sondea os símbolos privados `recvmsg_x` e `sendmsg_x` ao abrir:

- Cando os símbolos están dispoñibles, unha chamada despraza ata 64 paquetes.
- Cando a caixa de arena oculta os símbolos, rétese automaticamente a `recvmsg` / `sendmsg` por paquete.

As ranuras de recepción preasignan paquetes do pool; o segundo iovec apunta directamente á carga do paquete e o primeiro á zona de traballo de 4 bytes da familia de protocolos. Despois da escritura do kernel só se compromete a lonxitude real, sen copiar nin zerar.

No envío, cada ranura restaura a marca de familia IPv6 e remátase con dous iovec; unha volta de recepción sobreescribe esas ranuras de traballo, polo que cada envío as reescribe.

As filas baleiras suspenden mediante a espera de dispoñibilidade de kqueue de `hio`; as filas que acaban de recibir paquetes fan algún reintento inmediato antes de suspender. Sen `hio` devólvese `NotSupported`.

A lonxitude de trama que pode acoller unha ranura de recepción determínase polo bloco do pool menos as reservas de cabeceira e rabo, polo que `mtu_bound` pode ser menor que o tamaño do bloco; as tramas que superan a fronteira non se reciben.

### Plano de control

`MacTunCtl` xestiona a activación/desactivación de interfaces, o MTU, os endereces IPv6 e as rotas:

- As bandeiras de interface e o MTU van por `SIOCGIFFLAGS` / `SIOCSIFMTU`.
- Os enderezos van por `SIOCAIFADDR_IN6` / `SIOCDIFADDR_IN6`, e ao engadir inclúese `IN6_IFF_NODAD`.
- As rotas van por `RTM_ADD` / `RTM_DELETE` na socket `PF_ROUTE`.

Un cambio de prefixo do enderezo elimina primeiro a forma vella e despois engade a nova, porque Darwin acepta un segundo alias pero mantén a máscara vella. Eliminar un enderezo non reescribe a entrada de rota do kernel; só limpa a fonte preferida que o ancla na instantánea: o kernel mantén esa entrada e deixa que o sistema elixa outro enderezo de orixe; reescribila podería de feito eliminar a rota.

Ao cambiar o prefixo do enderezo, as rotas que o anclan captúranses primeiro e reimplántanse cando se readapta o enderezo:

- Fallo na eliminación: a instantánea cámbiase á forma sen fonte.
- Eliminación exitosa pero reengadir cunha fonte fallou: reengádese a meirande esforzo unha rota sen fonte para evitar un burato negro no destino; só se este retroceso tamén fallase elimínase a entrada da instantánea.

A instantánea de rotas mantén só unha entrada por prefixo de destino, porque a socket de enrutamento coincide por destino máis máscara. Un engadido que atopa `EEXIST` indica que xa hai unha rota que ten ese prefixo, pero non se garante que a instale este mango, polo que non se rexistra na instantánea; a eliminación só emite os destinos rexistrados na instantánea, para evitar eliminar por engano as rotas do propio anfitrión.

## Uso

O `utun` asigna nomes de unidades polo kernel, polo que primeiro ábrese a fila para obter o nome e despois pásase o nome, o MTU e o límite superior que a fila pode soportar ao plano de control:

```rust
use itun_mac::{MacTunCtl, MacTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(MacTunCtl, MacTunQueue), Box<dyn std::error::Error>> {
  let queue = MacTunQueue::open(cfg)?;
  // O plano de control aplica o MTU primeiro e activa a interface.
  let mut ctl = MacTunCtl::open(queue.name(), cfg.mtu, queue.mtu_bound())?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue))
}
```

O envío e recepción de paquetes é coherente con outros backends:

```rust
use itun_mac::MacTunQueue;
use itun_pkt::{PktBatch, PktPool};
use itun_trait::TunQueue;

async fn serve(queue: &mut MacTunQueue) -> itun_trait::Result<()> {
  let mut batch = PktBatch::new(PktPool::new());
  queue.recv_batch(&mut batch).await?;
  queue.send_batch(&mut batch).await?;
  Ok(())
}
```

## Permisos

Crear unha socket de control de `utun`, modificar bandeiras de interface e MTU, engadir ou eliminar enderezos e rotas require privilexios de root.

Cando os permisos son insuficientes, os erros mápense a `TunError::PermissionDenied`. O crate non eleva privilexios por si mesmo; cando sexa necesario executar como servizo de sistema ou elevar privilexios, pódese combinar a característica `hot` de `itun` con [elev](https://crates.io/crates/elev).

## Interface

### `MacTunQueue::open`

Abre unha fila de `utun` segundo `TunCfg`. Un nome baleiro ou `utun` deixa que o kernel asigne a unidade; `utun<N>` solicita unha unidade específica. Devólvese un erro se a configuración é inválida, a xeometría de recepción non cabe nun bloco do pool ou falla a configuración da socket; un fallo na axuste de buffers non afecta a apertura.

### `MacTunQueue::name`

Devolve o nome da interface asignado polo kernel.

### `MacTunQueue::mtu_bound`

Devolve o bloco actual do pool e o MTU máximo que se pode recibir coa reserva. O plano de control úsao para rexeitar MTUs que se truncarían na recepción.

### `MacTunCtl::open`

Abre o plano de control, aplica o MTU e activa a interface. `max_mtu` pásase normalmente como `queue.mtu_bound()`; un MTU por baixo do mínimo IPv6 devolve `InvalidMtu` e un por riba do límite devolve `NoSpace`.

### Implementación de `TunCtl` en `MacTunCtl`

Proporciona `name`, `if_idx`, `mtu`, `set_mtu`, engadida/eliminación de enderezos e rotas e lectura de retorno. A eliminación de enderezos e rotas é idempotente; as rotas cómparanse por destino.

## Dependencias

- [itun_trait](https://crates.io/crates/itun_trait): fila, plano de control e tipos de enderezo.
- [itun_pkt](https://crates.io/crates/itun_pkt): pool, análise IPv6, sumas de verificación e segmentación.
- [hio](https://atomgit.com/net3/hio): espera de dispoñibilidade de kqueue proporcionada pola característica `watch`.
- [libc](https://crates.io/crates/libc): sockets de control de Darwin, ioctls e mensaxes de enrutamento.

## Detalle da avaliación de rendemento

${ ./bench/detail.md }
