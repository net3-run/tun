# itun_linux

Linux natyvus daugiaranžis TUN galinis taškas su iškėlimo pagreitintu.

Naudojant `IFF_MULTI_QUEUE` kiekvienam branduoliui susiejamas atskiras eilės deskryptorius, naudojant `IFF_VNET_HDR` virtio iškėlimo antraštė skaitoma ir rašoma vietoje paketo antraštės rezervuotoje srityje, o IPv6 adresai ir maršrutai valdomi per natyvųjį `AF_NETLINK`.

Tinkama kuriant Linux aplinkoje branduoliui išskirtas eiles, reikalaujančioms GSO/GRO iškėlimo ir mažo sisteminių skambesių kaštų, tinkleliams ar perdavimo programoms.

## Greičio vertinimas

${ ./bench.md }

## Pagrindinės galimybės

### Įranga ir eilės

`LinuxTun::open` sukuria TUN sąsają ir grąžina valdymo deskriptorių bei konfigūracijoje nurodyto skaičiaus atidarytas eiles. Pirmoji eilė sukuria sąsają, kuriai pavadinimą priskiria branduolys; kitos eilės prijungiamos prie tos pačios sąsajos. Didžiausias eilių skaičius – 256.

Įjungus `vnet_hdr`, kiekviena eilė paketo antraštės rezervuotoje srityje skaito ir rašo 10 baitų `virtio_net_hdr`; antraštės rezervas turi būti bent 10 baitų.

Atidarant įrangą deramasi iškelto galimybės:

- Prašoma `TUN_F_CSUM`, `TUN_F_TSO6` ir `TUN_F_USO6`.
- Senam branduoliui atmetus `TUN_F_USO6` perjungama tik į TCP iškėlimą, įranga vis tiek sėkmingai atsidaro; `LinuxTunCtl::udp_gso` praneša, ar UDP segmentavimo iškėlimas prieinamas.
- Išjungus `vnet_hdr` įrangos lygio iškelto kaukė sučiupama, kad pastoviinė sąsaja neperimtų ankstesnio proceso konfigūracijos.

Atidarant per `RTM_NEWLINK` + `IFLA_GSO_MAX_SIZE` įrangos agregavimo viršijusis apribojamas iki „baseino blokas − antraštės rezervavimas − pabaigos rezervavimas", kad netrukdytų beveik 64 KiB agreguojamas skaitymas be nešiotojo. Senam branduoliui nepriimus šios savybės praleidžiama – prarandamas tik vienas agregatas, artimas viršutiniam ribojimui, tai neturi įtakos atidarymui.

### Paketų gavimas

Eilės deskryptorius atidaromas su `O_NONBLOCK`. Kiekvienam paketų gavimo bandymui atliekamas vienas neblokiruojantis skaitymas; tuščia eilė deskryptorių perdavimu į `hio` `wait_raw_fd`, pasirengus – kartojamas skaitymas, be tuščio apskritimo.

Įjungus `vnet_hdr` naudojamos dvi `readv` dalys: pirmoji tiesiogiai įskaitoma į paketo antraštės rezervuotąją sritį, antroji jungiasi su daugkartinės naudos 64 KiB pertekliaus buferiu. GSO superpaketas, viršijantis pirmąjį iovec, kopijuojamas tik kartą į jį talpinantį baseino bloką, tada normaliai pateikiamas.

Gautas paketas:

- Dekoduojama virtio antraštė, atskiriami 10 baitų rėmas; nepavykstanti išanalizuoti rėmas tiesiog metamas.
- Paketas su GSO deskryptoriumi, pagal eilės geometriją, skaidomas į įprastus segmentus; nepavykus – atstatomi jau pridėti segmentai.
- Paketas su `needs_csum` vietoje papildomas patikrinimo suma ir ženkliukas išvalomas.
- Pagal paskirties adresą atliekamas vietinio kanalo ir grupinio siuntimo filtravimas, tada apskaičiuojama srauto maišos reikšmė.

Eilė, ką tik gavusi paketą, atlieka kelis papildomus nedelsiamus pakartojimus, tada sustingsta ir laukia – sumažinti vieną planavimo eilės aptarnavimą per parciją; laukianti eilė sustingsta po pirmo tuščio skaitymo.

Neturint `hio` paleidimo, eilė grąžina `NotSupported`, nepanikuoja.

### Paketų siuntimas

Neįjungus `vnet_hdr`, pirmiausia per `wire_ready` paketus su GSO ir laukiančia patikrinimo suma perrašoma į tiesiogiai tinklus įkeliamus įprastus paketus.

Įjungus `vnet_hdr`:

- Pirmiausia pašalinami blogi deskryptoriai, kurių branduolis atmestų, kad vienas paketas nesugadintų visos rašymo ciklo.
- Turint bent du paketus parčiuje, sujungiami to paties srauto segmentai – maži segmentai sudaromi į superpaketą, kurį branduolis segmentuoja vieną kartą.
- UDP sujungimas įjungiamas tik sėkmingai susitarus dėl `TUN_F_USO6`.
- Kiekvienam paketui `writev` naudojama nuolat laikoma 10 baitų atidavimo antraštė, originalus paketas nemodifikuojamas.

Jei siunčiant gaunama `EAGAIN`, eilė sustabdoma ir laukiama, kol bus galima rašyti. Trumpas rašymas reiškia, kad dalis baitų jau išsiųsta į tinklą, todėl paketas kartu su klaida išmetamas ir bandymas iš naujo neatliekamas.

### Kontrolės pultas

`LinuxTunCtl` per natyvųjį `AF_NETLINK` prideda ir šalina IPv6 adresus bei statinius maršrutus, nekreipdamasis į `ip` ar `ifconfig`.

- Įdedant adresą įjungiamas `IFA_F_NODAD`, praleidžiamas dublikuoto adreso aptikimo vėlavimas.
- Adresų ir maršrutų nuotrauka atnaujinama atidarius, įjungus/įsijungus sąsają ir prieš konfliktą; paprastas pridėjimas registruojamas pagal branduolio patvirtinimą, pašalinus adresą perskaitomi maršrutų nuotraukos, nes branduolis vienu metu atšako užfiksuoto maršruto pagrindinį šaltinį.
- Vienam adresui išlaikomas tik vienas priešas; to paties adreso kitas priešas pirmiausia šalinamas, tada pridedamas – šalinimas išvalo užfiksuoto maršruto pagrindinį šaltinį.
- Metrikos `0` normalizuojama į branduolio numatytą prioritetą `1024`.
- Šalinami tik nuotraukoje įtraukti maršrutai; sistemos ar kito proceso sukurti tie patys tiksliniai maršrutai nepaklydžiai nešalinami.
- Išjungus iškėlimą, įrangos kaukė sučiupama.

## Naudojimas

```rust
use itun_linux::{LinuxTun, LinuxTunQueue};
use itun_pkt::{PktBatch, PktPool};
use itun_trait::{TunCfg, TunCtl, TunQueue};

fn open(cfg: &TunCfg) -> Result<(itun_linux::LinuxTunCtl, Vec<LinuxTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = LinuxTun::open(cfg)?;
  // Adresai ir maršrutai galioja tik kai sąsaja yra „up" būsenoje.
  ctl.set_up(true)?;
  if !ctl.udp_gso() {
    // Branduolis nesitarė dėl UDP segmentavimo iškėlimo – siuntimo pusė nesujungia UDP datagramų.
  }
  Ok((ctl, queue_li))
}

async fn serve(queue: &mut LinuxTunQueue, batch: &mut PktBatch) -> itun_trait::Result<()> {
  // Kiekviena eilė turėtų būti priskirta savo branduoliui; čia demonstruojamas tik vienos eilės paketų gavimo skambutis.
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

Kontrolės pulto adresų ir maršrutų pridėjimas/šalinimas:

```rust
use itun_trait::{Ipv6Cidr, Ipv6Route, TunCtl};

fn configure(ctl: &mut impl TunCtl) -> itun_trait::Result<()> {
  let cidr: Ipv6Cidr = "fd00::1/64".parse()?;
  ctl.add_addr(cidr)?;
  // Pagrindinis šaltinis turi būti jau šioje sąsajoje deklaruotas adresas.
  ctl.add_route(Ipv6Route::new("fd00:1::/64".parse()?, Some(cidr.addr()), 100))?;
  Ok(())
}
```

## Leidimai

Atidarant `/dev/net/tun`, `TUNSETIFF`, keičiant sąsajos MTU ir ženkliukus, per netlink pridedant ir šalinant adresus ir maršrutus, reikalingas `CAP_NET_ADMIN`; paprastai paleidžiamą kaip šaknis.

Nepakankamam leidimui OS klaida supažinama į `TunError::PermissionDenied`. Crate pats neleidžia; jei reikia didesnių teisių ar paslaugavimo, galima derinti su `itun` `hot` savybe ir [elev](https://crates.io/crates/elev).

## Sąsaja

### `LinuxTun::open`

Sukuria įrangą ir grąžina `(LinuxTunCtl, Vec<LinuxTunQueue>)`. Klaida grąžinama, kai konfigūracija negalioja, eilių skaičius didesnis nei 256, antraštės rezervavimas netalpa virtio antraštės, geometrija viršija baseino bloko, arba OS skambutis nepavyksta.

### `LinuxTunQueue`

Įgyvendina `TunQueue<Batch = PktBatch>`, pateikia `queue_idx`, `recv_batch`, `send_batch`. Eilės turėtų būti priskirtos atskiriems branduoliams.

### `LinuxTunCtl::set_up`

Per `SIOCGIFFLAGS` / `SIOCSIFFLAGS` keičiamas tik `IFF_UP`, kiti ženkliukai išlaikomi, atnaujinami adresų ir maršrutų nuotraukos.

### `LinuxTunCtl::udp_gso`

Praneša, ar įranga priima `TUN_F_USO6`. Tik kai teisinga, siuntimo pusė sujungia UDP segmentus.

### `LinuxTunCtl` `TunCtl` įgyvendinimas

Pateikia `name`, `if_idx`, `mtu`, `set_mtu`, `add_addr`, `del_addr`, `addr_li`, `add_route`, `del_route`, `route_li`, `norm_route`. MTU negali būti didesnis nei atidarymo vertė; adresų ir maršrutų šalinimas atliekamas pagal įrangos tapatybę, jei jau nebeegzistuoja – laikoma sėkme.

## Priklausomybės

- [itun_trait](https://crates.io/crates/itun_trait): eilės, kontrolės pultas ir adresų tipai.
- [itun_pkt](https://crates.io/crates/itun_pkt): baseinas, IPv6 skaidymas, patikrinimo sumos ir GRO/GSO.
- [hio](https://atomgit.com/net3/hio): `watch` savybės pateikiamas failo deskryptoriaus pasirengimo laukimas.
- [libc](https://crates.io/crates/libc): TUN ioctl ir netlink sisteminių skambesių.

## Greičio vertinimo detalės

${ ./bench/detail.md }
