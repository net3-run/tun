# itun_trait

Tīra IPv6 virtuālās tīkla saskarnes datu plāna un vadības plāna līguma slānis.

Platformas aizmugurējās puses, paketu apstrādes dzinējs un augšlīmeņa virtuālie tīkli balstās tikai šeit definētajos tipos un interfejos, tāpēc katram līmenim ir jābūt implementētam tikai vienu reizi, un nav jāzina, vai pamatā ir Linux TUN, macOS `utun`, Wintun vai atmiņas simulācijas ierīce.

Šī crate netur ierīču, buferu vai izpildes vides, un nenosaka, kā virtuālie tīkli adresē pretinieku.

Visas asinhronās metodes atgriež tīru `impl Future` ar eksplītu `use<..>` iekļaušanas sarakstu, bez `dyn`, iepakotiem Future vai `Send` ierobežojumiem: izpildes vide katram šķēdam atdod ekskluzīvu kodolu, un Future var visu laiku turēt `!Send` aizņēmumus.

## Galvenās iespējas

### Nulles kopijas paketas un partijas

`TunPkt` pirms un pēc ielādes rezervē rakstāmu lauku: enkapsulācijas galvenes, AEAD nonce un autentifikācijas etiķetes tiek lasītas un rakstītas vietas, ielādes baīti netiek pārvietoti.

`TunBatch` nes paketas pēc saņemšanas secības un atkārtoti izmanto pamatā esošo vektoru; sūtīšanas ceļš tieši izsauc `alloc_one`, lai aliktu no partijas piederīgā krājuma, ne pieskaramies pašam krājumam.

### Asinhronas rindas

`TunQueue` piedāvā partiju apmaiņu. Saņemšana pievieno saucēja pārdotajai partijai un atgriež šoreiz pievienoto skaitu; `Ok(0)` nozīmē, ka pašlaik nav paketu. Atceļot saņemšanas Future, partijai ir jāpaliek nemainītai, jo izpildes vide to sacenš ar apturēšanas signālu.

Sūtīšana atgriež ierīces patiešām patērēto vadošo ierakstu skaitu, atlikušo ierakstu atstāj nākamajam ciklam. Aizmugure var apvienot vienas straumes paketas, tāpēc šis skaitlis var būt mazāks par pārdoto paketu skaitu. Neizdevīga sūtīšana var būt daļēji patērēta; saucējs var tikai metāt visu partiju, nevar atkārtot, lai izvairītos no dubultas piekļuves tīklā.

### Vadības plāns

`TunCtl` ir ierīces kodola sinhrona rokturis, `CtlSink` ir asinhrons nosūtīšanas ports, ko var turēt jebkurš kodols, `CtlCmd` ir abiem kopīgs komandu kopa: adreses pievienošana/izņemšana, maršruta pievienošana/izņemšana, visa tabulas sinhronizācija un MTU pielāgošana.

- Viena adrese saglabā tikai vienu prefiksu; dzēšana tiek izpildīta pēc adreses identitātes, ieraksta neesamība tiek uzskatīta par veiksmi.
- Viena pārvaldāmā galapunkta prefiks saglabā tikai vienu maršrutu; dzēšana tiek izpildīta pēc identitātes, neesamība tiek uzskatīta par veiksmi.
- Sistēmas paša izveidotās rindas neuztver kadrata atvasinātā dzēšana; parastā pievienošana/dzēšana neizmaina sistēmas rindas.
- `sync_addr_li` un `sync_route_li` ir visa tīkla saskaņošana: salīdzināšana pēc adreses vai galapunkta prefiksa, nosūtīšana tikai atšķirībām. Ja viena adrese parādās vairākkārt, pēdējais raksts uzvar; prefiksa maiņa ir viena dzēšana un viena pievienošana.
- Maršruta salīdzinājums abās pusēs iziet caur `norm_route`. Noklusējuma implementācija maskē galapunkta prefiksu uz tīkla adresi un pārvērš nenorādītu preferēto avotu uz `None`; Linux papildus pārvērš metrikas `0` uz kodola noklusēto prioritāti `1024`, tāpēc Linux `metric: 0` nozīmē noklusēto prioritāti, nevis vispārīgu. Implementācijai ir jābūt idempotentai, un `add_route`, `del_route`, `route_li` ir jālieto vienā formā.

### Vadības plāna kadri

`CtlCache` saglabā ierīcē uzstādītās adresas un maršrutus, lai `TunCtl::addr_li` un `TunCtl::route_li` nevar katru reizi lasīt no kodola.

Tas uztur tikai kadru un identitātes noteikumus; sistēmas izsaukumi, errno idempotency un platformu normalizācijas formas paliek aizmugurē:

- Viena adrese saglabā tikai vienu prefiksu; dzēšana tiek izpildīta pēc adreses identitātes, dzēst visas šīs adreses prefiksa formas.
- Noklusējumā viens galapunkta prefiks saglabā tikai vienu maršrutu; Linux pārvaldāmie maršruti atšķiras pēc galapunkta prefiksa un metrikas, macOS, Windows un simulācijas ierīces deduplikē pēc galapunkta prefiksa.
- Kodola visa tabulas pārklāšana izdala tikai pilnīgi dublētus ierakstus, tāpēc kodolā tā paša galapunkta ar vairākām metrikām maršruti joprojām ir redzami, līdz aizmugure dzēš vecās rindas.
- Pēc adreses dzēšanas tās saistītie maršruti tīri tikai preferēto avotu, pati rinda paliek.

### Virtuālā tīkla dzīves cikls

`Vnet` nosaka četras fāzes: piesaistīšana, pakets saņemšana, pakets sūtīšanas polling un atvienošana. Vadības rokturis tiek pārdots ar izsaukumu, ne saglabāts tīklā, tāpēc tīkls nevar turēt rokturi, kas ilgst ilgāk par ierīces mūžu.

`VnetSpec` deklarētie galvenes rezervē, sures rezervē un MTU var būt tikai mazāki vai vienādi ar `TunCfg` iestatījumiem. Saņemšanas bufera ģeometriju nosaka ierīce; `run_pinned` pirms ierīces atvēršanas noraida platākus deklarācijas, `serve_local` nav `TunCfg` ar kuru salīdzināt, tas ir saucēja atbildība.

### Paketu apraksts un adreses tipi

`PktMeta` fiksēti ne vairāk par 16 baītiem, nes straumes hēš, `NetId`, GSO segmenta izmēru, pārbaudes sumas pozīciju un stāvokli. GSO paketas ir trīs stāvokļos: bez offload un pilna pārbaudes sumas, bez offload bet pārbaudes sumai jābūt aizpildītai, ar segmentācijas offload; ar offload pārbaudes sumas slots tiek izvadīts no offload tipa, `needs_csum` vairs nav autoritatīvs.

`Ipv6Cidr` saglabā konstrukcijas laika hosta bitus, jo adreses deklarācija jānosūta kodolam kāda tāda; tikai `network` un `Ipv6Route::masked` lieto maskēto tīkla adresi kā identitāti. `is_claimable` pārbauda tikai adresi, noraida link-lokālās, daudzsaites, atlecas un nenorādītas adreses; prefiksa garumu nosaka saucējs, aizmugures šādām deklarācijām vienmēr atgriež `NotSupported`.

`Ipv6Route` `pref_src` ir spēkā Linux un macOS; Windows virzīšanas rindai nav šī lauka, tas piedalās tikai krājuma atšķirībās; `metric` ir spēkā Linux un Windows, macOS maršruta ziņojumam nav šī lauka, tas arī tikai piedalās krājuma atšķirībās.

`TunCfg` noklusējuma vērtības jau atļauj atvērt vienkāršu vienas rindas IPv6 saskarni: MTU 1500, galvenes rezervē 128 baīti, sures rezervē 32 baīti, filtrs link-lokālās un daudzsaites troksni, aktivizēts `vnet_hdr`. Vārda ierobežojums ir 15 baīti vai mazāk burti, cipari, `_`, `-`, `.`, un nedrīkst beigties ar punktu vai telpu.

## Minimālā implementācija

Implementē tīklu, kas tikai tīra saņemšanas partiju, un deklarē vienu adresi piesaistes laikā:

```rust
use itun_trait::{CtlSink, Result, TunBatch, Vnet};

struct Drop;

impl<B: TunBatch, C: CtlSink> Vnet<B, C> for Drop {
  async fn on_attach(&mut self, ctl: &C) -> Result<()> {
    // Piesaistes laikā rakstām virtuālo IPv6 adresi; kļūda beidz šo izpildi.
    ctl.add_addr("2001:db8::1/64".parse()?).await
  }

  async fn on_tun_rx(&mut self, batch: &mut B, _ctl: &C) -> Result<()> {
    // Partija tiek atkārtoti izmantota; tīklam ir jākopē paketas, ja tās ir jāglabā.
    batch.clear();
    Ok(())
  }

  async fn poll_tun_tx(&mut self, _batch: &mut B, _ctl: &C) -> Result<usize> {
    // Ja nav sūtāmās paketas, atgriež 0; sūtīšanas ceļš gaida nākamo ierīces notikumu polling.
    Ok(0)
  }
}
```

## Interfeiss

### `Vnet`

Tīkla dzīves cikla vienīgais ieeja. `on_attach` un `on_detach` noklusējumā ir veiksmīgas; `on_tun_rx` un `poll_tun_tx` ir jāimplementē. Izpildes vide veic koncurrentu saņemšanas un `poll_tun_tx` polling; ja saņemšana pabeidzas vispirms, sūtīšanas Future tiek izmests, tāpēc tīkls var agrāk novietot paketas partijā, bet katrai partijā novietotajai paketei ir jābūt spējīgai sūtīt atsevišķi.

### `VnetSpec`

Deklarē tīklam nepieciešamos galvenes rezervē, sures rezervē un maksimālo paketas garumu. Noklusējuma vērtības sakrīt ar `TunCfg`.

### `TunQueue`

Ierīces rinda. `recv_batch` drīkst tikt atcelta tikai paketu gaidīšanas fāzē; `send_batch` negarantē atcelšanas drošību, tiek izmests tikai ierīces sadalīšanas laikā.

### `TunCtl`

Sinhrona vadības rokturis. `apply_cmd` nosūta `CtlCmd` konkrētām metodēm; `sync_addr_li` un `sync_route_li` nodrošina minimālo atšķirību saskaņošanu; `norm_route` definē, kā ierīce saglabā maršrutus.

### `CtlSink`

Asinhrona vadības nosūtīšanas porta. `submit` nosūta vienu komandu un pabeidzas pēc ierīces piemērošanas; pārējās metodes ir īsceļi uz `TunCtl` vienauga darbībām. Visa tabulas sinhronizācija arī ir visa ierīces saskaņošana; vairāki tīkli, kas koplieto vienu ierīci, jāizmanto pievienošana/dzēšana vienu pa vienam.

### `CtlCache`

Aizmugurēm kopīgs adresu un maršrutu kadri. `addr_li` / `route_li` atgriež sakārtotos un deduplikētus tikai lasāmus sarakstus; `replace_addr_li` / `replace_route_li` pārklāj ar kodola visu tabulu; `record_addr` / `forget_addr` uztur vienu prefiksu pēc adreses identitātes, `addr` ņem šīs adreses pirmo formu, `contains_addr` pārbauda, vai tieša forma eksistē; `record_route` / `forget_route` uztur vienu maršrutu pēc galapunkta prefiksa, `record_route_at` / `forget_route_at` paredzēti Linux pēc galapunkta prefiksa un metrikas; `route_other_metric` meklē tā paša galapunkta citu metriku veco rindu; `clear_pref_src` pēc adreses dzēšanas iztīra saistīto maršruta preferēto avotu. Sistēmas izsaukumi un errno apstrāde nav šajā tipā.

### `CtlCmd`

Vadības komandu enum: `SetMtu`, `AddAddr`, `DelAddr`, `SyncAddrList`, `AddRoute`, `DelRoute`, `SyncRouteList`.

### `TunPkt`

Vienas paketas galvenes un sures vietas rediģēšanas interfeiss. Katra darbība vai ir veiksmīga, vai atstāj paketi nemainītu: ja rezerves nav pietiekamas, atgriež `false` vai `None`, nelauž ielādi.

### `TunBatch`

Kārtotais partijas konteinera: `push`, `pop`, `slice`, `slice_mut`, `drop_front`, `clear`, `alloc_one`. `drop_front` lieto, lai noņemtu ierīces saņemtos vadošos paketas.

### `TunCfg`

Ierīces konfigurācija. `validate` pirms atvēršanas pārbauda minimālo MTU, nenulles rindu skaitu un saskarnes vārda derīgumu; platforma var tomēr noraidīt šim tipam pieņemtās vērtības, to ziņo konkrētā aizmugure.

### `Ipv6Cidr`

Adrese ar prefiksa garumu. Atbalsta `FromStr`: kaila adrese tiek interpretēta kā `/128`, `addr/prefix` tiek interpretēts kā atbilstošs prefiks; prefiks, kas pārsniedz 128, atgriež `InvalidCidr`. `is_claimable` nosaka, vai adrese ir deklarējama.

### `Ipv6Route`

Galapunkta prefiks, preferētais avots un metrika. `masked` maskē galapunktu uz tīkla adresi un pārvērš nenorādītu preferēto avotu uz `None`.

### `NetId`

Virtuālā tīkla identifikators, kas kopā ar paketi nonāk `PktMeta`, ļauj izdalītājā atšķirt tīklus, ne atkārtoti analizējot ielādi.

### `TunError`

Līguma kopīgā kļūda. Aizmugure kartē OS kļūdas uz `PermissionDenied`, `AlreadyExists`, `NotFound`, `NotSupported`, `Closed` u.c. semantiskām variācijām; neklasificējamas kļūdas saglabā kā `Io`.
