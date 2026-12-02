# itun_mac

macOS `utun` sērvektoru nosūtīšana un saņemšana ar natīvo BSD kontroles apakšslūku.

Ar XNU `recvmsg_x` / `sendmsg_x` vienu sistēmas izsaukumu pārvieto līdz 64 datapakotus, izmantojot divus `iovec` segmentus, lai atdalītu 4 baitu protokola ģimenes virsrakstu no IPv6 krēsla; saņemšanas ceļš krēslu nepārvieto un nenulles.

Kontroles plāns tieši lieto BSD `ioctl` un `PF_ROUTE` maršruta ziņojumus, neizpildot `ifconfig` vai `route` procesus.

## Veiktspējas novērtējums

${ ./bench.md }

## Galvenās iespējas

### Sērvektoru apmaiņa

Viena `utun` kontroles ligznas ir viena rinda neatkarīgi no konfigurēto rindu skaita; daudrzaru režīmā auglāka līmeņa izkļauj straumi pa vienu rindu, izmantojot straumes hash.

`MacTunQueue` atverot meklē privātos simbolus `recvmsg_x` un `sendmsg_x`:

- Ja simboli ir pieejami, viens izsaukums pārvieto līdz 64 pakotus.
- Ja kaste slēpj simbolus, automātiski atgriežas pie viena `recvmsg` / `sendmsg` katrai paketei.

Saņemšanas sloti iepriekš piesaka krājuma pakotes; otrais iovec tieši norāda uz pakotes krēslu, pirmais — uz 4 baitu protokola ģimenes darba zonu. Pēc ierakstīšanas kodols sūta tikai faktisko garumu, nekopē un nenulles.

Nosūtīšana katram slotam atjauno IPv6 ģimenes marķieri, pēc tam nosūta ar diviem iovec segmentiem; viena saņemšanas kārta pārklāj šos darba slotus, tādēļ katru reizi tiek atjaunoti ieraksti.

Tukša rinda apturas ar `hio` kqueue gatavības gaidīšanu; rinda, kas tikko saņēmusi pakotus, vispirms veic vairākus nekavējoties atkārtojumus, pēc tam apturas. Bez `hio` runtime atgriež `NotSupported`.

Saņemšanas slotu pieļaujamais kadrā garums nosaka krājuma bloks, atņemot virsraksta un apakšdaļas rezervējumus, tādēļ `mtu_bound` var būt mazāks par bloka izmēru; kadrā, kas pārsniedz robežu, netiek saņemti.

### Kontroles plāns

`MacTunCtl` pārvalda saskarnes iekļūšanu/izslēgšanu, MTU, IPv6 adreses un maršrutus:

- Saskarnes karogi un MTU tiek veikti ar `SIOCGIFFLAGS` / `SIOCSIFMTU`.
- Adreses tiek veiktas ar `SIOCAIFADDR_IN6` / `SIOCDIFADDR_IN6`, pievienojot ar `IN6_IFF_NODAD`.
- Maršrutus tiek veiktas ar `PF_ROUTE` ligznas `RTM_ADD` / `RTM_DELETE`.

Mainot adreses prefiksu, vispirms dzēš veco formu, pēc tam pievieno jauno, jo Darwin pieņem sekundāro alias, bet saglabā veco masku. Adreses dzēšana neparaksta kodola maršruta rindu, tikai snapšotā noņem nostiprināto prioritāro avotu: kodols saglabā šo rindu un ļauj sistēmai izvēlēties citu avota adresi; pārveide drīzāk var izdzēst maršrutu.

Mainot adreses prefiksu, nostiprinātais maršruts vispirms tiek fiksēts, pēc adreses atjaunošanas to atkārtoti uzstāda:

- Dzēšanas kļūda: snapšots pārvērsts par avotu neesošu formu.
- Dzēšana izdevusies, bet atkārtota pievienošana ar avotu neizdevusies: mēģina pievienot vienu maršrutu bez avota, lai izvairītos no galamērķa melnā cauruma; snapšotā noņem šo rindu tikai tad, ja arī šis atgriešanās ceļš neizdodas.

Maršruta snapšots katram galamērķa prefiksam saglabā tikai vienu ierakstu, jo maršruta ligznas der atbilstību galamērķim ar masku. Pievienojot, `EEXIST` norāda, ka maršruts ar šo prefiksu jau eksistē, bet nav garantija, ka to uzstādījis šis rokturis, tādēļ tas netiek reģistrēts snapšotā; dzēšana nosūta tikai snapšotā reģistrētos galamērķus, lai izvairītos no kļūdainas saimnieka pašu maršrutu dzēšanas.

## Lietošana

`utun` vienības nosaukumu piešķir kodols, tādēļ vispirms atver rindu, lai saņemtu nosaukumu, pēc tam nosaukumu, MTU un rindas maksimālo robežu nodod kontroles plānam:

```rust
use itun_mac::{MacTunCtl, MacTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(MacTunCtl, MacTunQueue), Box<dyn std::error::Error>> {
  let queue = MacTunQueue::open(cfg)?;
  // Kontroles plāns vispirms piemēro MTU un iedarbina saskarni.
  let mut ctl = MacTunCtl::open(queue.name(), cfg.mtu, queue.mtu_bound())?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue))
}
```

Pakotu nosūtīšana un saņemšana ir identiska citām apakšslūkām:

```rust
use itun_mac::MacTunQueue;
use itun_pkt::{PktBatch, PktPool};
use itun_trait::TunQueue;

async fn serve(queue: &mut MacTunQueue) -> itun_trait::Result<()> {
  let mut batch = PktBatch::new(PktPool::new());
  queue.recv_batch(&mut batch).await?;
  queue.send_batch(&mut batch).await?;
  Ok(())
}
```

## Tiesības

`utun` kontroles ligznas izveide, saskarnes karogu un MTU maiņa, adresu un maršrutu pievienošana un dzēšana prasa root tiesības.

Ja tiesības nav pietiekamas, kļūda tiek attēlota kā `TunError::PermissionDenied`. Krāte pati sevi nepapilda; ja jāpilda kā sistēmas pakalpojums vai jāpapilda, var izmantot [elev](https://crates.io/crates/elev) kopā ar `itun` `hot` funkciju.

## Saskarne

### `MacTunQueue::open`

Atver `utun` rindu pēc `TunCfg`. Tukšs nosaukums vai `utun` ļauj kodolam piešķirt vienību, `utun<N>` pieprasa noteiktu vienību. Atgriež kļūdu, ja konfigurācija ir nederīga, saņemšanas ģometrija nepiepīta krājuma blokā vai ligznas iestatījumi neizdevušies; bufera optimizācijas kļūda neietekmē atvēršanu.

### `MacTunQueue::name`

Atgriež kodola piešķerto saskarnes nosaukumu.

### `MacTunQueue::mtu_bound`

Atgriež maksimālo MTU, ko var saņemt, ņemot vērā pašreizējo krājuma bloku un rezervējumu. Kontroles plāns to izmanto, lai noraidītu MTU, kas saņemšanas laikā tiktu saīsināts.

### `MacTunCtl::open`

Atver kontroles plānu, piemēro MTU un iedarbina saskarni. `max_mtu` parasti nodod `queue.mtu_bound()`; MTU, kas mazāks par IPv6 minimālo vērtību, atgriež `InvalidMtu`, kas lielāks par augšējo robežu, atgriež `NoSpace`.

### `MacTunCtl` `TunCtl` realizācija

Nodrošina `name`, `if_idx`, `mtu`, `set_mtu`, adresu un maršrutu pievienošanu/dzēšanu un atpakaļlasīšanu. Adresu un maršrutu dzēšana ir idempenta; maršrutu atbilstība pēc galamērķa.

## Atkarības

- [itun_trait](https://crates.io/crates/itun_trait): rindas, kontroles plāns un adreses tipi.
- [itun_pkt](https://crates.io/crates/itun_pkt): krājums, IPv6 analīze, pārbaudes summas un fragmentācija.
- [hio](https://atomgit.com/net3/hio): `watch` funkcijas sniegto kqueue gatavības gaidīšanu.
- [libc](https://crates.io/crates/libc): Darwin kontroles ligznas, ioctl un maršruta ziņojumi.

## Veiktspējas novērtējuma detaļas

${ ./bench/detail.md }
