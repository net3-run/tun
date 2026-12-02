# itun_linux

Inneall cúil TUN dúchasach Linux le hilscuaine agus luasghéarú aslódála.

Trí `IFF_MULTI_QUEUE`, ceanglaítear tuairisceoir scuaine neamhspleách le gach croí; trí `IFF_VNET_HDR`, léitear agus scríobhtar ceanntásc aslódála virtio ina áit sa réimse ináirithe de cheanntásc an phaicéid; agus bainistítear seoltaí agus róid IPv6 trí `AF_NETLINK` dúchasach.

Oiriúnach chun líonra forleagain nó clár trasghabhála a thógáil ar Linux le scuaine eisiach in aghaidh gach croí, a éilíonn aslódáil GSO/GRO agus forchostas iseal ar ghlaonna córais.

## Meastóireacht feidhmíochta

${ ./bench.md }

## Príomhchumais

### Gléas agus scuaine

Cruthaíonn `LinuxTun::open` comhéadan TUN amháin, agus filleann sé láimhseáil rialaithe agus scuainí a osclaíodh de réir an líon atá cumraithe. Is í an chéad scuaine a chruthaíonn an comhéadan agus a shannann an eithne ainm di; ceanglaítear na scuainí eile leis an gcomhéadan céanna; uaslíon na scuaine ná 256.

Nuair a chumasaítear `vnet_hdr`, léann agus scríobhann gach scuaine 10 mbeart de `virtio_net_hdr` sa réimse ináirithe de cheanntásc an phaicéid; caithfidh an áirithint ceanntásca a bheith ar a laghad 10 mbeart.

Déantar cumais aslódála a chaibidliú nuair a osclaítear an gléas:

- Iarrtar `TUN_F_CSUM`, `TUN_F_TSO6` agus `TUN_F_USO6`.
- Má dhiúltaíonn seaneithne do `TUN_F_USO6`, filltear ar aslódáil TCP amháin, ach is féidir an gléas a oscailt go fóill; tuairiscíonn `LinuxTunCtl::udp_gso` an bhfuil aslódáil deighilte UDP ar fáil.
- Nuair a dhíghníomhaítear `vnet_hdr`, glantar masc aslódála ar leibhéal an ghléis, chun nach n-úsáidfidh comhéadan marthanach cumraíocht an phróisis roimhe.

Agus é á oscailt, úsáidtear `RTM_NEWLINK` + `IFLA_GSO_MAX_SIZE` chun uasteorainn chomhiomlánaithe an ghléis a laghdú go “bloc linn − áirithint ceanntásca − áirithint eireaball”, ionas nach mbeadh aon iompróir ag comhiomlánú atá gar do 64 KiB tar éis é a léamh. Má dhiúltaíonn seaneithne don aitreabúid sin, scipeáiltear í; ní chailleann ach comhiomlánú amháin atá an-chóngarach don uasteorainn, agus ní chuireann sé isteach ar an oscailt.

### Fáil paicéad

Osclaítear tuairisceoir na scuaine le `O_NONBLOCK`. Gach uair a ghlactar paicéad, déantar iarracht ar léamh neamh-bhacach amháin; má tá an scuaine folamh, tugtar an tuairisceoir do `wait_raw_fd` ó `hio`, agus léitear arís nuair a bhíonn sé réidh, gan pólláil ghnóthach.

Nuair a chumasaítear `vnet_hdr`, úsáidtear `readv` le dhá mhír: léann an chéad mhír go díreach isteach sa réimse ináirithe ceanntásca; ceanglaítear an dara mír le maolán forshreafa 64 KiB is féidir a athúsáid. Cóipeáiltear sárphaicéad GSO a sháraíonn an chéad iovec uair amháin chuig bloc linn atá in ann é a choinneáil, agus ansin cuirtear isteach é go rialta.

Tar éis paicéad a fháil:

- Díchódaítear ceanntásc virtio agus baintear an fhráma 10-mbeart; caithtear amach frámaí nach féidir a mhiondealú go díreach.
- Miondealófar paicéid a bhfuil tuairisceoir GSO acu ina ngnáthmhíreanna de réir gheoiméadracht na scuaine; má theipeann an mhiondealú, déantar na míreanna a cuireadh leis cheana a rolladh siar.
- I gcás paicéid a bhfuil `needs_csum` orthu, comhlánaítear an tsuim seiceála ina áit féin agus glantar an marc.
- Déantar scagadh de réir an tseolta chinn scríbe le haghaidh seoltaí áitiúla naisc/ilchraolta, agus ríomhtar hais an tsreafa ansin.

Déanann scuaine a bhfuil paicéad díreach faighte aici roinnt athiarrachtaí láithreacha breise sula gcuirtear ar fionraí í ag fanacht, chun an turas sceidealaithe a bhaineann le gach baisc a laghdú; cuirtear scuaine atá díomhaoin ar fionraí díreach tar éis an chéad léamh folamh.

Nuair nach bhfuil `hio` ar fáil ag am rite, filleann an scuaine `NotSupported`; ní dhéanfar panic.

### Seoladh paicéad

Nuair nach bhfuil `vnet_hdr` cumasaithe, úsáidtear `wire_ready` ar dtús chun paicéid GSO agus paicéid a bhfuil suim seiceála le comhlánú iontu a athscríobh ina ngnáthphaicéid is féidir a chur ar an sreang go díreach.

Nuair a chumasaítear `vnet_hdr`:

- Ar dtús, baintear amach drochthuairisceoirí a dhiúltóidh an eithne, ionas nach gcuirfidh paicéad amháin an bhabhta scríofa iomlán ar theip.
- Nuair a bhíonn dhá phaicéad ar a laghad sa bhaisc, comhcheanglaítear paicéid den sreabhadh céanna; déantar mionmhíreanna a chónascadh ina sárphaicéad, agus déanann an eithne é a dheighilt aon uair amháin.
- Ní chumasaítear cónascadh UDP ach amháin tar éis `TUN_F_USO6` a chaibidliú go rathúil.
- Úsáidtear ceanntásc scratch 10 mbeart atá buan do gach paicéad chun `writev` a dhéanamh, gan an paicéad bunaidh a mhionathrú.

Má thagann `EAGAIN` ar an seoladh, cuirtear ar fionraí é ag fanacht go mbeidh an scríobh réidh. Ciallaíonn scríobh gearr go bhfuil cuid de na bearta ar an sreang cheana; caithtear an paicéad sin amach mar aon leis an earráid, agus ní dhéanfar athiarracht.

### Plána rialaithe

Cuireann `LinuxTunCtl` seoltaí IPv6 agus róid statacha leis nó baintear iad trí `AF_NETLINK` dúchasach, gan `ip` ná `ifconfig` a ghlaoch.

- Nuair a instealltar seoladh, cumasaítear `IFA_F_NODAD`, chun moill an bhraththa ar sheoladh dúblach a sheachaint.
- Athnuailtear pictiúir de na seoltaí agus de na róid nuair a osclaítear, nuair a thosaítear nó a stoptar comhéadan, agus nuair a bhíonn coimhlint réimíre; déantar gnáthbhreiseanna a chlárú de réir dheimhniú na heithne, agus tar éis seoladh a scriosadh léitear pictiúr na ród arís, mar go scaoileann an eithne an fhoinse thosaíochta atá ceangailte leis na róid phionnáilte ag an am céanna.
- Ní choinnítear ach réimír amháin le seoladh; má chuirtear réimír eile leis an seoladh céanna, scriostar an chéad réimír agus ansin cuirtear an réimír nua leis, agus glanann an scriosadh foinse thosaíochta na ród pionnáilte.
- Déantar metric `0` a normalú go dtí tosaíocht réamhshocraithe na heithne `1024`.
- Ní scriostar ach na róid atá taifeadta sa phictiúr; ní scriosfar go de thaisme róid chun an chinn scríbe chéanna a bhunaigh an córas nó próiseas eile.
- Nuair a dhíghníomhaítear aslódáil, glantar masc an ghléis.

## Úsáid

```rust
use itun_linux::{LinuxTun, LinuxTunQueue};
use itun_pkt::{PktBatch, PktPool};
use itun_trait::{TunCfg, TunCtl, TunQueue};

fn open(cfg: &TunCfg) -> Result<(itun_linux::LinuxTunCtl, Vec<LinuxTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = LinuxTun::open(cfg)?;
  // Ní thagann seoltaí ná róid i bhfeidhm go dtí go mbeidh an comhéadan in staid up.
  ctl.set_up(true)?;
  if !ctl.udp_gso() {
    // Toisc nach bhfuil aslódáil deighilte UDP caibidlithe ag an eithne, ní chomhcheanglóidh an taobh seolta datagraim UDP.
  }
  Ok((ctl, queue_li))
}

async fn serve(queue: &mut LinuxTunQueue, batch: &mut PktBatch) -> itun_trait::Result<()> {
  // Ba chóir gach scuaine a cheangal lena croí féin; ní léirítear anseo ach an glao glactha ar aon scuaine amháin.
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

Sa phlána rialaithe: seoltaí agus róid a chur leis nó a bhaint:

```rust
use itun_trait::{Ipv6Cidr, Ipv6Route, TunCtl};

fn configure(ctl: &mut impl TunCtl) -> itun_trait::Result<()> {
  let cidr: Ipv6Cidr = "fd00::1/64".parse()?;
  ctl.add_addr(cidr)?;
  // Caithfidh an fhoinse thosaíochta a bheith ina seoladh atá dearbhaithe cheana ar an gcomhéadan seo.
  ctl.add_route(Ipv6Route::new("fd00:1::/64".parse()?, Some(cidr.addr()), 100))?;
  Ok(())
}
```

## Ceadanna

Teastaíonn `CAP_NET_ADMIN` chun `/dev/net/tun` a oscailt, `TUNSETIFF` a úsáid, MTU agus bratacha an chomhéadain a mhionathrú, agus seoltaí agus róid a chur leis nó a bhaint trí netlink; de ghnáth ritear mar root é.

Nuair nach bhfuil dóthain ceadanna ann, déantar earráid an chórais oibriúcháin a mhapáil go `TunError::PermissionDenied`. Ní dhéanann an crate na pribhléidí féin a ardú; más gá pribhléidí a ardú nó rith mar sheirbhís, is féidir [elev](https://crates.io/crates/elev) a úsáid le gné `hot` de chuid `itun`.

## Comhéadan

### `LinuxTun::open`

Cruthaítear gléas agus filleann sé `(LinuxTunCtl, Vec<LinuxTunQueue>)`. Filleann sé earráid má tá an chumraíocht neamhbhailí, má sháraíonn líon na scuainí 256, mura n-oireann an áirithint ceanntásca do cheanntásc virtio, má sháraíonn an gheoiméadracht an bloc linn, nó má theipeann glao an chórais oibriúcháin.

### `LinuxTunQueue`

Cuireann sé `TunQueue<Batch = PktBatch>` i bhfeidhm, agus soláthraíonn sé `queue_idx`, `recv_batch` agus `send_batch`. Ba chóir gach scuaine a cheangal lena croí neamhspleách féin.

### `LinuxTunCtl::set_up`

Úsáidtear `SIOCGIFFLAGS` / `SIOCSIFFLAGS` chun `IFF_UP` amháin a thogáil, coinnítear bratacha eile, agus athnuailtear pictiúir na seoltaí agus na ród.

### `LinuxTunCtl::udp_gso`

Tuairiscítear an nglacann an gléas le `TUN_F_USO6`. Ní chomhcheanglaíonn an taobh seolta míreanna UDP ach amháin nuair a bhíonn sé fíor.

### Cur i bhfeidhm `TunCtl` de chuid `LinuxTunCtl`

Soláthraítear `name`, `if_idx`, `mtu`, `set_mtu`, `add_addr`, `del_addr`, `addr_li`, `add_route`, `del_route`, `route_li` agus `norm_route`. Ní féidir an MTU a bheith níos airde ná an luach a osclaíodh; meaitseálann scriosadh seoltaí agus ród féiniúlacht an ghléis, agus breathnaítear ar rud nach bhfuil ann cheana mar rath.

## Spleáchais

- [itun_trait](https://crates.io/crates/itun_trait)：scuainí, an plána rialaithe agus cineálacha seoltaí.
- [itun_pkt](https://crates.io/crates/itun_pkt)：linn, parsáil IPv6, suim seiceála agus GRO/GSO.
- [hio](https://atomgit.com/net3/hio)：fanacht go mbeidh tuairisceoir comhaid réidh, rud a sholáthraíonn an ghné `watch`.
- [libc](https://crates.io/crates/libc)：glaonna córais TUN ioctl agus netlink.

## Mionsonraí na meastóireachta feidhmíochta

${ ./bench/detail.md }
