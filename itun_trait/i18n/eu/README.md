# itun_trait

Soilik IPv6 den NIC birtual baten datu-plano eta kontrol-planoen kontratu-geruza.

Plataforma-backendak, pakete-prozesamendu-motorrak eta goiko mailako sare birtual guztiak soilik hona dauden tipuekin ezaugarrietan oinarritzen dira, beraz maila bakoitza behin baino ez da exekutu behar, eta ez du jakiteko aurrekoa Linux TUNa, macOS `utun`, Wintun ala memoriako gailu birtual bat ote den.

Crate honek ez du gailurik, bufoirik edo exekutze-une bat ere, eta ez du zehazten sare birtualak nola helarazten duen bere kontratua.

Metodo asinkrono guztiak `impl Future` gogor itzultzen dute, `use<..>` harrera zerrenda esplizituarekin, `dyn`-rik, kutxatutako future-rik edo `Send` murrizketarik gabe: exekuzio-denborak maki bakoitza haridura bakoitzari bakartzen dio, eta future-ak bere bizitza osorako `!Send` maileketa har ditzake.

## Gaitasun zentralak

### Kopiatu gabeko paketeak eta taldeak

`TunPkt`-k kargaren aurreko eta ondorengo idazteko espazio bat mantentzen du: kapsulaketa-buruak, AEAD ez-errepikakorra eta autenticazio-etiketak jatorriz irakurtzen eta idazten dira, kargaren byteak ez dira mugitzen.

`TunBatch`-k paketeak iristeko ordenan eramaten ditu, eta beherako bektorea bererabiltzen du; bidalketako bideak `alloc_one` zuzenean deitzen du taldea den pool-tik esleitzeko, pool bera ukitu gabe.

### Koile asinkronoak

`TunQueue`-k talde-bidalketa eta -jatorria eskaintzen ditu. Jatorrak deilek igorrutako taldera gehitzen du eta aldian gehitu den kopurua itzultzen du; `Ok(0)` esan nahi du ez dagoela paketerik orain; jatorrako future-ak taldea berdina mantendu behar du, exekuzio-denborak itzaltze-seinalearekin lasterketa egiten duelako.

Bidak gailuk benetan kontsumitu zituen hasierako sarrera-kopurua itzultzen du; geroko sarrerak hurrengo birarako geratzen dira. Backendek fluxo beraiko paketeak elkarrekin konbinatu ditzake, beraz kopuruak txikiagoa izan dezake igorritako pakete-kopurutik. Akats batek parte hartze partziala utzi dezake; deilek talde osoa baztertu behar du, ezin du berripurik egin, bikoizketak saihesteko.

### Kontrol-planoa

`TunCtl` gailu-nukleoko atska sin kronikoa da, `CtlSink` edozein nuklek har dezakeen atska asinkronoa da, eta `CtlCmd` bietan partekatutako komandu-multzoa da: helbideak gehitzea/ezabatzea, bideak gehitzea/ezabatzea, taula osoa sinkronizatzea eta MTUa doitzea.

- Helbide batek aurrekari bakarra mantentzen du; ezabatzeak helbidearen identitatean oinarrituta egiten da, sarrera dagoeneko ez badago arrakasta bezala hartzen da.
- Kudeatutako helburu-aurrekari batek bide bakar bat mantentzen du; ezabatzeak identitatean oinarrituta egiten da, ez badago arrakasta bezala hartzen da.
- Sistemak berez sortutako lerroak kopiatu-jezabatzeek ez dute kenduko; gehitzea/ezabatzea arruntek ere ez dute sistemaren lerroak idazten.
- `sync_addr_li` eta `sync_route_li` makina osoko egiaztapena dira: helbide edo helburu-aurrekariaren arabera alderatzen da, eta diferentziak bakarrik bidaltzen dira. Helbide bera birabi agertzen denean, idazkera azkenek irabazten du; aurrekaria aldatzea ezabatze bat gehitze batekin berdina da.
- Bideen alderaketa bi aldeetan `norm_route` bidez pasatzen da. Lehenetsitako exekuzioak helburu-aurrekaria sare-helbidera maskaratzen du, eta ez zehaztutako goiko mailako iturria `None` bihurtzen du; Linux-ek, gainera, metric `0` kernelaren lehenetsitako lehentasun `1024` bihurtzen du, beraz Linux-en `metric: 0` lehenetsitako lehentasuna da, jokoa ez. Exekuzioa beren-beretuna izan behar da, eta `add_route`, `del_route` eta `route_li` forma bera erabiltzea bermatu behar du.

### Kontrol-planoaren kopia-babesa

`CtlCache`-k gailu batean instalatutako helbideak eta bideak gordetzen ditu, `TunCtl::addr_li` eta `TunCtl::route_li`-k ez dutenkernela irakurri behar ez duten bitartean.

Kopia-babesa eta identitate-arauak bakarrik mantentzen ditu; deitu-sistemak, errno-aren beren-beretua eta plataforma bakoitzeko normalizazio-formak backendera utzita daude:

- Helbide batek aurrekari bakarra mantentzen du; ezabatzeak helbidearen identitatean oinarrituta egiten da, helbide horren aurrekari-formak guztiak ezabatuz.
- Lehenetsita, helburu-aurrekari batek bide bakar bat mantentzen du; Linux-eko bide kudeatuek helburu-aurrekaria eta metric bereizten dira, macOS, Windows eta gailu simulatuek, berriz, helburu-aurrekari bidez bikoizten dira.
- Kernelaren taula osoz gainidazten denean, bikoizpen zuzenak soilik kendu egiten dira; beraz, helburu bera duen metric desberdineko bideak oraindik ikusgarri geratzen dira kernel-ean, artean backend-ak lerro zaharrak ezabatzen ez dituela.
- Helbide bat ezabatutakoan, helbide horri lotutako bideek goiko mailako iturria soilik hutsa egiten dute; lerro bera mantentzen da.

### Sare birtualaren bizitzako zikloa

`Vnet` lau fase zehazten ditu: muntaketa, pakete-jatorria, pakete-bidalketaren zikloa eta deskargaketa. Kontrol-atska deien bidez pasatzen da sarean gordetzen ez den bitartean, beraz sareak gailuaren bizitza baino luzeago ezin du atskarik izan.

`VnetSpec`-k deklaraturiko buru-erreserba, hama-erreserba eta MTU `TunCfg`-ko balioak baino txikiagoak edo berdinak izan daitezke. Jatorrako buferren geometria gailuak zehazten du; `run_pinned` gailua irekitzen aurretik deklarazio zabalagoak baztertzen ditu, `serve_local`-k `TunCfg` konparatzeko ez du, deilek erantzukizuna du.

### Pakete-deskribapena eta helbide-tipoak

`PktMeta` 16 byte baino ez da gehiago izaten, fluxuaren zabalina, `NetId`, GSO segmentuaren tamaina, egiaztapen-orriaren posizioa eta egoera eramaten ditu. GSO paketeek hiru egoera dituzte: karga-ganbarik eta egiaztapen osoa, karga-ganbarik baina egiaztapen itxitean, segmentazio-karga-ganbararekin; karga-ganbara dagoenean egiaztapen-gerla karga-ganbaren motatik deduzten da, eta `needs_csum` orain ez da autoritatua.

`Ipv6Cidr`-k eraikitzen ziren bitak gordetzen ditu, helbidearen deklarazioa kernelera jatorriz igorri behar delako; `network` eta `Ipv6Route::masked` soilik maskaratutako sarea identitate bezala tratatzen dute. `is_claimable` helbidea soilik egiaztatzen du, zubi-lerro lokalak, aniztasunak, itzulera lokalak eta zehaztu gabeko helbideak baztertuz; aurrekariaren luzera deilek erabakitzen du, eta backend-ek `NotSupported` itzultzen du deklarazio horiek guztietan.

`Ipv6Route`-ren `pref_src` Linux-en eta macOS-en indarrean dago; Windows-en aurrebide-lerroak ez du eremu hori, kopia-babesaren aldean soilik partekatzen du. `metric` Linux-en eta Windows-en indarrean dago; macOS bide-paketeek ez dute eremu hori, eta kopia-babesaren aldean soilik partekatzen dute.

`TunCfg`-ren balio lehenetsiek zuzenean IPv6 koadra bakarreko NIC bat irekitzeko balio dute: MTU 1500, buru-erreserba 128 byte, hama-erreserba 32 byte, zubi-lerro lokalak eta aniztasun isila altxatzea, eta `vnet_hdr` gaitzea. Izena 15 byte barneko letrak, zenbakiak, `_`, `-`, `.`-ra mugatzen da, eta ezin du puntu edo zutabe batez amaitu.

## Implementazio minimoa

Sare bat exekutatu, jatorrako taldea hutsa egiten duena, eta muntaketan helbide bat deklaratu:

```rust
use itun_trait::{CtlSink, Result, TunBatch, Vnet};

struct Drop;

impl<B: TunBatch, C: CtlSink> Vnet<B, C> for Drop {
  async fn on_attach(&mut self, ctl: &C) -> Result<()> {
    // Muntaketan IPv6 birtuala idatzi; akatsak abiada amaituko du.
    ctl.add_addr("2001:db8::1/64".parse()?).await
  }

  async fn on_tun_rx(&mut self, batch: &mut B, _ctl: &C) -> Result<()> {
    // Taldea bererabiltzen da; sareak paketeak gordetzeko nahi baditu, bere buruak kopiatu behar ditu.
    batch.clear();
    Ok(())
  }

  async fn poll_tun_tx(&mut self, _batch: &mut B, _ctl: &C) -> Result<usize> {
    // Bidaltzeko paketerik ez dagoenean 0 itzultzen da; bidalketako bideak gailuaren hurrengo gertaeraren zain egoten du ziklotzeko.
    Ok(0)
  }
}
```

## Interfazeak

### `Vnet`

Sare-bizitza zikloaren sarrera bakarra. `on_attach` eta `on_detach` lehenetsita arrakastatsua dira; `on_tun_rx` eta `poll_tun_tx` exekutu behar dira. Exekuzio-denborak jatorra eta `poll_tun_tx` aldi berean ziklatzen ditu; jatorrak lehen amaitzen denean bidalketako futurea baztertzen da, beraz sareak paketeak taldera lehenago jarri ditzake, baina taldera sartutako pakete bakoitza banaka bidali ahal izatea beharrezkoa da.

### `VnetSpec`

Sareak behar dituen buru-erreserba, hama-erreserba eta pakete-tamaina maximoa deklaratu. Balio lehenetsiak `TunCfg`-kin bat datoz.

### `TunQueue`

Gailuko koadra. `recv_batch` pakete itxaroten denean soilik utzita dago; `send_batch` ez du utzi-segurtasunik bermatzen, gailua desmuntatzean soilik baztertzen da.

### `TunCtl`

Kontrol-atska sin kronikoa. `apply_cmd` `CtlCmd` metodo zehatzetara banatzen du; `sync_addr_li` eta `sync_route_li` diferentzia minimoko egiaztapena eskaintzen dute; `norm_route` gailuak bideak gordetzen dituen forma definitzen du.

### `CtlSink`

Kontrol-atska asinkronoa. `submit` komandu bat bidaltzen du eta gailuak aplikatu duenean osatzen du; beste metodoak `TunCtl`-ren izen bereko eragikenen laster inguruneak dira. Taula osoaren sinkronizazioa ere gailu osoko egiaztapena da; sare anitz gailu bakarrarekin partekatzen dutenean, gehitzea/ezabatzea banaka egin behar da.

### `CtlCache`

Backenden artean partekatutako helbide eta bide kopia-babesa. `addr_li` / `route_li` ordenatu eta bikoiztu gabeen irakurketa zerrendak itzultzen ditu; `replace_addr_li` / `replace_route_li` kernelaren taula osoz gainidazten du; `record_addr` / `forget_addr` helbidearen identitatearen arabera aurrekari bat mantentzen du, `addr` helbide horren forma lehenena hartzen du, eta `contains_addr` forma zehatza existitzen den egiaztatzen du; `record_route` / `forget_route` helburu-aurrekariaren arabera bide bat mantentzen du, `record_route_at` / `forget_route_at` Linux-ek helburu-aurrekaria eta metric erabiliz mantentzeko; `route_other_metric` helburu bera baina metric bestelako lerro zaharrak bilatzen ditu; `clear_pref_src` helbideak ezabatutakoan lotutako bideen goiko iturria hutsa egiten du. Deitu-sistemak eta errno-k kudeaketa tipu honetatik kanpo daude.

### `CtlCmd`

Kontrol-komandu adierazlea: `SetMtu`, `AddAddr`, `DelAddr`, `SyncAddrList`, `AddRoute`, `DelRoute`, `SyncRouteList`.

### `TunPkt`

Pakete bakarraren buru/hama edizio jatorrizko interfazia. Eragiketa bakoitzak arrakastan edo paketa aldaketa gabe geratzen du: erreserbak ez bada nahikoa, `false` edo `None` itzultzen da, eta ez du kargarik moztuko.

### `TunBatch`

Ordenatutako talde-hedabidea: `push`, `pop`, `slice`, `slice_mut`, `drop_front`, `clear`, `alloc_one`. `drop_front` gailuak jaso dituen hasierako paketeak kentzeko erabiltzen da.

### `TunCfg`

Gailu-zerbitzaile. `validate` MTU minimoa, koadra kopurua zero ez dena eta interfaze-izena baliozkoa direla egiaztatzen ditu irekitzen aurrez; plataformak haindik balio hauek baztertu ditzake, atzealdea zehatzak jakinarazten du.

### `Ipv6Cidr`

Helbidea aurrekari-luzerarekin. `FromStr` eusten dio: helbide zuria `/128` bezala erromaten da, `addr/prefix` aurrekari korespondientea bezala; aurrekaria 128 baino luzeagoa bada `InvalidCidr` itzultzen da. `is_claimable` helbidea deklaragarria den egiaztatzen du.

### `Ipv6Route`

Helburu-aurrekaria, goiko iturria eta metric. `masked` helburua sare-helbidera maskaratzen du, eta ez zehaztutako goiko iturria `None` bihurtzen du.

### `NetId`

Sare birtualen identifikatzailea, paketearekin batera `PktMeta`-ra sartzen da, banatzaileak kargaren azterketa bikoiztu gabe sareak bereizteko.

### `TunError`

Kontratu-errore unitarioa. Atzealdeak OS akatsak `PermissionDenied`, `AlreadyExists`, `NotFound`, `NotSupported`, `Closed` bezalako semantika-bertsioetara mapatzen ditu; ezin direlako sailkatu akatsak `Io` gisa mantentzen dira.
