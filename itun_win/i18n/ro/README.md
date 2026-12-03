# itun_win

Backend Windows cu inele de memorie partajată Wintun și control prin IP Helper.

Încarcă dinamic `wintun.dll`, conectează evenimentul de citire la mecanismul de așteptare IOCP bazat pe pachete din `hio` și efectuează o singură copiere necesară între inelul partajat și pachetele din pool.

Planul de control apelează IP Helper pe baza LUID-ului interfeței, configurează MTU, dezactivează detectarea adreselor duplicate și administrează adresele și rutele IPv6.

## Evaluarea performanței

${ ./bench.md }

## Capabilități de bază

### Legarea dinamică a Wintun

`Wintun` încarcă biblioteca la prima utilizare și rezolvă toate punctele de intrare, iar pe calea critică apelează exclusiv pointeri de funcții.

Ordinea implicită de încărcare:

1. Calea specificată de variabila de mediu `ITUN_WINTUN_DLL`.
2. `wintun.dll` din același director cu fișierul executabil.
3. Ordinea implicită de căutare a sistemului.

Primii doi pași sunt executați întâi pentru a împiedica intrările rău intenționate din `PATH` să deturneze DLL-ul printr-un nume simplu de fișier; pentru a evita complet căutarea implicită, la implementare trebuie setată variabila de mediu sau plasat DLL-ul lângă executabil.

Dacă există deja un adaptor cu același nume, acesta este deschis direct; altfel, este creat. GUID-ul adaptorului este derivat din nume, astfel încât identitatea sa rămâne stabilă după repornire.

Wintun are o singură pereche de inele partajate pentru fiecare adaptor, astfel încât se deschide o singură coadă indiferent de valoarea configurată pentru `queue_cnt`, iar nivelurile superioare distribuie sarcina pe mai multe nuclee pe baza hash-ului fluxurilor. Un adaptor permite o singură sesiune; dacă un adaptor cu același nume este deschis de un alt proces, se returnează `AlreadyExists`.

### Primirea pachetelor

`WinTunQueue` preia pachetele din inelul de recepție, analizează și filtrează pachetele IPv6, apoi le copiază în pachetele din pool și eliberează imediat slotul din inel.

Când inelul este gol, evenimentul read-wait al sesiunii este transmis punții IOCP bazate pe pachete de așteptare din `hio`, fără a ocupa un fir de interogare. Evenimentele sincronizate nu semnalează deconectarea sau erorile, astfel încât așteptarea este limitată la 1 secundă; la următoarea recepție, dispariția adaptorului va fi convertită în `ERROR_HANDLE_EOF`, astfel încât operația nu va rămâne blocată la nesfârșit.

O singură operație de recepție procesează cel mult 64 de runde, pentru a evita ca o avalanșă de filtrări să ocupe integral un nucleu; așteaptă numai dacă în runda curentă nu a fost obținut încă niciun pachet, iar dacă există deja un pachet, revine imediat la apelant.

### Transmiterea pachetelor

Wintun nu oferă offload pentru segmentare sau sume de control; înainte de transmitere, `wire_ready` divizează mai întâi superpachetele GSO în segmente obișnuite și completează toate sumele de control.

Apoi, pentru fiecare pachet, rezervă un slot în inelul de transmisie, copiază sarcina utilă și publică pachetul:

- Când inelul este plin, cedează mai întâi de câteva ori controlul execuției, pentru a da firelor adaptorului timp să îl golească.
- Dacă este încă plin, păstrează pachetele rămase pentru runda următoare și returnează numărul de pachete deja trimise.
- Pachetele cu sarcină utilă goală sunt considerate direct consumate.

În caz de eșec, pachetele inițiale deja publicate sunt păstrate în afara lotului, iar apelantul elimină aceste intrări, pentru a evita duplicatele cauzate de reîncercări.

### Planul de control

`WinTunCtl` identifică interfața după LUID-ul acesteia, astfel încât redenumirea adaptorului nu redirecționează comenzile către o altă interfață.

La deschidere, rândurile interfeței sunt configurate astfel:

- `DadTransmits = 0`, astfel încât adresele nou create nu trebuie să aștepte detectarea adreselor duplicate.
- Dezactivează anunțurile routerelor și configurarea gestionată/cu stare, pentru a împiedica sistemul să injecteze adrese pe care tunelul le va șterge ulterior.
- `NlMtu` utilizează valoarea configurată.

Snapshot-urile adreselor și rutelor sunt populate din kernel la deschidere, astfel încât redeschiderea dispozitivului rămâne idempotentă:

- La adăugarea unei adrese, dacă aceasta există deja, dar are alt prefix, rândul existent este citit și actualizat cu noul prefix.
- Ștergerea unei adrese inexistente este considerată un succes.
- Rutele sunt identificate după interfață, prefixul destinației și următorul hop; sunt instalate și șterse numai rândurile on-link cu `MIB_IPPROTO_NETMGMT`.
- La ștergerea rutelor sunt transmise numai prefixele de destinație înregistrate în snapshot, pentru a evita ștergerea accidentală a rândurilor create de alte procese după `open`.
- Rândurile create automat de sistem pentru adresele interfeței nu sunt rescrise sau șterse.
- Rândurile de forwarding din Windows nu au un câmp pentru sursa preferată, astfel încât `pref_src` este utilizat doar la calcularea diferențelor din cache; pentru rândurile conflictuale, metric este rescris cu valoarea solicitată.

## Utilizare

Deschidere folosind ordinea implicită de căutare:

```rust
use itun_win::{WinTunCtl, WinTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(WinTunCtl, Vec<WinTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = itun_win::open(cfg)?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue_li))
}
```

Specificarea căii DLL:

```rust
use std::path::Path;

use itun_trait::TunCfg;

fn open_with_dll(cfg: &TunCfg, dll: &Path) -> Result<(), Box<dyn std::error::Error>> {
  // Returnează LibLoad dacă calea nu există sau biblioteca nu poate fi încărcată.
  let (_ctl, _queue_li) = itun_win::open_with_dll(cfg, dll)?;
  Ok(())
}
```

Transmiterea și recepția pachetelor se desfășoară la fel ca în cazul celorlalte backend-uri:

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

## Permisiuni și implementare

Crearea sau deschiderea unui adaptor Wintun, configurarea interfeței și a adreselor/rutelor prin IP Helper necesită privilegii de administrator.

`wintun.dll` trebuie livrat împreună cu programul; eșecul încărcării returnează `Error::LibLoad`, iar lipsa unui punct de intrare returnează `Error::Symbol`. În cazul privilegiilor insuficiente, starea Win32 este mapată la `TunError::PermissionDenied`.

Crate-ul nu își ridică singur privilegiile și nu dezinstalează pachetul de drivere: driverul Wintun este o resursă partajată la nivelul mașinii și este administrat de responsabilul cu implementarea.

## Interfață

### `itun_win::open`

Încarcă Wintun folosind ordinea implicită de căutare, deschide sau creează adaptorul, pornește sesiunea și returnează `(WinTunCtl, Vec<WinTunQueue>)`. Returnează o eroare dacă configurația este invalidă, geometria nu încape într-un bloc al pool-ului, încărcarea bibliotecii eșuează sau un apel Win32 eșuează.

### `itun_win::open_with_dll`

La fel ca `open`, dar încarcă DLL-ul dintr-o cale explicită; dacă calea nu poate fi utilizată, returnează `LibLoad`.

### `DLL_ENV`

Numele variabilei de mediu care suprascrie calea DLL-ului, cu valoarea `ITUN_WINTUN_DLL`.

### `WinTunQueue`

Implementează `TunQueue<Batch = PktBatch>`, iar `queue_idx` este întotdeauna 0. La recepție, copiază datele în pachete din pool; la transmisie, divizează pachetele și apoi le scrie în inelul partajat.

### `WinTunCtl`

Implementează `TunCtl`, oferind `name`, `if_idx`, `mtu`, `set_mtu`, adăugarea, ștergerea și recitirea adreselor și rutelor. MTU nu poate depăși valoarea de la deschidere; ștergerea unei adrese sau rute care nu mai există este considerată un succes.

## Dependințe

- [itun_trait](https://crates.io/crates/itun_trait): cozi, plan de control și tipuri de adrese.
- [itun_pkt](https://crates.io/crates/itun_pkt): pool-uri, analiza IPv6 și segmentarea prin `wire_ready`.
- [hio](https://atomgit.com/net3/hio): puntea IOCP bazată pe pachete de așteptare, oferită de funcționalitatea `watch`.
- [windows-sys](https://crates.io/crates/windows-sys): încărcarea Wintun și apelurile IP Helper.

## Detalii privind evaluarea performanței

${ ./bench/detail.md }
