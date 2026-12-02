# itun_trait

Pogodbeni sloj podatkovne in nadzorne ravnine za čisto IPv6 virtualno mrežno kartico.

Platformno ozadje, pogonski motor za obdelavo paketov in višje virtualno omrežje se opirajo izključno na tipe in lastnosti, opredeljene na tem mestu, zato vsaka plast izvede samo enkrat, ne da bi morala poznati, ali je osnovna plast Linux TUN, macOS `utun`, Wintun ali simulirana naprava v pomniku.

Ta crate ne drži naprav, pomnilniških blokov ali izvajalca in ne določa, kako virtualno omrežje naslavlja parnega komunalnika.

Vsi asinhroni metodi vrnejo golo `impl Future` z eksplicitnim seznamom ujetih `use<..>`, brez `dyn`, spakiranega future ali omejitve `Send`: izvajalec jedra namenskopolneva sproti niti, future pa lahko na celotnem obdobju drži posoje, ki niso `Send`.

## Osnovne sposobnosti

### Paketi in skupine brez kopiranja

`TunPkt` pred in za obremenitvijo rezervira po en kos zapisljivega prostora: glava obdelave, AEAD nonce in avtentični značek se berejo in pišejo na mestu, bajti obremenitve se ne prenašajo.

`TunBatch` nosi pakete v vrstnem redu prihoda in ponovno uporablja osnovni vektor; oddajalna pot neposredno pokliče `alloc_one` iz skladišča, ki pripada skupini, ne da bi se dotaknilega skladišča samega.

### Asinhrona vrsta

`TunQueue` ponuja pošiljanje in prejemanje v skupinah. Prejemanje doda pakete v skupino, ki jo je prenesel klicelec, in vrne število novih paketov; `Ok(0)` pomeni, da trenutno ni paketov. Preklic future za prejemanje mora pustiti skupino nespremenjeno, ker izvajalec teče s signalom za izklop v tekmi.

Oddajanje vrne število začetnih vnosov, ki jih je naprava dejansko porabila; preostali vnosi se preložijo v naslednji krog. Ozadje lahko združi pakete istega toka, zato je število lahko manjše od števila prenesenih paketov. Neuspešno oddajanje je morda delno porabljeno; klicelec lahko zavrže le celo skupino, ponovnega poskusa ni, da se izogne ponovni objavi.

### Nadzorna ravnina

`TunCtl` je sinhroni ročaj na jedru naprave, `CtlSink` je asinhrono vnosno okno, ki ga lahko drži poljubno jedro, `CtlCmd` pa skupni nabor ukazov za oba: dodajanje in brisanje naslovov, dodajanje in brisanje smeri, sinhronizacija celih tabel ter nastavljanje MTU.

- En naslov zadrži le eno masko; brisanje deluje po identiteti naslova, če vpis že ne obstoji, se šteje za uspeh.
- Ena upravljana ciljna maska zadrži le eno smer; brisanje deluje po identiteti, če smer že ne obstoji, se prav tako šteje za uspeh.
- Vnosa, ki jih je ustvarilo sistemsko, brisanje iz izseka ne odstrani; navadno dodajanje in brisanje tudi ne spreminjata sistemskih vnosov.
- `sync_addr_li` in `sync_route_li` sta uskladitev celotne naprave: primerjava po naslovu ali ciljni maski, v spodnjo plast se pošlje le odstopanje. Če se isti naslov ponovi, velja zadnja zapisava; zamenjava maske je eno brisanje in eno dodajanje.
- Primerjava smeri na obeh straneh preide skozi `norm_route`. Privzeta izvedba celi ciljno masko na omrežni naslov in nedoločen prednostni vir preoblika v `None`; Linux poleg tega metriku `0` preoblika v privzeto jedrska prioriteto `1024`, zato `metric: 0` na Linuxu pomeni privzeto prioriteto, ne zamenjalka. Izvedba mora biti idempotentna in `add_route`, `del_route`, `route_li` morajo uporabljati isto obliko.

### Izsek nadzorne ravnine

`CtlCache` shranjuje nameščene naslove in smeri naprave, da `TunCtl::addr_li` in `TunCtl::route_li` niso vsakokrat nujno brati jedro.

Vzdržuje le izsek in pravila identitete; sistemski klici, idempotentnost errno ter oblike normalizacije po platformah so prepuščeni ozadju:

- En naslov zadrži le eno masko; brisanje deluje po identiteti naslova in odstrani vse oblike maske tega naslova.
- Privzeto ciljna maska zadrži le eno smer; na Linuxu se upravljane smeri razlikujejo po ciljni maski in metriki, na macOSu, Windowsih in simuliranih napravah pa po ciljni maski odstranjujejo podvoje.
- Prekrivanje celih tabel jedra odstrani le popolna dvoje; zato so v jedru smeri z isto ciljno masko in več metriki še vidne, dokler ozadje ne izbriše starih vnosov.
- Po brisanju naslova smeri, ki ga določajo, le izpraznijo prednostni vir; sam vnos ostane.

### Življenjski krog virtualnega omrežja

`Vnet` določa štiri faze: namestitev, prejemanje paketov, izpit oddaje in odstranitev. Nadzorni ročaj se poda ob klicu, ne shranjuje v omrežju; zato omrežje ne more držati ročaja, ki bi presegel življenjski krog naprave.

Rezervacija glave, repa in MTU, ki jih razglasi `VnetSpec`, ne sme presegati vrednosti iz `TunCfg`. Geometrijo pomnilniškega bloka za prejemanje določa naprava; `run_pinned` pred odprtjem naprave zavrže širše razglasitve, `serve_local` pa nima `TunCfg` za primerjavo – odgovornost nosi klicelec.

### Opis paketov in tipi naslovov

`PktMeta` je trdno omejen na 16 bajtov, nosi pa sirovalno vrednost, `NetId`, velikost GSO segmenta, položaj in stanje kontrolne vsote. GSO paketi imajo tri stanja: brez prenosu z natančno kontrolno vsoto, brez prenosa a s kontrolno vsoto za dopolnitev, s prenosom segmentiranja; pri prenosu se vrzel za kontrolno vsoto izpelže iz vrste prenosa, `needs_csum` pa ni več avtoriteta.

`Ipv6Cidr` ohrani gostovske bite iz konstrukcije, ker mora deklaracija naslova nespremenjena priti v jedro; le `network` in `Ipv6Route::masked` obravnavajo maskirano omrežje kot identiteto. `is_claimable` preverja le naslov in zavrne povezavno lokalne, skupna, zanka in nedoločene naslove; dolžino maske preveri klicelec, ozadja pa za takšne deklaracije enotno vrnejo `NotSupported`.

`pref_src` v `Ipv6Route` deluje na Linuxu in macOSu; presmika na Windowsih nima tega polja in sodeluje le v odstopanju predpomnilnika. `metric` deluje na Linuxu in Windowsih; smerovno sporočilo na macOSu nima tega polja in prav tako sodeluje le v odstopanju predpomnilnika.

Privzete vrednosti `TunCfg` dovolijo takojšnje odprtje enovrstnega IPv6 mrežnega kartice: MTU 1500, rezervacija glave 128 B, rezervacija repa 32 B, filtriranje povezavno lokalnega in skupnega hrupa, omogočen `vnet_hdr`. Ime je omejeno na črke, števke, `_`, `-`, `.` v dolžini do 15 B in ne sme končati z piko ali presledkom.

## Najmanjša izvedba

Izvedba omrežja, ki le izprazni skupino prejetih paketov, ob namestivi pa razglasi en naslov:

```rust
use itun_trait::{CtlSink, Result, TunBatch, Vnet};

struct Drop;

impl<B: TunBatch, C: CtlSink> Vnet<B, C> for Drop {
  async fn on_attach(&mut self, ctl: &C) -> Result<()> {
    // Ob namestivi zapiši virtualni IPv6 naslov; neuspeh preneha s tekočo izvedbo.
    ctl.add_addr("2001:db8::1/64".parse()?).await
  }

  async fn on_tun_rx(&mut self, batch: &mut B, _ctl: &C) -> Result<()> {
    // Skupina se ponovno uporablja; če omrežje želi pakete ohraniti, jih mora samega kopirati.
    batch.clear();
    Ok(())
  }

  async fn poll_tun_tx(&mut self, _batch: &mut B, _ctl: &C) -> Result<usize> {
    // Ko ni čakajočih paketov, vrne 0; oddajalna pot počaka naslednji dogodek naprave za izpit.
    Ok(0)
  }
}
```

## Vmesnik

### `Vnet`

Edini vhod v življenjski krog omrežja. `on_attach` in `on_detach` privzeto uspešeta; `on_tun_rx` in `poll_tun_tx` sta nujno za izvesti. Izvajalec hkrati izpita prejemanje in `poll_tun_tx`; če prejemanje konča prej, se oddajalni future zavrzeta, zato omrežje lahko pakete vnaprej vstavi v skupino, a vsak v skupini mora biti sposoben samega oddaje.

### `VnetSpec`

Razglasitev rezervacije glave, repa in največje dolžine paketa, ki jih omrežje potrebuje. Privzete vrednosti se skladijo z `TunCfg`.

### `TunQueue`

Vrstni red naprave. `recv_batch` se sme prekliči le med čakanjem na pakete; `send_batch` ne zagotavlja varnosti preklica in se zavrzeta le ob razgradnji naprave.

### `TunCtl`

Sinhroni nadzorni ročaj. `apply_cmd` dodeli `CtlCmd` konkretni metodi; `sync_addr_li` in `sync_route_li` ponudita minimalno uskladitev odstopanj; `norm_route` določi obliko, v kateri naprava hrani smeri.

### `CtlSink`

Asinhroni nadzorni vnosni portal. `submit` odda en ukaz in konča, ko naprava ukaza izvede; ostale metode so bližnje ovojnice za operacije `TunCtl` z istim imenom. Sinhronizacija celih tabel prav tako uskladi celo napravo; ko več omrežij deli isto napravo, je treba dodajanje in brisanje izvajati po eno.

### `CtlCache`

Skupni izsek naslovov in smeri za ozadje. `addr_li` / `route_li` vrnejo le-brska, razvrščena in odvojena seznama; `replace_addr_li` / `replace_route_li` prekrivajo cele tabele jedra; `record_addr` / `forget_addr` vzdržujeta masko po identiteti naslova, `addr` vzame prvo obliko naslova, `contains_addr` ugotovi, ali točna oblika obstaja; `record_route` / `forget_route` vzdržujeta smer po ciljni maski, `record_route_at` / `forget_route_at` omogočata Linuxu vzdrževanje po ciljni maski in metriki; `route_other_metric` poišče stare vnose z isto ciljno masko in drugim metriku; `clear_pref_src` po brisanju naslova izprazni prednostni vir zankovanih smeri. Sistemski klici in obdelava errno niso v tem tipu.

### `CtlCmd`

Pregled nadzornih ukazov: `SetMtu`, `AddAddr`, `DelAddr`, `SyncAddrList`, `AddRoute`, `DelRoute`, `SyncRouteList`.

### `TunPkt`

Vmesnik za urejanje glave in repa posameznega paketa na mestu. Vsaka operacija je bodisi uspešna bodisi pušča paket nespremenjen: pri nezadostni rezervaciji se vrne `false` ali `None`, obremenitev se ne skrajša.

### `TunBatch`

Seznana vsebnika za skupine: `push`, `pop`, `slice`, `slice_mut`, `drop_front`, `clear`, `alloc_one`. `drop_front` odstrani začetne pakete, ki jih je naprava že prejela.

### `TunCfg`

Nastavitev naprave. `validate` pred odprtjem preveri najmanjši MTU, neniško število vrst in veljavnost imena vmesnika; platforma lahko zavrže vrednosti, ki jih ta tip sprejme, poroča pa konkretno ozadje.

### `Ipv6Cidr`

Naslov z dolžino maske. Podpira `FromStr`: goli naslov se razloži kot `/128`, `addr/prefix` kot ustrezna maska; maska nad 128 vrne `InvalidCidr`. `is_claimable` preveri, ali se naslov lahko razglasi.

### `Ipv6Route`

Ciljna maska, prednostni vir in metrika. `masked` celi cilj na omrežni naslov in nedoločen prednostni vir preoblika v `None`.

### `NetId`

Identiteta virtualnega omrežja, ki skupaj s paketom vstopi v `PktMeta` in omogoča razdeljevalniku, da omrežja loči brez ponovnega razlage obremenitve.

### `TunError`

Pogodbeno poenotena napaka. Ozadje uskladi napake operacijskega sistema v smiselne razlike `PermissionDenied`, `AlreadyExists`, `NotFound`, `NotSupported`, `Closed`; napake, ki se ne dajo uvrstiti, ostanejo kot `Io`.
