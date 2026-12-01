# itun

[hio](https://atomgit.com/net3/hio) ఆధారంగా ప్లాట్‌ఫారం-పాత్రం IPv6 వర్చువల్ NIC ఫాసేడ్ లైబ్రరీ.

బిజినెస్ కోడ్‌కు Linux, macOS, Windows కర్నల్ ఇంటర్‌ఫేస్ వ్యత్యాసాలను దాచుతుంది; కోర్‌కు బైండ్ చేయబడిన TX/RX లూప్, సింగిల్-కోర్ ప్యాక్‌పూల్, రన్‌టైమ్ అడ్రెస్ & రూటింగ్ నియంత్రణ, ఒక వర్చువల్ NIC ద్వారా అనేక వర్చువల్ నెట్‌వర్క్‌లను మోయే సామర్థ్యం అందిస్తుంది.

నెట్‌వర్క్, టన్నెల్, ట్రాన్స్‌పోర్ట్ ప్రోటోకాల్ అంప్లమెంటేషన్లకు ఈ crate ని మాత్రమే డిపెండ్ చేసుకోవాలి; ప్లాట్‌ఫారం బ్యాక్‌ఎండ్‌ను నేరుగా ఎంచుకోవాల్సిన అవసరం లేదు.

## పనితీర మూల్యాంకనం

${ ./bench.md }

## మోడ్యూల్ నిర్మాణం

- [itun_trait](https://crates.io/crates/itun_trait): IPv6 డివైస్ నియంత్రణ, డైనమిక్ అడ్రెస్/రూటింగ్ మార్పులు, `TunQueue` & `Vnet` అసింక్ కౌంట్రాక్టు.
- [itun_pkt](https://crates.io/crates/itun_pkt): జీరో-క్లీర్డ్ సింగిల్-కోర్ `PktPool` (డిఫాల్ట్ 128 బైట్ హెడ్ రిజర్వ్ & 32 బైట్ టెయిల్ రిజర్వ్), IPv6 పార్సింగ్ ఫిల్టర్, RFC 1071 చెక్‌సమ్ & GRO/GSO ఇంజిన్.
- [itun_linux](https://crates.io/crates/itun_linux): `IFF_MULTI_QUEUE` ప్రతి-కోర్ స్వతంత్ర క్యూలు, `IFF_VNET_HDR` TCP/UDP GSO/GRO ఆఫ్‌లోడ్, `AF_NETLINK` నియంత్రణ & `IFA_F_NODAD`.
- [itun_mac](https://crates.io/crates/itun_mac): `utun` & `recvmsg_x` / `sendmsg_x` బ్యాచ్ వీక్టర్ TX/RX, BSD `ioctl` / `PF_ROUTE`.
- [itun_win](https://crates.io/crates/itun_win): Wintun షేర్డ్ మెమరీ రింగ్ ద్వారా IOCP వేచిచూపు ప్యాకెట్లు, IP Helper `DadTransmits = 0` కాన్ఫిగ్.
- [itun_mock](https://crates.io/crates/itun_mock): ప్రైవిలేజ్-రహిత డిటీర్మినిస్టిక్ బై-డైరెక్షనల్ సిమ్యులేటెడ్ NIC.
- [itun_mux](https://crates.io/crates/itun_mux): ప్రెఫిక్స్ ఓవర్‌లాప్ వాలిడేషన్ టేబుల్, కనిష్ట కంట్రోల్ డిఫెరెన్స్ & సింగిల్-కోర్ ఫ్లో-కేష్ డివైడర్ (డిఫాల్ట్‌గా `mux` ఫీచర్‌తో ప్రేరేపితం).
- [elev](https://crates.io/crates/elev) / [hotup](https://crates.io/crates/hotup): ప్లాట్‌ఫారం-పాత్రం ప్రైవిలేజ్-ఎలివేషన్ & సిస్టమ్ సర్వీసులు, డైనమిక్ లైబ్రరీలు & ఎగ్జిక్యూటబుల్స్ హట్-అప్‌గ్రేడ్ సర్వైలన్స్ & పాత వెర్షన్ అసింక్ రీకోవరీ (`hot` ఫీచర్‌తో ప్రేరేపితం).

ప్లాట్‌ఫారం బ్యాక్‌ఎండ్‌ను కంపైల్-టైమ్ అలీయాస్‌లు `PlatCtl`, `PlatQueue`, `open_plat` ద్వారా ఎంచుకుంటాయి; ప్యాక్‌పాత్ & కంట్రోల్ పాత్‌లలో `dyn` డిస్‌పాట్చింగ్ లేదు.

## hio తో సంబంధం

రన్‌టైమ్, ఛానెల్స్ & సిగ్నల్ ప్రాససింగ్ [hio](https://atomgit.com/net3/hio) కు టూన్ చేయబడింది; ప్యాక్-బ్లాక్ అలోకేషన్ [hio_buf](https://crates.io/crates/hio_buf) కు టూన్ చేయబడింది.

ఈ crate hio యొక్క `chan` & `signal` ఫీచర్‌లను ప్రేరేపిస్తుంది:

- `CtlHandle`, `hio::chan` యొక్క లాక్-ఫ్రీ MPMC ఛానెల్ & వన్-షాట్ అక్నాలిడ్జ్‌మెంట్ యూనిట్‌ను ఉపయోగించి, కంట్రోల్ కమాండ్‌లను ఏ కోర్‌ నుంచైనా డివైస్ కోర్‌కు పంపుతుంది.
- `stop::ctrl_c`, `hio::signal` యొక్క వన్-షాట్ షట్‌డౌన్ వాచర్‌ను ఉపయోగిస్తుంది; ప్రాసెస్ సిగ్నల్ బ్యాక్‌ఎండ్‌తో ఒకే లాచ్‌ను షేర్ చేస్తుంది.

ప్రతి ప్లాట్‌ఫారం బ్యాక్‌ఎండ్ తన `watch` ఫీచర్‌ను ప్రేరేపించుకుని, `hio::watch::wait_raw_fd` ద్వారా TUN డిస్క్రిప్టర్, కంట్రోల్ సాకెట్ లేదా Wintun ఈవెంట్ రెడీ అవ్వాలని వేచిచూస్తుంది; ఇంబోసింగ్ పాలింగ్ లేదు.

బిజినెస్ కోడ్ `itun` ని మాత్రమే డిపెండ్ చేస్తుంది; hio ప్లాట్‌ఫారం డ్రైవర్‌ను నేరుగా ఎంచుకోవడం లేదా కాన్ఫిగర్ చేయడం అవసరం లేదు.

## రన్ మోడ్

`run_pinned` కు `&TunCfg` & ఇండెక్స్‌తో వర్చువల్ నెట్‌వర్క్ సృష్టించే క్లోజర్ అందించబడుతుంది; `serve_local` కు ఇప్పటికే ఓపెన్ చేయబడిన క్యూ, కంట్రోల్ ప్లేన్, ప్యాక్‌పూల్ & ఒక వర్చువల్ నెట్‌వర్క్ అందించబడుతుంది.

### `serve_local`

ప్రస్తుత థ్రెడ్ ఒక క్యూను ఎక్స్‌క్లూసివ్‌గా ఖాతాగొంటుంది; TX & RX ఒకే లూప్‌లో ఇంటర్‌లివ్ చేయబడతాయి. సింగిల్-కోర్ ఫార్వార్డింగ్, టెస్టింగ్ లేదా కాలర్ థ్రెడ్‌లను స్వయంగా నిర్వహించే స్cenarios కోసం అనుకూలం.

కంట్రోల్ ఛానెల్ ఒకే కోర్‌పై కంకరెంట్‌గా డ్రైవ్ చేయబడుతుంది; కాబట్టి లోకల్ లేదా క్రాస్-కోర్ సబ్‌మిషన్ కమాండ్‌లు కంట్రోల్ కోర్‌ను వెయకేఫ్ చేయగలవు; టైమ్డ్ పాలింగ్ పై ఆధారపడదు.

### `run_pinned`

`queue_cnt` ప్రకారం కోర్‌లకు బైండ్ చేసి రన్ చేస్తుంది. ప్రతి కోర్ వర్చువల్ నెట్‌వర్క్‌ను క్లోజర్ ఇండెక్స్‌తో సృష్టించుతుంది; క్లోజర్ రెండు సార్లు పిలువబడుతుంది: డివైస్ ఓపెన్ చేయడానికి ముందు `Vnet::spec` ని మాత్రమే చదువుతుంది (అడాప్ట్ చేయలేని జియోమట్రీని రిజెక్ట్ చేయడానికి), తర్వాత ఆ కోర్‌పై వాస్తవ రన్నింగ్ ఇన్‌స్టెన్స్‌ను సృష్టించుతుంది. కన్‌స్ట్రక్టర్ ఎక్స్‌క్లూసివ్ రీసోర్స్‌లను అక్రమించకూడదు, ఎందుకంటే ప్రోబ్ ఇన్‌స్టెన్స్ వెంటనే డిస్పాస్ అవుతుంది.

క్యూల సంఖ్య & కోర్ల సంఖ్య మధ్య సంబంధం:

- బ్యాక్‌ఎండ్ రిటర్న్ చేసిన క్యూల సంఖ్య కోర్ల సంఖ్యకు సమానంగా ఉన్నప్పుడు, ప్రతి కోర్ ఒక క్యూను ఎక్స్‌క్లూసివ్‌గా ఖాతాగొని డివైస్‌ను నేరుగా డ్రైవ్ చేస్తుంది.
- బ్యాక్‌ఎండ్ ఒక క్యూ మాత్రమే ఎక్స్‌పోజ్ చేసినప్పుడు (`utun`, Wintun), కోర్ 0 డివైస్‌ను ఖాతాగొని, ఫ్లో హ్యాష్ ప్రకారం ప్యాకెట్‌లను మిగిలిన కోర్లకు ఫాన్-అవుట్ చేస్తుంది.
- క్యూల సంఖ్య కోర్ల సంఖ్యకు సమానం కాదని 1 కూడా కాదని (0, లేదా 1 కంటే ఎక్కువ కానీ కోర్ల సంఖ్యకు సమానం కాదు) బ్యాక్‌ఎండ్ సపోర్ట్ లేదు అని considering చేసి, నేరుగా ఎర్రర్ వేస్తుంది; మిగిలిన క్యూలను అనవసరంగా అనేక కోర్లకు విభజించదు.

ఫాన్-అవుట్ రూటింగ్ కీ ఏక్స్‌సింగుల్-డైరెక్షన్ 5-tuple హ్యాష్; ఒకే కనెక్షన్ రెండు దిశలు వేరు కోర్లకు పడుతాయి; కాబట్టి ప్రతి-ఫ్లో స్టేట్‌ను దిశ ప్రకారం వేరుచేయాలి.

ఫాన్-అవుట్ లింక్ ఛానెల్ ఫుల్ అయినప్పుడు NIC డ్రాప్‌గా handling చేస్తుంది; కంట్రోల్ కోర్‌ను బ్లాక్ చేయదు. అప్‌స్ట్రీమ్ రిప్లై ప్రతి బ్యాచ్‌లో గరిష్టంగా ~`64 - 64/(కోర్ల సంఖ్య+1)` వినియోగిస్తుంది; ఈ కోర్ యొక్క స్వ-అవుట్‌గోకి స్థలం ఇస్తుంది.

డైరెక్ట్-కన్నెక్ట్, ఫాన్-అవుట్ ఓనర్ & వర్కింగ్ కోర్ల అవుట్‌గోలు RX/డౌన్‌స్ట్రీమ్‌తో కంకరెంట్‌గా పాల్ చేయబడతాయి: `poll_tun_tx` పొడవునా `Pending` అయినా RX & షట్‌డౌన్ రెస్‌పాండ్ కలుగజేయగలదు; ఇది క్యాన్సలబుల్ అయ్యేలా ఉండాలి. `Ok(0)` రిటర్న్ అయిన తర్వాత, మరొక RX, రిప్లై లేదా డౌన్‌స్ట్రీమ్ ఈవెంట్ వరకు పాలింగ్ తిరిగి ప్రారంభించబడదు.

### జియోమట్రీ వాలిడేషన్

RX బఫర్ జియోమట్రీని `TunCfg` నిర్ణయిస్తుంది; `Vnet::spec` తక్కువ మాత్రమే అడిగే హక్కు ఉంటుంది. హెడ్ రిజర్వ్, టెయిల్ రిజర్వ్ లేదా MTU కాన్ఫిగర్డ్ విలువను అతివిస్తే, `run_pinned` డివైస్ ఓపెన్ చేయడానికి ముందే ఆ నెట్‌వర్క్‌ను రిజెక్ట్ చేస్తుంది; ప్రామిస్ చేసిన దానికంటే నార్రో బ్లాక్‌ను దానికి అందించదు.

`serve_local` `TunCfg` కి యాక్సెస్ చేయలేదు; ఈ పోలికకు కాలర్ బాధ్యతవహిస్తుంది.

### షట్‌డౌన్ & ఎర్రర్లు

ఏ కోర్ పూర్తి అయినా (ఎర్రర్ లేదా స్టాప్), మిగిలిన కోర్లకు స్టాప్ బ్రాడ్‌కాస్ట్ చేయబడుతుంది; డైరెక్ట్-కన్నెక్ట్ & ఫాన్-అవుట్ ప్రవర్తన ఏకీభవించినది.

అన్నీ పూర్తయిన తర్వాత, కనిష్ట ఇండెక్స్ ఫెయిల్డ్ కోర్ ఎర్రర్‌ను రిటర్న్ చేస్తుంది; క్రాన్లాజికల్‌గా మొదటిది కాదు. `Closed` బాక్‌స్టాప్ మాత్రమే; వాస్తవ ఎర్రర్ ఉంటే వాస్తవ ఎర్రర్‌ను రిటర్న్ చేస్తుంది.

`run_pinned` స్వయంగా స్టాప్ పారామితిని కలిగి ఉండదు; స్టాప్ సోర్ ఎప్పటికీ కంప్లీట్ అవదు; కాబట్టి ఎర్రర్‌తో మాత్రమే ముగుస్తుంది. క్లీన్ షట్‌డౌన్ కోసం `run_pinned_with_stop` ఉపయోగించండి; పూర్తయిన తర్వాత ప్రతి కోర్ నార్మల్ `on_detach` ద్వారా వెళ్లి `Ok(())` రిటర్న్ చేస్తుంది.

## గ్రేషియస్ షట్‌డౌన్

`run_pinned_with_stop` ఒక స్టాప్ ఫ్యాక్టరీని అందుకుంటుంది. ఫ్యాక్టరీ ప్రతి కోర్‌కు ఒకసారి పిలువబడుతుంది; కానీ **ఏదైనా** ఒక future కంప్లీట్ అవ్వగానే, రన్నర్ మిగిలిన కోర్లకు స్టాప్ ఈవెంట్‌ను బ్రాడ్‌కాస్ట్ చేస్తుంది. `Notify::notify_one` యొక్క స్టోర్డ్ పెర్మిట్ "ఇంకా పాల్ అనని" విండోను కవర్ చేయడానికి సరిపోతుంది; `notify_waiters` వేచిచూపేవారు లేనప్పుడు ఈవెంట్‌ను కోల్పోతుంది.

`itun::stop::ctrl_c` మొదటి Ctrl+C వద్ద కంప్లీట్ అవుతుంది; Unix వద్ద `SIGTERM` కి కూడా రెస్‌పాండ్ చేస్తుంది. ఇది hio రన్‌టైమ్ లోపలి మొదటి పాల్ వద్ద మాత్రమే అర్మ్ అవుతుంది; సిగ్నల్ అర్మ్ చేయలేని బ్యాక్‌ఎండ్ future ని ఎప్పటికీ హంగ్ చేసి, డివైస్ నడకను నిర్భరిస్తుంది; సిగ్నల్ ఇన్ఫ్రా స్ట్రక్చర్ లేకపోతే స్లెంట్ షట్‌డౌన్‌కు మార్చదు.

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
  // ఫ్యాక్టరీ ప్రతి కోర్‌కు ఒకసారి పిలువబడుతుంది; ఏ future కంప్లీట్ అవ్వగానే అన్ని కోర్లు స్టాప్ అవుతాయి.
  run_pinned_with_stop(&cfg, Placement::default(), ctrl_c, |_core| Idle)
}
```

కంట్రోల్ ప్లేన్ కంట్రోల్ హ్యాండ్ల్ పోయిన కోర్‌పై మాత్రమే ఉంటుంది. ఆ కోర్ మిగిలిన కోర్ల `on_detach` ముగిసే వరకు కమాండ్‌లు ప్రాసెస్ చేస్తుంది; వేచిచూపు పోర్ట్ క్లోజ్‌కు 5 సెకన్లు లిమిట్; కాబట్టి ప్రతి కోర్ దాని detach లో అడ్రెస్‌లు & రూటింగ్ క్లీన్-అప్ చేయగలదు. కానీ కాల్ రిటర్న్ మిగిలిన కోర్ల futures ముగుసేదానిపై ఆధారపడి ఉంటుంది; నెట్‌వర్క్ స్వయంగా ఎప్పుడూ రిటర్న్ చేయకపోతే ఫోర్స్-క్యాన్సల్ చేయబడదు.

`serve_local` కూడా `stop` future ని అందుకుంటుంది. పూర్తి లోకల్ మోక్ షట్‌డౌన్ ఉదాహరణ కోసం `examples/ctrl_c.rs` చూడండి.

రెండరింగ్ లూప్ లో పాల్ చేయాలి కానీ future ని వేచిచూడకూడదు అయితే, [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c) యొక్క `CtrlC` లాచ్‌ను ఉపయోగించండి:

```rust
use hio_ctrl_c::CtrlC;

fn render_loop() {
  let sig = CtrlC::new();
  // hio రన్‌టైమ్ లో Ctrl+C & Unix SIGTERM ని అర్మ్ చేస్తుంది.
  if !sig.watch_shutdown() {
    // ప్రస్తుత థ్రెడ్ hio రన్‌టైమ్ లో లేదు; సిగ్నల్ అర్మ్ కాలేదు.
    return;
  }
  loop {
    // ఒక ఫ్రేమ్ రెండర్ చేస్తుంది; ప్రతి ఫ్రేమ్‌లో ఒకసారి అటామిక్ రీడ్ మాత్రమే, future సృష్టించదు.
    if sig.hit() {
      break;
    }
  }
}
```

`itun::stop::ctrl_c` & `hio_ctrl_c` ఒకే సిగ్నల్ బ్యాక్‌ఎండ్‌ను షేర్ చేస్తాయి. `watch` / `watch_shutdown` పిలవకపోతే, లాచ్ పోసుకోవడం స్వయంగా ప్రాసెస్ హ్యాండ్లర్‌ను ఇన్‌స్టాల్ చేయదు; గ్లోబల్ సైడ్‌ఎఫెక్ట్లు ఏవి అయిపోవు.

## డైనమిక్ కంట్రోల్

ప్రతి ఎంట్రీపాయింట్ క్లోనబుల్ `CtlHandle` ని వర్చువల్ నెట్‌వర్క్‌కు అందిస్తుంది. డౌన్‌స్ట్రీమ్ టాస్క్‌లు డివైస్ రన్నాల్లో ఉన్నప్పుడు వర్చువల్ IPv6 అడ్రెస్‌లు & రూటింగ్‌లను జోడించడం/తీసివేత, లేదా MTU అజ్జస్ట్ చేయగలవు.

హ్యాండ్ల్ ఒక కమాండ్‌ను సబ్‌మిట్ చేసి కంట్రోల్ కోర్ అప్లై చేయేదాకా వేచిచూస్తుంది: అంతా లాక్-ఫ్రీ, కమాండ్ మూవ్ అవుతుంది కాపీ కాదు, క్యూ ఎక్స్‌పాండ్ అయినప్పుడు మాత్రమే అలకేట్ అవుతుంది.

- ముగిసిన రన్ కోసం సృష్టించిన హ్యాండ్ల్ వెంటనే `Closed` రిటర్న్ చేస్తుంది.
- కంట్రోల్ సర్వీస్‌ను హోల్డ్ చేసే రన్నర్ ఇంకా లేనప్పుడు సృష్టించిన హ్యాండ్ల్ ముందు రన్ వరకు వేచిచూస్తుంది; ఎందుకంటే కంట్రోల్ కోర్ ఉనికిలో ఉండి కమాండ్‌లను ప్రాసెస్ చేసేది ఆ సమయం.
- కంట్రోల్ సర్వీస్ రన్ ముగిసినప్పుడు ప్రస్తుత జనరేషన్‌ను క్లోజ్ చేసి ఖాళీ కొత్త జనరేషన్‌ను ఓపెన్ చేస్తుంది; కాబట్టి రేస్‌లో ఆలస్యంగా వచ్చిన సబ్‌మిషన్‌కు `Closed` వస్తుంది; ఎప్పటికీ రిస్పాండ్ లేదు.

## ఉపయోగ డెమో

### కస్టమ్ వర్చువల్ నెట్‌వర్క్ & డైనమిక్ కంట్రోల్

`Vnet` అంప్లమెంటేషన్ ద్వారా కర్నల్ నుండి వచ్చే IPv6 ప్యాకెట్‌లను ప్రాసెస్ చేయండి; `CtlSink` ద్వారా రన్‌టైమ్‌లో అడ్రెస్‌లు, రూటింగ్‌లను జోడించడం/తీసివేత లేదా MTU అజ్జస్ట్ చేయండి:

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
    // మౌంట్ వద్ద ఇనిషియల్ వర్చువల్ IPv6 అడ్రెస్ రాయండి.
    ctl.add_addr(self.init_addr).await
  }

  async fn on_tun_rx(&mut self, batch: &mut PktBatch, ctl: &C) -> TunResult<()> {
    while let Some(mut pkt) = batch.pop() {
      // రిజర్వ్డ్ టెయిల్‌లో ఇన్-ప్లేస్‌గా ఎన్‌క్యాప్సులేషన్ మార్కర్ జోడించండి; పేలోడ్ డేటాను మూవ్ చేయాల్సిన అవసరం లేదు.
      if let Some(tail) = pkt.spare_tail_mut(TAG.len()) {
        tail.copy_from_slice(&TAG);
        pkt.push_tail(TAG.len());
      }
      self.pending_li.push(pkt);
    }
    // మొదటి ప్యాక్ వద్ద ఒకసారి అడ్రెస్, రూటింగ్ జోడించి MTU అజ్జస్ట్ చేయండి; తర్వాత బ్యాచ్‌లలో సిస్టమ్ కాల్స్ పునరావృతం కావు.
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

పూర్తి రన్నబుల్ ఉదాహరణ కోసం `examples/echo_mock.rs` చూడండి.

### లోకల్ రన్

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

`MockTunPair` `itun::mock` లో ఉంది; crate రూట్‌లో రీ-ఎక్స్‌పోర్ట్ చేయలేదు; `CtlServer`, `serve_local`, `run_pinned_with_stop` లను నేరుగా `itun` రూట్ నుండి ఇంపోర్ట్ చేయవచ్చు.

### మల్టీ వర్చువల్ నెట్‌వర్క్‌లు ఒకే NIC షేర్ చేసుకున్న మల్టీప్లెక్సింగ్

డిఫాల్ట్‌గా ఎనబుల్‌ చేయబడిన `mux` మోడ్యూల్ `ClaimTable` ద్వారా ప్రెఫిక్స్ ఓవర్‌లాప్ వాలిడేట్ చేసి కనిష్ట కంట్రోల్ డిఫెరెన్స్‌లను డిస్ట్రిబ్యూట్ చేస్తుంది; `MuxRouter` ద్వారా ఫ్లో కేష్ ప్రకారం అనువర్తన వర్చువల్ నెట్‌వర్క్‌కు రూట్ చేస్తుంది:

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
  // మూడో పారామితి డివైస్ యొక్క స్వ-MTU: చివరిగా MTU ప్రకటించిన నెట్‌వర్క్ వదిలిపోయినప్పుడు దాంతో రెస్టోర్ చేస్తుంది.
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

పూర్తి ఉదాహరణ కోసం `examples/mux_demo.rs` చూడండి.

## ఇంటర్‌ఫేస్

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

ప్రస్తుత కోర్‌పై ఒక క్యూ & ఒక వర్చువల్ నెట్‌వర్క్‌ను డ్రైవ్ చేస్తుంది. ముందుగా `Vnet::spec` పూల్ బ్లాక్‌లతో అడాప్ట్ అవుతుందో వాలిడేట్ చేసి, తర్వాత నెట్‌వర్క్ మౌంట్ చేసి, TX & RX ఇంటర్‌లివ్ చేసి, స్టాప్ లేదా ఎర్రర్ తర్వాత `on_detach` అప్లీ చేస్తుంది. లూప్ ఫెయిల్యూర్ ముందుగా రిపోర్ట్ అవుతుంది; లేకపోతే యూన్‌మౌంట్ ఫెయిల్యూర్ రిపోర్ట్ అవుతుంది.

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

`queue_cnt` ప్రకారం కోర్‌లకు బైండ్ చేసి రన్ చేస్తుంది, ప్రతి కోర్‌కు ఒక వర్చువల్ నెట్‌వర్క్. `Placement` CPU ని ఎంచుకుంటుంది; డిఫాల్ట్‌గా ఫిజికల్ పర్‌ఫార్మెన్స్ కోర్లకు ప్రాధాన్యత. స్టాప్ సోర్ లేనిప్పుడు, డివైస్ ఎర్రర్ లేదా ఫాన్-అవుట్ వర్కింగ్ కోర్ ముగిసినప్పుడు మాత్రమే రిటర్న్ అవుతుంది.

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

`run_pinned` తో సమానం, కానీ ప్రతి కోర్‌కు ఒక స్టాప్ future దొరుకుతుంది; ఏదైనా ఒకటి కంప్లీట్ అవ్వగానే స్టాప్ బ్రాడ్‌కాస్ట్ అవుతుంది & `Ok(())` తో ముగుస్తుంది. కోర్ల సంఖ్య, టోపాలజీ & జియోమట్రీలు డివైస్ ఓపెన్ చేయడానికి ముందు ఛెక్ చేయబడతాయి.

### `CtlServer::new`

ఇప్పటికే ఓపెన్ చేయబడిన సింక్ డివైస్ కంట్రోల్ హ్యాండ్ల్‌ను వ్రాప్ చేస్తుంది. ప్రతి డివైస్ కోర్‌కు ఒకే సర్వీస్ ఇన్‌స్టెన్స్ మాత్రమే ఉండాలి.

### `CtlServer::handle`

ప్రస్తుత కంట్రోల్ జనరేషన్‌కు పాయింట్ చేసే `CtlHandle` సృష్టిస్తుంది. రన్ ముగిసిన తర్వాత ఆ హ్యాండ్ల్ కమాండ్ సబ్‌మిట్ చేస్తే `Closed` వస్తుంది; రన్ మొదలయ్యే ముందు సృష్టించిన హ్యాండ్ల్ ముందు రన్ వరకు వేచిచూస్తుంది.

### `CtlServer::ctl`

సర్వీస్ పోయిన సింక్ డివైస్ హ్యాండ్ల్‌ను బ్రూ యోగ్ చేస్తుంది; రన్ ముందు కాన్ఫిగ్ లేదా రన్ తర్వాత రీడ్-బ్యాక్ కోసం ఉపయోగించవచ్చు.

### `CtlHandle`

`CtlSink` అంప్లమెంటేషన్, `'static + Send + Sync + Clone`. `submit` `CtlCmd` ని లాక్-ఫ్రీ క్యూలో పంపి, కంట్రోల్ కోర్ అప్లై చేసిన తర్వాత కంప్లీట్ అవుతుంది; అడ్రెస్, రూటింగ్ & MTU కోసం క్విక్ మెథోడ్‌లు `CtlSink` ద్వారా అందుబాటులో ఉన్నాయి.

### `stop::ctrl_c`

మొదటి Ctrl+C కి వేచిచూస్తుంది, Unix వద్ద `SIGTERM` కి కూడా వేచిచూస్తుంది. `run_pinned_with_stop` యొక్క ఫ్యాక్టరీగా లేదా `serve_local` యొక్క స్టాప్ future గా ఉపయోగించండి. సిగ్నల్ బ్యాక్‌ఎండ్ అందుబాటులో లేనప్పుడు ఎప్పటికీ హంగ్ అవుతుంది.

### `open_plat`

టార్గెట్ ప్లాట్‌ఫారం ప్రకారం డివైస్ ఓపెన్ చేసి `(PlatCtl, Vec<PlatQueue>)` రిటర్న్ చేస్తుంది. Linux ఇంటర్‌ఫేస్‌ను అప్ చేస్తుంది; macOS ముందుగా క్యూలు ఓపెన్ చేసి, దాని నేమ్ ద్వారా కంట్రోల్ ప్లేన్‌ను స్థాపిస్తుంది; Windows Wintun యాడాప్టర్ & సెషన్‌ను ఓపెన్ లేదా క్రియేట్ చేస్తుంది.

### `PlatCtl` / `PlatQueue`

కంపైల్-టైమ్‌లో ఎంచుకోబడిన ప్లాట్‌ఫారం కంట్రోల్ హ్యాండ్ల్ & క్యూ టైపులు: Linux `LinuxTunCtl` / `LinuxTunQueue`, macOS `MacTunCtl` / `MacTunQueue`, Windows `WinTunCtl` / `WinTunQueue`. ఇవి వరుసగా `TunCtl` & `TunQueue<Batch = PktBatch>` ని అంప్లమెంట్ చేస్తాయి.

### `Error`

ఫాసేడ్-లెవెల్ ఎర్రర్లు: `Tun(TunError)` కంట్రాక్ట్ ఫార్వర్డింగ్ ఫెయిల్యూర్, `Io(std::io::Error)` రన్‌టైమ్ లేదా డివైస్ OS ఫెయిల్యూర్ ఫార్వర్డింగ్.

### `Result`

`Result<T>` అనేది `std::result::Result<T, Error>` యొక్క అలీయాస్; `serve_local`, `run_pinned` & `run_pinned_with_stop` దీన్ని ఉపయోగిస్తాయి.

## ఆప్షనల్ ఫీచర్లు

- `mux` (డిఫాల్ట్): `itun_mux` ని `itun::mux` గా రీ-ఎక్స్‌పోర్ట్ చేస్తుంది; ఒక NIC ద్వారా అనేక వర్చువల్ నెట్‌వర్క్‌లను మోయడానికి.
- `mock`: `itun_mock` ని `itun::mock` గా రీ-ఎక్స్‌పోర్ట్ చేస్తుంది; ప్రైవిలేజ్-రహిత టెస్టింగ్ డివైస్ అందిస్తుంది. `MockTunPair` ఇక్కడి నుండి మాత్రమే ఇంపోర్ట్ చేయవచ్చు.
- `hot`: `elev` ని అసలులా రీ-ఎక్స్‌పోర్ట్ చేస్తుంది; `hotup` ని `itun::hot` గా, `hotup::abi` ని `itun::abi` గా రీ-ఎక్స్‌పోర్ట్ చేస్తుంది; ప్రైవిలేజ్ ఎలివేషన్, సిస్టమ్ సర్వీసులు, డైనమిక్ లైబ్రరీలు & ఎగ్జిక్యూటబుల్స్ హట్-అప్‌గ్రేడ్ కోసం.
- `full`: `mux`, `hot` & `mock` లను ఒకేసారి ఎనబుల్ చేస్తుంది.

## పనితీర మూల్యాంకనం వివరాలు

${ ./bench/detail.md }
