# itun_win

Wintunov prsten dijeljene memorije u sustavu Windows i upravljački pozadinski sustav temeljen na IP Helperu.

Dinamički učitava `wintun.dll`, događaj čitanja povezuje s mehanizmom IOCP paketa čekanja u `hio` te između dijeljenog prstena i paketa iz spremnika izvodi jednu nužnu kopiju.

Upravljačka ravnina poziva IP Helper prema LUID-u sučelja, konfigurira MTU, isključuje otkrivanje dupliciranih adresa te upravlja IPv6 adresama i rutama.

## Mjerenje performansi

${ ./bench.md }

## Ključne mogućnosti

### Dinamičko povezivanje s Wintunom

`Wintun` pri prvoj uporabi učitava biblioteku i razrješava sve ulazne točke, a u najčešće korištenom dijelu koda poziva samo pokazivače funkcija.

Zadani redoslijed učitavanja:

1. Putanja navedena u varijabli okruženja `ITUN_WINTUN_DLL`.
2. `wintun.dll` u istom direktoriju kao izvršna datoteka.
3. Zadani redoslijed pretraživanja sustava.

Prva se dva koraka izvršavaju prva kako bi se spriječilo da zlonamjerna stavka u `PATH`-u preotme DLL putem samog naziva datoteke; ako je potrebno u potpunosti izbjeći zadano pretraživanje, pri implementaciji treba postaviti varijablu okruženja ili smjestiti DLL uz izvršnu datoteku.

Ako adapter istog naziva već postoji, izravno se otvara; u suprotnom se stvara. GUID adaptera izvodi se iz naziva, pa njegov identitet ostaje stabilan nakon ponovnog pokretanja.

Wintun ima samo jedan par dijeljenih prstenova po adapteru, stoga se otvara samo jedan red bez obzira na vrijednost postavljenu u `queue_cnt`, a višejezgrena obrada ostvaruje se na višoj razini raspodjelom prema sažetku toka. Jedan adapter dopušta samo jednu sesiju; ako adapter istog naziva otvori drugi proces, vraća se `AlreadyExists`.

### Primanje paketa

`WinTunQueue` preuzima pakete iz prstena za primanje, raščlanjuje i filtrira IPv6 promet, kopira ga u pakete iz spremnika te odmah oslobađa mjesta u prstenu.

Kada je prsten prazan, događaj read-wait sesije predaje se mostu za IOCP pakete čekanja koji pruža `hio`, bez zauzimanja niti za cikličko ispitivanje. Sinkroni događaji ne prijavljuju prekid veze ni pogreške, pa čekanje ima gornju granicu od 1 sekunde; sljedeće primanje nestali adapter pretvara u `ERROR_HANDLE_EOF`, pa ne može doći do trajnog blokiranja.

Jedno primanje obrađuje najviše 64 runde kako bi se spriječilo da oluja filtriranih paketa zauzme cijelu jezgru; čeka se samo ako u toj rundi još nije primljen nijedan paket, a ako je paket već primljen, odmah se vraća pozivatelju.

### Slanje paketa

Wintun nema rasterеćenje segmentacije ni kontrolnih zbrojeva, pa se prije slanja pomoću `wire_ready` GSO superpaketi razdvajaju u uobičajene segmente i dopunjuju svi kontrolni zbrojevi.

Zatim se za svaki paket rezervira mjesto u prstenu za slanje, kopira korisni sadržaj i potvrđuje ga:

- Kada je prsten pun, nekoliko puta predaje kontrolu izvođenja kako bi nit adaptera imala vremena isprazniti ga.
- Ako je i dalje pun, preostali paketi zadržavaju se za sljedeću rundu i vraća se broj poslanih paketa.
- Paketi s praznim korisnim sadržajem izravno se smatraju potrošenima.

U slučaju pogreške prethodno potvrđeni početni paketi ostaju izvan serije; pozivatelj odbacuje te stavke kako ponovni pokušaj ne bi stvorio duplikate.

### Upravljačka ravnina

`WinTunCtl` koristi LUID sučelja za adresiranje, pa preimenovanje adaptera neće preusmjeriti naredbe na drugo sučelje.

Prilikom otvaranja postavlja retke sučelja na sljedeće vrijednosti:

- `DadTransmits = 0`, pa novostvorene adrese ne moraju čekati otkrivanje dupliciranih adresa.
- Isključuje oglase usmjerivača te upravljano konfiguriranje i konfiguriranje sa stanjem kako sustav ne bi ubacivao adrese koje tunel naknadno briše.
- `NlMtu` koristi konfiguriranu vrijednost.

Snimke adresa i ruta pri otvaranju dobivaju početno stanje iz jezgre, pa ponovno otvaranje uređaja ostaje idempotentno:

- Ako adresa pri dodavanju već postoji, ali s drugačijim prefiksom, čita se postojeći redak kako bi se ažurirao novim prefiksom.
- Brisanje adrese koja ne postoji smatra se uspješnim.
- Rute se adresiraju prema sučelju, odredišnom prefiksu i sljedećem skoku; instaliraju se i brišu samo on-link retci s `MIB_IPPROTO_NETMGMT`.
- Prilikom brisanja ruta šalju se samo odredišni prefiksi zabilježeni u snimci, kako bi se izbjeglo slučajno brisanje redaka koje su drugi procesi stvorili nakon `open`.
- Retci koje sustav automatski stvara za adrese sučelja ne mijenjaju se niti brišu.
- Retci prosljeđivanja u sustavu Windows nemaju polje preferiranog izvora, pa `pref_src` sudjeluje samo u izračunu razlika predmemorije; metrika se u sukobljenim retcima zapisuje natrag na zatraženu vrijednost.

## Uporaba

Otvaranje prema zadanom redoslijedu pretraživanja:

```rust
use itun_win::{WinTunCtl, WinTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(WinTunCtl, Vec<WinTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = itun_win::open(cfg)?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue_li))
}
```

Određivanje putanje DLL-a:

```rust
use std::path::Path;

use itun_trait::TunCfg;

fn open_with_dll(cfg: &TunCfg, dll: &Path) -> Result<(), Box<dyn std::error::Error>> {
  // Vraća LibLoad ako putanja ne postoji ili biblioteku nije moguće učitati.
  let (_ctl, _queue_li) = itun_win::open_with_dll(cfg, dll)?;
  Ok(())
}
```

Slanje i primanje paketa jednaki su kao kod drugih pozadinskih sustava:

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

## Dozvole i implementacija

Za stvaranje ili otvaranje Wintun adaptera, konfiguriranje sučelja te IP Helper adresa i ruta potrebne su administratorske ovlasti.

`wintun.dll` mora se isporučiti s programom; neuspjelo učitavanje vraća `Error::LibLoad`, a nedostajuća ulazna točka vraća `Error::Symbol`. Kada ovlasti nisu dostatne, Win32 status preslikava se u `TunError::PermissionDenied`.

Crate sam ne podiže ovlasti niti deinstalira paket upravljačkog programa: Wintun upravljački program zajednički je resurs na razini stroja i njime upravlja strana odgovorna za implementaciju.

## Sučelje

### `itun_win::open`

Učitava Wintun prema zadanom redoslijedu pretraživanja, otvara ili stvara adapter, pokreće sesiju i vraća `(WinTunCtl, Vec<WinTunQueue>)`. Vraća pogrešku ako je konfiguracija nevažeća, geometrija ne stane u blokove spremnika, učitavanje biblioteke ne uspije ili Win32 poziv ne uspije.

### `itun_win::open_with_dll`

Isto kao `open`, ali DLL učitava s izričito navedene putanje; ako putanja nije upotrebljiva, vraća `LibLoad`.

### `DLL_ENV`

Naziv varijable okruženja koja nadjačava putanju DLL-a jest `ITUN_WINTUN_DLL`.

### `WinTunQueue`

Implementira `TunQueue<Batch = PktBatch>`, a `queue_idx` je uvijek 0. Prilikom primanja podaci se kopiraju u pakete iz spremnika, a prilikom slanja paketi se razdvajaju i zapisuju u dijeljeni prsten.

### `WinTunCtl`

Implementira `TunCtl` i pruža `name`, `if_idx`, `mtu`, `set_mtu`, dodavanje i brisanje adresa i ruta te njihovo očitavanje. MTU ne smije biti veći od vrijednosti pri otvaranju; brisanje adrese ili rute koja više ne postoji smatra se uspješnim.

## Ovisnosti

- [itun_trait](https://crates.io/crates/itun_trait): redovi, upravljačka ravnina i vrste adresa.
- [itun_pkt](https://crates.io/crates/itun_pkt): spremnik, raščlanjivanje IPv6-a i segmentacija pomoću `wire_ready`.
- [hio](https://atomgit.com/net3/hio): most za IOCP pakete čekanja koji pruža značajka `watch`.
- [windows-sys](https://crates.io/crates/windows-sys): učitavanje Wintuna i pozivi IP Helpera.

## Pojedinosti mjerenja performansi

${ ./bench/detail.md }
