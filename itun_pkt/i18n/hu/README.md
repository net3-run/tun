# itun_pkt

Csomagpool, fejlécbontás, zajszűrés, ellenőrzőösszeg- és GRO/GSO-motor tisztán IPv6 virtuális hálózati kártyákhoz.

A platform-háttérrendszer ezzel támogatja a fogadást és a küldést, a virtuális hálózat pedig ezzel valósítja meg a burkolást és szegmentálást; mindkét oldal megosztja ugyanazt a puffergémetriát, hogy a forró úton ne kelljen áthelyezni vagy nullázni a teherállományt.

[hio_buf](https://crates.io/crates/hio_buf) alapú, magonkénti memóriavár, amely oldalhoz igazított blokkok szerinti méretosztályok alapján oszt.

## Teljesítmény-értékelés

${ ./bench.md }

## Alapképességek

### Nullázásmentes pufferek

A `PktPool` a `hio_buf::BufPool`-t a csomagokhoz szükséges négy méretosztályra szűkíti, és egyetlen `alloc_one` hívással lezárja a kérést.

A `PktBuf` rögzíti a teherállomány kezdőpontját, hosszát és a kezeltetett `init_lo..init_hi` intervallumot. Az új blokkot nem nullázzák; csak akkor töltődnek fel a megfelelő határok, ha egy API-kon kezeltetetlen byte-ot kell `&[u8]`-ként kitenni, így a fogadási útvonal teljesen elkerülheti a nullázási forgalmat.

A fejléti és a végi tartalék mindkettő mutató-eltolódás: a `push_head` / `pull_head` és a `push_tail` / `pull_tail` szerkesztései nem mozdítják el a teherállományt, a `spare_head_mut` és a `spare_tail_mut` pedig a beküldés előtt közvetlenül a tartalék területre ír.

Az alapértelmezett fejléti tartalék 128 byte, a végi 32 byte; egy batch előre 64 sávot foglal. A `block_byte` a megadott geometriára eső pool-blokk méretét adja vissza, a `block_cap` ugyanannak a bloknak a teherállomány-kapacitását a fejléti és végi tartalék levonása után, a `cfg_fits_block` megállapítja, hogy a fogadási geometria befér-e a legnagyobb pool-blokkba (az IPv6 fix hosszúságú fejlécet is beleértve), a `max_block_byte` pedig a pool-blokk felső határát adja.

### Bontás és szűrés

Az `Ipv6View::parse` egyetlen határvizsgálatot végez a fix hosszúságú IPv6 fejlécen, majd a fejlécben kijelzett teherállomány-hossz szerint vágja le a nézetet; ha a verzió nem 6, vagy a kijelzett hossz túlmutat a pufferen, `None`-t ad vissza.

A `flow_hash` csak azokat a mezőket hasholja, amelyek nem változnak egy-egy csomagon belül: stream-címke, forrás/cél cím, következő fejléc, valamint a fix fejlécet közvetlenül követő TCP/UDP/SCTP port. A teherállomány-hossz, a forgalmi osztály és a hop-számozás nem vesz részt, ezért az ugyanahhoz a streamhez tartozó különböző méretű csomagok ugyanabba a sorba kerülnek.

A portolvasás feltételezi, hogy a transport rétegi fejléc közvetlenül a fix fejlécet követi; kiterjesztett fejléc esetén a `src_port` és a `dst_port` `None`-t ad vissza, nem végzi el a fejléceken átívelő vándorlást.

A `should_keep` kizárólag célcím szerint szűr, mert a célcím határozza meg, hogy a csomag ehhez a géphez van-e rendelve. A `FilterCfg::strict` egyaránt elveti a `fe80::/10` és a `ff00::/8` tartományokat; a nem IPv6 csomagokat mindig elveti.

### Stream-azonosság

A `FlowKey` a GRO és a mux közös stream-azonossága. A `FlowKey::new(src, dst)` két `u128` cím alapján olyan kulcsot hoz létre, amely csak a címpárt tartalmazza; az `addr_hash` a címpár hasiját adja vissza, a mux stream-gyöngyőse ezzel választ csoportot. A mezők belső megvalósítási részletek, nem részei a nyilvános interfésznek.

### Ellenőrzőösszeg

Az ellenőrzőösszeg-megvalósítás az RFC 1071 szerint natív végrendezésű 32 bites szavakkal, 8 párhuzamos `u64` összegező csatornán végzi az összegezést, majd 16 bitekre hajtja össze, így kerülheti el a hosszú függőségi láncokat és elősegíti az automatikus vektorizálást.

- Az `inet_csum` a megadott byte-szakaszt a hívó által megadott induló összeghez adja hozzá.
- Az `ipv6_pseudo_sum` az IPv6 pseudo-fejlécet összegezi; a `compute_partial_csum` az offload-eszköz által közvetlenül folytatandó részösszeget adja vissza.
- A `fill_l4_csum` a fix hosszúságú IPv6 TCP/UDP csomagokat fogadja el, a helyén nullázza az ellenőrzőösszeg-mezőt és beírja a teljes értéket; ha a fejléc levágott, a hosszmegjelölés ellentmondásos vagy a protokoll nem támogatott, `false`-t ad vissza és a csomagot nem módosítja.
- Ha a számítás eredménye 0, `0xffff`-t ír, hogy a távoli végpont ne a „nem használatos ellenőrzőösszeg" értelmezéshez kösse a nulla mezőt.

### Fogadási aggregálás

A `GroTable::coalesce` egy batch-en belül hatos-tuples szerint (a `NetId`-t is beleértve) lineárisan egyesíti az azonos stream szegmenseit, megtartja a meglevő csomagok eredeti sorrendjét, és az egyesített szegmensek számát adja vissza.

Csak az adatot tartalmazó TCP ACK szegmenseket egyesíti; a kézrátolvas, a láncszakítás és más flaggel bíró szegmensek nem vesznek részt. A UDP-t alapértelmezetten nem egyesíti; a `coalesce_with(batch, true)` aktiválja, a már egyeztetett UDP szegmentációs offload küldőútvonalának használatára.

Az aggregálás betartja az IPv6 16 bites teherállomány-hossz- és a pool-blokk-felső határát: túllépés esetén az aktuális aggregáció lezárul, és a következő szegmensek új aggregációs fejlécet kapnak. Minden módosított aggregáció a batch végén egyszer számolja át a transport rétegi ellenőrzőösszeget; a nem módosított csomagok megőrzik eredeti ellenőrzőösszegüket.

A `UDP_GSO_SEG_MAX` a kernel által egyetlen UDP GSO supercsomagban elfogadott szegmensek felső határa (régebbi kernelnél 64); a küldőoldali aggregálásnak nem szabad meghaladnia.

### Küldési szegmentálás

A `gso_split` egy TCP/UDP supercsomagot a `PktMeta::gso_size` alapján vág szegmensekre és hozzáadja a kimeneti batchhez; az utolsó szegmens a hátralévő byte-okat veszi fel; minden szegmens örököli a forráscsomag `net_id` és `flow_hash` értékét, és törli a GSO deskriptort. A `gso_split_with` lehetővé teszi, hogy minden szegmensnél külön megadják a fejléti és végi tartalékot, így a sor a saját geometriai elköteleződését valósíthatja meg.

A `GSO_SEG_MAX` korlátozza az egyszerre felbontott szegmensek számát, hogy elkerülje, egy rendkívül kicsi `gso_size` egyetlen csomagot több tízezer elosztásba bomlasszon. A nulla teherállományú supercsomag továbbra is egy szokásos csomagot generál. A TCP szegmensek növelik a sorrendszámot, és csak az utolsó szegmens tartja meg a `FIN`/`PSH` flagget; az első szegmens megtartja a `CWR`-t.

Szegmentálási hiba esetén a már a kimeneti batchhez hozzáadott él-szegmensek továbbra is megléteznek; a hívónak vissza kell állítania vagy el kell dobnia a batchet, nem helyezhető éles környezetbe a félig kész eredmény.

A `wire_ready` az egész batchet offload-eszköz nélkül közvetlenül küldhető formára alakítja: a supercsomagok eredeti sorrendjükben szegmensekre cserélődnek, a hiányzó ellenőrzőösszegeket a helyén teljesítik. Az átalakíthatatlan csomagok a batchből törölődnek, nem pedig az egész kör sikertelensége következik be, mert a hátralévő minden csomagnak eredeti formájában élesbe helyezhetőnek kell lennie. Ha a batchben nincsenek offload-csomagok, egyetlen deskriptor-vizsgálat történik, az adata nem érik.

### Teszteszközök

A `test-util` feature ellenőrzőösszeg-helyes `udp6`, `udp6_flow`, `tcp6` csomagkonstruktorokat és címe- és portcserével, valamint ellenőrzőösszeg-újraszámítással rendelkező `echo_swap`-ot biztosít testekhez, példákhoz és benchmark-suite-ök megosztására.

## Használat

Az alábbi folyamat megegyezik az `examples/pkt_pool.rs` példával: a poolból egy csomag elosztása, IPv6/UDP teherállomány beírása, fejléc bontása, majd ellenőrzőösszeg kiegészítése.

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
    let view = Ipv6View::parse(pkt.payload()).ok_or("nem IPv6 csomag")?;
    (view.flow_hash(), view.payload_len(), view.dst_port())
  };

  // Az ellenőrzőösszeg-mező eredetileg nulla, a fill_l4_csum helyben kiegészíti.
  if !fill_l4_csum(pkt.payload_mut()) {
    return Err("ellenőrzőösszeg-számítás sikertelen".into());
  }
  println!(
    "flow_hash={flow_hash:#x}, payload_len={payload_len}, dst_port={dst_port:?}, headroom={}, tailroom={}",
    pkt.headroom(),
    pkt.tailroom()
  );
  Ok(())
}
```

## Interfész

### `PktPool::alloc_one`

A `headroom + tailroom + cap` alapján a minimálisan megfelelő méretosztályt választja és egy üres csomagot oszt ki. Ha mindhárom nulla, az összeadás túlhalad, vagy nincs megfelelő osztály, `NoSpace`-t ad vissza. A méretosztály lehet nagyobb, mint a kérés; a többlet a végi tartalékba olvad bele.

### `PktBuf::rx_buf_mut`

A `head - prefix`-től a blokk végéig író nézetet ad vissza; a byte-ot „kezeletlenül" tartja. A háttérrendszer a kernel olvasómutatóját közvetlenül ebbe a nézetbe helyezi, nullázás nélkül.

### `PktBuf::commit_rx`

A fogadási hívás visszatérése után a ténylegesen írt `total` byte-ot teherállományként köti le, és a kezdőpontot `prefix`-tel toltja el. Ez egy `unsafe` módszer: ha `true`-t ad vissza, a kernelnek már kezeltetnie kell a nézet első `total` byte-át.

### `PktBuf::put_payload`

Egy byte-szakaszt a teherállomány végéhez ad; közvetlenül a céltéretre ír, előzetes nullázás nélkül. Ha nem elég a hely, `false`-t ad vissza, a csomag változatlan marad.

### `PktBatch`

A `new` egy batch-re előzetesen foglal sávokat, a `with_capacity` egyedi kapacitást ad meg; a `drain` és a `drain_prefix` megőrzi az alfekvét, de kiüríti az elemeket; a `retain` a helyén megtartja a feltételnek megfelelő csomagokat. A batch egyben `TunBatch`-t is implementál, így az `alloc_one` közvetlenül a szülő poolból oszt.

### `Ipv6View::parse`

A fix hosszúságú IPv6 fejlécet bontja és ellenőrzi a kijelzett teherállomány-hosszt. A visszatérő nézet a csomag előtagját kölcsönzi; a későbbi olvasás-írás minélhamabb fejezze be a kölcsönzést.

### `Ipv6View::should_keep`

Célcím alapján dönt el, hogy megtartja-e. Ekvivalens a különálló `should_keep(pkt, cfg)`-vel, amely csak a bontás és az ítélkezés kombinációja.

### `Ipv6View::flow_hash`

A stream-hasiját adja vissza sorválasztáshoz és stream-alfinium megőrzéshez. Kiterjesztett fejléc nem hibát okoz, csak a port-részt olvashatatlanként kezeli.

### `FlowKey`

A GRO és a mux közös stream-azonossága. A `FlowKey::new(src, dst)` két `u128` címmel olyan kulcsot hoz létre, amely csak a címpárt tartalmazza; az `addr_hash` a címpár hasiját adja vissza, a mux stream-gyöngyőse használatára. A mezők belső megvalósítási részletek, nem részei a nyilvános interfésznek.

### `fill_l4_csum`

A fix hosszúságú IPv6 TCP/UDP csomagok ellenőrzőösszegét kiegészíti. Csak azokat a transport rétegi fejléceket fogadja el, amelyeket a crate teljes körben dekódolni tud; egyéb protokollok vagy hibás csomagok esetén `false`-t ad vissza.

### `GroTable::coalesce`

A helyén aggregál és az egyesített szegmensek számát adja vissza. A `coalesce_with(batch, udp)` azt szabályozza, hogy a UDP-t is aggregálja-e; ha a küldőútvonalon nincs egyeztetett UDP szegmentációs offload, `false`-t kell adni.

### `gso_split` / `gso_split_with`

A deskriptor alapján vágja szegmensekre a supercsomagot és hozzáadja a kimeneti batchhez. Alapértelmezetten 128/32 byteos tartalékot használ; ha a sor más geometriát ígér, a `gso_split_with`-t kell használni.

### `GSO_SEG_MAX`

Az egyszeri `gso_split` felbontásában megjelenő szegmensek felső határa, rögzítve 2048-ra.

### `wire_ready`

A batchben minden GSO-val vagy kiegészítésre váró ellenőrzőösszeggel bíró csomagot közvetlenül élesbe helyezhető szokásos csomaggá alakít. Ha nincsenek offload-csomagok, a költség csupán csomagonkénti egy deskriptor-vizsgálat.

### Ellenőrzőösszeg segédfüggvények

- `inet_csum(data, initial)`: egy byte-szakaszt az RFC 1071 szerint a hívó 64 bites induló összegéhez ad hozzá.
- `csum_fold(acc)`: a 64 bites akumulátort 16 bites komplementer összegre hajt össze.
- `ipv6_pseudo_sum(src, dst, l4_len, proto)`: az IPv6 pseudo-fejléc részösszege.
- `compute_partial_csum(...)`: az offload-eszköz által közvetlenül folytatandó ellenőrzőösszeg-magot adja vissza.

### Protokoll-állandók

`IPV6_HDR_LEN` értéke 40; a `PROTO_TCP`, `PROTO_UDP`, `PROTO_ICMPV6` rendre 6, 17, 58, csomagkonstrukcióhoz és bontási döntésekhez.

### Geometria- és szűréssegédfüggvények

- `block_byte(headroom, tailroom, mtu)`: a megadott geometriára eső pool-blokk byte-számát adja vissza, ha nem fér el, `None`-t.
- `block_cap(headroom, tailroom, mtu)`: a pool-blokk teherállomány-kapacitását a fejléti és végi tartalék levonása után; ha nem fér el, `None`-t.
- `cfg_fits_block(headroom, tailroom, mtu)`: megállapítja, hogy a fogadási geometria befér-e a legnagyobb pool-blokkba, az IPv6 fix hosszúságú fejlécet már beleszámítva.
- `max_block_byte()`: a pool-blokk felső határa.
- `should_keep(pkt, cfg)`: bonts és állítsa meg, hogy egy csomagot meg kell-e tartani; a `FilterCfg::strict()` elveti a link-lokális és a multicast célcímeket.

### Teszt-csomagkonstruktormok

A `test-util` feature exportálja az `udp6`, `udp6_flow`, `tcp6` és `echo_swap` konstruktorokat. Ellenőrzőösszeg-helyes csomagokat generálnak, testekhez, példákhoz és benchmark-suite-ök megosztására; nem kerülnek a release build-be.

## Függőségek

- [itun_trait](https://crates.io/crates/itun_trait): csomag- és batch-szerződések, `PktMeta` és `TunError`.
- [hio_buf](https://crates.io/crates/hio_buf): oldalhoz igazított blokkpool és méretosztályozás.
- [ihash](https://crates.io/crates/ihash): stream-hasij.

## Teljesítmény-értékelés részletei

${ ./bench/detail.md }
