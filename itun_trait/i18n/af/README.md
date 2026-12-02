# itun_trait

Die data-vlak en beheervlak kontraklaag vir 'n suiwer IPv6-virtuele netwerkkarte.

Platformagterkante, pakketverwerkingseenjins en boonste- virtuele netwerke hang slegs af van die tipes en treë wat hier gedefinieer word; elke laag hoef dus slegs een keer geïmplementeer te word, sonder om te weet of die onderliggende laag Linux TUN, macOS `utun`, Wintun of 'n geheuegesimuleerde toestel is.

Hierdie crate hou nie toestelle, buffers of runtimevas aan nie en skryf ook nie voor hoe 'n virtuele netwerk met pegenadresse omgaan nie.

Alle asinkrone metodes gee naakte `impl Future` terug met eksplisiete `use<..>` vanglysse; daar is geen `dyn`, ingepakte futures of `Send`-beperkings nie: die runtime besit kerne eksklusief per draad, en 'n future kan 'n `!Send`-lening as 'n geheel hou.

## Kernelspanne

### Null-kopie-pak en lote

`TunPkt` hou 'n skryfbaar gebied voor en na die belasting vas: kopselkoppe, AEAD-nonce en outentikasietikies word in plaas gelees en geskryf, en belastingbyte word nie geskuif nie.

`TunBatch` dra pakkette in aankomstvolgorde en hergebruik die onderliggende vektor; die stuurpad roep direk `alloc_one` aan om uit die poel waartoe die batch behoort te toeken, sonder om die poel self aan te raak.

### Asinkrone koeë

`TunQueue` bied batch-stuur en -ontvang aan. Ontvang word by die batch wat die roeper oorhandig bygevoeg, en die aantal nuwe pakkette in hierdie rondte word teruggegee; `Ok(0)` beteken daar is tans geen pakkette nie. Om 'n ontvang-future te kanselleer moet die batch onaangetas bly, want die runtime sal dit teen die stopteken ras.

Stuur gee die aantal voorste items terug wat die toestel werklik verbruik het; oorblywende items word vir die volgende ronde gehou. Agterkante kan pakkette in dieselfde stroom saamsmel, dus kan die aantal kleiner wees as die aantal pakkette wat oorhandig is. 'n Mislukte stuur kan reeds gedeeltelik verbruik gewees het; die roeper kan slegs die hele batch wegsak en mag nie herprobeer nie, om dubbele oplyn te voorkom.

### Beheervlak

`TunCtl` is 'n sinkrone handvatsel op die toestelkernel, `CtlSink` is 'n asinkrone inleggingsgat wat enige kernel kan hou, en `CtlCmd` is die gemeenskaplike stelsel van beide: adres byvoeg/verwyder, roete byvoeg/verwyder, volle tabelsinkronisasie en MTU-aanpassing.

- 'n Adres hou slegs een voorvoegsel; verwydering tree in krag volgens adresidentiteit, en as die item reeds nie bestaan nie, word dit as sukses beskou.
- 'n Geborgte bestemmingsvoorvoegsel hou slegs een roete; verwydering tree in krag volgens identiteit, en indien dit reeds nie bestaan nie, word dit ook as sukses beskou.
- Rye wat die stelsel self geskep het, word nie weggeneem deur skietfoto-afgeleide verwyderings nie; gewone byvoeg en verwyder skryf ook nie stelselrye oor nie.
- `sync_addr_li` en `sync_route_li` is volle toestelle-afstemming: vergelyk volgens adres of bestemmingsvoorvoegsel en stuur slegs verskille af. Wanneer dieselfde adres herhaal voorkom, wen die laaste skryf; om die voorvoegsel te verander beteken een verwydering plus een byvoeging.
- Die roete-vergelyking aan beide kante gaan deur `norm_route`. Die verstekimplementasie maskeer die bestemmingsvoorvoegsel na die netwerkadres en vou 'n ongedefinieerde voorgestelde bron in `None` op; Linux vou boonop metric `0` in die kernelverstekprioriteit `1024` op, dus beteken `metric: 0` op Linux verstekprioriteit, nie 'n wildekaart nie. Die implementasie moet idempotent wees en moet verseker dat `add_route`, `del_route` en `route_li` dieselfde vorm gebruik.

### Beheervlak-skietsprente

`CtlCache` stoor die geïnstalleerde adresse en roetes van 'n toestel, sodat `TunCtl::addr_li` en `TunCtl::route_li` nie elke keer die kernel hoef te lees nie.

Dit onderhou slegs die skietfoto en identiteitsreëls; stelselaanroepies, errno-idempotensie en die genormaliseerde vorms per platform bly in die agterkant:

- 'n Adres hou slegs een voorvoegsel; verwydering tree in krag volgens adresidentiteit en skoon al die voorvoegselvorms vir daardie adres.
- By verstek hou een bestemmingsvoorvoegsel slegs een roete; Linux se geborgte roetes word onderskei deur bestemmingsvoorvoegsel plus metric, terwyl macOS, Windows en gesimuleerde toestelle deduplikasie per bestemmingsvoorvoegsel doen.
- By oorskrif met die kernel se volle tabel word slegs presiese duplikate weggemaak, dus bly roetes in die kernel met dieselfde bestemming maar verskeie metrics sigbaar totdat die agterkant die ou ryte verwyder.
- Na adresverwydering word slegs die voorgestelde bron van daaraan gehegte roetes verwyder; die ry self bly behou.

### Virtuele netwerk lewensiklus

`Vnet` skryf vier fases voor: koppel, pakkette ontvang, stuur-rondvrae en ontkoppel. Beheerhandvatsels word per aanroep oorgedra in plaas van in die netwerk opgestoor, dus kan die netwerk nie 'n handvatsel hou wat langer lewe as die toestel nie.

Die kopreserwe, stuitreserwe en MTU wat `VnetSpec` verklaar, mag slegs gelyk of kleiner wees as die `TunCfg`-konfigurasiewaardes. Die meetkunde van die ontvangbuffer word deur die toestel bepaal; `run_pinned` sal breër verklaarings weier voor die toestel oopgemaak word, en `serve_local` het geen `TunCfg` waarmee vergelyk kan word nie — die roeper is daai vir dit.

### Pakbeskrywings en adres tipes

`PktMeta` is vas en nie meer as 16 byte nie, dra stroom-hash, `NetId`, GSO-segmentgrootte, sommingposisie en -toestand. GSO-pakkette het drie toestande: geen offload en somming volledig, geen offload maar somming nog aan te vul, en met segment-offload; met offload word die sommingpos uit die offload-tipe afgelei, `needs_csum` is nie meer oorig nie.

`Ipv6Cidr` bewaar die gasheerbytte soos by konstruksie, want adresverklarings moet ongewysig aan die kernel gestuur word; slegs `network` en `Ipv6Route::masked` behandel die gemaskeerde netwerk as identiteit. `is_claimable` toets slegs die adres en weerstaan lynplaaslike, multicast, lus en ongedefinieerde adresse; voorvoegsellengte word deur die roeper beoordeel, en agterkante gee vir hierdie verklaarings eenvormig `NotSupported` terug.

`Ipv6Route` se `pref_src` tree in krag op Linux en macOS; Windows se voorwaartse ry het nie hierdie veld nie en dit neem slegs deel aan kassedifferensies. `metric` tree in krag op Linux en Windows, maar macOS se roeteboodskappe het nie hierdie veld nie en dit neem op sy beurt slegs deel aan kassedifferensies.

`TunCfg` se verstekwaardes laat reeds toe om 'n enkelkoe-IPv6-kaart direk oop te maak: MTU 1500, kopreserwe 128 byte, stuitreserwe 32 byte, filtrering van lynplaaslike en multicast geraas, en `vnet_hdr` geaktiveer. Die naam is beperk tot letters, syfers, `_`, `-` en `.` binne 15 byte, en mag nie met 'n punt of spasie eindig nie.

## Minimum implementasie

Implementeer 'n netwerk wat slegs die ontvangsbatch leeg maak en by koppel 'n adres verklaar:

```rust
use itun_trait::{CtlSink, Result, TunBatch, Vnet};

struct Drop;

impl<B: TunBatch, C: CtlSink> Vnet<B, C> for Drop {
  async fn on_attach(&mut self, ctl: &C) -> Result<()> {
    // Skryf by koppel 'n virtuele IPv6-adres; mislukking beëindig hierdie loop.
    ctl.add_addr("2001:db8::1/64".parse()?).await
  }

  async fn on_tun_rx(&mut self, batch: &mut B, _ctl: &C) -> Result<()> {
    // Die batch word hergebruik; as die netwerk pakkette wil behou, moet dit self kopieë na buite maak.
    batch.clear();
    Ok(())
  }

  async fn poll_tun_tx(&mut self, _batch: &mut B, _ctl: &C) -> Result<usize> {
    // Geen pakkette om te stuur nie: gee 0 terug; die stuurpad wag vir die volgende toestelgebeurtenis om te rondvra.
    Ok(0)
  }
}
```

## Koppelvlakke

### `Vnet`

Die enigste ingangspunt vir die netwerklewensiklus. `on_attach` en `on_detach` slaag by verstek; `on_tun_rx` en `poll_tun_tx` moet geïmplementeer word. Die runtime doen parallel rondvrae vir ontvang en `poll_tun_tx`; wanneer ontvang eers voltooi, word die stuur-future weggegooi, dus kan die netwerk pakkette vooraf in die batch plaas, maar elke pak wat reeds in die batch is, moet afsonderlik gestuur kan word.

### `VnetSpec`

Verklaring van die kopreserwe, stuitreserwe en maksimum pakketafmeting wat die netwerk benodig. Verstekwaardes is dieselfde as `TunCfg`.

### `TunQueue`

Toestelkoeë. `recv_batch` mag slegs gedurende die wagfase van pakkette gekanselleer word; `send_batch` waarborg nie kansellasiebeveiligheid nie en word slegs weggegooi wanneer die toestel gedemontseer word.

### `TunCtl`

Sinkrone beheerhandvatsel. `apply_cmd` stuur `CtlCmd` na spesifieke metodes; `sync_addr_li` en `sync_route_li` bied minimum-differensie-afstemming aan; `norm_route` definieer die vorm waarin die toestel roetes stoor.

### `CtlSink`

Asinkrone beheerinleggingsgat. `submit` leg een stelling in en voltooi nadat die toestel dit toegepas het; die oorblywende metodes is vinnige omslagies om dieselfde-benaming-`TunCtl`-operasies. Volledige tabelsinkronisasie is ook afstemming van die hele toestel; wanneer meer as een netwerk 'n toestel deel, moet byvoeg en verwyder een vir een gedoen word.

### `CtlCache`

Geelde agterkant-kassies vir adresse en roetes. `addr_li` / `route_li` gee gesorteerde, geduplikeerde slegs-lees-lyste terug; `replace_addr_li` / `replace_route_li` oorskryf met die kernel se volle tabel; `record_addr` / `forget_addr` onderhou een voorvoegsel per adresidentiteit, `addr` pak die eerste vorm van daardie adres, `contains_addr` bepaal of 'n presiese vorm bestaan; `record_route` / `forget_route` onderhou een roete per bestemmingsvoorvoegsel, `record_route_at` / `forget_route_at` vir Linux per bestemmingsvoorvoegsel plus metric; `route_other_metric` soek na ou ryte met dieselfde bestemming maar 'n ander metric; `clear_pref_src` verwyder die voorgestelde bron van gehegde roetes na adresverwydering. Stelselaanroepies en errno-hanteering val buite hierdie tipe.

### `CtlCmd`

Beheerstellingsopsomming: `SetMtu`, `AddAddr`, `DelAddr`, `SyncAddrList`, `AddRoute`, `DelRoute`, `SyncRouteList`.

### `TunPkt`

In-plaas-opskryfkoppelvlak vir kop en stuit van 'n enkelpak. Elke operasie slaag of laat die pak ongewysig: by onvoldoende reserwe word `false` of `None` teruggegee, en die belasting word nie afgekap nie.

### `TunBatch`

Georde batch-houers: `push`, `pop`, `slice`, `slice_mut`, `drop_front`, `clear`, `alloc_one`. `drop_front` word gebruik om die voorste pakkette wat die toestel reeds ontvang het te verwyder.

### `TunCfg`

Toestelkonfigurasie. `validate` toets die minimum MTU, nie-nul-koeaantal en koppelvlaknaamgeldigheid voor dit oopgemaak word; platforms kan steeds waardes weier wat hierdie tipe aanvaar, en die spesifieke agterkant rapporteer dit.

### `Ipv6Cidr`

Adres met voorvoegsellengte. Ondersteun `FromStr`: 'n kaal adres word as `/128` ontleed, `addr/prefix` word na die ooreenstemmende voorvoegsel ontleed; voorvoegsellengte oor 128 gee `InvalidCidr` terug. `is_claimable` bepaal of 'n adres verklaar kan word.

### `Ipv6Route`

Bestemmingsvoorvoegsel, voorgestelde bron en metric. `masked` maskeer die bestemming na die netwerkadres en vou 'n ongedefinieerde voorgestelde bron in `None` op.

### `NetId`

Virtuele netwerk-identifikator wat met die pak na `PktMeta` in, sodat 'n stroomverdeelers sonder om die belasting te herontleed netwerke kan onderskei.

### `TunError`

Kontrak-geunifiseerde foute. Agterkante kaart bedruigingsstelselfoute na `PermissionDenied`, `AlreadyExists`, `NotFound`, `NotSupported`, `Closed` en ander semantiese variasies; foute wat nie gekategoriseer kan word nie, bly as `Io`.
