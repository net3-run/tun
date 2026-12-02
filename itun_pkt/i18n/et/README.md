# itun_pkt

Pakettide pool, peade dekodeerimine, mürasfiltratsioon, kontrollsummad ja GRO/GSO mootor, suunatud puhtalt IPv6 virtuaalsetele võrgukaartidele.

Platformi tagakontor kasutab seda pakkide vastuvõtu ja edastamise korraldamiseks, virtuaalne võrk kasutab seda enkapsuleerimise ja segmenteerimise jaoks; mõlemad pooled jagavad sama puufrihmeetriat, vältides koormuse liigutamist või nullimist kuumal teel.

Ühekärelise tuuma mälupool, põhineb [hio_buf](https://crates.io/crates/hio_buf) kaal, jaotab lehega joondatud blokke suurusklassideks.

## Soorituse hindamine

${ ./bench.md }

## Põhiomadused

### Nullimata puferid

`PktPool` kitsendab `hio_buf::BufPool` neli paketti vajalikku suurusklassi; ühe `alloc_one` kutsuga sooritatakse taotlus.

`PktBuf` registreerib koormuse alguse, pikkuse ja initialiseeritud vahemiku `init_lo..init_hi`. Uue blokki ei nullita; vastavaid piire täidetakse ainult siis, kui API peab mitteinitialiseeritud baetid avaldama kui `&[u8]`, nii et pakkide vastuvõtuteel ei teki ühtegi nullimise liiku.

Pea- ja sabareserv on mõlemad näitaja nihked: `push_head` / `pull_head` ja `push_tail` / `pull_tail` muudatused ei liiguta koormust, `spare_head_mut` ja `spare_tail_mut` kirjutavad reservi otse enne edastamist.

Vaikimisi peareserv on 128 baiti, sabareserv 32 baiti; partiile eraldatakse ette 64 kohta. `block_byte` tagastab antud geomeetria jaoks asuvalt poolbloki suuruse, `block_cap` tagastab sama bloki koormusmahtu pärast pea- ja sabareservi lahutamist, `cfg_fits_block` kontrollib, kas pakkide vastuvõtu geomeetria mahub suurimasse poolblokki (sh IPv6 fikse pikkusega pea), `max_block_byte` näitab poolbloki ülempiiri.

### Dekodeerimine ja filtreerimine

`Ipv6View::parse` teeb fikse pikkusega IPv6 peale ühe piirikontrolli ja lõikab vaate pea deklaratsiooni kohaselt; kui versioon ei ole 6 või deklaratsiooniline pikkus ületab puferit, tagastatakse `None`.

`flow_hash` loob mürisande ainult väljadest, mis ei muutu üksiku paketti järgi: voo silt, allikas/määrus aadressid, järgmine pea ning kohe fikse pikkusega peale järgnevad TCP/UDP/SCTP pordid. Koormuse pikkus, liiklusklass ja hüpped ei osale, seega sama voo erineva suurusega pakkid satuvad samasse järjekorda.

Pordi lugemine eeldab, et transpordikihi pea asub kohe fikse pikkusega peale; laiendipeaga puhul tagastavad `src_port` ja `dst_port` väärtuse `None` ilma peade läbivaatamiseta.

`should_keep` filtreerib ainult määrus-aadressi järgi, sest määrus-aadress määrab, kas pakett saadetakse sellele masinale. `FilterCfg::strict` viskab välja nii `fe80::/10` kui ka `ff00::/8`; mitte-IPv6 pakkid visatakse alati välja.

### Voo ident

`FlowKey` on voo ident, mida jagavad GRO ja mux. `FlowKey::new(src, dst)` loob kahe `u128` aadressi põhjal võtme, mis sisaldab ainult aadressipaari; `addr_hash` tagastab aadressipaari mürisande, mida mux voo vahemälu kasutab grupi valimisel. Väljad kuuluvad sisemisse teostusse ja ei ole avaliku liidese osa.

### Kontrollsummad

Kontrollsumma teostus summeerib RFC 1071 alusel native bitijärjestusega 32-bitsi sõnu 8 paralleelsel `u64` kumuleerimiskanali abil ja foldib tulemuse 16 bitti, vältides pikki sõltuvusahelaid ja hõlbustades automaatset vektoriiseerimist.

- `inet_csum` kumuleerib baetidühisuse kutseandja poolt esitatud algsummani.
- `ipv6_pseudo_sum` kumuleerib IPv6 pseudopea; `compute_partial_csum` tagastab osasumma, mida offload-seadmeid saab otse jätkata.
- `fill_l4_csum` aktsepteerib fikse pikkusega IPv6 TCP/UDP pakette, nullib kontrollsumma välja kohapeal ja kirjutab tervikliku väärtuse; kui pea on kärbitud, pikkusväljal on vastuolu või protokoli ei toeta, tagastatakse `false` ja pakett jääb muutumatuks.
- Kui arvutusandmus on 0, kirjutatakse `0xffff`, et vastaspool ei interpreteeri nullvälja kui „kontrollsumma pole kasutusel".

### Vastuvõtu agregatsioon

`GroTable::coalesce` liidab ühes partiis lineaarselt sama voo segmente 6-komponendilise võtmega (sh `NetId`), säilitades elavate pakkide algse järjestuse ja tagastades kokku pandud arv.

Liidetakse ainult TCP ACK segmendid andmetega; käepigistuse, lõikuse ja teiste lippudega segmendid ei osale. UDP ei liideta vaikimisi; `coalesce_with(batch, true)` aktiveerib selle, et kasutada juba kokkulepitud UDP segmenteerimise offloadi saatmisel.

Agregatsioon järgib IPv6 16-bitsise koormuse pikkuse ülempiiri ja poolblokki ülempiiri: piiri ületamisel lõpetatakse jooksev agregatsioon ja järgmised segmendid saavad uue agregatsiooni pea. Iga muudetud agregatsiooni transpordikihi kontrollsumma arvutatakse üle ainult üks kord partii lõpus; muutmata pakkid säilitavad algse kontrollsumma.

`UDP_GSO_SEG_MAX` on kerneli poolt ühes UDP GSO superpakkis vastu võetavate segmentide ülempiir (vanemates kernelites on see 64); saatmise agregatsioon ei tohiks seda ületada.

### Saatmise segmenteerimine

`gso_split` lõikab TCP/UDP superpaki `PktMeta::gso_size` järgi ja lisab väljundpartisse, viimane segment võtab järelejäänud baetid; iga segment pärib allikapaketti `net_id` ja `flow_hash` ning kustutab GSO-deskriptori. `gso_split_with` võimaldab määrata iga segmenti pea- ja sabareservi, et järjekorrad saaksid täita oma geomeetria kohustust.

`GSO_SEG_MAX` piirab üheks lahti pakkimiseks saadavate segmentide arvu, et vältida väga väikese `gso_size` korral ühe paketi muundumist kümnetesse tuhandetesse eraldustesse. Nullkoormusega superpakk tootab siiski ühe tavalise paketi. TCP segmenteerimine suurendab järjestusnumbrit ja säilitab `FIN`/`PSH` ainult viimasel segmendil; esimesel segmendil säilitatakse `CWR`.

Kui segmenteerimine ebaõnnestub, on väljundpartisse juba lisatud esimesed segmendid endiselt olemas; kutseandja peab tagasi võtma või viskama välja selle partii, et mitte pooleliolevat toodet live'i lasta.

`wire_ready` muundab kogu partii otse edastamiseks ilma offload-seadmeteta: superpakkid asendatakse originaalses järjekorras segmentidega, ootavad kontrollsummad täidetakse kohapeal. Mittemuundatavad pakkid eemaldatakse partiist, mitte ei lülitata kogu käike välja, sest igale järelejäänud pakkile peab olema võimalik otse live'i lasta. Kui partiis ei ole offload-pakkid, tehakse ainult üks deskriptori kontroll ilma andmeid puudutamata.

### Testivahendid

`test-util` omadus pakub korrektse kontrollsumma `udp6`, `udp6_flow` ja `tcp6` pakkijad ning aadresside ja portide vahetamist ja kontrollsumma uuesti arvutamist teostavat `echo_swap`, jagatud testide, näidete ja baasiline kella jaoks.

## Kasutamine

Järgnev vool on `examples/pkt_pool.rs`-ga ühilduv: poolist eraldatakse üks pakett, kirjutatakse IPv6/UDP koormus, dekodeeritakse pea ja täidetakse kontrollsumma.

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
    let view = Ipv6View::parse(pkt.payload()).ok_or("Ei ole IPv6 pakett")?;
    (view.flow_hash(), view.payload_len(), view.dst_port())
  };

  // Kontrollsumma väli on alguses null; fill_l4_csum täidab selle kohapeal.
  if !fill_l4_csum(pkt.payload_mut()) {
    return Err("Kontrollsumma arvutus ebaõnnestus".into());
  }
  println!(
    "flow_hash={flow_hash:#x}, payload_len={payload_len}, dst_port={dst_port:?}, headroom={}, tailroom={}",
    pkt.headroom(),
    pkt.tailroom()
  );
  Ok(())
}
```

## Liides

### `PktPool::alloc_one`

`headroom + tailroom + cap` põhjal valitakse väikseim sobiv suurusklass ja eraldatakse tühi pakett. Kui kõik kolm on null, lisandus overflows või ei leia piisavat klassi, tagastatakse `NoSpace`. Suurusklass võib olla suurem kui taotlus, jääk liidetakse sabareservi.

### `PktBuf::rx_buf_mut`

Tagastatakse kirjutatav aken `head - prefix` asukohast blokki lõpuni; baetid säilivad „võib olla mitteinitialiseeritud" olekus. Tagakontor paneb kerneli lugemisnäidja otse sellesse akna, ilma ette nullimiseta.

### `PktBuf::commit_rx`

Pärast vastuvõtukuulutuse tagasitulemist kinnitatakse tegelikult kirjutatud `total` baiti koormusena ja nihutatakse alguspunkti `prefix` võrra edasi. See on `unsafe` meetod: kui tagastatakse `true`, peab kernel olema juba initialiseerinud selle akna esimesed `total` baeti.

### `PktBuf::put_payload`

Lisab baetidühisuse koormuse sabale, kirjutab otse sihtalale ilma ette nullimiseta. Kui ruumi ei jätku, tagastatakse `false` ja pakett jääb muutumatuks.

### `PktBatch`

`new` pre-eraldab ühe partii kohad, `with_capacity` kohandab mahtu; `drain` ja `drain_prefix` säilitavad alusvektori, tühjendavad elemente; `retain` säilitab kohapeal tingimusele vastavad pakkid. Partei rakendab sama `TunBatch`, seega `alloc_one` saab otse oma poolist eraldada.

### `Ipv6View::parse`

Dekodeerib fikse pikkusega IPv6 peaga ja kontrollib deklareeritud koormuse pikkuse. Tagastatud vaene laenan paketti eelist; järgnev lugemine ja kirjutamine peaksid laenu võimalikult varahult lõpetama.

### `Ipv6View::should_keep`

Määrab määrus-aadressi järgi, kas pakett säilitada. Võrdne iseseisva `should_keep(pkt, cfg)`-ga; viimane on lihtsalt dekodeerimise ja otsuse kombinatsioon.

### `Ipv6View::flow_hash`

Tagastab voo mürisande, mida kasutatakse järjekorra valimisel ja voo afiinsuse säilitamisel. Laiendipead ei teki vigu; pordiosad käsitletakse lihtsalt loetamatutena.

### `FlowKey`

Voo ident, mida jagavad GRO ja mux. `FlowKey::new(src, dst)` loob kahe `u128` aadressi põhjal võtme, mis sisaldab ainult aadressipaari; `addr_hash` tagastab aadressipaari mürisande, mida mux voo vahemälu kasutab trükikasti. Väljad on sisemine teostus ja ei kuulu avalikku liidesse.

### `fill_l4_csum`

Täidab fikse pikkusega IPv6 TCP/UDP pakkide kontrollsumma. Aktsepteerib ainult transpordikihi pead, mida see crate suutab täielikult dekodeerida; teiste protokollide või vea pakkide puhul tagastatakse `false`.

### `GroTable::coalesce`

Liidab kohapeal ja tagastab kokku pandud arv. `coalesce_with(batch, udp)` määrab, kas UDP liidetakse; saatmisteel, kus UDP segmenteerimise offload pole kokkulepitud, tuleb edastada `false`.

### `gso_split` / `gso_split_with`

Lõikab deskriptori järgi superpaketti ja lisab väljundpartisse. Vaikimisi kasutatakse 128/32 baiti reservesid; kui järjekord on lubanud teist geomeetriat, kasutatakse `gso_split_with`.

### `GSO_SEG_MAX`

Ühe `gso_split` käigu segmentide ülempiir, fikseeritud väärtus 2048.

### `wire_ready`

Kirjutab ümber kogu partiis olevad GSO või täitmata kontrollsumma pakkid otse live'ile saadavateks tavalisteks pakkideks. Kui offload-pakkid puuduvad, on kulu ainult üks deskriptori kontroll paketti kohta.

### Kontrollsumma abifunktsioonid

- `inet_csum(data, initial)`: kumuleerib baetidühisuse RFC 1071 alusel kutseandja 64-bitsise algsummani.
- `csum_fold(acc)`: foldib 64-bitsise kumuleerija 16-bitsiseks esimese komplementi summaks.
- `ipv6_pseudo_sum(src, dst, l4_len, proto)`: IPv6 pseudopea osasumma.
- `compute_partial_csum(...)`: tagastab kontrollsumma seemne, mida offload-seadmeid saab otse jätkata.

### Protokollikonstanid

`IPV6_HDR_LEN` on 40; `PROTO_TCP`, `PROTO_UDP` ja `PROTO_ICMPV6` on vastavalt 6, 17 ja 58, mõeldud pakkide konstrueerimiseks ja dekodeerimiseks otsuste tegemiseks.

### Geomeetria ja filtreerimise abifunktsioonid

- `block_byte(headroom, tailroom, mtu)`: tagastab selle geomeetria jaoks asuvalt poolbloki baetide arvu; kui ei mahu, tagastatakse `None`.
- `block_cap(headroom, tailroom, mtu)`: tagastab selle poolbloki koormusmahtu pärast pea- ja sabareservi lahutamist; kui ei mahu, tagastatakse `None`.
- `cfg_fits_block(headroom, tailroom, mtu)`: kontrollib, kas pakkide vastuvõtu geomeetria mahub suurimasse poolblokki, kus IPv6 fikse pikkusega pea on juba arvestatud.
- `max_block_byte()`: poolbloki ülempiir.
- `should_keep(pkt, cfg)`: dekodeerib ja otsustab, kas pakett peaks säilima; `FilterCfg::strict()` viskab välja linguslokaalsete ja grupisaadete määrus-aadressid.

### Testipakkijad

`test-util` omadus ekspordib `udp6`, `udp6_flow`, `tcp6` ja `echo_swap`. Nad toodavad korrektse kontrollsumma pakkid, jagatud testide, näidete ja baasiline kella jaoks; ei kuulu avalikus ehituses.

## Sõltuvused

- [itun_trait](https://crates.io/crates/itun_trait): pakkide ja partii leping, `PktMeta` ja `TunError`.
- [hio_buf](https://crates.io/crates/hio_buf): lehega joondatud blokkide pool ja suurusklassid.
- [ihash](https://crates.io/crates/ihash): voo mürisane.

## Soorituse hindamise üksikasjad

${ ./bench/detail.md }
