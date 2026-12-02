# itun_linux

Kifungu cha TUN chenye mstari wingi wa asili na kasi ya offload kwa Linux.

Kwa kutumia `IFF_MULTI_QUEUE`, kuweka maelezo ya mstari ya huria kila kiini; kwa `IFF_VNET_HDR`, kusoma na kuandika vichwa vya offload vya virtio mahali pake katika eneo lililobaki la kichwa cha pakiti; na kwa `AF_NETLINK` asilia, kudhibiti maelezo ya IPv6 na njia.

Inafaa kujenga mstari ya kila kiini ya kujitegemea juu ya Linux, mitandaa ya kujificha au programu za kusambaza ambazo zinahitaji offload ya GSO/GRO na gharama ndogo ya vitendo vya mfumo.

## Tathmini ya Mwingiliano

${ ./bench.md }

## Uwezo Mkuu

### Kifaa na Mistari

`LinuxTun::open` inatengeneza kiti cha TUN, ikirudisha mfungo wa udhibiti na mistari iliyofunguliwa kulingana na idadi iliyowekwa. Mstari wa kwanza anadhariwa kutengeneza kiti na kiini kinamua jina; mistari ya kisha inasambuliwa kwenye kiti kimoja; ukomo wa idadi ya mistari ni 256.

Wakati `vnet_hdr` iwasilishwa, kila mstari unasoma na kuandika `virtio_net_hdr` ya baaiti 10 katika eneo lililobaki la kichwa cha pakiti; utegemezaji wa kichwa lazima liwe angaangu baaiti 10.

Mwingiliano wa uwezo wa offload unafanyika wakati kifaa kinafunguliwa:

- Kuomba `TUN_F_CSUM`, `TUN_F_TSO6` na `TUN_F_USO6`.
- Akiwa kiini cha zamani kinakataa `TUN_F_USO6`, kurudi kuwa offload ya TCP tu; kifaa bado kinaweza kufunguliwa kikamilika; `LinuxTunCtl::udp_gso` inaripoti ikiwa offload ya mgawanyiko wa UDP inapatikana.
- Wakati `vnet_hdr` inazimishwa, weka sifuri kwa sakafu ya offload ya kiwango cha kifaa, kwa kuzuia kiti cha kudumu kuchukua muundo wa mchakato wa mwanzo.

Wakati wa kufungua, tumia `RTM_NEWLINK` + `IFLA_GSO_MAX_SIZE` kupunguza ukomo wa mwingiliano wa kifaa hadi "ganda la puli − utegemezaji wa kichwa − utegemezaji wa mwisho", kuzuia kukosa mfumo wa mwingiliano karibu na 64 KiB. Akiwa kiini cha zamani hakikubali sifa hiyo, ruka; kupoteza mwingiliano mmoja karibu na ukomo tu, haisiti kufungua.

### Kupokea Pakiti

Maelezo ya mstari yafunguliwa kwa `O_NONBLOCK`. Kila mara ya kupokea pakiti hujaribu kusoma moja isiyo na uwezo wa kuzuia; mstari wa tupu unawasilisha maelezo kwa `wait_raw_fd` ya `hio`, kisha kusoma tena baada ya kujiandaa, haki na kuzungusha tupu.

Ikiwa `vnet_hdr` imewezeshwa tumia `readv` ya sehemu mbili: sehemu ya kwanza inasoma moja kwa moja ndani ya eneo lililobaki la kichwa cha pakiti, sehemu ya pili ikifuatiwa na kumbukumbu ya kupita ya 64 KiB inayoweza kutumika tena. Pakiti super-GSO zinazozidi iovec ya kwanza zinakopwa mara moja tu kwenye sehemu ya puli inayoweza kuzishi, kisha ziandikishe kwa kawaida.

Baada ya kupokea pakiti:

- Chora kichwa cha virtio, ondoa muundo wa baaiti 10; muundo usiowe kuchanganuwa huondolewa moja kwa moja.
- Pakiti zenye maelezo ya GSO zinasawiriwa kuwa sehemu za kawaida kulingana na jiometri ya mstari; kushindwa kugasanyia kurejesha sehemu zilizosemwa.
- Pakiti zenye `needs_csum` zinasasisha checksum mahali pake na alama inaondolewa.
- Kuchuja kwa maelezo ya mwanza kwa link-local/multicast, kisha kukokotoa hash ya mtiririko.

Mstari uliopokea pakiti marafiki hufanya majaribio makubwa ya mara moja, kisha kuzima kusubiri, kupunguza mzunguko wa mpangilio wa kila kikundi; mstari wa kupumzika unazimia baada ya kusoma tupu la kwanza.

Bila runtime ya `hio`, mstari unrudisha `NotSupported`, hauwezi kushindwa.

### Kutuma Pakiti

Akiwa `vnet_hdr` haiwasilishwi, tumia `wire_ready` kwanza kubaadilisha pakiti za GSO na checksum zisizokamilika kuwa pakiti za kawaida zilizowajitenga kuwa na uwezo wa mtandao.

Wakati `vnet_hdr` iwasilishwa:

- Kwanza ondoa maelezo mabaya ambayo kiini kinaamua kukataa, kuzuia pakiti moja kusababisha kuziba zima la kuandika kushindwa.
- Akiwa kuna angaangu pakiti mbili kwenye kikundi, kufanana mtiririko mmoja, sehemu ndogo zikutanishwe kuwa pakiti super, kiini kigawanye mara moja.
- Kufanana UDP kunawasilishwa tu baada ya mwingiliano wa `TUN_F_USO6` kukamilika.
- Kila pakiti hutumia kichwa cha scratch cha baaiti 10 kilichodumu kufanya `writev`, haitusahi pakiti asilia.

Akiwa kutumia kinaingia `EAGAIN`, kuzima kusubiri kuandika kuwa tayari. Kuandika fupi kunamaanisha sehemu ya baaiti zimetumwa tayari; pakiti hiyo inaondolewa pamoja na hitilafu, haitajaribiwa tena.

### Ukuta wa Udhibiti

`LinuxTunCtl` inaongeza na kuondoa maelezo ya IPv6 na njia za utulivu kwa `AF_NETLINK` asilia, haiitii `ip` wala `ifconfig`.

- Akiwa kuingiza maelezo, wasilisha `IFA_F_NODAD`, ruka suba ya ukaguzi wa maelezo ya kufanana.
- Picha za maelezo na njia hazifurahishwa wakati wa kufungua, kuzindua na kuzima kiti, na mgongano wa mabegisho; ongezeko la kawaida linahesabiwa kwa uthibitisho wa kiini, baada ya kufuta maelezo picha ya njia inasomwa tena, kwa sababu kiini pia huondoa chanzo cha kwanza cha njia zilizoshikwa.
- Maelezo mmoja hukodisha begisho moja tu; begisho lingine la maelezo yaleyo huondolewa kwanza kisha kuongezwa; kufuta huondoa chanzo cha kwanza cha njia zilizoshikwa.
- metric `0` inasawazishwa kuwa kipimo cha kiini cha chaguo-msingi `1024`.
- Ondoa njia zilizorekodiwa kwenye picha tu; njia zenye mwanzo mmoja zilizojengwa na mfumo au mchakoto mwingine hazitafutwa kwa makosa.
- Akiwa kuzima offload, weka sifuri kwa sakafu ya kifaa.

## Matumizi

```rust
use itun_linux::{LinuxTun, LinuxTunQueue};
use itun_pkt::{PktBatch, PktPool};
use itun_trait::{TunCfg, TunCtl, TunQueue};

fn open(cfg: &TunCfg) -> Result<(itun_linux::LinuxTunCtl, Vec<LinuxTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = LinuxTun::open(cfg)?;
  // Maelezo na njia hutulia tu baada ya kiti kuwa katika hali ya up.
  ctl.set_up(true)?;
  if !ctl.udp_gso() {
    // Kiini hakifanani offload ya mgawanyiko wa UDP; upande wa kutumia haujengea datagramu za UDP.
  }
  Ok((ctl, queue_li))
}

async fn serve(queue: &mut LinuxTunQueue, batch: &mut PktBatch) -> itun_trait::Result<()> {
  // Kila mstari lazima ufungwe kwa kiini chake; hapa tunaonyesha mstari mmoja wa kupokea pakiti tu.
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

Ukuta wa udhibiti unaongeza na kuondoa maelezo na njia:

```rust
use itun_trait::{Ipv6Cidr, Ipv6Route, TunCtl};

fn configure(ctl: &mut impl TunCtl) -> itun_trait::Result<()> {
  let cidr: Ipv6Cidr = "fd00::1/64".parse()?;
  ctl.add_addr(cidr)?;
  // Chanzo cha chaguo lazima liwe maelezo yaliyodhinishwa tayari kwenye kiti hiki.
  ctl.add_route(Ipv6Route::new("fd00:1::/64".parse()?, Some(cidr.addr()), 100))?;
  Ok(())
}
```

## Haki

Kufungua `/dev/net/tun`, `TUNSETIFF`, kubadilisha MTU na alama za kiti, na kuongeza na kuondoa maelezo na njia kwa netlink zinahitaji `CAP_NET_ADMIN` zote; kwa kawaida zinazofungwa kama root.

Akiwa haki haitoshi, makosa ya mfumo wa kompyuta yanaruhusiwa kuwa `TunError::PermissionDenied`. Crate haishikii haki yake; ikiwa unahitaji kuongeza haki au kufanya huduma, unaweza kutumia sifa ya `hot` ya `itun` pamoja na [elev](https://crates.io/crates/elev).

## Kiungo

### `LinuxTun::open`

Inatengeneza kifaa na kurudisha `(LinuxTunCtl, Vec<LinuxTunQueue>)`. Inarudisha hitilafu wakati muundo si sahihi, idadi ya mistari inapita 256, utegemezaji wa kichwa hauwezi kushika kichwa cha virtio, jiometri inapita ganda la puli au mtiririko wa mfumo wa kompyuta unashindwa.

### `LinuxTunQueue`

Inatekeleza `TunQueue<Batch = PktBatch>`, inaipa `queue_idx`, `recv_batch`, `send_batch`. Mistari lazima zifungwe kwa kiini huria.

### `LinuxTunCtl::set_up`

Tumia `SIOCGIFFLAGS` / `SIOCSIFFLAGS` kubadilisha `IFF_UP` tu, kudumisha alama nyingine, na kurahisisha picha za maelezo na njia.

### `LinuxTunCtl::udp_gso`

Inaripoti ikiwa kifaa kinakubali `TUN_F_USO6`. Tu ikiwa ni kweli, upande wa kutumia hufanana sehemu za UDP.

### Utekelezaji wa `TunCtl` wa `LinuxTunCtl`

Inaipa `name`, `if_idx`, `mtu`, `set_mtu`, `add_addr`, `del_addr`, `addr_li`, `add_route`, `del_route`, `route_li`, `norm_route`. MTU haiwezi kuwa juu ya thamani iliyofunguliwa; kufuta maelezo na njia kunalinganishwa kwa utambulisho wa kifaa, kutokuwepo kunachukuliwa kama mafanikio.

## Utegemeo

- [itun_trait](https://crates.io/crates/itun_trait): mistari, ukuta wa udhibiti na aina za maelezo.
- [itun_pkt](https://crates.io/crates/itun_pkt): puli, uchanganuzi wa IPv6, checksum na GRO/GSO.
- [hio](https://atomgit.com/net3/hio): kusubiri maelezo ya faili kuwa tayari inayotolewa na sifa ya `watch`.
- [libc](https://crates.io/crates/libc): vitendo vya mfumo vya TUN ioctl na netlink.

## Maelezo ya Tathmini ya Mwingiliano

${ ./bench/detail.md }
