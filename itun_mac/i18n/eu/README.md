# itun_mac

macOS `utun` bidarka bektoriala bidatzea eta jasotzea, eta BSD kontrol atekoa natiboa.

XNU-ren `recvmsg_x` / `sendmsg_x` bidez, deitu-sistemiko bakarrak gehienez 64 pakete mugitzen ditu, eta `iovec` bi zati erabiltzen ditu 4 byte-ko protokolo familia goiburua IPv6 kargarengandik bereizteko; jasotzeko bideak ez du karga mugitzen ez bifo egiten.

Kontrol atekoa zuzenean erabiltzen du BSD `ioctl` eta `PF_ROUTE` bide-mitxinak, `ifconfig` edo `route` prozesurik abiarazi gabe.

## Prestasun-nekura

${ ./bench.md }

## Gaitasun nukleoiak

### Bidarka bidatzea eta jasotzea

`utun` kontrol socket bakarra ilara bakarra da, konfiguraturiko ilara kopuruaren independentzia; nukle asko behar direnean, goiko mailak ilara bakar batean fluxu-hasharen bidez banatzen du.

`MacTunQueue`-k sinbolo pribatuak detektatzen ditu `recvmsg_x` eta `sendmsg_x` irekitzean:

- Sinboloak eragarri daudenean, deialdi batek gehienez 64 pakete mugitzen ditu.
- Sandoxek sinboloak ezkutatu egiten dituztenean, automatikoki `recvmsg` / `sendmsg` pakete bakoitzeko bideratzen du.

Jasotzeko hutsunek aurrez eskuraturiko ontzi-paketeak erabiltzen dituzte; bigarren iovec-ak pakete kargari zuzenean erakusten dio, lehenak 4 byte-ko protokolo familia scratch ereari. Nucluek idazketa amaitu ondoren, soilik luzera erreala bidaltzen du; ez kopiatu, ez bifo.

Bidatzean, hutsune bakoitzak IPv6 familia marka berreskuratzen du, eta bi iovec zatitan bidaltzen du; jasotzeko bira batek scratch hutsune hauek gainidazten ditu, beraz, bidalketa bakoitzean berriro idazten da.

Ilara hutsak `hio`-ren kqueue prest dagoenaren bidean geldiarazten dira; paketeak jasotako ilarak pausatu aurretzen, saiakeru berehalako batzuk egiten dituzte. `hio` runtimeik gabe, `NotSupported` itzultzen du.

Jasotzeko hutsunek onartzen duten markazun luza ontzi blokea buruko eta bukoen gorapenak kenduta erabakitzen da; beraz, `mtu_bound` bloke tamainatik txikiagoa izan daiteke; mugaz gainditzateko markazunak ez dira jasotzen.

### Kontrol atekoa

`MacTunCtl`-k interfazearen piztu/itxi, MTU, IPv6 helbideak eta bideak kudeatzen ditu:

- Interfaze zeinuak eta MTU `SIOCGIFFLAGS` / `SIOCSIFMTU` bidez pasatzen dira.
- Helbideak `SIOCAIFADDR_IN6` / `SIOCDIFADDR_IN6` bidez, `IN6_IFF_NODAD` gehitzean.
- Bideak `PF_ROUTE` socket-ean `RTM_ADD` / `RTM_DELETE` bidez.

Helbide aurretzkoa aldatzean, lehen forma zaharra ezabatzen da eta gero gehitzen da, Darwin-ek alias bigarrena onartzen duelako baina maskara zaharra gordetzen du. Helbidea ezabatzeak ez du nucleroko bide-erregistroa berridazten, soilik snapshot-ean finkatutako iturri nagusia garbikatzen du: nucluek erregistroa gordetzen du eta sistemak iturri helbide bestea aukeratzeko uzten du; berridazteak bide bera ezaba dezake.

Helbide aurretzkoa aldatzean, finkatutako bideak aurrena harrapatzen dira, eta helbidea berri ezarri ondoren berriro jarri:

- Ezabaketa huts egin: snapshot-ak iturri gabe forma hartzen du.
- Ezabaketa arrakastatsua baina iturriarekin berrgehitzeak huts egin: iturri gabeko bide bat berrgehi saiatu, helburu urruntza saihesteko; soilik jaitsaldura honek ere huts egitean ezabatzen da snapshot-eko erregistroa.

Bide snapshot-ak helburu aurretzko bakoitzeko sarbide bat bakarrik gordetzen du, bide socket-ek helburua eta maskara erabiltzen dituelako. Gehitzean `EEXIST` aurkitzean esan nahi du bide batek aurretzkoa jada duenik, baina ez da bermatzen kare hau jarraitu duenik, beraz ez da snapshot-ean erregistratzen; ezabaketak soilik snapshot-ean erregistraturiko helburuak bidaltzen ditu, ostalariaren bide propioak akatsagatik ezabatzeko.

## Erabilera

`utun` unit izenak nucluek esleitzen dituz, beraz lehen ilara irekituz izena lortu, eta gero izena, MTU eta ilarak egin dezakeen muga kontrol atekoari pasa:

```rust
use itun_mac::{MacTunCtl, MacTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(MacTunCtl, MacTunQueue), Box<dyn std::error::Error>> {
  let queue = MacTunQueue::open(cfg)?;
  // Kontrol atekoa lehen MTU aplikatzen du eta interfatea pizten du.
  let mut ctl = MacTunCtl::open(queue.name(), cfg.mtu, queue.mtu_bound())?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue))
}
```

Pakete bidatzea eta jasotzea beste atekoekin bat dator:

```rust
use itun_mac::MacTunQueue;
use itun_pkt::{PktBatch, PktPool};
use itun_trait::TunQueue;

async fn serve(queue: &mut MacTunQueue) -> itun_trait::Result<()> {
  let mut batch = PktBatch::new(PktPool::new());
  queue.recv_batch(&mut batch).await?;
  queue.send_batch(&mut batch).await?;
  Ok(())
}
```

## Eskubideak

`utun` kontrol socketak sortzeko, interfaze zeinuak eta MTU aldatzeko, helbideak eta bideak gehi/ezabatzeko, root eskubideak behar dira.

Eskubide nahikorik ez badago, akatsak `TunError::PermissionDenied` bihurtzen dira. Crate-ak ez du bere buruaren eskubideak goratzen; zerbitzu sistema gisa exekutatzea edo eskubideak goratzea behar bada, `itun`-en `hot` ezaugarriarekin batera [elev](https://crates.io/crates/elev) erabil dezakezu.

## Interfazeak

### `MacTunQueue::open`

`TunCfg`-ren arabera `utun` ilara ireki. Izen hutsa edo `utun` nucluek unitatea esleitzeko uzten du; `utun<N>` unitate zehatz bat eskatzen du. Konfigurazio baliogabea, jasotzeko geometria ontzi blokean ez badogoka, edo socket konfigurazioak huts egiten duenean, akatsa itzultzen du; buffer doiketa hutsak ez du irekitzean erasiten.

### `MacTunQueue::name`

Nucluek esleitutako interfaze izena itzultzen du.

### `MacTunQueue::mtu_bound`

Ontzi bloke unekoaren eta gorapenen arabera jasotzeko MTU maximoa itzultzen du. Kontrol atekoa erabiltzen du jasotzean moztuko liratekeen MTU ukatzeko.

### `MacTunCtl::open`

Kontrol atekoa ireki, MTU aplikatu eta interfatea piztu. `max_mtu` ohikoan `queue.mtu_bound()` da; MTU IPv6 gutxienez txikiagoa bada `InvalidMtu` itzultzen du, mugatik gorago bada `NoSpace`.

### `MacTunCtl`-ren `TunCtl` errealizazioa

`name`, `if_idx`, `mtu`, `set_mtu`, helbide eta bideak gehi/ezabatu eta irakurten ditu. Helbide eta bide ezabaketa biak berragerritzaileak dira; bideak helburuaren arabera batzen dira.

## Menditasunak

- [itun_trait](https://crates.io/crates/itun_trait): ilarak, kontrol atekoa eta helbide motak.
- [itun_pkt](https://crates.io/crates/itun_pkt): ontzia, IPv6 analisia, egiaztapen-batura eta segmentazioa.
- [hio](https://atomgit.com/net3/hio): `watch` ezaugarriak eskaintzen duen kqueue prest dagoenaren itxaron.
- [libc](https://crates.io/crates/libc): Darwin kontrol socketak, ioctl eta bide-mitxinak.

## Prestasun-nekuraren xehetasunak

${ ./bench/detail.md }
