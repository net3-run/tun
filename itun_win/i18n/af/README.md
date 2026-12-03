# itun_win

Windows Wintun gedeelde-geheursring en IP Helper beheerkant.

Laai `wintun.dll` dinamies in, koppel leesgebeure aan die IOCP-wagpakketmeganisme van `hio` en voltooi een nodige kopie tussen die gedeelde ring en poelpakkette.

Die beheervlak roep IP Helper aan per interfasieluid, konfigureer MTU, sluit dubbel-adresdeteksie af en bestuur IPv6-adresse en rutes.

## Prestasie-evaluasie

${ ./bench.md }

## Kernvermoëns

### Dinamiese Wintun-binding

`Wintun` laai die biblioteek in en ontleed alle ingangspunte by eerste gebruik; die vinnige pad roep slegs funksietonwysers aan.

Verstellag-laai volg:

1. Die pad wat deur die omgewingsveranderlike `ITUN_WINTUN_DLL` gespesifiseer word.
2. `wintun.dll` in dieselfde gids as die uitvoerbare.
3. Die sistembede soektogorde.

Die eerste twee stappe word eerste uitgevoer om te voorkom dat bose `PATH`-items die DLL per bloot lêernaam oornem; om die verstelagsoek volledig te vermy, moet die verspreiding die omgewingsveranderlike stel of die DLL langs die uitvoerbare plaas.

As 'n adapter met dieselfde naam reeds bestaan, word dit direk oopgemaak; anders word dit geskep. Die adapter-GUID word van die naam afgelei, sodat die identiteit na herlaaiing gestabiliseer bly.

Wintun het per adapter slegs een gedeelde ring, dus word ongeag die `queue_cnt`-instelling slegs een spoor oopgemaak; multikern word boontoe per stroom-hashing versprei. Een adapter staat slegs een sessie toe; wanneer 'n adapter met dieselfde naam deur 'n ander proses oopgemaak word, word `AlreadyExists` teruggestuur.

### Pakkette ontvang

`WinTunQueue` pak pakkette uit die ontvangring, ontleed en filtreer IPv6, kopieer dan na poelpakkette en vrystel onmiddellik die ringposisie.

Wanneer die ring leeg is, word die sessie se lees-waggebeur aan die IOCP-wagpakketbrug van `hio` oorgedra, sonder om 'n opvraaddraad besig te hou. Sinkronse gebeure rapporteer geen ontbinding of foute nie, dus het wag 'n 1-sekonde limiet; die volgende ontvangs sal 'n verdwenen adapter omskakel na `ERROR_HANDLE_EOF`, nie permanent hang nie.

'n Enkeke ontvangs verwerk hoogstens 64 rondtes om te verhoed dat 'n filterstorm 'n hele kern besig hou; wag slegs indien geen pakket in hierdie ronde verkry is nie, anders word onmiddellik aan die roeper teruggestuur.

### Pekkette stuur

Wintun het geen segmentering of kontrolesom-oorskakeling nie, dus word voor sturing `wire_ready` gebruik om GSO-superpakkette in gewone segmente op te deel en kontrolesomme te voltooi.

Daanvol word vir elke pakket 'n stuurringposisie gereserveer, die laad gekopieer en gekommiteer:

- Wanneer die ring vol is, word uitvoering 'n paar keer opgegee om die adapterdraad tyd te gee om te leeg.
- As dit steeds vol is, bly die oorblywende pakkette vir die volgende ronde; die aantal gestuur word teruggestuur.
- Pakkette met 'n leë laad word as gebruik beskou.

By mislukking word reeds gekommiteerde voorste pakkette buite die batch behou; die roeper verwerp hierdie items om te vermy dat herproewe dubbele skep.

### Beheervlak

`WinTunCtl` adresseer per interfasieluid; 'n adapter hernoem sal opdragte nie na 'n ander interfasie herverskakel nie.

By oopmaak word die interfasery instel op:

- `DadTransmits = 0`, nuwe adresse hoef nie te wag vir dubbel-adresdeteksie nie.
- Sluit roterkondigings en bestuurde/staatvolle konfigurasie af om te verhoed dat die stelsel adresse invoer wat die tunnel later sal verwyder.
- `NlMtu` gebruik die ingestelde waarde.

Adres- en rute-snelfoto's word by oopmaak uit die kern saai, dus bly die heropen van die toerusting idempotent:

- By die toevoeging van 'n adres wat reeds bestaan maar met 'n ander voorvoegsel, word die bestaande ry gelees en opgedateer na die nuwe voorvoegsel.
- Die verwydering van 'n nie-bestaande adres word as sukses beskou.
- Rutes word per interfasie, bestemmingsvoorvoegsel en volgende hop geadresseer; slegs `MIB_IPPROTO_NETMGMT`-op-koppel-rye word geïnstalleer en verwyder.
- Ruteverwydering stuur slegs bestemmingsvoorvoegsels wat in die snelfoto opgeteken is, om te vermy dat rye wat na `open` deur ander prosesse geskep is, per ongeluk verwyder word.
- Rye wat outomaties deur die stelsel vir interfasie-adresse geskep word, word nie herskryf of verwyder nie.
- Windows voorwaartse rutes het geen voorkeurbronneveld nie; `pref_src` neem slegs deel aan stasie-verskil; metriek word op konflikrye na die versoekwaarde teruggestuur.

## Gebruik

Maak oop vanaf die verstelagsoektogorde:

```rust
use itun_win::{WinTunCtl, WinTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(WinTunCtl, Vec<WinTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = itun_win::open(cfg)?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue_li))
}
```

Spesifiseer DLL-pad:

```rust
use std::path::Path;

use itun_trait::TunCfg;

fn open_with_dll(cfg: &TunCfg, dll: &Path) -> Result<(), Box<dyn std::error::Error>> {
  // Stuur LibLoad terug as die pad nie bestaan of die biblioteek nie gelaai kan word nie.
  let (_ctl, _queue_li) = itun_win::open_with_dll(cfg, dll)?;
  Ok(())
}
```

Ontvang en stuur is konsekwent met ander agterkante:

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

## Regte en verspreiding

Die skepping of oopmaak van Wintun-adapters, die konfigurasie van interfasies en IP Helper-adresse/rutes vereis almal bestuurderregte.

`wintun.dll` moet saam met die program versprei word; laaifoute stuur `Error::LibLoad` terug, ontbrekende ingangspunte stuur `Error::Symbol` terug. Wanneer regte onvoldoende is, word Win32-status na `TunError::PermissionDenied` geskakel.

Die crate verhoog nie sy eie regte nie en onlaai nie drywerpakke nie: die Wintun-drywer is 'n masjienvlak-gedeelde bron wat deur die verspreider bestuur word.

## Interfasie

### `itun_win::open`

Laai Wintun vanaf die verstelagsoektogorde, maak 'n adapter oop of skep dit, begin 'n sessie en stuur `(WinTunCtl, Vec<WinTunQueue>)` terug. Foute word teruggestuur as die konfigurasie ongeldig is, die geometrie in die poelblok nie pas nie, die biblioteeklaaiing misluk, of 'n Win32-oproep misluk.

### `itun_win::open_with_dll`

Soos `open`, maar laai die DLL vanaf 'n eksplisiete pad; as die pad nie beskikbaar is nie, word `LibLoad` teruggestuur.

### `DLL_ENV`

Die omgewingsveranderlike naam wat die DLL-pad oorheers; waarde is `ITUN_WINTUN_DLL`.

### `WinTunQueue`

Implementeer `TunQueue<Batch = PktBatch>`, `queue_idx` is altyd 0. Ontvang kopieer na poelpakkette; stuur verdeel en skryf in die gedeelde ring.

### `WinTunCtl`

Implementeer `TunCtl`, lewer `name`, `if_idx`, `mtu`, `set_mtu`, adres- en rute-toevoeging/-verwydering en teruglees. MTU kan nie hoër wees as die oopmaakwaarde nie; die verwydering van 'n nie-bestaande adres of rute word as sukses beskou.

## Afhanklikhede

- [itun_trait](https://crates.io/crates/itun_trait): spore, beheervlak en tipes.
- [itun_pkt](https://crates.io/crates/itun_pkt): poel, IPv6-ontleding en `wire_ready`-segmentering.
- [hio](https://atomgit.com/net3/hio): IOCP-wagpakketbrug wat deur die `watch`-kenmerk verskaf word.
- [windows-sys](https://crates.io/crates/windows-sys): Wintun-laai en IP Helper-oproepe.

## Prestasie-evaluasie besonderhede

${ ./bench/detail.md }
