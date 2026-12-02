# itun_trait

Strat de contract pentru planul de date și planul de control al unei interfețe de rețea virtuale IPv6 pure.

Backend-urile de platformă, motoarele de procesare a pachetelor și rețelele virtuale din straturile superioare depind exclusiv de tipurile și trăsăturile definite aici, astfel încât fiecare strat se implementează o singură dată, fără a fi necesar să cunoască dacă stratul de bază este Linux TUN, macOS `utun`, Wintun sau un dispozitiv simulat în memorie.

Acest crate nu deține dispozitive, buffer-uri sau runtime-uri, nici nu prescrie cum rețelele virtuale adresează partenerii.

Toate metodele asincrone returnează un `impl Future` nud, cu liste de captură `use<..>` explicite, fără `dyn`, future-uri box-ate sau constrângeri `Send`: runtime-ul deține exclusiv nucleele pe fir, iar future-urile pot deține referințe `!Send` pe toată durata lor.

## Capacități esențiale

### Pachete și loturi fără copiere

`TunPkt` rezervă un segment scrieabil atât înainte, cât și după încărcare: anteturile de encapsulare, nonce-ul AEAD și eticheta de autentificare sunt citite și scrise pe loc, iar octeții de încărcare nu sunt deplasați.

`TunBatch` poartă pachetele în ordinea sosirii și reusește vectorul subiacent; traseul de trimitere apelează direct `alloc_one` pentru a aloca din piscina la care aparține lotul, fără a interacționa cu piscina în sine.

### Cozi asincrone

`TunQueue` oferă trimitere și recepție pe loturi. Recepția adaugă la lotul transmis de apelant și returnează numărul de elemente noi adăugate în acest turn; `Ok(0)` indică faptul că nu există pachete în prezent; anularea future-ului de recepție trebuie să lase lotul neschimbat, deoarece runtime-ul îl pune în competiție cu semnalul de oprire.

Trimiterea returnează numărul de intrări din antur consumate efectiv de dispozitiv, restul intrărilor rămânând pentru runda următoare. Backend-ul poate îmbina pachetele din același flux, așa că acest număr poate fi mai mic decât numărul de pachete transmise. Un eșec al trimiterii poate implica deja o consumare parțială; apelantul poate elimina doar lotul întreg, nu poate reîncerca, pentru a evita punerea în circulație duplicată.

### Plan de control

`TunCtl` este un handler sincron pe nucleul dispozitivului, `CtlSink` este un punct de submitere asincron pe care orice nucleu îl poate deține, iar `CtlCmd` este setul de instrucțiuni comun celor două: adăugare/ștergere adresă, adăugare/ștergere rută, sincronizare completă a tabelului și ajustare MTU.

- O adresă reține un singur prefix; ștergerea acționează după identitatea adresei, iar o intrare inexistentă este considerată succes.
- Un prefix de destinație gestionat reține o singură rută; ștergerea acționează după identitate, iar o intrare inexistentă este de asemenea considerată succes.
- Intrările create independent de sistem nu sunt eliminate de ștergerile derivate din instantaneu; operațiile obișnuite de adăugare/ștergere nu rescriu intrările de sistem.
- `sync_addr_li` și `sync_route_li` sunt operații de reconciliere la nivel de dispozitiv: se compară după adresă sau prefix de destinație și se transmit doar diferențele. Dacă aceeași adresă apare de mai multe ori, ultima formulare prevalează; schimbarea prefixului echivalează cu o ștergere plus o adăugare.
- Ambele părți ale comparării rutelor trec prin `norm_route`. Implementarea implicită maschează prefixul de destinație la adresa de rețea și reduce sursa preferată nespecificată la `None`; Linux mai reduce și metricul `0` la prioritatea implicită a nucleului `1024`, deci pe Linux `metric: 0` exprimă prioritate implicită, nu wildcard. Implementarea trebuie să fie idempotentă și să facă ca `add_route`, `del_route`, `route_li` să folosească aceeași formă.

### Instantaneu al planului de control

`CtlCache` păstrează adresele și rutele instalate pe un dispozitiv, astfel încât `TunCtl::addr_li` și `TunCtl::route_li` nu trebuie să citească nucleul la fiecare apel.

Păstrează doar instantaneul și regulile de identitate; apelurile de sistem, idempotența errno și formele de normalizare pe platformele respective rămân în backend:

- O adresă reține un singur prefix; ștergerea acționează după identitatea adresei, eliminând toate formele de prefix ale acelei adrese.
- Implicit, un prefix de destinație reține o singură rută; rutele gestionate pe Linux se deosebesc după prefixul de destinație plus metric, iar pe macOS, Windows și dispozitivele simulate se dedupliează după prefixul de destinație.
- La suprascrierea cu tabelul complet din nucleu se elimină doar intrările exact duplicate, astfel încât rutele cu același destinație dar metricuri diferite din nucleu rămân vizibile până când backend-ul elimină intrările vechi.
- După ștergerea unei adrese, rutele ancorate pe aceasta își golesc doar sursa preferată, iar intrarea în sine este păstrată.

### Ciclul de viață al rețelei virtuale

`Vnet` prescrie patru etape: montare, recepție de pachete, poll de trimitere și demontare. Handlerul de control este transmis la fiecare apel, nu stocat în rețea, astfel rețeaua nu poate deține un handler mai persistent decât durata de viață a dispozitivului.

Rezerva de antetură, rezerva de coadă și MTU declarate în `VnetSpec` nu pot depăși valorile configurate în `TunCfg`. Geometria buffer-ului de recepție este determinată de dispozitiv; `run_pinned` respinge declarații mai ample înainte de deschiderea dispozitivului, iar `serve_local` nu are un `TunCfg` de comparat — responsabilitatea revine apelantului.

### Descrierea pachetului și tipurile de adresă

`PktMeta` are o dimensiune fixă de cel mult 16 octeți, purtând hash-ul fluxului, `NetId`, dimensiunea segmentului GSO, poziția și starea sumei de control. Pachetele GSO au trei stări: fără offload cu suma de control completă, fără offload dar suma de control de completat, cu offload segmentat; la prezența offload-ului, poziția sumei de control este derivată din tipul offload-ului, iar `needs_csum` nu mai este autoritar.

`Ipv6Cidr` păstrează biții de gazdă din momentul construirii, deoarece declarația de adresă trebuie trimisă la nucleu în forma originală; doar `network` și `Ipv6Route::masked` tratează rețeaua mascată ca identitate. `is_claimable` verifică doar adresa, respingând adresele link-local, multicast, loopback și nespecificate; lungimea prefixului este evaluată de apelant, iar backend-ul returnează uniform `NotSupported` pentru aceste declarații.

`pref_src` din `Ipv6Route` este efectiv pe Linux și macOS; intrările de redirecție pe Windows nu au acest câmp, participând doar la diferențele de cache; `metric` este efectiv pe Linux și Windows, iar mesajele de rutare macOS nu au acest câmp, participând de asemenea doar la diferențele de cache.

Valorile implicite ale `TunCfg` permit deschiderea direct a unei interfețe de rețea IPv6 cu o singură coadă: MTU 1500, rezervă de antetură de 128 octeți, rezervă de coadă de 32 octeți, filtrare zgomot link-local și multicast, `vnet_hdr` activat. Numele este limitat la cel mult 15 octeți, format din litere, cifre, `_`, `-`, `.`, și nu poate se termina cu punct sau spațiu.

## Implementare minimă

O rețea care doar curăță lotul de recepție și declară o adresă la montare:

```rust
use itun_trait::{CtlSink, Result, TunBatch, Vnet};

struct Drop;

impl<B: TunBatch, C: CtlSink> Vnet<B, C> for Drop {
  async fn on_attach(&mut self, ctl: &C) -> Result<()> {
    // Scrie adresa IPv6 virtuală la montare; eșecul încheie această rulare.
    ctl.add_addr("2001:db8::1/64".parse()?).await
  }

  async fn on_tun_rx(&mut self, batch: &mut B, _ctl: &C) -> Result<()> {
    // Lotul este reusest; dacă rețeaua trebuie să păstreze pachete, trebuie să le copieze singură.
    batch.clear();
    Ok(())
  }

  async fn poll_tun_tx(&mut self, _batch: &mut B, _ctl: &C) -> Result<usize> {
    // Returnează 0 când nu există pachete de trimis; traseul de trimitere așteaptă următorul eveniment de dispozitiv pentru a face poll.
    Ok(0)
  }
}
```

## Interfață

### `Vnet`

Singura intrare în ciclul de viață al rețelei. `on_attach` și `on_detach` au implicit succes; `on_tun_rx` și `poll_tun_tx` trebuie implementate. Runtime-ul face poll în paralel al recepției și al `poll_tun_tx`; când recepția se completează prima, future-ul de trimitere este respins, deci rețeaua poate introduce pachete în lot în avans, dar fiecare pachet deja aflat în lot trebuie să fie trimis independent.

### `VnetSpec`

Declara rezerva de antetură, rezerva de coadă și lungimea maximă a pachetului necesare rețelei. Valorile implicite coincid cu cele din `TunCfg`.

### `TunQueue`

Coadă de dispozitiv. `recv_batch` poate fi anulat doar în faza de așteptare a pachetelor; `send_batch` nu garantează siguranța la anulare, este eliminat doar la dezinstalarea dispozitivului.

### `TunCtl`

Handler sincron de control. `apply_cmd` distribuie `CtlCmd` către metoda concretă; `sync_addr_li` și `sync_route_li` oferă reconciliere minimă pe diferențe; `norm_route` definește forma în care dispozitivul stochează rutele.

### `CtlSink`

Punct de submitere asincron pentru control. `submit` trimite o instrucțiune și se completează după aplicarea de către dispozitiv; celelalte metode sunt ambalaje rapide pentru operații omonime din `TunCtl`. Sincronizarea completă a tabelului este de asemenea o reconciliere a întregului dispozitiv; când mai multe rețele împart un dispozitiv, se adaugă/șterg intrări individual.

### `CtlCache`

Instantaneu comun de adrese și rute pentru backend-uri. `addr_li` / `route_li` returnează liste de citire sortate și deduplicate; `replace_addr_li` / `replace_route_li` suprascriu cu tabelul complet din nucleu; `record_addr` / `forget_addr` mențin un prefix după identitatea adresei, `addr` recuperează prima formă a acelei adrese, `contains_addr` verifică existența unei forme exacte; `record_route` / `forget_route` mențin o rută după prefixul de destinație, `record_route_at` / `forget_route_at` sunt folosite de Linux pentru menținere după prefix de destinație plus metric; `route_other_metric` caută intrări vechi cu același destinație dar alt metric; `clear_pref_src` golește sursa preferată a rutelor ancorate după ștergerea adresei. Apelurile de sistem și tratarea errno nu aparțin acestui tip.

### `CtlCmd`

Enumerarea instrucțiunilor de control: `SetMtu`, `AddAddr`, `DelAddr`, `SyncAddrList`, `AddRoute`, `DelRoute`, `SyncRouteList`.

### `TunPkt`

Interfață de editare in-place a anteturii și cozii unui singur pachet. Fiecare operație fie are succes, fie lasă pachetul neschimbat: la rezerve insuficiente returnează `false` sau `None`, nu trunchiază încărcarea.

### `TunBatch`

Container de lot ordonat: `push`, `pop`, `slice`, `slice_mut`, `drop_front`, `clear`, `alloc_one`. `drop_front` elimină pachetele din antur deja recepționate de dispozitiv.

### `TunCfg`

Configurație de dispozitiv. `validate` verifică înainte de deschidere MTU-ul minim, numărul de cozii nenul și legalitatea numelui de interfață; platforma poate totuși respinge valori acceptate de acest tip, iar raportarea revine backend-ului concret.

### `Ipv6Cidr`

Adresă plus lungimea prefixului. Suportă `FromStr`: o adresă fără prefix se interpretează ca `/128`, `adresa/prefix` se interpretează ca prefixul corespunzător; un prefix peste 128 returnează `InvalidCidr`. `is_claimable` verifică dacă adresa poate fi declarată.

### `Ipv6Route`

Prefix de destinație, sursă preferată și metric. `masked` maschează destinația la adresa de rețea și reduce sursa preferată nespecificată la `None`.

### `NetId`

Identificator de rețea virtuală, transmis cu pachetul în `PktMeta`, pentru a permite divizorului de trafic să distingă rețelele fără a reparsa încărcarea.

### `TunError`

Eroare unificată de contract. Backend-ul mapă eșecurile de sistem de operare către variante semantice precum `PermissionDenied`, `AlreadyExists`, `NotFound`, `NotSupported`, `Closed` etc.; erorile nepromovabile rămân ca `Io`.
