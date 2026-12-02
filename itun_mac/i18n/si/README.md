# itun_mac

macOS `utun` ඛණ්ඩාංක දෛශික යවන-ලබාගැනීම සහ අමු BSD පාලන පසුපස.

XNU හි `recvmsg_x` / `sendmsg_x` ඒකක පද්ධතිය ඥාපනවෙන් ඉහතම පෙට්ටි 64ක් හුවමාරු කර, දෙදෙනෙක් `iovec` මගින් බයිට 4ක protocol family header සහ IPv6 payload වෙන් කරයි; ලබාගැනීමේ මාර්ගය payload එක ගෙනයාම හෝ zero කිරීම නොවේ.

පාලන තලය BSD `ioctl` සහ `PF_ROUTE` route පණිවිද සෘජුව භාවිතා කරයි, `ifconfig` හෝ `route` ක්‍රියාකාරිත්ව එල්ලුම් නොකරයි.

## කාර්යදෘශ්‍යතා මැනුම

${ ./bench.md }

## මූලික හැකියා

### ඛණ්ඩාංක යවන-ලබාගැනීම

`utun` පාලන socket එකක් queue එකක් ලෙස ක්‍රියා කරයි, සැකසූ queue ගණන මත අවලංගු; බහු-ඛණ්ඩ අවශ්‍ය විට ඉහල ස්ථරය තනි queue එකක් මත flow hash මගින් fan-out කරයි.

`MacTunQueue` විවෘත කිරීමේදී private symbols `recvmsg_x` සහ `sendmsg_x` පරීක්ෂා කරයි:

- symbols ප්‍රතිඥිප්පත් විට, ඒකක ඥාපනයකින් ඉහතම පෙට්ටි 64ක් ගෙනයයි.
- sandbox symbols සඟවා තබයි විට, ස්වයංක්‍රීයව පෙට්ටිකට `recvmsg` / `sendmsg` වෙත fallback කරයි.

ලබාගැනීමේ slots pool packets මොහොතකින් pre-allocate කරයි; දෙවන iovec එක සෘජුව packet payload වෙත පෙන්වයි, පළමුව බයිට 4ක protocol family scratch ප්‍රදේශය වෙත පෙන්වයි. kernel ලිඛනයෙන් පසු සැබෑ දිගය පමණක් submit කරයි, copy නොකරයි, zero නොකරයි.

යවන foreach slot එක IPv6 family marker පුනරුදානම් කර, දෙදෙනෙක් iovec මගින් යවයි; ලබාගැනීමේ round එකක් මෙම scratch slots ආවරණය කරයි, එබැවින් foreach යවන ක්‍රියාවලිය නැවත ලියයි.

හිස් queue `hio` හි kqueue readiness wait මගින් suspend කරයි; හරියටම පෙට්ටි ලැබුණු queue එක suspend කිරීමට පෙර කිහිප immediate retry ක් පළමු කරයි. `hio` runtime නැති විට `NotSupported` ආපසු දේ.

ලබාගැනීමේ slot එකක් ගෙනයා හැකි frame දිග pool block එකෙන් header සහ tail reservation අඩු කිරීමෙන් නියමිතයි, එබැවින් `mtu_bound` block ප්‍රමාණයට වඩා අඩු විය හැක; මාත්‍රාව ඉක්මවූ frames ලබා නොගනී.

### පාලන තලය

`MacTunCtl` interface up/down, MTU, IPv6 addresses සහ routes පරිපාලනය කරයි:

- Interface flags සහ MTU `SIOCGIFFLAGS` / `SIOCSIFMTU` හරහා යයි.
- Addresses `SIOCAIFADDR_IN6` / `SIOCDIFADDR_IN6` හරහා යයි, එකතු කිරීමේදී `IN6_IFF_NODAD` සමඟ.
- Routes `PF_ROUTE` socket මත `RTM_ADD` / `RTM_DELETE` හරහා යයි.

Address prefix වෙනස් කිරීමේදී ප්‍රථමයෙන් පරණ form එක ඉවත් කර ඉන්පසු එකතු කරයි, Darwin දෙවන alias එකක් පිළිගනී නමුත් පරණ mask එක තබා ගන්නා බැවින්. Address එකක් ඉවත් කිරීම kernel route entry එක නැවත ලියන්නේ නැත, snapshot එකේ එයට pinned preferred source පමණක් මකයි; kernel entry එක තබා ගෙන system වෙනම source address එකක් තෝරා ගනී, නැවත ලියාම route එක මකා දැමීමට හේතුවිය හැක.

Address prefix වෙනස් කිරීමේදී, එයට pinned routes snapshot එකට ගෙන, address එක නැවත සවි කළ පසු reinstall කරයි:

- ඉවත් කිරීම අසාර්ථක: snapshot එක source-තහත් form එකට වෙනස් කරයි.
- ඉවත් කිරීම සාර්ථක විය නමුත් source සමඟ නැවත එකතු කිරීම අසාර්ථක: destination black hole වළක්වීමට source-තහත් route එකක් best-effort ලෙස නැවත එකතු කරයි; මෙම fallback ද අසාර්ථක විට පමණක් snapshot එකෙන් එකට ඉවත් කරයි.

Route snapshot foreach destination prefix එකට entry එකක් පමණක් තබා ගනී, route socket destination + mask මගින් match කරන බැවින්. එකතු කිරීමේදී `EEXIST` මුණවීම prefix එකට route එකක් දැනටමත් තිබේ යන්නයි, නමුත් එය මෙම handle එකෙන් install කළ බව සහතික නොවේ, එබැවින් snapshot එකට ඡේදනය නොකරයි; ඉවත් කිරීම snapshot එකේ ලියූ destinations පමණක් issue කරයි, host සැපයුණු routes වැරදි ලෙස මකා දැමීම වළක්වයි.

## භාවිතය

`utun` unit නාමය kernel විසින් assign කරන බැවින්, ප්‍රථමයෙන් queue එක විවෘත කර නාමය ලබාගෙන, නාමය, MTU සහ queue එක ආවරණය කරන ඉහළ මාත්‍රාව පාලන තලයට දෙනු ඇත:

```rust
use itun_mac::{MacTunCtl, MacTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(MacTunCtl, MacTunQueue), Box<dyn std::error::Error>> {
  let queue = MacTunQueue::open(cfg)?;
  // පාලන තලය ප්‍රථමයෙන් MTU යෙදී interface එක up කරයි.
  let mut ctl = MacTunCtl::open(queue.name(), cfg.mtu, queue.mtu_bound())?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue))
}
```

Packet යවන/ලබාගැනීම වෙනත් backends සමඟ ගැටළු:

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

## අවසර

`utun` පාලන socket එකක් සාදා, interface flags සහ MTU වෙනස් කිරීම, addresses සහ routes එකතු/ඉවත් කිරීම root ප්‍රවේශ අවශ්‍යයි.

ප්‍රවේශ ප්‍රමාණය ප්‍රමාණවත් නොවේ විට errors `TunError::PermissionDenied` වෙත map වේ. crate එක ස්වයංක්‍රීයව elevation නොකරයි; system service හෝ elevation අවශ්‍ය විට, `itun` හි `hot` feature සමඟ [elev](https://crates.io/crates/elev) භාවිතා කළ හැක.

## Interface

### `MacTunQueue::open`

`TunCfg` අනුව `utun` queue එකක් විවෘත කරයි. හිස් නාමය හෝ `utun` kernel එකට unit assign කිරීමට ඉඩ දෙයි, `utun<N>` නිශ්චිත unit එකක් ඉල්ලයි. සැකසුම අවලංගු, ලබාගැනීමේ geometry pool block එකට අඩු නොවේ හෝ socket setup අසාර්ථක වූ විට error ආපසු දේ; buffer tuning අසාර්ථක වීම විවෘත කිරීමට බලපෑමක් නොවේ.

### `MacTunQueue::name`

Kernel assign කළ interface නාමය ආපසු දේ.

### `MacTunQueue::mtu_bound`

වර්තමාන pool block සහ reservation යටතේ ලබාගත හැකි ඉහතම MTU ආපසු දේ. පාලන තලය ලබාගැනීමේදී truncation වන MTU අප්‍රමාණය කිරීමට මෙය භාවිතා කරයි.

### `MacTunCtl::open`

පාලන තලය විවෘත කර, MTU යෙදී interface එක up කරයි. `max_mtu` සාමාන්‍යයෙන් `queue.mtu_bound()` පාස් කරයි; MTU IPv6 අවමයට වඩා අඩු විට `InvalidMtu`, ඉහළ මාත්‍රාව ඉක්මවූ විට `NoSpace` ආපසු දේ.

### `MacTunCtl` හි `TunCtl` ක්‍රියාත්මක කිරීම

`name`, `if_idx`, `mtu`, `set_mtu`, addresses සහ routes එකතු/ඉවත් කිරීම සහ readback සපයයි. Addresses සහ routes ඉවත් කිරීම දෙකම idempotent; routes destination මගින් match වේ.

## පෘතික්ෂේප

- [itun_trait](https://crates.io/crates/itun_trait): queue, පාලන තලය සහ address types.
- [itun_pkt](https://crates.io/crates/itun_pkt): pool, IPv6 parsing, checksum සහ segmentation.
- [hio](https://atomgit.com/net3/hio): `watch` feature මගින් supply කරන kqueue readiness wait.
- [libc](https://crates.io/crates/libc): Darwin control socket, ioctl සහ route messages.

## කාර්යදෘශ්‍යතා මැනුම විස්තර

${ ./bench/detail.md }
