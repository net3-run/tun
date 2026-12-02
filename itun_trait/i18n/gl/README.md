# itun_trait

Camada de contrato do plano de datos e do plano de control para tarxetas virtuais puramente IPv6.

Os backend de plataforma, o motor de procesamento de paquetes e a rede virtual de capa superior dependen unicamente dos tipos e traits definidos aquí, polo que cada capa só precisa implementalos unha vez, sen precisar saber se a capa inferior é Linux TUN, macOS `utun`, Wintun ou un dispositivo simulado en memoria.

Este crate non posúe dispositivos, búferes nin tempo de execución, nin prescribe como a rede virtual busca a contraparte.

Todos os métodos asíncronos devolven `impl Future` sen caixa, cunha lista de captura `use<..>` explícita, sen `dyn`, future en caixa nin restrición de `Send`: o tempo de execución ten un núcleo exclusivo por fío, e o future pode manter nun bloque enteiro un préstamo `!Send`.

## Capacidades nucleares

### Paquetes e lotes con copia nula

`TunPkt` reserva un espazo escribíbel antes e despois da carga: os cabeceros de encapsulamento, o nonce AEAD e a etiqueta de autenticación lense e escríbense no propio sitio, sen mover os bytes da carga.

`TunBatch` transporta os paquetes en orde de chegada e reutiliza o vector subxacente; a ruta de envío chama directamente a `alloc_one` para asignar desde a pila á que pertence o lote, sen tocar a pila en si.

### Cola asíncrona

`TunQueue` ofrece envío e recepción por lotes. A recepción anexa ao lote que introduce o chamador e devolve a cantidade de novidades desta chamada; `Ok(0)` indica que non hai paquetes no momento; cancelar o future de recepción debe deixar o lote intacto, porque o tempo de execución compárteo co sinal de parada.

O envío devolve o número de entradas iniciais que o dispositivo realmente consumiu; as restantes guárdanse para a seguinte rolda. O backend pode fusionar paquetes do mesmo fluxo, polo que esa cantidade pode ser menor que o número de paquetes introducidos. Un fallo no envío pode ter xa consumido parcialmente, polo que o chamador só pode descartar o lote completo, sen retries, para evitar duplicacións na posta en liña.

### Plano de control

`TunCtl` é un mango síncrono no núcleo do dispositivo, `CtlSink` é unha porta de envío asíncrono que calquera núcleo pode deter, e `CtlCmd` é o conxunto de comandos compartido entre ambos: engadir/eliminar enderezos, engadir/eliminar rutas, sincronización da táboa completa e axuste do MTU.

- Un enderezo só mantén un prefixo; a eliminación actúa sobre a identidade do enderezo, e se a entrada xa non existe, considérase exitosa.
- Un prefixo de destino xestionado só mantén unha ruta; a eliminación actúa sobre a identidade, e se xa non existe, tamén se considera exitosa.
- As liñas creadas polo sistema non se eliminan mediante a derivación do instante; as operacións normais de engadir/eliminar tamén non modifican as liñas do sistema.
- `sync_addr_li` e `sync_route_li` son conciliacións da máquina completa: compáranse por enderezo ou prefixo de destino e só se emiten as diferenzas. Cando un mesmo enderezo aparece repetido, gaña a última forma de escritura; cambiar o prefixo equivale a unha eliminación máis unha adición.
- Ambos os lados da comparación de rutas pasan por `norm_route`. A implementación predeterminada enmascara o prefixo de destino ata o enderezo de rede e redúce unha fonte preferida non especificada a `None`; Linux amais reduce a métrica `0` á prioridade predeterminada do núcleo `1024`, polo que en Linux `metric: 0` significa prioridade predeterminada, non comodín. A implementación debe ser idempotente, e facer que `add_route`, `del_route` e `route_li` usen a mesma forma.

### Instante do plano de control

`CtlCache` garda os enderezos e rutas instalados dun dispositivo, de modo que `TunCtl::addr_li` e `TunCtl::route_li` non teñan que ler o núcleo cada vez.

Só mantén o instante e as regras de identidade; as chamadas de sistema, a idempotencia de errno e as formas normalizadas de cada plataforma quedan no backend:

- Un enderezo só mantén un prefixo; a eliminación actúa sobre a identidade do enderezo, limpando todas as formas de prefixo dese enderezo.
- Por defecto, un prefixo de destino só mantén unha ruta; as rutas xestionadas en Linux distínguese por prefixo de destino máis métrica, mentres que en macOS, Windows e dispositivos simulados dedúcase por prefixo de destino.
- Ao sobrescribir coa táboa completa do núcleo só se eliminan os duplicados exactos, polo que en Linux as rutas co mesmo destino pero varias métricas seguen visibles ata que o backend elimine as liñas antigas.
- Despois de eliminar un enderezo, as rutas ancladas a el só limpian a fonte preferida; a propia liña consérvese.

### Ciclo de vida da rede virtual

`Vnet` define catro fases: montaxe, recepción de paquetes, sondeamento de envío e desmontaxe. O mango de control pásase por chamada, sen gardarse na rede, polo que a rede non pode deter un mango que exceda a vida do dispositivo.

A reserva de cabeceira, a reserva de rastro e o MTU declarados en `VnetSpec` só poden ser iguais ou menores que os valores de configuración de `TunCfg`. A xeometría do búfer de recepción determínana o dispositivo; `run_pinned` refusa declaracións máis amplias antes de abrir o dispositivo, mentres que `serve_local` non ten `TunCfg` co que comparar, polo que é responsabilidade do chamador.

### Descrición de paquetes e tipos de enderezo

`PktMeta` ten un tamaño fixo non superior a 16 bytes, e transporta o hash de fluxo, `NetId`, o tamaño de segmento GSO, a posición e o estado da suma de verificación. Os paquetes GSO teñen tres estados: sen offload e suma de verificación completa, sen offload pero suma de verificación pendente, e con offload de segmentación; cando hai offload, o slot da suma de verificación inférese do tipo de offload, e `needs_csum` xa non é autoritario.

`Ipv6Cidr` conserva os bits de host da construción, porque a declaración do enderezo debe chegar ao tal cal ao núcleo; só `network` e `Ipv6Route::masked` usan a rede enmascarada como identidade. `is_claimable` só inspecciona o enderezo, rexeitando enderezos de liña local, multicast, bucle de retorno e non especificado; a lonxitude do prefixo xúdica a cargo do chamador, e o backend devolve uniformemente `NotSupported` para estas declaracións.

O `pref_src` de `Ipv6Route` ten efecto en Linux e macOS; as liñas de reenvío de Windows non teñen ese campo, só participan na diferenza da caché; `metric` ten efecto en Linux e Windows, as mensaxes de ruta de macOS non teñen ese campo, tamén só participan na diferenza da caché.

Os valores predeterminados de `TunCfg` xa permiten abrir directamente unha tarxeta IPv6 de cola única: MTU 1500, reserva de cabeceira de 128 bytes, reserva de rastro de 32 bytes, filtrado de ruído de liña local e multicast, activación de `vnet_hdr`. O nome límitase a letras, díxitos, `_`, `-` e `.` de ata 15 bytes, e non pode rematar en punto nin espazo.

## Implementación mínima

Implementa unha rede que só limpe o lote de recepción e declare un enderezo ao montar:

```rust
use itun_trait::{CtlSink, Result, TunBatch, Vnet};

struct Drop;

impl<B: TunBatch, C: CtlSink> Vnet<B, C> for Drop {
  async fn on_attach(&mut self, ctl: &C) -> Result<()> {
    // Escribe o enderezo IPv6 virtual ao montar; o fallo remata esta execución.
    ctl.add_addr("2001:db8::1/64".parse()?).await
  }

  async fn on_tun_rx(&mut self, batch: &mut B, _ctl: &C) -> Result<()> {
    // O lote reutilízase; se a rede quere conservar paquetes, debe copiilos ela mesma fóra.
    batch.clear();
    Ok(())
  }

  async fn poll_tun_tx(&mut self, _batch: &mut B, _ctl: &C) -> Result<usize> {
    // Sen paquetes pendentes de envío devolve 0; a ruta de envío agarda o seguinte evento do dispositivo para sondear de novo.
    Ok(0)
  }
}
```

## Interface

### `Vnet`

A única entrada ao ciclo de vida da rede. `on_attach` e `on_detach` teñen éxito por defecto; `on_tun_rx` e `poll_tun_tx` deben implementarse. O tempo de execución sondea en paralelo a recepción e `poll_tun_tx`; cando a recepción remata primeiro, descarta o future de envío, polo que a rede pode meter paquetes no lote por adiante, pero cada paquete xa no lote debe poder enviarse por separado.

### `VnetSpec`

Declara a reserva de cabeceira, a reserva de rastro e a lonxitude máxima de paquete requiridos pola rede. Os valores predeterminados coinciden co `TunCfg`.

### `TunQueue`

Cola do dispositivo. `recv_batch` só se pode cancelar na fase de espera de paquetes; `send_batch` non garante a seguridade do cancelamento, só se descarta ao desmontar o dispositivo.

### `TunCtl`

Mango de control síncrono. `apply_cmd` despacha `CtlCmd` a métodos concretos; `sync_addr_li` e `sync_route_li` ofrecen conciliación mínima de diferenzas; `norm_route` define a forma na que o dispositivo garda as rutas.

### `CtlSink`

Porta de envío de control asíncrona. `submit` envía un comando e complete unha vez que o dispositivo o aplica; os demais métodos son envoltorios rápidos das operacións co mesmo nome en `TunCtl`. A sincronización da táboa completa tamén é unha conciliación de todo o dispositivo; cando varias redes comparten un dispositivo, as operacións deben facerse unha a unha.

### `CtlCache`

Instante de enderezos e rutas compartido polos backends. `addr_li` / `route_li` devolven listas de só lectura ordenadas e sen duplicados; `replace_addr_li` / `replace_route_li` sobrescriben coa táboa completa do núcleo; `record_addr` / `forget_addr` manteñen un prefixo por identidade de enderezo, `addr` toma a primeira forma dese enderezo, `contains_addr` comprueba se existe a forma exacta; `record_route` / `forget_route` manteñen unha ruta por prefixo de destino, `record_route_at` / `forget_route_at` para que Linux manteña por prefixo de destino máis métrica; `route_other_metric` busca liñas antigas do mesmo destino cunha métrica diferente; `clear_pref_src` limpa a fonte preferida das rutas ancladas despois de eliminar un enderezo. As chamadas de sistema e o tratamento de errno non forman parte deste tipo.

### `CtlCmd`

Enumeración de comandos de control: `SetMtu`, `AddAddr`, `DelAddr`, `SyncAddrList`, `AddRoute`, `DelRoute`, `SyncRouteList`.

### `TunPkt`

Interface de edición in situ de cabeceira e rastro dun paquete. Cada operación ou ten éxito ou deixa o paquete intacto: cando a reserva non chega devólvese `false` ou `None`, sen truncar a carga.

### `TunBatch`

Contedor de lotes ordenados: `push`, `pop`, `slice`, `slice_mut`, `drop_front`, `clear`, `alloc_one`. `drop_front` emprégase para retirar os paquetes iniciais xa recibidos polo dispositivo.

### `TunCfg`

Configuración do dispositivo. `validate` comprueba antes de abrir o MTU mínimo, o número de colas non nulo e a validez do nome da interface; a plataforma aínda pode rexeitar valores que este tipo acepta, e o backend concreto é o que o reporta.

### `Ipv6Cidr`

Enderezo máis lonxitude de prefixo. Soporta `FromStr`: un enderezo sen prefixo interprétase como `/128`, `addr/prefix` interprétase como o prefixo correspondente; un prefixo superior a 128 devolve `InvalidCidr`. `is_claimable` determina se o enderezo é declarable.

### `Ipv6Route`

Prefixo de destino, fonte preferida e métrica. `masked` enmascara o destino ata o enderezo de rede e reduce unha fonte preferida non especificada a `None`.

### `NetId`

Identificador de rede virtual, que viaxa no paquete dentro de `PktMeta` para que o separador poida distinguir redes sen reinterpreter a carga.

### `TunError`

Erro unificado do contrato. O backend mapea os fallos do sistema operativo a variantes semánticas como `PermissionDenied`, `AlreadyExists`, `NotFound`, `NotSupported`, `Closed`; os erros que non se poden clasificar consérvasen como `Io`.
