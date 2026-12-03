# itun_win

Krúhové buffery Windows Wintun v zdieľanej pamäti a riadiaci backend IP Helper.

Dynamicky načítava `wintun.dll`, zapája udalosť čítania do mechanizmu čakacích paketov IOCP v `hio` a vykonáva jedno potrebné kopírovanie medzi zdieľaným krúhovým bufferom a paketmi z poolu.

Riadiaca rovina volá IP Helper podľa LUID rozhrania, konfiguruje MTU, vypína detekciu duplicitných adries a spravuje adresy a trasy IPv6.

## Hodnotenie výkonu

${ ./bench.md }

## Základné schopnosti

### Dynamické viazanie Wintun

`Wintun` pri prvom použití načíta knižnicu a získa všetky vstupné body; na výkonnostne kritickej ceste volá iba ukazovatele na funkcie.

Predvolené poradie načítania:

1. Cesta uvedená v premennej prostredia `ITUN_WINTUN_DLL`.
2. `wintun.dll` v rovnakom adresári ako spustiteľný súbor.
3. Predvolené poradie vyhľadávania systému.

Prvé dva kroky sa vykonávajú prednostne, aby škodlivá položka `PATH` nemohla pomocou samotného názvu súboru zachytiť načítanie DLL; ak treba úplne zabrániť predvolenému vyhľadávaniu, nasadenie by malo nastaviť premennú prostredia alebo umiestniť DLL vedľa spustiteľného súboru.

Ak adaptér s rovnakým názvom už existuje, priamo sa otvorí, inak sa vytvorí; GUID adaptéra sa odvodzuje z názvu, takže jeho identita zostáva po reštarte stabilná.

Wintun má pre každý adaptér iba jeden pár zdieľaných krúhových bufferov, preto sa bez ohľadu na hodnotu `queue_cnt` otvára iba jedna fronta a viacjádrové spracovanie zabezpečuje vyššia vrstva rozvetvením podľa hašu tokov. Pre jeden adaptér je povolená iba jedna relácia; ak adaptér s rovnakým názvom otvorí iný proces, vráti sa `AlreadyExists`.

### Príjem paketov

`WinTunQueue` odoberie paket z prijímacieho krúhového buffera, po analýze a filtrácii IPv6 ho skopíruje do paketu z poolu a potom okamžite uvoľní slot krúhového buffera.

Keď je krúhový buffer prázdny, odovzdá udalosť read-wait relácie premosteniu čakacích paketov IOCP v `hio`, aby neobsadzovalo vlákno cyklického dotazovania. Synchronizačné udalosti neohlásia odpojenie ani chybu, preto je čakanie obmedzené na 1 sekundu; pri ďalšom príjme sa zmiznutý adaptér prevedie na `ERROR_HANDLE_EOF`, takže nedôjde k trvalému zablokovaniu.

Pri jednom príjme sa spracuje najviac 64 kôl, aby filtračná búrka neobsadila celé jadro; čaká sa iba vtedy, ak v danom kole ešte nebol získaný paket, inak sa okamžite vráti volajúcemu.

### Odosielanie paketov

Wintun neponúka offload segmentácie ani kontrolných súčtov, preto sa pred odoslaním pomocou `wire_ready` rozdelia superpakety GSO na bežné segmenty a doplnia všetky kontrolné súčty.

Potom sa pre každý paket rezervuje slot v odosielacom krúhovom bufferi, skopíruje sa užitočné zaťaženie a paket sa odovzdá:

- Keď je krúhový buffer plný, najprv niekoľkokrát prenechá vykonávanie, aby malo vlákno adaptéra čas ho vyprázdniť.
- Ak je stále plný, zostávajúce pakety sa ponechajú na ďalšie kolo a vráti sa počet odoslaných paketov.
- Pakety s prázdnym užitočným zaťažením sa priamo považujú za spotrebované.

Pri zlyhaní zostanú už odovzdané pakety na začiatku mimo dávky a volajúci tieto položky zahodí, aby opakovanie nevytvorilo duplikáty.

### Riadiaca rovina

`WinTunCtl` adresuje rozhranie podľa jeho LUID, takže premenovanie adaptéra neprespojí príkazy na iné rozhranie.

Pri otvorení nastaví záznam rozhrania takto:

- `DadTransmits = 0`, takže nové adresy nemusia čakať na detekciu duplicitných adries.
- Vypína oznámenia smerovačov a spravovanú/stavovú konfiguráciu, aby systém nevkladával adresy, ktoré tunel následne odstráni.
- `NlMtu` používa hodnotu z konfigurácie.

Snímky adries a trás sa pri otvorení naplnia z jadra, takže opätovné otvorenie zariadenia zostáva idempotentné:

- Ak pri pridávaní adresy už existuje, ale s iným prefixom, načíta sa existujúci záznam a aktualizuje sa na nový prefix.
- Odstránenie neexistujúcej adresy sa považuje za úspešné.
- Trasy sa adresujú podľa rozhrania, cieľového prefixu a ďalšieho skoku; inštalujú a odstraňujú sa iba záznamy on-link s `MIB_IPPROTO_NETMGMT`.
- Pri odstraňovaní trasy sa odošlú iba cieľové prefixy zaznamenané v snímke, aby sa neodstránili omylom záznamy vytvorené inými procesmi po volaní `open`.
- Záznamy, ktoré systém automaticky vytvorí pre adresy rozhrania, sa neupravujú ani neodstraňujú.
- Záznamy preposielania Windows nemajú pole uprednostňovaného zdroja, `pref_src` sa preto používa iba pri porovnávaní medzipamäte; metric sa v konfliktných záznamoch prepíše požadovanou hodnotou.

## Použitie

Otvorenie s predvoleným poradím vyhľadávania:

```rust
use itun_win::{WinTunCtl, WinTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(WinTunCtl, Vec<WinTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = itun_win::open(cfg)?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue_li))
}
```

Zadanie cesty k DLL:

```rust
use std::path::Path;

use itun_trait::TunCfg;

fn open_with_dll(cfg: &TunCfg, dll: &Path) -> Result<(), Box<dyn std::error::Error>> {
  // Ak cesta neexistuje alebo sa knižnicu nepodarí načítať, vráti LibLoad.
  let (_ctl, _queue_li) = itun_win::open_with_dll(cfg, dll)?;
  Ok(())
}
```

Príjem a odosielanie paketov fungujú rovnako ako pri ostatných backendoch:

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

## Oprávnenia a nasadenie

Vytvorenie alebo otvorenie adaptéra Wintun a konfigurácia rozhrania a adries/trás IP Helper vyžadujú práva správcu.

`wintun.dll` sa musí nasadiť spolu s programom; pri zlyhaní načítania sa vráti `Error::LibLoad` a pri chýbajúcom vstupnom bode `Error::Symbol`. Pri nedostatočných oprávneniach sa stav Win32 mapuje na `TunError::PermissionDenied`.

Crate sám nezvyšuje oprávnenia ani neodinštalováva balík ovládačov: ovládač Wintun je zdieľaný prostriedok na úrovni počítača, ktorý spravuje strana vykonávajúca nasadenie.

## Rozhranie

### `itun_win::open`

Načíta Wintun podľa predvoleného poradia vyhľadávania, otvorí alebo vytvorí adaptér, spustí reláciu a vráti `(WinTunCtl, Vec<WinTunQueue>)`. Pri neplatnej konfigurácii, geometrii, ktorá sa nezmestí do blokov poolu, zlyhaní načítania knižnice alebo zlyhaní volania Win32 vráti chybu.

### `itun_win::open_with_dll`

Rovnaké ako `open`, ale DLL sa načíta z explicitnej cesty; ak cestu nemožno použiť, vráti `LibLoad`.

### `DLL_ENV`

Názov premennej prostredia na prepísanie cesty k DLL, ktorej hodnota je `ITUN_WINTUN_DLL`.

### `WinTunQueue`

Implementuje `TunQueue<Batch = PktBatch>`, `queue_idx` je vždy 0. Pri príjme kopíruje pakety do paketov z poolu a pri odosielaní ich rozdelí a zapíše do zdieľaného krúhového buffera.

### `WinTunCtl`

Implementuje `TunCtl` a poskytuje `name`, `if_idx`, `mtu`, `set_mtu`, pridávanie a odstraňovanie adries a trás a ich spätné čítanie. MTU nesmie byť vyššia ako hodnota pri otvorení; odstránenie adresy alebo trasy, ktorá už neexistuje, sa považuje za úspešné.

## Závislosti

- [itun_trait](https://crates.io/crates/itun_trait): fronty, riadiaca rovina a typy adries.
- [itun_pkt](https://crates.io/crates/itun_pkt): pooly, analýza IPv6 a segmentácia `wire_ready`.
- [hio](https://atomgit.com/net3/hio): premostenie čakacích paketov IOCP poskytované vlastnosťou `watch`.
- [windows-sys](https://crates.io/crates/windows-sys): načítanie Wintun a volania IP Helper.

## Podrobnosti hodnotenia výkonu

${ ./bench/detail.md }
