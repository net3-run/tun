# itun

[hio](https://atomgit.com/net3/hio) પર આધારિત ક્રોસ-પ્લેટફોર્મ IPv6 વર્ચ્યુઅલ NIC ફેસેડ લાઇબ્રેરી.

ધોરણ કોડ માટે Linux, macOS અને Windows ના ક્ષેત્ર ઇન્ટરફેસ તફાવતોને છુપાવે છે, કોર-બાંધેલ RX/TX લૂપ, સિંગલ-કોર પેકેટ પૂલ, રનટાઇમ એડ્રેસ અને રૂટિંગ કંટ્રોલ, અને એક વર્ચ્યુઅલ NIC દ્વારા અનેક વર્ચ્યુઅલ નેટવર્કો સંચાલન કરવાની ક્ષમતા પ્રદાન કરે છે.

નેટવર્ક, ટ્યુનલ અને ટ્રાન્સપોર્ટ પ્રોટોકોલ અમલ માટે માત્ર આ crate પર આધાર રાખવો જરૂરી છે, કોઈ પ્લેટફોર્મ બેકએન્ડનું સીધું વરણ ન કરવું પડે.

## પ્રદર્શન મૂલ્યાંકન

${ ./bench.md }

## મોડ્યુલ રચના

- [itun_trait](https://crates.io/crates/itun_trait): IPv6 ડિવાઇસ કંટ્રોલ, ડાયનામિક એડ્રેસ/રૂટિંગ ફેરફાર, `TunQueue` અને `Vnet` એસિન્ક ક્રમચોટ.
- [itun_pkt](https://crates.io/crates/itun_pkt): શૂન્ય-ક્લિયર સિંગલ-કોર `PktPool` (મૂળભૂત 128 બાઇટ હેડ રિઝર્વેશન અને 32 બાઇટ ટેઇલ રિઝર્વેશન), IPv6 પાર્સિંગ ફિલ્ટરિંગ, RFC 1071 ચેકસામ અને GRO/GSO ઇન્જન.
- [itun_linux](https://crates.io/crates/itun_linux): `IFF_MULTI_QUEUE` પ્રતિ-કોર સ્વતંત્ર ક્યૂ, `IFF_VNET_HDR` TCP/UDP GSO/GRO ઓફલોડ, `AF_NETLINK` કંટ્રોલ અને `IFA_F_NODAD`.
- [itun_mac](https://crates.io/crates/itun_mac): `utun` સાથે `recvmsg_x` / `sendmsg_x` બેલ્ક વેક્ટર પ્રક્રિયે RX/TX અને BSD `ioctl` / `PF_ROUTE`.
- [itun_win](https://crates.io/crates/itun_win): Wintun શેરેડ મેમોરી રિંગ દ્વારા IOCP વેઇટિંગ પેકેટ, IP Helper દ્વારા `DadTransmits = 0` સેટ કરવું.
- [itun_mock](https://crates.io/crates/itun_mock): વિના પરિવરણ વાળું નિયત બાય-ડાયરેક્શલ સિમ્યુલેટેડ NIC.
- [itun_mux](https://crates.io/crates/itun_mux): પ્રીફિક્સ ઓવરલેપ વેલિડેશન ટેબલ, ન્યૂનતમ કંટ્રોલ ડિલ્ટા અને સિંગલ-કોર ફ્લો કેશ રાઉટર (મૂળભૂત રીતે `mux` ફીચર સાથે સક્રિય).
- [elev](https://crates.io/crates/elev) / [hotup](https://crates.io/crates/hotup): ક્રોસ-પ્લેટફોર્મ પ્રાઇવિલેજ એલેવેશન અને સિસ્ટમ સર્વિસ, ડાયનામિક લાઇબ્રેરી અને એક્ઝિક્યુટેબલ ફાઇલ હોટ-અપગ્રેડ સ્વચ્છક્રમ અને જૂના સંસ્કરણનું એસિન્ક પુનઃપ્રાપ્તિ (`hot` ફીચર સાથે સક્રિય).

પ્લેટફોર્મ બેકએન્ડ કમ્પાઇલ-ટાઇમ બિલેય `PlatCtl`, `PlatQueue`, `open_plat` દ્વારા પસંદ કરાય છે, પેકેટ પાથ અને કંટ્રોલ પાથ બંનેમાં `dyn` ડિસ્ટ્રિબ્યુશન નથી.

## hio સાથેનો સંબંધ

રનટાઇમ, ચેનલ અને સિગ્નલ પ્રોસેસિંગ હવે [hio](https://atomgit.com/net3/hio) માં એકીકૃત થયા છે, પેકેટ બ્લોક એલોકેશન [hio_buf](https://crates.io/crates/hio_buf) માં એકીકૃત થયા છે.

આ crate hio ના `chan` અને `signal` ફીચર સક્રિય કરે છે:

- `CtlHandle` `hio::chan` ની લોક-ફ્રી MPMC ચેનલ અને એક-વાર રિસ્પોન્સ યુનિટ વાપરે છે, જે કંટ્રોલ કમાન્ડ્સ કોઈ પણ કોરથી ડિવાઇસ કોર સુધી મોકલે છે.
- `stop::ctrl_c` `hio::signal` ની એક-વાર સ્ટોપ વેચન વાપરે છે, પ્રક્રિયા સિગ્નલ બેકએન્ડ સાથે સેમ લેમ્સ શેર કરે છે.

પ્લેટફોર્મ બેકએન્ડો પ્રત્યેક પોતાનું `watch` ફીચર સક્રિય કરે છે, `hio::watch::wait_raw_fd` વડે TUN ડિસ્ક્રિપ્ટર, કંટ્રોલ સોકેટ કે Wintun ઇવેન્ટ રીડી થાય ત્યાંસુધી વેઇટ કરે છે, વ્યર્થ પોલિંગ નથી.

ધોરણ કોડ માત્ર `itun` પર આધાર રાખે છે, hio ના પ્લેટફોર્મ ડ્રાઇવરનું સીધું વરણ કે કન્ફિગ્યુરેશન જરૂરી નથી.

## ચલાવવાની પદ્ધતિ

`run_pinned` `&TunCfg` અને એક "ઇન્ડેક્સ પ્રમાણે વર્ચ્યુઅલ નેટવર્ક બનાવવાનું" કલોઝર સ્વીકારે છે; `serve_local` પહેલેથી ખુલ્લું ક્યૂ, કંટ્રોલ પ્લેન, પેકેટ પૂલ અને એક વર્ચ્યુઅલ નેટવર્ક સ્વીકારે છે.

### `serve_local`

વર્તમાન થ્રેડ એક ક્યૂને સંપૂર્ણ રીતે શાસિત કરે છે, RX/TX એક જ લૂપમાં વિકાસ થાય છે, સિંગલ-કોર ફોર્વર્ડિંગ, ટેસ્ટિંગ અથવા કૉલર દ્વારા થ્રેડ મેનેજમેન્ટ યોગ્ય છે.

કંટ્રોલ ચેનલ સેમ કોર પર કન્કરન્ટ ડ્રાઇવ કરે છે, તેથી લોકલ અથવા ક્રોસ-કોર સબમિટ કરેલી કંટ્રોલ કમાન્ડ્સ કંટ્રોલ કોરને જાગૃત કરી શકે છે, ટાઇમર-આધારિત પોલિંગ પર નહીં આધારિત.

### `run_pinned`

`queue_cnt` પ્રમાણે કોર-બાંધેલ ચલાવવામાં આવે છે. પ્રતિ-કોર વર્ચ્યુઅલ નેટવર્ક કલોઝર દ્વારા ઇન્ડેક્સ પ્રમાણે બનાવવામાં આવે છે; કલોઝર બે વાર કૉલ થાય છે: ડિવાઇસ ખોલ્યા પહેલાં માત્ર `Vnet::spec` વાંચવામાં આવે છે જે વહન ન થાય તેવા જ્યોમેટ્રીને પાછું વાળે છે, પછી તે કોર પર વાસ્તવિક ચાલુ ઇન્સ્ટન્સ બનાવવામાં આવે છે. કન્સ્ટ્રક્ટર એક્ક્લુઝિવ રિસોર્સ ઉપયોગ ન કરી શકે, કારણ કે પ્રોબ ઇન્સ્ટન્સ તરત જ કાઢી નાખાય છે.

ક્યૂ સંખ્યા અને કોર સંખ્યાનો સંબંધ:

- જ્યારે બેકએન્ડ દ્વારા ફેરવેલું ક્યૂ સંખ્યા કોર સંખ્યાને સમાન હોય, ત્યારે પ્રતિ-કોર એક ક્યૂ સંપૂર્ણ રીતે શાસિત કરે છે અને ડિવાઇસ સીધું ડ્રાઇવ કરે છે.
- જ્યારે બેકએન્ડ માત્ર એક ક્યૂ ખોલે છે (`utun`, Wintun), ત્યારે 0-નંબર કોર ડિવાઇસ ધરાવે છે અને ફ્લો હેશ દ્વારા પેકેટો બાકીના કોરો પર વિખેવાય છે.
- ક્યૂ સંખ્યા કોર સંખ્યા કે 1 (0, અથવા એકથી વધુ પણ કોર સંખ્યા જેટલી નહીં) બંને ન હોય ત્યારે બેકએન્ડ અસમર્થિત ગણાય છે, સીધું એરર મળે છે, બાકીના ક્યૂ મલ્ટિ-કોર પર ફોર્સ સ્પ્લિટ કરવામાં નથી આવતા.

ફેન-આઉટ રૂટિંગ કી એક-દિશા પાંચ-ટ્યુપલ હેશ છે, એક જ કનેક્શનના બંને દિશાઓ અલગ કોર પર જાય છે, તેથી પ્રતિ-ફ્લો સ્ટેટ દિશા પ્રમાણે અલગ રાખવી જોઈએ.

ફેન-આઉટ લિંકની ચેનલ ભરેલી હોય ત્યારે NIC પેકેટ ડ્રોપના મુજબ ડ્રોપ થાય છે, કંટ્રોલ કોર બ્લોક થતું નથી. અપસ્ટ્રીમ પ્રતિસાદ પ્રતિ-બેચ માટે અધિકતમ `64 - 64/(કોર_સંખ્યા+1)` વાપરી શકે છે, પોતાના કોરના આઉટગોઇંગ માટે જગ્યા છોડે છે.

સીધું કનેક્ટ, ફેન-આઉટ ઓવનર અને વર્ક કોરના આઉટલેટ બધા RX/ડાઉનલિંક કન્કરન્ટ પોલિંગ સાથે: `poll_tun_tx` લાંબા સમય `Pending` હોય તો પણ RX અને સ્ટોપ રિસ્પોન્સિવ રહે છે; તે કેન્સલેબલ હોવું જોઈએ. `Ok(0)` ફેરવ્યા પછી, પછીની RX, રિપ્લાય કે ડાઉનલિંક ઇવેન્ટ સુધી રી-પોલ ન થાય.

### જ્યોમેટ્રી વેલિડેશન

RX બફર જ્યોમેટ્રી `TunCfg` દ્વારા નક્કી થાય છે, `Vnet::spec` માત્ર ઓછું માગી શકે છે. હેડ રિઝર્વેશન, ટેઇલ રિઝર્વેશન કે MTU કન્ફિગ્યુરેશન મૂલ્યથી વધારે હોય ત્યારે, `run_pinned` ડિવાઇસ ખોલ્યા પહેલાં તે નેટવર્કને પાછું વાળે છે, વચન કરતાં વધુ સાંકડું બ્લોક તેને ન આપે.

`serve_local` પાસે `TunCfg` ઉપલબ્ધ નથી, આ સરખામણી કૉલર જવાબદાર છે.

### સ્ટોપ અને એરર

કોઈ પણ કોર સમાપ્ત થાય ત્યારે (એરર કે સ્ટોપ) બાકીના કોરોને સ્ટોપ બ્રોડકાસ્ટ થાય છે, સીધું કનેક્ટ અને ફેન-આઉટ વર્તન એક જ રીતે.

બધા સમાપ્ત થયા પછી ઇન્ડેક્સ સૌથી નાના એરર-કોરનું એરર ફેરવે છે, સમય પર સૌથી પહેલું નહીં; `Closed` માત્ર ફૉલબેક તરીકે, વાસ્તવિક એરર હોય ત્યારે વાસ્તવિક એરર ફેરવે છે.

`run_pinned` પોતામાં સ્ટોપ પેરેમીટર નથી, સ્ટોપ સોર્સ ક્યારેય સંપૂર્ણ ન થાય, તેથી માત્ર એરરથી સમાપ્ત થઈ શકે છે. સાફ સ્ટોપ માટે `run_pinned_with_stop` વાપરો, સમાપ્તિ પછી પ્રતિ-કોર સામાન્ય `on_detach` ચલાવે અને `Ok(())` ફેરવે.

## મનોજ સ્ટોપ

`run_pinned_with_stop` એક સ્ટોપ ફેક્ટરી સ્વીકારે છે. ફેક્ટરી પ્રતિ-કોર એક વાર કૉલ થાય છે, પણ **કોઈ પણ** ફ્યૂચર સંપૂર્ણ થાય ત્યારે રનર સ્ટોપ ઇવેન્ટ બાકીના કોરોને બ્રોડકાસ્ટ કરે છે; `Notify::notify_one` નું સ્ટોર્ડ પર્મિશન "અદ્યાપ્ત poll" વિંડો ઓછું કરવા પૂરતું છે, જ્યારે `notify_waiters` કોઈ વેઇટર ન હોય ત્યારે ઇવેન્ટ ગુમાવે છે.

`itun::stop::ctrl_c` પહેલું Ctrl+C પર સંપૂર્ણ થાય છે, Unix પર એમ `SIGTERM` ની પણ પ્રતિક્રિયા આપે છે. તે hio રનટાઇમમાં પહેલો poll થાય ત્યારે જ સક્રિય થાય છે; સિગ્નલ બેકએન્ડ ઉપલબ્ધ ન હોય ત્યારે ફ્યૂચર કાયમનું પેન્ડિંગ રહે છે, જેથી ડિવાઇસ ચાલુ રહે છે, ગેબિંગ સિગ્નલ ઇન્ફ્રાને નિરાકાર સ્ટોપમાં ફેરવતું નથી.

```rust
use hio::topo::Placement;
use itun::{run_pinned_with_stop, stop::ctrl_c};
use itun_pkt::PktBatch;
use itun_trait::{CtlSink, Result, TunBatch, TunCfg, Vnet};

struct Idle;

impl<C: CtlSink> Vnet<PktBatch, C> for Idle {
  async fn on_tun_rx(&mut self, batch: &mut PktBatch, _ctl: &C) -> Result<()> {
    batch.clear();
    Ok(())
  }

  async fn poll_tun_tx(&mut self, _batch: &mut PktBatch, _ctl: &C) -> Result<usize> {
    Ok(0)
  }
}

fn main() -> Result<(), itun::Error> {
  let cfg = TunCfg::new().with_queue_cnt(2);
  // ફેક્ટરી પ્રતિ-કોર એક વાર કૉલ; કોઈ પણ ફ્યૂચર સંપૂર્ણ થાય ત્યારે બધા કોરો સ્ટોપ થાય.
  run_pinned_with_stop(&cfg, Placement::default(), ctrl_c, |_core| Idle)
}
```

કંટ્રોલ પ્લેન માત્ર કંટ્રોલ હેન્ડલ ધરાવતો કોર પર હોય છે. તે કોર કમાન્ડ પ્રોસેસ કરતું રહે છે જ્યાંસુધી બાકીના કોરોના `on_detach` સમાપ્ત ન થાય; પોર્ટ ક્લોઝ વેઇટ 5 સેકન્ડની મર્યાદા સાથે, તેથી પ્રતિ-કોર detach માં એડ્રેસ અને રૂટિંગ સાફ કરી શકે છે. પણ કૉલ પુનર્વર્તન પ્રતિ-કોર ફ્યૂચર સમાપ્તિ પર આધારિત છે, નેટવર્ક પોતે ક્યારેય પુનર્વર્તન ન આપે તો ફોર્સ કેન્સલ ન થાય.

`serve_local` પણ `stop` ફ્યૂચર સ્વીકારે છે. સંપૂર્ણ લોકલ સિમ્યુલેશન સ્ટોપ ઉદાહરણ `examples/ctrl_c.rs` માં જુઓ.

રેન્ડરિંગ લૂપમાં પોલિંગ વગર ફ્યૂચર વેઇટ ન કરવા માટે, [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c) ની `CtrlC` લેમ્સ વાપરો:

```rust
use hio_ctrl_c::CtrlC;

fn render_loop() {
  let sig = CtrlC::new();
  // hio રનટાઇમમાં Ctrl+C અને Unix SIGTERM સક્રિય કરો.
  if !sig.watch_shutdown() {
    // વર્તમાન થ્રેડ hio રનટાઇમમાં નથી, સિગ્નલ સક્રિય નથી.
    return;
  }
  loop {
    // એક ફ્રેમ રેન્ડર કરો; પ્રતિ-ફ્રેમ માત્ર એક અટોમિક વાંચન, કોઈ ફ્યૂચર ન બનાવો.
    if sig.hit() {
      break;
    }
  }
}
```

`itun::stop::ctrl_c` અને `hio_ctrl_c` એક જ સિગ્નલ બેકએન્ડ શેર કરે છે. જ્યાંસુધી `watch` / `watch_shutdown` કૉલ ન થાય, લેમ્સ ધરાવતું પોતે પ્રક્રિયા હેન્ડલર ઇન્સ્ટોલ ન કરે, કોઈ ગ્લોબલ પેરસિડિયલ ન પણ ઉત્પન્ન કરે.

## ડાયનામિક કંટ્રોલ

પ્રતિ-એન્ટ્રી ક્લોનિંગ-સક્યું `CtlHandle` વર્ચ્યુઅલ નેટવર્કને આપે છે. ડાઉનસ્ટ્રીમ ટાસ્કો ડિવાઇસ ચાલતી હોય ત્યારે વર્ચ્યુઅલ IPv6 એડ્રેસ અને રૂટિંગ ઉમેરવા-કાઢવા કે MTU સમાયોજિત કરી શકે છે.

હેન્ડલ એક કમાન્ડ સબમિટ કરે અને કંટ્રોલ કોર વર્તણુક સુધી વેઇટ કરે છે: સંપૂર્ણ લોક-ફ્રી, કમાન્ડ પોતે મૂવ થાય છે કૉપિ નહીં, ક્યૂ માત્ર એક્સપેન્ડના સમયે એલોકેટ થાય છે.

- પહેલેથી સમાપ્ત રન માટે બનાવેલ હેન્ડલ તરત `Closed` ફેરવે છે.
- કોઈ રનર કંટ્રોલ સર્વિસ ધરાવતું ન હોય ત્યારે બનાવેલ હેન્ડલ પછીની રન સુધી વેઇટ કરે છે, કારણ કે એ જ સમયે કંટ્રોલ કોર હોય છે અને કમાન્ડ પ્રોસેસ કરે છે.
- કંટ્રોલ સર્વિસ રન સમાપ્તિએ વર્તમાન જનરેશન ક્લોઝ કરે અને ખાલી નવી જનરેશન ખોલે, તેથી રેસમાં ધીમા સબમિશન પણ `Closed` મળે છે, કાયમનું અજવાબ આપવાથી નહીં.

## ઉપયોગ ઉદાહરણ

### કસ્ટમ વર્ચ્યુઅલ નેટવર્ક અને ડાયનામિક કંટ્રોલ

`Vnet` અમલ કરો ક્ષેત્રથી આવતા IPv6 પેકેટ પ્રોસેસ કરવા, અને `CtlSink` દ્વારા રનટાઇમમાં એડ્રેસ, રૂટિંગ ઉમેરવા-કાઢવા કે MTU સમાયોજિત કરવા:

```rust
use itun_pkt::{PktBatch, PktBuf};
use itun_trait::{
  CtlSink, Ipv6Cidr, Ipv6Route, Result as TunResult, TunBatch, TunPkt, Vnet,
};

const TAG: [u8; 4] = *b"ITUN";

struct EchoVnet {
  init_addr: Ipv6Cidr,
  dyn_addr: Ipv6Cidr,
  dyn_route: Ipv6Route,
  pending_li: Vec<PktBuf>,
  did_dyn: bool,
}

impl<C: CtlSink> Vnet<PktBatch, C> for EchoVnet {
  async fn on_attach(&mut self, ctl: &C) -> TunResult<()> {
    // માઉન્ટ વખતે પ્રારંભિક વર્ચ્યુઅલ IPv6 એડ્રેસ લખો.
    ctl.add_addr(self.init_addr).await
  }

  async fn on_tun_rx(&mut self, batch: &mut PktBatch, ctl: &C) -> TunResult<()> {
    while let Some(mut pkt) = batch.pop() {
      // રિઝર્વેડ ટેઇલમાં ઇન્પલેસ એન્કેપ્સુલેશન માર્કર ઉમેરો, પેલો ડેટા ખસેડવાની જરૂર નથી.
      if let Some(tail) = pkt.spare_tail_mut(TAG.len()) {
        tail.copy_from_slice(&TAG);
        pkt.push_tail(TAG.len());
      }
      self.pending_li.push(pkt);
    }
    // પહેલું પેકેટ વખતે એક વાર એડ્રેસ, રૂટિંગ ઉમેરો અને MTU સમાયોજિત કરો, પછીના બેચમાં ફરી સિસ્ટમ કૉલ નથી.
    if self.did_dyn {
      return Ok(());
    }
    self.did_dyn = true;
    ctl.add_addr(self.dyn_addr).await?;
    ctl.add_route(self.dyn_route).await?;
    ctl.set_mtu(1400).await
  }

  async fn poll_tun_tx(&mut self, batch: &mut PktBatch, _ctl: &C) -> TunResult<usize> {
    let cnt = self.pending_li.len();
    for pkt in self.pending_li.drain(..) {
      batch.push(pkt);
    }
    Ok(cnt)
  }
}
```

સંપૂર્ણ ચલાવી શકાય તેવું ઉદાહરણ `examples/echo_mock.rs` માં જુઓ.

### લોકલ ચલાવવું

```rust
use hio::Runtime;
use itun::{CtlServer, mock::MockTunPair, serve_local, stop::ctrl_c};
use itun_pkt::{PktBatch, PktPool};
use itun_trait::{
  CtlSink, Result as TunResult, TunBatch, TunCfg, TunError, Vnet,
};

struct Idle;

impl<C: CtlSink> Vnet<PktBatch, C> for Idle {
  async fn on_tun_rx(&mut self, batch: &mut PktBatch, _ctl: &C) -> TunResult<()> {
    batch.clear();
    Ok(())
  }

  async fn poll_tun_tx(&mut self, _batch: &mut PktBatch, _ctl: &C) -> TunResult<usize> {
    Ok(0)
  }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
  let cfg = TunCfg::new().with_queue_cnt(1);
  let pair = MockTunPair::new(&cfg)?;
  let mut queue = pair
    .side_a
    .queue_li
    .into_iter()
    .next()
    .ok_or(TunError::NotFound)?;
  let mut server = CtlServer::new(pair.side_a.ctl);
  let mut vnet = Idle;
  Runtime::new()?.block_on(serve_local(
    &mut queue,
    &mut server,
    PktPool::new(),
    &mut vnet,
    ctrl_c(),
  ))?;
  Ok(())
}
```

`MockTunPair` `itun::mock` માં છે, crate રૂટ પર રી-એક્સપોર્ટ નથી; `CtlServer`, `serve_local`, `run_pinned_with_stop` સીધા `itun` રૂટમાંથી ઇમ્પોર્ટ થાય છે.

### એક NIC પર અનેક વર્ચ્યુઅલ નેટવર્ક શેરિંગ ફેન-આઉટ

મૂળભૂત સક્રિય `mux` મોડ્યુલ `ClaimTable` વડે પ્રીફિક્સ ઓવરલેપ વેલિડેશન કરે અને ન્યૂનતમ કંટ્રોલ ડિલ્ટા વહે છે, `MuxRouter` દ્વારા ફ્લો કેશ પ્રમાણે અનુરૂપ વર્ચ્યુઅલ નેટવર્ક પર વિખે છે:

```rust
use itun::{
  mock::MockTunPair,
  mux::{ClaimTable, MuxClaim, MuxRouter},
};
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, Ipv6Route, NetId, TunBatch, TunCfg, TunCtl, TunError, TunPkt};

fn demo(raw_li: &[Vec<u8>]) -> Result<(), Box<dyn std::error::Error>> {
  let cidr_a: Ipv6Cidr = "2001:db8:a::1/64".parse()?;
  let cidr_b: Ipv6Cidr = "2001:db8:b::1/64".parse()?;
  let claim_a = MuxClaim {
    addr_li: vec![cidr_a],
    route_li: vec![Ipv6Route::new("2001:db8:a::/64".parse()?, Some(cidr_a.addr()), 10)],
    mtu: Some(1500),
  };
  let claim_b = MuxClaim {
    addr_li: vec![cidr_b],
    route_li: vec![Ipv6Route::new("2001:db8:b::/64".parse()?, Some(cidr_b.addr()), 10)],
    mtu: Some(1400),
  };

  let cfg = TunCfg::new();
  let mut table = ClaimTable::new();
  let mut pair = MockTunPair::new(&cfg)?;
  let delta_a = table.upsert(NetId(1), claim_a.clone())?;
  // ત્રીજો પેરેમીટર ડિવાઇસ પોતાના MTU છે: છેલ્લું MTU ઘોષિત કરતું નેટવર્ક જાય ત્યારે તેથી રિસ્ટોર થાય.
  table.sync_ctl(&mut pair.side_a.ctl, &delta_a, cfg.mtu)?;
  let delta_b = table.upsert(NetId(2), claim_b.clone())?;
  table.sync_ctl(&mut pair.side_a.ctl, &delta_b, cfg.mtu)?;

  let mut router = MuxRouter::new();
  router.upsert(NetId(1), &claim_a);
  router.upsert(NetId(2), &claim_b);

  let mut rx = PktBatch::new(PktPool::new());
  for raw in raw_li {
    let mut pkt = rx.alloc_one(DEF_HEADROOM, DEF_TAILROOM, raw.len())?;
    if !pkt.put_payload(raw) {
      return Err(TunError::NoSpace.into());
    }
    rx.push(pkt);
  }
  router.dispatch_rx(&mut rx, &mut |net, pkt| {
    println!("routed to {:?}, len={}", net, pkt.payload().len());
  });
  Ok(())
}
```

સંપૂર્ણ ઉદાહરણ `examples/mux_demo.rs` માં જુઓ.

## ઇન્ટરફેસ

### `serve_local`

```rust
pub async fn serve_local<Q, C, V>(
  queue: &mut Q,
  server: &mut CtlServer<C>,
  pool: PktPool,
  vnet: &mut V,
  stop: impl Future<Output = ()>,
) -> itun::Result<()>
```

વર્તમાન કોર પર એક ક્યૂ અને એક વર્ચ્યુઅલ નેટવર્ક ડ્રાઇવ કરો. પહેલા `Vnet::spec` પૂલ બ્લોક દ્વારા વહન કરી શકાય છે તે ચકાસો, પછી નેટવર્ક માઉન્ટ કરો, RX/TX વિકાસ કરો, સ્ટોપ કે એરર પછી `on_detach` ચલાવો. લૂપ ફેલ્યુર પ્રથમ રિપોર્ટ થાય, નહીંતર ઓફલોડ ફેલ્યુર રિપોર્ટ થાય.

### `run_pinned`

```rust
pub fn run_pinned<V, F>(
  cfg: &TunCfg,
  place: hio::topo::Placement,
  mk_vnet: F,
) -> itun::Result<()>
where
  F: Fn(usize) -> V + Sync,
  V: Vnet<PktBatch, CtlHandle>;
```

`queue_cnt` પ્રમાણે કોર-બાંધેલ ચલાવો, પ્રતિ-કોર એક વર્ચ્યુઅલ નેટવર્ક. `Placement` CPU પસંદ કરે, મૂળભૂત પ્રાર્થના ફિઝિકલ પર્ફોર્મન્સ કોર. સ્ટોપ સોર્સ ન હોય ત્યારે માત્ર ડિવાઇસ એરર કે ફેન-આઉટ વર્ક કોર સમાપ્તિએ પુનર્વર્તન.

### `run_pinned_with_stop`

```rust
pub fn run_pinned_with_stop<V, F, S, St>(
  cfg: &TunCfg,
  place: hio::topo::Placement,
  stop: S,
  mk_vnet: F,
) -> itun::Result<()>
where
  F: Fn(usize) -> V + Sync,
  V: Vnet<PktBatch, CtlHandle>,
  S: Fn() -> St + Send + Sync,
  St: Future<Output = ()> + Send;
```

`run_pinned` જેવું, પણ પ્રતિ-કોર એક સ્ટોપ ફ્યૂચર મળે છે; કોઈ પણ સંપૂર્ણ થાય ત્યારે સ્ટોપ બ્રોડકાસ્ટ, `Ok(())` સાથે સમાપ્ત. કોર સંખ્યા, ટોપોલોજી અને જ્યોમેટ્રી ડિવાઇસ ખોલ્યા પહેલાં ચકાસાય છે.

### `CtlServer::new`

પહેલેથી ખુલ્લું સિન્ક્રનિસ ડિવાઇસ કંટ્રોલ હેન્ડલ વ્‍રાપ કરો. પ્રતિ-ડિવાઇસ કોર માત્ર એક સર્વિસ ઇન્સ્ટન્સ જોઈએ.

### `CtlServer::handle`

વર્તમાન કંટ્રોલ જનરેશન પર દર્શાવતું `CtlHandle` બનાવો. રન સમાપ્તિ પછી આ હેન્ડલ કમાન્ડ સબમિટ કરે ત્યારે `Closed` ફેરવે છે; રન શરૂ થાય પહેલાં બનાવેલ હેન્ડલ પછીની રન સુધી વેઇટ કરે છે.

### `CtlServer::ctl`

સર્વિસ ધરાવતું સિન્ક્રનિસ ડિવાઇસ હેન્ડલ બોરો, રન પહેલાં કન્ફિગ્યુરેશન કે રન પછી રીડબેક માટે વાપરી શકાય.

### `CtlHandle`

`CtlSink` અમલ કરો, `'static + Send + Sync + Clone`. `submit` `CtlCmd` લોક-ફ્રી ક્યૂમાં મોકલે છે અને કંટ્રોલ કોર વર્તણુક પછી સંપૂર્ણ થાય છે; એડ્રેસ, રૂટિંગ અને MTU ના ઝડપી પદ્ધતિઓ `CtlSink` દ્વારા પ્રદાન કરાય છે.

### `stop::ctrl_c`

પહેલું Ctrl+C રાહ જોયો, Unix પર એમ `SIGTERM` ની પણ રાહ જોયો. `run_pinned_with_stop` ની ફેક્ટરી કે `serve_local` નો સ્ટોપ ફ્યૂચર તરીકે વાપરો. ઉપલબ્ધ સિગ્નલ બેકએન્ડ ન હોય ત્યારે કાયમનું પેન્ડિંગ.

### `open_plat`

ટાર્ગેટ પ્લેટફોર્મ પ્રમાણે ડિવાઇસ ખોલો અને `(PlatCtl, Vec<PlatQueue>)` ફેરવો. Linux ઇન્ટરફેસ ઊંચું કરે; macOS પહેલાં ક્યૂ ખોલે પછી તેના નામથી કંટ્રોલ પ્લેન બનાવે; Windows Wintun એડેપ્ટર અને સેશન ખોલે કે બનાવે.

### `PlatCtl` / `PlatQueue`

કમ્પાઇલ-ટાઇમ પસંદ થયેલું પ્લેટફોર્મ કંટ્રોલ હેન્ડલ અને ક્યૂ ટાઇપ: Linux માટે `LinuxTunCtl` / `LinuxTunQueue`, macOS માટે `MacTunCtl` / `MacTunQueue`, Windows માટે `WinTunCtl` / `WinTunQueue`. બંને અનુક્રમે `TunCtl` અને `TunQueue<Batch = PktBatch>` અમલ કરે છે.

### `Error`

ફેસેડ લેવલ એરર: `Tun(TunError)` ક્રમચોટ ફેલ્યુર ફોરવર્ડ કરે છે, `Io(std::io::Error)` રનટાઇમ કે ડિવાઇસ ઓપરેટિંગ સિસ્ટમ ફેલ્યુર ફોરવર્ડ કરે છે.

### `Result`

`Result<T>` એ `std::result::Result<T, Error>` નું એલિયાસ છે, `serve_local`, `run_pinned` અને `run_pinned_with_stop` તે વાપરે છે.

## વૈકલ્પિક ફીચર

- `mux` (મૂળભૂત): `itun_mux` ને `itun::mux` તરીકે રી-એક્સપોર્ટ, એક NIC પર અનેક વર્ચ્યુઅલ નેટવર્કો.
- `mock`: `itun_mock` ને `itun::mock` તરીકે રી-એક્સપોર્ટ, વિના પરિવરણ ટેસ્ટ ડિવાઇસ પ્રદાન કરે છે. `MockTunPair` માત્ર અહીંથી ઇમ્પોર્ટ થઈ શકે છે.
- `hot`: `elev` એમ રી-એક્સપોર્ટ; `hotup` ને `itun::hot` તરીકે અને `hotup::abi` ને `itun::abi` તરીકે રી-એક્સપોર્ટ, પ્રાઇવિલેજ એલેવેશન, સિસ્ટમ સર્વિસ, ડાયનામિક લાઇબ્રેરી અને એક્ઝિક્યુટેબલ ફાઇલ હોટ-અપગ્રેડ માટે.
- `full`: એક સાથે `mux`, `hot` અને `mock` સક્રિય.

## પ્રદર્શન મૂલ્યાંકન વિગતો

${ ./bench/detail.md }
