# itun_win

Obroč v deljenem pomnilniku Wintun za Windows in krmilno zaledje IP Helper.

Dinamično naloži `wintun.dll`, dogodke branja poveže z mehanizmom čakalnih paketov IOCP v `hio` in med deljenim obročem ter paketi bazena izvede eno potrebno kopiranje.

Krmilna ravnina kliče IP Helper glede na LUID vmesnika, nastavlja MTU, onemogoča zaznavanje podvojenih naslovov ter upravlja naslove in poti IPv6.

## Meritve zmogljivosti

${ ./bench.md }

## Ključne zmogljivosti

### Dinamično povezovanje z Wintun

`Wintun` ob prvi uporabi naloži knjižnico in razreši vse vstopne točke, na vroči poti pa kliče samo kazalce na funkcije.

Privzeti vrstni red nalaganja:

1. Pot, določena z okoljsko spremenljivko `ITUN_WINTUN_DLL`.
2. `wintun.dll` v istem imeniku kot izvršljiva datoteka.
3. Privzeti sistemski vrstni red iskanja.

Prva dva koraka se izvedeta najprej, da zlonamerni vnosi v `PATH` ne morejo ugrabiti DLL-ja prek samega imena datoteke; če je treba privzeto iskanje popolnoma preprečiti, naj namestitev nastavi okoljsko spremenljivko ali postavi DLL ob izvršljivo datoteko.

Če adapter z enakim imenom že obstaja, ga odpre neposredno, sicer ga ustvari; GUID adapterja je izpeljan iz imena, zato njegova identiteta ostane stabilna tudi po ponovnem zagonu.

Wintun ima za vsak adapter samo en par deljenih obročev, zato se ne glede na nastavitev `queue_cnt` odpre samo ena čakalna vrsta, obdelavo na več jedrih pa zgornja plast razporedi z razvejitvijo glede na zgoščevalno vrednost pretoka. Za adapter je hkrati dovoljena samo ena seja; če je adapter z enakim imenom odprt v drugem procesu, vrne `AlreadyExists`.

### Prejemanje paketov

`WinTunQueue` vzame pakete iz prejemnega obroča, jih razčleni in filtrira za IPv6, nato jih kopira v pakete bazena in takoj sprosti reže obroča.

Ko je obroč prazen, dogodek read-wait seje preda mostu čakalnih paketov IOCP v `hio`, ne da bi zasedal nit za ciklično preverjanje. Sinhroni dogodki ne sporočajo prekinitev ali napak, zato je čakanje omejeno na 1 sekundo; naslednji sprejem izginuli adapter pretvori v `ERROR_HANDLE_EOF`, zato se ne more trajno obesiti.

Pri enem klicu sprejema obdela največ 64 krogov, da naval filtriranih paketov ne zasede celega jedra; čaka samo, če v tekočem krogu še ni prejel nobenega paketa, sicer se takoj vrne klicatelju.

### Pošiljanje paketov

Wintun ne omogoča razkladanja segmentacije ali izračuna kontrolnih vsot, zato `wire_ready` pred pošiljanjem razdeli superpakete GSO na običajne segmente in dopolni kontrolne vsote.

Nato za vsak paket rezervira režo v oddajnem obroču, kopira koristni tovor in ga odda:

- Ko je obroč poln, nekajkrat prepusti izvajanje, da ima nit adapterja čas, da ga izprazni.
- Če je še vedno poln, preostale pakete obdrži za naslednji krog in vrne število poslanih paketov.
- Paket s praznim koristnim tovorom se takoj šteje za porabljenega.

Ob napaki vodilni paketi, ki so bili že oddani, ostanejo izven serije; klicatelj te vnose zavrže, da ponovni poskus ne povzroči podvojenih paketov.

### Krmilna ravnina

`WinTunCtl` naslavlja vmesnik po njegovem LUID, zato preimenovanje adapterja ne preusmeri ukazov na drug vmesnik.

Ob odpiranju nastavi vrstice vmesnika na:

- `DadTransmits = 0`, zato za nove naslove ni treba čakati na zaznavanje podvojenih naslovov.
- Onemogoči oglaševanje usmerjevalnikov ter upravljano konfiguracijo/konfiguracijo s stanjem, da sistem ne vbrizga naslovov, ki jih bo tunel pozneje izbrisal.
- `NlMtu` uporabi konfigurirano vrednost.

Posnetka naslovov in poti se ob odpiranju napolnita s podatki iz jedra, zato ponovno odpiranje naprave ostane idempotentno:

- Če naslov pri dodajanju že obstaja, vendar ima drugo predpono, prebere obstoječo vrstico, da se ta posodobi na novo predpono.
- Brisanje neobstoječega naslova se šteje za uspešno.
- Poti so naslovljene po vmesniku, ciljni predponi in naslednjem skoku; namešča in briše samo vrstice on-link z `MIB_IPPROTO_NETMGMT`.
- Pri brisanju poti se oddajo samo ciljne predpone, zabeležene v posnetku, da ne bi pomotoma izbrisali vrstic, ki so jih po `open` ustvarili drugi procesi.
- Vrstic, ki jih sistem samodejno ustvari za naslove vmesnika, ne spreminja in ne briše.
- Vrstice za posredovanje v sistemu Windows nimajo polja za prednostni izvorni naslov, zato `pref_src` sodeluje samo pri izračunu razlik v predpomnilniku; pri nasprotujočih si vrsticah se za metriko zapiše zahtevana vrednost.

## Uporaba

Odpiranje s privzetim vrstnim redom iskanja:

```rust
use itun_win::{WinTunCtl, WinTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(WinTunCtl, Vec<WinTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = itun_win::open(cfg)?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue_li))
}
```

Določitev poti do DLL-ja:

```rust
use std::path::Path;

use itun_trait::TunCfg;

fn open_with_dll(cfg: &TunCfg, dll: &Path) -> Result<(), Box<dyn std::error::Error>> {
  // Če pot ne obstaja ali knjižnice ni mogoče naložiti, vrne LibLoad.
  let (_ctl, _queue_li) = itun_win::open_with_dll(cfg, dll)?;
  Ok(())
}
```

Sprejemanje in pošiljanje paketov potekata enako kot pri drugih zaledjih:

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

## Dovoljenja in namestitev

Za ustvarjanje ali odpiranje adapterja Wintun ter konfiguriranje vmesnika in naslovov/poti prek IP Helper so potrebne skrbniške pravice.

`wintun.dll` je treba namestiti skupaj s programom; ob neuspelem nalaganju se vrne `Error::LibLoad`, ob manjkajoči vstopni točki pa `Error::Symbol`. Če pravice niso zadostne, se stanje Win32 preslika v `TunError::PermissionDenied`.

Crate sam ne dviguje privilegijev in ne odstranjuje gonilniškega paketa: gonilnik Wintun je deljen vir na ravni celotnega računalnika, upravlja pa ga tisti, ki skrbi za namestitev.

## Vmesnik

### `itun_win::open`

Wintun naloži s privzetim vrstnim redom iskanja, odpre ali ustvari adapter, zažene sejo in vrne `(WinTunCtl, Vec<WinTunQueue>)`. Ob neveljavni konfiguraciji, geometriji, ki je ni mogoče spraviti v bloke bazena, neuspelem nalaganju knjižnice ali neuspelem klicu Win32 vrne napako.

### `itun_win::open_with_dll`

Enako kot `open`, vendar naloži DLL z izrecno podane poti; če pot ni na voljo, vrne `LibLoad`.

### `DLL_ENV`

Ime okoljske spremenljivke, ki prepiše pot do DLL-ja; vrednost je `ITUN_WINTUN_DLL`.

### `WinTunQueue`

Implementira `TunQueue<Batch = PktBatch>`, `queue_idx` pa je vedno 0. Pri sprejemu pakete kopira v pakete bazena, pri oddaji pa jih razdeli in zapiše v deljeni obroč.

### `WinTunCtl`

Implementira `TunCtl` in omogoča `name`, `if_idx`, `mtu`, `set_mtu`, dodajanje in brisanje naslovov in poti ter njihovo ponovno branje. MTU ne sme presegati vrednosti ob odpiranju; brisanje naslova ali poti, ki ne obstajata več, se šteje za uspešno.

## Odvisnosti

- [itun_trait](https://crates.io/crates/itun_trait): čakalne vrste, krmilna ravnina in vrste naslovov.
- [itun_pkt](https://crates.io/crates/itun_pkt): paketni bazen, razčlenjevanje IPv6 in segmentacija z `wire_ready`.
- [hio](https://atomgit.com/net3/hio): premostitev čakalnih paketov IOCP, ki jo omogoča funkcionalnost `watch`.
- [windows-sys](https://crates.io/crates/windows-sys): nalaganje Wintun in klici IP Helper.

## Podrobnosti meritev zmogljivosti

${ ./bench/detail.md }
