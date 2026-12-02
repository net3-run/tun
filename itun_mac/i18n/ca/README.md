# itun_mac

Backend de control natiu BSD per a l'enviament i la rebuda massiva de vectors a `utun` de macOS.

Amb una sola cridada al sistema de `recvmsg_x` / `sendmsg_x` de XNU es transporten fins a 64 paquets de dades, i amb dos segments d'`iovec` es separen la capçalera de família de protocol de 4 bytes de la càrrega IPv6; el camí de rebuda no desplaça ni esborra la càrrega.

El pla de control utilitza directament `ioctl` de BSD i els missatges de enrutament de `PF_ROUTE`, sense iniciar els processos `ifconfig` o `route`.

## Avaluació de rendiment

${ ./bench.md }

## Capacitats essencials

### Enviament i rebuda massiva

Un únic socket de control de `utun` és una sola cua, independentment del nombre de cues configurades; quan cal multi-nucli, la capa superior aplica un fan-out per hash de flux sobre la cua única.

`MacTunQueue`, en obrir-se, detecta els símbols privats `recvmsg_x` i `sendmsg_x`:

- Quan els símbols estan disponibles, una sola cridada mou fins a 64 paquets.
- Quan la caixa de sorra amaga els símbols, es retorna automàticament a una cridada de `recvmsg` / `sendmsg` per paquet.

Les escletxes de rebuda preassignen paquets del pool; el segon `iovec` apunta directament a la càrrega del paquet i el primer a una àrea de treball de 4 bytes per a la família de protocol. Un cop el nucli ha acabat d'escriure, només es compromet la longitud real, sense copiar ni esborrar.

En l'enviament, cada escletxa restaura el marcador de família IPv6 i s'envia amb dos segments d'`iovec`; una ronda de rebuda sobreescrig aquests espais de treball, de manera que cada enviament s'escriu de nou.

Les cues buides es suspenden mitjançant l'espera de disponibilitat del kqueue de `hio`; les cues que acaben de rebre paquets fan primer algunes proves immediates abans de suspendre's. Sense l'entorn d'execució de `hio` es retorna `NotSupported`.

La longitud de marc que poden allotjar les escletxes de rebuda la determina la mida del bloc del pool menys les reserves de capçalera i de cua, de manera que `mtu_bound` pot ser inferior a la mida del bloc; els marcs que superin el límit no es rebran.

### Pla de control

`MacTunCtl` gestiona l'activació i desactivació de la interfície, l'MTU, les adreces IPv6 i les rutes:

- Els flags de la interfície i l'MTU es gestionen mitjançant `SIOCGIFFLAGS` / `SIOCSIFMTU`.
- Les adreces es gestionen mitjançant `SIOCAIFADDR_IN6` / `SIOCDIFADDR_IN6`, afegint-les amb `IN6_IFF_NODAD`.
- Les rutes es gestionen mitjançant `RTM_ADD` / `RTM_DELETE` sobre el socket de `PF_ROUTE`.

En canviar el prefix d'una adreça, primer s'elimina la forma antiga i després s'afegeix la nova, ja que Darwin accepta un alias secundari però conserva la màscara anterior. L'eliminació d'una adreça no reescriu la línia de ruta del nucli, només esborra de la instantània l'origen preferit que hi estava ancorat: el nucli conserva la línia i deixa que el sistema triï una adreça d'origen diferent, i reescriure-la podria fins i tot eliminar la ruta.

En canviar el prefix d'una adreça, la ruta que hi estava ancorada s'agarra primer i es reinstal·la un cop l'adreça s'ha tornat a carregar:

- Si la supressió falla: la instantània passa a la forma sense origen.
- Si la supressió reeixeix però la reafegida amb origen falla: s'intenta reafegir una ruta sense origen per evitar un forat negre al destí; només si aquest retrocés també falla s'elimina la entrada de la instantània.

La instantània de rutes conserva només una entrada per cada prefix de destí, perquè el socket de rutes coincideix per destí més màscara. Trobar `EEXIST` en afegir indica que ja existeix una ruta amb aquest prefix, però no es garanteix que hagi sigut instal·lada per aquest maneig, per tant no es registra a la instantània; en suprimir, només es baixa el destí registrat a la instantània per evitar suprimir per error les pròpies rutes de l'amfitrió.

## Ús

`utun` rep el nom de la unitat assignat pel nucli, de manera que primer s'obre la cua per obtenir el nom i després es lliuren el nom, l'MTU i el límit màxim que la cua pot suportar al pla de control:

```rust
use itun_mac::{MacTunCtl, MacTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(MacTunCtl, MacTunQueue), Box<dyn std::error::Error>> {
  let queue = MacTunQueue::open(cfg)?;
  // El pla de control primer aplica l'MTU i puja la interfície.
  let mut ctl = MacTunCtl::open(queue.name(), cfg.mtu, queue.mtu_bound())?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue))
}
```

L'enviament i la rebuda de paquets són coherents amb els altres backends:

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

Crear el socket de control de `utun`, modificar els flags de la interfície i l'MTU, i afegir o suprimir adreces i rutes requereix permisos d'arrel.

Quan falten permisos, l'error es mapeja a `TunError::PermissionDenied`. El crate no s'eleva per si mateix; cal executar-lo com a servei de sistema o elevar permisos, i en aquest cas es pot combinar amb el tret `hot` d'`itun` utilitzant [elev](https://crates.io/crates/elev).

## Interfície

### `MacTunQueue::open`

Obre una cua de `utun` segons `TunCfg`. Un nom buit o `utun` deixa que el nucli assigni la unitat, mentre que `utun<N>` demana una unitat concreta. Es retorna un error quan la configuració no és vàlida, la geometria de rebuda no cau en un bloc del pool o la configuració del socket falla; un error en l'ajust dels bufeixos no afecta l'obertura.

### `MacTunQueue::name`

Torna el nom de la interfície assignat pel nucli.

### `MacTunQueue::mtu_bound`

Torna l'MTU màxim que es pot rebre amb el bloc actual del pool i les reserves. El pla de control l'utilitza per rebutjar un MTU que es trunci en rebre.

### `MacTunCtl::open`

Obre el pla de control, aplica l'MTU i puja la interfície. A `max_mtu` normalment es passa `queue.mtu_bound()`; un MTU inferior al mínim d'IPv6 retorna `InvalidMtu` i un superior al límit retorna `NoSpace`.

### Implementació de `TunCtl` de `MacTunCtl`

Proporciona `name`, `if_idx`, `mtu`, `set_mtu`, l'addició i supressió d'adreces i rutes, i la relectura. La supressió d'adreces i rutes és idempotent; les rutes coincideixen per destí.

## Dependències

- [itun_trait](https://crates.io/crates/itun_trait): cues, pla de control i tipus d'adreces.
- [itun_pkt](https://crates.io/crates/itun_pkt): pool, anàlisi IPv6, suma de control i segmentació.
- [hio](https://atomgit.com/net3/hio): espera de disponibilitat del kqueue proporcionada pel tret `watch`.
- [libc](https://crates.io/crates/libc): socket de control de Darwin, ioctl i missatges de enrutament.

## Detall de l'avaluació de rendiment

${ ./bench/detail.md }
