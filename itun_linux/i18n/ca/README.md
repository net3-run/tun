# itun_linux

Backend TUN natiu de Linux amb cues múltiples i acceleració d'offload.

Mitjançant `IFF_MULTI_QUEUE` s'associa un descriptor de cua independent a cada nucli; mitjançant `IFF_VNET_HDR` es llegeix i s'escriu in situ la capçalera d'offload virtio a la zona reservada de la capçalera del paquet; i mitjançant `AF_NETLINK` natiu es gestionen les adreces IPv6 i les rutes.

Indicat per construir a Linux xarxes superposades o programes de reenviament amb cues exclusives per nucli, que necessitin offload GSO/GRO i una baixa sobrecàrrega de crides al sistema.

## Avaluació de rendiment

${ ./bench.md }

## Capacitats principals

### Dispositiu i cues

`LinuxTun::open` crea una interfície TUN i retorna un identificador de control i les cues obertes segons el nombre configurat. La primera cua s'encarrega de crear la interfície i el nucli li assigna el nom; la resta de cues s'adjunten a la mateixa interfície; el nombre màxim de cues és 256.

Quan `vnet_hdr` està habilitat, cada cua llegeix i escriu una capçalera `virtio_net_hdr` de 10 bytes a la zona reservada de la capçalera del paquet; la reserva de capçalera ha de ser com a mínim de 10 bytes.

En obrir el dispositiu es negocien les capacitats d'offload:

- Es demanen `TUN_F_CSUM`, `TUN_F_TSO6` i `TUN_F_USO6`.
- Quan un nucli antic rebutja `TUN_F_USO6`, es retrocedeix a només l'offload TCP, el dispositiu es pot obrir igualment; `LinuxTunCtl::udp_gso` informa si l'offload de segmentació UDP està disponible.
- Quan es desactiva `vnet_hdr`, es posa a zero la màscara d'offload a nivell de dispositiu per evitar que una interfície persistent continuï amb la configuració del procés anterior.

En obrir, s'utilitza `RTM_NEWLINK` + `IFLA_GSO_MAX_SIZE` per reduir el límit d'agregació del dispositiu a «bloc del pool − reserva de capçalera − reserva de cua», per evitar que una lectura agregada propera a 64 KiB es quedi sense suport. Si un nucli antic no accepta aquest atribut, s'omet; només es perd una agregació molt propera al límit superior, sense afectar l'obertura.

### Recepció de paquets

Els descriptors de cua s'obren amb `O_NONBLOCK`. A cada recepció es fa una lectura no bloquejant; si la cua és buida, el descriptor es passa a `wait_raw_fd` d'`hio` i es torna a llegir quan està llest, sense espera activa.

Amb `vnet_hdr` habilitat, s'utilitza un `readv` de dos segments: el primer llegeix directament a la zona reservada de la capçalera del paquet, i el segon va a un buffer de desbordament reutilitzable de 64 KiB. Els superpaquets GSO que superen el primer iovec es copien només una vegada a un bloc del pool prou gran per contenir-los i després es lliuren amb normalitat.

Despraré de rebre el paquet:

- Es descodifica la capçalera virtio i s'elimina l'emmarcament de 10 bytes; els emmarcaments que no es poden analitzar es descarten directament.
- Els paquets amb descriptor GSO es divideixen en segments normals segons la geometria de la cua; si la divisió falla, es reverteixen els segments ja afegits.
- Els paquets amb `needs_csum` completen la suma de comprovació in situ i n'esborren el marcatge.
- Es fa el filtratge d'enllaç local/multicast segons l'adreça de destinació i, a continuació, es calcula el hash de flux.

Les cues que acaben de rebre un paquet es tornen a provar immediatament unes quantes vegades i després queden suspeses en espera, per reduir un viatge d'anada i tornada de planificació per lot; les cues inactives es suspenen després de la primera lectura buida.

Sense l'entorn d'execució d'`hio`, la cua retorna `NotSupported` i no entra en pànic.

### Enviament de paquets

Quan `vnet_hdr` no està habilitat, primer s'utilitza `wire_ready` per reescriure els paquets GSO i els paquets amb suma de comprovació pendent com a paquets normals que es poden enviar directament a la xarxa.

Amb `vnet_hdr` habilitat:

- Primer s'eliminen els descriptors defectuosos que el nucli rebutjaria, per evitar que un sol paquet faci fallar tota la ronda d'escriptura.
- Quan el lot conté almenys dos paquets, es fusionen paquets del mateix flux, i els segments petits es combinen en un superpaquet que el nucli segmenta d'una sola vegada.
- La fusió UDP només s'activa després que la negociació de `TUN_F_USO6` hagi reeixit.
- Cada paquet fa `writev` amb una capçalera scratch resident de 10 bytes, sense modificar el paquet original.

Si l'enviament troba `EAGAIN`, se suspèn a l'espera que l'escriptura estigui a punt. Una escriptura curta indica que part dels bytes ja s'han transmès; el paquet es descarta juntament amb l'error i no es reintenta.

### Pla de control

`LinuxTunCtl` afegeix i elimina adreces IPv6 i rutes estàtiques mitjançant `AF_NETLINK` natiu, sense cridar `ip` ni `ifconfig`.

- En injectar adreces, s'activa `IFA_F_NODAD` per saltar-se el retard de la detecció d'adreces duplicades.
- Les instantànies d'adreces i rutes s'actualitzen en obrir, en activar o aturar la interfície i en cas de conflicte de prefix; les addicions normals es comptabilitzen segons la confirmació del nucli; després d'eliminar una adreça es torna a llegir la instantània de rutes, perquè el nucli també desenganxa la font preferida que fixaven les rutes.
- Una adreça només conserva un tipus de prefix; un altre prefix per a la mateixa adreça s'elimina primer i després s'afegeix, i l'eliminació esborra la font preferida fixada a les rutes.
- La mètrica `0` es normalitza a la prioritat per defecte del nucli `1024`.
- Només s'eliminen les rutes registrades a la instantània; les rutes amb la mateixa destinació creades pel sistema o per altres processos no s'esborren per error.
- En desactivar l'offload, es posa a zero la màscara del dispositiu.

## Ús

```rust
use itun_linux::{LinuxTun, LinuxTunQueue};
use itun_pkt::{PktBatch, PktPool};
use itun_trait::{TunCfg, TunCtl, TunQueue};

fn open(cfg: &TunCfg) -> Result<(itun_linux::LinuxTunCtl, Vec<LinuxTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = LinuxTun::open(cfg)?;
  // Les adreces i les rutes només són efectives després que la interfície estigui en estat up.
  ctl.set_up(true)?;
  if !ctl.udp_gso() {
    // El nucli no ha negociat l'offload de segmentació UDP; el costat d'enviament no fusionarà datagrames UDP.
  }
  Ok((ctl, queue_li))
}

async fn serve(queue: &mut LinuxTunQueue, batch: &mut PktBatch) -> itun_trait::Result<()> {
  // Cada cua s'hauria d'enllaçar al seu propi nucli; aquí només es demostra la crida de recepció d'una única cua.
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

El pla de control afegeix i elimina adreces i rutes:

```rust
use itun_trait::{Ipv6Cidr, Ipv6Route, TunCtl};

fn configure(ctl: &mut impl TunCtl) -> itun_trait::Result<()> {
  let cidr: Ipv6Cidr = "fd00::1/64".parse()?;
  ctl.add_addr(cidr)?;
  // La font preferida ha de ser una adreça ja declarada en aquesta interfície.
  ctl.add_route(Ipv6Route::new("fd00:1::/64".parse()?, Some(cidr.addr()), 100))?;
  Ok(())
}
```

## Permisos

Obrir `/dev/net/tun`, executar `TUNSETIFF`, modificar la MTU i els flags de la interfície, i afegir o eliminar adreces i rutes via netlink requereixen `CAP_NET_ADMIN`; normalment s'executa com a root.

Si els permisos són insuficients, l'error del sistema operatiu es tradueix a `TunError::PermissionDenied`. El crate no eleva privilegis per si mateix; si cal elevar privilegis o convertir-ho en un servei, es pot utilitzar [elev](https://crates.io/crates/elev) amb la característica `hot` d'`itun`.

## Interfície

### `LinuxTun::open`

Crea el dispositiu i retorna `(LinuxTunCtl, Vec<LinuxTunQueue>)`. Retorna un error si la configuració no és vàlida, si el nombre de cues supera 256, si la reserva de capçalera no pot contenir la capçalera virtio, si la geometria supera el bloc del pool o si falla una crida al sistema operatiu.

### `LinuxTunQueue`

Implementa `TunQueue<Batch = PktBatch>` i proporciona `queue_idx`, `recv_batch`, `send_batch`. Cada cua s'hauria d'enllaçar a un nucli independent.

### `LinuxTunCtl::set_up`

Utilitza `SIOCGIFFLAGS` / `SIOCSIFFLAGS` només per commutar `IFF_UP`, conserva la resta de flags i refresca les instantànies d'adreces i rutes.

### `LinuxTunCtl::udp_gso`

Informa si el dispositiu accepta `TUN_F_USO6`. Només si és cert, el costat d'enviament fusiona segments UDP.

### Implementació de `TunCtl` per a `LinuxTunCtl`

Proporciona `name`, `if_idx`, `mtu`, `set_mtu`, `add_addr`, `del_addr`, `addr_li`, `add_route`, `del_route`, `route_li`, `norm_route`. La MTU no pot ser superior al valor d'obertura; les eliminacions d'adreces i rutes es fan coincidir per la identitat del dispositiu, i si ja no existeixen es consideren correctes.

## Dependències

- [itun_trait](https://crates.io/crates/itun_trait): cues, pla de control i tipus d'adreça.
- [itun_pkt](https://crates.io/crates/itun_pkt): pool, anàlisi d'IPv6, suma de comprovació i GRO/GSO.
- [hio](https://atomgit.com/net3/hio): espera de disponibilitat de descriptors de fitxer que ofereix la característica `watch`.
- [libc](https://crates.io/crates/libc): ioctl de TUN i crides al sistema netlink.

## Detalls de l'avaluació de rendiment

${ ./bench/detail.md }
