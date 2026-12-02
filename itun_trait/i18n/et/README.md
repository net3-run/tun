# itun_trait

Andmepu- ja juhtimiskontrolli lepingu kiht puhta IPv6 virtuaalse võrgupesa jaoks.

Platformi tagakood, pakettitöötlusmootor ja üleval kihi virtuaalsed võrgud sõltuvad ainult siin defineeritud tüüpidest ja omadustest, seega iga kiht peab need ainult korra implementeerima ning ei pea teadma, kas aluskiht on Linux TUN, macOS `utun`, Wintun või mällasimuleeritud seade.

See crate ei oma seadeid, puhvreid ega rakenduskonda ega määra, kuidas virtuaalsed võrgud aadressivad oma vastaspoi.

Kõik asünkroonsed meetodid tagastavad palja `impl Future` selge `use<..>` püüdemismarliga, ilma `dyn`-tähtede, kastitud future-de ega `Send`-piiranguteta: rakenduskond omab tuuma lõpuni väärtuslõngale, future saab kogu oma eluea vältel hoida `!Send` laenusid.

## Põhivõimekused

### Nullkoopia-paketid ja partiad

`TunPkt` reserveerib kandea ees ja taga kirjutatava ala: kapseldamise pead, AEAD nonce'i ja autentimismärgist on loetav ja kirjutatav kohapeal, kandea baidid ei liiguta.

`TunBatch` kannab pakette saabumise järjekorras ja taaskasutab alusvektorit; saatmistee kutsub otse `alloc_one`, et eraldada ruumi partiiga seotud poolist, ilma pooli ennast puudutamata.

### Asünkroonsed järjed

`TunQueue` pakub partykaupa saatmist ja vastuvõttu. Vastuvõtt lisab kutseja andmele partisse ja tagastab käitluse käigus uute pakettide arvu; `Ok(0)` tähendab, et hetkel pakette pole. Vastuvõtu future tühistamine peab partii muutumatuna jätma, kuna rakenduskond võistleb seda alla süütamisnõudega.

Saatmine tagastab seadme tegelikult tarbitud esimeste kirjete arvu; ülejäänud kirjed jäävad järgmisesse vooru. Tagarakend võib sama voo pakette liita, seega võib see arv olla väiksem kui edastatud pakettide arv. Saatmise ebaõnnestumisel võib osa pakette olla juba tarbitud; kutsuja peab kogu partii ära viskama ega tohi uuesti proovida, et vältida nende korduvat võrku saatmist.

### Juhtimiskontroll

`TunCtl` on seadme tuumale seotud sünkroonne käepide, `CtlSink` on asünkroonne esituspunkt, mida ükski tuum võib hoida, ja `CtlCmd` on mõlema ühine käsutekobar: aadresside lisamine ja eemaldamine, marsruutide lisamine ja eemaldamine, täislahtrite sünkroonimine ja MTU muutmine.

- Aadress hoiab ainult ühte eesliidet; kustmine kehtib aadressi identifitseerimise alusel ja puuduv sisse arvatakse edukaks.
- Hallatav sihi eesliide hoiab ainult ühte marsruuti; kustmine kehtib identifitseerimise alusel ja puuduv sisse arvatakse samuti edukaks.
- Süsteemi ise loodud ridelaid ei eemalda pilt-deleestumine; tavaline lisamine ja eemaldamine ei muuda süsteemiridleid.
- `sync_addr_li` ja `sync_route_li` on täisvahendi sünkroonimine: võrdlemine aadressi või sihi eesliide alusel, edastatakse ainult erinevused. Kui sama aadress esineb korduvina, võidab viimane kirjavõimalus; eesliidi vahetus on üks kustmine ja üks lisamine.
- Mõlemad marsruutide võrdlemise pooled läbivad `norm_route`. Vaikimisi teostus maskib sihtprefiksi võrguaadressiks ja taandab määramata eelistatud allika `None`-iks; Linux taandab lisaks metrika `0` tuuma vaikimisi prioriteediks `1024`, seega tähendab `metric: 0` Linuxis vaikimisi prioriteeti, mitte metamärki. Teostus peab olema idempotentne ning `add_route`, `del_route` ja `route_li` peavad kasutama sama kuju.

### Juhtimiskontrolli pilt

`CtlCache` säilitab seadmesse installitud aadressid ja marsruudid, nii et `TunCtl::addr_li` ja `TunCtl::route_li` ei pea iga kord tuumast lugema.

See hoitab ainult pildi ja identifitseerimise reegleid; süsteemikutsed, errno idempotentsus ja iga platformi normaliseerimise kuju jäävad tagakoodidele:

- Aadress hoiab ainult ühte eesliidet; kustmine kehtib aadressi identifitseerimise alusel, kustutades selle aadressi kõik eesliidi kuju.
- Vaikimisi säilitatakse ühe sihtprefiksi kohta ainult üks marsruut; Linuxis eristatakse hallatavaid marsruute sihtprefiksi ja metrika järgi, macOS-is, Windowsis ja emuleeritud seadmetes eemaldatakse duplikaadid sihtprefiksi järgi.
- Tuuma kogu tabeliga üle kirjutamisel eemaldatakse ainult täielikud duplikaadid, seega jäävad tuumas sama sihtkoha mitme metrikaga marsruudid nähtavaks, kuni tagarakend vanad read kustutab.
- Pärast aadressi kustmist puhastatakse teda puuduvaid marsruute ainult esmase allika väljund; rida ise jääb alles.

### Virtuaalse võrgu elutsükkel

`Vnet` määrab nelja etapi: paigaldamine, pakettide vastuvõtt, pakettide saatmise pollimine ja demonteerimine. Juhtimiskäepided edastatakse kutse kohta, mitte võrgus ei salvestata, seega võrk ei saa pidada käepidet, mis elab seadme elust kauem.

`VnetSpec`-is deklareeritud pea reservaat, saba reservaat ja MTU peavad olema väiksemad võrdvõrra `TunCfg` seadustamiste väärtustega. Vastuvõtu puhvri geomeetria määrab seade; `run_pinned` keeldub laiema deklaratsiooni vastu, enne seadet avamist, ja `serve_local`-il pole `TunCfg`-i, millega võrrelda – see on kutseja vastutus.

### Paketi kirjeldused ja aadressi tüübid

`PktMeta` on fikseerimata üle 16 baidi, kannab voo häbit, `NetId`, GSO segmendi suurust, kontrollsumma asukohta ja seisundit. GSO-paketid on kolmes seisundis: ilma offloadita kontrollsumma täielikult, ilma offloadita kontrollsumma täitmata, ja segmentatsioon-offloadiga; kui offload on olemas, järeldatakse kontrollsumma kuur offloadi tüübist ja `needs_csum` ei ole enam autoritatiivne.

`Ipv6Cidr` säilitab konstrueerimise ajal olnud hosti bitid, kuna aadressideklaratsioonid tuleb saata tuumasse muutmata kujul; ainult `network` ja `Ipv6Route::masked` käsitlevad maskitud võrku identiteedina. `is_claimable` kontrollib ainult aadressi ning lükkab tagasi lingikohased, multisaate, tagasiside ja määramata aadressid; prefiksi pikkuse otsustab kutsuja ning tagarakendid tagastavad nendele deklaratsioonidele ühtselt `NotSupported`.

`Ipv6Route` `pref_src` kehtib Linuxil ja macOSil; Windowsi edasiühenduse ridelid puuduvad see väli ja osalevad ainult puhvri erinevustes; `metric` kehtib Linuxil ja Windowsil, macOS marsruudi kirjed puuduvad see väli, osaledes samuti ainult puhvri erinevustes.

`TunCfg` vaikimisi väärtused on piisavad, et avada ühejärjega IPv6-kaabel otse: MTU 1500, pea reservaat 128 baiti, saba reservaat 32 baiti, filtreerimine liinilokaalset ja multicasti müra, `vnet_hdr` lubatud. Nimel on maksimaalselt 15 baiti täiad, numbrid, `_`, `-`, `.`, ja see ei tohi lõppeda punktiga või tühikuga.

## Minimaalne implementatsioon

Implementeerige võrk, mis tühjendab ainult vastuvõtu partii ning deklareerib aadressi paigaldamisel:

```rust
use itun_trait::{CtlSink, Result, TunBatch, Vnet};

struct Drop;

impl<B: TunBatch, C: CtlSink> Vnet<B, C> for Drop {
  async fn on_attach(&mut self, ctl: &C) -> Result<()> {
    // Kirjutab paigaldamisel virtuaalse IPv6 aadressi; ebaõnnestumine lõpetab käitluse.
    ctl.add_addr("2001:db8::1/64".parse()?).await
  }

  async fn on_tun_rx(&mut self, batch: &mut B, _ctl: &C) -> Result<()> {
    // Partiid taaskasutatakse; kui võrk peab pakette salvestama, peab neid ise koopia tegema.
    batch.clear();
    Ok(())
  }

  async fn poll_tun_tx(&mut self, _batch: &mut B, _ctl: &C) -> Result<usize> {
    // Kui saatmist ootavaid pakette pole, tagastatakse 0; saatmistee ootab järgmist seadme sündmust ja küsitleb siis uuesti.
    Ok(0)
  }
}
```

## Liides

### `Vnet`

Võrgu elutsükli ainus sisenemispunkt. `on_attach` ja `on_detach` õnnestuvad vaikimisi; `on_tun_rx` ja `poll_tun_tx` tuleb realiseerida. Käituskeskkond küsitleb samaaegselt pakettide vastuvõttu ja `poll_tun_tx`-i; kui vastuvõtt lõpeb esimesena, visatakse saatmise future ära. Seetõttu võib võrk panna pakette partiisse ette, kuid iga juba partiisse pandud pakett peab olema eraldi saadetav.

### `VnetSpec`

Deklareerib võrgule vajalik pea reservaat, saba reservaat ja maksimaalne paketi pikkus. Vaikimisi väärtused sobivad `TunCfg`-ga.

### `TunQueue`

Seadme järjekord. `recv_batch` tohib tühistada ainult pakettide ootamise faasis; `send_batch` ei taga tühistamisohutust ning visatakse ära ainult seadme mahavõtmisel.

### `TunCtl`

Sünkroonne juhtimiskäepide. `apply_cmd` suundab `CtlCmd`-i konkreetsetele meetoditele; `sync_addr_li` ja `sync_route_li` pakuvad minimaalset erinevuste sünkroonimist; `norm_route` määrab, kuju, mis seade marsruute hoiab.

### `CtlSink`

Asünkroonne juhtimiskäepide. `submit` esitab käsu ja lõpetab, kui seade selle kohaldab; ülejäänud meetodid on lühendatud wrapperid `TunCtl` sama nimeliste operatsioonide jaoks. Täislahtri sünkroonimine on samuti kogu seadme sünkroonimine; mitu võrgu jagades ühte seadet tuleb sisselisi üks-ühe kaupa lisada ja eemaldada.

### `CtlCache`

Aadresside ja marsruutide pilt, mida tagakoodid jagavad. `addr_li` / `route_li` tagastavad sorteeritud ja duplikaatideta loetu loendi; `replace_addr_li` / `replace_route_li` kirjutavad tuuma täislahtriga üle; `record_addr` / `forget_addr` hoiavad aadressi identifitseerimise alusel ühte eesliidet, `addr` toob selle aadressi esimese kuju, `contains_addr` kontrollib, kas täpne kuju eksisteerib; `record_route` / `forget_route` hoiavad sihi eesliide alusel ühte marsruuti, `record_route_at` / `forget_route_at` on Linuxil sihi eesliide ja meetriku alusel hoidmiseks; `route_other_metric` otsib sama sihi, teise meetriku vanu ridelaid; `clear_pref_src` puhastab aadressi kustmisjärgselt puuduvate marsruutide esmase allika. Süsteemikutsed ja errno käitlus ei ole selle tüübi osa.

### `CtlCmd`

Juhtimiskäsu enum: `SetMtu`, `AddAddr`, `DelAddr`, `SyncAddrList`, `AddRoute`, `DelRoute`, `SyncRouteList`.

### `TunPkt`

Üksikpaketil kohapealset pea ja saba redigeerimise liides. Iga toiming on kas edukas või jätab paketi muutmata: kui reservaat on puudulik, tagastatakse `false` või `None`, kandea ei katke.

### `TunBatch`

Järjestatud partiainner: `push`, `pop`, `slice`, `slice_mut`, `drop_front`, `clear`, `alloc_one`. `drop_front` kasutatakse seadme juba vastu võetud esimese paketi eemaldamiseks.

### `TunCfg`

Seadme seadistus. `validate` kontrollib avamise eel minimaalset MTU-d, mitme-nulli jõesse ja liidesenime legitiimsust; platform võib siiski keelduda selle tüübi poolt aktsepteeritud väärtustest, mida teavitab konkreetne tagakood.

### `Ipv6Cidr`

Aadress koos eesliide pikkusega. Toetab `FromStr`-i: paljas aadress tõlgendatakse `/128`-ina, `addr/prefix` tõlgendatakse vastavale eesliidele; eesliide üle 128 tagastab `InvalidCidr`. `is_claimable` määrab, kas aadress on deklareeritav.

### `Ipv6Route`

Sihi eesliide, esmane allikas ja meetrik. `masked` maskib sihi võrguaadressiks ja taandamata esmase allika `None`-iks.

### `NetId`

Virtuaalse võrgu identifikaator, mis siseneb paketi kaudu `PktMeta`-sse, võimaldades jagajatel võrgusid eristada ilma kandea korduseta.

### `TunError`

Ühtne lepingu viga. Tagakoodid kaardistavad operatsioonisüsteemi ebaõnnestumised semantilisteks variantideks nagu `PermissionDenied`, `AlreadyExists`, `NotFound`, `NotSupported`, `Closed`; kategeerimata vead jäävad `Io`-na.
