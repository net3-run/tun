# itun_win

Windows Wintun kopīgo atmiņas gredzens un IP Helper vadības aizmugure.

Dinamiski ielādē `wintun.dll`, pievieno lasīšanas notikumus `hio` IOCP gaidīšanas pakas mehānismam un veic vienu nepieciešamo kopiju starp kopīgo gredzenu un poola paketēm.

Vadības plakne izsauc IP Helper pēc saskarnes LUID, iestatī MTU, atslēg dublētu adreses detekciju un pārvalda IPv6 adreses un maršrutus.

## Veiktspējas izvērtējums

${ ./bench.md }

## Galvenās iespējas

### Dinamiska Wintun piesaiste

`Wintun` pirmo reizi lietojot ielādē bibliotēku un atšifrē visus ieejas punktus; karajā ceļā tiek izsaukti tikai funkcijas rādītāji.

Noklusējuma ielādes secība:

1. Ceļš, ko norāda vides mainais `ITUN_WINTUN_DLL`.
2. `wintun.dll` izpildāmās datnes direktorijā.
3. Sistēmas noklusējuma meklēšanas secība.

Pirmie divi soļi tiek izpildīti pirmie, lai novērstu ļaundabīgu `PATH` ierakstu DLL piekapšanu, izmantojot vienkāršu datnes nosaukumu; ja ir pilnībā jāizvairās no noklusējuma meklēšanas, izplatīšanas laikā jāiestata vides mainais vai jānovieto DLL blakus izpildāmajai datnei.

Ja adapters ar tādu pašu nosaukumu jau pastāv, to tieši atver, citādi izveido; adaptera GUID ir izvedams no nosaukuma, tāpēc identitāte paliek stabila pēc restarta.

Wintun katram adapteram ir tikai viena kopīgo gredzenu pāris, tāpēc neatkarīgi no `queue_cnt` konfigurācijas tiek atvērts tikai viens rinda; daudzkodolu izmantošanu augšējā līmenī nodrošina straumes reiņa izkliede. Vienam adapteram ir atļauta tikai viena sesija; ja nosaukuma adapters tiek atvērts cita procesa, tiek atgriezts `AlreadyExists`.

### Paku saņemšana

`WinTunQueue` ņem pakas no saņemšanas gredzena, analizē un filtrē IPv6, kopē tās poola paketēs un nekavējoties atbrīvo gredzena slodzi.

Kad gredzens ir tukšs, sesijas lasīšanas gaidīšanas notikums tiek nodots `hio` IOCP gaidīšanas pakas tiltam, neaizņemot apstrādes viedīnu. Sinkronie notikumi nerada atvienošanās vai kļūdas ziņojumu, tāpēc gaidīšanai ir 1 sekundes limits; nākamā paku saņemšana pazudušo adapteru pārvērtīs par `ERROR_HANDLE_EOF`, nevis paliks pastāvīgi suspendēts.

Vienā paku saņemšanas darbā tiek apstrādātas maksimāli 64 kārtas, lai filtrēšanas vētra neatņemtu visu kodolu; gaidīšana notiek tikai tad, ja šajā kārtā vēl nav saņemta paka; ja paka jau ir saņemta, tā nekavējoties tiek atgriezta izsaukējam.

### Paku sūšana

Wintun nav segmentācijas vai pārbaudes sumas atdalīšanas; pirms sūšanas `wire_ready` izmanto, lai GSO superpaketes sadalītu parastos segmentos un pabeigtu pārbaudes summas.

Tad katram paka rezervē sūšanas gredzena slodzi, kopē ielādi un apstiprina:

- Ja gredzens ir pilns, vispirms vairākas reizes atdod izpildes tiesības, dodot adaptera viedienam laiku iztukšot gredzenu.
- Ja tā joprojām ir pilns, atlikušās pakas saglabā nākamajai kārtai un atgriež nosūtīto pakas skaitu.
- Ielādes tukšas pakas tiek uzskatītas par patērētām.

Neizdošanas gadījumā jau apstiprinātās priekšējās pakas tiek saglabātas ārpus lotes; izsaukējs izmet šīs pozīcijas, lai izvairītos no dublēšanas mēģinājuma gadījumā.

### Vadības plakne

`WinTunCtl` adresē pēc saskarnes LUID; adaptera pārsaukšana nepārvirza komandas uz citu saskarni.

Atverot saskarnes rindu iestatīt:

- `DadTransmits = 0`, jauniem adresēm nav jāgaida dublētu adreses detekcija.
- Atslēgt maršruta paziņojumus un pārvaldīto/stāvokļa konfigurāciju, lai izvairītos no sistēmas ievietotām adresēm, ko tunelis vēlāk dzēs.
- `NlMtu` izmanto konfigurēto vērtību.

Adresu un maršrutoņu snapshots tiek uzsākti no kodola atverot, tāpēc ierīces atvēršana paliek idempotenta:

- Pievienojot adresi, ja tā jau pastāv ar citu prefiksu, izlasīt esošo rindu un atjaunināt to ar jauno prefiksu.
- Neesošas adreses dzēšana tiek uzskatīta par sekmīgu.
- Maršrutus adresē pēc saskarnes, galamērķa prefiksa un nākamā hop; tiek instalētas un dzēstas tikai `MIB_IPPROTO_NETMGMT` on-link rindas.
- Maršruta dzēšana izdod tikai snapshots reģistrētos galamērķa prefiksus, lai izvairītos no nejaušas rindu dzēšanas, ko pēc `open` izveidojuši citi procesi.
- Sistēmas automātiski izveidotās rindas saskarnes adresēm netiek mainītas vai dzēstas.
- Windows forward rindām nav priekšroku avota lauka; `pref_src` tiek izmantots tikai keša atšķirībās; metric konfliktējošās rindās tiek uzrakstīts ar pieprasīto vērtību.

## Lietošana

Atvēršana no noklusējuma meklēšanas secības:

```rust
use itun_win::{WinTunCtl, WinTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(WinTunCtl, Vec<WinTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = itun_win::open(cfg)?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue_li))
}
```

DLL ceļa norāde:

```rust
use std::path::Path;

use itun_trait::TunCfg;

fn open_with_dll(cfg: &TunCfg, dll: &Path) -> Result<(), Box<dyn std::error::Error>> {
  // Atgriež LibLoad, ja ceļš neeksistē vai bibliotēku nevar ielādēt.
  let (_ctl, _queue_li) = itun_win::open_with_dll(cfg, dll)?;
  Ok(())
}
```

Paku saņemšana un sūšana ir saskaņota ar citām aizmugurēm:

```rust
use itun_pkt::{PktBatch, PktPool};
use itun_trait::TunQueue;
use itun_win::WinTunQueue;

async fn serve(queue: &mut WinTunQueue) -> itun_trait::Result<()> {
  let mut batch = PktBatch::new(PktPool::new());
  queue.recv_batch(&mut batch).await?;
  queue.send_batch(&mut batch).await?;
  Ok(())
}
```

## Tiesības un izplatīšana

Wintun adaptera izveide vai atvēršana, saskarnes un IP Helper adresu/maršrutoņu konfigurēšana prasa administratora privilēģijas.

`wintun.dll` ir jāizplatī kopā ar programmu; ielādes neizdošana atgriež `Error::LibLoad`, trūkst ieejas punktu atgriež `Error::Symbol`. Nepietiekamu tiesību gadījumā Win32 statuss tiek kartots uz `TunError::PermissionDenied`.

Crate pats sevi neuzlabo un neatskaita vadītāja pakas: Wintun vadītājs ir mašīnas līmeņa kopīgā resursa, ko pārvalda izplatītājs.

## Saskarne

### `itun_win::open`

Ielādē Wintun no noklusējuma meklēšanas secības, atver vai izveido adapteru, sāk sesiju un atgriež `(WinTunCtl, Vec<WinTunQueue>)`. Kļūda tiek atgriezta, ja konfigurācija ir nederīga, ģeometrija neietilpst poola blokos, bibliotēkas ielāde neizdodas vai Win32 izsaukums neizdodas.

### `itun_win::open_with_dll`

Tā pats kā `open`, bet DLL ielādē no eksplicīta ceļa; ja ceļš nav pieejams, atgriež `LibLoad`.

### `DLL_ENV`

Vides mainais nosaukums, kas pārceļ DLL ceļu, vērtība ir `ITUN_WINTUN_DLL`.

### `WinTunQueue`

Reģistrē `TunQueue<Batch = PktBatch>`, `queue_idx` vienmēr ir 0. Paku saņemšana kopē poola paketēs, paku sūšana pēc sadalīšanas raksta kopīgajā gredzenā.

### `WinTunCtl`

Reģistrē `TunCtl`, nodrošina `name`, `if_idx`, `mtu`, `set_mtu`, adresu un maršrutoņu pievienošanu/dzēšanu un atpakaļlasīšanu. MTU nevar pārsniegt atvēršanas vērtību; neesošas adreses vai maršruta dzēšana tiek uzskatīta par sekmīgu.

## Atkarības

- [itun_trait](https://crates.io/crates/itun_trait): rindas, vadības plakne un adreses tipi.
- [itun_pkt](https://crates.io/crates/itun_pkt): pools, IPv6 analīze un `wire_ready` segmentācija.
- [hio](https://atomgit.com/net3/hio): IOCP gaidīšanas pakas tilts, ko nodrošina `watch` īpašība.
- [windows-sys](https://crates.io/crates/windows-sys): Wintun ielāde un IP Helper izsaukumi.

## Veiktspējas izvērtējuma detalizācija

${ ./bench/detail.md }
