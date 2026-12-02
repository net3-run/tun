# itun_linux

Backend TUN de Linux con múltiples colas nativas e aceleración de descarga.

Vincula un descritor de cola independente a cada núcleo mediante `IFF_MULTI_QUEUE`, le e escribe a cabeceira de descarga virtio in situ na zona reservada da cabeceira do paquete mediante `IFF_VNET_HDR`, e xestiona enderezos e rutas IPv6 mediante `AF_NETLINK` nativo.

Adecuado para construír en Linux redes de superposición ou programas de reenvío con colas exclusivas por núcleo, que requiren descarga GSO/GRO e baixo custo de chamadas ao sistema.

## Avaliación do rendemento

${ ./bench.md }

## Capacidades principais

### Dispositivo e colas

`LinuxTun::open` crea unha interface TUN e devolve un descritor de control e as colas abertas segundo a cantidade configurada. A primeira cola encárgase de crear a interface e o núcleo asígnalle un nome; as demais colas engádense á mesma interface; o número máximo de colas é 256.

Cando se activa `vnet_hdr`, cada cola le e escribe 10 bytes de `virtio_net_hdr` na zona reservada da cabeceira do paquete, e a reserva de cabeceira debe ser de polo menos 10 bytes.

Ao abrir o dispositivo, negócianse as capacidades de descarga:

- Solicítanse `TUN_F_CSUM`, `TUN_F_TSO6` e `TUN_F_USO6`.
- Se un núcleo antigo rexeita `TUN_F_USO6`, volve a só descarga TCP e o dispositivo aínda se pode abrir con normalidade; `LinuxTunCtl::udp_gso` informa de se a descarga de segmentación UDP está dispoñible.
- Ao desactivar `vnet_hdr`, ponse a cero a máscara de descarga a nivel de dispositivo para evitar que unha interface persistente conserve a configuración dun proceso anterior.

Ao abrir, empréganse `RTM_NEWLINK` + `IFLA_GSO_MAX_SIZE` para baixar o límite de agregación do dispositivo a «bloque do pool − reserva de cabeceira − reserva de cola», evitando que unha agregación próxima a 64 KiB quede sen un bloque que a poida conter despois da lectura. Se un núcleo antigo non acepta ese atributo, omítese; só se perde unha agregación moi próxima ao límite e iso non afecta á apertura.

### Recepción de paquetes

Os descritores das colas ábrense con `O_NONBLOCK`. En cada recepción intentase unha lectura non bloqueante; se a cola está baleira, entrégase o descritor a `wait_raw_fd` de `hio` e volve lerse cando está lista, sen sondar en baleiro.

Cando se activa `vnet_hdr`, faise un `readv` en dúas partes: a primeira le directamente na zona reservada da cabeceira do paquete, a segunda nun buffer de desbordamento reutilizable de 64 KiB. Un superpaquete GSO que supere o primeiro iovec cópiase unha soa vez a un bloque do pool que o poida conter e despois entrégase con normalidade.

Despois de recibir un paquete:

- Decódificase a cabeceira virtio e retírase o marco de 10 bytes; os marcos que non se poden analizar descártanse directamente.
- Os paquetes con descritor GSO divídense en segmentos normais segundo a xeometría da cola; se a división falla, desfanse os segmentos xa engadidos.
- Nos paquetes con `needs_csum`, complétase a suma de comprobación in situ e bórrase a marca.
- Filtranse por enderezo de destino os de enlace local/multidifusión e despois calcúlase o hash de fluxo.

As colas que acaban de recibir un paquete fan varios reintentos inmediatos adicionais antes de suspenderse á espera, para reducir unha ida e volta da planificación por cada lote; as colas ociosas suspéndense tras a primeira lectura baleira.

Cando non hai un runtime `hio`, as colas devolven `NotSupported` e non se produce panic.

### Envío de paquetes

Se `vnet_hdr` non está activado, emprégase primeiro `wire_ready` para converter os paquetes GSO e os que esperan completar a suma de comprobación en paquetes normais listos para transmitir directamente.

Cando se activa `vnet_hdr`:

- Primeiro descártanse os descritores inválidos que o núcleo rexeitaría, para evitar que un só paquete faga fallar toda a rolda de escritura.
- Cando o lote ten polo menos dous paquetes, fusiónanse os do mesmo fluxo: os segmentos pequenos xúntanse nun superpaquete e o núcleo segmenta nunha soa operación.
- A fusión UDP só se activa despois de que `TUN_F_USO6` se negocie con éxito.
- Cada paquete usa unha cabeceira scratch de 10 bytes residente para facer `writev`, sen modificar o paquete orixinal.

Se o envío atopa `EAGAIN`, suspéndese á espera de que a escritura estea lista. Unha escritura curta indica que parte dos bytes xa están na liña; o paquete descártase xunto co erro e non se reintenta.

### Plano de control

`LinuxTunCtl` engade e elimina enderezos IPv6 e rutas estáticas mediante `AF_NETLINK` nativo, sen chamar a `ip` nin a `ifconfig`.

- Ao inxectar enderezos, actívase `IFA_F_NODAD` para saltar o atraso da detección de enderezos duplicados.
- As instantáneas de enderezos e rutas actualízanse ao abrir, ao activar e desactivar a interface e en caso de conflito de prefixos; as adicións normais rexístranse coa confirmación do núcleo, e despois de eliminar un enderezo vólvese ler a instantánea de rutas, porque o núcleo tamén desvincula a fonte preferida das rutas fixadas.
- Un enderezo só conserva un prefixo; outro prefixo para o mesmo enderezo elimínase e despois engádese, e a eliminación limpa a fonte preferida das rutas fixadas.
- A métrica `0` normalízase á prioridade predeterminada do núcleo `1024`.
- Só se eliminan as rutas rexistradas na instantánea; as rutas co mesmo destino creadas polo sistema ou por outros procesos non se borran por erro.
- Ao desactivar a descarga, ponse a cero a máscara do dispositivo.

## Uso

```rust
use itun_linux::{LinuxTun, LinuxTunQueue};
use itun_pkt::{PktBatch, PktPool};
use itun_trait::{TunCfg, TunCtl, TunQueue};

fn open(cfg: &TunCfg) -> Result<(itun_linux::LinuxTunCtl, Vec<LinuxTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = LinuxTun::open(cfg)?;
  // Os enderezos e as rutas só teñen efecto despois de que a interface estea no estado up.
  ctl.set_up(true)?;
  if !ctl.udp_gso() {
    // O núcleo non negociou a descarga de segmentación UDP; o lado de envío non fusiona datagramas UDP.
  }
  Ok((ctl, queue_li))
}

async fn serve(queue: &mut LinuxTunQueue, batch: &mut PktBatch) -> itun_trait::Result<()> {
  // Cada cola debería estar vinculada ao seu propio núcleo; aquí só se demostra a chamada de recepción dunha soa cola.
  queue.recv_batch(batch).await?;
  Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
  let cfg = TunCfg::new().with_queue_cnt(4).with_vnet_hdr(true);
  let (_ctl, mut queue_li) = open(&cfg)?;
  let mut batch = PktBatch::new(PktPool::new());
  let _queue = queue_li.first_mut();
  let _ = &mut batch;
  Ok(())
}
```

O plano de control engade e elimina enderezos e rutas:

```rust
use itun_trait::{Ipv6Cidr, Ipv6Route, TunCtl};

fn configure(ctl: &mut impl TunCtl) -> itun_trait::Result<()> {
  let cidr: Ipv6Cidr = "fd00::1/64".parse()?;
  ctl.add_addr(cidr)?;
  // A fonte preferida debe ser un enderezo xa declarado nesta interface.
  ctl.add_route(Ipv6Route::new("fd00:1::/64".parse()?, Some(cidr.addr()), 100))?;
  Ok(())
}
```

## Permisos

Abrir `/dev/net/tun`, `TUNSETIFF`, modificar a MTU e os sinalizadores da interface, e engadir ou eliminar enderezos e rutas mediante netlink requiren `CAP_NET_ADMIN`; normalmente execútase como root.

Cando faltan permisos, o erro do sistema operativo mapéase a `TunError::PermissionDenied`. O crate non eleva privilexios por si mesmo; cando cómpre elevar privilexios ou executalo como servizo, pódese usar [elev](https://crates.io/crates/elev) xunto coa característica `hot` de `itun`.

## Interface

### `LinuxTun::open`

Crea o dispositivo e devolve `(LinuxTunCtl, Vec<LinuxTunQueue>)`. Devolve un erro se a configuración é inválida, se o número de colas supera 256, se a reserva de cabeceira non pode conter a cabeceira virtio, se a xeometría excede o bloque do pool ou se falla unha chamada ao sistema operativo.

### `LinuxTunQueue`

Implementa `TunQueue<Batch = PktBatch>` e proporciona `queue_idx`, `recv_batch` e `send_batch`. Cada cola debería estar vinculada ao seu propio núcleo.

### `LinuxTunCtl::set_up`

Con `SIOCGIFFLAGS` / `SIOCSIFFLAGS` só se alterna `IFF_UP`, consérvanse os demais sinalizadores e actualízanse as instantáneas de enderezos e rutas.

### `LinuxTunCtl::udp_gso`

Informa de se o dispositivo acepta `TUN_F_USO6`. Só cando é certo, o lado de envío fusiona os segmentos UDP.

### Implementación de `TunCtl` en `LinuxTunCtl`

Proporciona `name`, `if_idx`, `mtu`, `set_mtu`, `add_addr`, `del_addr`, `addr_li`, `add_route`, `del_route`, `route_li` e `norm_route`. A MTU non pode ser superior ao valor da apertura; a eliminación de enderezos e rutas compárase pola identidade do dispositivo e, se xa non existe, considérase éxito.

## Dependencias

- [itun_trait](https://crates.io/crates/itun_trait): tipos de cola, plano de control e enderezos.
- [itun_pkt](https://crates.io/crates/itun_pkt): pool, análise de IPv6, sumas de comprobación e GRO/GSO.
- [hio](https://atomgit.com/net3/hio): espera de descritores de ficheiro listos que ofrece a característica `watch`.
- [libc](https://crates.io/crates/libc): chamadas ao sistema ioctl de TUN e netlink.

## Detalle da avaliación do rendemento

${ ./bench/detail.md }
