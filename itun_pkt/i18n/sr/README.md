# itun_pkt

Bazine paketa, analiza zaglavlja, filtriranje buke, kontrolne sume i GRO/GSO motori za isključivo IPv6 virtuelne mrežne kartice.

Pozadina platforme koristi ga za primanje i slanje paketa, virtuelna mreža za enkapsulaciju i segmentaciju; obe strane dele istu bafer geometriju, čime se izbegava premušanje ili poništavanje opterećenja na toploj stazi.

Jednojezgreni memorijski bazen baziran na [hio_buf](https://crates.io/crates/hio_buf), sa dodelom u razredima po poravnatim stranicama.

## Procena performansi

${ ./bench.md }

## Ključne sposobnosti

### Bafer bez poništavanja

`PktPool` sužava `hio_buf::BufPool` na četiri razreda veličina koja paketi zahtevaju, a dodela se izvršava jednim pozivom `alloc_one`.

`PktBuf` beleži početak opterećenja, dužinu i inicijalizovani opseg `init_lo..init_hi`. Novi blokovi se ne poništavaju; granice se popunjavaju tek kada API mora da izloži neinicijalizovane bajtove kao `&[u8]`, tako da staza prima paketa ne generiše nikakav promet poništavanja.

Rezervacije za zaglavlje i rep su pokazivački ofseti: uredbe `push_head` / `pull_head`, `push_tail` / `pull_tail` ne premušavaju opterećenje, dok `spare_head_mut` i `spare_tail_mut` pišu direktno u rezervisane oblasti pre predaje.

Podrazumevana rezerva zaglavlja je 128 bajtova, repa 32 bajtova, a po seriji se predalokira 64 slotova. `block_byte` vraća veličinu bloka bazena u koju upada data geometrija, `block_cap` vraća kapacitet opterećenja tog bloka nakon odbijanja rezerva zaglavlja i repa, `cfg_fits_block` utvrđuje da li geometrija prima paketa stane u najveći blok bazena (uključujući fiksno IPv6 zaglavlje), a `max_block_byte` daje gornju granicu bloka bazena.

### Analiza i filtriranje

`Ipv6View::parse` obavlja jednu proveru granica na fiksnom IPv6 zaglavlju i isece pogled prema dužini opterećenja navedenoj u zaglavlju; vraća `None` ako verzija nije 6 ili ako navedena dužina premašuje bafer.

`flow_hash` hešira samo polja koja se ne menjaju po pojedinom paketu: oznaka toka, adrese izvora/destinacije, sledeće zaglavlje, kao i TCP/UDP/SCTP portovi odmah iza fiksno zaglavlja. Dužina opterećenja, klasa toka i broj skokova ne učestvuju, pa paketi različitih veličina iz istog toka padaju u istu red.

Čitanje portova podrazumeva da transportno zaglavlje odmah sledi fiksno zaglavlje; kada postoje proširena zaglavlja, `src_port` i `dst_port` vraćaju `None`, bez pretrage zaglavlja.

`should_keep` filtrira isključivo po adresi destinacije, jer ona određuje da li paket ide lokalnoj mašini. `FilterCfg::strict` baca i `fe80::/10` i `ff00::/8`; paketi koji nisu IPv6 uvek se bacaju.

### Identitet toka

`FlowKey` je identitet toka koji dele GRO i mux. `FlowKey::new(src, dst)` gradi ključ od para adresa korišćenjem dve `u128` adrese, `addr_hash` vraća heš para adresa, a mux keš toka ga koristi za izbor grupe. Polja pripadaju internoj implementaciji i ne ulaze u javni interfejs.

### Kontrolne sume

Implementacija kontrolne sume prema RFC 1071 sabira 32-bitne reči u native redosledu na 8 paralelnih `u64` akumulacionih kanala, pa se rezultat sklada u 16 bitova, čime se izbegavaju dugi lanci zavisnosti i olakšava automatska vektorizacija.

- `inet_csum` akumulira niz bajtova u početni total dat od pozivaoca.
- `ipv6_pseudo_sum` akumulira IPv6 lažno zaglavlje; `compute_partial_csum` vraća parcialni total koji offload uređaj može direktno da nastavi.
- `fill_l4_csum` prima TCP/UDP pakete sa fiksno IPv6 zaglavljem, ponišava polje kontrolne sume in situ i upisuje kompletnu vrednost; vraća `false` i ne menja paket kada je zaglavlje odsječeno, dužina kontradiktorna ili protokol nepodržan.
- Kada je rezultat 0, upisuje se `0xffff`, da bi se izbeglo da primilac nulu interpretira kao "kontrolna suma nije uključena".

### Agregacija prima

`GroTable::coalesce` u jednoj seriji linearno spaja segmente istog toka po 6-torki (uključujući `NetId`), zadržava originalni redosled preostalih paketa i vraća broj spojenih segmenata.

Spajaju se samo TCP ACK segmenti sa podacima; rukovanje, razbijanje veze i segmenti sa drugim flagovima ne učestvuju. UDP se podrazumevano ne spaja; `coalesce_with(batch, true)` ga aktivira, za staze slanja koje su pregovarale offload UDP segmenata.

Agregacija poštuje 16-bitni maksimum dužine opterećenja IPv6 i gornju granicu bloka bazena: kada se pređe limit, trenutna agregacija se završava, a sledeći segmenti postaju novo zaglavlje agregacije. Svaki izmenjeni agregat kontrolnu sumu transportnog sloja računa samo jednom, na kraju serije; nepromenjeni paketi zadržavaju originalnu kontrolnu sumu.

`UDP_GSO_SEG_MAX` je gornja granica segmenata koju kernel prihvata u jednom UDP GSO super-paketu (kod starijih kernela 64); staza slanja ne treba da je prekorači.

### Segmentacija slanja

`gso_split` seče TCP/UDP super-paket po `PktMeta::gso_size` i dodaje segmente na izlaznu seriju; poslednji segment uzima preostale bajtove; svaki segment nasleđuje `net_id` i `flow_hash` izvornog paketa i briše GSO deskriptor. `gso_split_with` omogućava da se za svaki segment navede rezerva zaglavlja i repa, kako red mogao da ispuni svoju geometrijsku obavezu.

`GSO_SEG_MAX` ograničava broj segmenata po jednom razvrtanju, čime se izbegava da veoma mali `gso_size` jedan paket pretvori u desetine hiljada alokacija. Super-paket sa nultim opterećenjem i dalje generiše jedan običan paket. TCP segmenti uvećavaju serijski broj, a `FIN`/`PSH` se zadržava samo u poslednjem segmentu; prvi segment zadržava `CWR`.

U slučaju neuspeha segmentacije, već dodati uvodni segmenti u izlaznu seriju i dalje postoje; pozivaoc mora da vrati ili odbaci seriju, jer se nepotpun proizvod ne sme izdati.

`wire_ready` preobraža celu seriju u oblik bez offload koji uređaj može direktno poslati: super-paketi se zamene segmentima u originalnom redosledu, a nedovršene kontrolne sume se dopune na mestu. Pakete koje nije moguće preobraziti uklanja se iz serije, umesto da cela serija ne uspe, jer svaki preostali paket mora biti spreman za izdavanje. Kada serija ne sadrži offload pakete, obavlja se samo jedna provera deskriptora po paketu, bez dodira sa podacima.

### Testni alati

`test-util` karakteristika obezbeđuje `udp6`, `udp6_flow`, `tcp6` alate za izradu paketa sa ispravnom kontrolnom sumom, kao i `echo_swap` koji zamenjuje adrese i portove i ponovo računa kontrolnu sumu; namenjen je deljenju testovima, primerima i referentnoj suiti.

## Korišćenje

Sledeći tok je u skladu sa `examples/pkt_pool.rs`: dodeli paket iz bazena, upiši IPv6/UDP opterećenje, analiziraj zaglavlje, pa dopuni kontrolnu sumu.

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
    let view = Ipv6View::parse(pkt.payload()).ok_or("Nije IPv6 paket")?;
    (view.flow_hash(), view.payload_len(), view.dst_port())
  };

  // Polje kontrolne sume je iz početka nula; fill_l4_csum ga dopunjuje na mestu.
  if !fill_l4_csum(pkt.payload_mut()) {
    return Err("Računanje kontrolne sume neuspešno".into());
  }
  println!(
    "flow_hash={flow_hash:#x}, payload_len={payload_len}, dst_port={dst_port:?}, headroom={}, tailroom={}",
    pkt.headroom(),
    pkt.tailroom()
  );
  Ok(())
}
```

## Interfejs

### `PktPool::alloc_one`

Odabira se najmanji dostupan razred veličine prema `headroom + tailroom + cap` i dodeljuje prazan paket. Kada su sva tri nula, sabiranje prelazi granicu ili nijedan razred ne može da primi, vraća se `NoSpace`. Razred može biti veći od zahteva; višak se uključuje u rezervu repa.

### `PktBuf::rx_buf_mut`

Vraća upisiv prozor od `head - prefix` do kraja bloka; bajtovi ostaju u stanju "možda neinicijalizovano". Pozadina stavlja jeziger čitača kernela direktno u ovaj prozor, bez prethodnog poništavanja.

### `PktBuf::commit_rx`

Nakon povratka poziva na primanje, stvarno upisanih `total` bajtova se predaje kao opterećenje, a početak se pomeri napred za `prefix`. Ovo je `unsafe` metod: kada se vrati `true`, kernel mora već inicijalizovao prvih `total` bajtova tog prozora.

### `PktBuf::put_payload`

Niz bajtova se dodaje u rep opterećenja, direktnim pisanjem u ciljnu oblast bez prethodnog poništavanja. Nedovoljno prostora vraća `false`, paket ostaje nepromenjen.

### `PktBatch`

`new` predalokira seriju slotova, `with_capacity` prilagođava kapacitet; `drain` i `drain_prefix` zadržavaju osnovni vektor i oslobađaju elemente; `retain` na mestu zadržava pakete koji ispunjavaju uslov. Serija isto implementira `TunBatch`, pa `alloc_one` može direktno da dodeljuje iz pripadajućeg bazena.

### `Ipv6View::parse`

Analizira fiksno IPv6 zaglavlje i proverava navedenu dužinu opterećenja. Povraćeni pogled pouzuava prefiks paketa; kasnija čitanja i pisanja treba rano da završe pouzuku.

### `Ipv6View::should_keep`

Po adresi destinacije odlučuje da li se zadržava. Ekivalentno je samostalnom `should_keep(pkt, cfg)`; to je samo kombinacija analize i procene.

### `Ipv6View::flow_hash`

Vraća heš toka, za izbor reda i održavanje afiniteta toka. Proširena zaglavlja ne daju grešku, samo se portovi tretiraju kao nepročitivi.

### `FlowKey`

Identitet toka koji dele GRO i mux. `FlowKey::new(src, dst)` gradi ključ od para adresa korišćenjem dve `u128` adrese, `addr_hash` vraća heš para adresa, a mux keš toka ga koristi za raspodelu u korpe. Polja pripadaju internoj implementaciji i ne ulaze u javni interfejs.

### `fill_l4_csum`

Popuni kontrolnu sumu za TCP/UDP pakete sa fiksno IPv6 zaglavljem. Prihvaća samo transportna zaglavlja koja ovaj crate može u potpunosti da dekoduje; drugi protokoli ili deformisani paketi vraćaju `false`.

### `GroTable::coalesce`

Spaja in situ i vraća broj spojenih. `coalesce_with(batch, udp)` kontališe da li se spaja UDP; staza slanja koja nije pregovarala offload UDP segmenata treba da prođe `false`.

### `gso_split` / `gso_split_with`

Seče super-paket po deskriptoru i dodaje na izlaznu seriju. Podrazumevano koristi 128/32 bajta rezerve; kada red obezbeđuje drugu geometriju, koristi se `gso_split_with`.

### `GSO_SEG_MAX`

Gornja granica segmenata po jednom razvrtanju `gso_split`, fiksno 2048.

### `wire_ready`

Sve pakete u seriji koji imaju GSO ili nedovršenu kontrolnu sumu preobrazuje u obične pakete spremne za direktno izdavanje. Kada nema offload paketa, trošak je samo jedna provera deskriptora po paketu.

### Pomoćne funkcije kontrolnih suma

- `inet_csum(data, initial)`: akumulira niz bajtova prema RFC 1071 u 64-bitni početni total pozivaoca.
- `csum_fold(acc)`: sklada 64-bitni akumulator u 16-bitni komplement u jedinicama.
- `ipv6_pseudo_sum(src, dst, l4_len, proto)`: parcialni total IPv6 lažnog zaglavlja.
- `compute_partial_csum(...)`: vraća seme kontrolne sume koje offload uređaj može direktno da nastavi.

### Protokolne konstante

`IPV6_HDR_LEN` iznosi 40; `PROTO_TCP`, `PROTO_UDP`, `PROTO_ICMPV6` su 6, 17, 58, za izradu paketa i procenu analize.

### Pomoćne funkcije geometrije i filtriranja

- `block_byte(headroom, tailroom, mtu)`: vraća broj bajtova bloka bazena u koji upada data geometrija; kada ne stane, vraća `None`.
- `block_cap(headroom, tailroom, mtu)`: vraća kapacitet opterećenja tog bloka nakon odbijanja rezerva zaglavlja i repa; kada ne stane, vraća `None`.
- `cfg_fits_block(headroom, tailroom, mtu)`: utvrđuje da li geometrija prima paketa stane u najveći blok bazena, već uključujući fiksno IPv6 zaglavlje.
- `max_block_byte()`: gornja granica bloka bazena.
- `should_keep(pkt, cfg)`: analizira i utvrđuje da li se paket treba zadržati; `FilterCfg::strict()` baca link-local i multicast adrese destinacije.

### Testni alati za izradu paketa

`test-util` karakteristika izvozi `udp6`, `udp6_flow`, `tcp6` i `echo_swap`. Oni generišu pakete sa ispravnom kontrolnom sumom, za dijeljenje testovima, primerima i referentnoj suiti; ne ulaze u prodajnu izgradnju.

## Zavisnosti

- [itun_trait](https://crates.io/crates/itun_trait): ugovor za pakete i serije, `PktMeta` i `TunError`.
- [hio_buf](https://crates.io/crates/hio_buf): poravnan po stranicama blok bazen i razredi veličina.
- [ihash](https://crates.io/crates/ihash): heš toka.

## Detalji procene performansi

${ ./bench/detail.md }
