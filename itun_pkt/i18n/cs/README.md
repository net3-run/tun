# itun_pkt

Engine pro pooly paketů, analýzu hlaviček, filtrování šumu, kontrolní součty a GRO/GSO určený pro čistě IPv6 virtuální síťové karty.

Platformní back-end ho využívá pro odesílání i příjem paketů, virtuální síť pro enkapsulaci a segmentaci; obě strany sdílejí stejnou geometrii bufferů, aby se na horké cestě payload nepřesouval ani nenuloval.

Jednojádrový paměťový pool založený na [hio_buf](https://crates.io/crates/hio_buf), rozdělený do velikostních tříd podle bloků zarovnaných na stranu.

## Zhodnocení výkonu

${ ./bench.md }

## Klíčové schopnosti

### Buffer bez nulování

`PktPool` omezí `hio_buf::BufPool` na čtyři velikostní třídy potřebné pro pakety; alokaci dokončí jedním `alloc_one`.

`PktBuf` ukládá počátek payloadu, jeho délku a inicializovaný rozsah `init_lo..init_hi`. Nové bloky se nenulují; odpovídající hranice se doplní jen tehdy, když API musí neinizializované bajty vystavit jako `&[u8]`, takže cesta příjmu paketů nevytváří žádný provoz nulování.

Rezervy hlavičky i zápatí jsou pouze ukazatelové posuny: úpravy přes `push_head` / `pull_head`, `push_tail` / `pull_tail` payload nepřesouvají, `spare_head_mut` a `spare_tail_mut` píšou do rezervované oblasti přímo, před odevzdáním.

Výchozí rezervace hlavičky 128 B, zápatí 32 B; předalokovaný batch 64 slotů. `block_byte` vrací velikost poolového bloku pro danou geometrii, `block_cap` vrací kapacitu payloadu stejného bloku po odečtení rezerv hlavičky a zápatí, `cfg_fits_block` určí, zda geometrie příjmu se vejde do největšího poolového bloku (včetně pevné IPv6 hlavičky), `max_block_byte` udává horní mezu poolového bloku.

### Analýza a filtrování

`Ipv6View::parse` provede jedinou kontrolu hranic na pevné IPv6 hlavičce a pohled ořízne podle deklarované délky payloadu; vrací `None`, pokud verze není 6 nebo deklarovaná délka přesahuje buffer.

`flow_hash` hasuje jen pole, která se mezi jednotlivými pakety nemění: streamový štítek, zdrojová/destinační adresa, další hlavička a TCP/UDP/SCTP porty těsně za pevnou hlavičkou. Délka payloadu, třída toku a počet skoků se nepodílejí, takže pakety různých velikostí ze stejného proudu končí ve stejné frontě.

Čtení portů vyžaduje, aby transportní hlavička následovala těsně za pevnou hlavičkou; při přítomnosti rozšířených hlaviček vrací `src_port` i `dst_port` hodnotu `None`, průchod hlavičkami se neprovádí.

`should_keep` filtruje pouze podle destinační adresy, protože ta určuje, zda je paket určen pro tento host. `FilterCfg::strict` zároveň zahazuje `fe80::/10` i `ff00::/8`; ne-IPv6 pakety se vždy zahazují.

### Identita proudu

`FlowKey` je identita proudu společná pro GRO a mux. `FlowKey::new(src, dst)` sestaví klíč obsahující jen pár adres ze dvou `u128` adres, `addr_hash` vrací hash toho páru, cache proudu mux ho používá k výběru skupiny. Pole patří interní implementaci a do veřejného rozhraní se nedostávají.

### Kontrolní součty

Implementace kontrolního součtu sčítá podle RFC 1071 32bitová slova v nativním endiannessu na 8 paralelních `u64` akumulačních kanálech a složí je do 16 bitů, čímž se vyhne dlouhým řetězcům závislostí a usnadní automatickou vektorizaci.

- `inet_csum` sčítá úsek bajtů do počátečního součtu zadaného volající stranou.
- `ipv6_pseudo_sum` sčítá IPv6 pseudohlavičku; `compute_partial_csum` vrací částečný součet, který offloadové zařízení může přímo dále vypočítávat.
- `fill_l4_csum` přijímá TCP/UDP pakety s pevnou IPv6 hlavičkou, na místě vynuluje pole kontrolního součtu a zapíše plnou hodnotu; při odříznuté hlavičce, rozporných polích délky nebo nepodporovaném protokolu vrací `false` a paket zůstává nezměněn.
- Je-li výsledek výpočtu 0, zapíše se `0xffff`, aby se předešlo interpretaci nulového pole protějškem jako „kontrolní součet neaktivní".

### Agregace příjmu

`GroTable::coalesce` v rámci jednoho batche lineárně slučuje segmenty stejného proudu podle šestice (včetně `NetId`), zachovává původní pořadí přežitých paketů a vrací počet sloučených.

Sloučí se jen TCP ACK segmenty s daty; handshake, ukončení spojení a segmenty s jinými vlajkami se neslučí. UDP se výchozí neslučuje; aktivuje se přes `coalesce_with(batch, true)`, určeno pro odesílací cesty s dohodnutým offload UDP segmentace.

Agregace respektuje 16bitový limit délky payloadu IPv6 i limit poolového bloku: při překročení limitu aktuální agregace končí a následující segmenty se stávají novými hlavicemi. Každý upravený agregát se překontroluje pouze jednou na konci batche; neupravené pakety si ponechávají původní kontrolní součet.

`UDP_GSO_SEG_MAX` je horní hranice počtu segmentů, které jádro přijme v jednom UDP GSO superpaketu (starší jádro 64); odesílací strana agregace by ji neměla překročit.

### Segmentace odesílání

`gso_split` rozřezá TCP/UDP superpaket podle `PktMeta::gso_size` a segmenty připojí do výstupního batche; poslední segment dostává zbylé bajty. Každý segment dědí `net_id` a `flow_hash` zdrojového paketu a GSO deskriptor se maže. `gso_split_with` umožní zadat rezervy hlavičky a zápatí pro každý segment, aby fronta mohla splnit vlastní geometrický závazek.

`GSO_SEG_MAX` omezí počet segmentů rozbalených najednou, aby extrémně malé `gso_size` nerozmnožilo jeden paket na desítky tisíc alokací. Superpaket s nulovým payloadem stále vygeneruje jeden běžný paket. TCP segmenty zvyšují sekvence číslo; `FIN`/`PSH` se zachovává jen v posledním segmentu, první segment si drží `CWR`.

Při selhání segmentace předem připojené segmenty ve výstupním batchi zůstávají; volající strana musí batch vrátit zpět nebo zahodit – nedokonalý produkt nesmí jít do provozu.

`wire_ready` přepíše celý batch do tvaru, který lze odesílat bez offloadového zařízení: superpakety se v původním pořadí nahradí segmenty, nedočkované kontrolní součty se doplní na místě. Pakety, které se nedají přepsat, se z batche odstraní, aby se celá operace nezkrachovala – každý zbývající paket musí jít do provozu takový, jaký je. Bez offloadových paketů se provede jen jednorázová kontrola deskriptoru a data se nedotknou.

### Testovací nástroje

Funkce `test-util` poskytuje stavitele paketů `udp6`, `udp6_flow`, `tcp6` s korektními kontrolními součty a `echo_swap`, který vymění adresy i porty a přepočítá kontrolní součet – sdíleno pro testy, příklady a referenční sady.

## Použití

Následující postup odpovídá `examples/pkt_pool.rs`: alokace jednoho paketu z poolu, zápis IPv6/UDP payloadu, analýza hlavičky a doplnění kontrolního součtu.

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
    let view = Ipv6View::parse(pkt.payload()).ok_or("Není IPv6 paket")?;
    (view.flow_hash(), view.payload_len(), view.dst_port())
  };

  // Pole kontrolního součtu bylo původně nulové, fill_l4_csum ho doplní na místě.
  if !fill_l4_csum(pkt.payload_mut()) {
    return Err("Výpočet kontrolního součtu selhal".into());
  }
  println!(
    "flow_hash={flow_hash:#x}, payload_len={payload_len}, dst_port={dst_port:?}, headroom={}, tailroom={}",
    pkt.headroom(),
    pkt.tailroom()
  );
  Ok(())
}
```

## Rozhraní

### `PktPool::alloc_one`

Vybere nejmenší dostupnou velikostní třídu podle `headroom + tailroom + cap` a alokuje prázdný paket. Pokud jsou všechny tři nulové, dojde k přetečení sčítání nebo žádná třída nevejdě, vrátí se `NoSpace`. Velikostní třída může být větší než požadavek; přebytek se započte do rezervy zápatí.

### `PktBuf::rx_buf_mut`

Vrátí zapisovatelné okno od `head - prefix` po konec bloku; bajty zůstávají ve stavu „možná neinizializováno". Back-end umístí čítací ukazatel jádra přímo do tohoto okna bez předchozího nulování.

### `PktBuf::commit_rx`

Po návratu z volání příjmu se skutečně zapsané `total` bajtů odevzdá jako payload a počátek se posune o `prefix` dopředu. Toto je `unsafe` metoda: při návratu `true` musí jádro už inicializovat prvních `total` bajtů tohoto okna.

### `PktBuf::put_payload`

Připojí úsek bajtů na konec payloadu a píše přímo do cílové oblasti bez předchozího nulování. Nedostatek místa vrátí `false`, paket zůstává nezměněn.

### `PktBatch`

`new` předalokuje batch slotů, `with_capacity` nastaví vlastní kapacitu; `drain` a `drain_prefix` zachovají základní vektor a vyprázdní prvky; `retain` na místě zachová pakety splňující podmínku. Batch zároveň implementuje `TunBatch`, takže `alloc_one` může alokovat přímo z příslušného poolu.

### `Ipv6View::parse`

Analyzuje pevnou IPv6 hlavičku a ověří deklarovanou délku payloadu. Vrácený pohled půjčí prefix paketu; následující čtení a zápis by měly půjčení co nejdříve ukončit.

### `Ipv6View::should_keep`

Rozhoduje o zachování podle destinační adresy. Ekvivalentní samostatnému `should_keep(pkt, cfg)`, který je jen kombinací analýzy a rozhodnutí.

### `Ipv6View::flow_hash`

Vrací hash proudu pro výběr fronty a udržení affinity proudu. Rozšířené hlavičky nezpůsobí chybu, portová část se jednoduše považuje za nepřečitatelnou.

### `FlowKey`

Identita proudu společná pro GRO a mux. `FlowKey::new(src, dst)` sestaví klíč obsahující jen pár adres ze dvou `u128` adres, `addr_hash` vrací hash toho páru pro bucketing cache proudu mux. Pole jsou součást interní implementace, nepatří do veřejného rozhraní.

### `fill_l4_csum`

Doplní kontrolní součet pro TCP/UDP pakety s pevnou IPv6 hlavičkou. Přijímá pouze transportní hlavičky, které tento crate dokáže kompletně dekodovat; jiné protokoly nebo deformované pakety vrací `false`.

### `GroTable::coalesce`

Sloučí na místě a vrátí počet sloučených. `coalesce_with(batch, udp)` ovládá, zda se sloučí UDP; odesílací cesty bez dohodnutého offload UDP segmentace by měly předat `false`.

### `gso_split` / `gso_split_with`

Rozřezá superpaket podle deskriptoru a připojí do výstupního batche. Výchozí rezervy jsou 128/32 B; pokud fronta slibuje jinou geometrii, použije se `gso_split_with`.

### `GSO_SEG_MAX`

Horní hranice počtu segmentů rozbalených jedním `gso_split`, pevně 2048.

### `wire_ready`

Přepíše všechny pakety v batchi s GSO nebo nedočkáným kontrolním součtem na běžné pakety připravené k odeslání. Bez offloadových paketů je náklad jen jednorázová kontrola deskriptoru na paket.

### Helper funkce pro kontrolní součty

- `inet_csum(data, initial)`: sčítá úsek bajtů podle RFC 1071 do 64bitového počátečního součtu volající strany.
- `csum_fold(acc)`: složí 64bitový akumulator do 16bitového doplňkového součtu.
- `ipv6_pseudo_sum(src, dst, l4_len, proto)`: částečný součet IPv6 pseudohlavičky.
- `compute_partial_csum(...)`: vrátí semínko kontrolního součtu, které offloadové zařízení může přímo dále vypočítávat.

### Konstanty protokolů

`IPV6_HDR_LEN` je 40; `PROTO_TCP`, `PROTO_UDP`, `PROTO_ICMPV6` jsou 6, 17, 58, slouží pro stavbu paketů a rozhodování při analýze.

### Helper funkce geometrie a filtrování

- `block_byte(headroom, tailroom, mtu)`: vrátí počet bajtů poolového bloku pro danou geometrii; pokud se nevejdě, vrátí `None`.
- `block_cap(headroom, tailroom, mtu)`: vrátí kapacitu payloadu daného poolového bloku po odečtení rezerv hlavičky a zápatí; pokud se nevejdě, vrátí `None`.
- `cfg_fits_block(headroom, tailroom, mtu)`: určí, zda geometrie příjmu se vejde do největšího poolového bloku (včetně pevné IPv6 hlavičky).
- `max_block_byte()`: horní mez poolového bloku.
- `should_keep(pkt, cfg)`: analyzuje a určí, zda se paket má zachovat; `FilterCfg::strict()` zahazuje linkové lokální i multicast destinační adresy.

### Testoví stavitelé paketů

Funkce `test-util` exportuje `udp6`, `udp6_flow`, `tcp6` a `echo_swap`. Generují pakety s korektními kontrolními součty, sdílené pro testy, příklady a referenční sady; do release buildu se nedostávají.

## Závislosti

- [itun_trait](https://crates.io/crates/itun_trait): smlouva pro pakety a batche, `PktMeta` a `TunError`.
- [hio_buf](https://crates.io/crates/hio_buf): pool bloků zarovnaných na stranu s velikostními třídami.
- [ihash](https://crates.io/crates/ihash): hash proudu.

## Detaily zhodnocení výkonu

${ ./bench/detail.md }
