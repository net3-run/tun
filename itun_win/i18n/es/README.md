# itun_win

Back-end de control con anillo de memoria compartida de Wintun para Windows e IP Helper.

Carga dinámica de `wintun.dll`, conecta los eventos de lectura al mecanismo de paquetes de espera de IOCP de `hio` y realiza la copia necesaria entre el anillo compartido y los paquetes del pool.

El plano de control invoca IP Helper mediante el LUID de la interfaz, configura el MTU, desactiva la detección de direcciones duplicadas y gestiona las direcciones y rutas IPv6.

## Evaluación de rendimiento

${ ./bench.md }

## Capacidades principales

### Enlazado dinámico de Wintun

`Wintun` carga la biblioteca en el primer uso y resuelve todos los puntos de entrada; el camino crítico solo invoca punteros a función.

Orden de carga predeterminado:

1. La ruta especificada por la variable de entorno `ITUN_WINTUN_DLL`.
2. `wintun.dll` en el mismo directorio que el archivo ejecutable.
3. Orden de búsqueda predeterminado del sistema.

Los dos primeros pasos se ejecutan antes para evitar que elementos maliciosos en `PATH` secuestren la DLL mediante un nombre de archivo sin ruta; si se necesita evitar por completo la búsqueda predeterminada, la implementación debe establecer la variable de entorno o colocar la DLL junto al archivo ejecutable.

Si ya existe un adaptador con el mismo nombre, se abre directamente; en caso contrario, se crea. El GUID del adaptador se deriva del nombre, de modo que su identidad permanece estable tras reiniciar.

Cada adaptador de Wintun solo tiene un par de anillos compartidos, por lo que, sin importar el valor configurado de `queue_cnt`, solo se abre una cola; el escalado multinúcleo lo realiza la capa superior mediante hash de flujo. Un adaptador solo permite una sesión; si un adaptador con el mismo nombre es abierto por otro proceso, se devuelve `AlreadyExists`.

### Recepción de paquetes

`WinTunQueue` obtiene paquetes del anillo de recepción, los analiza y filtra IPv6, los copia a paquetes del pool y luego libera inmediatamente el slot del anillo.

Cuando el anillo está vacío, el evento read-wait de la sesión se entrega al puente de paquetes de espera de IOCP de `hio`, sin ocupar un hilo de sondeo. Los eventos síncronos no informan sobre desconexión ni errores, por lo que la espera tiene un límite de 1 segundo; la siguiente recepción convertirá un adaptador desaparecido en `ERROR_HANDLE_EOF` y no se bloqueará de forma permanente.

Una sola recepción procesa como máximo 64 rondas para evitar que una tormenta de filtrado monopolice un núcleo completo; solo se espera si en la ronda actual aún no se ha obtenido ningún paquete; si ya se obtuvieron, se devuelve de inmediato al llamador.

### Envío de paquetes

Wintun no tiene fragmentación ni descarga de sumas de verificación; antes de enviar, se usa `wire_ready` para dividir los súperpaquetes GSO en segmentos normales y completar las sumas de verificación.

Luego se reserva un slot del anillo de envío para cada paquete, se copia la carga útil y se commit:

- Si el anillo está lleno, se cede la ejecución unas pocas veces para dar tiempo al hilo del adaptador a drenarlo.
- Si sigue lleno, se retienen los paquetes restantes para la siguiente ronda y se devuelve el número de paquetes enviados.
- Un paquete con carga vacía se considera consumido directamente.

En caso de fallo, los paquetes cabeceros ya commit se mantienen fuera del lote; el llamador descarta esas entradas para evitar duplicados por reintentos.

### Plano de control

`WinTunCtl` dirige por LUID de interfaz; cambiar el nombre del adaptador no redirige los comandos a otra interfaz.

Al abrir, se establece la línea de la interfaz como:

- `DadTransmits = 0`, de modo que las direcciones nuevas no esperan la detección de direcciones duplicadas.
- Se desactivan los anuncios de ruta y la configuración gestionada/estatal, para evitar que el sistema inyecte direcciones que el túnel eliminará más tarde.
- `NlMtu` utiliza el valor configurado.

Los instantáneos de direcciones y rutas se siembran desde el kernel al abrir, por lo que reabrir el dispositivo sigue siendo idempotente:

- Al añadir una dirección, si ya existe pero con un prefijo distinto, se lee la línea existente y se actualiza al nuevo prefijo.
- Eliminar una dirección inexistente se considera exitoso.
- Las rutas se dirigen por interfaz, prefijo de destino y siguiente salto; solo se instalan y eliminan líneas on-link de `MIB_IPPROTO_NETMGMT`.
- La eliminación de rutas solo aplica los prefijos de destino registrados en la instantánea, para no borrar erróneamente líneas creadas por otros procesos tras `open`.
- Las líneas creadas automáticamente por el sistema para las direcciones de la interfaz no se reescriben ni se eliminan.
- Las líneas de reenvío de Windows no tienen campo de origen preferido; `pref_src` solo participa en la comparación de caché; la métrica se escribe con el valor solicitado en líneas en conflicto.

## Uso

Abre desde el orden de búsqueda predeterminado:

```rust
use itun_win::{WinTunCtl, WinTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(WinTunCtl, Vec<WinTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = itun_win::open(cfg)?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue_li))
}
```

Especifica una ruta de DLL:

```rust
use std::path::Path;

use itun_trait::TunCfg;

fn open_with_dll(cfg: &TunCfg, dll: &Path) -> Result<(), Box<dyn std::error::Error>> {
  // Devuelve LibLoad si la ruta no existe o la biblioteca no puede cargarse.
  let (_ctl, _queue_li) = itun_win::open_with_dll(cfg, dll)?;
  Ok(())
}
```

La recepción y el envío de paquetes son consistentes con los demás back-ends:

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

## Permisos e implementación

Crear o abrir adaptadores Wintun, así como configurar direcciones/rutas de interfaz e IP Helper, requiere permisos de administrador.

`wintun.dll` debe implementarse junto al programa; el fallo de carga devuelve `Error::LibLoad` y la ausencia de un punto de entrada devuelve `Error::Symbol`. Cuando hay permisos insuficientes, el estado Win32 se mapea a `TunError::PermissionDenied`.

El crate no se autoelevará ni desinstalará el paquete de controladores: el controlador de Wintun es un recurso compartido a nivel de equipo y lo gestiona la parte que implementa.

## Interfaces

### `itun_win::open`

Carga Wintun desde el orden de búsqueda predeterminado, abre o crea el adaptador, inicia la sesión y devuelve `(WinTunCtl, Vec<WinTunQueue>)`. Devuelve un error si la configuración es inválida, la geometría no cabe en un bloque del pool, falla la carga de la biblioteca o falla una llamada Win32.

### `itun_win::open_with_dll`

Igual que `open`, pero carga la DLL desde una ruta explícita; si la ruta no está disponible, devuelve `LibLoad`.

### `DLL_ENV`

Nombre de la variable de entorno que sobrescribe la ruta de la DLL, cuyo valor es `ITUN_WINTUN_DLL`.

### `WinTunQueue`

Implementa `TunQueue<Batch = PktBatch>`, `queue_idx` siempre es 0. La recepción copia a paquetes del pool; el envío fragmenta y escribe en el anillo compartido.

### `WinTunCtl`

Implementa `TunCtl`, proporciona `name`, `if_idx`, `mtu`, `set_mtu`, adición/eliminación y lectura de direcciones y rutas. El MTU no puede ser mayor que el valor de apertura; eliminar una dirección o ruta que ya no existe se considera exitoso.

## Dependencias

- [itun_trait](https://crates.io/crates/itun_trait): colas, plano de control y tipos de dirección.
- [itun_pkt](https://crates.io/crates/itun_pkt): pool, análisis de IPv6 y segmentación de `wire_ready`.
- [hio](https://atomgit.com/net3/hio): puente de paquetes de espera de IOCP proporcionado por el feature `watch`.
- [windows-sys](https://crates.io/crates/windows-sys): carga de Wintun e invocaciones de IP Helper.

## Detalle de la evaluación de rendimiento

${ ./bench/detail.md }
