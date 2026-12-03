# itun_win

Cúlra rialaithe fáinne cuimhne roinnte Wintun Windows agus Cainteoir IP.

Luchtaítear `wintun.dll` go dinimiciúil, ceanglaítear imeachtaí léamh le meicníocht paicíní in áireamh IOCP de `hio`, agus déantar cóipeáil amháin riachtanach idir an fháinne roinnte agus paicíní an pháirc.

Glaoíonn an plána rialaithe Cainteoir IP de réir LUID an aighne, socrítear an MTU, déchuirtear an cháinneáil seachadta dúbláilte, agus bainistítear seolta IPv6 agus bealaí.

## Meastánárthacht

${ ./bench.md }

## Cumais lárdhonacha

### Ceangal dinimiciúil Wintun

Luchtaíonn `Wintun` an leabharlann ar an gcéad úsáid agus parsálann sí gach pointe iontrála; ar an mbealach te, ní glaoitear ach pontanna feidhme.

Rénad luitheadha réamhshocraithe:

1. An cosán a shonnaíonn an athchruinnchrithe `ITUN_WINTUN_DLL`.
2. `wintun.dll` sa chomhthéadar céanna leis an gcomhcheánas.
3. Rénad cuaimhrithe réamhshocraithe an chórais.

Déantar na céad dhá chéim ar dtús chun dúchúl `PATH` neamhchosanta a chur isteach ar an DLL trí ainm comhaid aonair a sheachaint; nuair is gá an cuaimhreacht réamhshocraithe a sheachaint go hiomlán, ba chóir don nuachtaire an t-athchruinnchrithe a shocrú nó an DLL a chur ina láthair an chomhcheánais.

Nuair atá aonruitheoir ar a dtugann an t-ainm céanna ann cheana, oscailtear é díreach; má níl, cruthaítear é; díorthaítear GUID an aonruitheora ón ainm, agus fanann a aitheantas cobhsaithreach i ndiaidh atosnú.

Níl ach péire amháin fháinne roinnte ag Wintun in aghaidh an aonruitheora, mar sin ní oscailtear ach claide amháin beag beann ar an méid atá socraithe i `queue_cnt`; déanann an sraithe uachair fánú ilnúicéil de réir haish an phlota. Ní cheadaítear ach seisiún amháin in aghaidh an aonruitheora; nuair a osclaítear aonruitheoir ar a dtugann an t-ainm céanna ag próiseas eile, cealaítear `AlreadyExists`.

### Glacadh paicíní

Glacann `WinTunQueue` paicíní ón bhfáinne glacála, parsálann agus scagann IPv6, ansin cóipeálann i bpáircpaicíní, agus scaoileann sí suíomh an fháinne láithreach.

Nuair atá an fháinne folamh, seolann sí imeacht read-wait an seisiúin go dtí droichead paicíní in áireamh IOCP de `hio`, gan snáithe pollaíochta a úsáid. Ní thugann imeachtaí síncronacha aon radharc ar scata nó ar earráid, mar sin tá sriú 1 shoicind ar an ngluaiseacht; déanfaidh an chéad ghlacadh eile an t-aonruitheoir imithe a athrú go `ERROR_HANDLE_EOF`, gan gluaiseacht sheasmhach.

Próiseálann glacadh aonach go leor 64 chuairt, chun stoirm scagála a sheachaint ó chéad gachnú iomlán; ní fanntar ach nuair nach bhfuil paicín fós sa chuardh seo, má tá paicín ann cheana, cealaítear é láithreach don ghlaoiteoir.

### Seoladh paicíní

Níl roinnt nó iompar checksum ag Wintun; roimh sheoladh, úsáideann sé `wire_ready` chun paicíní GSO móra a bhriseadh ina ngearáin ghinearálta agus checksumanna a chur i ndeanamh.

Ansin, in aghaidh an phaicín, ardaítear suíomh fáinne seolta, cóipeáiltear an t-ualach agus seolann sé:

- Nuair atá an fháinne lán, scaoiltear an t-ard cúpla uair chun am a thabhairt do shnáithe an aonruitheora le hiarrach a dhéanamh.
- Má tá sí fós lán, coimeádtaar paicíní fágtha go dtí an chéad chuardh eile, cealaítear an méid a seoladh.
- Glactar le paicíní ualaigh folama go díreach mar uachtaithe.

Ar theip, coimeádtaar na paicíní tosaigh a seoladh thar an gceannán; scaoiltear na nód sin ag an gclaoiteoir, chun dúbailt ó athghlacadh a sheachaint.

### Plána rialaithe

Seachnaíonn `WinTunCtl` de réir LUID an aighne; ní chuireann athainmniú an aonruitheora na hatlasta áras a chur go dtí aighne eile.

Ag an oscailt, cuir an líne aighne seo:

- `DadTransmits = 0`, ní gá don seoladh nua fanacht le cáinneáil seachadta dúbláilte.
- Díchuirtear aithreáil bealaí agus socrú ábalta/stáit chun seolta a shéanóidh an córas a ghlanfaidh an túinéal ina dhiaidh sin a sheachaint.
- Úsáideann `NlMtu` an luach socraithe.

Silítear gléasú seolta agus bealaí ón gcrios an chéad oscailt, mar sin fanann athoscailt an uirlis idempótach:

- Nuair a chuirtear seoladh, má tá sé ann cheana ach leis an réimse difriúil, léigh an líne atá ann agus nuashocraigh í go dtí an réimse nua.
- Glactar le glacadh seoladha a níl ann mar rath.
- Seachnaítear bealaí de réir aighne, réimse spriocphointe agus an chéad chéim eile; ní chuirtear ach na línte on-link de `MIB_IPPROTO_NETMGMT` ar bun agus ní ghlaistear ach iad.
- Nuair a chuirtear bealaí in éag, ní chuirtear ach na réimsí spriocphointe a thábhlaíodh sa gléasú; chun meascán le línte a chruthóidh próisis eile i ndiaidh `open` a sheachaint.
- Ní athscríobhann agus níl glacadh ar na línte a chruthaíonn an córas go huathoibríoch do sheolta an aighne.
- Níl réimse foinse roghnaithe ag línte ar-aghaidh Windows; níl `pref_src` ach páirteil sa dhifríocht cospaire; scríobhann méadrach an luach iarrta ar an líne choinbhleachtach ar ais.

## Úsáid

Oscail ón rénad cuaimhrithe réamhshocraithe:

```rust
use itun_win::{WinTunCtl, WinTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(WinTunCtl, Vec<WinTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = itun_win::open(cfg)?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue_li))
}
```

Sonraigh cosán DLL:

```rust
use std::path::Path;

use itun_trait::TunCfg;

fn open_with_dll(cfg: &TunCfg, dll: &Path) -> Result<(), Box<dyn std::error::Error>> {
  // Cealaítear LibLoad nuair nach bhfuil an cosán ann nó nach féidir an leabharlann a lódáil.
  let (_ctl, _queue_li) = itun_win::open_with_dll(cfg, dll)?;
  Ok(())
}
```

Glacadh agus seoladh ar an ghnóthas céanna le cúlra eile:

```rust
use itun_pkt::{PktBatch, PktPool};
use itun_trait::TunQueue;
use itun_win::WinTunQueue;

async fn serve(queue: &mut WinTunQueue) -> itun_trait::Result<()> {
  let mut batch = PktBatch::new(PktPool::new());
  queue.recv_batch(&mut batch).await?;
  queue.send_batch(&mut batch).await?;
  Ok(())
}
```

## Ceumhacha agus nuachtaire

Teastaíonn ceadaí riaracháin do chruthú nó oscailt aonruitheora Wintun, socrú an aighne agus seolta/bealaí Cainteoir IP.

Caithfear `wintun.dll` a dhílseáil leis an bhfeidhmchlár; cealaítear `Error::LibLoad` ar theip luitheadha, cealaítear `Error::Symbol` ar phointe iontrála atá in easnamh. Nuair nach leor na ceadaí, cuimsítear stádas Win32 mar `TunError::PermissionDenied`.

Ní ardóidh an crate féin, ná níl sraithe drutha á glacadh: is acmhainn roinnte leibhéil mheaisine é drutha Wintun, a bhainistíonn an nuachtaire.

## Aighne

### `itun_win::open`

Luchtaítear Wintun ón rénad cuaimhrithe réamhshocraithe, osclaítear nó cruthaítear an t-aonruitheoir, tosaítear an seisiún agus cealaítear `(WinTunCtl, Vec<WinTunQueue>)`. Cealaítear earráid nuair a bhfuil an socrú neamhghlactha, nach bhfeadfaidh gaiméadracht isteach sa bhloc páirc, ar theip luitheadha na leabharlainne, nó ar theip glao Win32.

### `itun_win::open_with_dll`

Mar an gcéanna le `open`, ach luachtaíonn sé DLL ó chosán soiléir; cealaítear `LibLoad` nuair nach bhfuil an cosán ar fáil.

### `DLL_ENV`

Ainm an athchruinnchrithe a oibreoidh ar chosán DLL, luach `ITUN_WINTUN_DLL`.

### `WinTunQueue`

Feidhmíonn `TunQueue<Batch = PktBatch>`, `queue_idx` i gcónaí 0. Glacann glacadh agus cóipeáil go páircpaicíní, scriobhann seoladh i ndiaidh roinnt isteach sa fháinne roinnte.

### `WinTunCtl`

Feidhmíonn `TunCtl`, cuimsíonn sé `name`, `if_idx`, `mtu`, `set_mtu`, curtu agus glacadh seolta agus bealaí agus athléamh. Ní cheadaítear MTU níos airde ná an luach oscailte; glactar le glacadh seoladha nó beala a níl ann cheana mar rath.

## Bríonna

- [itun_trait](https://crates.io/crates/itun_trait): claide, plána rialaithe agus cineálacha seolta.
- [itun_pkt](https://crates.io/crates/itun_pkt): páirc, parsáil IPv6 agus roinnt `wire_ready`.
- [hio](https://atomgit.com/net3/hio): droichead paicíní in áireamh IOCP a thugann an gné `watch`.
- [windows-sys](https://crates.io/crates/windows-sys): luitheadh Wintun agus glaoch Cainteoir IP.

## Sonraí meastánárthachta

${ ./bench/detail.md }
