# itun_linux

Innbyggður Linux-bakendi fyrir TUN með mörgum biðröðum og hröðun með afhleðslu.

Með `IFF_MULTI_QUEUE` fær hver kjarni sinn eigin biðröðarlýsanda, með `IFF_VNET_HDR` er virtio-afhleðsluhausnum lesið og skrifað á staðnum í fráteknu svæði í haus pakkans, og IPv6-vistföngum og leiðum er stjórnað með beinu `AF_NETLINK`.

Hentar til að byggja yfirbyggð net eða áframsendingarforrit á Linux þar sem hver kjarni á sér biðröð, þörf er á GSO/GRO-afhleðslu og lágum kostnaði vegna stýrikerfiskalla.

## Afkastamæling

${ ./bench.md }

## Helstu eiginleikar

### Tæki og biðraðir

`LinuxTun::open` býr til TUN-viðmót og skilar stýrihandfangi og jafnmörgum opnuðum biðröðum og stillt er fyrir. Fyrsta biðröðin býr til viðmótið og kjarninn úthlutar nafni; aðrar biðraðir tengjast sama viðmóti. Biðröðafjöldinn má ekki fara yfir 256.

Þegar `vnet_hdr` er virkt les og skrifar hver biðröð 10 bæta `virtio_net_hdr` á fráteknu svæði í haus pakkans; hausfrátekurinn verður að vera að minnsta kosti 10 bæti.

Við opnun tækisins er samið um afhleðslugetu:

- Um `TUN_F_CSUM`, `TUN_F_TSO6` og `TUN_F_USO6` er beðið.
- Ef eldri kjarni hafnar `TUN_F_USO6` er fallið til baka í afhleðslu eingöngu fyrir TCP og tækið opnast samt eðlilega; `LinuxTunCtl::udp_gso` tilgreinir hvort UDP-skiptingarafhleðsla sé tiltæk.
- Þegar `vnet_hdr` er slökkt er afhleðslubitmaski tækisins núllstillaður til að koma í veg fyrir að varanlegt viðmót noti stillingar fyrra ferlis.

Við opnun er `RTM_NEWLINK` + `IFLA_GSO_MAX_SIZE` notað til að setja samantektarhámark tækisins á “pólblokk − hausfrátekur − halafrátekur”, svo sameinaður lestur nálægt 64 KiB endi ekki án pólblokkar sem rúmar hann. Ef eldri kjarnar samþykkja ekki eigindin er þessu sleppt; þá tapast aðeins ein samantekt sem er afar nálægt hámarkinu og það hefur ekki áhrif á opnunina.

### Móttaka pakka

Biðröðarlýsandar eru opnaðir með `O_NONBLOCK`. Í hverri móttökutilraun er gerður einn hindrunarlaus lestur; tóm biðröð afhendir lýsanda sinn `wait_raw_fd` í `hio` og les þegar hann er tilbúinn, án endurtekinnar virkrar könnunar.

Þegar `vnet_hdr` er virkt er notaður tveggja hluta `readv`: fyrri hlutinn les beint inn í hausfráteki pakkans og seinni hlutinn tengist endurnytanlegu 64 KiB yfirflæðisminni. GSO-ofurpökkum sem fara út fyrir fyrsta iovec er aðeins afritað einu sinni yfir í pólblokk sem rúmar þá og síðan er þeim skilað eðlilega inn.

Eftir að pakki hefur verið móttekinn:

- Afkóða virtio-hausinn, fjarlægja 10 bæta rammann; römmum sem ekki er hægt að þátta er beint hent.
- Pökkum með GSO-lýsingu er skipt upp í venjulega búta samkvæmt geometríu biðröðarinnar; ef skiptingin misheppnast er bakað við bútum sem þegar hefur verið bætt við.
- Fyrir pakka með `needs_csum` er prófsumman reiknuð að fullu á staðnum og merkinu hreinsað.
- Fyrst er síast eftir áfangavistfangi til að fella niður tengilsbundna og margútsendda pakka, og síðan er flæðishakk reiknað.

Biðraðir sem nýlega tóku við pakka gera nokkrar aukatilraunir strax áður en þær eru settar í bið, til að draga úr einni áætlunarhringferð á hverja lotu; aðgerðalausar biðraðir fara í bið strax eftir fyrsta tóma lestur.

Ef `hio`-keyrsluumhverfi er ekki til staðar skilar biðröðin `NotSupported` og hún panikkar ekki.

### Sending pakka

Þegar `vnet_hdr` er ekki virkt er `wire_ready` fyrst notað til að umskrifa GSO-pakka og pakka sem bíða prófsummuútreiknings í venjulega pakka sem hægt er að senda beint á línuna.

Þegar `vnet_hdr` er virkt:

- Fyrst eru fjarlægðar ógildar lýsingar sem kjarninn myndi hafna, svo einn pakki valdi ekki því að öll skriflotan misheppnist.
- Þegar að minnsta kosti tveir pakkar eru í lotunni eru pakkar í sama flæði sameinaðir; smáir bútar mynda ofurpakka sem kjarninn skiptir síðan upp í einni aðgerð.
- UDP-sameining er aðeins virk eftir að samningur um `TUN_F_USO6` hefur tekist.
- Fyrir hvern pakka er fastur 10 bæta bráðabirgðahaus notaður í `writev` og upprunalega pakknum er ekki breytt.

Ef sending lendir á `EAGAIN` er beðið eftir að hægt sé að skrifa. Stutt skrif þýðir að sum bætin eru þegar komin á línuna; pakknum er hent ásamt villunni og ekki reynt aftur.

### Stýriflötur

`LinuxTunCtl` bætir við og fjarlægir IPv6-vistföng og stöðugar leiðir með beinu `AF_NETLINK`, án þess að kalla á `ip` eða `ifconfig`.

- Við innsetningu vistfangs er `IFA_F_NODAD` virkt til að sleppa tafi vegna greiningar á tvíteknun vistföngum.
- Skyndimyndir vistfanga og leiða eru endurnýjaðar við opnun, við ræsingu og stöðvun viðmóts og við árekstur netforskeyta; við venjulegar viðbætur er bókhaldið samkvæmt staðfestingu kjarnans. Eftir að vistfangi hefur verið eytt er skyndimynd leiða lesin aftur, því kjarninn losar einnig valið upprunavistfang negldra leiða.
- Fyrir hvert vistfang er aðeins eitt netforskeyti geymt; ef annað netforskeyti er notað fyrir sama vistfang er því fyrst eytt og síðan bætt við, og eyðingin hreinsar valið upprunavistfang negldra leiða.
- Metrík-gildið `0` er normaliserað í sjálfgefið forgangsgildi kjarnans, `1024`.
- Aðeins leiðum sem skráðar eru í skyndimyndinni er eytt; leiðum til sama áfangastaðar sem stýrikerfið eða aðrir ferlar hafa sett upp er ekki eytt fyrir mistök.
- Þegar afhleðslu er slökkt er bitmaski tækisins núllstillaður.

## Notkun

```rust
use itun_linux::{LinuxTun, LinuxTunQueue};
use itun_pkt::{PktBatch, PktPool};
use itun_trait::{TunCfg, TunCtl, TunQueue};

fn open(cfg: &TunCfg) -> Result<(itun_linux::LinuxTunCtl, Vec<LinuxTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = LinuxTun::open(cfg)?;
  // Vistföng og leiðir taka ekki gildi fyrr en viðmótið er í up-ástandi.
  ctl.set_up(true)?;
  if !ctl.udp_gso() {
    // Ef kjarninn hefur ekki samþykkt UDP-skiptingarafhleðslu sameinar sendingarhlutinn ekki UDP-skilaboð.
  }
  Ok((ctl, queue_li))
}

async fn serve(queue: &mut LinuxTunQueue, batch: &mut PktBatch) -> itun_trait::Result<()> {
  // Hver biðröð ætti að vera bundin við sinn kjarna; hér er aðeins sýnt móttökukall fyrir eina biðröð.
  queue.recv_batch(batch).await?;
  Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
  let cfg = TunCfg::new().with_queue_cnt(4).with_vnet_hdr(true);
  let (_ctl, mut queue_li) = open(&cfg)?;
  let mut batch = PktBatch::new(PktPool::new());
  let _queue = queue_li.first_mut();
  let _ = &mut batch;
  Ok(())
}
```

Bæta við og fjarlægja vistföng og leiðir í gegnum stýriflöt:

```rust
use itun_trait::{Ipv6Cidr, Ipv6Route, TunCtl};

fn configure(ctl: &mut impl TunCtl) -> itun_trait::Result<()> {
  let cidr: Ipv6Cidr = "fd00::1/64".parse()?;
  ctl.add_addr(cidr)?;
  // Valið upprunavistfang verður að vera vistfang sem þegar hefur verið lýst yfir á þessu viðmóti.
  ctl.add_route(Ipv6Route::new("fd00:1::/64".parse()?, Some(cidr.addr()), 100))?;
  Ok(())
}
```

## Heimildir

Til að opna `/dev/net/tun`, nota `TUNSETIFF`, breyta MTU og fánum viðmóts og bæta við eða fjarlægja vistföng og leiðir í gegnum netlink þarf `CAP_NET_ADMIN`, og venjulega er keyrt sem root.

Við ófullnægjandi heimildir er stýrikerfisvillan varpuð í `TunError::PermissionDenied`. Crate-ið hækkar ekki sjálft heimildir sínar; ef þarf heimildahækkun eða keyrslu sem þjónustu er hægt að nota [elev](https://crates.io/crates/elev) með `hot`-eiginleikanum í `itun`.

## Viðmót

### `LinuxTun::open`

Býr til tæki og skilar `(LinuxTunCtl, Vec<LinuxTunQueue>)`. Villu er skilað ef stillingar eru ógildar, biðröðafjöldinn er meiri en 256, hausfrátekurinn rúmar ekki virtio-hausinn, geometrían fer út fyrir pólblokk eða stýrikerfiskall misheppnast.

### `LinuxTunQueue`

Útfærir `TunQueue<Batch = PktBatch>` og býður upp á `queue_idx`, `recv_batch` og `send_batch`. Hver biðröð ætti að vera bundin við sinn kjarna.

### `LinuxTunCtl::set_up`

Notar `SIOCGIFFLAGS` / `SIOCSIFFLAGS` til að víxla einvörðungu `IFF_UP`, heldur öðrum fánum og endurnýjar skyndimyndir vistfanga og leiða.

### `LinuxTunCtl::udp_gso`

Tilgreinir hvort tækið samþykkji `TUN_F_USO6`. Sendingarhlutinn sameinar aðeins UDP-búta þegar þetta er satt.

### `TunCtl`-útfærsla fyrir `LinuxTunCtl`

Býður upp á `name`, `if_idx`, `mtu`, `set_mtu`, `add_addr`, `del_addr`, `addr_li`, `add_route`, `del_route`, `route_li`, `norm_route`. MTU má ekki vera hærra en gildið við opnun; við eyðingu vistfanga og leiða er passað við auðkenni tækisins og það telst farsælt ef viðkomandi er þegar ekki til.

## Háðar einingar

- [itun_trait](https://crates.io/crates/itun_trait): biðraðir, stýriflötur og vistfangstegundir.
- [itun_pkt](https://crates.io/crates/itun_pkt): pólar, IPv6-þáttun, prófsummur og GRO/GSO.
- [hio](https://atomgit.com/net3/hio): `watch`-eiginleikinn býður upp á bið eftir að skráarlýsandar verði tilbúnir.
- [libc](https://crates.io/crates/libc): TUN-ioctl- og netlink-stýrikerfisköll.

## Nánar um afkastamælingu

${ ./bench/detail.md }
