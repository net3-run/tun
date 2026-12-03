# itun_win

Banco de control de IP Helper e anel de memoria compartida de Wintun en Windows.

Carga dinámicamente `wintun.dll`, conecta os eventos de lectura ao mecanismo de agarda de paquetes IOCP de `hio` e realiza unha copia necesaria entre o anel compartido e os paquetes do pool.

O plano de control chama a IP Helper polo LUID da interface, configura o MTU, desactiva a detección de enderezos duplicados e xestiona os enderezos e roteamentos IPv6.

## Avaliación de rendemento

${ ./bench.md }

## Capacidades fundamentais

### Enlazamento dinámico de Wintun

`Wintun` carga a librería e resolve todos os puntos de entrada no primeiro uso; a ruta quente só chama a ponteiros de función.

Orde de carga predeterminada:

1. A ruta indicada pola variable de entorno `ITUN_WINTUN_DLL`.
2. `wintun.dll` no mesmo directorio que o executabel.
3. A orde de busca predeterminada do sistema.

Os dous primeiros pasos execútanse antes para evitar que elementos `PATH` maliciosos secuestren a DLL mediante un nome de ficheiro nudo; cando se deba evitar por completo a busca predeterminada, a implantación debe definir a variable de entorno ou situar a DLL ao lado do executabel.

Se xa existe un adaptador co mesmo nome, ábrese directamente; senón, crése. O GUID do adaptador deriva do nome, polo que a identidade permanece estable tras reiniciar.

Cada adaptador de Wintun ten só un par de aneis compartidos, polo que, independentemente do valor configurado de `queue_cnt`, só se abre unha fila; a expansión multinúcleo fálcase por hash de fluxo no nivel superior. Un adaptador só permite unha sesión; se outro proceso abre un adaptador co mesmo nome, devólvese `AlreadyExists`.

### Recepción de paquetes

`WinTunQueue` toma paquetes do anel de recepción, analízaos e filtra IPv6, cópiaos ao paquete do pool e libera inmediatamente a posición do anel.

Cando o anel está baleiro, o evento read-wait da sesión entrégase á ponte de agarda de paquetes IOCP de `hio`, sen ocupar un fío de sondeo. Os eventos sincrónicos non informan de desconexión nin de erros, polo que a espera ten un límite de 1 segundo; a seguinte recepción converterá un adaptador desaparecido en `ERROR_HANDLE_EOF`, sen bloqueamento permanente.

Unha única recepción trata no máximo 64 rondas, para evitar que unha tempestade de filtraxe ocupe un núcleo completo; só se agarda se non se obtivo aínda ningún paquete na ronda actual, e se xa hai paquetes devólvese inmediatamente ao chamante.

### Envoi de paquetes

Wintun non ten segmentación nin descarga de suma de verificación; antes do envío, `wire_ready` descompón os paquetes super-GSO en segmentos normais e completa as sumas de verificación.

A continuación, resérvase unha posición no anel de envío para cada paquete, cópiase a carga e súmete:

- Cando o anel está cheo, cédase a execución varias veces para dar tempo ao fío do adaptador de esvacialo.
- Se segue cheo, guárdanse os paquetes restantes para a seguinte ronda e devólvese o número de enviados.
- Os paquetes con carga baleira considéranse consumidos directamente.

En caso de fallo, os paquetes anteriores xa sometidos mántense fóra do lote; o chamante descarta esas entradas para evitar duplicados por repetición.

### Plano de control

`WinTunCtl` endereza polo LUID da interface; o cambio de nome do adaptador non redirixe as ordes a outra interface.

Ao abrir, defínense as entradas da interface así:

- `DadTransmits = 0`, os novos enderezos non precisan agardar á detección de enderezos duplicados.
- Desactívanse os anuncios de roteamento e a configuración xestionada/con estado, para evitar que o sistema inxerte no túnel enderezos que despois eliminaría.
- `NlMtu` usa o valor configurado.

As instantáneas de enderezos e roteamentos seméanse desde o núcleo ao abrir, polo que reabrir o dispositivo segue sendo idempotente:

- Ao engadir un enderezo, se xa existe pero cun prefixo distinto, léese a entrada actual e actualízase ao novo prefixo.
- Eliminar un enderezo que non existe considérase éxito.
- Os roteamentos enderezanse por interface, prefixo de destino e seguinte salto; só se instalan e eliminan as entradas on-link de `MIB_IPPROTO_NETMGMT`.
- A eliminación de roteamentos só executa os prefixos de destino rexistrados na instantánea, evitando eliminar por error entradas creadas por outros procesos tras `open`.
- As entradas creadas automaticamente polo sistema para os enderezos da interface non se reescriben nin se eliminan.
- As entradas de encaminhamento de Windows non teñen campo de fonte preferida; `pref_src` só participa na diferenza de caché; o métrico escribe o valor solicitado nas entradas en conflicto.

## Uso

Abrir da orde de busca predeterminada:

```rust
use itun_win::{WinTunCtl, WinTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(WinTunCtl, Vec<WinTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = itun_win::open(cfg)?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue_li))
}
```

Especificar a ruta da DLL:

```rust
use std::path::Path;

use itun_trait::TunCfg;

fn open_with_dll(cfg: &TunCfg, dll: &Path) -> Result<(), Box<dyn std::error::Error>> {
  // Devolve LibLoad cando a ruta non existe ou a librería non se pode cargar.
  let (_ctl, _queue_li) = itun_win::open_with_dll(cfg, dll)?;
  Ok(())
}
```

A recepción e o envío son consistentes cos demais bancos:

```rust
use itun_pkt::{PktBatch, PktPool};
use itun_trait::TunQueue;
use itun_win::WinTunQueue;

async fn serve(queue: &mut WinTunQueue) -> itun_trait::Result<()> {
  let mut batch = PktBatch::new(PktPool::new());
  queue.recv_batch(&mut batch).await?;
  queue.send_batch(&mut batch).await?;
  Ok(())
}
```

## Permisos e implantación

Crear ou abrir un adaptador de Wintun, configurar a interface e os enderezos/roteamentos de IP Helper requiren permisos de administrador.

`wintun.dll` debe implantarse xunto co programa; se a carga falla devólvese `Error::LibLoad`, se falta un punto de entrada devólvese `Error::Symbol`. Cando faltan permisos, o estado Win32 mapease a `TunError::PermissionDenied`.

A crate non se autoeleva nin desinstal o paquete de condutor: o condutor de Wintun é un recurso compartido a nivel de máquina, xestionado polo implantador.

## Interfaces

### `itun_win::open`

Carga Wintun da orde de busca predeterminada, abre ou crea un adaptador, inicia unha sesión e devolve `(WinTunCtl, Vec<WinTunQueue>)`. Devólvese un erro se a configuración é inválida, a xeometría non cabe nun bloco do pool, a carga da librería fallou ou a chamada Win32 fallou.

### `itun_win::open_with_dll`

Igual que `open`, pero carga a DLL desde unha ruta explícita; se a ruta non está dispoñible devólvese `LibLoad`.

### `DLL_ENV`

Nome da variable de entorno que sobrepón a ruta da DLL, co valor `ITUN_WINTUN_DLL`.

### `WinTunQueue`

Implementa `TunQueue<Batch = PktBatch>`, `queue_idx` é sempre 0. A recepción copia ao paquete do pool; o envío descompón os paquetes e escríbeos no anel compartido.

### `WinTunCtl`

Implementa `TunCtl`, ofrece `name`, `if_idx`, `mtu`, `set_mtu`, engadida e eliminación de enderezos e roteamentos e lectura. O MTU non pode ser maior que o valor de apertura; eliminar un enderezo ou roteamento que xa non existe considérase éxito.

## Dependencias

- [itun_trait](https://crates.io/crates/itun_trait): filas, plano de control e tipos de enderezo.
- [itun_pkt](https://crates.io/crates/itun_pkt): pool, análise IPv6 e segmentación de `wire_ready`.
- [hio](https://atomgit.com/net3/hio): ponte de agarda de paquetes IOCP proporcionada pola característica `watch`.
- [windows-sys](https://crates.io/crates/windows-sys): carga de Wintun e chamadas a IP Helper.

## Detalle da avaliación de rendemento

${ ./bench/detail.md }
