# itun_win

Windows Wintun bendros atminties žiedas ir IP Helper valdymo galinė dalis.

Dinamiškai kraunamas `wintun.dll`, skaitymo įvykiai prijungiami prie `hio` IOCP laukimo paketo mechanizmo, o tarp bendro žiedo ir paketo base atliekamas vienas būtinas kopijavimas.

Valdymo plokštė pagal sąsajos LUID kelia IP Helper, konfigūruoja MTU, išjungia dubliuoto adreso detekciją bei valdo IPv6 adresus ir maršrutus.

## Našumo vertinimas

${ ./bench.md }

## Pagrindinės funkcijos

### Dinaminis Wintun pririšimas

`Wintun` pirmojo naudojimo metu krauna biblioteką ir išsprendžia visus įėjimo taškus; karštajame takame kviečiami tik funkcijų rodikliai.

Numatytoji įkėlimo tvarka:

1. Kelias, nurodytas aplinkos kintamuoju `ITUN_WINTUN_DLL`.
2. `wintun.dll` toje pačioje kataloge kaip vykomoji failas.
3. Sistemos numatytoji paieškos tvarka.

Pirmieji du žingsniai vykdomi pirmiausia, kad pikto valios `PATH` įrašai per pliką failo pavadinimą neperimtų DLL; norint visiškai apeiti numatytąją paiešką, diegiant turi būti nustatytas aplinkos kintamasis arba DLL patalpinama šalia vykomojo failo.

Jei to paties pavadinimo adapteris jau egzistuoja, jis tiesiog atveriamas, kitaip – sukurtas; adapterio GUID išvedamas iš pavadinimo, todėl tapatybė išlieka stabili paleidus iš naujo.

Wintun kiekvienam adapteriui turi tik porą bendrų žiedų, todėl nepriklausomai nuo `queue_cnt` nustatymo atidaroma tik viena eilė, o daugiafunkcinis branduolis apdorojamas aukštesniame lygmenyje per srauto hash skleidimą. Adapteris leidžia tik vieną sesiją; to paties pavadinimo adapteris, atidarytas kito proceso, grąžina `AlreadyExists`.

### Paketų gavimas

`WinTunQueue` ima paketus iš gavimo žiedo, apdoroja ir filtruoja IPv6, tada kopijuoja į paketo base ir iškart laisvina žiedo langelį.

Kai žiedas tuščias, sesijos skaitymo-laukimo įvykis perduodamas `hio` IOCP laukimo paketo tiltui, neužimant skenavimo gąsties. Sinchroniniai įvykiai nepraneša apie nutraukimą ar klaidas, todėl laukimui nustatytas 1 sekundės limitas; kitas paketo gavimas praradus adapterį pavers jį į `ERROR_HANDLE_EOF` ir nebus nuolatinio užsikabojimo.

Vienas gavimo ciklas apdoroja ne daugiau nei 64 raundes, kad filtravimo audra neužimtų viso branduolio; laukiama tik jei šiame raunde paketo dar negauta; gautas paketas iškart grąžinamas kvietėjui.

### Paketų siuntimas

Wintun neturi segmentavimo ar kontrolinės sumos perkėlimo, todėl prieš siunčiant `wire_ready` GSO superpaketus išskaido į paprastus segmentus ir užbaigia kontrolines sumas.

Tada kiekvienam paketui rezervuojamas siuntimo žiedo langelis, kopijuojama apkrova ir pateikiama:

- Kai žiedas pilnas, pirmiausia keletą kartų atleidiama vykdymas, kad adapterio gąstis spėtų jį ištuštinti.
- Jei vis tiek pilnas, likę paketai paliekami kitam raundui, grąžinamas jau nusiųstų paketų skaičius.
- Tuščios apkrovos paketai tiesiog laikomi suvartotais.

Klaidos atveju jau pateikti pirminiai paketai lieka už partijos ribų; kvietėjas metina šiuos įrašus, kad išvengia dubliavimo kartojant.

### Valdymo plokštė

`WinTunCtl` kreipiasi pagal sąsajos LUID; adapterio pavadinimo pakeitimas nekreipia komandų į kitą sąsają.

Atidarius sąsajos eilutė nustatoma taip:

- `DadTransmits = 0`, naujami adresai neturi laukti dubliuoto adreso detekcijos.
- Išjungiama maršrutų reklamavimas bei valdoma/įvykdyta konfigūracija, kad sistema neišduotų adresų, kuriuos tunelis vėliau ištrintų.
- `NlMtu` naudoja konfigūruotą reikšmę.

Adresų ir maršrutų momentiniai vaizdai atidarius perduodami iš branduolio, todėl pakartojant įrenginio atidarymą išlieka idempotinis:

- Pridedant adresą, jei jis jau egzistuoja, bet su kitu prefiksu, nuskaitoma esanti eilutė ir atnaujinama naujuoju prefiksu.
- Neegzistuojančio adreso šalinimas laikomas sėkmingu.
- Maršrutai kreipiami pagal sąsają, tikslo prefiksą ir kitąjį žingsnį; įrengiami ir šalinami tik `MIB_IPPROTO_NETMGMT` on-link eilutės.
- Maršruto šalinimas nurodo tik momentiniame vaizde užfiksuotus tikslo prefiksus, kad išvengtų netyčinio `open` po kurio kiti procesai sukurtų eilučių šalinimo.
- Sistemos automatiškai sukurtos eilutės sąsajos adresams nekeičiamos ir neshalinamos.
- Windows perkėlimo eilutė neturi pirmenybės šaltinio lauko; `pref_src` dalyvauja tik kašės skirtumų atskleidime; konfliktuojančioje eilutėje metrikai užrašoma prašoma reikšmė.

## Naudojimas

Atidaryti iš numatytosios paieškos tvarkos:

```rust
use itun_win::{WinTunCtl, WinTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(WinTunCtl, Vec<WinTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = itun_win::open(cfg)?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue_li))
}
```

Nurodyti DLL kelią:

```rust
use std::path::Path;

use itun_trait::TunCfg;

fn open_with_dll(cfg: &TunCfg, dll: &Path) -> Result<(), Box<dyn std::error::Error>> {
  // Jei kelio nėra ar bibliotekos nepavyksta įkelti, grąžinama LibLoad.
  let (_ctl, _queue_li) = itun_win::open_with_dll(cfg, dll)?;
  Ok(())
}
```

Paketų gavimas ir siuntimas atitinka kitas galines dalis:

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

## Leidimai ir diegimas

Wintun adapterio sukūrimas ar atidarymas, sąsajos konfigūravimas ir IP Helper adresų/maršrutų operacijos reikalauja administratoriaus teisių.

`wintun.dll` privalo būti dedama su programa; klaidos įkėliant grąžinama `Error::LibLoad`, trūkstami įėjimo taškai grąžina `Error::Symbol`. Nepakankamais teisiomis Win32 būsena paverčiama į `TunError::PermissionDenied`.

Crate pats nepakyla teisių ir neshalina vairuotojo pakuotės: Wintun vairuotojas yra mašinos lygio bendras išteklis, valdomas diegimo pusės.

## Sąsaja

### `itun_win::open`

Krauna Wintun iš numatytosios paieškos tvarkos, atidaro arba sukuria adapterį, paleidžia sesiją ir grąžina `(WinTunCtl, Vec<WinTunQueue>)`. Klaida grąžinama, kai konfigūracija neteisinga, geometrija netilpu į paketo base bloką, bibliotekos įkėlimas nesėkmingas arba Win32 kvietimas nesėkmingas.

### `itun_win::open_with_dll`

Toks pat kaip `open`, bet DLL kraunama iš eksplisito kelio; jei kelio nepasiekiama, grąžinama `LibLoad`.

### `DLL_ENV`

Aplinkos kintamasis, perrandantys DLL kelią, reikšmė – `ITUN_WINTUN_DLL`.

### `WinTunQueue`

Implementuoja `TunQueue<Batch = PktBatch>`, `queue_idx` visada 0. Gavimas kopijuoja į paketo base, siuntimas išskaido paketus ir rašo į bendrą žiedą.

### `WinTunCtl`

Implementuoja `TunCtl`, suteikia `name`, `if_idx`, `mtu`, `set_mtu`, adresų ir maršrutų pridedimą/šalinimą bei perskaitymą. MTU negali būti didesnis už atidarymo reikšmę; nebeegzistuojančio adreso ar maršruto šalinimas laikomas sėkmingu.

## Priklausomybės

- [itun_trait](https://crates.io/crates/itun_trait): eilės, valdymo plokštė ir adresų tipai.
- [itun_pkt](https://crates.io/crates/itun_pkt): base, IPv6 apdorojimas ir `wire_ready` segmentavimas.
- [hio](https://atomgit.com/net3/hio): `watch` savybės suteikiamas IOCP laukimo paketo tiltas.
- [windows-sys](https://crates.io/crates/windows-sys): Wintun įkėlimas ir IP Helper kvietimai.

## Našumo vertinimo detalės

${ ./bench/detail.md }
