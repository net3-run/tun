# itun_trait

Sloj ugovora podatkovne i upravljačke ravnine za virtualno mrežno sučelje koje koristi isključivo IPv6.

Pozadinske implementacije platformi, mehanizam za obradu paketa i virtualne mreže viših slojeva ovise samo o tipovima i značajkama definiranim ovdje, pa svaki sloj treba implementirati samo jednom i ne mora znati je li u osnovi Linux TUN, macOS `utun`, Wintun ili simulirani uređaj u memoriji.

Ovaj crate ne posjeduje uređaje, međuspremnike ni izvršno okruženje i ne propisuje kako virtualne mreže adresiraju protustrane.

Sve asinkrone metode vraćaju izravni `impl Future`, s eksplicitnim popisima hvatanja `use<..>`, bez `dyn`, zapakiranih future-a ili ograničenja `Send`: izvršno okruženje svakoj niti dodjeljuje isključivu jezgru, pa future-i mogu tijekom cijelog trajanja držati `!Send` posudbe.

## Temeljne mogućnosti

### Paketi i grupe bez kopiranja

`TunPkt` ispred i iza korisnih podataka ostavlja prostor za pisanje: zaglavlja enkapsulacije, AEAD nonce i oznake autentifikacije čitaju se i zapisuju na mjestu, a bajtovi korisnih podataka ne premještaju se.

`TunBatch` nosi pakete redoslijedom dolaska i ponovno koristi temeljni vektor; put slanja izravno poziva `alloc_one` za dodjelu iz pool-a kojem grupa pripada, bez pristupa samom pool-u.

### Asinkroni redovi

`TunQueue` omogućuje grupno slanje i primanje. Primanje dodaje pakete u grupu koju je proslijedio pozivatelj i vraća broj novododanih paketa u tom pozivu, a `Ok(0)` znači da trenutno nema paketa; otkazivanje future-a primanja mora ostaviti grupu nepromijenjenom jer izvršno okruženje taj future i signal zaustavljanja međusobno natječe.

Slanje vraća broj početnih unosa koje je uređaj stvarno potrošio, a preostali unosi ostaju za sljedeći krug. Pozadinska implementacija može spajati pakete istog toka, pa taj broj može biti manji od broja proslijeđenih paketa. Neuspješno slanje može već djelomično potrošiti grupu; pozivatelj smije samo odbaciti cijelu grupu, a ne smije ponoviti pokušaj, kako bi se izbjeglo ponovno slanje istih paketa na mrežu.

### Upravljačka ravnina

`TunCtl` je sinkrona ručka na jezgri uređaja, `CtlSink` je asinkrono sučelje za predaju naredbi koje se može držati na bilo kojoj jezgri, a `CtlCmd` je njihov zajednički skup naredbi: dodavanje i uklanjanje adresa, dodavanje i uklanjanje ruta, sinkronizacija cijele tablice i prilagodba MTU-a.

- Za jednu adresu zadržava se samo jedan prefiks; brisanje djeluje prema identitetu adrese, a nepostojanje unosa smatra se uspjehom.
- Za jedan upravljani odredišni prefiks zadržava se samo jedna ruta; brisanje djeluje prema identitetu, a nepostojanje rute također se smatra uspjehom.
- Brisanja izvedena iz snimke ne uklanjaju retke koje je sustav sam uspostavio; uobičajeno dodavanje i uklanjanje također ne mijenja retke sustava.
- `sync_addr_li` i `sync_route_li` usklađuju cijeli stroj: uspoređuju se adrese odnosno odredišni prefiksi i šalju se samo razlike. Ako se ista adresa pojavi više puta, vrijedi posljednji napisani oblik; promjena prefiksa predstavlja jedno brisanje i jedno dodavanje.
- Obje strane usporedbe ruta prolaze kroz `norm_route`. Zadana implementacija maskira odredišni prefiks na mrežnu adresu i neodređeni preferirani izvor pretvara u `None`; Linux dodatno metriku `0` pretvara u zadani prioritet jezgre `1024`, pa `metric: 0` na Linuxu znači zadani prioritet, a ne džoker. Implementacija mora biti idempotentna i osigurati da `add_route`, `del_route` i `route_li` koriste isti oblik.

### Snimka upravljačke ravnine

`CtlCache` čuva adrese i rute postavljene na jednom uređaju, pa `TunCtl::addr_li` i `TunCtl::route_li` ne moraju svaki put čitati jezgru.

Održava samo snimku i pravila identiteta, dok sustavni pozivi, idempotentnost vezana uz errno i oblici normalizacije za pojedine platforme ostaju u pozadinskoj implementaciji:

- Za jednu adresu zadržava se samo jedan prefiks; brisanje djeluje prema identitetu adrese i uklanja sve oblike prefiksa te adrese.
- Zadano se za jedan odredišni prefiks zadržava samo jedna ruta; upravljane rute na Linuxu razlikuju se prema odredišnom prefiksu i metriki, dok se na macOS-u, Windowsima i simuliranim uređajima uklanjaju duplikati prema odredišnom prefiksu.
- Kod prepisivanja cjelokupnom tablicom jezgre uklanjaju se samo potpuno jednaki duplikati, pa više ruta prema istom odredištu s različitim metrikama ostaje vidljivo u jezgri sve dok pozadinska implementacija ne izbriše stare retke.
- Nakon brisanja adrese kod ruta pričvršćenih za nju čisti se samo preferirani izvor, dok se sam redak zadržava.

### Životni ciklus virtualne mreže

`Vnet` propisuje četiri faze: pričvršćivanje, primanje paketa, anketiranje odlaznih paketa i odvajanje. Upravljačke ručke prosljeđuju se pri svakom pozivu umjesto da se čuvaju u mreži, pa mreža ne može držati ručke dulje od životnog vijeka uređaja.

Rezerve zaglavlja i repa te MTU deklarirani u `VnetSpec` smiju biti samo manji od ili jednaki konfiguracijskim vrijednostima u `TunCfg`. Geometriju međuspremnika za primanje određuje uređaj; `run_pinned` odbacuje širu deklaraciju prije otvaranja uređaja, a `serve_local` nema `TunCfg` za usporedbu pa odgovornost snosi pozivatelj.

### Opis paketa i adresni tipovi

`PktMeta` ima fiksnu veličinu od najviše 16 bajtova i nosi hash toka, `NetId`, veličinu GSO segmenta te mjesto i stanje kontrolnog zbroja. GSO paketi imaju tri stanja: bez preuzimanja obrade i s potpunim kontrolnim zbrojem, bez preuzimanja obrade, ali s kontrolnim zbrojem koji treba nadopuniti, te s preuzimanjem segmentacije. Kada je preuzimanje obrade aktivno, mjesto kontrolnog zbroja izvodi se iz njegove vrste, a `needs_csum` više nije mjerodavno.

`Ipv6Cidr` zadržava bitove hosta iz trenutka konstrukcije jer se deklaracija adrese mora nepromijenjena poslati jezgri; samo `network` i `Ipv6Route::masked` maskiranu mrežu smatraju identitetom. `is_claimable` provjerava samo adresu i odbija adrese lokalne veze, multicast adrese, loopback adrese i neodređenu adresu; duljinu prefiksa prosuđuje pozivatelj, a pozadinske implementacije za te deklaracije jedinstveno vraćaju `NotSupported`.

`pref_src` tipa `Ipv6Route` djeluje na Linuxu i macOS-u; retci za prosljeđivanje na Windowsima nemaju to polje pa ono sudjeluje samo u izračunu razlika predmemorije. `metric` djeluje na Linuxu i Windowsima; usmjerivačke poruke na macOS-u nemaju to polje pa i ono sudjeluje samo u izračunu razlika predmemorije.

Zadane vrijednosti `TunCfg` odmah omogućuju otvaranje IPv6 mrežnog sučelja s jednim redom: MTU 1500, rezerva zaglavlja 128 bajtova, rezerva repa 32 bajta, filtriranje šuma lokalnih veza i multicast prometa te uključen `vnet_hdr`. Naziv je ograničen na najviše 15 bajtova i smije sadržavati slova, znamenke, `_`, `-` i `.`, a ne smije završavati točkom ni razmakom.

## Minimalna implementacija

Implementirajte mrežu koja samo prazni grupu primljenih paketa i pri pričvršćivanju deklarira adresu:

```rust
use itun_trait::{CtlSink, Result, TunBatch, Vnet};

struct Drop;

impl<B: TunBatch, C: CtlSink> Vnet<B, C> for Drop {
  async fn on_attach(&mut self, ctl: &C) -> Result<()> {
    // Pri pričvršćivanju zapisuje virtualnu IPv6 adresu; neuspjeh prekida ovo izvođenje.
    ctl.add_addr("2001:db8::1/64".parse()?).await
  }

  async fn on_tun_rx(&mut self, batch: &mut B, _ctl: &C) -> Result<()> {
    // Grupe se ponovno koriste, pa mreža mora sama kopirati pakete ako ih želi zadržati.
    batch.clear();
    Ok(())
  }

  async fn poll_tun_tx(&mut self, _batch: &mut B, _ctl: &C) -> Result<usize> {
    // Ako nema paketa za slanje, vraća 0, a put slanja čeka sljedeći događaj uređaja prije ponovnog anketiranja.
    Ok(0)
  }
}
```

## Sučelja

### `Vnet`

Jedina ulazna točka životnog ciklusa mreže. `on_attach` i `on_detach` zadano uspijevaju; `on_tun_rx` i `poll_tun_tx` moraju se implementirati. Izvršno okruženje istodobno anketira primanje paketa i `poll_tun_tx`, pa ako se primanje paketa završi prvo, odbacuje future slanja. Zato mreža može unaprijed staviti pakete u grupu, ali svaki paket koji je već stavljen u grupu mora se moći zasebno poslati.

### `VnetSpec`

Deklarira rezervu zaglavlja, rezervu repa i najveću duljinu paketa koje mreža zahtijeva. Zadane vrijednosti podudaraju se s `TunCfg`.

### `TunQueue`

Red uređaja. `recv_batch` smije se otkazati samo u fazi čekanja paketa; `send_batch` ne jamči sigurnost pri otkazivanju i odbacuje se samo pri rastavljanju uređaja.

### `TunCtl`

Sinkrona upravljačka ručka. `apply_cmd` usmjerava `CtlCmd` na odgovarajuću metodu; `sync_addr_li` i `sync_route_li` omogućuju usklađivanje s minimalnim razlikama; `norm_route` definira oblik u kojem uređaj čuva rute.

### `CtlSink`

Asinkrono sučelje za predaju upravljačkih naredbi. `submit` predaje jednu naredbu i završava nakon što je uređaj primijeni; ostale metode kratki su omotači istoimenih operacija tipa `TunCtl`. Sinkronizacija cijele tablice također usklađuje cijeli uređaj, pa kad više mreža dijeli jedan uređaj, unose treba pojedinačno dodavati i uklanjati.

### `CtlCache`

Zajednička snimka adresa i ruta za pozadinske implementacije. `addr_li` / `route_li` vraćaju sortirane popise bez duplikata koji su samo za čitanje; `replace_addr_li` / `replace_route_li` prepisuju ih cjelokupnom tablicom jezgre; `record_addr` / `forget_addr` održavaju jedan prefiks prema identitetu adrese, `addr` uzima prvi oblik te adrese, a `contains_addr` provjerava postoji li točan oblik; `record_route` / `forget_route` održavaju jednu rutu prema odredišnom prefiksu, `record_route_at` / `forget_route_at` omogućuju Linuxu održavanje prema odredišnom prefiksu i metriki; `route_other_metric` pronalazi stare retke s istim odredištem i drugom metrikom; `clear_pref_src` nakon brisanja adrese čisti preferirani izvor ruta pričvršćenih za nju. Sustavni pozivi i obrada errno-a ne spadaju u ovaj tip.

### `CtlCmd`

Enumeracija upravljačkih naredbi: `SetMtu`, `AddAddr`, `DelAddr`, `SyncAddrList`, `AddRoute`, `DelRoute`, `SyncRouteList`.

### `TunPkt`

Sučelje za uređivanje zaglavlja i repa jednog paketa na mjestu. Svaka operacija ili uspije ili ostavlja paket nepromijenjen: ako nema dovoljno rezerviranog prostora, vraća `false` ili `None` i ne skraćuje korisne podatke.

### `TunBatch`

Uređeni spremnik grupa: `push`, `pop`, `slice`, `slice_mut`, `drop_front`, `clear`, `alloc_one`. `drop_front` koristi se za uklanjanje početnih paketa koje je uređaj već primio.

### `TunCfg`

Konfiguracija uređaja. `validate` prije otvaranja provjerava minimalni MTU, da broj redova nije nula i ispravnost naziva sučelja; platforma i dalje može odbiti vrijednosti koje ovaj tip prihvaća, a to prijavljuje konkretna pozadinska implementacija.

### `Ipv6Cidr`

Adresa s duljinom prefiksa. Podržava `FromStr`: sama adresa raščlanjuje se kao `/128`, a `addr/prefix` kao odgovarajući prefiks; prefiks veći od 128 vraća `InvalidCidr`. `is_claimable` utvrđuje je li adresu moguće deklarirati.

### `Ipv6Route`

Odredišni prefiks, preferirani izvor i metrika. `masked` maskira odredište na mrežnu adresu i neodređeni preferirani izvor pretvara u `None`.

### `NetId`

Identifikator virtualne mreže koji s paketom ulazi u `PktMeta` i omogućuje demultiplekseru razlikovanje mreža bez ponovnog raščlanjavanja korisnih podataka.

### `TunError`

Objedinjena pogreška ugovora. Pozadinske implementacije neuspjehe operacijskog sustava preslikavaju u semantičke varijante poput `PermissionDenied`, `AlreadyExists`, `NotFound`, `NotSupported`, `Closed` i drugih; pogreške koje nije moguće svrstati ostaju `Io`.
