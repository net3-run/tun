# itun_win

Windows Wintun-delt-minne-ring og IP Helper-kontrollbakkende.

Lastar dynamisk inn `wintun.dll`, kople lesinghendingar til IOCP-ventepakke-mekanismen i `hio`, og utfører ei naudsynd kopiering mellom den delte ringen og poolpakkene.

Kontrollflata kallar IP Helper etter grenseflate-LUID, konfigurerer MTU, slår av dubbeladresseeksistering (DAD), og handsamar IPv6-adressar og ruter.

## Ytingsvurdering

${ ./bench.md }

## Sentrale evnar

### Dynamisk kopling av Wintun

`Wintun` lastar inn biblioteket og løyser alle inngangspunkt ved første bruk; den varme stikken kallast berre via funksjonspunktar.

Standard lasterførdømt:

1. Vegen spesifisert av miljøvariabelen `ITUN_WINTUN_DLL`.
2. `wintun.dll` i same katalog som den køyrbare fila.
3. Systemets standard søkeførdømt.

Dei to første stega blir utfyrte først for å unngå at ondskaplege `PATH`-poster kaprar DLL-en via eit bart filnamn; for heilt å unngå standard søk, bør ein setje miljøvariabelen eller leggje DLL-en ved sida av den køyrbare fila.

Om ein adapter med same namn allereie finst, blir han opna direkte, annars skapt; adapter-GUID-en er utleidd frå namnet, og identiteten er stabil etter omstart.

Wintun har berre eitt par delte ringar per adapter, så uansett kor mykje `queue_cnt` er konfigurert blir det berre opna éin kø; fleirkjernar handterer ovreiet via straumhasj-fan-out. Éin adapter tillèt berre éin økt, og når ein adapter med same namn blir opna av ein annan prosess, vert `AlreadyExists` returnert.

### Inntaking av pakkar

`WinTunQueue` hentar pakkar frå mottaksringen, parser og filtrerer IPv6, kopierer til poolpakkar, og frigjer ringposisjonen umiddelbart.

Når ringen er tom, vert øktens read-wait-hending levert til IOCP-ventepakke-bridga i `hio`, utan å opptekje ein polleringstråd. Synkrone hendingar rapporterer ikkje oppheng eller feil, så ventetida har ei øvre grense på 1 sekund; neste inntaking vil gjere ein forsvunnen adapter om til `ERROR_HANDLE_EOF`, utan permanent henging.

Éin inntakingsrunde handterer i flest 64 runde, for å unngå at ein filtreringsstorm opptek heile ein kjerne; ventar berre når inga pakke er henta i den gjeldande runda, og gjenkallar umiddelbart til kallarane dersom ein pakke er henta.

### Pakkesending

Wintun har ingen segmentering eller sjekksum-avlasting, så før sending brukast `wire_ready` til å dele GSO-superpakkar i vanlege segment og fylla ut sjekksummene.

Så reserverer ein ein sendingringsposisjon for kvar pakke, kopierer lasten og sender inn:

- Når ringen er full, avstår ein frå køyring noko gongar for å gje adaptertråden tid til å tømje seg.
- Om den framleis er full, vert attførige pakkar haldne til neste runde, og talet på sendte pakkar blir returnert.
- Pakkar med tom last blir direkte rekna som forbrukt.

Ved feil vert dei allereie innsendte føregåande pakkane haldne utanfor partiet; kallarane kastar desse innste for å unngå duplikatar ved nyprøving.

### Kontrollflata

`WinTunCtl` adressererast etter grenseflate-LUID; å endre adapternamn vil ikkje omdirigere kommandoen til ein annan grenseflate.

Ved opning set ein grenseflate-tilstanden til:

- `DadTransmits = 0`, nye adressar treng ikkje vente på dubbeladresseeksistering.
- Slå av ruteannonsering og forvalta/stilsett konfigurasjon, for å unngå at systemet injiserer adressar som tunnelen seinare vil slette.
- `NlMtu` bruker den konfigurerte verdien.

Adresse- og rute-snapshotar vart sådde frå kjernen ved opning, så omopning av einhet er framleis idepotent:

- Når ein adresse vert lagt til og allereie finst men med ein annan prefix, les ein den eksisterande rada og oppdaterer han til den nye prefixen.
- Sletting av ein adresse som ikkje finst, reknest som suksess.
- Ruter adressererast etter grenseflate, destinasjonsprefix og neste hopp; berre on-link-rader for `MIB_IPPROTO_NETMGMT` blir installerte og sletta.
- Sletting av ruter sender berre destinasjonsprefixar som er noterte i snapshoten, for å unngå feilaktig sletting av rader oppretta av andre prosessar etter `open`.
- Rader som systemet automatisk opprettar for grenseflate-adressar, vert ikkje overskrivne eller sletta.
- Windows-vidarsendingar har inga foretrekt kjelde-felt; `pref_src` deltek berre i cache-avvik; metric vert skriven tilbake med den kravde verdien på konfliktarader.

## Bruk

Opna frå standard søkeførdømt:

```rust
use itun_win::{WinTunCtl, WinTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(WinTunCtl, Vec<WinTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = itun_win::open(cfg)?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue_li))
}
```

Angje DLL-veg:

```rust
use std::path::Path;

use itun_trait::TunCfg;

fn open_with_dll(cfg: &TunCfg, dll: &Path) -> Result<(), Box<dyn std::error::Error>> {
  // Returnerer LibLoad når vegen ikkje finst eller biblioteket ikkje kan lastast.
  let (_ctl, _queue_li) = itun_win::open_with_dll(cfg, dll)?;
  Ok(())
}
```

Inntak og sending er konsistent med andre bakkendar:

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

## Rettar og distribusjon

Oppretting eller opning av Wintun-adapterar, konfigurasjon av grenseflate og IP Helper-adressar/ruter krev administratorrettar.

`wintun.dll` må distribuerast saman med programmet; lastefeil gjev `Error::LibLoad`, manglande inngangspunkt gjev `Error::Symbol`. Ved utilstrekjande rettar blir Win32-tilstanden korta til `TunError::PermissionDenied`.

Crate-et retar ikkje seg sjølv, og avinstallerer ikkje driverpakken: Wintun-driveren er ein maskinnivå-delt ressurs, handsama av den som deployerar.

## Grenseflatar

### `itun_win::open`

Lastar Wintun frå standard søkeførdømt, opnar eller opprettar ein adapter, startar ein økt og returnerer `(WinTunCtl, Vec<WinTunQueue>)`. Returnerer feil ved ulgaleg konfigurasjon, geometri som ikkje passar i ein poolblokk, lastefeil i biblioteket eller feil i Win32-kall.

### `itun_win::open_with_dll`

Som `open`, men lastar DLL-en frå ein eksplisitt veg; returnerer `LibLoad` dersom vegen ikkje er tilgjengeleg.

### `DLL_ENV`

Miljøvariabelnamn som overskriv DLL-vegen, verdi er `ITUN_WINTUN_DLL`.

### `WinTunQueue`

Implementerer `TunQueue<Batch = PktBatch>`, `queue_idx` er alltid 0. Inntatte pakkar kopiarast til poolpakkar, sendte pakkar delast opp og skrivast inn i den delte ringen.

### `WinTunCtl`

Implementerer `TunCtl`, gir `name`, `if_idx`, `mtu`, `set_mtu`, tillegg/sletting og lesing tilbake av adressar og ruter. MTU kan ikkje vera høgare enn opningverdien; sletting av adresse eller rute som ikkje lenger finst, reknest som suksess.

## Avhengigheiter

- [itun_trait](https://crates.io/crates/itun_trait): køar, kontrollflate og adresse-typar.
- [itun_pkt](https://crates.io/crates/itun_pkt): pool, IPv6-parsing og `wire_ready`-segmentering.
- [hio](https://atomgit.com/net3/hio): IOCP-ventepakke-bridge levert av `watch`-funksjonaliteten.
- [windows-sys](https://crates.io/crates/windows-sys): Wintun-last og IP Helper-kall.

## Detaljar for ytingsvurdering

${ ./bench/detail.md }
