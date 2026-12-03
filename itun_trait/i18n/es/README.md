# itun_trait

Capa de contrato del plano de datos y del plano de control de una NIC virtual IPv6 pura.

El backend de plataforma, el motor de procesamiento de paquetes y la red virtual de capas superiores dependen únicamente de los tipos y rasgos definidos aquí, por lo que cada capa solo necesita implementarse una vez y no necesita saber si la capa inferior es Linux TUN, macOS `utun`, Wintun o un dispositivo simulado en memoria.

Este crate no posee dispositivos, búferes ni runtime, ni especifica cómo la red virtual direcciona a sus pares.

Todos los métodos asíncronos devuelven `impl Future` desnudo, con listas de captura `use<..>` explícitas, sin `dyn`, futures boxed ni restricciones `Send`: el runtime dedica núcleos en exclusiva a hilos, por lo que un future puede mantener préstamos `!Send` durante todo su cuerpo.

## Capacidades principales

### Paquetes y lotes de copia cero

`TunPkt` reserva un espacio escribible antes y después de la carga útil: la cabecera de encapsulación, el nonce AEAD y la etiqueta de autenticación se leen y escriben in situ; los bytes de la carga útil no se mueven.

`TunBatch` transporta paquetes en orden de llegada y reutiliza el vector subyacente; la ruta de envío llama directamente a `alloc_one` para asignar desde el pool al que pertenece el lote, sin tocar el pool en sí.

### Cola asíncrona

`TunQueue` ofrece recepción y envío por lotes. La recepción añade al lote proporcionado por el llamador y devuelve el número de elementos nuevos de esta vez; `Ok(0)` indica que no hay paquetes actualmente. Cancelar el future de recepción debe dejar el lote tal cual, porque el runtime lo pone en carrera con la señal de parada.

El envío devuelve el número de entradas iniciales que el dispositivo consumió realmente; las entradas restantes quedan para la siguiente ronda. El backend puede fusionar paquetes del mismo flujo, por lo que ese número puede ser menor que el de paquetes proporcionados. Un envío fallido puede haber consumido parcialmente, y el llamador solo puede descartar el lote completo, sin reintentar, para evitar duplicar el envío.

### Plano de control

`TunCtl` es un handle síncrono en el núcleo del dispositivo; `CtlSink` es un puerto de envío asíncrono que puede poseer cualquier núcleo; `CtlCmd` es el conjunto de instrucciones compartido por ambos: añadir y eliminar direcciones, añadir y eliminar rutas, sincronización de tablas completas y ajuste de la MTU.

- Para una dirección solo se conserva una forma de prefijo; la eliminación surte efecto por la identidad de la dirección y, si la entrada ya no existe, se considera un éxito.
- Para un prefijo de destino gestionado solo se conserva una ruta; la eliminación surte efecto por identidad y, si ya no existe, también se considera un éxito.
- Las filas creadas por el propio sistema no se eliminan por eliminaciones derivadas de la instantánea; las operaciones normales de alta y baja tampoco reescriben las filas del sistema.
- `sync_addr_li` y `sync_route_li` son la conciliación de toda la máquina: comparan por dirección o por prefijo de destino y solo envían las diferencias. Si la misma dirección aparece repetida, gana la última grafía; cambiar de prefijo es una eliminación más una adición.
- En la comparación de rutas, ambos lados pasan por `norm_route`. La implementación por defecto enmascara el prefijo de destino a la dirección de red y convierte una fuente preferida no especificada en `None`; Linux además convierte el metric `0` en la prioridad predeterminada del núcleo `1024`, así que `metric: 0` en Linux significa prioridad predeterminada, no comodín. La implementación debe ser idempotente y hacer que `add_route`, `del_route` y `route_li` usen la misma forma.

### Instantánea del plano de control

`CtlCache` guarda las direcciones y rutas instaladas de un dispositivo, de modo que `TunCtl::addr_li` y `TunCtl::route_li` no tienen que leer el núcleo cada vez.

Solo mantiene la instantánea y las reglas de identidad; las llamadas al sistema, la idempotencia de errno y las formas normalizadas de cada plataforma quedan en el backend:

- Para una dirección solo se conserva una forma de prefijo; la eliminación surte efecto por la identidad de la dirección y borra todas las formas de prefijo de esa dirección.
- Por defecto, para un prefijo de destino solo se conserva una ruta; las rutas gestionadas de Linux se distinguen por prefijo de destino más metric, mientras que macOS, Windows y el dispositivo simulado deduplican por prefijo de destino.
- Al sobrescribir con la tabla completa del núcleo solo se eliminan los duplicados exactos, por lo que las rutas del núcleo con el mismo destino y varios metric siguen siendo visibles hasta que el backend elimina las filas antiguas.
- Cuando se elimina una dirección, las rutas que la fijaban solo vacían la fuente preferida; la fila en sí se conserva.

### Ciclo de vida de la red virtual

`Vnet` define cuatro fases: montaje, recepción de paquetes, sondeo de envío de paquetes y desmontaje. El handle de control se pasa por llamada en lugar de guardarse en la red, por lo que la red no puede poseer handles que sobrevivan a la vida del dispositivo.

La reserva de cabecera, la reserva de cola y la MTU declaradas por `VnetSpec` solo pueden ser menores o iguales que los valores configurados en `TunCfg`. La geometría del búfer de recepción la decide el dispositivo; `run_pinned` rechaza declaraciones más amplias antes de abrir el dispositivo, y `serve_local` no tiene un `TunCfg` con el que comparar, así que la responsabilidad recae en el llamador.

### Descripción de paquetes y tipos de dirección

`PktMeta` no supera los 16 bytes fijos y transporta el hash de flujo, el `NetId`, el tamaño de segmento GSO y la posición y el estado del checksum. Los paquetes GSO tienen tres estados: sin offload y checksum completo, sin offload pero checksum pendiente, y con segmentación por offload; con offload, la ranura del checksum se deduce del tipo de offload y `needs_csum` deja de ser autoritativo.

`Ipv6Cidr` conserva los bits de host del momento de construcción, porque las declaraciones de dirección deben enviarse al núcleo tal cual; solo `network` y `Ipv6Route::masked` toman la red enmascarada como identidad. `is_claimable` solo comprueba la dirección y rechaza direcciones link-local, multicast, loopback y no especificadas; la longitud del prefijo la decide el llamador, y el backend devuelve uniformemente `NotSupported` para esas declaraciones.

El `pref_src` de `Ipv6Route` surte efecto en Linux y macOS; la fila de reenvío de Windows no tiene ese campo y solo participa en las diferencias de caché; el `metric` surte efecto en Linux y Windows; el mensaje de ruta de macOS no tiene ese campo y, del mismo modo, solo participa en las diferencias de caché.

Los valores predeterminados de `TunCfg` ya permiten abrir directamente una NIC IPv6 de una sola cola: MTU 1500, reserva de cabecera de 128 bytes, reserva de cola de 32 bytes, filtrado del ruido link-local y multicast, y `vnet_hdr` habilitado. El nombre se limita a letras, dígitos, `_`, `-` y `.` de hasta 15 bytes, y no puede terminar en punto ni en espacio.

## Implementación mínima

Implementa una red que solo vacía el lote de recepción y declara una dirección al montarse:

```rust
use itun_trait::{CtlSink, Result, TunBatch, Vnet};

struct Drop;

impl<B: TunBatch, C: CtlSink> Vnet<B, C> for Drop {
  async fn on_attach(&mut self, ctl: &C) -> Result<()> {
    // Escribe la dirección IPv6 virtual al montar; un fallo termina esta ejecución.
    ctl.add_addr("2001:db8::1/64".parse()?).await
  }

  async fn on_tun_rx(&mut self, batch: &mut B, _ctl: &C) -> Result<()> {
    // El lote se reutiliza; si la red quiere conservar paquetes, debe copiarlos por su cuenta.
    batch.clear();
    Ok(())
  }

  async fn poll_tun_tx(&mut self, _batch: &mut B, _ctl: &C) -> Result<usize> {
    // Devuelve 0 cuando no hay paquetes pendientes de envío; la ruta de envío espera al siguiente evento del dispositivo para volver a sondear.
    Ok(0)
  }
}
```

## Interfaz

### `Vnet`

Punto de entrada único del ciclo de vida de la red. `on_attach` y `on_detach` tienen éxito por defecto; `on_tun_rx` y `poll_tun_tx` deben implementarse. El runtime sondea simultáneamente la recepción y `poll_tun_tx`; si la recepción termina primero, se descarta el future de envío, por lo que la red puede colocar paquetes en el lote de antemano, pero cada paquete ya colocado en el lote debe poder enviarse por separado.

### `VnetSpec`

Declara la reserva de cabecera, la reserva de cola y la longitud máxima de paquete que necesita la red. Los valores predeterminados coinciden con `TunCfg`.

### `TunQueue`

Cola del dispositivo. `recv_batch` solo permite cancelarse durante la fase de espera de paquetes; `send_batch` no garantiza ser seguro ante cancelación y solo se descarta al desmontar el dispositivo.

### `TunCtl`

Handle de control síncrono. `apply_cmd` despacha `CtlCmd` a métodos concretos; `sync_addr_li` y `sync_route_li` ofrecen conciliación de diferencias mínimas; `norm_route` define la forma en que el dispositivo guarda las rutas.

### `CtlSink`

Puerto de envío de control asíncrono. `submit` envía una instrucción y completa cuando el dispositivo la ha aplicado; los demás métodos son envoltorios rápidos de las operaciones homónimas de `TunCtl`. La sincronización de tabla completa también concilia todo el dispositivo; cuando varias redes comparten un dispositivo, deben añadirse y eliminarse entrada por entrada.

### `CtlCache`

Instantánea de direcciones y rutas compartida por los backends. `addr_li` / `route_li` devuelven una lista de solo lectura ordenada y sin duplicados; `replace_addr_li` / `replace_route_li` sobrescriben con la tabla completa del núcleo; `record_addr` / `forget_addr` mantienen una forma de prefijo por identidad de dirección, `addr` toma la primera forma de esa dirección y `contains_addr` determina si existe la forma exacta; `record_route` / `forget_route` mantienen una ruta por prefijo de destino, `record_route_at` / `forget_route_at` permiten a Linux mantener por prefijo de destino más metric; `route_other_metric` busca filas antiguas del mismo destino con otro metric; `clear_pref_src` vacía la fuente preferida de las rutas que fijaban una dirección tras eliminarla. Las llamadas al sistema y el tratamiento de errno no forman parte de este tipo.

### `CtlCmd`

Enumeración de instrucciones de control: `SetMtu`, `AddAddr`, `DelAddr`, `SyncAddrList`, `AddRoute`, `DelRoute`, `SyncRouteList`.

### `TunPkt`

Interfaz de edición in situ de cabecera y cola de un paquete individual. Cada operación tiene éxito o deja el paquete sin cambios: si la reserva es insuficiente, devuelve `false` o `None` y no trunca la carga útil.

### `TunBatch`

Contenedor de lote ordenado: `push`, `pop`, `slice`, `slice_mut`, `drop_front`, `clear`, `alloc_one`. `drop_front` se usa para eliminar los paquetes iniciales ya recibidos por el dispositivo.

### `TunCfg`

Configuración del dispositivo. `validate` comprueba antes de abrir la MTU mínima, que el número de colas no sea cero y la validez del nombre de interfaz; la plataforma aún puede rechazar valores aceptados por este tipo, y el backend concreto lo informa.

### `Ipv6Cidr`

Dirección más longitud de prefijo. Admite `FromStr`: una dirección desnuda se analiza como `/128` y `addr/prefix` se analiza como el prefijo correspondiente; un prefijo mayor que 128 devuelve `InvalidCidr`. `is_claimable` determina si la dirección se puede declarar.

### `Ipv6Route`

Prefijo de destino, fuente preferida y metric. `masked` enmascara el destino a la dirección de red y convierte una fuente preferida no especificada en `None`.

### `NetId`

Identificador de red virtual que acompaña al paquete en `PktMeta`, para que el clasificador de flujos distinga redes sin volver a analizar la carga útil.

### `TunError`

Error unificado del contrato. El backend asigna los fallos del sistema operativo a variantes semánticas como `PermissionDenied`, `AlreadyExists`, `NotFound`, `NotSupported` y `Closed`; los errores que no se pueden clasificar se conservan como `Io`.
