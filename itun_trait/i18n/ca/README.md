# itun_trait

Capa de contractes del pla de dades i del pla de control per a targetes de xarxa virtuals purament IPv6.

Els backends de plataforma, els motors de processament de paquets i les xarxes virtuals superiors només depenen dels tipus i traïts definits aquí, de manera que cada capa només cal realitzar un cop, sense haver de saber si la base és Linux TUN, macOS `utun`, Wintun o un dispositiu simulat en memòria.

Aquest *crate* no reté dispositius, memòries intermèdies ni temps d'execució, i tampoc prescriu com les xarxes virtuals admissen els parics.

Tots els mètodes asíncrons retornen un `impl Future` nu, amb una llista de captura explícita `use<..>`, sense `dyn`, futures empaquetats ni restriccions de `Send`: el temps d'execució atorga a cada fil un nucli en exclusiva, i un future pot mantenir préstecs `!Send` durant tot el seu abast.

## Capacitats principals

### Paquets i lots sense còpia

`TunPkt` reserva un segment escripturable abans i després de la càrrega: les capçaleres d'encapsulament, el nonce AEAD i l'etiqueta d'autenticació es llegeixen i s'escriuen in situ, i els bytes de la càrrega no es traslladen.

`TunBatch` transporta paquets en ordre d'arribada i reutilitza el vector subjacent; la via d'enviament crida directament `alloc_one` per asignar des del pool del lot, sense tocar el pool mateix.

### Files asíncrones

`TunQueue` proporciona enviament i rebuda per lots. La rebuda s'afegeix al lot que passa el cridador i retorna la quantitat de nous elements; `Ok(0)` indica que actualment no hi ha paquets. Cancel·lar el future de rebuda ha de deixar el lot inalterat, perquè el temps d'execució el fa córrer en cursa amb un senyal d'aturada.

L'enviament retorna el nombre d'entrades inicials realment consumides pel dispositiu; les entrades restants queden per a la propera volta. Els backends poden fusionar paquets del mateix flux, de manera que aquest nombre pot ser inferior al de paquets traslladats. Un enviament fallit pot haver consumit parcialment el lot; el cridador només pot descartar el lot sencer, no pot reintentar-ho, per evitar submissons duplicades.

### Pla de control

`TunCtl` és un manipulat síncron sobre el nucli del dispositiu; `CtlSink` és un port de submissió asíncron que qualsevol nucli pot retenir; `CtlCmd` és el conjunt d'instruccions compartit entre ambdós: afegir/suprimir adreces, afegir/suprimir rutes, sincronització de taula completa i ajust del MTU.

- Una adreça només reté un prefix; la supressió pren efecte per identitat d'adreça, i una entrada ja inexistente es considera èxit.
- Un prefix de destinació gestionat només reté una ruta; la supressió pren efecte per identitat, i una entrada ja inexistente es considera igualment èxit.
- Les files establertes pel propi sistema no es retiran amb supressions derivades de la instància; les operacions habituals d'addició i supressió tampoc no modifiquen les files de sistema.
- `sync_addr_li` i `sync_route_li` realitzen una conciliació de la màquina completa: comparen per adreça o prefix de destinació i només transmeten les diferències. Quan una mateixa adreça apareix repetida, l'última grafia guanya; canviar el prefix suposa una supressió més una addició.
- Ambdós costats de la comparació de rutes passen per `norm_route`. La implementació per defecte mascara el prefix de destinació fins a l'adreça de xarxa i redueix la font preferida no especificada a `None`; Linux a més redueix la mètrica `0` a la prioritat per defecte del nucli `1024`, de manera que `metric: 0` a Linux indica la prioritat per defecte, no un comodí. La implementació ha de ser idempotent i fer que `add_route`, `del_route` i `route_li` utilitzin la mateixa forma.

### Instància del pla de control

`CtlCache` emmagatzema les adreces i rutes instal·lades en un dispositiu, de manera que `TunCtl::addr_li` i `TunCtl::route_li` no han de llegir el nucli cada vegada.

Només manté la instància i les regles d'identitat; les crides de sistema, la idempotència de *errno* i les formes de normalització de cada plataforma queden al backend:

- Una adreça només reté un prefix; la supressió pren efecte per identitat d'adreça i elimina totes les formes de prefix d'aquesta adreça.
- Per defecte, un prefix de destinació només reté una ruta; les rutes gestionades de Linux es distingeixen per prefix de destinació més mètrica, mentre que macOS, Windows i els dispositius simulats descarten duplicats per prefix de destinació.
- En substituir per la taula completa del nucli, només s'eliminen els ítems completament duplicats, de manera que les rutes del nucli amb el mateix prefix de destinació però diverses mètriques continuen sent visibles fins que el backend supimeixi les files vells.
- Després de suprimir una adreça, les rutes que la fixen només es buiden la font preferida; la pròpia fila es manté.

### Cicle de vida de la xarxa virtual

`Vnet` estableix quatre etapes: muntatge, rebuda de paquets, sondeig d'enviament i desmuntatge. El manipulat de control es passa per crida i no es desa a la xarxa, de manera que la xarxa no pot retenir manipuls que superin la vida del dispositiu.

La reserva de capçalera, la reserva de cua i el MTU declarats per `VnetSpec` només poden ser inferiors o iguals als valors configurats de `TunCfg`. La geometria del buffer de rebuda la determina el dispositiu; `run_pinned` rebutja declaracions més amples abans d'obrir el dispositiu, i `serve_local` no té un `TunCfg` amb què comparar, de manera que la responsabilitat recau sobre el cridador.

### Descripció de paquets i tipus d'adreces

`PktMeta` té una mida fixa de no més de 16 bytes i porta el hash de flux, `NetId`, la mida de segment GSO, la posició i l'estat de la suma de verificació. Els paquets GSO tenen tres estats: sense descarrega i suma completa, sense descarrega però suma pendent de calcular, i amb descarrega de segmentació; quan hi ha descarrega, l'espai de la suma de verificació es dedueix del tipus de descarrega, i `needs_csum` ja no és autoritatiu.

`Ipv6Cidr` conserva els bits de host del moment de la construcció, perquè les declaracions d'adreça s'han d'enviar al nucli tal com són; només `network` i `Ipv6Route::masked` prenen la xarxa emaskada com a identitat. `is_claimable` només comprova l'adreça i rebutja adreces de localització de llanç, multicast, bucle i no especificades; la longitud del prefix la determina el cridador, i els backends retornen uniformement `NotSupported` per a aquestes declaracions.

`pref_src` d'`Ipv6Route` pren efecte a Linux i macOS; les files de reenviament de Windows no tenen aquest camp i només participa en les diferències de la memòria cau; `metric` pren efecte a Linux i Windows, mentre que els missatges de ruteig de macOS no tenen aquest camp, i tampoc només participa en les diferències de la memòria cau.

Els valors per defecte de `TunCfg` ja permeten obrir directament una targeta de xarxa IPv6 de cua única: MTU 1500, reserva de capçalera de 128 bytes, reserva de cua de 32 bytes, filtratge de soroll de localització de llanç i multicast, i activació de `vnet_hdr`. El nom està limitat a màxim 15 bytes de lletres, xifres, `_`, `-`, `.`, i no pot acabar en punt ni espai.

## Implementació mínima

Implementar una xarxa que només buidi el lot de rebuda i que declari una adreça en muntar:

```rust
use itun_trait::{CtlSink, Result, TunBatch, Vnet};

struct Drop;

impl<B: TunBatch, C: CtlSink> Vnet<B, C> for Drop {
  async fn on_attach(&mut self, ctl: &C) -> Result<()> {
    // En muntar, s'escriu l'adreça IPv6 virtual; un fracàs atura l'execució actual.
    ctl.add_addr("2001:db8::1/64".parse()?).await
  }

  async fn on_tun_rx(&mut self, batch: &mut B, _ctl: &C) -> Result<()> {
    // El lot es reutilitza; si la xarxa vol conservar paquets, ha de fer-ne còpies fora del lot.
    batch.clear();
    Ok(())
  }

  async fn poll_tun_tx(&mut self, _batch: &mut B, _ctl: &C) -> Result<usize> {
    // Retorna 0 quan no hi ha paquets pendents d'enviament; la via d'enviament espera el proper esdeveniment del dispositiu per tornar a sondejar.
    Ok(0)
  }
}
```

## Interfícies

### `Vnet`

L'únic punt d'entrada del cicle de vida de la xarxa. `on_attach` i `on_detach` tenen èxit per defecte; `on_tun_rx` i `poll_tun_tx` cal implementar-los. El temps d'execució sondeja en paral·lel la rebuda de paquets i `poll_tun_tx`; si la rebuda es compleix abans, es descarta el future d'enviament, de manera que la xarxa pot introduir paquets al lot amb antelació, però cada paquet ja al lot ha de poder enviar-se de manera individual.

### `VnetSpec`

Declara la reserva de capçalera, la reserva de cua i la longitud màxima de paquet necessàries per a la xarxa. Els valors per defecte coincideixen amb `TunCfg`.

### `TunQueue`

Cua del dispositiu. `recv_batch` només es pot cancel·lar durant l'etapa d'espera de paquets; `send_batch` no garanteix seguretat en cancel·lar, i només es descarta en desmuntar el dispositiu.

### `TunCtl`

Manipulat de control síncron. `apply_cmd` despatxa `CtlCmd` cap als mètodes concrets; `sync_addr_li` i `sync_route_li` proporcionen una conciliació mínima de diferències; `norm_route` defineix la forma en què el dispositiu desa les rutes.

### `CtlSink`

Port de submissió de control asíncron. `submit` submet una instrucció i es completa quan el dispositiu l'ha aplicat; la resta de mètodes són envoltors ràpids de les operacions homòniques de `TunCtl`. La sincronització de taula completa també és una conciliació de tot el dispositiu; quan diverses xarxes comparteixen un dispositiu, cal fer les addicions i supressions una a una.

### `CtlCache`

Instància compartida pels backends per a adreces i rutes. `addr_li` / `route_li` retornen llistes només lectura ordenades i desduplicades; `replace_addr_li` / `replace_route_li` substitueixen per la taula completa del nucli; `record_addr` / `forget_addr` mantenen un prefix per identitat d'adreça, `addr` agafa la primera forma d'aquesta adreça, `contains_addr` determina si existeix la forma exacta; `record_route` / `forget_route` mantenen una ruta per prefix de destinació, `record_route_at` / `forget_route_at` per a Linux per prefix de destinació més mètrica; `route_other_metric` busca files antigues del mateix destí amb una altra mètrica; `clear_pref_src` buida la font preferida de les rutes fixades després d'una supressió d'adreça. El tractament de crides de sistema i *errno* no forma part d'aquest tipus.

### `CtlCmd`

Enumeració d'instruccions de control: `SetMtu`, `AddAddr`, `DelAddr`, `SyncAddrList`, `AddRoute`, `DelRoute`, `SyncRouteList`.

### `TunPkt`

Interfície d'edició in situ de la capçalera i la cua d'un paquet. Cada operació o bé té èxit o bé manté el paquet inalterat: si la reserva és insuficient, retorna `false` o `None`, sense truncar la càrrega.

### `TunBatch`

Contenidor de lots ordenat: `push`, `pop`, `slice`, `slice_mut`, `drop_front`, `clear`, `alloc_one`. `drop_front` serveix per eliminar els paquets inicials ja rebuts pel dispositiu.

### `TunCfg`

Configuració del dispositiu. `validate` comprova abans d'obrir el MTU mínim, que el nombre de cues sigui no nul·l i la validesa del nom de la interfície; la plataforma pot rebutjar valors acceptats per aquest tipus, i ho reporta el backend concret.

### `Ipv6Cidr`

Adreça amb longitud de prefix. Admet `FromStr`: una adreça nuesa es interpreta com a `/128`, `addr/prefix` es interpreta com el prefix corresponent; un prefix superior a 128 retorna `InvalidCidr`. `is_claimable` determina si l'adreça és declarable.

### `Ipv6Route`

Prefix de destinació, font preferida i mètrica. `masked` mascara el destí fins a l'adreça de xarxa i redueix la font preferida no especificada a `None`.

### `NetId`

Identificador de xarxa virtual que entra amb el paquet a `PktMeta`, perquè el distribuidor de flux pugui distingir xarxes sense tornar a analitzar la càrrega.

### `TunError`

Error uniform del contracte. Els backends mapegen els fracassos del sistema operatiu cap a variants semàntiques com `PermissionDenied`, `AlreadyExists`, `NotFound`, `NotSupported`, `Closed`; els errors que no s'hi poden classificar es conserven com a `Io`.
