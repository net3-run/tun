# itun_linux

Linuxi omane mitme järjekorraga ja offload-kiirendusega TUN-i taustsüsteem.

`IFF_MULTI_QUEUE` abil seotakse iga protsessori tuumaga eraldi järjekorra deskriptor, `IFF_VNET_HDR` abil loetakse ja kirjutatakse paketi päise reserveeritud alas kohapeal virtio offload-päist ning IPv6 aadresse ja marsruute hallatakse otsese `AF_NETLINK`i kaudu.

Sobib Linuxis selliste kattvõrkude või edastusprogrammide loomiseks, mis vajavad iga tuuma jaoks eksklusiivseid järjekordi, GSO/GRO-offloadi ja madalat süsteemikõnede üldkulu.

## Jõudluse hindamine

${ ./bench.md }

## Põhivõimed

### Seade ja järjekorrad

`LinuxTun::open` loob TUN-i liidese ning tagastab juhtpideme ja konfiguratsioonis määratud arvuga avatud järjekorrad. Esimene järjekord loob liidese ja tuum määrab sellele nime; ülejäänud järjekorrad lisatakse samale liidesele. Järjekordade ülemmäär on 256.

Kui `vnet_hdr` on lubatud, loeb ja kirjutab iga järjekord paketi päise reserveeritud alas 10-baidist `virtio_net_hdr` päist; päise reserveeritud ala peab olema vähemalt 10 baiti.

Seadme avamisel lepitakse kokku offload-võimekused:

- Taotletakse `TUN_F_CSUM`, `TUN_F_TSO6` ja `TUN_F_USO6` võimekust.
- Kui vana tuum lükkab `TUN_F_USO6` tagasi, lülitutakse ainult TCP-offloadile ja seade avaneb endiselt normaalselt; `LinuxTunCtl::udp_gso` teatab, kas UDP segmenteerimise offload on saadaval.
- Kui `vnet_hdr` on välja lülitatud, nullitakse seadme taseme offload-mask, et püsiv liides ei kasutaks eelmise protsessi konfiguratsiooni.

Avamisel vähendatakse `RTM_NEWLINK` + `IFLA_GSO_MAX_SIZE` abil seadme agregatsiooni ülemmäär väärtuseni “mäluplokk − päise reserveeritud ala − lõpu reserveeritud ala”, et peaaegu 64 KiB suuruse agregatsiooni lugemisel ei jääks ilma seda mahutavast plokist. Kui vana tuum seda atribuuti ei aktsepteeri, jäetakse see vahele; kaotatakse ainult üks ülemmäärale väga lähedal olev agregatsioon ja avamist see ei mõjuta.

### Pakettide vastuvõtmine

Järjekorra deskriptorid avatakse lipuga `O_NONBLOCK`. Iga vastuvõtmise puhul proovitakse üht mitteblokeerivat lugemist; tühi järjekord annab deskriptori `hio` funktsioonile `wait_raw_fd` ja pärast valmisolekut loetakse uuesti, ilma protsessorit raiskava küsitluseta.

Kui `vnet_hdr` on lubatud, kasutatakse kaheosalist `readv`-kõnet: esimene osa loeb otse paketi päise reserveeritud alasse ja teine kasutab korduvkasutatavat 64 KiB ülevoolupuhvrit. Esimest iovec'i ületav GSO-superpakett kopeeritakse ainult üks kord seda mahutavasse mäluplokki ja seejärel edastatakse töötlemisele tavapäraselt.

Pärast paketi saamist:

- Dekodeeritakse virtio päis ja eemaldatakse 10-baidine raamistus; parsimatu raamistusega paketid visatakse kohe ära.
- GSO-deskriptoriga paketid jagatakse järjekorra geomeetria järgi tavalisteks segmentideks; jagamise ebaõnnestumisel võetakse juba lisatud segmentide lisamine tagasi.
- `needs_csum` märkega pakettide kontrollsummad arvutatakse kohapeal lõpule ja märge kustutatakse.
- Sihtaadressi alusel filtreeritakse lingikohalikud ja multisaate paketid, seejärel arvutatakse voo räsi.

Järjekord, kust just pakette saadi, teeb enne ootele jäämist mõned kohesed korduskatsed, et vähendada iga grupi kohta ühe planeerimistsükli kulu; jõude olevad järjekorrad jäävad ootele juba pärast esimest tühja lugemist.

Kui `hio` käituskeskkonda pole, tagastab järjekord `NotSupported` ega tekita paanikat.

### Pakettide saatmine

Kui `vnet_hdr` pole lubatud, muudetakse kõigepealt `wire_ready` abil GSO-paketid ja kontrollsumma täiendamist vajavad paketid tavalisteks pakettideks, mida saab otse võrku saata.

Kui `vnet_hdr` on lubatud:

- Kõigepealt eemaldatakse vigased deskriptorid, mille tuum tagasi lükkaks, et üks pakett ei põhjustaks kogu kirjutusvooru ebaõnnestumist.
- Kui grupis on vähemalt kaks paketti, ühendatakse sama voo paketid: väikestest segmentidest moodustatakse superpakett, mille tuum korraga segmenteerib.
- UDP ühendamine lubatakse ainult pärast seda, kui `TUN_F_USO6` on edukalt kokku lepitud.
- Iga paketi puhul tehakse `writev`-kõne püsiva 10-baidise tööpäisega, ilma algset paketti muutmata.

Kui saatmine annab `EAGAIN`, jäädakse ootele, kuni kirjutamine on võimalik. Lühike kirjutamine tähendab, et osa baitidest on juba võrku saadetud; see pakett visatakse koos veaga ära ega proovita uuesti.

### Juhtimistasand

`LinuxTunCtl` lisab ja eemaldab IPv6 aadresse ning staatilisi marsruute otsese `AF_NETLINK`i kaudu, ilma käskusid `ip` või `ifconfig` kasutamata.

- Aadressi sisestamisel lubatakse `IFA_F_NODAD`, et jätta vahele korduvate aadresside tuvastamisest tulenev viivitus.
- Aadressite ja marsruutide hetktõmmiseid värskendatakse avamisel, liidese sisse- ja väljalülitamisel ning eesliitekonfliktide korral; tavalised lisamised arvestatakse tuuma kinnituse järgi. Pärast aadressi kustutamist loetakse marsruutide hetktõmmis uuesti, sest tuum eemaldab samal ajal kinnitatud marsruutidelt eelistatud lähteaadressi.
- Ühel aadressil säilitatakse ainult ühte eesliidet; sama aadressi teise eesliite korral kustutatakse see kõigepealt ja lisatakse seejärel uuesti, kusjuures kustutamine eemaldab kinnitatud marsruutidelt eelistatud lähteaadressi.
- Metrika `0` normaliseeritakse tuuma vaikeprioriteediks `1024`.
- Kustutatakse ainult hetktõmmises kirjeldatud marsruute; sama sihtkohaga marsruute, mille on loonud süsteem või muud protsessid, ei kustutata kogemata.
- Offloadi väljalülitamisel nullitakse seadme mask.

## Kasutamine

```rust
use itun_linux::{LinuxTun, LinuxTunQueue};
use itun_pkt::{PktBatch, PktPool};
use itun_trait::{TunCfg, TunCtl, TunQueue};

fn open(cfg: &TunCfg) -> Result<(itun_linux::LinuxTunCtl, Vec<LinuxTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = LinuxTun::open(cfg)?;
  // Aadressid ja marsruudid jõustuvad alles pärast seda, kui liides on sisse lülitatud.
  ctl.set_up(true)?;
  if !ctl.udp_gso() {
    // Kui tuumaga ei lepita kokku UDP segmenteerimise offloadi, ei ühendata saatmisel UDP-datagramme.
  }
  Ok((ctl, queue_li))
}

async fn serve(queue: &mut LinuxTunQueue, batch: &mut PktBatch) -> itun_trait::Result<()> {
  // Iga järjekord tuleks siduda oma tuumaga; siin näidatakse ainult ühe järjekorra pakettide vastuvõtmise kõnet.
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

Juhtimistasandi kaudu aadresside ja marsruutide lisamine ning eemaldamine:

```rust
use itun_trait::{Ipv6Cidr, Ipv6Route, TunCtl};

fn configure(ctl: &mut impl TunCtl) -> itun_trait::Result<()> {
  let cidr: Ipv6Cidr = "fd00::1/64".parse()?;
  ctl.add_addr(cidr)?;
  // Eelistatud lähteaadress peab olema aadress, mis on juba sel liidesel deklareeritud.
  ctl.add_route(Ipv6Route::new("fd00:1::/64".parse()?, Some(cidr.addr()), 100))?;
  Ok(())
}
```

## Õigused

`/dev/net/tun` avamine, `TUNSETIFF` kasutamine, liidese MTU ja lippude muutmine ning aadressite ja marsruutide lisamine või eemaldamine netlinki kaudu nõuavad õigust `CAP_NET_ADMIN`; tavaliselt käivitatakse programm root-kasutajana.

Kui õigused pole piisavad, vastendatakse operatsioonisüsteemi viga veaks `TunError::PermissionDenied`. Crate ei tõsta ise õigusi; kui on vaja õigusi tõsta või tarkvara teenusena käitada, saab koos `itun`i `hot`-omadusega kasutada [elev](https://crates.io/crates/elev).

## Liides

### `LinuxTun::open`

Loob seadme ja tagastab `(LinuxTunCtl, Vec<LinuxTunQueue>)`. Vea tagastatakse vigase konfiguratsiooni, rohkem kui 256 järjekorra, virtio päise jaoks liiga väikese päise reserveeritud ala, mäluplokki mitte mahtuva geomeetria või operatsioonisüsteemi kõne ebaõnnestumise korral.

### `LinuxTunQueue`

Implementeerib `TunQueue<Batch = PktBatch>` ning pakub meetodeid `queue_idx`, `recv_batch` ja `send_batch`. Iga järjekord tuleks siduda eraldi tuumaga.

### `LinuxTunCtl::set_up`

Lülitab `SIOCGIFFLAGS` / `SIOCSIFFLAGS` abil ainult `IFF_UP` lippu, säilitab ülejäänud lipud ja värskendab aadressite ning marsruutide hetktõmmiseid.

### `LinuxTunCtl::udp_gso`

Teatab, kas seade aktsepteerib `TUN_F_USO6`. Ainult sel juhul ühendab saatja UDP segmendid.

### `LinuxTunCtl` tüübi `TunCtl` implementatsioon

Pakub meetodeid `name`, `if_idx`, `mtu`, `set_mtu`, `add_addr`, `del_addr`, `addr_li`, `add_route`, `del_route`, `route_li` ja `norm_route`. MTU ei tohi olla avamisel määratud väärtusest suurem; aadresside ja marsruutide kustutamisel tehakse vastavus seadme identiteedi alusel ning juba olematu kirje kustutamist peetakse edukaks.

## Sõltuvused

- [itun_trait](https://crates.io/crates/itun_trait): järjekorrad, juhtimistasand ja aadressitüübid.
- [itun_pkt](https://crates.io/crates/itun_pkt): mäluplokid, IPv6 parsimine, kontrollsummad ja GRO/GSO.
- [hio](https://atomgit.com/net3/hio): `watch`-omaduse kaudu pakutav failideskriptori valmisoleku ootamine.
- [libc](https://crates.io/crates/libc): TUN-i ioctl- ja netlink-süsteemikõned.

## Jõudluse hindamise üksikasjad

${ ./bench/detail.md }
