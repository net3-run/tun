# itun_win

Sdílený paměťový kruhový buffer Windows Wintun a řídicí backend IP Helper.

Dynamicky načítá `wintun.dll`, zapojuje událost čtení do mechanismu čekajících paketů IOCP v `hio` a mezi sdíleným ringem a pakety z poolu provádí jedno nezbytné kopírování.

Řídicí rovina volá IP Helper podle LUID rozhraní, konfiguruje MTU, vypíná detekci duplicitních adres a spravuje IPv6 adresy a trasy.

## Hodnocení výkonu

${ ./bench.md }

## Klíčové možnosti

### Dynamická vazba na Wintun

`Wintun` při prvním použití načte knihovnu a vyhledá všechny vstupní body; horká cesta pouze volá ukazatele na funkce.

Výchozí pořadí načítání:

1. Cesta určená proměnnou prostředí `ITUN_WINTUN_DLL`.
2. `wintun.dll` ve stejném adresáři jako spustitelný soubor.
3. Výchozí systémové pořadí hledání.

První dva kroky se provádějí nejdříve, aby se zabránilo únosu DLL škodlivou položkou `PATH` pomocí samotného názvu souboru; pokud je třeba se zcela vyhnout výchozímu hledání, mělo by nasazení nastavit proměnnou prostředí nebo umístit DLL vedle spustitelného souboru.

Pokud adaptér se stejným názvem již existuje, otevře se přímo, jinak se vytvoří; GUID adaptéru se odvozuje od názvu, takže identita zůstává stabilní i po restartu.

Wintun má pro každý adaptér pouze jeden pár sdílených ringů, takže bez ohledu na konfiguraci `queue_cnt` se otevírá pouze jedna fronta; vícejádrové zpracování se z vyšší vrstvy rozděluje podle hashování toků. Jeden adaptér povoluje pouze jednu relaci; pokud je adaptér se stejným názvem otevřen jiným procesem, vrací se `AlreadyExists`.

### Příjem paketů

`WinTunQueue` odebírá pakety z přijímacího ringu, po analýze a filtrování IPv6 je zkopíruje do paketů z poolu a poté okamžitě uvolní slot ringu.

Když je ring prázdný, předá událost čekání na čtení relace do můstku čekajících paketů IOCP v `hio`, aniž by obsadil pollingové vlákno. Synchronní událost nehlásí odpojení ani chybu, proto má čekání horní mez 1 sekundy; při dalším příjmu se zmizelý adaptér převede na `ERROR_HANDLE_EOF`, takže nezůstane trvale viset.

Jedno přijetí paketů zpracuje nejvýše 64 kol, aby se zabránilo tomu, že bouře filtrování obsadí celé jádro; čeká se pouze tehdy, když v tomto kole ještě nebyl získán žádný paket, jinak se již získaný paket okamžitě vrací volajícímu.

### Odesílání paketů

Wintun nemá offload segmentace ani kontrolních součtů, proto se před odesláním pomocí `wire_ready` GSO superpaket rozdělí na běžné segmenty a doplní kontrolní součty.

Poté se pro každý paket rezervuje slot v odesílacím ringu, zkopíruje se užitečné zatížení a potvrdí zápis:

- Když je ring plný, nejprve několikrát uvolní řízení, aby vlákno adaptéru mělo čas ring vyprázdnit.
- Pokud je stále plný, zbývající pakety si ponechá do dalšího kola a vrátí počet odeslaných paketů.
- Pakety s prázdným užitečným zatížením se přímo považují za spotřebované.

Při selhání zůstanou již potvrzené úvodní pakety mimo dávku; volající tyto položky zahodí, aby opakování nezpůsobilo duplicity.

### Řídicí rovina

`WinTunCtl` adresuje podle LUID rozhraní; přejmenování adaptéru nepřesměruje příkazy na jiné rozhraní.

Při otevření se položka rozhraní nastaví na:

- `DadTransmits = 0`, takže nově vytvořená adresa nemusí čekat na detekci duplicitních adres.
- Vypne oznámení směrovačů a spravovanou/stavovou konfiguraci, aby systém nevložil adresy, které by tunel později odstranil.
- `NlMtu` používá konfigurovanou hodnotu.

Snímek adres a tras se při otevření naplní z jádra, takže opětovné otevření zařízení zůstává idempotentní:

- Při přidávání adresy, pokud již existuje, ale s jiným prefixem, načte se stávající položka a aktualizuje se na nový prefix.
- Odstranění neexistující adresy se považuje za úspěch.
- Trasy se adresují podle rozhraní, cílového prefixu a dalšího skoku; instalují a odstraňují se pouze on-link položky `MIB_IPPROTO_NETMGMT`.
- Při odstraňování tras se odesílají pouze cílové prefixy zaznamenané ve snímku, aby se omylem neodstranily položky vytvořené jinými procesy po `open`.
- Položky, které systém automaticky vytvoří pro adresy rozhraní, se nepřepisují ani neodstraňují.
- Položky předávání Windows nemají pole preferovaného zdroje; `pref_src` se účastní pouze rozdílů v mezipaměti; u konfliktních položek se metrika zapíše zpět na požadovanou hodnotu.

## Použití

Otevření pomocí výchozího pořadí hledání:

```rust
use itun_win::{WinTunCtl, WinTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(WinTunCtl, Vec<WinTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = itun_win::open(cfg)?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue_li))
}
```

Zadání cesty k DLL:

```rust
use std::path::Path;

use itun_trait::TunCfg;

fn open_with_dll(cfg: &TunCfg, dll: &Path) -> Result<(), Box<dyn std::error::Error>> {
  // Pokud cesta neexistuje nebo knihovnu nelze načíst, vrací se LibLoad.
  let (_ctl, _queue_li) = itun_win::open_with_dll(cfg, dll)?;
  Ok(())
}
```

Příjem a odesílání paketů jsou stejné jako u ostatních backendů:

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

## Oprávnění a nasazení

Vytvoření nebo otevření adaptéru Wintun, konfigurace rozhraní a adres/tras IP Helper vyžadují oprávnění správce.

`wintun.dll` musí být nasazena spolu s programem; selhání načtení vrací `Error::LibLoad`, chybějící vstupní bod vrací `Error::Symbol`. Při nedostatečných oprávněních se stav Win32 mapuje na `TunError::PermissionDenied`.

crate sám neprovádí zvýšení oprávnění ani neodinstalovává balíček ovladače: ovladač Wintun je strojově sdílený prostředek, který spravuje strana nasazení.

## Rozhraní

### `itun_win::open`

Načte Wintun ve výchozím pořadí hledání, otevře nebo vytvoří adaptér, spustí relaci a vrátí `(WinTunCtl, Vec<WinTunQueue>)`. Při neplatné konfiguraci, geometrii, která se nevejde do bloku poolu, selhání načtení knihovny nebo selhání volání Win32 se vrací chyba.

### `itun_win::open_with_dll`

Stejné jako `open`, ale DLL se načítá z explicitní cesty; pokud cesta není dostupná, vrací se `LibLoad`.

### `DLL_ENV`

Název proměnné prostředí pro přepsání cesty k DLL; hodnota je `ITUN_WINTUN_DLL`.

### `WinTunQueue`

Implementuje `TunQueue<Batch = PktBatch>`, přičemž `queue_idx` je vždy 0. Příchozí pakety se kopírují do paketů z poolu, odchozí pakety se po rozdělení zapisují do sdíleného ringu.

### `WinTunCtl`

Implementuje `TunCtl` a poskytuje `name`, `if_idx`, `mtu`, `set_mtu`, přidávání, odstraňování a čtení adres a tras. MTU nesmí být vyšší než hodnota při otevření; odstranění již neexistující adresy nebo trasy se považuje za úspěch.

## Závislosti

- [itun_trait](https://crates.io/crates/itun_trait): typy front, řídicí roviny a adres.
- [itun_pkt](https://crates.io/crates/itun_pkt): pool, analýza IPv6 a segmentace `wire_ready`.
- [hio](https://atomgit.com/net3/hio): můstek čekajících paketů IOCP poskytovaný funkcí `watch`.
- [windows-sys](https://crates.io/crates/windows-sys): načítání Wintun a volání IP Helper.

## Podrobnosti hodnocení výkonu

${ ./bench/detail.md }
