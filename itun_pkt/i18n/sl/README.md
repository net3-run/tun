# itun_pkt

Paketna skupnost, razčlanjanje glavic, filtriranje šuma, kontrolne vsote in GRO/GSO jedro za izključno IPv6 virtualno mrežno kartico.

Platformsko ozadje ga uporablja za prenos sprejetih in poslanih paketov, virtualna mreža pa za izvedbo zapakovanja in segmentacije; obe strani delita isto geometrijo vmesniških pomnilniških blokov, da se izogneta premikanju ali ničljenju obremenitve na vroči poti.

Jedrska pomnilniška skupnost, temelječa na [hio_buf](https://crates.io/crates/hio_buf), z razdeljevanjem v velikostnih razredih po blokih, poravnanih na mejah strani.

## Ocena zmogljivosti

${ ./bench.md }

## Ključne zmožnosti

### Vmesniki brez ničljenja

`PktPool` zoži `hio_buf::BufPool` na štiri velikostne razrede, potrebne za pakete, in s klicem `alloc_one` dokonča pridobivanje.

`PktBuf` beleži začetek obremenitve, dolžino in inicializirano območje `init_lo..init_hi`. Novi bloki se ne ničlejo; le ko API mora razkriti neinicializirane bajte kot `&[u8]`, se ustrezne meje dopolnijo, zato pot sprejema paketov ne generira ničljenja.

Rezerviran prostor za glavo in rep je pomik kazalca: urejanje s `push_head` / `pull_head` in `push_tail` / `pull_tail` ne premika obremenitve, `spare_head_mut` in `spare_tail_mut` pa neposredno pišeta v rezervirano območje pred oddajo.

Privzeto je 128 bajtov rezerviranega prostora za glavo in 32 za rep, s preklicem 64 slotov. `block_byte` vrne velikost bloka skupnosti, v katero ustreza podana geometrija, `block_cap` vrne zmogljivost obremenitve istega bloka po odbitku rezervacij za glavo in rep, `cfg_fits_block` preverja, ali geometrija sprejema ustreza v največji blok skupnosti (vključno s stalno glavo IPv6), `max_block_byte` pa vrne zgornjo mejo bloka skupnosti.

### Razčlanjanje in filtriranje

`Ipv6View::parse` opravi en preverjanje mej na stalni glavi IPv6 in po dolžini obremenitve, opredeljeni v glavi, odreže pogled; če različica ni 6 ali opredeljena dolžina preseže vmesnik, vrne `None`.

`flow_hash` hašira le polja, ki se ne spreminjajo od paketa do paketa: oznako pretoka, izvorne in ciljne naslove, naslednjo glavo ter vrata TCP/UDP/SCTP, ki neposredno sledijo stalni glavi. Dolžina obremenitve, razred prometa in število skokov se ne upoštevajo, zato paketi različnih velikosti istega pretoka pristanejo v isti vrsti.

Branje vrat zahteva, da prenosna glava neposredno sledi stalni glavi; ko so prisotne razširjene glave, `src_port` in `dst_port` vrneta `None`, brez hoje po glavicah.

`should_keep` filtrira izključno po ciljnem naslovu, ker ciljni naslov določa, ali je paket namenjen temu stroju. `FilterCfg::strict` zavrže tako `fe80::/10` kot `ff00::/8`; paketi, ki niso IPv6, se vedno zavrnejo.

### Identiteta pretoka

`FlowKey` je identiteta pretoka, skupna za GRO in multiplex. `FlowKey::new(src, dst)` s parom `u128` naslova sestavi ključ, ki vsebuje samo par naslovov, `addr_hash` vrne haš para naslovov, ki ga predpomnilnik pretokov multiplex uporablja za izbiro skupine. Polja so notranja implementacija in niso del javnega vmesnika.

### Kontrolna vsota

Implementacija kontrolne vsote po RFC 1071 sešteva 32-bitne besede v rodnem zaporedju na 8 vzporednih `u64` akumulacijskih kanalih in nato zaviže v 16-bitno vrednost, s čimer se izognemo dolgim odvisnostnim verigam in omogočimo samodejno vektorizacijo.

- `inet_csum` prišteje blok bajtov k začetni vsoti, ki jo napolni kličalec.
- `ipv6_pseudo_sum` sešteje lažno glavo IPv6; `compute_partial_csum` vrne delno vsoto, ki jo lahko offload naprava neposredno nadaljuje.
- `fill_l4_csum` sprejme TCP/UDP paket s stalno glavo IPv6, na mestu poniči polje kontrolne vsote in vpiše končno vrednost; če je glava odreznjena, dolžinska polja so si nasprotna ali protokol ni podprt, vrne `false` in ne spremeni paketa.
- Ko je izračun 0, se vpiše `0xffff`, da prejemnik ničelnega polja ne razlaga kot »kontrolna vsota ni omogočena«.

### Agregacija sprejema

`GroTable::coalesce` v enem preklicu po šestici elementov (vključno z `NetId`) linearno združi segmente istega pretoka, ohrani izvorni vrstni red preživetih paketov in vrne število združenih.

Združijo se samo TCP ACK segmenti z obremenitvijo; ročno povezovanje, razvezovanje in segmenti z drugimi zastavicami se ne vključujejo. UDP se privzeto ne združuje; omogoči se le s `coalesce_with(batch, true)`, namenjeno pošiljatalni poti z dogovorjenim offloadom UDP segmentacije.

Agregacija upošteva omejitev 16-bitne dolžine obremenitve IPv6 in zgornjo mejo bloka skupnosti: ob prekoračitvi se trenutna agregacija zaključi, kasnejši segmenti pa postanejo novi vršni agregati. Vsak spremenjen agregat se preračuna le enkrat, ob koncu preklica, nespremenjeni paketi pa ohranijo prvotno kontrolno vsoto.

`UDP_GSO_SEG_MAX` je zgornja meja števila segmentov, ki jedro sprejme v posameznem UDP GSO superpaketu (v starejših jedrih 64); pošiljatelna agregacija ji ne sme prekoračiti.

### Pošiljatelna segmentacija

`gso_split` razdeli TCP/UDP superpaket po `PktMeta::gso_size` in ga doda izhodnemu preklicu; zadnji segment dobi preostale bajte. Vsak segment podeduje `net_id` in `flow_hash` izvirnega paketa in počisti GSO deskriptor. `gso_split_with` omogoča določitev rezerviranega prostora za glavo in rep za vsak segment, da vrsta lahko izpolni svojo geometrijsko obljubo.

`GSO_SEG_MAX` omejuje število segmentov v eni razširitvi, da prepreči, da bi zelo majhen `gso_size` en paket razširil v deset tisoč pridobitev. Superpaket brez obremenitve še vedno ustvari en običajen paket. TCP segmentacija poveča zaporedno število in samo zadnji segment ohrani `FIN`/`PSH`; prvi ohrani `CWR`.

Ob neuspehi segmentacije vodilni segmenti, ki so bili že dodani v izhodni preklic, še vedno obstajajo; kličalec mora preklic ali zavrniti ta preklic – nepopolnega ne sme oddati.

`wire_ready` celoten preklic pretvori v obliko, ki jo lahko naprava brez offloada neposredno odda: superpaketi se v prvotnem vrstnem redu nadomesti z segmenti, zaostale kontrolne vsote se izvedejo na mestu. Paketi, ki se ne dajo pretvoriti, se iz preklica odstranijo, namesto da bi se celoten krog sproval, saj mora vsak preostali paket biti oddat takoj. Če preklic ne vsebuje offload paketov, se izvede le eno preverjanje deskriptorja na paket, podatki pa ostanejo nedotaknjeni.

### Testna orodja

Značilnost `test-util` ponuja paketovalce `udp6`, `udp6_flow`, `tcp6` s pravilno kontrolno vsoto ter `echo_swap`, ki zamenja naslove in vrte ter preračuna kontrolno vsoto, za skupno uporabo v testih, primerih in merilnih naborih.

## Uporaba

Spodnji postopek se ujema z `examples/pkt_pool.rs`: iz skupnosti pridobimo paket, vpišemo obremenitev IPv6/UDP, razčlanimo glavo, nato dopolnimo kontrolno vsoto.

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
    let view = Ipv6View::parse(pkt.payload()).ok_or("ni IPv6 paket")?;
    (view.flow_hash(), view.payload_len(), view.dst_port())
  };

  // Polje kontrolne vsote je prvotno ničlo; fill_l4_csum ga na mestu dopolni.
  if !fill_l4_csum(pkt.payload_mut()) {
    return Err("Izračun kontrolne vsote ni uspel".into());
  }
  println!(
    "flow_hash={flow_hash:#x}, payload_len={payload_len}, dst_port={dst_port:?}, headroom={}, tailroom={}",
    pkt.headroom(),
    pkt.tailroom()
  );
  Ok(())
}
```

## Vmesnik

### `PktPool::alloc_one`

Po `headroom + tailroom + cap` izbere najmanjši uporaben velikostni razred in dodeli prazen paket. Ko so vsa trija nič, seštevanje preide ali noben razred ne ustreza, vrne `NoSpace`. Razred je lahko večji od zahtevanega; preveč se združi v rezervo za rep.

### `PktBuf::rx_buf_mut`

Vrne zapisen okno od `head - prefix` do konca bloka; bajti ostanejo v stanju »morda neinicializirani«. Ozadje jedro neposredno vstavi kazalec za branje v to okno, ne da bi ga prej ničlilo.

### `PktBuf::commit_rx`

Po vrnitvi klica sprejema se dejansko vpisanih `total` bajtov odda kot obremenitev in začetna točka se pomakne za `prefix`. To je `unsafe` metoda: ko vrne `true`, mora jedro že inicializirati prvih `total` bajtov tega okna.

### `PktBuf::put_payload`

Blok bajtov se doda na konec obremenitve in neposredno vpiše v ciljno območje, brez predhodnega ničljenja. Ko ni dovolj prostora, vrne `false`, paket pa ostane nespremenjen.

### `PktBatch`

`new` predhrani en preklic slotov, `with_capacity` privzadobi kapaciteto; `drain` in `drain_prefix` ohranita osnovni vektor, elemente pa izpraznita; `retain` na mestu ohrani pakete, ki izpolnijo pogoj. Preklic hkrati izpolnjuje `TunBatch`, zato `alloc_one` lahko neposredno pridobiva iz matične skupnosti.

### `Ipv6View::parse`

Razčlani stalno glavo IPv6 in preveri opredeljeno dolžino obremenitve. Vrnjeni pogled sposodi prefiks paketa; poznejše branje in pisanje naj hitro končata sposodbo.

### `Ipv6View::should_keep`

Po namenski naslovu odloči, ali se paket ohrani. Je enak neodvisni funkciji `should_keep(pkt, cfg)`, ki je le kombinacija razčlanjanja in preverjanja.

### `Ipv6View::flow_hash`

Vrne haš pretoka, ki se uporablja za izbiro vrste in vzdrževanje afinitete pretoka. Razširjene glave ne sprožijo napake; del z vrati se obravnava kot neberljiv.

### `FlowKey`

Identiteta pretoka, skupna za GRO in multiplex. `FlowKey::new(src, dst)` s parom `u128` naslova sestavi ključ, ki vsebuje samo par naslovov, `addr_hash` vrne haš para naslovov, ki ga predpomnilnik pretokov multiplex uporablja za razvrščanje. Polja so notranja implementacija in niso del javnega vmesnika.

### `fill_l4_csum`

Za paket s stalno glavo IPv6, TCP/UDP, dopolni kontrolno vsoto. Sprejme samo prenosno glavo, ki jo ta crate lahko popolnoma razčlani; drugi protokoli ali nepravilni paketi vrnejo `false`.

### `GroTable::coalesce`

Na mestu združi in vrne število združenih. `coalesce_with(batch, udp)` določa, ali se združuje UDP; pošiljatelna pot brez dogovorjenega offloada za UDP segmentacijo mora prenesti `false`.

### `gso_split` / `gso_split_with`

Razdeli superpaketi po deskriptorju in doda v izhodni preklic. Privzeto uporablja 128/32 bajtov rezervacije; ko vrsta obljubi drugo geometrijo, uporabi `gso_split_with`.

### `GSO_SEG_MAX`

Zgornja meja števila segmentov v eni razširitvi `gso_split`, fiksno 2048.

### `wire_ready`

Vse pakete s GSO ali zaostalo kontrolno vsoto v preklicu pretvori v običajne pakete, ki se lahko takoj odda. Ko ni offload paketov, strošek znaša le eno preverjanje deskriptorja na paket.

### Pomožne funkcije za kontrolno vsoto

- `inet_csum(data, initial)`: blok bajtov po RFC 1071 prišteje k 64-bitni začetni vsoti kličalca.
- `csum_fold(acc)`: 64-bitni akumulator zaviže v 16-bitno vsoto v enododatni predstavitvi.
- `ipv6_pseudo_sum(src, dst, l4_len, proto)`: delna vsota lažne glave IPv6.
- `compute_partial_csum(...)`: vrne seme kontrolne vsote, ki jo lahko offload naprava neposredno nadaljuje.

### Protokolske konstante

`IPV6_HDR_LEN` je 40; `PROTO_TCP`, `PROTO_UDP`, `PROTO_ICMPV6` so oziroma 6, 17, 58, za uporabo pri gradnji in razčlanjanju.

### Pomožne funkcije za geometrijo in filtriranje

- `block_byte(headroom, tailroom, mtu)`: vrne število bajtov bloka skupnosti, ki ustreza tej geometriji; če ne ustreza, vrne `None`.
- `block_cap(headroom, tailroom, mtu)`: vrne zmogljivost obremenitve tega bloka skupnosti po odbitku rezervacij za glavo in rep; če ne ustreza, vrne `None`.
- `cfg_fits_block(headroom, tailroom, mtu)`: preveri, ali geometrija sprejema ustreza v največji blok skupnosti, stalna glava IPv6 je že upoštevana.
- `max_block_byte()`: zgornja meja bloka skupnosti.
- `should_keep(pkt, cfg)`: razčlani paket in odloči, ali se ohrani; `FilterCfg::strict()` zavrne link-local in multicast namenske naslove.

### Testni paketovalci

Značilnost `test-util` izvozi `udp6`, `udp6_flow`, `tcp6` in `echo_swap`. Ustvarijo pakete s pravilno kontrolno vsoto, za ponovno uporabo v testih, primerih in merilnih naborih; v izdajalne gradnje ne vstopajo.

## Odvisnosti

- [itun_trait](https://crates.io/crates/itun_trait): pogodba za pakete in preklice, `PktMeta` in `TunError`.
- [hio_buf](https://crates.io/crates/hio_buf): skupnost blokov, poravnanih na mejah strani, in velikostni razredi.
- [ihash](https://crates.io/crates/ihash): haš pretoka.

## Podroben pregled ocene zmogljivosti

${ ./bench/detail.md }
