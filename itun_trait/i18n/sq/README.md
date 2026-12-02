# itun_trait

Shtresa e kontratës së planit të të dhënave dhe planit të kontrollit për një kartë rrjeti virtuale pastër IPv6.

Backendet e platformës, motorët e punimit me paketa dhe rrjetet virtuale të shtresës së sipërme varen vetëm nga llojet dhe veçoritë e përcaktuara këtu, prandë secila shtresë duhet të realizohet vetëm një herë, pa pasur nevojë të dijë nëse shtresa e poshtme është Linux TUN, macOS `utun`, Wintun apo një pajisje e simuluar në memorie.

Ky crate nuk mban pajisje, buffer as runtime, dhe nuk përcakton se si rrjetet virtuale adresojnë homojt.

Të gjitha metodat asinkrone kthejnë `impl Future` të zhveshur, me lista të qarta kapjeje `use<..>`, pa `dyn`, future të mbështjellë as kufizime `Send`: runtime zotëson çekërat ekskluzivisht për çdo thread, futures mund të mbajnë referime `!Send` për të gjithë jetëzakonin.

## Aftësi thelbësore

### Paketa dhe batch me kopjim zero

`TunPkt` ruan një segment të shkrueshëm para dhe pas ngarkesës: kryet e enkapsulimit, AEAD nonce dhe etiqetet e autentikimit lexohen dhe shkruhen në vend, bajtet e ngarkesës nuk lëvizen.

`TunBatch` mban paketat sipas rendit të mbërritjes dhe ripërdor vektorin e poshtëm; shtegu i dërgimit thirr në mënyrë të drejtpërdrejtë `alloc_one` për të alokuar nga rezervuari te i cili i përket batch-i, pa prekur rezervuarin vetë.

### Fletore asinkrone

`TunQueue` ofron dërgim dhe marrje në batch. Marrja shton te batch-i i kaluar nga thirrësi dhe kthen sasinë e shtuar këtë herë; `Ok(0)` nënkupton që aktualisht nuk ka paketa; anulimi i future-s së marrjes duhet të lërë batch-in të pandryshuar, sepse runtime e garon atë me sinjalin e ndërrimit.

Dërgimi kthen sasinë e parashqeve të përparuara që pajisja i konsumoi realisht; parashqet mbetëse lihen për rundin tjetër. Backendi mund të bashkojë paketa të të njëjtit rrjedhje, prandë ky numër mund të jetë më i vogël se numri i paketimeve të kaluara. Dështimi i dërgimit mund të ketë konsumuar realisht pak; thirrësi mund vetëm të hedhë batch-in e tërë, pa përsëritur, për të evituar dërgim të dyfishuar.

### Plani i kontrollit

`TunCtl` është dorëzja sinkrone e bërthamës së pajisjes, `CtlSink` është porta asinkrone e dorëzimit që çdo bërthamë mund ta mbajë, `CtlCmd` është bashkësia e komandave të përbashkët mes dyerve: shtim dhe çfsirje adresash, shtim dhe çfsirje routes, sinkronizim i tërë tabelës dhe rregullim i MTU.

- Një adresë ruan vetëm një prefiks; çfsirja vepron sipas identitetit të adresës; nëse hyrja nuk ekziston më, konsiderohet sukses.
- Një prefiks destinacioni i menaxhuar ruan vetëm një rutë; çfsirja vepron sipas identitetit; nëse nuk ekziston më, poashtu konsiderohet sukses.
- Rreshtet e krijuara nga vetë sistemi nuk hiqen nga çfsirjet e çmura nga snapshot-i; shtimet dhe çfsirjet normale as nuk rishkruajnë rreshtet e sistemit.
- `sync_addr_li` dhe `sync_route_li` janë rregullim i tërë pajisjes: krahasojnë sipas adresës ose prefiksit destinacioni dhe dërgojnë vetëm dallimet. Kur e njëjta adresë shfaqet përsëri, shkrimi i fundit fiton; ndryshimi i prefiksit është një çfsirje plus një shtim.
- Krahasimi i routes nga dy anët kalon përmes `norm_route`. Zbatimi parazdhësie e maskon prefiksin destinacionit te adresa e rrjetit dhe e thjeshton burimin e parë të papecaktuar në `None`; Linux shtonë e thjeshton metric `0` në prioritetin parazdhësie të bërthamës `1024`, prandë në Linux `metric: 0` do të thotë prioritet parazdhësie, jo i përgjithshëm. Zbatimi duhet të jetë idempotent, dhe `add_route`, `del_route`, `route_li` duhet të përdorin të njëjtin formë.

### Snapshot i planit të kontrollit

`CtlCache` ruan adresat dhe routes të instaluara të një pajisjeje, kështu që `TunCtl::addr_li` dhe `TunCtl::route_li` nuk kanë nevojë të lexojnë bërthamën çdo herë.

Ajo ruan vetëm snapshot-in dhe rregullat e identitetit; thirrjet e sistemit, idempotenca e errno dhe formatat e normalizuar të secilës platformë lihen te backend-i:

- Një adresë ruan vetëm një prefiks; çfsirja vepron sipas identitetit të adresës, pastëson tërë formatet e prefiksit të asaj adrese.
- Parazdhësie, një prefiks destinacioni ruan vetëm një rutë; routes e menaxhuara në Linux dallohen sipas prefiksit destinacioni plus metric, ndërsa macOS, Windows dhe pajisjet e simuluar heqin dubliket sipas prefiksit destinacioni.
- Kur mban me tabelën e plotë të bërthamës, hiqen vetëm duplicatet e plota, prandë routes me të njëjtin destinacion por metric të ndryshme në bërthamë mbeten të dukshme derisa backend-i t'i heqë rreshtet e vjetra.
- Pas çfsirjes së adresës, routes e fikur në të vetëm e pastrojnë burimin e parë; rreshti vetë ruhet.

### Jeta e rrjetit virtual

`Vnet` përcakton katër faza: montimi, marrja e paketimeve, polling-u i dërgimit dhe demontimi. Dorëzja e kontrollit kalohet për secilën thirrje, jo ruhet në rrjet, prandë rrjeti nuk mund të mbajë një dorëzë që zgjat më shumë se jeta e pajisjes.

Rezervimi i kryes, rezervimi i fundit dhe MTU të deklaruara nga `VnetSpec` mund vetëm të jenë më të vogël ose baras me vlerat e konfigurimit `TunCfg`. Gjeometria e buffer-it të marrjes përcaktohet nga pajisja; `run_pinned` e refuzon deklaratën më të gjerë para hapjes së pajisjes, `serve_local` nuk ka `TunCfg` për krahasim, është përgjegjësi e thirrësit.

### Përshkrimet e paketeve dhe llojet e adresave

`PktMeta` është i fiksuar jo më shumë se 16 bajta, bart hash të rrjedhjes, `NetId`, madhësinë e segmentit GSO, pozicionin e checksum dhe gjendjen. Paketat GSO kanë tri gjendje: pa offload me checksum të plotë, pa offload me checksum në pritje, me offload segmentimi; kur ka offload, sloti i checksum-it derivohet nga lloji i offload-it, `needs_csum` nuk është më autoritar.

`Ipv6Cidr` ruan bitat e hostit të kohës së ndërtimit, sepse deklaratat e adresave duhet të dërgohen te bërthama siç janë; vetëm `network` dhe `Ipv6Route::masked` trajtojnë rrjetin e maskuar si identitet. `is_claimable` konteston vetëm adresën, e refuzon adresat link-local, multicast, loopback dhe të përcaktuara; gjatësia e prefiksit gjykohet nga thirrësi, backend-i kthen njëbashkë `NotSupported` për këto deklarata.

`pref_src` i `Ipv6Route` vlen në Linux dhe macOS; rreshtet e transfertës në Windows nuk kanë këtë fushë, ajo vetëm pjesmerr në dallimet e cache-it; `metric` vlen në Linux dhe Windows; mesazhet e routes në macOS nuk kanë këtë fushë, poashtu vetëm pjesmerr në dallimet e cache-it.

Vlerat parazdhësie të `TunCfg` mund direkt të hapin një kartë IPv6 me një fletore: MTU 1500, rezervim krese 128 bajta, rezervim fundi 32 bajta, filtrim zhurmë link-local dhe multicast, aktivizim `vnet_hdr`. Emri kufizohet në alfabetik, numra, `_`, `-`, `.` brenda 15 bajtash, dhe nuk mund të përfundojë me pikë ose hapësirë.

## Zbatimi minimal

Zbatoni një rrjet që vetëm e pastron batch-in e marrjes dhe deklaron një adresë te montimi:

```rust
use itun_trait::{CtlSink, Result, TunBatch, Vnet};

struct Drop;

impl<B: TunBatch, C: CtlSink> Vnet<B, C> for Drop {
  async fn on_attach(&mut self, ctl: &C) -> Result<()> {
    // Gjatë montimit shkruan adresën virtuale IPv6; dështimi do të ndalojë këtë ekzekutim.
    ctl.add_addr("2001:db8::1/64".parse()?).await
  }

  async fn on_tun_rx(&mut self, batch: &mut B, _ctl: &C) -> Result<()> {
    // Batch-i ripërdoret; nëse rrjeti duet të ruanë paketa, duhet t'i kopjojë vetë jashtë.
    batch.clear();
    Ok(())
  }

  async fn poll_tun_tx(&mut self, _batch: &mut B, _ctl: &C) -> Result<usize> {
    // Kur nuk ka paketa në pritje, kthen 0; shtegu i dërgimit pret deri te ngjarja tjetër e pajisjes për të bërë polling përsëri.
    Ok(0)
  }
}
```

## Ndërfaqe

### `Vnet`

Hyrja e vetme e jetës së rrjetit. `on_attach` dhe `on_detach` parazdhësisht kenë sukses; `on_tun_rx` dhe `poll_tun_tx` duhet të zbatohen. Runtime bën polling paralel për marrje dhe `poll_tun_tx`; kur marrja përfundon e para, future-i i dërgimit hiqet, prandë rrjeti mund të vendosë paketat në batch me paraprim, por çdo paketë e vendosur në batch duhet të mund të dërgohet veçmas.

### `VnetSpec`

Deklaroni rezervimin e kryes, rezervimin e fundit dhe gjatësinë maksimale të paketës që rrjeti ka nevojë. Vlerat parazdhësie përputhen me `TunCfg`.

### `TunQueue`

Fletorë e pajisjes. `recv_batch` lejo vetëm anulim në fazën e pritjes së paketeve; `send_batch` nuk garanton siguri anulimi, vetëm hiqet kur pajisja shqetësohet.

### `TunCtl`

Dorëzë sinkrone e kontrollit. `apply_cmd` shpërpret `CtlCmd` te metodat konkrete; `sync_addr_li` dhe `sync_route_li` ofrojnë rregullim minimal të dallimeve; `norm_route` përcakton formën me të cilën pajisja ruan routes.

### `CtlSink`

Porta asinkrone e dorëzimit të kontrollit. `submit` dorëzon një komandë dhe përfundon pas aplikimit nga pajisja; metodat e tjera janë mbështjellës shpejtësie mbi operacionet me emër të njëjtë në `TunCtl`. Sinkronizimi i tërë tabelës poashtu rregullon tërë pajisjen; kur shumë rrjete ndajnë një pajisje, shtimet dhe çfsirjet duhen bërë një nga një.

### `CtlCache`

Snapshot i adresave dhe routes i përbashkët nga backendet. `addr_li` / `route_li` kthejnë lista të renditura dhe pa duplikata, vetëm për lexim; `replace_addr_li` / `replace_route_li` mban me tabelën e plotë të bërthamës; `record_addr` / `forget_addr` mirëmbajnë një prefiks sipas identitetit të adresës, `addr` merr formën e parë të asaj adrese, `contains_addr` vlerëson nëse forma e saktë ekziston; `record_route` / `forget_route` mirëmbajnë një rutë sipas prefiksit destinacioni, `record_route_at` / `forget_route_at` për Linux sipas prefiksit destinacioni plus metric; `route_other_metric` gjen rreshtet e vjetra me të njëjtin destinacion por metric tjetër; `clear_pref_src` pastron burimin e parë të routes së fikur pas çfsirjes së adresës. Thirrjet e sistemit dhe trajtimi i errno nuk janë brenda këtij lloji.

### `CtlCmd`

Enum e komandave të kontrollit: `SetMtu`, `AddAddr`, `DelAddr`, `SyncAddrList`, `AddRoute`, `DelRoute`, `SyncRouteList`.

### `TunPkt`

Ndërfaqe editimi në vend të kryes dhe fundit të një paketeje. Çdo operacion ose ka sukses ose lë paketën të pandryshuar: kur rezervimi nuk mjafton, kthen `false` ose `None`, nuk e prerë ngarkesën.

### `TunBatch`

Kontenier i renditur i batch-it: `push`, `pop`, `slice`, `slice_mut`, `drop_front`, `clear`, `alloc_one`. `drop_front` përdoret për të hequr paketat paraardhëse të pranuar nga pajisja.

### `TunCfg`

Konfigurim i pajisjes. `validate` para hapjes konteston MTU minimal, numër fletorash jo-zero dhe ligjurinë e emrit të ndërfaqes; platforma mund ende të refuzojë vlerat që ky lloji i pranon, raportohen nga backend-i konkret.

### `Ipv6Cidr`

Adresë plus gjatësi prefiksi. Mbështet `FromStr`: adresa e pastër analizohet si `/128`, `addr/prefix` analizohet te prefiksi përkatës; prefiks mbi 128 kthen `InvalidCidr`. `is_claimable` gjykose nëse adresa mund të deklarohet.

### `Ipv6Route`

Prefiks destinacioni, burim i parë dhe metric. `masked` maskon destinacionin te adresa e rrjetit dhe e thjeshton burimin e parë të papecaktuar në `None`.

### `NetId`

Identifikues i rrjetit virtual, hyn te `PktMeta` me paketën, që ndarësi të dallonte rrjetet pa ripunuar ngarkesën.

### `TunError`

Gabim i përbashkët i kontratës. Backend-i e hapton dështimet e OS te variantet semantike si `PermissionDenied`, `AlreadyExists`, `NotFound`, `NotSupported`, `Closed`; gabimet e paklasifikuara ruhen si `Io`.
