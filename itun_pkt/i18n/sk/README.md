# itun_pkt

Pool paketov, analýza hlávok, filtrovanie šumu, kontrolné súčty a GRO/GSO engine pre čistú IPv6 virtuálnu sieťovú kartu.

Zadné časti platformy používajú na prenos prijatých a odoslaných paketov, virtuálne siete na enkapsuláciu a segmentáciu; obe strany zdieľajú rovnakú geometriu buffrov, čím sa vyhýbajú presúvaniu alebo nulovaniu payloadu na kritických cestách.

Jadrová pamäťová pool založená na [hio_buf](https://crates.io/crates/hio_buf), priradzovanie v stránkovovo zarovnaných blokoch podľa veľkostných tried.

## Vyhodnotenie výkonu

${ ./bench.md }

## Kľúčové vlastnosti

### Buffre bez nulovania

`PktPool` zúži `hio_buf::BufPool` na štyri veľkostné triedy, ktoré pakety potrebujú; jedno volanie `alloc_one` dokončí pridelenie.

`PktBuf` eviduje začiatok, dĺžku payloadu a inicializovaný interval `init_lo..init_hi`. Nové bloky sa nenulujú; príslušné hranice sa doplnia iba vtedy, keď API musí odhaliť neinicializované bajty ako `&[u8]`, takže cesta prijímania paketov nevytvorí žiadnu nulovaciu záťaž.

Rezervy hlavy aj chvosta sú len ukazateľové posuny: edície `push_head` / `pull_head`, `push_tail` / `pull_tail` nepresúvajú payload; `spare_head_mut` a `spare_tail_mut` zapisujú priamo do rezervných oblastí pred commitom.

Štandardná rezerva hlavy je 128 bajtov, chvosta 32 bajtov; jeden batch predalokuje 64 slotov. `block_byte` vráti veľkosť pool bloku pre danú geometriu, `block_cap` vráti kapacitu payloadu toho istého bloku po odpočte rezerv hlavy a chvosta, `cfg_fits_block` overí, či geometria prijímania zmestí do najväčšieho pool bloku (vrátane pevnej hlavy IPv6), `max_block_byte` vráti hornú hranicu pool bloku.

### Analýza a filtrovanie

`Ipv6View::parse` prevedie jednu kontrolu hraníc pevnej hlavy IPv6 a oreže view podľa dĺžky payloadu deklarovaného v hlave; ak verzia nie je 6 alebo deklaratívna dĺžka presiahne buffer, vráti `None`.

`flow_hash` hashuje iba poľa, ktoré sa v rámci prúdu nemenia: flow label, zdrojová/cieľová adresa, next header a TCP/UDP/SCTP porty hneď za pevnou hlavou. Dĺžka payloadu, trieda poľa a TTL sa nezahŕňajú, preto pakety rôznej veľkosti v rovnakom prúde prúdia do rovnakej fronty.

Čítanie portov predpokladá, že hlava prenosovej vrstvy hneď nasleduje pevnú hlavu; prítomnosť rozšírených hláv spôsobí, že `src_port` a `dst_port` vrátia `None` – prechádzanie hláv sa neuskutovňuje.

`should_keep` filtruje iba podľa cieľovej adresy, pretože cieľová adresa určuje, či je paket určený pre tento stroj. `FilterCfg::strict` zahodí aj `fe80::/10` aj `ff00::/8`; ne-IPv6 pakety sa vždy zahodia.

### Identita prúdu

`FlowKey` je identita prúdu zdieľaná medzi GRO a mux. `FlowKey::new(src, dst)` vytvorí kľúč obsahujúci iba pár adries zo dvoch `u128` adries; `addr_hash` vráti hash tohto páru, ktorý mux cache prúdu používa na výber skupiny. Polia sú interná implementačná detail a nesú sa doverejného API.

### Kontrolný súčet

Implementácia kontrolného súčtu podľa RFC 1071 sčíta 32-bitové slová v natívnom poradí bajtov na 8 paralelných `u64` akumulačných kanáloch, následne preloží do 16 bitov – vyhne sa dlhému reťazcu závislostí a uľahčuje automatické vektorovanie.

- `inet_csum` akumuluje úsek bajtov do počiatočného súčtu zadaného volajúcim.
- `ipv6_pseudo_sum` akumuluje IPv6 pseudo-hlavu; `compute_partial_csum` vráti čiastočný súčet, ktorý offload zariadenie môže ďalej počítať.
- `fill_l4_csum` prijme TCP/UDP pakety s pevnou hlavou IPv6, na mieste vynuluje pole kontrolného súčtu a zapíše kompletnú hodnotu; ak je hlava orezaná, dĺžkové polia sú si navzájom protichodné alebo protokol nie je podporovaný, vráti `false` a packet ostane nezmenený.
- Ak je výsledok výpočtu 0, zapíše sa `0xffff`, aby sa zabránilo interpretácii nulového poľa protijahou ako „kontrolný súčet nie je povolený".

### Agregácia prijímania

`GroTable::coalesce` v rámci jedného batchu lineárne spája segmenty rovnakého prúdu podľa šestice (vrátane `NetId`), zachová pôvodné poradie prežívajúcich paketov a vráti počet zliatených.

Spojujú sa iba TCP ACK segmenty s dátami; handshake, reassembly a segmenty s inými flagami sa nezahŕňajú. UDP sa predvolene nespojia; aktivuje sa až `coalesce_with(batch, true)`, určené pre odovdávacie cesty s dohodnutým UDP segmentačným offloadom.

Agregácia rešpektuje 16-bitový horný limit dĺžky payloadu IPv6 aj horný limit pool bloku: pri prekročení sa aktuálna agregácia uzavrie a nasledujúce segmenty sa stanú novou hlavicou agregácie. Každá zmenená agregácia prepočíta prenosový kontrolný súčet len raz pri konci batchu; nezmenené pakety si zachovávajú pôvodný kontrolný súčet.

`UDP_GSO_SEG_MAX` je horný limit počtu segmentov, ktoré jadro prijme v jednom UDP GSO superpakete (staršie jadrá 64); agregácia na strane odosielania by ho nemala prekročiť.

### Segmentácia odosielania

`gso_split` rozdelí jeden TCP/UDP superpacket podľa `PktMeta::gso_size` a pripojí k výstupnému batchu; posledný segment získa zvyšné bajty. Každý segment dedí `net_id` a `flow_hash` z pôvodného packetu a vymaže GSO deskriptor. `gso_split_with` umožňuje určiť rezervy hlavy a chvosta pre každý segment, takže fronta môže splniť vlastné geometrické záväzky.

`GSO_SEG_MAX` obmedzuje počet segmentov rozbalených naraz, aby extrémne malé `gso_size` nerozšírilo jeden packet na desiatky tisíc priradení. Superpacket s nulovým payloadom stále vytvorí jeden bežný packet. TCP segmentácia inkrementuje sériové číslo a `FIN`/`PSH` sa zachováva len v poslednom segmente; v prvom sa zachováva `CWR`.

Pri zlyhaní segmentácie už pripojené predné segmenty zostanú vo výstupnom batchu; volajúci musí batch odvolať alebo zahodiť – polotovar sa nesmie nasadiť do prevádzky.

`wire_ready` prepíše celý batch do tvaru, ktorý je možné odoslať bez offload zariadenia: superpackety sa v pôvodnom poradí nahradia segmentmi, čakajúce kontrolné súčty sa doplnia na mieste. Pakety, ktoré nie je možné prepísať, sa z batchu odstránia namiesto zlyhania celého cyklu, pretože každý zostávajúci packet musí byť schopný odoslať sa tak, aký je. Ak batch neobsahuje offload packet, vykoná sa len jedna kontrola deskriptora a dáta sa nedotýkajú.

### Testovacie nástroje

Feature `test-util` ponúka konštruktory paketov `udp6`, `udp6_flow`, `tcp6` s korektnými kontrolnými súčtami, ako aj `echo_swap`, ktorý vymením adries a portov a prepočíta kontrolný súčet – spoločné pre testy, príklady a benchmark sady.

## Použitie

Nišší postup zodpovedá `examples/pkt_pool.rs`: priradiť packet z poolu, zapísať IPv6/UDP payload, analyzovať hlavu a doplniť kontrolný súčet.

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
    let view = Ipv6View::parse(pkt.payload()).ok_or("nie je to IPv6 packet")?;
    (view.flow_hash(), view.payload_len(), view.dst_port())
  };

  // Pole kontrolného súčtu je pôvodne nula; fill_l4_csum ho doplní na mieste.
  if !fill_l4_csum(pkt.payload_mut()) {
    return Err("počítanie kontrolného súčtu zlyhalo".into());
  }
  println!(
    "flow_hash={flow_hash:#x}, payload_len={payload_len}, dst_port={dst_port:?}, headroom={}, tailroom={}",
    pkt.headroom(),
    pkt.tailroom()
  );
  Ok(())
}
```

## Rozhranie

### `PktPool::alloc_one`

Podľa `headroom + tailroom + cap` sa vyberie najmenšia dostupná veľkostná trieda a priradí sa prázdny packet. Ak sú všetky tri nula, súčet preteče alebo žiadna trieda nedokáže poobsahovať, vráti sa `NoSpace`. Veľkostná trieda môže byť väčšia než požiadavka; prebytok sa zoskupí do rezervy chvosta.

### `PktBuf::rx_buf_mut`

Vráti zápisové okno od `head - prefix` po koniec bloku; bajty zostávajú v stave „potenciálne neinicializované". Zadná časť umiestní ukazovateľ čítania jadra priamo do tohto okna bez predchádzajúceho nulovania.

### `PktBuf::commit_rx`

Po návrate volania prijímania sa skutočne zapísaných `total` bajtov potvrdí ako payload a začiatok sa posunie o `prefix` vpred. Je to `unsafe` metóda: ak vráti `true`, jadro musí mať prvých `total` bajtov okna už inicializovaných.

### `PktBuf::put_payload`

Pripojí úsek bajtov na koniec payloadu, píše priamo do cieľovej oblasti bez predchádzajúceho nulovania. Ak je málo miesta, vráti `false` a packet ostane nezmenený.

### `PktBatch`

`new` predalokuje batch slotov, `with_capacity` nastaví vlastnú kapacitu; `drain` a `drain_prefix` zachujú podkladový vektor a vyprázdnia prvký; `retain` na mieste udrží len pakety splňujúce podmienku. Batch súčasne implementuje `TunBatch`, takže `alloc_one` môže priraďovať priamo z príslušného poolu.

### `Ipv6View::parse`

Analyzuje pevnú hlavu IPv6 a overí deklaratívnu dĺžku payloadu. Vrátený view požičiava si predfix packetu; ďalšie čítanie a zápis by mali požičanie ukončiť čo skôr.

### `Ipv6View::should_keep`

Určuje, či sa packet udrží podľa cieľovej adresy. Ekvivalentné nezávislému `should_keep(pkt, cfg)`, ktoré je len kombináciou analýzy a rozhodovania.

### `Ipv6View::flow_hash`

Vráti hash prúdu, ktorý slúži na výber fronty a zachovanie prúdovej afinity. Rozšírené hlavy nevyvolajú chybu; portová časť sa jednoducho považuje za nečitateľnú.

### `FlowKey`

Identita prúdu zdieľaná medzi GRO a mux. `FlowKey::new(src, dst)` vytvorí kľúč obsahujúci iba pár adries zo dvoch `u128` adries; `addr_hash` vráti hash tohto páru, ktorý cache prúdov mux využíva na rozdelenie do košov. Polia sú interná implementačná detail a nesú sa doverejného rozhrania.

### `fill_l4_csum`

Doplní kontrolný súčet pre TCP/UDP pakety s pevnou hlavou IPv6. Priberá iba prenosové hlavy, ktoré tento crate dokáže úplne dešifrovať; iné protokoly alebo poškodené pakety vrátia `false`.

### `GroTable::coalesce`

Agreguje na mieste a vráti počet spojení. `coalesce_with(batch, udp)` riadi, či sa majú spájať UDP; odovdávacie cesty bez dohodnutého UDP segmentačného offloadu by mali predať `false`.

### `gso_split` / `gso_split_with`

Rozdelí superpacket podľa deskriptora a pripojí k výstupnému batchu. Predvolane sa používajú rezervy 128/32 bajtov; ak fronta sľubuje inú geometriu, použije sa `gso_split_with`.

### `GSO_SEG_MAX`

Horný limit počtu segmentov rozbalených v jednom `gso_split`, fixné 2048.

### `wire_ready`

Prepíše všetky pakety v batchu s GSO alebo čakajúcim kontrolným súčtom na bežné pakety pripravené na odoslanie. Ak offload pakety neexistujú, náklad je len jedna kontrola deskriptora na packet.

### Pomocné funkcie kontrolného súčtu

- `inet_csum(data, initial)`: akumuluje úsek bajtov podľa RFC 1071 do 64-bitového počiatočného súčtu volajúceho.
- `csum_fold(acc)`: preloží 64-bitový akumulátor do 16-bitového súčtu jedného doplnku.
- `ipv6_pseudo_sum(src, dst, l4_len, proto)`: čiastočný súčet IPv6 pseudo-hlavy.
- `compute_partial_csum(...)`: vráti seed kontrolného súčtu, ktorý offload zariadenie môže ďalej počítať.

### Protokolové konštanty

`IPV6_HDR_LEN` je 40; `PROTO_TCP`, `PROTO_UDP`, `PROTO_ICMPV6` sú resp. 6, 17, 58 – slúžia na konštrukciu a analýzu paketov.

### Pomocné funkcie geometrie a filtrovania

- `block_byte(headroom, tailroom, mtu)`: vráti počet bajtov pool bloku pre danú geometriu; ak sa nezmestí, vráti `None`.
- `block_cap(headroom, tailroom, mtu)`: vráti kapacitu payloadu tohto pool bloku po odpočte rezerv hlavy a chvosta; ak sa nezmestí, vráti `None`.
- `cfg_fits_block(headroom, tailroom, mtu)`: overí, či geometria prijímania zmestí do najväčšieho pool bloku; pevná hlava IPv6 už je zahrnutá.
- `max_block_byte()`: horná hranica pool bloku.
- `should_keep(pkt, cfg)`: analyzuje a rozhodne, či sa packet má udržať; `FilterCfg::strict()` zahodí linkové lokálne aj multicasting cieľové adresy.

### Testovacie konštruktory paketov

Feature `test-util` exportuje `udp6`, `udp6_flow`, `tcp6` a `echo_swap`. Generujú pakety s korektnými kontrolnými súčtami na opätovné použitie v testoch, príkladoch a benchmark sadách; nezahŕňajú sa do release buildu.

## Závislosti

- [itun_trait](https://crates.io/crates/itun_trait): zmluva paketov a batchov, `PktMeta` a `TunError`.
- [hio_buf](https://crates.io/crates/hio_buf): stránkovovo zarovnaný pool blokov s veľkostnými triedami.
- [ihash](https://crates.io/crates/ihash): hash prúdu.

## Detaily hodnotenia výkonu

${ ./bench/detail.md }
