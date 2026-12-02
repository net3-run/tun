# itun_mac

macOS `utun` kutuma na kupokea pakiti kwa kundi kwa vektari na kiundo cha kudhibiti cha BSD cha asili.

Kwa kutumia wito mmoja wa mfumo wa XNU `recvmsg_x` / `sendmsg_x`, husafirisha pakiti za hadi 64, na kwa vipande viwili vya `iovec` kugeuzesha kichwa cha familia ya protokoli cha baibu 4 na mzigo wa IPv6; njia ya kupokea haihamishi wala hainakili mzigo.

Upande wa kudhibiti hutumia moja kwa moja `ioctl` ya BSD na utoaji wa `PF_ROUTE`, bila kuanzisha mchakato wa `ifconfig` au `route`.

## Uthibitishaji wa Utendaji

${ ./bench.md }

## Uwezo Mkuu

### Kutuma na Kupokea kwa Kundi

Soketi ya kudhibiti moja ya `utun` ni msongamano mmoja, bila kuhusisha idadi ya misongamano iliyowekwa; wakati unahitaji viini vingi, kiwango cha juu hufanya fan-out ya flow hash kwenye msongamano mmoja.

`MacTunQueue` inavuta alama za faragha `recvmsg_x` na `sendmsg_x` wakati inafunguliwa:

- Wakati alama zinapatikana, wito mmoja husafirisha pakiti za hadi 64.
- Wakati sandbox inaficha alama, inarudi kwa `recvmsg` / `sendmsg` mmoja kwa kila pakiti。

Sehemu ya kupokea inajitolea kundi la kumbukumbu kwanza, iovec ya pili inaonyana moja kwa moja kwenye mzigo wa pakiti, na ya kwanza inaonyana kwenye eneo la scratch la familia ya protokoli la baibu 4. Kitanzi kinatuma urefu halisi tu baada ya kuandika, hakuna nakili, hakuna kusaga.

Uhumishiji wa kila sehemu unarejesha alama ya familia ya IPv6, kisha hutumia vipande viwili vya iovec kutuma; mzunguko mmoja wa kupokea unatafika kwenye sehemu hizi za scratch, kwa hivyo kila usafirishaji hujijiriki kuanza.

Msongamano wa tupu husimama kupitia kutarajiwa la kqueue ya `hio`; msongamano ambao umepokea pakiti mara moja hufanya majaribio ya mara kwa mara kwanza kabla ya kusimama. Bado `hio` haijapata muda, inarudisha `NotSupported`.

Urefu wa fremu ambayo sehemu ya kupokea inaweza kufunga hutamua na kundi la kumbukumbu kwa kutoa sehemu ya kichwa na mwisho; kwa hivyo `mtu_bound` inaweza kuwa ndogo kuliko ukubwa wa kundi; fremu zilizozidi mipaka hazichukuli.

### Upande wa Kudhibiti

`MacTunCtl` inasimamia kuwasilisha na kuzima interfesi, MTU, anwani za IPv6 na utoaji wa njia:

- Alama za interfesi na MTU hutumia `SIOCGIFFLAGS` / `SIOCSIFMTU`.
- Anwani hutumia `SIOCAIFADDR_IN6` / `SIOCDIFADDR_IN6`, na kuongezwa kwa `IN6_IFF_NODAD`.
- Utoaji wa njia hutumia soketi ya `PF_ROUTE` kupitia `RTM_ADD` / `RTM_DELETE`.

Kubadilisha prefix ya anwani kunafuta muundo wa zamani kwanza kisha kuongeza, kwa sababu Darwin inakubali alias ya pili lakini inahifadhi mask ya zamani. Kufuta anwani hakubadili mstari wa njia ya kitanzi, unafuta tu chanzo kinachoshikiliza kwenye picha; kitanzi kitabakiza mstari huo na kulipendekeza mfumo kuchagua chanzo kingine, kuandika tena kunaweza kubadilisha njia hiyo.

Wakati prefix ya anwani inabadilishwa, njia zinazosikiliza huchukuliwa kwanza, na anwani yarejea kisha njia hurejeshiwa:

- Kufuta kimewashwa: picha inabadilishwa kuwa muundo usio na chanzo.
- Kufuta kimefanikiwa lakini kurejesha kwa chanzo kimeshaisha: inajaribu kurejesha njia isiyo na chanzo ili kuepuka shimo giza la mahali; iki hata kiendeleo hicho kimewashwa, kisha tu ingizo linatolewa kwenye picha.

Picha ya njia inahifadhi ingizo moja kwa kila prefix ya mahali, kwa sababu soketi ya njia inalinganisha mahali na mask. Ongezo linakutana na `EEXIST` linamaanisha njia tayari ina prefix hiyo, lakini hakina uhakiki kwamba ilibuniwa na kiashiria hiki, kwa hivyo hakiandikishi kwenye picha; kufuta hufanya tu mahali yaliyohifadhiwa kwenye picha, ili kuepuka kufuta njia za mwenyewe wa mizunguko.

## Matumizi

`utun` inatolewa jina la kitanzi, kwa hivyo kwanza fungua msongamano kupata jina, kisha peana jina, MTU na ukubwa wa juu ambao msongamano unaweza kubeba kwenye upande wa kudhibiti:

```rust
use itun_mac::{MacTunCtl, MacTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(MacTunCtl, MacTunQueue), Box<dyn std::error::Error>> {
  let queue = MacTunQueue::open(cfg)?;
  // Upande wa kudhibiti hufanya MTU kwanza na kuwasha interfesi.
  let mut ctl = MacTunCtl::open(queue.name(), cfg.mtu, queue.mtu_bound())?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue))
}
```

Kutuma na kupokea ni sawa na viundo vya kudhibiti vingine:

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

## Haki

Kuanzisha soketi ya kudhibiti ya `utun`, kubadilisha alama za interfesi na MTU, kuongeza na kufuta anwani na njia zote zinahitaji haki za root.

Iki haki hazitoshi, makosa yanageuzishwa kama `TunError::PermissionDenied`. crate haipandishi haki yake; iki inahitaji kufanya kazi kama huduma ya mfumo au kupandisha haki, inaweza kutumia sifa ya `hot` ya `itun` pamoja na [elev](https://crates.io/crates/elev).

## Interfesi

### `MacTunQueue::open`

Kufungua msongamano wa `utun` kwa `TunCfg`. Jina tupu au `utun` kunaruhusu kitanzi kutolea jina, `utun<N>` huhitaji jina maalum. Muundo usio sahihi, jiometri ya kupokea isiyoungani kwenye kundi la kumbukumbu au kushindwa kwa usanifishaji wa soketi hurudisha makosa; kushindwa kwa urekebishaji wa kumbukumbu hukubalishwa bila kuathiri kufungua.

### `MacTunQueue::name`

Inarudisha jina la interfesi lililotolewa na kitanzi.

### `MacTunQueue::mtu_bound`

Inarudisha MTU ya juu inayoweza kupokelewa kwa kundi la kumbukumbu la sasa baada ya kutoa sehemu。Upande wa kudhibiti unatumia kukuza MTU ambayo ingefutwa wakati wa kupokea。

### `MacTunCtl::open`

Kufungua upande wa kudhibiti, kufanya MTU na kuwasha interfesi。`max_mtu` mara nyingi hutumwa kwa `queue.mtu_bound()`；MTU chini ya kiwango cha chini cha IPv6 inarudisha `InvalidMtu`, juu ya kilele inarudisha `NoSpace`。

### Uendeshaji wa `TunCtl` wa `MacTunCtl`

Inatoa `name`, `if_idx`, `mtu`, `set_mtu`, kuongeza na kufuta anwani na njia na kusoma tena. Kufuta anwani na njia zote ni idempotent; njia zinalinganisha kwa mahali.

## Vitengezo

- [itun_trait](https://crates.io/crates/itun_trait): msongamano, upande wa kudhibiti na aina za anwani.
- [itun_pkt](https://crates.io/crates/itun_pkt): kundi la kumbukumbu, uchambuzi wa IPv6, jumla ya ukaguzi na muingizi.
- [hio](https://atomgit.com/net3/hio): sifa ya `watch` inayotoa kutarajiwa la kqueue.
- [libc](https://crates.io/crates/libc): soketi za kudhibiti za Darwin, ioctl na utoaji wa njia.

## Mtaala wa Uthibitishaji wa Utendaji

${ ./bench/detail.md }
