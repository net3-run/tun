# itun_trait

පිරිසිදු IPv6 අතථ්‍ය ජාල කාඩ්පතක දත්ත තලය සහ පාලන තලය අතර ගිවිසුම් ස්ථරය.

වේදිකා පසුතල, packet processing engine සහ ඉහළ තලයේ අතථ්‍ය ජාලය යන සියල්ල මෙහි අර්ථ දක්වා ඇති වර්ග සහ trait මත පමණක් රඳා පවතී; එබැවින් සෑම ස්ථරයක්ම එක් වරක් පමණක් ක්‍රියාත්මක කළ යුතු අතර, යටින් ඇත්තේ Linux TUN, macOS `utun`, Wintun හෝ memory mock device එකක්ද යන්න දැනගැනීම අවශ්‍ය නොවේ.

මෙම crate එක device, buffer හෝ runtime එකක් නොදරයි; අතථ්‍ය ජාලය peer වෙත ලිපිනකරණය කරන ආකාරයද නියම නොකරයි.

සියලුම async method `අමු `impl Future` එකක් return කරන අතර, පැහැදිලි `use<..>` capture list එකක් සහිතය; `dyn`, boxed future හෝ `Send` constraint නොමැත: runtime එක thread එකකට core එකක් තනිව භාවිත කරන බැවින් future එකට සම්පූර්ණ කාලය තුළ `!Send` borrow එකක් දරාගත හැක.

## මූලික හැකියාවන්

### ශුන්‍ය-පිටපත් packet සහ batch

`TunPkt` එක payload ඉදිරියෙන් සහ පසුපසින් ලියහැකි ඉඩක් රඳවා තබයි: encapsulation header, AEAD nonce සහ auth tag එකම තැන කියවීම/ලිවීම සිදු වන අතර payload bytes එකක්වත් ගෙන යන්නේ නැත.

`TunBatch` එක පැමිණීමේ අනුපිළිවෙලින් packet ගෙන යන අතර යටින් ඇති vector එක නැවත භාවිත කරයි; send path එක batch එකට අයත් pool එකෙන් allocate කිරීමට කෙලින්ම `alloc_one` අමතයි, pool එකටම ස්පර්ශ නොකරයි.

### Async පෝලිම

`TunQueue` එක batch recv/send ලබා දෙයි. Receive එක caller ලබා දුන් batch එකට append කර මෙවර එකතු වූ ගණන return කරයි; `Ok(0)` යනු දැනට packet නොමැති බවයි; receive future එක cancel කළ විට batch එක එලෙසම තිබිය යුතුය, මන්ද runtime එක එය shutdown signal එක සමඟ race කරයි.

Send එක device එක සැබවින්ම consume කළ පෙර entry ගණන return කරන අතර ඉතිරි entries ඊළඟ වටයට ඉතිරි වේ. Backend එක same-flow packet merge කළ හැකි බැවින් එම ගණන ලබා දුන් packet ගණනට වඩා අඩු විය හැක. Send fail වීමේදී කොටසක් consume වී තිබිය හැකි බැවින් caller හට කළ හැක්කේ මුළු batch එකම අත්හැරීමයි; නැවත wire එකට යාම වළක්වන්න retry කළ නොහැක.

### පාලන තලය

`TunCtl` යනු device core එක මත ඇති synchronous handle එකයි; `CtlSink` යනු ඕනෑම core එකකින් තබාගත හැකි async submission port එකයි; `CtlCmd` යනු දෙකටම පොදු instruction set එකයි: address add/del, route add/del, full-table sync සහ MTU adjust කිරීම.

- Address එකකට prefix එකක් පමණක් රඳවා තබයි; delete කිරීම address identity අනුව ක්‍රියාත්මක වන අතර entry එක දැනටමත් නොමැති වීම සාර්ථක ලෙස සැලකේ.
- Managed destination prefix එකකට route එකක් පමණක් රඳවා තබයි; delete කිරීම identity අනුව ක්‍රියාත්මක වන අතර දැනටමත් නොමැති වීමද සාර්ථක ලෙස සැලකේ.
- System එක විසින්ම සාදන ලද rows snapshot-derived delete මගින් ඉවත් නොවේ; සාමාන්‍ය add/del මගින්ද system rows වෙනස් නොකරයි.
- `sync_addr_li` සහ `sync_route_li` යනු මුළු යන්ත්‍රයේ reconciliation එකයි: address හෝ destination prefix අනුව compare කර වෙනස්කම් පමණක් dispatch කරයි. එකම address එක duplicate වූ විට අවසාන spelling එක ජයගනී; prefix මාරු කිරීම යනු delete එකක් සහ add එකක්ය.
- Route compare කිරීමේ දෙපැත්තම `norm_route` හරහා යයි. Default implementation එක destination prefix එක network address ට mask කරන අතර unspecified preferred source එක `None` බවට හකුළයි; Linux එක අමතරව metric `0` එක kernel default priority `1024` බවට හකුළයි, එබැවින් Linux මත `metric: 0` යනු default priority මිස wildcard නොවේ. Implementation එක idempotent විය යුතු අතර `add_route`, `del_route`, `route_li` එකම shape එක භාවිත කළ යුතුය.

### පාලන තලයේ snapshot

`CtlCache` එක device එකක installed addresses සහ routes save කරයි; එමගින් `TunCtl::addr_li` සහ `TunCtl::route_li` සෑම වරකම kernel කියවීම අවශ්‍ය නොවේ.

එය snapshot එක සහ identity rules පමණක් නඩත්තු කරයි; syscalls, errno idempotency සහ එක් එක් platform හි normalization shapes backend එකේ රැඳේ:

- Address එකකට prefix එකක් පමණක් රඳවා තබයි; delete කිරීම address identity අනුව ක්‍රියාත්මක වන අතර එම address එකේ සියලු prefix shapes clear කරයි.
- Default ලෙස destination prefix එකකට route එකක් පමණක් රඳවා තබයි; Linux managed routes destination prefix සහ metric අනුව වෙන්කර හඳුනාගනී; macOS, Windows සහ mock device destination prefix අනුව dedupe කරයි.
- Kernel full-table overwrite කිරීමේදී exact duplicate පමණක් ඉවත් කරයි; එබැවින් kernel එකේ එකම destination සඳහා metrics කිහිපයක් ඇති routes backend එක පැරණි rows delete කරන තෙක් තවමත් පෙනේ.
- Address එක delete කළ පසු එයට pinned වූ routes හි preferred source පමණක් clear වන අතර row එකම රැඳේ.

### අතථ්‍ය ජාලයේ life cycle

`Vnet` එක attach, rx, tx polling සහ detach යන අදියර හතර නියම කරයි. Control handle එක network එකේ save නොකර එක් එක් call එකට pass කරන බැවින් network එකට device එකේ ආයු කාලය ඉක්මවා යන handle එකක් දරාගත නොහැක.

`VnetSpec` මගින් declare කරන headroom, tailroom සහ MTU `TunCfg` හි configured values වලට වඩා කුඩා හෝ සමාන විය යුතුය. Rx buffer geometry device එක විසින් තීරණය කරයි; `run_pinned` එක device එක open කිරීමට පෙර වඩාත් පුළුල් declarations reject කරයි; `serve_local` සතුව compare කිරීමට `TunCfg` නොමැති බැවින් එය caller ගේ වගකීමයි.

### Packet description සහ address වර්ග

`PktMeta` එක නියත ලෙස bytes 16කට නොඉක්මවන අතර flow hash, `NetId`, GSO segment size, checksum location සහ status ගෙන යයි. GSO packets status තුනකින් යුක්තය: offload නොමැතිව checksum සම්පූර්ණ, offload නොමැතිව checksum සම්පූර්ණ කළ යුතු, සහ segmentation offload සහිත; offload සහිත විට checksum slot එක offload type එකෙන් අනුමාන කරන අතර `needs_csum` තවදුරටත් authoritative නොවේ.

`Ipv6Cidr` එක construction වීමේදී host bits රඳවා තබයි, මන්ද address claim එක kernel වෙත එලෙසම යැවිය යුතුය; `network` සහ `Ipv6Route::masked` පමණක් masked network එක identity ලෙස සලකයි. `is_claimable` එක address පමණක් check කරන අතර link-local, multicast, loopback සහ unspecified addresses reject කරයි; prefix length එක caller තීරණය කරයි; backend එක මෙම claims සඳහා ඒකාකාරව `NotSupported` return කරයි.

`Ipv6Route` හි `pref_src` Linux සහ macOS මත ක්‍රියාත්මක වේ; Windows forwarding row එකේ එම field නොමැති අතර එය cache difference සඳහා පමණක් සහභාගී වේ; `metric` Linux සහ Windows මත ක්‍රියාත්මක වේ; macOS route message එකේ එම field නොමැති අතර එයද cache difference සඳහා පමණක් සහභාගී වේ.

`TunCfg` හි default values මගින් single-queue IPv6 NIC එකක් කෙලින්ම open කළ හැක: MTU 1500, headroom bytes 128, tailroom bytes 32, link-local සහ multicast noise filter කිරීම, සහ `vnet_hdr` enable කිරීම. Name එක bytes 15ක් තුළ අකුරු, අංක, `_`, `-`, `.` වලට සීමා වන අතර dot හෝ space එකකින් අවසන් විය නොහැක.

## අවම implementation

rx batch එක පමණක් clear කරන network එකක් implement කර, attach කරන විට address එකක් declare කරන්න:

```rust
use itun_trait::{CtlSink, Result, TunBatch, Vnet};

struct Drop;

impl<B: TunBatch, C: CtlSink> Vnet<B, C> for Drop {
  async fn on_attach(&mut self, ctl: &C) -> Result<()> {
    // attach කරන විට අතථ්‍ය IPv6 ලිපිනය ලියන්න; අසාර්ථක වුවහොත් මෙම ධාවනය අවසන් වේ.
    ctl.add_addr("2001:db8::1/64".parse()?).await
  }

  async fn on_tun_rx(&mut self, batch: &mut B, _ctl: &C) -> Result<()> {
    // batch එක නැවත භාවිත වේ; network එකට packet රඳවා ගැනීමට නම් ඒවා තමන්ම පිටපත් කර ගත යුතුයි.
    batch.clear();
    Ok(())
  }

  async fn poll_tun_tx(&mut self, _batch: &mut B, _ctl: &C) -> Result<usize> {
    // send කිරීමට packet නොමැති විට 0 return කරයි; send path එක ඊළඟ device event එක දක්වා රැඳී නැවත poll කරයි.
    Ok(0)
  }
}
```

## Interface

### `Vnet`

Network life cycle එකේ එකම entry point එක. `on_attach` සහ `on_detach` default ලෙස සාර්ථක වේ; `on_tun_rx` සහ `poll_tun_tx` implement කළ යුතුය. Runtime එක rx සහ `poll_tun_tx` එකවර poll කරයි; rx මුලින්ම complete වූ විට tx future එක drop කරයි; එබැවින් network එකට packets කලින්ම batch එකට දැමිය හැක, නමුත් batch එකට දැමූ සෑම packet එකක්ම වෙන් වෙන්ව send කළ හැකි විය යුතුය.

### `VnetSpec`

Network එකට අවශ්‍ය headroom, tailroom සහ maximum packet length declare කරයි. Default values `TunCfg` සමඟ සමානය.

### `TunQueue`

Device queue. `recv_batch` cancel කළ හැක්කේ packet එකට රැඳී සිටින අදියරේදී පමණි; `send_batch` cancel-safe බවට සහතික නොවන අතර device එක ගලවන විට පමණක් drop කරයි.

### `TunCtl`

Synchronous control handle. `apply_cmd` එක `CtlCmd` concrete methods වෙත dispatch කරයි; `sync_addr_li` සහ `sync_route_li` minimal-diff reconciliation ලබා දෙයි; `norm_route` එක device එක routes save කරන shape එක නියම කරයි.

### `CtlSink`

Async control submission port. `submit` එක command එකක් submit කර device එක apply කළ පසු complete වේ; අනෙක් methods `TunCtl` හි එකම නමැති operations සඳහා කෙටි wrappers වේ. Full-table sync යනුද මුළු device එකේ reconciliation එකයි; networks කිහිපයක් එකම device එකක් share කරන විට එකින් එක add/delete කළ යුතුය.

### `CtlCache`

Backend එකට පොදු address සහ route snapshot. `addr_li` / `route_li` sorted සහ deduped read-only list එකක් return කරයි; `replace_addr_li` / `replace_route_li` kernel full-table overwrite භාවිත කරයි; `record_addr` / `forget_addr` address identity අනුව prefix එකක් නඩත්තු කරයි; `addr` එක එම address එකේ පළමු shape එක ගනී; `contains_addr` exact shape එක පවතීද යන්න තීරණය කරයි; `record_route` / `forget_route` destination prefix අනුව route එකක් නඩත්තු කරයි; `record_route_at` / `forget_route_at` Linux එකට destination prefix සහ metric අනුව නඩත්තු කිරීමට ලබා දේ; `route_other_metric` එකම destination සහ වෙනත් metric ඇති පැරණි row සොයයි; `clear_pref_src` address එක delete කළ පසු pinned routes හි preferred source clear කරයි. Syscalls සහ errno handling මෙම type එකට අයත් නොවේ.

### `CtlCmd`

Control command enum: `SetMtu`, `AddAddr`, `DelAddr`, `SyncAddrList`, `AddRoute`, `DelRoute`, `SyncRouteList`.

### `TunPkt`

Single packet එකක header/tail in-place edit interface. සෑම operation එකක්ම සාර්ථක විය යුතුය, නැතහොත් packet එක නොවෙනස්ව තබයි: reservation ප්‍රමාණවත් නොවූ විට `false` හෝ `None` return කරන අතර payload කිසිවිටෙකත් truncate නොකරයි.

### `TunBatch`

Ordered batch container: `push`, `pop`, `slice`, `slice_mut`, `drop_front`, `clear`, `alloc_one`. `drop_front` භාවිත වන්නේ device එක දැනටමත් receive කළ leading packets ඉවත් කිරීමටයි.

### `TunCfg`

Device configuration. `validate` open කිරීමට පෙර minimum MTU, queues ගණන ශුන්‍ය නොවන බව සහ interface name validity check කරයි; platform එක තවමත් මෙම type එක පිළිගන්නා values reject කළ හැකි අතර එය concrete backend එක විසින් report කරයි.

### `Ipv6Cidr`

Address සහ prefix length. `FromStr` support කරයි: bare address එක `/128` ලෙස parse වේ; `addr/prefix` එක අදාළ prefix එක ලෙස parse වේ; prefix 128 ඉක්මවන විට `InvalidCidr` return කරයි. `is_claimable` එක address එක claim කළ හැකිද යන්න තීරණය කරයි.

### `Ipv6Route`

Destination prefix, preferred source සහ metric. `masked` එක destination එක network address ට mask කරන අතර unspecified preferred source එක `None` බවට හකුළයි.

### `NetId`

Virtual network identifier එක packet සමඟ `PktMeta` වෙත ඇතුළු වන අතර, payload නැවත parse නොකර networks වෙන්කර හඳුනාගැනීමට demuxer එකට ඉඩ දෙයි.

### `TunError`

Contract unified errors. Backend එක OS failures `PermissionDenied`, `AlreadyExists`, `NotFound`, `NotSupported`, `Closed` වැනි semantic variants වෙත map කරයි; classify කළ නොහැකි errors `Io` ලෙස රඳවා තබයි.
