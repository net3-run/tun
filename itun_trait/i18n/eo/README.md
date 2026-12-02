# itun_trait

La kontrakta nivelo por la dato- kaj kontrol-planoj de pura IPv6-virtuala retajlo.

Dorsekcoj de la platformo, pak-prilabora inĝenieroj kaj superaj virtualaj retoj ĉiuj dependas nur de la ĉi tie difinitaj tipoj kaj trajtoj, do ĉiu nivelo bezonas nur unufoje implementiĝi, sen bezono scii, ĉu la suba tavolo estas Linux TUN, macOS `utun`, Wintun aŭ enmemula simulila aparato.

Ĉi tiu krato ne tenas aparatojn, buferojn aŭ ruldurilojn, nek preskribas, kiel virtualaj retoj celas kontraŭpartojn.

Ĉiuj asinkronaj metodoj revenigas nuan `impl Future`-on kun eksplicita `use<..>`-kapta listo, sen `dyn`, enkastigita futuro aŭ `Send`-limigo: la ruldurilo ekskluzive posedas kernojn laŭ fadeno, kaj futuro povas dum sia tuta vivodaŭro teni `!Send`-pruntajn.

## Ĉefaj kapabloj

### Nokopietaj pakoj kaj bataĵoj

`TunPkt` rezervas skribeblan regionon antaŭ kaj post la ŝarĝo: enkapsulaj kapoj, AEAD neono kaj aŭtentika etikedo estas ĉiuj legitaj kaj skribitaj inloke, ŝarĝaj bajtoj ne estas translokigitaj.

`TunBatch` portas pakojn laŭ alveno-ordo kaj reuzas la suban vektoron; la sendvojo ree vokas `alloc_one` por aligi el la pulejo al kiu la bataĵo apartenas, ne tuŝante la pulejon mem.

### Asinkrona vico

`TunQueue` ofertas bataĵan sendadon kaj ricevadon. Rivevo aldonas al la bataĵo transdonita de la vokanto kaj revenigas la kvanton de novaj eroj ĉi-foje; `Ok(0)` indikas, ke momente ne ekzistas pakoj; anularo de la riceva futuro devas lasi la bataĵon neŝanĝitan, ĉar la ruldurilo konkurencos ĝin kun la haltiga signalo.

Sendado revenigas la kvanton de antaŭaj eroj kiujn la aparato vere konsumis; restantaj eroj restas por la sekvanta rondo. Dorsekcoj povas kombini samfluajn pakojn, do tiu kvanto povas esti malgranda ol la nombro de transmisitaj pakoj. Malsukcesa sendado eble jam partiale konsumis erojn; la vokanto povas nur foriĝigi la tutan bataĵon, ne ripeti, por eviti duoblan sendon.

### Kontrol-plano

`TunCtl` estas sincrona pozo sur la aparaturbo, `CtlSink` estas asinkrona submetiĝa pordo kiu ajna kerno povas teni, `CtlCmd` estas la komuna ordaro por ambaŭ: aldoni aŭ forigi adresojn, aldoni aŭ forigi vojojn, tuta tabula sinkronigo kaj MTU-agordo.

- Unu adreso tenas nur unu antaŭsufikson; forigo efikas laŭ adresa identeco; se la ero jam ne ekzistas, ĝi konsideriĝas sukcesa.
- Unu administrata celantaŭsufikso tenas nur unu vojon; forigo efikas laŭ identeco; se ĝi jam ne ekzistas, ĝi sammaniere konsideriĝas sukcesa.
- Liniojn kiujn la sistemo mem kreis, snapshot-derivita forigo ne forigas; ordinaraj aldonoj kaj forigoj ne ankaŭ reeskrivas sisteman linion.
- `sync_addr_li` kaj `sync_route_li` estas tuta-aparata sinkronigo: kompare laŭ adreso aŭ celantaŭsufikso, nur transdoni diferencojn. Se la sama adreso aperas plurfoje, la lasta formo venkas; ŝanĝi antaŭsufikson estas unu forigo plus unu aldono.
- Voja komparo ambaŭflanke trapasas `norm_route`. La defaŭta implemento maskas la celantaŭsufikson al la retadreso kaj faldas nespecifitan preferan fonton al `None`; Linux aldoniĝe faldas metron `0` al la kerna defaŭta prioritato `1024`, do `metric: 0` sur Linux signifas defaŭtan prioritaton, ne ĝenerilan. La implemento devas esti idempotenta, kaj `add_route`, `del_route`, `route_li` devas uzi la saman formon.

### Kontrol-plana snapshot

`CtlCache` konservas la instalitajn adresojn kaj vojojn de unu aparato, tiel ke `TunCtl::addr_li` kaj `TunCtl::route_li` ne bezonas legi la keron ĉi-foje.

Ĝi nur prizorgas la snapshoton kaj identec-regulojn; sistemo-vokojn, errno-idempotencan kaj normalizitan formon de ĉiu platformo oni lasas al la dorsekcoj:

- Unu adreso tenas nur unu antaŭsufikson; forigo efikas laŭ adresa identeco, forigante ĉiujn antaŭsufiksaĵojn de tiu adreso.
- Defaŭle unu celantaŭsufikso tenas nur unu vojon; Linux-adminstrataj vojlinioj distinktiĝas laŭ celantaŭsufikso plu metro, macOS, Windows kaj simulaĵoj forigas duplicojn laŭ celantaŭsufikso.
- Kiam oni kovras per la kera tuta tabelo, nur plene duplicitaj eroj foriĝas, do samcelaj vojlinioj kun pluraj metroj en la kero restas videblaj, ĝis la dorsekco forigas la malnovajn liniojn.
- Post forigo de adreso, al ĝi fiksita vojlinio nur malplenigas la preferan fonton; la linio mem restas.

### Vivoĉiklo de virtuala reto

`Vnet` difinas kvar fazojn: mondon, pak-ricevon, pak-sendan poladon kaj demondan. La kontrolpozo estas transdonita laŭ voko, ne konservata en la reto, do la reto ne povas teni pozon pli longdaŭran ol la vivo daŭro de la aparato.

La kapo-reservo, vosto-reservo kaj MTU deklaratata de `VnetSpec` povas nur esti malgranda ol aŭ egala al la agorditaj valoroj de `TunCfg`. La geometrio de la ripo-bufro estas determinata de la aparato; `run_pinned` rifuzos pli larĝajn deklarojn antaŭ ol malfermi la aparaton, `serve_local` ne havas `TunCfg` por komparo, do la vokanto respondecas.

### Paka priskribo kaj adresaj tipoj

`PktMeta` fiksatas je ne pli ol 16 bajtoj, portas flu-hashon, `NetId`, GSO-segmentan grandon, kontrolsum-pozicion kaj staton. GSO-pakoj havas tri statojn: sen eltiro kaj kontrolsumo kompleta, sen eltiro sed kontrolsumo daŭre plenebligenda, kun segmenta eltiro; kun eltiro la kontrolsuma foso deriviĝas de la eltira tipo, `needs_csum` ne plu estas aŭtoritata.

`Ipv6Cidr` konservas la gastajn bitojn de la konstruo, ĉar la adresa deklaro devas iri al la kero senŝanĝe; nur `network` kaj `Ipv6Route::masked` traktas la maskitan retadon kiel identecon. `is_claimable` kontrolas nur la adreson, rifuzante lig-lokalajn, grupsendajn, cirklesendajn kaj nespecifitajn adresojn; antaŭsufiksa longon decidu la vokanto, dorsekcoj unue revenigas `NotSupported` por tiuj deklaroj.

`pref_src` de `Ipv6Route` efikas sur Linux kaj macOS; antaŭtransdajn liniojn de Windows ne havas tiun kampon, ĝi nur partoprenas en kaŝmem-diferencoj; `metric` efikas sur Linux kaj Windows, macOS voj-mesaĝoj ne havas tiun kampon, sammaniere nur partoprenante en kaŝmem-diferencoj.

La defaŭtaj valoroj de `TunCfg` jam permesas rekte malfermi unuvician IPv6 retajlon: MTU 1500, kapo-reservo 128 bajtoj, vosto-reservo 32 bajtoj, filtri lig-lokalajn kaj grupsendajn ĝenojn, enŝalti `vnet_hdr`. Nomo estas limigita al literoj, cifroj, `_`, `-`, `.` ene de 15 bajtoj, kaj ne povas finiĝi per punkto aŭ spaco.

## Minimuma implemento

Implementu retaron kiu nur malplenigas la ripo-bataĵon, kaj deklaras adreson dum mondi:

```rust
use itun_trait::{CtlSink, Result, TunBatch, Vnet};

struct Drop;

impl<B: TunBatch, C: CtlSink> Vnet<B, C> for Drop {
  async fn on_attach(&mut self, ctl: &C) -> Result<()> {
    // Skribu virtualan IPv6-adreson dum mondo; fialo ĉesigos ĉi tiun ekzekuton.
    ctl.add_addr("2001:db8::1/64".parse()?).await
  }

  async fn on_tun_rx(&mut self, batch: &mut B, _ctl: &C) -> Result<()> {
    // La bataĵo estos reuzita; se la reto volas konservi pakojn, ĝi devas mem ilin kopii eksteren.
    batch.clear();
    Ok(())
  }

  async fn poll_tun_tx(&mut self, _batch: &mut B, _ctl: &C) -> Result<usize> {
    // Revenigu 0 kiam ne estas sendendaj pakoj; la sendvojo atendu la sekvantan apar-eventon por denove poladon.
    Ok(0)
  }
}
```

## Interfaco

### `Vnet`

La nura enirejo por la vivoĉiklo de la reto. `on_attach` kaj `on_detach` sukcesas defaŭlte; `on_tun_rx` kaj `poll_tun_tx` devas esti implementitaj. La ruldurilo konkurrence poladas ripo kaj `poll_tun_tx`; kiam ripo unue finas, la senda futuro estas forĵetita, do la reto povas anticipe meti pakojn en la bataĵon, sed ĉiu pako jam en la bataĵo devas esti sendebla sole.

### `VnetSpec`

Deklaru la necesan kapo-reservon, vosto-reservon kaj maksimuman pakan longon por la reto. Defaŭtaj valoroj kongruas kun `TunCfg`.

### `TunQueue`

Apar-vico. `recv_batch` nur permesas anularon dum la pako-attente fazo; `send_batch` ne garantias anul-sekuraron, nur forĵetas ĉe la malkonstruo de la aparato.

### `TunCtl`

Sincrona kontrolpozo. `apply_cmd` dividadas `CtlCmd` al specifaj metodoj; `sync_addr_li` kaj `sync_route_li` ofertas minimuman diferencon-sinkronigon; `norm_route` difinas la formon en kiu la aparato konservas vojojn.

### `CtlSink`

Asinkrona kontrola submetiĝa pordo. `submit` submetas unu ordon kaj kompletas post kiam la aparato ĝin aplikas; aliaj metodoj estas mallongaj enrubigaj ĉirkaŭ samnomaj operacioj de `TunCtl`. Tuta tabula sinkronigo ankaŭ sinkronigas la tutan aparaton; kiam pluraj retoj kompartas unu aparaton, oni devas aldoni kaj forigi erojn unu post la alia.

### `CtlCache`

Komuna adresa kaj voj-snapshoto por dorsekcoj. `addr_li` / `route_li` revenigas viciĝitajn kaj deduplikitajn nurlegeblajn listojn; `replace_addr_li` / `replace_route_li` kovras per la kera tuta tabelo; `record_addr` / `forget_addr` prizorgas unu antaŭsufikson laŭ adresa identeco, `addr` prenas la unuan formon de tiu adreso, `contains_addr` kontrolas ĉu la ekzakta formo ekzistas; `record_route` / `forget_route` prizorgas unu vojon laŭ celantaŭsufikso, `record_route_at` / `forget_route_at` por Linux laŭ celantaŭsufikso plu metro; `route_other_metric` serĉas malnovajn liniojn kun sama celo sed alia metro; `clear_pref_src` malplenigas la preferan fonton de fiksitaj vojlinioj post adresa forigo. Sistemo-vokoj kaj errno-traitado ne estas ene de ĉi tiu tipo.

### `CtlCmd`

Kontrol-orda enumero: `SetMtu`, `AddAddr`, `DelAddr`, `SyncAddrList`, `AddRoute`, `DelRoute`, `SyncRouteList`.

### `TunPkt`

Inloka kap-vosta redakta interfaco por unuopa pako. Ĉiu operacio aŭ sukcesas aŭ lasas la pakon neŝanĝitan: kiam la rezervado ne sufiĉas, revenigi `false` aŭ `None`, ne tranĉante la ŝarĝon.

### `TunBatch`

Orda bataĵ-kontenero: `push`, `pop`, `slice`, `slice_mut`, `drop_front`, `clear`, `alloc_one`. `drop_front` por forigi antaŭajn pakojn jam ricevitajn de la aparato.

### `TunCfg`

Apar-agordo. `validate` kontrolas minimuman MTU-on, nenulan nombron de vicoj kaj legalon de interfaca nomo antaŭ malfermo; la platformo eble ankoraŭ rifuzos valorojn kiujn ĉi tiu tipo akceptas, raportitajn de la specifa dorsekco.

### `Ipv6Cidr`

Adreso plu antaŭsufiksa longo. Subtenas `FromStr`: nuda adreso analizatas kiel `/128`, `addr/prefix` analizatas kiel la koresponda antaŭsufikso; antaŭsufikso superanta 128 revenigas `InvalidCidr`. `is_claimable` determinas ĉu adreso estas reklamebla.

### `Ipv6Route`

Celantaŭsufikso, prefera fonto kaj metro. `masked` maskas la celon al la retadreso kaj faldas nespecifitan preferan fonton al `None`.

### `NetId`

Virtuala ret-identigilo, eniras `PktMeta` kun la pako, per kiu la dividilo povas distingi retojn sen reanalizado de la ŝarĝo.

### `TunError`

Kontrakt-unuigita eraro. Dorsekcoj mapas OS-malsukcesojn al semantiaj variaĵoj kiel `PermissionDenied`, `AlreadyExists`, `NotFound`, `NotSupported`, `Closed`; neklasifikigeblaj eraroj restas kiel `Io`.
