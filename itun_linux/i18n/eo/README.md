# itun_linux

Nativa Linuxa multifila kaj elŝutacelerita TUN-malantaĵo.

Per `IFF_MULTI_QUEUE` sendependajn filpriskribojn ligas al ĉiu kerno, per `IFF_VNET_HDR` legas kaj skribas virtio-elŝutajn kapojn in-situ en la rezervita zono de la paketa kapo, kaj per nativa `AF_NETLINK` administras IPv6-adresojn kaj itinerojn.

Sube por konstrui en Linux ekskluzivajn per-kernajn filojn, postulantajn GSO/GRO-elŝuton kaj malgrandan sistemevokovoston por supermetitaj retoj aŭ transdonprogramoj.

## Rendimentpruvo

${ ./bench.md }

## Kernoaj Kapabloj

### Aparatoj kaj Filoj

`LinuxTun::open` kreas TUN-interfacon, revenante kontrolan pozen kaj filojn malfermitajn laŭ la konfigura kvanto. La unua filo kreas la interfacon kaj la kerno asignas nomon; la restaj filoj aldoniĝas al la sama interfacon; la filnombreta limo estas 256.

Kiam `vnet_hdr` estas aktivita, ĉiu filo legas kaj skribas 10-bytajn `virtio_net_hdr` en la rezervita zono de la paketa kapo; la kaprezervo devas esti almenaŭ 10 bajtoj.

Ĉe la malfermo de la aparato, elŝutaj kapabloj interkonsiliĝas:

- Oni petas `TUN_F_CSUM`, `TUN_F_TSO6` kaj `TUN_F_USO6`.
- Kiam malnova kerno rifuzas `TUN_F_USO6`, oni renversas al nur TCP-elŝuto; la aparato ankoraŭ normale malfermiĝas. `LinuxTunCtl::udp_gso` raportas ĉu UDP-segmenta elŝuto estas disponebla.
- Kiam `vnet_hdr` estas malaktivita, la aparatnivelela elŝuta masko nuligiĝas, por eviti ke daŭra interfacon retenu la antaŭproceza konfiguron.

Ĉe malfermo, per `RTM_NEWLINK` + `IFLA_GSO_MAX_SIZE` la aparato-agregada limo prematas al "pulkajo − kaprezervo − virezervo", por eviti ke proksima al 64 KiB agregata lego ne havu ŝarĝejon. Kiam malnova kerno ne akceptas tiun atributon, oni ĝin superiras, perdas nur unu agregadon tre proksiman al la limo, sen aﬁli al malfermo.

### Paketa Ricevo

Filpriskriboj malfermiĝas per `O_NONBLOCK`. Ĉe ĉiu paketa ricevo unu nebloka lego provatas; malplena filo transdonas la priskribojn al `wait_raw_fd` de `hio`, kaj post pretiĝo legas denove, sen vana polulado.

Kiam `vnet_hdr` estas aktivita, oni uzas du partojn da `readv`: la unua parto rekte legas en la rezervitan zonon de la paketa kapo, la dua aldonas reuzeblan 64 KiB-trafluan kuŝejon. GSO-supera paketo superanta la unuan iovec kopias nur unufoje al la pulkajo kiu ĝin enhavas, kaj poste normale transdoniĝas.

Post ricevo de paketo:

- Oni dekodas la virtio-kapon, forigas la 10-bytan kadron; ne analizebla kadro simple forĵetiĝas.
- Paketoj kun GSO-priskribo dividiĝas laŭ filgeometrio en ordinajn segmentojn; ĉe malsukceso de dividado, jam aldonitaj segmentoj restaratas.
- Paketoj kun `needs_csum` ricevas kompletan kontrolosumon in-situ kaj la marko forigiĝas.
- Filtrado laŭ celadreso por liga-locale/grupdifuzo, poste kalkulo de flua haŝo.

Filoj kiuj ĵus ricevis paketojn faras kelkajn ekstremitajn senmomentajn riprovojn antaŭ pendigo, por redukti unu planaditan revenon por ĉiu lota; senaktivaj filoj pendigas post la unua maldensa lego.

Sen `hio`-funkciado, filoj revenas `NotSupported`, sen paniko.

### Paketa Sendado

Kiam `vnet_hdr` ne estas aktivita, unue `wire_ready` re-skribas GSO-paketojn kaj tiujn postantajn kompletigi kontrolosumon al ordinaj paketoj rekte enreteblaj.

Kiam `vnet_hdr` estas aktivita:

- Unue forigas malbonajn priskribojn kiujn la kerno rifuzus, por eviti ke unu paketo malsukcesigu la tutan skribofaŝon.
- Kiam en la lota estas almenaŭ du paketoj, samfluaj kongruoj okazas: malgrandaj segmentoj kombinatas en superpaketojn, kiujn la kerno segmentas en unufoje.
- UDP-kongruoj aktivigas nur post sukcesa interkonsilo de `TUN_F_USO6`.
- Ĉiu paketo uzas daŭran 10-bytan kroĉkapon por `writev`, sen modifado de la originala paketo.

Ĉe `EAGAIN` dum sendado, la procezo pendigas atendante skribo-prontiĝon. Kurta skribo indikas ke iuj bajtoj jam estis enretigitaj; tiu paketo forĵetiĝas kun la eraro, sen riprovo.

### Kontola Plano

`LinuxTunCtl` aldonas kaj forigas IPv6-adresojn kaj statitajn itinerojn per nativa `AF_NETLINK`, sen voki `ip` aŭ `ifconfig`.

- Ĉe adreso-injekto, `IFA_F_NODAD` aktivigas, saltante la duoblan adresan detekan atenton.
- Adresaj kaj iteraĵaj fotoj ĝisdatiĝas ĉe malfermo, interfacon aktiveco/malkativeco kaj prefiksa konflikto; ordinaj aldonoj registras laŭ kerna konfirmo, kaj post forigo de adreso la iteraĵa foto re-legiĝas, ĉar la kerno samtempe malfiksis la preferatan fonton de pikitaj iteraĵoj.
- Unu adreso tenas nur unu prefikson; alia prefikso por la sama adreso unue forigiĝas kaj poste aldoniĝas; la forigo forigas la preferatan fonton de pikitaj iteraĵoj.
- metric `0` normaliĝas al la kerna defalta prioriteto `1024`.
- Nur iteraĵoj registritaj en la foto forigiĝas; samcelaj iteraĵoj kreitaj de la sistemo aŭ alia procezo ne forĵetiĝas per eraro.
- Ĉe malaktivo de elŝuto, la aparato-masko nuligiĝas.

## Uzado

```rust
use itun_linux::{LinuxTun, LinuxTunQueue};
use itun_pkt::{PktBatch, PktPool};
use itun_trait::{TunCfg, TunCtl, TunQueue};

fn open(cfg: &TunCfg) -> Result<(itun_linux::LinuxTunCtl, Vec<LinuxTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = LinuxTun::open(cfg)?;
  // Adresoj kaj iteraĵoj validiĝas nur post kiam la interfacon estas en la stato up.
  ctl.set_up(true)?;
  if !ctl.udp_gso() {
    // Se la kerno ne interkonsilis UDP-segmenta elŝuton, la sendoflanka ne kombinos UDP-datogramejn.
  }
  Ok((ctl, queue_li))
}

async fn serve(queue: &mut LinuxTunQueue, batch: &mut PktBatch) -> itun_trait::Result<()> {
  // Ĉiu filo devus ligiĝi al sia propra kerno; ĉi tie nur la paketa ricevo de unu filo montriĝas.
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

Ado kaj forigo de adresoj kaj iteraĵoj sur la kontola plano:

```rust
use itun_trait::{Ipv6Cidr, Ipv6Route, TunCtl};

fn configure(ctl: &mut impl TunCtl) -> itun_trait::Result<()> {
  let cidr: Ipv6Cidr = "fd00::1/64".parse()?;
  ctl.add_addr(cidr)?;
  // La preferata fonto devus esti adreso jam deklarita ĉi tiu interfacon.
  ctl.add_route(Ipv6Route::new("fd00:1::/64".parse()?, Some(cidr.addr()), 100))?;
  Ok(())
}
```

## Permesoj

Malfermi `/dev/net/tun`, `TUNSETIFF`, modifi interfacon MTU kaj flagojn, kaj aldoni/forigi adresojn kaj iteraĵojn per netlink, ĉio postulas `CAP_NET_ADMIN`; kutime ekzistas kiel root.

Ĉe manko de rajtoj, operacisistemaj eraroj mapigiĝas al `TunError::PermissionDenied`. La crate ne mem plialtigas rajtojn; por plialtigo aŭ servigo, uzebla kun la `hot`-trajto de `itun` kun [elev](https://crates.io/crates/elev).

## Interfacoj

### `LinuxTun::open`

Kreas la aparaton kaj revenas `(LinuxTunCtl, Vec<LinuxTunQueue>)`. Eraro revenas kiam konfiguro nevalida, filnombro super 256, kaprezervo ne enhavas virtio-kapon, geometrio superas pulkajon, aŭ operacisistema voko malsukcesas.

### `LinuxTunQueue`

Realigas `TunQueue<Batch = PktBatch>`, provante `queue_idx`, `recv_batch`, `send_batch`. Filoj devus ligiĝi al sendependaj kernoj.

### `LinuxTunCtl::set_up`

Per `SIOCGIFFLAGS` / `SIOCSIFFLAGS` nur ŝaltas `IFF_UP`, konservas aliajn flagojn, kaj ĝisdatigas la adresan kaj iteraĵan foton.

### `LinuxTunCtl::udp_gso`

Raportas ĉu la aparato akceptas `TUN_F_USO6`. Nur kiam vera, la sendoflanka kombinas UDP-segmentojn.

### `TunCtl`-implanto de `LinuxTunCtl`

Provante `name`, `if_idx`, `mtu`, `set_mtu`, `add_addr`, `del_addr`, `addr_li`, `add_route`, `del_route`, `route_li`, `norm_route`. MTU ne povas esti pli alta ol la malferma valoro; forigo de adresoj kaj iteraĵoj kongruas laŭ aparata identeco; neegzisto konsideratas sukceso.

## Dependaj

- [itun_trait](https://crates.io/crates/itun_trait): filoj, kontola plano kaj adresaj tipoj.
- [itun_pkt](https://crates.io/crates/itun_pkt): pulo, IPv6-analizo, kontrolosumo kaj GRO/GSO.
- [hio](https://atomgit.com/net3/hio): dosi-priskriboj-preta atendo provita de la `watch`-trajto.
- [libc](https://crates.io/crates/libc): TUN ioctl kaj netlink sistemevoj.

## Detaloj de Rendimentpruvo

${ ./bench/detail.md }
