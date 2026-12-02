# itun_bench

`itun`-ren paketa-prozesamendua eta amaiera-amaierako prestakuntza-marra suitea.

Tramezua, unitate bakoitzeko P50/P99 atzerpena, RSS, testuinguru-aldaketetako zenbaketa eta irteerako hatz-marka zehatza unifika daitekeen moduan biltzen du; privilegio gabeak memoria-gailuetan exekuta daiteke, eta TUN gailu errealekin beste inplementazioak konpara daitezke.

Tresna hau lan-eremuan erabiltzeko da, kanporatzen ez da; sarrera `examples/bench.rs` da, eta bi `harness = false` `[[bench]]` sekzio ditu.

## Prestakuntza-ebaluaketa

${ ./bench.md }

## Erabilera oinarrizkoa

```sh
# Bi suite exekuta eta JSON formatuan irteera
cargo run --profile bench --example bench -p itun_bench -- --json all

# Paketa-prozesamendua neurtu soilik
cargo run --profile bench --example bench -p itun_bench -- pkt --json

# TUN errealeko loopback-a gehitu; /dev/net/tun, utun edo Wintun irekitzeko baimuna behar da
cargo run --profile bench --example bench -p itun_bench --features cmp -- tun --real-tun --json
```

Gainera, harness bakarra zuzenean exekuta daiteke:

```sh
cargo bench -p itun_bench --bench pkt_bench
cargo bench -p itun_bench --bench tun_bench -- --real-tun
```

## Suiteak

### Paketa-prozesamendu suitea

Gailurik ireki gabe, `itun_pkt` eta `itun_mux`-en bidea beroa zuzenean neurtzen da.

| Eszenatokia | Edukia | Unitatea |
| --- | --- | --- |
| `ipv6_parse` | Luzeera finkoko IPv6 goiburua deskodetu eta helburu-helbidearen arabera iragosi; bideragarriko, lotura-lokalakoa eta multicast paketak nahastuta | `pkt` |
| `l4_csum_tcp` / `l4_csum_udp` | TCP/UDP balioztapen-batura berri idatzi | `pkt` |
| `gro_tcp` / `gro_udp` | Fluxu beraren segmentu-bat jasotzeko agregazioa | `batch` |
| `gso_tcp` / `gso_udp` | Super-paketa baten bidatze-segmentazioa | `split` |
| `mux_cache_hit` | Fluxu-cache-a eragiten duenean banaketa | `batch` |
| `mux_lpm_miss` | Cache-a huts eginda aurrez-aterat luzeenarekin bat egiten du | `batch` |

### Amaiera-amaierako suitea

`serve_local` lehenetsi eszenatokiak `MockTunPair`-ean ziklo osoko loopback exekutatzen du: kontrako aldeak eskakizunak injezatzen ditu, sare birtualak helbideak eta portuak trukatzen ditu bueltatzeko, eta kontrako aldeak erantzunak kontsumitzen ditu. Doa-berri bakarrak gailuko jaso, iragosi, pool-esean, sare-banaketa eta gailu-bidatzea estaltzen du.

`--real-tun` `real_tun` eszenatokia gehitzen du, gailu errealean loopback bera exekutatuz:

- Linux: `itun+vnet_hdr` eta `itun` konfigurazioak bi.
- macOS: `utun`-ean `itun`.
- Windows: Wintun-en `itun`.

`cmp` ezaugarria gaituta, eszenatoki errealek `tun-rs` konparazio-lerroa ere exekutatzen dute.

### Neurtzeko irizpidea

Eszenatoki bakoitzak lehenik karga-bat kalibratzen du, lagin bat helburu-leiara hurbil jarraitzen duen bitartean, eta gero 31 lagin bildzen ditu.

Bi suiteek gailuk benetan bultzatutako karga-byteetan oinarritzen dira, beraz plataforma desberdinetako lerroak zuzenean irakur daitezke elkarren artean.

Lerro bakoitzak honako hauek ematen ditu:

- `p50_ns` / `p99_ns`: unitate bakoitzeko lanaren bitarteko eta 99. zentiloko denbora.
- `mpps` / `throughput_gbps`: bitarteko laginaren paketa- eta byte-kopurutik eratorritako balioak.
- `rss_kib`: prozesuaren gailurko oron-residente memoria.
- `sys_cnt` / `ctx_sw`: boluntarioa eta boluntario-ez den testuinguru-aldaketa; Windows-ek ez du kopuru baliokiderik, bi zutabeak beti zero dira.
- `parity`: eszenatoki horren irteeraren hatz-marka zehatza.

Bi amaiera-amaiera eszenatokien hatz-markak gailuk benetan bidalitako bytetan oinarritzen dira; okerreko paketa bueltatzeak hatz-marka aldatzen du, eta paketa ez bueltatzeak lerroa saltzat bihurtzen du.

Helburu-joan-berri kopurua lortu ez duenak, gailua irekitzeak huts egin duenak edo neurtzean akatsak lortu diren lerroak lerro osoa saltzat markatzen dira, eta ez dute parte hartzen txosteko hatz-markaren konparaketan.

## Komando-lerroaren argumeatuak

Exekutze-une argumeatuak `--`-ren ondokoan daude:

- Posizio-argumeatuak `pkt`, `tun`, `all`: suite-a aukeratzeko; lehenetsia `all`.
- `--json`: irteera estandarran JSON txostena inprimatzen du, ostalarri anitzeko bildu-eskriptuak parses deiteko.
- `--real-tun`: pribilegioak behar dituen gailu errealeko eszenatokiak gehitzen ditu.
- `--sec <segundo>`: lagin bakoitzeko helburu-leihoa, `0.001` eta `1.0` tartean; lehenetsia `0.05`.
- `--filter <azpi-katea>`: eszenatokiaren edo inplementazioaren izenean azpi-katea hori duten lerroak bakarrik mantentzen ditu.
- `--bench`: Cargo-ak `harness = false` helburuari bidaltzen dioen marka; programak ez du kontuan hartzen.

`--features cmp` Cargo-k konpilatze-une ezaugarria da, ez exekutze-une argumeatua; `tun-rs` konparazio-inplementazioa binarioan konpilatzen du.

Ezagutze gabeko argumeatuak akats estandarran inprimatu eta galdira uzten dira; zapeta-eskriptuak bere argumeatuak gehi ditzake luze denbora-bildurak ez eteteko.

## JSON txostena

```json
{
  "parity": "0123456789abcdef",
  "meta": {
    "os": "linux",
    "arch": "x86_64",
    "cpu": 8,
    "model": "CPU modeloa"
  },
  "row_li": [
    {
      "scene": "ipv6_parse",
      "imp": "itun",
      "unit": "pkt",
      "iter": 0,
      "p50_ns": 0.0,
      "p99_ns": 0.0,
      "mpps": 0.0,
      "throughput_gbps": 0.0,
      "rss_kib": 0,
      "sys_cnt": 0,
      "ctx_sw": 0,
      "parity": "fedcba9876543210",
      "skip": ""
    }
  ]
}
```

Zenbaki-eremuak posizioa adierazten dute soilik, ez dira neurtze-emaierak.

Eremuen azalpena:

- `parity`: ez-saltzatutako lerroetako `eszenatoki/inplementazioa:irteera-hatz-markak` bakarrik estaltzen ditu; ordenatuta eta hash-ez, denborarekin ez du zerikitzik, beraz ostalarri desberdinetan, era desberdinetan, irteera berdinak badira balio bera lortzen da.
- `meta`: operazio-sistema, arkitektura, erabilgarriko paralelismo-maila eta posiblea den neurriko CPU modeloa.
- `unit`: neurten denbora-unitate bakoitzeko exekutatzen diren eremaldiak, adibidez, paketa bat, bat-lerro bat edo segmentazio bat.
- `iter`: lagin bakoitzak eduki dituen unitate kopurua.
- `skip`: hutsik ez bada, lerroa neurtu ez dela adierazten du; gainerako zenbaki-eremuak zero dira.

Saltzatutako lerroak ez dute txosteko hatz-markan parte hartzen: baimun huts batek edo gailu okupatuak irteera ziurgabea izatea esan nahi ez du; bildu-eskriptuak bereiziki konpara egiten du zein eszenatoki saltzatuta dauden eta zergatik.

## Ostalarri anitzeko bildua

`bench/bench.js`-k `~/.config/action/bench.js`-ko ostalarrien zerrendan ostalaria bakoitzean modu natiboan konpilatu eta bilketak egin ditu, emaitza lehenengoak `bench/data/<ostalaria>.json`-ean idatzi, ostalarri arteko hauskapenak egiaztatuta irudiak igo, eta baloratutako crate bakoitzaren `i18n/zh/bench.md` eta `bench/detail.md` fitxategietan laburpena eta xehetasunak erakutsi ditu: `itun`, `itun_pkt`, `itun_mux`, `itun_bench` eta sare-karte errealeko sarrerak dagokien `itun_linux`, `itun_mac`, `itun_win`.

```sh
./itun_bench/bench/bench.js                 # zerrendako ostalarri guztiak
./itun_bench/bench/bench.js --local         # ostalarri lokalak bakarrik
./itun_bench/bench/bench.js --host n1,winyx # ostalarri zehatzak
./itun_bench/bench/bench.js --real-tun      # gailu errealeko lerroak gehitu, --features cmp erabiliz
./itun_bench/bench/bench.js --render        # ez da biltzen; cache-aren arabera berriro errendatzen du
./itun_bench/bench/bench.js --offline       # dauden SVG loturak gordetzen ditu; ez du kargatzen
./itun_bench/bench/bench.js --timeout 1800  # ostalarri bakoitzako muga absolutua; lehenetsia 1800 segundo
```

Bildua denbora-probizio direktorioan idazten da; beraz ostalarria huts egiten duenean edo muga gainditzen duenean aurreko emaitza ona mantentzen da, erdirako idatzitako fitxaterik ez da ziklo honetan nahasten.

- Huts egin duten ostalarriak ziklo honen batuketatik kentzen dira; gainerakoek egiaztatze eta errendatze jarraitzen dute. Ostalarri bakarra geratzen bada soilik geratzen da ziklo osoa.
- Konpara egiten da: saltzatu-multzoa, txosteko hatz-marka, loopback taldearen eta gailu errealeko taldearen lerro partekatuen hatz-marka, eta gailu errealeko lerroen barneko hatz-marka.
- `--render --offline` cache-a bakarrik irakurten du taulak eta grafikoiak berriro sortzeko.

## Gailu errealekin eta konparaketa

Eszenatoki errealek `/dev/net/tun` (Linux), `utun` (macOS) edo Wintun (Windows) irekitzeko baimuna behar dute, eta ostalariaren helbide- eta bidea-taulak aldatzen dituzte. Ostalarri berezian edo izen-espazio bereiztuan exekutatzea gomendatzen da.

- Linux-ek normalean `CAP_NET_ADMIN` behar du; macOS-k root; Windows-ek administratzaile baimuna.
- Baimunik ez duten ostalarriek gailu errealeko lerroak saltzat markatzen dituzte, ez ziklo osoa geratzen dute.
- Windows-en bi inplementazioek `wintun.dll` berenak deskriptzen dute; lehenetsi ez den kokalekua behar bada `ITUN_WINTUN_DLL` ezarri, eta bildu-eskriptuak urruti exekuzio-ingurunera pasatzen du.

`tun-rs` konparazioa `cmp` ezaugarria gaituta soilik dago. IPv6 helbide, MTU eta UDP loopback trafikoa bera erabiltzen du; neurtze irizpidea `itun` lerroaren bera da, beraz ostalarri berean dauden lerroak zuzenean irakur daitezke elkarren artean.

Suite honen laburpena dokumentuaren hasierako «Errendimendu-balorazioa» atalean aurkitzen da; eszenario guztien eta sare-karte errealen xehetasunak, berriz, dokumentuaren amaieran dagoen «Errendimendu-balorazioaren xehetasunak» atalean; crate bakoitzaren atal dagokina datu-ziklo berdinari esker sortu da.

## Probak

Txostenean isiltasunez akatsak sor ditzaketen kalkuluak `tests/`-ek estaltzen ditu: P50/P99 interpolazioa, abiadura-bihurketa, eta saltzatu lerroek ez dutela txosteko hatz-markan parte hartzen. `test-util` ezaugarria gaituta exekuta:

```sh
cargo test -p itun_bench --features test-util
```

## Prestakuntza-ebaluaketa xehetasunak

${ ./bench/detail.md }
