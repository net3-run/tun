# itun_win

Windowsi Wintun jagamälu ringi ja IP Helper juhtimiskonks.

Laadib dünaamiliselt `wintun.dll`-i, ühendab lugemisündmused `hio` IOCP ootepakimismehhanismiga ning sooritab jagatud ringi ja pakkide hulga vahel ühe vajaliku kopeerimise.

Juhtimiskonks kutsub IP Helper'i liidese LUID-i põhjal, seab MTU, keelab duplikaataadressi tuvastuse ja haldab IPv6 aadresse ning marsruute.

## Jõudluse mõõdetulemused

${ ./bench.md }

## Põhiomadused

### Wintuni dünaamiline sidumine

`Wintun` laadib teegi esmakordsel kasutamisel ja lahutab kõik sisenevad punktid; kuuel radal kutsub ainult funktsiooninäitajaid.

Vaikimisi laadimiskorra:

1. Keskkonnamuutuja `ITUN_WINTUN_DLL` määratud asukoht.
2. `wintun.dll` sama kausta kui rakendus.
3. Süsteemi vaikimisi otsimisjärjekord.

Esimesed kaks sammu viitatakse esimesena, et vältida pahatahtlikku `PATH`-sisetust palja failinimega DLL-i röövlimist; kui on vaja täielikult vältida vaikimisi otsingut, peaks paigaldus seadma keskkonnamuutuja või paigutama DLL-i rakenduse kõrval.

Kui samanimeline kohandur on juba olemas, avatakse see otse, muidu loodakse uus; kohanduri GUID tuletatakse nimest ja taandamisel jääb identsus stabiilseks.

Wintun'is on igal kohanduril ainult üks jagatud ringide paar, seega sõltumata `queue_cnt` suurusst avatakse alati ainult üks järjekord; mitme tuuma jaotamine toimub ülemisel tasemel voogude kauguse järgi. Üks kohandur lubab ainult ühte sessiooni; kui samanimeline kohandur avatakse teises protsessis, tagastatakse `AlreadyExists`.

### Pakkude vastuvõtt

`WinTunQueue` toob pakid vastuvõturingle, lahutab ja filtreerib IPv6, kopioneerib pakkide hulga pakkidesse ja vabastab kohe ringi auke.

Kui ring on tühi, antakse sessiooni lugemisootmise ühendus `hio` IOCP ootepakimissillale, ilma polleerimispulgi kasutajate hõivamata. Sünkroonsed ühendused ei teavita katkestusest ega vigadest, seega on ootamisel 1-sekundiline piirang; järgmine paki vastuvõtt muundab kadunud kohanduri `ERROR_HANDLE_EOF`-iks ja ei riputa püsivalt.

Üks paki vastuvõtt töötleb maksimaalselt 64 roundi, et vältida filteri tormi ühe tuuma täielikku hõivamist; oodetakse ainult siis, kui selles roundis paki veel ei ole saadud, kui on saadud, tagastatakse kohe kutsujale.

### Pakkude saatmine

Wintun'is ei ole segmenteerimist ega kontrollsumma offloadi; enne saatmist kasutatakse `wire_ready`-t GSO superpakkide tavalisteks segmentideks lõhkumiseks ja kontrollsummade täiendamiseks.

Seejärel reserveeritakse iga paki jaoks saatmisringi auk, kopeeritakse koormus ja kinnitatakse:

- Kui ring on täis, loovutatakse täitmiseõigus mitu korda, andes kohanduri pulgale aega tühjendamiseks.
- Kui ikkagi on täis, hoitakse jälejäänud paketid järgmise roundi ja tagastatakse saadetud arv.
- Tühja koormusega paketid peetakse otse tarbitud.

Kõrvalekaldumisel jäetakse juba kinnitatud esinduspaketid partii väljapoole; kutsuja heidab need kirjed, et vältida korduvuse esmasjärgset kordumist.

### Juhtimiskonks

`WinTunCtl` aadressib liidese LUID-i kohaselt; kohanduri ümbernimetamine ei suunda käsut teisele liidesele.

Avasel asetatakse liidese rida:

- `DadTransmits = 0` – uued aadressid ei pea ootama duplikaataadressi tuvastust.
- Keelatakse marsruudi teavitamine ning hostitud/staatiline konfiguratsioon, et vältida süsteemi sisselülitatud tunneli hiljem kustutatud aadresse.
- `NlMtu` kasutab konfigureeritud väärtust.

Aadresside ja marsruutide pildid seemneeritakse tuumast avamisel, seega seadme uuesti avamine jääb idempotentsena:

- Kui aadressi lisamisel on see juba olemas, kuid prefiks erineb, loetakse olemasolev rida ja uuendatakse uueks prefiksiks.
- Olematu aadressi kustutamine peetakse edukaks.
- Marsruudid aadressitakse liidese, sihtprefiksi ja järgmise suuna järgi; paigaldatakse ja kustutatakse ainult `MIB_IPPROTO_NETMGMT` on-link ridu.
- Marsruudi kustutamine edastab ainult pildil registreeritud sihtprefiks, et vältida `open` järel teiste protsesside poolt loodud ridade ekslikku kustutamist.
- Süsteemi liidese aadresside jaoks automaatselt loodud ridu ei kirjuta üle ega kustuta.
- Windowsi edasisuunduvates ridades puudub eelistatud allika väljakir; `pref_src` osaleb ainult pildide erinevuses; konfliktirides kirjutatakse metric tagasi nõutud väärtusega.

## Kasutamine

Avamine vaikimisi otsimisjärjestusest:

```rust
use itun_win::{WinTunCtl, WinTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(WinTunCtl, Vec<WinTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = itun_win::open(cfg)?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue_li))
}
```

DLL asukoha määramine:

```rust
use std::path::Path;

use itun_trait::TunCfg;

fn open_with_dll(cfg: &TunCfg, dll: &Path) -> Result<(), Box<dyn std::error::Error>> {
  // Kui asukoht puudub või teeki ei saa laadida, tagastatakse LibLoad.
  let (_ctl, _queue_li) = itun_win::open_with_dll(cfg, dll)?;
  Ok(())
}
```

Pakkude saatmine ja vastuvõtt muude tagakondadega kooskõlas:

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

## Õigused ja paigaldus

Wintuni kohanduri loomine või avamine, liidese ja IP Helper aadresside/marsruutide seadmine nõuavad administraatori õigusi.

`wintun.dll` tuleb rakendusega paigaldada; laadimise ebaõnnestumisel tagastatakse `Error::LibLoad`, sisepunkti puudumisel `Error::Symbol`. Piiratud õigustega kaardistatakse Win32 olek `TunError::PermissionDenied`-iks.

Crate ei tõsta oma õigusi ega eemalda draiveri pakki: Wintuni draiver on masinatasandi jagatud ressurss, mida haldab paigutaja.

## Liides

### `itun_win::open`

Laadib Wintuni vaikimisi otsimisjärjestusest, avab või loob kohanduri, käivitab sessiooni ja tagastab `(WinTunCtl, Vec<WinTunQueue>)`. Viga tagastatakse, kui konfiguratsioon on vigane, geomeetria ei mahu pakkide hulga blokki, teegi laadimine ebaõnnestub või Win32 käsk ebaõnnestub.

### `itun_win::open_with_dll`

Sarnane `open`-iga, kuid laadib DLL-i ekspliciitsest asukohast; kui asukoht pole kättesaadav, tagastatakse `LibLoad`.

### `DLL_ENV`

Keskkonnamuutuja, mis ülekirjutab DLL asukoha; väärtus on `ITUN_WINTUN_DLL`.

### `WinTunQueue`

Rakendab `TunQueue<Batch = PktBatch>`, `queue_idx` on alati 0. Vastuvõtul kopioneeritakse pakkide hulga pakkidesse, saatmisel jagatakse paketid ja kirjutatakse jagatud ringi.

### `WinTunCtl`

Rakendab `TunCtl`, pakub `name`-i, `if_idx`-i, `mtu`-t, `set_mtu`-t, aadresside ja marsruutide lisamist, kustutamist ja tagasilugemist. MTU ei tohi ületada avamisel määratud väärtust; juba olematu aadressi või marsruudi kustutamine peetakse edukaks.

## Sõltuvused

- [itun_trait](https://crates.io/crates/itun_trait): järjekord, juhtimiskonks ja aadressitüübid.
- [itun_pkt](https://crates.io/crates/itun_pkt): pakkide hulk, IPv6 lahutus ja `wire_ready` segmenteerimine.
- [hio](https://atomgit.com/net3/hio): `watch` omaduse pakutav IOCP ootepakimissilla.
- [windows-sys](https://crates.io/crates/windows-sys): Wintuni laadimine ja IP Helper kutsed.

## Jõudluse mõõdetulemuste üksikasjad

${ ./bench/detail.md }
