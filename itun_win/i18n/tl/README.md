# itun_win

Windows Wintun shared memory ring at IP Helper control backend.

Dinamikong naglo-load ng `wintun.dll`, ikinakabit ang read event sa IOCP wait packet mechanism ng `hio`, at nagsasagawa ng isang kinakailangang kopya sa pagitan ng shared ring at pool packet.

Ang control plane ay tumatawag sa IP Helper ayon sa interface LUID, nagko-configure ng MTU, pinapatay ang duplicate address detection, at namamahala ng IPv6 address at route.

## Pagsusuri ng pagganap

${ ./bench.md }

## Pangunahing kakayahan

### Dinamikong pag-binding sa Wintun

Nilo-load ng `Wintun` ang library at nire-resolve ang lahat ng entry point sa unang paggamit; ang hot path ay tumatawag lamang ng function pointer.

Default na pagkakasunod-sunod ng pag-load:

1. Ang path na tinukoy ng environment variable na `ITUN_WINTUN_DLL`.
2. Ang `wintun.dll` sa parehong directory ng executable.
3. Ang default na search order ng system.

Inuuna ang unang dalawang hakbang upang maiwasang ma-hijack ng malisyosong `PATH` entry ang DLL sa pamamagitan ng bare filename; kung kailangang tuluyang iwasan ang default search, dapat mag-set ang deployment ng environment variable o ilagay ang DLL sa tabi ng executable.

Kung mayroon nang adapter na may parehong pangalan, buksan ito nang direkta; kung wala, gumawa. Ang GUID ng adapter ay hinango sa pangalan, kaya nananatiling stable ang identity nito pagkatapos ng restart.

Ang Wintun ay may isang pares lamang ng shared ring sa bawat adapter, kaya gaano man ang `queue_cnt` na naka-configure, isang queue lang ang binubuksan; ang multi-core ay pinapamahagi ng upper layer ayon sa flow hash. Isang session lang ang pinapayagan sa bawat adapter; kapag binuksan ng ibang process ang adapter na may parehong pangalan, nagbabalik ng `AlreadyExists`.

### Pagtanggap ng packet

Kumukuha ang `WinTunQueue` ng packet mula sa receive ring, ini-parse at sinasala ang IPv6, kinokopya ito sa pool packet, at agad na pinapalaya ang ring slot.

Kapag walang laman ang ring, ibinibigay ang read-wait na event ng session sa IOCP wait packet bridging ng `hio`, nang hindi sumasakop sa polling thread. Hindi nag-uulat ang synchronous event ng hangup o error, kaya may 1 segundong limitasyon ang paghihintay; ang susunod na pagtanggap ng packet ay gagawing `ERROR_HANDLE_EOF` ang nawalang adapter, kaya hindi ito mag-h-hang nang permanente.

Hanggang 64 na round ang pinoproseso sa isang pagkakataon ng pagtanggap ng packet, upang maiwasang sakupin ng filter storm ang buong core; maghihintay lamang kung wala pang nakuhang packet sa round na ito, at kung may nakuha nang packet, agad itong ibabalik sa caller.

### Pagpapadala ng packet

Walang segmentation o checksum offload ang Wintun; bago magpadala, ginagamit muna ang `wire_ready` upang hatiin ang GSO super packet sa mga ordinaryong segment at kumpletuhin ang checksum.

Pagkatapos, magreserba ng send ring slot para sa bawat packet, kopyahin ang payload, at isumite:

- Kapag puno ang ring, magbigay muna ng execution nang ilang beses upang bigyan ng oras ang adapter thread na ma-drain.
- Kung puno pa rin, itatabi ang natitirang packet para sa susunod na round, at ibabalik ang bilang ng naipadala.
- Ang packet na walang payload ay ituturing na agad na na-consumed.

Kapag nabigo, ang mga naunang packet na naisumite ay inilalabas sa batch, at itinatapon ng caller ang mga entry na ito upang maiwasan ang duplicate dahil sa retry.

### Control plane

Naka-address ang `WinTunCtl` ayon sa interface LUID; ang pagpapalit ng pangalan ng adapter ay hindi magre-redirect ng command sa ibang interface.

Sa pagbukas, itinatakda ang interface row sa:

- `DadTransmits = 0`, kaya hindi na kailangang maghintay ng duplicate address detection ang bagong address.
- Pinapatay ang router advertisement at managed/stateful configuration upang maiwasang mag-inject ang system ng address na tatanggalin din ng tunnel mamaya.
- Ginagamit ng `NlMtu` ang naka-configure na value.

Ang snapshot ng address at route ay sinisimulan mula sa kernel sa pagbukas, kaya nananatiling idempotent ang muling pagbukas ng device:

- Kapag nagdadagdag ng address na umiiral na ngunit iba ang prefix, basahin ang kasalukuyang row upang i-update ito sa bagong prefix.
- Itinuturing na tagumpay ang pagtanggal ng address na wala na.
- Naka-address ang route ayon sa interface, destination prefix, at next hop; ang mga on-link row lamang ng `MIB_IPPROTO_NETMGMT` ang ini-install at tinatanggal.
- Kapag nagtatanggal ng route, ang destination prefix na naitala sa snapshot lamang ang ipinapadala, upang maiwasang maburang mali ang mga row na itinatag ng ibang process pagkatapos ng `open`.
- Ang mga row na awtomatikong ginawa ng system para sa interface address ay hindi mababago o matatanggal.
- Walang preferred source field ang Windows forwarding row; ang `pref_src` ay nakikibahagi lamang sa cache diff; ang metric ay isinusulat pabalik sa requested value sa mga conflict row.

## Paggamit

Buksan gamit ang default na search order:

```rust
use itun_win::{WinTunCtl, WinTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(WinTunCtl, Vec<WinTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = itun_win::open(cfg)?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue_li))
}
```

Tukuyin ang DLL path:

```rust
use std::path::Path;

use itun_trait::TunCfg;

fn open_with_dll(cfg: &TunCfg, dll: &Path) -> Result<(), Box<dyn std::error::Error>> {
  // Ibinabalik ang LibLoad kapag wala ang path o hindi ma-load ang library.
  let (_ctl, _queue_li) = itun_win::open_with_dll(cfg, dll)?;
  Ok(())
}
```

Pareho ang pagtanggap at pagpapadala ng packet sa ibang backend:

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

## Pahintulot at deployment

Ang paggawa o pagbukas ng Wintun adapter, pag-configure ng interface, at pag-configure ng IP Helper address/route ay nangangailangan ng administrator privileges.

Dapat i-deploy ang `wintun.dll` kasama ng program; kapag nabigo ang pag-load, ibinabalik ang `Error::LibLoad`; kapag may kulang na entry point, ibinabalik ang `Error::Symbol`. Kapag kulang ang pahintulot, ang Win32 status ay minamapa sa `TunError::PermissionDenied`.

Hindi mag-e-elevate ng privilege ang crate sa sarili nito, at hindi rin ito mag-a-uninstall ng driver package: ang Wintun driver ay machine-level shared resource na pinamamahalaan ng deployment side.

## Interface

### `itun_win::open`

Naglo-load ng Wintun mula sa default na search order, nagbubukas o gumagawa ng adapter, nagsisimula ng session, at nagbabalik ng `(WinTunCtl, Vec<WinTunQueue>)`. Nagbabalik ng error kapag invalid ang configuration, hindi kasya ang geometry sa pool block, nabigo ang library load, o nabigo ang Win32 call.

### `itun_win::open_with_dll`

Pareho sa `open`, ngunit naglo-load ng DLL mula sa explicit na path; kapag hindi magagamit ang path, ibinabalik ang `LibLoad`.

### `DLL_ENV`

Ang pangalan ng environment variable na nag-o-override sa DLL path; ang value ay `ITUN_WINTUN_DLL`.

### `WinTunQueue`

Nagpapatupad ng `TunQueue<Batch = PktBatch>`, laging 0 ang `queue_idx`. Kinokopya ang natanggap na packet sa pool packet; pagkatapos hatiin ang ipapadalang packet, isinusulat ito sa shared ring.

### `WinTunCtl`

Nagpapatupad ng `TunCtl`, na nagbibigay ng `name`, `if_idx`, `mtu`, `set_mtu`, at pagdaragdag/pagtatanggal at pagbabasa muli ng address at route. Hindi maaaring mas mataas ang MTU kaysa sa value noong binuksan; itinuturing na tagumpay ang pagtanggal ng address o route na wala na.

## Mga dependency

- [itun_trait](https://crates.io/crates/itun_trait): queue, control plane, at mga uri ng address.
- [itun_pkt](https://crates.io/crates/itun_pkt): pool, IPv6 parsing, at `wire_ready` segmentation.
- [hio](https://atomgit.com/net3/hio): IOCP wait packet bridging na ibinibigay ng `watch` feature.
- [windows-sys](https://crates.io/crates/windows-sys): Wintun loading at IP Helper calls.

## Detalye ng pagsusuri ng pagganap

${ ./bench/detail.md }
