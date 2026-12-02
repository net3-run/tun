# itun_pkt

Puili i pakeve, dekodimi i kokave, filtrimi i zhurmës, shuma e kontrollit dhe motorri GRO/GSO për NIC-et virtuale të IPv6 të pastër.

Backendet e platformës e përdorin për transportin e pakeve TX/RX; rrjetet virtuale e përdorin për zhvendosjen e mblidhjes dhe të ndarjes; të dy anët ndajnë të njëjtën gjeometri buferi, duke shmangur lëvizjen ose pastrimin e ngarkesës në rrugët e nxehta.

Puili i memorisë me bërthamë të vetme bazuar te [hio_buf](https://crates.io/crates/hio_buf), i ndarë sipas blloqeve me rrjetë faqeje.

## Vlerësimi i performancës

${ ./bench.md }

## Aftësitë kryesore

### Bufera pa pastrim

`PktPool` ngjyros `hio_buf::BufPool` në katër nivele madhësie të kërkuara nga pacova, me një thirrje të vetme `alloc_one`.

`PktBuf` regjistron fillimin e ngarkesës, gjatësinë dhe intervalin e inicializuar `init_lo..init_hi`. Bllokat e reja s'pastrohen; kufijtë korresponduës plotësohen vetëm kur API duhet të ekspozojë bajte të pa-inicializuara si `&[u8]`, prandaj rruga e prujimit të pakeve nuk gjeneron asnjë trafik pastrimi.

Rezervat e kokës dhe fundit janë ofsete shpejtujsh: editimet e `push_head` / `pull_head`, `push_tail` / `pull_tail` nuk lëvizin ngarkesën; `spare_head_mut` dhe `spare_tail_mut` shkruajnë drejtpërdrejt në zonat e rezervuara para dërgimit.

Parazgjedhja: 128 bajte rezervë kokë, 32 bajte rezervë fund, 64 sllita të parashpallur në parti. `block_byte` kthen madhësinë e bllokut të puilit ku bie gjeometria e dhënë; `block_cap` kthen kapacitetin e ngarkesës së të njëjtit bllok pas zbritjes së rezervave të kokës/fundit; `cfg_fits_block` vlerëson nëse gjeometria e prujimit të pakeve kapet në bllokin maksimal të puilit (përfshirë kokën fiks të IPv6); `max_block_byte` jep kufirin e bllokut të puilit.

### Dekodimi dhe filtrimi

`Ipv6View::parse` bën një kontroll kufijsh mbi kokën fiks të IPv6 e kthen pamjen sipas gjatësisë së ngarkesës së deklaruar në kokë; kthen `None` nëse versioni nuk është 6 ose gjatësia e deklaruar tejkalon buferin.

`flow_hash` hash-son vetëm fushat që nuk ndryshojnë nga pacova në pacovë: etiketa e fluxit, adresa burim/destinacion, koka pasuese, dhe portet TCP/UDP/SCTP që ndjekin drejtpërdrejt kokën fiks. Gjatësia e ngarkesës, klasa e trafikut dhe numri i hopave nuk përfshihen; prandaj pacovat me madhësi të ndryshme të të njëjtit flux bien në të njëjtën radhë.

Leximi i porteve kërkon që koka e shtresës së transportit të ndjekë drejtpërdrejt kokën fiks; kur janë të pranishme koka të zgjatura, `src_port` dhe `dst_port` kthejnë `None`, pa ecje nëpër koka.

`should_keep` filtron vetëm sipas adresës së destinacionit, sepse adresa e destinacionit përcakt nëse pacova dërgohet te kjo makinë. `FilterCfg::strict` heq njëkohësisht `fe80::/10` dhe `ff00::/8`; pacovat jo-IPv6 hidhen gjithmonë.

### Identiteti i fluxit

`FlowKey` është identiteti i fluxit i përbashkët midis GRO dhe mux. `FlowKey::new(src, dst)` ndërt një çelës me çift adreshash nga dy adresa `u128`; `addr_hash` kthen hash-in e çiftit të adresave, e cila përdoret nga keshi i fluxit mux për zgjedhjen e grupit. Fushat i përkasin implementimit të brendshëm dhe nuk hyjnë në interfasin publik.

### Shuma e kontrollit

Implementimi i shumës së kontrollit, sipas RFC 1071, mbledh fjalë 32-bit në rendin natyror në 8 kanale paralele `u64`, pastaj i thyen në 16 bit, duke shmangur zinxhirë të gjatë varësie dhe duke lehtësuar vektorizimin automatik.

- `inet_csum` shton një segment bajtesh në shumën fillese të dhënë nga thirrësi.
- `ipv6_pseudo_sum` shton kokën e rreme të IPv6; `compute_partial_csum` kthen shumën e pjesshme që një pajisje ofshimi mund të vazhdojë llogaritjen direkt.
- `fill_l4_csum` pranon pacova TCP/UDP me kokë fiks të IPv6, zero-in në vend fushën e shumës së kontrollit dhe shkruan vlerën e plotë; kthen `false` dhe nuk e modifikon pacovën kur koka është prerë, fushat e gjatësisë janë kontradiktuese ose protokoli nuk mbështetet.
- Kur rezultati është 0, shkruhet `0xffff`, për të shmangur interpretimin e palës tjetër se fusha zero do të thotë "shuma e kontrollit e çaktivizuar".

### Agregimi i prujimit

`GroTable::coalesce` bashkon në mënyrë lineare fragmentet e të njëjtit flux sipas gjashtë-tuples (përfshirë `NetId`) brenda një partie, ruaj renditjen origjinale të pakeve të jetueshme dhe kthen numrin e fragmenteve të bashkuara.

Bashkohen vetëm fragmentet TCP ACK me të dhëna; fragmentet e dymbashkimit, ndarjes së lidhjes dhe ato me shenja të tjera nuk përfshihen. UDP parazgjedh nuk bashkohet; aktivizohet vetëm me `coalesce_with(batch, true)`, për rrugët dërgimtare ku ofshimi i fragmenteve UDP është marrëveshje.

Agregimi respekton kufirin e gjatësisë së ngarkesës 16-bit të IPv6 dhe kufirin e bllokut të puilit: kur tejkalojnë, agregimi aktual mbaron dhe fragmentet pasuese bëhen kokë të ri agregimi. Çdo agregim i ndryshuar rieksperton shumën e kontrollit të transportit vetëm një herë në fund të partisë; pacovat e paluajtura mbajnë shumën e kontrollit origjinale.

`UDP_GSO_SEG_MAX` është kufiri i fragmenteve që bërthama pranon në një superpacovë të vetme UDP GSO (bërthamat e vjetra: 64); agregimi në anën e dërgimit nuk duhet ta tejkalojë.

### Fragmentimi i dërgimit

`gso_split` ndan një superpacovë TCP/UDP sipas `PktMeta::gso_size` dhe i shton në partinë dalëse; fragmenti i fundit merr bajtet mbetur. Çdo fragment trashëgon `net_id` dhe `flow_hash` nga pacova e burimit dhe pastron deskriptorin GSO. `gso_split_with` lejon specifikimin e rezervave të kokës/fundit për çdo fragment, që radha t'i mbajë premtimet e veta gjeometrike.

`GSO_SEG_MAX` kufizon numrin e fragmenteve të zbërthura në një herë, duke shmangur që një `gso_size` shumë i vogël të shndërrojë një pacovë në dhjetëra mijëra ndarje. Një superpacovë me ngarkesë zero ende prodhon një pacovë të zakonshme. Fragmentet TCP rritin numrin e sekuencës dhe ruajnë vetëm `FIN`/`PSH` në fragmentin e fundit; fragmenti i parë ruan `CWR`.

Në dështim të fragmentimit, fragmentet hyrëse që u shtuan tashmë në partinë dalëse ende ekzistojnë; thirrësi duhet të rikthejë ose të hedhë atë parti, pa ia lejuar që të shkojë në rrjetë në gjendje të përgjysmë.

`wire_ready` e rishkruan partinë tërësisht në formë që pajisja pa ofshim mund ta dërgojë direkt: superpacomë zëvendësohen me fragmentet në rendin origjinal, shumet e kontrollit të mbetura plotësohen në vend. Pacovat që nuk mund të rishkruhen hiqen nga partia, në vend që të gjitha raundet të dështojnë, sepse çdo pacovë e mbetur duhet të mund të shkojë në rrjetë ashtu siç është. Kur partia nuk ka pacoa me ofshim, bëhet vetëm një kontroll i deskriptorit, pa prekur të dhënët.

### Mjetet e testit

Veçoria `test-util` ofron ndërtues pakeash `udp6`, `udp6_flow`, `tcp6` me shuma kontrolli të sakta, si dhe `echo_swap` që ndërndërron adresat dhe portat dhe rieksperton shumën e kontrollit, të përbashkëta për testet, shembullat dhe suitat bazë.

## Përdorimi

Flukse poshtë përputhet me `examples/pkt_pool.rs`: ndajmë një pacovë nga puili, shkruajmë ngarkesë IPv6/UDP, dekodojmë kokën dhe pastaj plotësojmë shumën e kontrollit.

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
    let view = Ipv6View::parse(pkt.payload()).ok_or("Nuk është pacovë IPv6")?;
    (view.flow_hash(), view.payload_len(), view.dst_port())
  };

  // Fusha e shumës së kontrollit është zero në origjinë; fill_l4_csum e plotëson në vend.
  if !fill_l4_csum(pkt.payload_mut()) {
    return Err("Dështim i llogaritjes së shumës së kontrollit".into());
  }
  println!(
    "flow_hash={flow_hash:#x}, payload_len={payload_len}, dst_port={dst_port:?}, headroom={}, tailroom={}",
    pkt.headroom(),
    pkt.tailroom()
  );
  Ok(())
}
```

## Interfasi

### `PktPool::alloc_one`

Zgjidh nivelin më të vogël të përdorshëm sipas `headroom + tailroom + cap` dhe ndaj një pacovë bosh. Kur të triat janë zero, mbaron mbipopimi i shtojcës ose s'ka nivel që kap, kthen `NoSpace`. Niveli mund të jetë më i madh se kërkesa; mbeturimi përfshihet në rezervën e fundit.

### `PktBuf::rx_buf_mut`

Kthen dritaren e shkruarshme nga `head - prefix` deri në fundin e bllokut; bajtet mbeten në gjendje "ndoshta të pa-inicializuara". Backendi vendos treguesin e leximit të bërthamës direkt në këtë dritare, pa pastrim paraprak.

### `PktBuf::commit_rx`

Pas kthimit të thirrjes së prujimit, `total` bajtet e shkruar në fakt miratohen si ngarkesë dhe pika e fillimit lëviz përpara me `prefix`. Kjo është metodë `unsafe`: kur kthen `true`, bërthama duhet t'i ketë inicializuar tashmë `total` bajtet e para të dritares.

### `PktBuf::put_payload`

Shton një segment bajtesh në fundin e ngarkesës, duke shkruar direkt në zonën e destinuar pa pastrim paraprak. Kur hapësira mungon kthen `false`; pacova mbetet e paluajtur.

### `PktBatch`

`new` parashpall një parti sllitash; `with_capacity` përcakton kapacitetin; `drain` dhe `drain_prefix` ruajnë vektorin nënës dhe zbrazin elementet; `retain` ruaj në vend pacovat që plotësojnë kushtet. Partia implementon gjithashtu `TunBatch`, prandaj `alloc_one` mund të ndajë direkt nga puili i vet.

### `Ipv6View::parse`

Dekodon kokën fiks të IPv6 dhe verifikon gjatësinë e deklaruar të ngarkesës. Pama e kthyer e shfrytëzon parafiksen e pacoves; leximet/shkrimet pasuese duhet të përfundojnë shfrytëzimin sa më herët.

### `Ipv6View::should_keep`

Vendos nëse ruhet sipas adresës së destinacionit. Ekuivalente me `should_keep(pkt, cfg)` të veçuar, e cila është thjesht kombinimi i dekodimit me vendosjen.

### `Ipv6View::flow_hash`

Kthen hash-in e fluxit, i përdorur për zgjedhjen e radhës dhe ruajtjen e afinitetit të fluxit. Kokat e zgjatura nuk shkaktojnë gabim; thjesht pjesa e porteve trajtohet si e paletueshme.

### `FlowKey`

Identiteti i fluxit i përbashkët midis GRO dhe mux. `FlowKey::new(src, dst)` ndërt një çelës me çift adreshash nga dy adresa `u128`; `addr_hash` kthen hash-in e çiftit të adresave, për bucket-in e keshit të fluxit mux. Fushat janë pjesë e implementimit të brendshëm dhe nuk i përkasin interfaseve publike.

### `fill_l4_csum`

Plotëson shumën e kontrollit për pacova TCP/UDP me kokë fiks të IPv6. Pranon vetëm kokat e transportit që ky crate i dekodon plotësisht; protokole të tjera ose pacoa të deformuara kthejnë `false`.

### `GroTable::coalesce`

Bashkon në vend dhe kthen numrin e bashkimeve. `coalesce_with(batch, udp)` kontrollon nëse bashkon UDP; rrugët dërgimtare që nuk kanë marrëveshje për ofshim fragmentesh UDP duhet të kalojnë `false`.

### `gso_split` / `gso_split_with`

Ndan superpacovën sipas deskriptorit dhe e shton në partinë dalëse. Parazgjedhja përdor 128/32 bajte rezervë; kur radha mban gjeometri tjetër, përdoret `gso_split_with`.

### `GSO_SEG_MAX`

Kufiri i fragmenteve të zbërthura në një `gso_split` të vetëm, i fiksuar në 2048.

### `wire_ready`

Rishkruan të gjitha pacoat në parti me GSO ose me shuma kontrolli të paplotësuara në pacoa të zakonshme gati për rrjetë. Kur nuk ka pacoa me ofshim, kostoja është vetëm një kontroll i deskriptorit për çdo pacovë.

### Funksionet ndihmëse të shumës së kontrollit

- `inet_csum(data, initial)`: shton një segment bajtesh sipas RFC 1071 në shumën fillese 64-bit të thirrësit.
- `csum_fold(acc)`: thyen akumulatorin 64-bit në shumë 16-bit me komplement në 1.
- `ipv6_pseudo_sum(src, dst, l4_len, proto)`: shuma e pjesshme e kokës së rreme të IPv6.
- `compute_partial_csum(...)`: kthen fidën e shumës së kontrollit që pajisja e ofshimit mund ta vazhdojë direkt.

### Konstantet e protokollit

`IPV6_HDR_LEN` është 40; `PROTO_TCP`, `PROTO_UDP`, `PROTO_ICMPV6` janë përkatësisht 6, 17, 58, të përdorura për ndërtimin e pakeve dhe vendosjen në dekodim.

### Funksionet ndihmëse të gjeometrisë dhe filtrimit

- `block_byte(headroom, tailroom, mtu)`: kthen numrin e bajeve të bllokut të puilit ku bie kjo gjeometri; kthen `None` kur nuk kap.
- `block_cap(headroom, tailroom, mtu)`: kthen kapacitetin e ngarkesës së këtij blloku pa rezervat e kokës/fundit; kthen `None` kur nuk kap.
- `cfg_fits_block(headroom, tailroom, mtu)`: vlerëson nëse gjeometria e prujimit të pakeve kapet në bllokin maksimal të puilit; koka fiks e IPv6 është e përfshirë.
- `max_block_byte()`: kufiri i bllokut të puilit.
- `should_keep(pkt, cfg)`: dekodon dhe vendos nëse një pacovë duhet të ruhet; `FilterCfg::strict()` heq adresat e destinacionit lokal të lidhjes dhe atë grupore.

### Ndërtuesit e pakeve për test

Veçoria `test-util` eksporton `udp6`, `udp6_flow`, `tcp6` dhe `echo_swap`. Ato prodhojnë pacoa me shuma kontrolli të sakta, të ripërdorura për testet, shembullat dhe suitat bazë, pa u futur në ndërtimet e publicuara.

## Varësitë

- [itun_trait](https://crates.io/crates/itun_trait): kontrata e pakeve dhe partive, `PktMeta` dhe `TunError`.
- [hio_buf](https://crates.io/crates/hio_buf): puili i blloqeve me rrjetë faqeje dhe nivelët e madhësisë.
- [ihash](https://crates.io/crates/ihash): hash-i i fluxit.

## Detajet e vlerësimit të performancës

${ ./bench/detail.md }
