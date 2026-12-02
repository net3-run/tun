# itun_trait

Tikrąjam IPv6 virtualiam tinklo adapteriui skirtas duomenų ir valdymo plokštelės sutarties sluoksnis.

Platformos galinės dalys, paketų apdorojimo varikliai ir viršutiniai virtualūs tinklai remiasi tik čia apibrėžtais tipais ir savybėmis, todėl kiekvienas sluoksnis įgyvendintas tik kartą – nesvarbu, ar žemiau veikia Linux TUN, macOS `utun`, Wintun ar atminties simuliacijos įrenginys.

Šis crate neturi įrenginių, buferių ar vykdyklos, taip pat neapibrėžia, kaip virtualūs tinklai nustato adresus kitai pusei.

Visi asinhroniniai metodai grąžina pliką `impl Future` su aiškiais `use<..>` sukėlimo sąrašais, be `dyn`, dėžutės future ar `Send` apribojimų: vykdykla kiekvienai gąželei priskiria vienetinį branduolį, future per visą segmentą gali turėti `!Send` paskolą.

## Pagrindinės galimybės

### Nulkopijavimo paketai ir partijos

`TunPkt` išlaiko rašomą erdvę prieš ir po naudingosiomis duomenimis: apvalkalo antraštes, AEAD nonce ir autentiškumo žymeklius rašoma ir skaitoma vietoje, naudingųjų duomenų baitai neperkeliama.

`TunBatch` neša paketus pagal atvykimo tvarką ir persinaudoja pagrindinį vektorius; siuntimo kelias tiesiogiai kreipiasi į `alloc_one`, skiriant iš partijai priklausančio baseino, nebečiupiant paties baseino.

### Asinhroninės eilės

`TunQueue` teikia grupinį siuntimą ir gavimą. Gavimas prideda prie kvietimo pusės perduotos partijos ir grąžina naujai gautų skaičių; `Ok(0)` reiškia, kad šiuo metu paketų nėra; atšaukus gavimo future, partija turi likti nepakitusi, nes vykdykla varžysis ją su sustabdymo signalu.

Siuntimas grąžina įrenginio iš tikro suvartotų pirminių įrašų skaičių; likę įrašai paliekami kitam ratui. Galinė dalis gali sujungti to paties srauto paketus, todėl šis skaičius gali būti mažesnis nei perduotų paketų skaičius. Nepavykus siuntimui gali būti jau iš dalies suvartota – kvietimo pusė gali tik numesti visą partiją, negali kartoti, kad išvengtų pakartoto paleidimo.

### Valdymo plokštelė

`TunCtl` yra sinchroninis laikiklis įrenginio branduolyje, `CtlSink` – asinhroninis pateikimo anga, kurią gali turėti bet kuris branduolys, o `CtlCmd` – abiem bendras komandų rinkinys: adreso ir maršrutų pridėjimas ar šalinimas, visos lentelės sinchronizavimas ir MTU reguliavimas.

- Vienam adresui išlieka tik vienas prefiksas; šalinimas veikia pagal adreso tapatybę – jei įrašas jau nebeegzistuoja, laikoma sėkme.
- Valdomam paskirties prefiksui išlieka tik vienas maršrutas; šalinimas veikia pagal tapatybę – nebeegzistuojantis įrašas taip pat laikomas sėkme.
- Sistemos savarankiškai sukurtos eilutės nepašalinamos snapšoto išvesto šalinimo; įprastas pridėjimas ir šalinimas taip pat nekeičia sistemos eilučių.
- `sync_addr_li` ir `sync_route_li` – visos mašinos sutikrinimas: palyginimas pagal adresą ar paskirties prefiksą, paskelbiami tik skirtumai. Kartojant tą patį adresą laimi paskutinis užrašymas; keičiant prefiksą – vienas šalinimas ir vienas pridėjimas.
- Abi maršruto palyginimo pusės eina per `norm_route`. Numatytasis įgyvendinimas uždengia paskirties prefiksą iki tinklo adreso ir neapibrėžtą pirminį šaltinį supažintina į `None`; Linux be to `metric` `0` supažintina į branduolio numatytąjį prioriteta `1024`, todėl Linux sistemoje `metric: 0` reiškia numatytąjį prioriteta, o ne laisvąjį simbolį. Įgyvendinimas turi būti idempotentiškas, ir `add_route`, `del_route`, `route_li` turi naudoti tą pačią formą.

### Valdymo plokštelės snapšotas

`CtlCache` saugo įrenginyje įdiegtus adresus ir maršrutus, todėl `TunCtl::addr_li` ir `TunCtl::route_li` neturi kiekvieną kartą skaityti iš branduolio.

Ji prižiūri tik snapšotą ir tapatybės taisykles; sistemos kvietimai, errno idempotentiškumas ir įvairių platformų normalizavimo formos lieka galinėje dalyje:

- Vienam adresui išlieka tik vienas prefiksas; šalinimas veikia pagal adreso tapatybę, išvalant visus šio adreso prefiksų formas.
- Numatytoji taisyklė – vienam paskirties prefiksui išlieka tik vienas maršrutas; valdomi Linux maršrutai skiriami pagal paskirties prefiksą ir metriką, macOS, Windows ir simuliacijos įrenginiai deduplikuoja pagal paskirties prefiksą.
- Uždengiant visą branduolio lentelę, pašalinami tik visiškai dubliuojami įrašai, todėl branduolyje tos pačios paskirties kelios metrikos maršrutai lieka matomi, kol galinė dalis ištrina senas eilutes.
- Pašalinus adresą, jį tvirtinančius maršrutus tik išvalo pirminį šaltinį, pati eilutė lieka.

### Virtualaus tinklo gyvavimo ciklas

`Vnet` apibrėžia keturis etapus: prijungimą, paketų gavimą, siuntimo polingavimą ir atjungimą. Valdymo laikiklis perduodamas kiekvieno kvietimo metu, o ne saugomas tinkle, todėl tinklas negali laikyti laikiklio, kurio gyvavimo truksta viršytų įrenginio.

`VnetSpec` deklaruojama antrašties ir uodegos rezervacija bei MTU gali būti tik mažesnė arba lygi `TunCfg` konfigūracijos reikšmėms. Gauto paketų buferio geometriją nustato įrenginys; `run_pinned` atmes platesnę deklaratiją dar neatsidarius įrenginio, o `serve_local` neturi `TunCfg`, su kuriuo palyginti – tai paties kviečiamojo atsakomybė.

### Paketų aprašymai ir adresų tipai

`PktMeta` fiksuotas iki 16 baitų, neša srauto hash, `NetId`, GSO segmentų dydį, kontrolinės sumos poziciją ir būseną. GSO paketai skirstomi į trečias būsenas: be ofload ir visa kontrolinė suma, be ofload bet kontrolinė suma laukia, su segmentacijos ofload; turint ofload, kontrolinės sumos vieta išvedama iš ofload tipo, `needs_csum` nebeatrodo autoriteto.

`Ipv6Cidr` išlaiko konstravimo metu nurodytus savininko bitus, nes adreso deklaracija turi būti perduota branduoliui nepakeista; tik `network` ir `Ipv6Route::masked` naudoja uždengtą tinklą kaip tapatybę. `is_claimable` tikrina tik adresą, atmesdamas tinklo lokalius, grupinio tiesintojo, grįžtamojo ir neapibrėžtus adresus; prefikso ilgį vertina kviečiantysis, galinė dalis šioms deklaracijoms vieningai grąžina `NotSupported`.

`Ipv6Route` `pref_src` laukas galioja Linux ir macOS; Windows perkelimo eilutėse šio lauko nėra – jis dalyvauja tik sandėlio palyginime. `metric` galioja Linux ir Windows; macOS maršrutavimo žinutėje šio lauko nėra, taip pat dalyvauja tik sandėlio palyginime.

`TunCfg` numatytosios reikšmės leidžia tiesiogiai atidaryti vienkelio IPv6 tinklo adapterį: MTU 1500, antrašties rezervacija 128 baitai, uodegos rezervacija 32 baitai, tinklo lokalių ir grupinio tiesintojo triukšmo filtras, įgalinta `vnet_hdr`. Pavadinimas apribotas iki 15 baitų raidėmis, skaitmenimis, `_`, `-`, `.`, ir negali baigsis tašku ar tarpu.

## Minimalus įgyvendinimas

Įgyvendinkite tinklą, kuris tik išvalia gavimo partiją, ir prijungiant paskelbkite vieną adresą:

```rust
use itun_trait::{CtlSink, Result, TunBatch, Vnet};

struct Drop;

impl<B: TunBatch, C: CtlSink> Vnet<B, C> for Drop {
  async fn on_attach(&mut self, ctl: &C) -> Result<()> {
    // Prijungiant užrašomas virtualusis IPv6 adresas; nepavykus – sustabdomas šis paleidimas.
    ctl.add_addr("2001:db8::1/64".parse()?).await
  }

  async fn on_tun_rx(&mut self, batch: &mut B, _ctl: &C) -> Result<()> {
    // Partija bus persinaudota; jei tinklas nori išsaugoti paketus, privalo pats juos nukopijuoti į išorę.
    batch.clear();
    Ok(())
  }

  async fn poll_tun_tx(&mut self, _batch: &mut B, _ctl: &C) -> Result<usize> {
    // Jei siuntemi paketų nėra, grąžomas 0; siuntimo kelias laukia kito įrenginio įvykio, tada tęsia polingavimą.
    Ok(0)
  }
}
```

## Sąsajos

### `Vnet`

Vienintelė tinklo gyvavimo ciklo anga. `on_attach` ir `on_detach` numatytoji – sėkmė; `on_tun_rx` ir `poll_tun_tx` privaloma įgyvendinti. Vykdykla vienu metu polinguoja gavimą ir `poll_tun_tx`; gavimui pasibaigus pirmiau, siuntimo future išmetama, todėl tinklas gali iš anksto dėti paketus į partiją, bet kiekvienas jau į partiją įdėtas paketas turi būti siunčiamas atskirai.

### `VnetSpec`

Deklaruojama tinklui reikalinga antrašties ir uodegos rezervacija bei maksimalus paketo ilgis. Numatytosios reikšmės atitinka `TunCfg`.

### `TunQueue`

Įrenginio eilė. `recv_batch` galima atšaukti tik laukimo etape; `send_batch` nesuteikia atšaukimo saugumo – tik numesta išdarant įrenginį.

### `TunCtl`

Sinchroninis valdymo laikiklis. `apply_cmd` perduoda `CtlCmd` konkrečiam metodui; `sync_addr_li` ir `sync_route_li` teikia minimalų sutikrinimą; `norm_route` apibrėžia, kokia forma įrenginys saugo maršrutus.

### `CtlSink`

Asinhroninis valdymo pateikimo anga. `submit` pateikia vieną komandą ir pasiekia pabaigą, kai įrenginys ją pritaiko; kiti metodai – greiti `TunCtl` to paties pavadinimo veiksmų apvalkalai. Visos lentelės sinchronizavimas – tai visos mašinos sutikrinimas; kai keli tinklai dalijasi vienu įrenginiu, reikia pridėti ir šalinti po vieną.

### `CtlCache`

Galinėje dalyje bendri adresų ir maršrutų snapšotai. `addr_li` / `route_li` grąžina surūšiuotus, deduplikuotus, skaitinčius sąrašus; `replace_addr_li` / `replace_route_li` uždengia visą branduolio lentelę; `record_addr` / `forget_addr` prižiūri vieną prefiksą pagal adreso tapatybę, `addr` paima šio adreso pirmąją formą, `contains_addr` tikrina, ar egzistuoja tiksliai ta forma; `record_route` / `forget_route` prižiūri vieną maršrutą pagal paskirties prefiksą, `record_route_at` / `forget_route_at` skirti Linux prižiūrėti pagal paskirties prefiksą ir metriką; `route_other_metric` ieško tos pačios paskirties, kitos metrikos senas eilutes; `clear_pref_src` po adreso šalinimo išvalo tvirtinamo maršruto pirminį šaltinį. Sistemos kvietimai ir errno apdorojimas šiame tipe neįtraukta.

### `CtlCmd`

Valdymo komandų sąrašas: `SetMtu`, `AddAddr`, `DelAddr`, `SyncAddrList`, `AddRoute`, `DelRoute`, `SyncRouteList`.

### `TunPkt`

Vieno paketo antrašties ir uodegos redagavimo vietoje sąsaja. Kiekvienas veiksmas – sėkmingas arba paketas lieka nepakitęs: trūkstant rezervacijos grąžomas `false` arba `None`, naudingieji duomenys nepjaustomi.

### `TunBatch`

Įvertinta partijos konteineris: `push`, `pop`, `slice`, `slice_mut`, `drop_front`, `clear`, `alloc_one`. `drop_front` naudojamas išimti įrenginio jau priimtus pirminius paketus.

### `TunCfg`

Įrenginio konfigūracija. `validate` prieš atvėrį tikrina minimalų MTU, ne nulinį eilučių skaičių ir sąsajos pavadinimo teisėtumą; platforma gali ir toliau atmesti šio tipo priimtas reikšmes – tai praneša konkreti galinė dalis.

### `Ipv6Cidr`

Adresas su prefikso ilgiu. Palaikomas `FromStr`: vienas adresas interpretuojamas kaip `/128`, `adresas/prefiksas` – atitinkamu prefiksu; prefiksu ilgesniam nei 128 grąžinamas `InvalidCidr`. `is_claimable` vertina, ar adresas gali būti deklaruojamasis.

### `Ipv6Route`

Paskirties prefiksas, pirminis šaltinis ir metrika. `masked` uždengia paskirtį iki tinklo adreso ir neapibrėžtą pirminį šaltinį supažintina į `None`.

### `NetId`

Virtualaus tinklo identifikatorius, einantis kartu su paketu į `PktMeta`, leidžiantis skirstytuvui atskirti tinklus neperskaitant naudingųjų duomenų.

### `TunError`

Sutarties bendra klaida. Galinė dalis operacinės sistemos nesėkmes atvaizduoja į `PermissionDenied`, `AlreadyExists`, `NotFound`, `NotSupported`, `Closed` ir kitas sémantines variates; negalima klasifikuoti klaida paliekama kaip `Io`.
