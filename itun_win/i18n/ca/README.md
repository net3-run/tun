# itun_win

Backend de control d'IP Helper i d'anells de memòria compartida de Wintun per a Windows.

Carrega `wintun.dll` dinàmicament, connecta l'esdeveniment de lectura al mecanisme de paquets d'espera IOCP de `hio` i fa una còpia necessària entre l'anell compartit i els paquets del pool.

El pla de control crida IP Helper per LUID d'interfície, configura la MTU, desactiva la detecció d'adreces duplicades i gestiona adreces IPv6 i rutes.

## Avaluació del rendiment

${ ./bench.md }

## Capacitats principals

### Enllaç dinàmic amb Wintun

`Wintun` carrega la biblioteca i resol tots els punts d'entrada en el primer ús; la ruta calenta només crida punters a funció.

Ordre de càrrega per defecte:

1. La ruta especificada per la variable d'entorn `ITUN_WINTUN_DLL`.
2. El `wintun.dll` del mateix directori que l'executable.
3. L'ordre de cerca predeterminat del sistema.

Els dos primers passos s'executen primer per evitar que una entrada maliciosa del `PATH` segresti la DLL mitjançant un nom de fitxer sense ruta; si cal evitar del tot la cerca predeterminada, el desplegament ha de definir la variable d'entorn o col·locar la DLL al costat de l'executable.

Si ja existeix un adaptador amb el mateix nom, s'obre directament; si no, es crea. El GUID de l'adaptador es deriva del nom, de manera que la identitat es manté estable després de reiniciar.

Wintun només té un parell d'anells compartits per adaptador, així que, independentment de com es configuri `queue_cnt`, només s'obre una cua; els nuclis múltiples es distribueixen des de la capa superior segons el hash de fluxos. Un adaptador només admet una sessió; si un altre procés obre un adaptador amb el mateix nom, es retorna `AlreadyExists`.

### Recepció de paquets

`WinTunQueue` agafa paquets de l'anell de recepció, els analitza i filtra l'IPv6, els copia a paquets del pool i tot seguit allibera la ranura de l'anell.

Quan l'anell és buit, es lliura l'esdeveniment read-wait de la sessió al pont de paquets d'espera IOCP de `hio`, sense ocupar el fil d'enquesta. Els esdeveniments sincronitzats no informen de desconnexions ni errors, per tant l'espera té un límit d'1 segon; la recepció següent converteix un adaptador desaparegut en `ERROR_HANDLE_EOF` i no es queda penjada per sempre.

Una sola recepció processa com a màxim 64 rondes per evitar que una tempesta de filtratge ocupi un nucli sencer; només s'espera si en aquesta ronda encara no s'ha obtingut cap paquet, i si ja se n'ha obtingut un es retorna immediatament a qui l'ha cridat.

### Enviament de paquets

Wintun no té descàrrega de segmentació ni de sumes de verificació; abans d'enviar, primer s'utilitza `wire_ready` per dividir el superpaquet GSO en segments normals i completar les sumes de verificació.

A continuació, per a cada paquet, es reserva una ranura de l'anell d'enviament, es copia la càrrega útil i es confirma:

- Si l'anell és ple, primer se cedeix el control unes quantes vegades per donar temps al fil de l'adaptador a buidar-se.
- Si encara és ple, es conserven els paquets restants per a la ronda següent i es retorna la quantitat enviada.
- Els paquets de càrrega útil buida es consideren directament consumits.

En cas de fallada, els paquets previs ja confirmats es queden fora del lot; el cridador descarta aquestes entrades per evitar duplicats en reintentar.

### Pla de control

`WinTunCtl` adreça per LUID d'interfície; canviar el nom de l'adaptador no redirigeix les ordres a una altra interfície.

En obrir-lo, es defineix la fila de la interfície com a:

- `DadTransmits = 0`, de manera que les adreces noves no han d'esperar la detecció d'adreces duplicades.
- Es desactiven els anuncis de rutes i la configuració administrada/amb estat, per evitar que el sistema injecti adreces que després el túnel eliminarà.
- `NlMtu` utilitza el valor configurat.

La instantània d'adreces i rutes s'omple inicialment des del nucli en obrir, de manera que tornar a obrir el dispositiu continua sent idempotent:

- En afegir una adreça, si ja existeix però amb un prefix diferent, es llegeix la fila existent per actualitzar-la al prefix nou.
- Es considera un èxit eliminar una adreça que no existeix.
- Les rutes s'adrecen per interfície, prefix de destinació i salt següent; només s'instal·len i se suprimeixen les files on-link de `MIB_IPPROTO_NETMGMT`.
- En eliminar rutes només s'envien els prefixos de destinació registrats a la instantània, per evitar suprimir per error files creades per altres processos després de `open`.
- Les files que el sistema crea automàticament per a les adreces d'interfície no es reescriuen ni se suprimeixen.
- Les files de reenviament de Windows no tenen camp de font preferida; `pref_src` només participa en les diferències de la memòria cau; la mètrica, en files en conflicte, es torna a escriure amb el valor sol·licitat.

## Ús

Obre amb l'ordre de cerca predeterminat:

```rust
use itun_win::{WinTunCtl, WinTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(WinTunCtl, Vec<WinTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = itun_win::open(cfg)?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue_li))
}
```

Especifica la ruta de la DLL:

```rust
use std::path::Path;

use itun_trait::TunCfg;

fn open_with_dll(cfg: &TunCfg, dll: &Path) -> Result<(), Box<dyn std::error::Error>> {
  // Retorna LibLoad si la ruta no existeix o la biblioteca no es pot carregar.
  let (_ctl, _queue_li) = itun_win::open_with_dll(cfg, dll)?;
  Ok(())
}
```

La recepció i l'enviament de paquets són iguals que en altres backends:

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

## Permisos i desplegament

Crear o obrir un adaptador Wintun, configurar la interfície i les adreces/rutes d'IP Helper requereix permisos d'administrador.

`wintun.dll` s'ha de desplegar amb el programa; si la càrrega falla, es retorna `Error::LibLoad`, i si falta un punt d'entrada, `Error::Symbol`. Quan els permisos són insuficients, l'estat de Win32 es tradueix a `TunError::PermissionDenied`.

El crate no eleva permisos per si mateix ni desinstal·la el paquet de controlador: el controlador Wintun és un recurs compartit a nivell de màquina i el gestiona qui desplega.

## Interfície

### `itun_win::open`

Carrega Wintun amb l'ordre de cerca predeterminat, obre o crea un adaptador, inicia la sessió i retorna `(WinTunCtl, Vec<WinTunQueue>)`. Retorna un error si la configuració no és vàlida, si la geometria no encaixa dins del bloc del pool, si falla la càrrega de la biblioteca o si falla una crida de Win32.

### `itun_win::open_with_dll`

Igual que `open`, però carrega la DLL des d'una ruta explícita; si la ruta no és utilitzable, retorna `LibLoad`.

### `DLL_ENV`

El nom de la variable d'entorn que sobreescriu la ruta de la DLL; el valor és `ITUN_WINTUN_DLL`.

### `WinTunQueue`

Implementa `TunQueue<Batch = PktBatch>`; `queue_idx` sempre és 0. Els paquets rebuts es copien a paquets del pool i, en enviar, els paquets es divideixen i s'escriuen a l'anell compartit.

### `WinTunCtl`

Implementa `TunCtl` i ofereix `name`, `if_idx`, `mtu`, `set_mtu`, alta i baixa d'adreces i rutes, i relectura. La MTU no pot superar el valor d'obertura; eliminar una adreça o una ruta que ja no existeix es considera un èxit.

## Dependències

- [itun_trait](https://crates.io/crates/itun_trait): tipus de cua, pla de control i adreces.
- [itun_pkt](https://crates.io/crates/itun_pkt): pool, anàlisi d'IPv6 i segmentació amb `wire_ready`.
- [hio](https://atomgit.com/net3/hio): pont de paquets d'espera IOCP que ofereix la característica `watch`.
- [windows-sys](https://crates.io/crates/windows-sys): càrrega de Wintun i crides a IP Helper.

## Detalls de l'avaluació del rendiment

${ ./bench/detail.md }
