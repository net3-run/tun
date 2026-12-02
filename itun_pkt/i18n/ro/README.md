# itun_pkt

Păcură de pachete, analizare a anteturilor, filtrare a zgomotului, sume de control și motor de GRO/GSO pentru interfețe virtuale de rețea IPv6 pure.

Backend-ul platformei îl folosește pentru primirea și transmiterea pachetelor, iar rețeaua virtuală îl folosește pentru encapsulare și fragmentare; ambele părți împărtășesc aceeași geometrie de bufere, evitând mutarea sau zeroizarea sarcinii pe calea fierbinte.

Păcură de memorie single-core bazată pe [hio_buf](https://crates.io/crates/hio_buf), alocată în trepte pe blocuri aliniate la pagină.

## Evaluarea performanței

${ ./bench.md }

## Capacități de bază

### Bufere fără zeroizare

`PktPool` restrânge `hio_buf::BufPool` la cele patru trepte de dimensiuni necesare pachetelor; alocarea se finalizează într-o singură apelare a `alloc_one`.

`PktBuf` înregistrează punctul de pornire al sarcinii, lungimea și intervalul inițializat `init_lo..init_hi`. Blocurile noi nu sunt zeroizate; doar atunci când API-ul trebuie să expună octeți neinițializați ca `&[u8]` se completează corespunzător granița, astfel încât calea de primire a pachetelor nu generează deloc trafic de zeroizare.

Rezervarea de antetură și de coadă este reprezentată prin deplasări de pointer: editările `push_head` / `pull_head` și `push_tail` / `pull_tail` nu mută sarcina, iar `spare_head_mut` și `spare_tail_mut` scriu direct în zona rezervată înainte de commit.

Rezervarea implicită de antetură este de 128 de octeți, cea de coadă de 32 de octeți, cu un lot prealocat de 64 de sloturi. `block_byte` returnează dimensiunea blocului de păcură corespunzătoare unei geometrii date, `block_cap` returnează capacitatea de sarcină a aceluiași bloc după deducerea rezervelor de antetură și coadă, `cfg_fits_block` verifică dacă geometria de primire se încapă în cel mai mare bloc de păcură (inclusiv antetul IPv6 de lungime fixă), iar `max_block_byte` dă limita blocului de păcură.

### Analizare și filtrare

`Ipv6View::parse` efectuează o verificare de graniță asupra antetului IPv6 de lungime fixă și trunchiază vederea conform lungimii de sarcină declarate în antet; returnează `None` dacă versiunea nu este 6 sau dacă lungimea declarată depășește zona tampon.

`flow_hash` face hash doar al câmpurilor care nu se schimbă de la pachet la pachet: eticheta de flux, adresele sursă/destinație, antetul următor, precum și porturile TCP/UDP/SCTP imediat după antetul de lungime fixă. Lungimea sarcinii, clasa de trafic și TTL nu participă, astfel încât pachetele de dimensiuni diferite din același flux cad în aceeași coadă.

Citirea porturilor presupune ca antetul de strat de transport să urmeze imediat antetul de lungime fixă; în prezența antetelor extese, `src_port` și `dst_port` returnează `None`, fără parcurere a antetelor.

`should_keep` filtrează exclusiv după adresa de destinație, deoarece adresa de destinație determină dacă pachetul este destinat acestui nod. `FilterCfg::strict` elimină atât `fe80::/10`, cât și `ff00::/8`; pachetele non-IPv6 sunt întotdeauna eliminate.

### Identitatea fluxului

`FlowKey` este identitatea fluxului împărtășită între GRO și mux. `FlowKey::new(src, dst)` construiește o cheie conținând doar perechea de adrese, din două adrese `u128`; `addr_hash` returnează hash-ul perechii de adrese, folosit de cache-ul de fluxuri mux pentru selectarea grupei. Câmpurile aparțin implementării interne și nu fac parte din interfața publică.

### Sume de control

Implementarea sumei de control, conform RFC 1071, adună pe cuvinte de 32 de biți în ordinea nativă a endpoint-ului, pe 8 canale paralele de acumulare `u64`, apoi le pliază în 16 biți, evitând lanțuri lungi de dependențe și facilitând vectorizarea automată.

- `inet_csum` adună un segment de octeți într-o sumă inițială furnizată de apelant.
- `ipv6_pseudo_sum` adună antetul pseudă IPv6; `compute_partial_csum` returnează o sumă parțială pe care dispozitivul de offload o poate continua direct.
- `fill_l4_csum` acceptă pachete TCP/UDP cu antet IPv6 de lungime fixă, zeroizează pe loc câmpul de sumă de control și scrie valoarea completă; returnează `false` și nu modifică pachetul dacă antetul este trunchiat, dacă câmpurile de lungime sunt contradictorii sau dacă protocolul nu este susținut.
- Când rezultatul calculului este 0, se scrie `0xffff`, pentru a evita ca partea opusă să interpreteze câmpul zero ca „sumă de control neactivată".

### Agregarea primirii

`GroTable::coalesce` combină liniar, într-un lot, segmentele din același flux după sextuplul (inclusiv `NetId`), păstrând ordinea originală a pachetelor supraviețuitoare și returnând numărul de segmente combinate.

Se combină doar segmentele TCP ACK care conțin date; handshaking, terminarea conexiunii și segmentele cu alte fanioane nu participă. UDP nu se combină implicit; se activează prin `coalesce_with(batch, true)`, destinat căilor de transmitere care au negociat offload-ul de segmentare UDP.

Agregarea respectă limita de lungime a sarcinii de 16 biți IPv6 și limita blocului de păcură: la depășire, agregarea curentă se termină, iar segmentele ulterioare devin anteturi de agregare noi. Fiecare agregare modificată recalculează o singură dată suma de control a stratului de transport la sfârșitul lotului; pachetele nemodificate își păstrează suma de control originală.

`UDP_GSO_SEG_MAX` este limita de segmente acceptate de nucleu într-un superpachet UDP GSO (în nucleele vechi era 64); agregarea pe partea de transmitere nu trebuie să o depășească.

### Fragmentarea transmiterii

`gso_split` împarte un superpachet TCP/UDP conform `PktMeta::gso_size` și-l adaugă lotului de ieșire, ultima secțiune preluând restul octeților; fiecare secțiune moșteniește `net_id` și `flow_hash` din pachetul sursă și elimină descriptorul GSO. `gso_split_with` permite specificarea rezervelor de antetură/coadă per secțiune, pentru a permite cozilor să își onoreze propria promisiune de geometrie.

`GSO_SEG_MAX` limitează numărul de segmente generate într-o singură dezgherire, evitând ca un `gso_size` foarte mic să umfle un pachet în zeci de mii de alocări. Un superpachet cu sarcină nulă produce totuși un pachet normal. Segmentele TCP incrementă numărul de secvență și păstrează `FIN`/`PSH` doar în ultimul segment; primul segment păstrează `CWR`.

În caz de eșec al fragmentării, segmentele primare deja adăugate lotului de ieșire rămân prezente; apelantul trebuie să revină sau să elimine acel lot, nu poate plasa un produs semi-terminat.

`wire_ready` rescrie întregul lot într-o formă care poate fi trimisă direct de un dispozitiv fără offload: superpachetele sunt înlocuite cu segmentele în ordinea originală, iar sumele de control așteptate sunt completate pe loc. Pachetele care nu pot fi rescrise sunt eliminate din lot, în loc ca întreaga rundă să eșueze, deoarece fiecare pachet rămas trebuie să poată fi plasat direct. Dacă lotul nu conține pachete cu offload, se efectuează o singură verificare a descriptorului, fără a atinge datele.

### Instrumente de testare

Caracteristica `test-util` pune la dispoziție constructori de pachete `udp6`, `udp6_flow`, `tcp6` cu sume de control corecte, precum și `echo_swap`, care schimbă adresele și porturile și recalculează suma de control, pentru a fi partajați de suitele de testare, exemple și benchmark-uri.

## Utilizare

Fluxul de mai jos este identic cu `examples/pkt_pool.rs`: alocarea unui pachet din păcură, scrierea sarcinii IPv6/UDP, analizarea anteturilor și completarea sumei de control.

```rust
use itun_pkt::{
  DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, Ipv6View, PROTO_UDP, PktPool, fill_l4_csum,
};
use itun_trait::{TunError, TunPkt};

const SRC: [u8; 16] = [0x20, 0x01, 0x0d, 0xb8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2];
const DST: [u8; 16] = [0x20, 0x01, 0x0d, 0xb8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1];

fn udp_packet(payload: &[u8]) -> Vec<u8> {
  let l4_len = 8 + payload.len();
  let mut wire = vec![0_u8; IPV6_HDR_LEN + l4_len];
  wire[0] = 0x60;
  wire[4..6].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[6] = PROTO_UDP;
  wire[7] = 64;
  wire[8..24].copy_from_slice(&SRC);
  wire[24..40].copy_from_slice(&DST);
  wire[40..42].copy_from_slice(&5000_u16.to_be_bytes());
  wire[42..44].copy_from_slice(&5001_u16.to_be_bytes());
  wire[44..46].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[48..].copy_from_slice(payload);
  wire
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
  let raw = udp_packet(b"hello itun");
  let pool = PktPool::new();
  let mut pkt = pool.alloc_one(DEF_HEADROOM, DEF_TAILROOM, raw.len())?;
  if !pkt.put_payload(&raw) {
    return Err(TunError::NoSpace.into());
  }

  let (flow_hash, payload_len, dst_port) = {
    let view = Ipv6View::parse(pkt.payload()).ok_or("nu este pachet IPv6")?;
    (view.flow_hash(), view.payload_len(), view.dst_port())
  };

  // Câmpul de sumă de control era inițial zero; `fill_l4_csum` îl completează pe loc.
  if !fill_l4_csum(pkt.payload_mut()) {
    return Err("eșec la calcularea sumei de control".into());
  }
  println!(
    "flow_hash={flow_hash:#x}, payload_len={payload_len}, dst_port={dst_port:?}, headroom={}, tailroom={}",
    pkt.headroom(),
    pkt.tailroom()
  );
  Ok(())
}
```

## Interfață

### `PktPool::alloc_one`

Alege cea mai mică treaptă de dimensiune disponibilă conform `headroom + tailroom + cap` și alocă un pachet gol. Returnează `NoSpace` dacă toate trei sunt zero, dacă adunarea depășește sau dacă nicio treaptă nu încapă. Treapta poate fi mai mare decât cererea; excesul este inclus în rezervarea de coadă.

### `PktBuf::rx_buf_mut`

Returnează o fereastră scriabilă de la `head - prefix` până la sfârșitul blocului, octeții rămânând în starea „posibil neinițializați". Backend-ul plasează direct pointerul de citire al nucleului în această fereastră, fără zeroizare prealabilă.

### `PktBuf::commit_rx`

După întoarcerea apelului de primire, commit-ează cele `total` octeți efectiv scriși ca sarcină și avansează punctul de pornire cu `prefix`. Aceasta este o metodă `unsafe`: la returnarea `true`, nucleul trebuie să fi inițializat deja primii `total` octeți ai ferestrei.

### `PktBuf::put_payload`

Adaugă un segment de octeți la coada sarcinii, scriind direct în zona țintă fără zeroizare prealabilă. Returnează `false` dacă spațiul este insuficient, pachetul rămânând nemodificat.

### `PktBatch`

`new` prealocează un lot de sloturi, `with_capacity` personalizează capacitatea; `drain` și `drain_prefix` păstrează vectorul de bază și golesc elementele; `retain` păstrează pe loc pachetele care îndeplinesc condiția. Lotul implementează simultan `TunBatch`, astfel încât `alloc_one` poate aloca direct din păcura la care aparține.

### `Ipv6View::parse`

Analizează antetul IPv6 de lungime fixă și verifică lungimea declarată a sarcinii. Vederea returnată împrumută prefixul pachetului; citirile și scrierile ulterioare ar trebui să finalizeze împrumutul cât mai curând.

### `Ipv6View::should_keep`

Determină dacă pachetul este păstrat pe baza adresei de destinație. Echivalent cu `should_keep(pkt, cfg)` independent, care este doar o combinație de analizare și verificare.

### `Ipv6View::flow_hash`

Returnează hash-ul de flux, folosit pentru selectarea cozii și menținerea afinității de flux. Antetele extese nu generează eroare; doar porțiunea de porturi este tratată ca necitibilă.

### `FlowKey`

Identitatea fluxului împărtășită între GRO și mux. `FlowKey::new(src, dst)` construiește o cheie conținând doar perechea de adrese, din două adrese `u128`; `addr_hash` returnează hash-ul perechii de adrese, folosit pentru bucket-izarea cache-ului de fluxuri mux. Câmpurile sunt implementare internă și nu aparțin interfaței publice.

### `fill_l4_csum`

Completează suma de control pentru pachete TCP/UDP cu antet IPv6 de lungime fixă. Acceptă doar antete de strat de transport pe care acest crate le poate decoda complet; pentru alte protocoale sau pachete malformate, returnează `false`.

### `GroTable::coalesce`

Aggregatează pe loc și returnează numărul de combinări. `coalesce_with(batch, udp)` controlează dacă UDP este combinat; căile de transmitere care nu au negociat offload-ul de segmentare UDP trebuie să treacă `false`.

### `gso_split` / `gso_split_with`

Împarte superpachetul conform descriptorului și-l adaugă lotului de ieșire. Implicit se folosesc rezerve de 128/32 de octeți; pentru geometrii diferite promesse de coadă, se folosește `gso_split_with`.

### `GSO_SEG_MAX`

Limita de segmente generate într-o singură dezgherire a `gso_split`, fixată la 2048.

### `wire_ready`

Rescrie toate pachetele din lot care au GSO sau sumă de control de completat în pachete normale, gata de plasare. Fără pachete cu offload, costul este doar o verificare a descriptorului per pachet.

### Funcții auxiliare de sumă de control

- `inet_csum(data, initial)`: adună un segment de octeți, conform RFC 1071, într-o sumă inițială de 64 de biți furnizată de apelant.
- `csum_fold(acc)`: pliază acumulatorul de 64 de biți într-o sumă de 16 biți în complement de unu.
- `ipv6_pseudo_sum(src, dst, l4_len, proto)`: suma parțială a antetului pseudă IPv6.
- `compute_partial_csum(...)`: returnează o sămânță de sumă de control pe care dispozitivul de offload o poate continua direct.

### Constante de protocol

`IPV6_HDR_LEN` are valoarea 40; `PROTO_TCP`, `PROTO_UDP`, `PROTO_ICMPV6` sunt 6, 17, respectiv 58, utilizate pentru construirea pachetelor și pentru decizia de analizare.

### Funcții auxiliare de geometrie și filtrare

- `block_byte(headroom, tailroom, mtu)`: returnează numărul de octeți ai blocului de păcură corespunzător geometriei date; returnează `None` dacă nu se încapă.
- `block_cap(headroom, tailroom, mtu)`: returnează capacitatea de sarcină a blocului de păcură după deducerea rezervelor de antetură și coadă; returnează `None` dacă nu se încapă.
- `cfg_fits_block(headroom, tailroom, mtu)`: verifică dacă geometria de primire se încapă în cel mai mare bloc de păcură, având în cont antetul IPv6 de lungime fixă.
- `max_block_byte()`: limita blocului de păcură.
- `should_keep(pkt, cfg)`: analizează și determină dacă un pachet trebuie păstrat; `FilterCfg::strict()` elimină adresele de destinație link-local și multicast.

### Constructori de pachete de testare

Caracteristica `test-util` exportă `udp6`, `udp6_flow`, `tcp6` și `echo_swap`. Acestea generează pachete cu sume de control corecte, pentru a fi reutilizate de suitele de testare, exemple și benchmark-uri; nu intră în build-ul de release.

## Dependințe

- [itun_trait](https://crates.io/crates/itun_trait): contractul pentru pachete și loturi, `PktMeta` și `TunError`.
- [hio_buf](https://crates.io/crates/hio_buf): păcură de blocuri aliniate la pagină și trepte de dimensiuni.
- [ihash](https://crates.io/crates/ihash): hash de flux.

## Detalii evaluare performanță

${ ./bench/detail.md }
