# itun_win

Windows Wintun pete za kumbukumbu shirikishi na backend ya udhibiti ya IP Helper。

Hupakia `wintun.dll` kwa njia inayobadilika, huunganisha tukio la kusoma kwenye utaratibu wa vifurushi vya kusubiri vya IOCP vya `hio`, na hukamilisha nakala moja ya lazima kati ya pete shirikishi na vifurushi vya pool。

Upande wa udhibiti huita IP Helper kwa LUID ya kiolesura, husanidi MTU, huzima ugunduzi wa anwani rudufu, na husimamia anwani za IPv6 na njia。

## Tathmini ya utendaji

${ ./bench.md }

## Uwezo wa msingi

### Kuunganisha Wintun kwa njia inayobadilika

`Wintun` hupakia maktaba na kutatua sehemu zote za kuingilia mara ya kwanza inapotumika; njia moto huita tu vielekezi vya kazi。

Mpangilio chaguo-msingi wa upakiaji：

1. Njia iliyobainishwa na kigezo cha mazingira `ITUN_WINTUN_DLL`。
2. `wintun.dll` iliyo kwenye saraka moja na faili teke。
3. Mpangilio chaguo-msingi wa utafutaji wa mfumo。

Hatua mbili za kwanza hufanywa kwanza ili kuepuka vipengele hasidi vya `PATH` kunyakua DLL kwa jina la faili bila njia; endapo ni lazima kuepuka kabisa utafutaji chaguo-msingi, usambazaji unapaswa kuweka kigezo cha mazingira au kuweka DLL kando ya faili teke。

Iwapo adapta yenye jina sawa ipo tayari, hufunguliwa moja kwa moja; vinginevyo huundwa; GUID ya adapta hutolewa kutoka kwa jina, hivyo utambulisho hubaki thabiti baada ya kuwasha upya。

Wintun huwa na jozi moja tu ya pete shirikishi kwa kila adapta, kwa hiyo bila kujali `queue_cnt` imesanidiwa kiasi gani, foleni moja tu hufunguliwa; viini vingi husambazwa na tabaka la juu kwa heshi ya mtiririko. Adapta moja huruhusu kikao kimoja tu; adapta yenye jina sawa inapofunguliwa na mchakato mwingine hurejesha `AlreadyExists`。

### Kupokea vifurushi

`WinTunQueue` huchukua vifurushi kutoka pete ya upokeaji, huchanganua na kuchuja IPv6 kisha kunakili kwenye vifurushi vya pool, na kisha hurudisha mara moja nafasi ya pete。

Pete inapokuwa tupu, tukio la read-wait la kikao hupewa daraja la vifurushi vya kusubiri vya IOCP vya `hio`, bila kuchukua thread ya uchunguzaji. Matukio ya kusawazisha hayaripoti kukatika au hitilafu, kwa hiyo kusubiri kuna kikomo cha sekunde 1; upokeaji unaofuata hugeuza adapta iliyotoweka kuwa `ERROR_HANDLE_EOF`, na haitakwama milele。

Upokeaji mmoja hushughulikia hadi raundi 64, ili kuepuka dhoruba ya uchujaji kukamata kiini kizima; husubiri tu ikiwa raundi hii bado haijapata kifurushi, na ikiwa kimeshapokelewa hurejeshwa mara moja kwa mwitaji。

### Utumaji wa vifurushi

Wintun haina offload ya sehemu au checksum; kabla ya kutuma, `wire_ready` hutumika kugawanya pakiti kuu za GSO kuwa sehemu za kawaida na kukamilisha checksum。

Kisha, kwa kila kifurushi, huhifadhi nafasi ya pete ya utumaji, hunakili mzigo na kuwasilisha：

- Pete inapojazana, hutoa haki ya utekelezaji mara kadhaa kwanza ili kutoa muda kwa thread ya adapta kumaliza kumwaga。
- Ikiwa bado imejaa, vifurushi vilivyobaki huhifadhiwa kwa raundi inayofuata, na idadi iliyotumwa hurejeshwa。
- Kifurushi chenye mzigo tupu huchukuliwa kuwa kimetumika moja kwa moja。

Inaposhindikana, vifurushi vya mwanzo vilivyokwisha wasilishwa hubaki nje ya kundi; mwitaji huacha maingizo hayo ili kuepuka marudio yanayosababishwa na kujaribu tena。

### Upande wa udhibiti

`WinTunCtl` hutambua kwa LUID ya kiolesura; kubadilisha jina la adapta hakuhamishi amri kwenye kiolesura kingine。

Wakati wa kufungua, safu za kiolesura huwekwa kama：

- `DadTransmits = 0`, ili anwani mpya zisihitaji kusubiri ugunduzi wa anwani rudufu。
- Huzima matangazo ya njia na usanidi unaosimamiwa/wa hali ili kuepuka mfumo kuingiza anwani ambazo tuneli itazifuta baadaye。
- `NlMtu` hutumia thamani iliyosanidiwa。

Picha za anwani na njia hupandikizwa kutoka kerneli wakati wa kufungua, kwa hiyo kufungua tena kifaa hudumisha idempotensi：

- Wakati wa kuongeza anwani, ikiwa ipo tayari lakini kiambishi awali ni tofauti, safu iliyopo husomwa ili kuisasisha kuwa kiambishi awali kipya。
- Kufuta anwani isiyopo huchukuliwa kuwa mafanikio。
- Njia hutambuliwa kwa kiolesura, kiambishi awali lengwa na hopu inayofuata; ni safu za on-link za `MIB_IPPROTO_NETMGMT` tu zinazosakinishwa na kufutwa。
- Kufuta njia hutuma tu kiambishi awali lengwa kilichorekodiwa kwenye snapshot, ili kuepuka kufuta kwa makosa safu zilizoanzishwa na michakato mingine baada ya `open`。
- Safu ambazo mfumo huunda kiotomatiki kwa anwani za kiolesura hazitabadilishwa wala kufutwa。
- Safu za uelekezaji za Windows hazina sehemu ya chanzo inayopendelewa; `pref_src` hushiriki tu katika tofauti za akiba; metric kwenye safu zinazogongana huandikwa kurudi thamani iliyoombwa。

## Matumizi

Fungua kwa mpangilio chaguo-msingi wa utafutaji：

```rust
use itun_win::{WinTunCtl, WinTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(WinTunCtl, Vec<WinTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = itun_win::open(cfg)?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue_li))
}
```

Bainisha njia ya DLL：

```rust
use std::path::Path;

use itun_trait::TunCfg;

fn open_with_dll(cfg: &TunCfg, dll: &Path) -> Result<(), Box<dyn std::error::Error>> {
  // Hurejesha LibLoad ikiwa njia haipo au maktaba haiwezi kupakiwa。
  let (_ctl, _queue_li) = itun_win::open_with_dll(cfg, dll)?;
  Ok(())
}
```

Upokeaji na utumaji wa vifurushi ni sawa na backend nyingine：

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

## Ruhusa na usambazaji

Kuunda au kufungua adapta ya Wintun, kusanidi kiolesura, na kuweka anwani/njia za IP Helper zote huhitaji ruhusa za msimamizi。

`wintun.dll` lazima isambazwe pamoja na programu; upakiaji unaposhindikana hurejesha `Error::LibLoad`, na sehemu ya kuingilia inapokosekana hurejesha `Error::Symbol`. Ruhusa zinapokosekana, hali ya Win32 huwekwa kwenye `TunError::PermissionDenied`。

crate haitapandisha ruhusa yenyewe, wala haiondoi kifurushi cha kiendeshi: kiendeshi cha Wintun ni rasilimali shirikishi ya ngazi ya mashine, inayosimamiwa na msambazaji。

## Kiolesura

### `itun_win::open`

Hupakia Wintun kwa mpangilio chaguo-msingi wa utafutaji, hufungua au huunda adapta, huanzisha kikao na hurejesha `(WinTunCtl, Vec<WinTunQueue>)`. Hurejesha hitilafu ikiwa usanidi si halali, jiometri haiingii kwenye kizuizi cha pool, upakiaji wa maktaba umeshindikana, au mwito wa Win32 umeshindikana。

### `itun_win::open_with_dll`

Sawa na `open`, lakini hupakia DLL kutoka njia iliyobainishwa wazi; njia isipopatikana hurejesha `LibLoad`。

### `DLL_ENV`

Jina la kigezo cha mazingira kinachobatilisha njia ya DLL, thamani yake ni `ITUN_WINTUN_DLL`。

### `WinTunQueue`

Hutekeleza `TunQueue<Batch = PktBatch>`, na `queue_idx` huwa 0 kila wakati. Upokeaji hunakiliwa kwenye vifurushi vya pool; utumaji hutenganisha vifurushi kisha huandika kwenye pete shirikishi。

### `WinTunCtl`

Hutekeleza `TunCtl`, ikitoa `name`, `if_idx`, `mtu`, `set_mtu`, kuongeza/kufuta na kusoma tena anwani na njia. MTU haiwezi kuwa juu kuliko thamani ya kufungua; kufuta anwani au njia isiyopo tena huchukuliwa kuwa mafanikio。

## Vitegemezi

- [itun_trait](https://crates.io/crates/itun_trait): aina za foleni, upande wa udhibiti na anwani。
- [itun_pkt](https://crates.io/crates/itun_pkt): pool, uchanganuzi wa IPv6 na ugawaji wa `wire_ready`。
- [hio](https://atomgit.com/net3/hio): daraja la vifurushi vya kusubiri vya IOCP linalotolewa na kipengele `watch`。
- [windows-sys](https://crates.io/crates/windows-sys): upakiaji wa Wintun na miito ya IP Helper。

## Maelezo ya tathmini ya utendaji

${ ./bench/detail.md }
