# itun_trait

Layer ng kontrata ng data plane at control plane para sa purong IPv6 virtual NIC.

Ang mga platform backend, packet processing engine, at virtual network sa itaas ay umaasa lamang sa mga type at trait na tinukoy dito, kaya bawat layer ay kailangang i-implement nang isang beses lamang, nang hindi kailangang malaman kung Linux TUN, macOS `utun`, Wintun, o in-memory simulated device ang nasa ilalim nito.

Hindi nagmamay-ari ang crate na ito ng device, buffer, o runtime, at hindi rin nito tinatakda kung paano na-a-address ng virtual network ang mga peer nito.

Lahat ng async method ay nagbabalik ng bare `impl Future`, na may explicit na `use<..>` capture list, nang walang `dyn`, boxed future, o `Send` bound: eksklusibo ang isang core sa bawat thread ng runtime, at maaaring mag-hold ang future ng mga `!Send` borrow sa buong panahon nito.

## Mga pangunahing kakayahan

### Zero-copy na packet at batch

Nag-iiwan ang `TunPkt` ng writable na espasyo bago at pagkatapos ng payload: ang encapsulation header, AEAD nonce, at authentication tag ay binabasa at isinusulat nang in-place, nang hindi inililipat ang mga byte ng payload.

Nagdadala ang `TunBatch` ng mga packet ayon sa pagkakasunud-sunod ng pagdating at muling ginagamit ang underlying vector; direktang tinatawagan ng send path ang `alloc_one` upang mag-allocate mula sa pool na pag-aari ng batch, nang hindi hinahawakan ang pool mismo.

### Asynchronous na queue

Nagbibigay ang `TunQueue` ng batched na pagtanggap at pagpapadala. Nag-a-append ang pagtanggap sa batch na ipinasa ng caller at ibinabalik ang bilang ng mga bagong idinagdag sa pagtanggap na ito; ang `Ok(0)` ay nangangahulugang walang packet sa kasalukuyan; kapag kinansela ang receive future, dapat manatiling hindi nagbabago ang batch, dahil nira-race ito ng runtime laban sa shutdown signal.

Ang send ay nagbabalik ng bilang ng mga nangungunang entry na talagang na-consume ng device, at iniiwan ang natitirang entry para sa susunod na round. Maaaring pagsamahin ng backend ang mga packet ng iisang flow, kaya maaaring mas mababa ang bilang na ito sa bilang ng mga ipinasang packet. Maaaring bahagyang na-consume na ang ilan kapag nabigo ang send; maaari lamang itapon ng caller ang buong batch at hindi ito maaaring subukan muli, upang maiwasang maipadala nang paulit-ulit.

### Control plane

Ang `TunCtl` ay synchronous handle sa core ng device, ang `CtlSink` ay asynchronous submission interface na maaaring hawakan ng anumang core, at ang `CtlCmd` ay ang instruction set na magkakasamang ginagamit ng dalawa: pagdaragdag at pag-alis ng mga address, pagdaragdag at pag-alis ng mga route, full-table synchronization, at pag-aayos ng MTU.

- Para sa isang address, isang prefix lamang ang iniingatan; epektibo ang pag-delete ayon sa identity ng address, at itinuturing nang matagumpay kung hindi na umiiral ang entry.
- Isang route lamang ang iniingatan para sa bawat managed destination prefix; epektibo ang pag-delete ayon sa identity, at itinuturing ring matagumpay kung wala na ito.
- Hindi inaalis ng mga deletion na nagmula sa snapshot ang mga row na sariling itinatag ng system; hindi rin binabago ng karaniwang pagdaragdag at pag-alis ang mga system row.
- Ang `sync_addr_li` at `sync_route_li` ay reconciliation ng buong machine: inihahambing ayon sa address o destination prefix at mga pagkakaiba lamang ang ipinapadala. Kapag paulit-ulit na lumitaw ang iisang address, ang huling nakasulat na anyo ang mananaig; ang pagpapalit ng prefix ay isang deletion at isang addition.
- Parehong dumadaan sa `norm_route` ang magkabilang panig ng paghahambing ng route. Sa default implementation, mina-mask ang destination prefix tungo sa network address, at ginagawang `None` ang unspecified preferred source; bilang karagdagan, ginagawa ng Linux ang metric `0` na default priority ng kernel na `1024`, kaya ang `metric: 0` sa Linux ay nangangahulugang default priority, hindi wildcard. Dapat idempotent ang implementation, at dapat gamitin ng `add_route`, `del_route`, at `route_li` ang iisang anyo.

### Snapshot ng control plane

Iniimbak ng `CtlCache` ang mga address at route na na-install sa isang device, upang hindi na kailangang basahin ng `TunCtl::addr_li` at `TunCtl::route_li` ang kernel sa bawat pagkakataon.

Pinapanatili lamang nito ang snapshot at mga identity rule, habang iniiwan sa backend ang mga system call, idempotency kaugnay ng errno, at normalized na anyo ng bawat platform:

- Isang prefix lamang ang iniingatan para sa isang address; epektibo ang pag-delete ayon sa identity ng address, at inaalis ang lahat ng prefix form ng address na iyon.
- Sa default, isang route lamang ang iniingatan para sa isang destination prefix; sa Linux, ipinag-iiba ang mga managed route ayon sa destination prefix at metric, samantalang sa macOS, Windows, at mga simulated device, tinatanggal ang duplicate batay sa destination prefix.
- Kapag pinapalitan gamit ang buong kernel table, tanging ganap na duplicate lamang ang inaalis, kaya nananatiling nakikita ang mga route na may iisang destination at iba-ibang metric sa kernel, hanggang sa alisin ng backend ang mga lumang row.
- Pagkatapos ma-delete ang isang address, nililinis lamang ng mga route na naka-pin dito ang preferred source, at nananatili ang row mismo.

### Lifecycle ng virtual network

Tinutukoy ng `Vnet` ang apat na yugto: pag-mount, pagtanggap ng packet, pag-poll para sa pagpapadala ng packet, at pag-unmount. Ipinapasa ang control handle sa bawat call sa halip na i-save sa network, kaya hindi maaaring mag-hold ang network ng handle nang lampas sa buhay ng device.

Ang mga deklaradong headroom, tailroom, at MTU ng `VnetSpec` ay maaari lamang mas mababa sa o katumbas ng mga na-configure na halaga sa `TunCfg`. Ang device ang nagtatakda ng geometry ng receive buffer; tatanggihan ng `run_pinned` ang mas malawak na deklarasyon bago buksan ang device, samantalang walang `TunCfg` na maikukumpara ang `serve_local`, kaya ang caller ang responsable.

### Mga descriptor ng packet at uri ng address

May nakapirming laki ang `PktMeta` na hindi hihigit sa 16 byte at nagdadala ito ng flow hash, `NetId`, laki ng GSO segment, lokasyon at estado ng checksum. May tatlong estado ang GSO packet: walang offload at kumpleto ang checksum; walang offload ngunit kailangan pang kumpletuhin ang checksum; at may segmentation offload. Kapag may offload, hinihinuha ang checksum slot mula sa uri ng offload, at hindi na awtoritatibo ang `needs_csum`.

Pinananatili ng `Ipv6Cidr` ang mga host bit sa oras ng construction, dahil ipinapadala nang buo ang deklarasyon ng address sa kernel; tanging `network` at `Ipv6Route::masked` ang tumuturing sa naka-mask na network bilang identity. Sinusuri lamang ng `is_claimable` ang address, at tinatanggihan ang link-local, multicast, loopback, at unspecified address; ang caller ang nagpapasya sa haba ng prefix, at pare-parehong nagbabalik ang backend ng `NotSupported` para sa mga deklarasyong ito.

May epekto ang `pref_src` ng `Ipv6Route` sa Linux at macOS; walang ganitong field ang forwarding row ng Windows, kaya nakikilahok lamang ito sa paghahambing ng cache; may epekto ang `metric` sa Linux at Windows, ngunit walang ganitong field ang route message ng macOS, kaya nakikilahok din lamang ito sa paghahambing ng cache.

Sapat na ang mga default value ng `TunCfg` upang direktang makapagbukas ng single-queue IPv6 NIC: MTU 1500, 128-byte headroom, 32-byte tailroom, pag-filter ng link-local at multicast noise, at pinagana ang `vnet_hdr`. Ang pangalan ay limitado sa mga letra, numero, `_`, `-`, at `.` na hindi hihigit sa 15 byte, at hindi maaaring magtapos sa tuldok o space.

## Pinakamaliit na implementation

Mag-implement ng network na naglilinis lamang ng receive batch at nagdedeklara ng isang address kapag naka-mount:

```rust
use itun_trait::{CtlSink, Result, TunBatch, Vnet};

struct Drop;

impl<B: TunBatch, C: CtlSink> Vnet<B, C> for Drop {
  async fn on_attach(&mut self, ctl: &C) -> Result<()> {
    // Isinusulat ang virtual IPv6 address kapag naka-mount; kapag nabigo, matatapos ang run na ito.
    ctl.add_addr("2001:db8::1/64".parse()?).await
  }

  async fn on_tun_rx(&mut self, batch: &mut B, _ctl: &C) -> Result<()> {
    // Muling gagamitin ang batch, kaya kung nais ng network na panatilihin ang mga packet, kailangan nitong lumikha ng sariling kopya.
    batch.clear();
    Ok(())
  }

  async fn poll_tun_tx(&mut self, _batch: &mut B, _ctl: &C) -> Result<usize> {
    // Magbalik ng 0 kapag walang packet na ipapadala; maghihintay ang send path sa susunod na device event bago muling mag-poll.
    Ok(0)
  }
}
```

## Mga interface

### `Vnet`

Tanging entry point ng lifecycle ng network. Matagumpay bilang default ang `on_attach` at `on_detach`; kailangang i-implement ang `on_tun_rx` at `poll_tun_tx`. Sabay-sabay na pini-poll ng runtime ang pagtanggap ng packet at ang `poll_tun_tx`; kapag natapos muna ang pagtanggap, itatapon ang transmit future, kaya maaaring ilagay nang maaga ng network ang mga packet sa batch, ngunit bawat packet na nailagay na sa batch ay dapat kayang ipadala nang mag-isa.

### `VnetSpec`

Ideklara ang headroom, tailroom, at maximum packet length na kailangan ng network. Ang mga default value ay tugma sa `TunCfg`.

### `TunQueue`

Queue ng device. Maaari lamang kanselahin ang `recv_batch` habang naghihintay ng packet; hindi ginagarantiyang cancellation-safe ang `send_batch`, at itinatapon lamang ito kapag binubuwag ang device.

### `TunCtl`

Synchronous control handle. Ipinapamahagi ng `apply_cmd` ang `CtlCmd` sa mga partikular na method; nagbibigay ang `sync_addr_li` at `sync_route_li` ng reconciliation batay sa pinakamaliit na pagkakaiba; tinutukoy ng `norm_route` ang anyo kung paano iniimbak ng device ang mga route.

### `CtlSink`

Asynchronous control submission interface. Isinusumite ng `submit` ang isang command at natatapos ito pagkatapos itong i-apply ng device; ang iba pang method ay mabilis na wrapper para sa magkakatulad na pangalan na operasyon ng `TunCtl`. Ang full-table synchronization ay reconciliation din ng buong device, kaya kapag maraming network ang nagbabahagi ng isang device, dapat magdagdag at mag-alis nang paisa-isa.

### `CtlCache`

Backend shared address at routing snapshot. `addr_li` / `route_li` ay nagbabalik ng nakaayos at deduplicated na read-only list; `replace_addr_li` / `replace_route_li` ay gumagamit ng buong table mula sa kernel para mag-overwrite; `record_addr` / `forget_addr` ay nagpapanatili ng prefix batay sa pagkakakilanlan ng address, kinukuha ng `addr` ang unang shape ng address na iyon, at sinusuri ng `contains_addr` kung umiiral ang eksaktong shape; `record_route` / `forget_route` ay nagpapanatili ng isang route batay sa destination prefix, habang ang `record_route_at` / `forget_route_at` ay para sa Linux upang magdagdag ng metric batay sa destination prefix; hinahanap ng `route_other_metric` ang lumang entry na may parehong destination ngunit ibang metric; at nililinis ng `clear_pref_src` ang naka-pin na preferred source ng route matapos mabura ang address. Ang mga system call at paghawak sa errno ay hindi sakop ng type na ito.

### `CtlCmd`

Enumerasyon ng mga control command: `SetMtu`, `AddAddr`, `DelAddr`, `SyncAddrList`, `AddRoute`, `DelRoute`, `SyncRouteList`.

### `TunPkt`

In-place editing interface para sa head at tail ng isang packet. Bawat operasyon ay matagumpay o manatiling hindi nabago ang packet: kapag kulang ang reserved space, ibabalik ang `false` o `None`, at hindi paputol sa payload.

### `TunBatch`

Ordered batch container: `push`, `pop`, `slice`, `slice_mut`, `drop_front`, `clear`, `alloc_one`. Ginagamit ang `drop_front` upang alisin ang mga leading packet na na-receive na ng device.

### `TunCfg`

Configuration ng device. Pinagsusuri ng `validate` ang minimum MTU, na hindi zero ang bilang ng queue, at legal na ang interface name bago buksan; maaari pa ring tanggihan ng platform ang mga halaga na tinatanggap ng type na ito, at ang partikular na backend ang mag-uulat nito.

### `Ipv6Cidr`

Address kasama ang prefix length. Sumusuport ang `FromStr`: ang bare address ay naa-parse sa `/128`, ang `addr/prefix` ay naa-parse sa koresponding na prefix; kung lampas sa 128 ang prefix, ibabalik ang `InvalidCidr`. Sinusuri ng `is_claimable` kung maaaring ideklara ang address.

### `Ipv6Route`

Destination prefix, preferred source, at metric. Ini-mask ng `masked` ang destination tungo sa network address, at ginagawang `None` ang unspecified preferred source.

### `NetId`

Identifier ng virtual network; kasama ng packet sa `PktMeta`, upang maitibay ng demultiplexer ang mga network nang hindi muling naa-parse ang payload.

### `TunError`

Unified error ng contract. Ini-mamap ng backend ang mga OS failure sa mga semantic variant na `PermissionDenied`, `AlreadyExists`, `NotFound`, `NotSupported`, `Closed`, atbp.; ang mga hindi ma-classify na error ay napanatili bilang `Io`.
