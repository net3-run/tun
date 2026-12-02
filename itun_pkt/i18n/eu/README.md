# itun_pkt

IPv6 puruko kartxa birtualerako pakete-pila, goiburuen analisia, zarata-iragazketa, egiaztapen-batura eta GRO/GSO motorra.

Plataformaren atzealdeak erabiltzen du paketeak jasotzeko eta bidaltzeko; sare birtualak kapsulatzea eta zatiketarako erabiltzen du; bi aldeek partekatzen dute buffer geometria bera, karga mugitzeko edo zerotzatzeko bide berrona saihesteko.

[hio_buf](https://crates.io/crates/hio_buf) oinarritutako nukleo bakarreko memoria-pila, orri-berdintako blokeetan mailakatuta banatzen dena.

## Prestazio-ebaluazioa

${ ./bench.md }

## Gaitasun nagusiak

### Ez da zerotzatutako buffer

`PktPool`-k `hio_buf::BufPool` paketeek behar dituzten lau tamaina-mailara murtasitzen du, eta `alloc_one` deialdi baten bidez betetzen du eskaera.

`PktBuf`-k kargaren hasier-puntua, luzera eta hasieratutako tartea (`init_lo..init_hi`) erregistratzen du. Bloke berriak ez dira zerotzatzen; APIak ez-hasieratutako byteak `&[u8]` gisa erakutsi behar dituenean bakarrik betetzen dira muga horiek, beraz pakete-jasotze bideak ezin du zerotzatze-fluxuak sortu.

Goiburuko eta ondoko alborak pointer desplazamenduak dira: `push_head` / `pull_head`, `push_tail` / `pull_tail` aldaketek ez dute karga mugitzen, eta `spare_head_mut` eta `spare_tail_mut`-k zuzenean idazten dute alboratutako eremuan, aurkeztu aurretik.

Lehenetsita goiburuko eremua 128 byte da, ondoko eremua 32 byte, eta parteka berretik aurretik 64 postu alboratuta. `block_byte`-k emandako geometriak pila-blokean sartzen diren tamaina itzultzen du; `block_cap`-k goiburu eta ondoko eremua kendutako ondoren karga-gaia itzultzen du; `cfg_fits_block`-k jasotzeko geometriak pila-bloke handienean sartzen duen egiaztatzen du (IPv6 goiburu finkoak barne); `max_block_byte`-k pila-blokearen muga ematen du.

### Analisia eta iragazketa

`Ipv6View::parse`-k muga-egiaztapeta bakarrik egiten du IPv6 goiburu finkoan, eta goiburuak adieraztutako karga-luzera araberan ikuspegia mozten du; bertsioa 6 ez denean edo adierazitako luzera buffera gainditzen denean, `None` itzultzen du.

`flow_hash`-ek pakete banakarekin aldatzen ez diren eremuak soilik hashatzen ditu: isil-izena, iturri/lehengoa helbideak, hurrengo goiburua, eta goiburu finkoaren ondoko TCP/UDP/SCTP portuak. Karga-luzera, trafiko-klasea eta salto-kopuruak ez dira kontuan hartzen, beraz isil bereko tamaina desberdineko paketeak kate berean sartzen dira.

Portuak irakurtzeko, garraio-mailako goiburua goiburu finkoaren ondoren zuzenean egon behar du; goiburu hedatuak daudenean `src_port` eta `dst_port`-k `None` itzultzen dute, goiburuen bidaia egin gabe.

`should_keep`-k helburu-helbidearen arabera soilik iragazten du, helburu-helbideak paketea makinako lokalera bidaliko den determinatzen duelako. `FilterCfg::strict`-k `fe80::/10` eta `ff00::/8` biak aldi berean botatzen ditu; IPv6 ez diren paketeak beti botatzen dira.

### Isil-identitatea

`FlowKey` GRO eta mux-en artean partekatutako isil-identitatea da. `FlowKey::new(src, dst)` bi `u128` helbidekin helbide-parra soilik duen gakia eraikitzen du; `addr_hash`-k helbide-parren ohasha itzultzen du, mux isil-cacheak taldeak hautatzeko erabiltzen duena. Eremuak inplementazio barnekoak dira, ez dira interfaze publikora sartzen.

### Egiaztapen-batura

Egiaztapen-baturaren inplementazioak RFC 1071 jarraitzen du, ordena jatorrizkoan 32 biteko hitzak 8 bide paralleluko `u64` batura-kanalean batzen ditu, eta gero 16 biura tolestu, mendekotasun-kate luzeak saihesteko eta automatikoki bektorializatzeko erraztasuna emateko.

- `inet_csum`-k byte-tarte bat deitzaileak emandako batura hasierakoaan batzen du.
- `ipv6_pseudo_sum`-k IPv6 goiburu pseu-doaren batura egiten du; `compute_partial_csum`-k jaurtitzeko tresnak zuzenean jarraitu ditzakeen batura partziala itzultzen du.
- `fill_l4_csum`-k goiburu finkoko IPv6-en TCP/UDP paketeak onartzen ditu, tokian egiaztapen-batura eremua zerotzatzen du eta balio osoa idazten du; goiburua moztuta badago, luzera-eremuak berarekin bereizten du, edo protokoloa ezaugarria ez bada, `false` itzultzen du paketa aldatu gabe.
- Kalkuluen emaitza 0 bada, `0xffff` idazten da, aurrekoak zero-eremua "egiaztapen-batura ezgaituta" gisa ulertzea saihesteko.

### Jasotzeko elkartzea

`GroTable::coalesce`-k parteka baten barruan sei-txuleta (NetId barne) erabiliz isil bereko segmentuak linealki elkartzen ditu, bizirik dauden paketen jatorrizko ordena mantenduz, eta elkartutako kopurua itzultzen du.

Datuak dituzten TCP ACK segmentuak soilik elkartzen dira; eskuzkua, deskonexioa eta beste seinaleak dituzten segmentuak ez dira elkartzen. UDP ez da lehenetsita elkartzen; `coalesce_with(batch, true)`-k gaitzen du, UDP segmentuak jausteko akordua lortu den bidaltze bideetarako.

Elkarketek IPv6 16 biteko karga-luzera muga eta pila-bloke muga errespetatzen ditu: mugak gainditzean elkarte unekoa amaitzen da, eta hurrengo segmentuak elkar-kate berriaren buru bihurtzen dira. Aldatutako elkarte bakoitzak garraio-mailako egiaztapen-batura berriro kalkulatzen du partekaren amaieran behin; ez aldatutako paketeek jatorrizko egiaztapen-batura mantentzen dute.

`UDP_GSO_SEG_MAX`-k nukleoak UDP GSO super-pakete banak batean onartzen duen segmentu muga da (nukleo zaharretan 64), eta bidaltze aldeko elkarketak ez du muga hori gaindutu behar.

### Bidalketako zatiketa

`gso_split`-k TCP/UDP super-pakete bat `PktMeta::gso_size` arabera zatitzen du eta irteera-partekara gehitzen du, azken segmentuak gerora byteak hartzen ditu; segmentu bakoitzak iturri-paketaren `net_id` eta `flow_hash` jasotzen ditu, eta GSO deskriptorea garbitu egiten da. `gso_split_with`-k segmentu bakoitzeko goiburu eta ondoko eremuak zehaztu ahal izaten laguntzen du, kateak bere geometria-promesa betetzeko.

`GSO_SEG_MAX`-k zabaldura bakar bateko segmentu kopurua mugatzen du, `gso_size` oso txikiak pakete bat ehun aldiz banatzeko aukera saihesteko. Zero-karga super-paketeak pakete normal bat sortzen du oraindik. TCP zatiketatan sekuentzia-zenbakia handitzen da, eta azken segmentuan soilik `FIN`/`PSH` mantentzen dira; lehen segmentuan `CWR` mantentzen da.

Zatiketa huts egiten badu, irteera-partekara aurretik gehitutako segmentu lehenak oraindik daude; deitzaileak atzera egin edo parteka hori botatu egin behar du, erdiko produktua ezin da linean jarri.

`wire_ready`-k parteka osoa jaurtitzeko gaitasunik gabeko tresnekin zuzenean bidal daitekeen formara berridazten du: super-paketak jatorrizko ordenan segmentuak ordezten dira, egiaztapen-batura falta dutenak tokian osatzen dira. Ezin diren aldatu paketeak partekatik kendu egiten dira, parteka osoa huts egitea ez delako, geroko pakete bakoitzak jatorrizkoan linean jarri ahal izan behar duelako. Partekan jaurtita paketarik ez dagoenean deskriptorea egiaztatu behar duen behin soilik egin eta datuak ukitu gabe.

### Proba tresnak

`test-util` ezaugarriak egiaztapen-batura zuzenak dituzten `udp6`, `udp6_flow`, `tcp6` pakete-eraikitzaileak eskaintzen ditu, helbideak eta portuak trukatu eta egiaztapen-batura berriro kalkulatzen dituen `echo_swap`-rekin, probak, adibideak eta oinarri-tailuak partekatzeko.

## Erabilera

Hona halako prozesua `examples/pkt_pool.rs`-rekin bat datork: pilatik pakete bat banatu, IPv6/UDP karga idatzi, goiburua analizatu, eta gero egiaztapen-batura betetzea.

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
    let view = Ipv6View::parse(pkt.payload()).ok_or("IPv6 paketea ez da")?;
    (view.flow_hash(), view.payload_len(), view.dst_port())
  };

  // Egiaztapen-batura eremua hasieran zero da; fill_l4_csum-ek tokian beteko du.
  if !fill_l4_csum(pkt.payload_mut()) {
    return Err("Egiaztapen-batura kalkulua huts egin du".into());
  }
  println!(
    "flow_hash={flow_hash:#x}, payload_len={payload_len}, dst_port={dst_port:?}, headroom={}, tailroom={}",
    pkt.headroom(),
    pkt.tailroom()
  );
  Ok(())
}
```

## Interfazea

### `PktPool::alloc_one`

`headroom + tailroom + cap` arabera tamaina maila minimoa hautatu eta pakete huts bat banatu. Hiruak zero badira, baturak gainjartzen badu, edo mailarik ez badago, `NoSpace` itzultzen du. Tamaina maila eskuratuta baino handiagoa izan daiteke; gerora kantitatea ondoko eremura batu egiten da.

### `PktBuf::rx_buf_mut`

`head - prefix`-tik blokearen bukaera arte idazteko gaitasuneko berri bat itzultzen du; byteak "ezagututako" egoeran mantentzen dira. Atzealdeak nukleoko irakurketa-pointer-a zuzenean berri horretan jartzen du, aurretik zerotzatu gabe.

### `PktBuf::commit_rx`

Jasotzeko deia itzulita, idatzitako `total` byteak kargatzat aurkeztu eta hasiera `prefix` aurreratu. `unsafe` metodoa da: `true` itzultzen denean, nukleoak finestra horren lehen `total` byteak hasieratu behar ditu.

### `PktBuf::put_payload`

Byte-tarte bat kargaren ondoko eremura gehitzen du, helburu-eremura zuzenean idazten du aurretik zerotzatu gabe. Espazioa ez bada nahikoa, `false` itzultzen du, paketa aldatu gabe.

### `PktBatch`

`new`-k parteka berretik aurretik postuak banatzen ditu; `with_capacity`-k gaitasuna ezarri ahal izaten du; `drain` eta `drain_prefix`-k oinarrizko bektorea gordeta elementuak garbitzen dituzte; `retain`-k baldintzak betetzen dituzten paketeak tokian mantentzen ditu. Partekak `TunBatch` ere betetzen du, `alloc_one`-k bere piletik zuzenean banatzeko.

### `Ipv6View::parse`

Goiburu finkoko IPv6 analisia eta adierazitako karga-luzera egiaztatu. Itzultzen den ikuspegia paketaren aurrekoa maileguan du; irakurketa eta idazketa ondokoek mailegua ahalik eta azkarren bukatu behar dute.

### `Ipv6View::should_keep`

Helburu-helbidearen arabera paketea mantendu edo ez erabakitzen du. `should_keep(pkt, cfg)` independentearekin baliokidea da; azkenak analisia eta erabakia konbinatzen du soilik.

### `Ipv6View::flow_hash`

Isil-ohasia itzultzen du, kateak hautatzeko eta isil-ahinsua mantentzeko. Goiburu hedatuek ez dute akatsik sortzen; portu zatia irakurgabe gisa tratatzen da.

### `FlowKey`

GRO eta mux-en artean partekatutako isil-identitatea. `FlowKey::new(src, dst)` bi `u128` helbidekin helbide-parra soilik duen gakia eraikitzen du; `addr_hash`-k helbide-parren ohasha itzultzen du, mux isil-cacheak ontziak banatzeko. Eremuak inplementazio barnekoak dira, interfaze publikorako ez dira.

### `fill_l4_csum`

Goiburu finkoko IPv6-en TCP/UDP paketeentzat egiaztapen-batura betetzen du. Crate honetako guztiazko deskodifikatu daitekeen garraio-mailako goiburuak soilik onartzen ditu; protokolo bestelakoak edo deformatu paketeek `false` itzultzen dute.

### `GroTable::coalesce`

Tokian elkartzen du eta elkartutako kopurua itzultzen du. `coalesce_with(batch, udp)` UDP elkartzeak kontrolatzen du; UDP segmentuak jausteko akordurik ez duen bidaltze bideak `false` igorri behar du.

### `gso_split` / `gso_split_with`

Deskriptorea arabera super-paketea zatitzen du eta irteera-partekara gehitzen du. Lehenetsita 128/32 byte eremua erabiltzen du; kateak geometria bestelako promesa egiten badu, `gso_split_with` erabili.

### `GSO_SEG_MAX`

`gso_split` zabaldura bakar bateko segmentu muga, finkoa: 2048.

### `wire_ready`

Parteko GSO edo egiaztapen-batura faltako pakete guztiak linean zuzenean jarri daitezkeen pakete normal bihurtzen ditu. Jaurtita paketarik ez dagoenean, kostua deskriptorearen egiaztapeta bakar bat da pakete bakoitzeko.

### Egiaztapen-batura funtzio laguntzaileak

- `inet_csum(data, initial)`: byte-tarte bat RFC 1071 jarraituz deitzailearen 64 biteko batura hasierakoaan batzen du.
- `csum_fold(acc)`: 64 biteko batura-akumulatzailea 16 biteko osagarri-batura bihurtzen du.
- `ipv6_pseudo_sum(src, dst, l4_len, proto)`: IPv6 goiburu pseu-doaren batura partziala.
- `compute_partial_csum(...)`: jaurtitzeko tresnak zuzenean jarraitu ditzakeen egiaztapen-batura hazi itzultzen du.

### Protokolo konstanteak

`IPV6_HDR_LEN` 40 da; `PROTO_TCP`, `PROTO_UDP`, `PROTO_ICMPV6` hurrenez hurren 6, 17, 58 dira, pakete-eraikuntzarako eta analisia erabakietarako.

### Geometria eta iragazketa funtzio laguntzaileak

- `block_byte(headroom, tailroom, mtu)`: geometria hori sartzen den pila-blokearen byte-zenbakia itzultzen du; ez bada sartzen, `None` itzultzen du.
- `block_cap(headroom, tailroom, mtu)`: pila-bloke horretako goiburu eta ondoko eremua kendutako ondoren karga-gaia itzultzen du; ez bada sartzen, `None` itzultzen du.
- `cfg_fits_block(headroom, tailroom, mtu)`: jasotzeko geometriak pila-bloke handienean sartzen duen egiaztatzen du; IPv6 goiburu finkoa kontuan hartuta.
- `max_block_byte()`: pila-blokearen muga.
- `should_keep(pkt, cfg)`: paketea mantendu edo ez erabakitzen du analisia eginda; `FilterCfg::strict()`-k lotura-zerrenda lokalak eta multicast helburu-helbideak botatzen ditu.

### Proba pakete-eraikitzaileak

`test-util` ezaugarriak `udp6`, `udp6_flow`, `tcp6` eta `echo_swap` esportatzen ditu. Egiaztapen-batura zuzenak dituzten paketeak sortzen dituzte, probak, adibideak eta oinarri-tailuak erabiltzeko; ez dira libre eraikuntzan sartzen.

## Mendotasunak

- [itun_trait](https://crates.io/crates/itun_trait): paketeen eta parteken kontratua, `PktMeta` eta `TunError`.
- [hio_buf](https://crates.io/crates/hio_buf): orri-berdintako bloke pila eta tamaina mailak.
- [ihash](https://crates.io/crates/ihash): isil-ohasia.

## Prestazio-ebaluazio xehetasunak

${ ./bench/detail.md }
