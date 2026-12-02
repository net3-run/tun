# itun_linux

Linux izvorni višeredni TUN backend s offload ubrzanjem.

Preko `IFF_MULTI_QUEUE` veže se neovisni deskriptor reda za svaku jezgru, preko `IFF_VNET_HDR` na mjestu čita i piše virtio offload zaglavlje u rezerviranom području zaglavlja paketa, a preko izvornog `AF_NETLINK` upravlja IPv6 adresama i rutama.

Prikladno za izgradnju na Linuxu programa overlay mreže ili prosljeđivanja koji imaju ekskluzivne redove po jezgri, trebaju GSO/GRO offload i nizak trošak sustavnih poziva.

## Procjena performansi

${ ./bench.md }

## Ključne mogućnosti

### Uređaj i redovi

`LinuxTun::open` stvara TUN sučelje, vraća kontrolni handle i onoliko redova koliko je konfigurirano. Prvi red je zadužen za stvaranje sučelja, a ime mu dodjeljuje jezgra; ostali redovi pridružuju se istom sučelju; najviše redova je 256.

Kada je `vnet_hdr` omogućen, svaki red čita i piše 10 bajtova `virtio_net_hdr` u rezerviranom području zaglavlja paketa; rezervacija zaglavlja mora iznositi najmanje 10 bajtova.

Pri otvaranju uređaja pregovaraju se mogućnosti offloada:

- Zahtijevaju se `TUN_F_CSUM`, `TUN_F_TSO6` i `TUN_F_USO6`.
- Ako starija jezgra odbije `TUN_F_USO6`, vraća se na samo TCP offload, a uređaj se i dalje može normalno otvoriti; `LinuxTunCtl::udp_gso` izvješćuje je li UDP segmentni offload dostupan.
- Kada se `vnet_hdr` isključi, maska offloada na razini uređaja postavlja se na nulu kako bi se izbjeglo da trajno sučelje preuzme konfiguraciju prethodnog procesa.

Pri otvaranju se pomoću `RTM_NEWLINK` + `IFLA_GSO_MAX_SIZE` gornja granica agregacije uređaja spušta na "pool blok − rezervacija zaglavlja − rezervacija repa", kako bi se izbjeglo da pročitana agregacija blizu 64 KiB ostane bez nositelja. Ako starija jezgra ne prihvaća taj atribut, preskače se; gubi se samo jedna agregacija vrlo blizu gornje granice i to ne utječe na otvaranje.

### Primanje paketa

Deskriptor reda otvara se s `O_NONBLOCK`. Svako primanje paketa pokušava jedno neblokirajuće čitanje; prazan red predaje deskriptor funkciji `wait_raw_fd` iz `hio`, čita ponovno nakon što je spreman i ne vrti aktivnu petlju.

Kada je `vnet_hdr` omogućen, koriste se dva segmenta `readv`: prvi segment čita izravno u rezervirano područje zaglavlja paketa, drugi se nastavlja na višekratno upotrebljiv 64 KiB overflow međuspremnik. GSO superpaketi koji premašuju prvi iovec kopiraju se samo jednom u pool blok koji ih može primiti, a zatim se normalno predaju.

Nakon primitka paketa:

- Dekodira se virtio zaglavlje, uklanja 10-bajtni okvir; okviri koje nije moguće raščlaniti izravno se odbacuju.
- Paketi s GSO deskriptorom dijele se u obične segmente prema geometriji reda; ako dijeljenje ne uspije, poništavaju se već dodani segmenti.
- Paketi s `needs_csum` na mjestu dopunjuju kontrolni zbroj i uklanjaju oznaku.
- Filtrira se link-local/multicast prema odredišnoj adresi, zatim se izračunava hash toka.

Red koji je upravo primio paket napravi nekoliko dodatnih trenutačnih ponovnih pokušaja, zatim se suspendira i čeka, kako bi se smanjio jedan krug raspoređivanja po seriji; slobodan red suspendira se već nakon prvog praznog čitanja.

Kada nema `hio` runtimea, red vraća `NotSupported` i ne izaziva panic.

### Slanje paketa

Kada `vnet_hdr` nije omogućen, najprije se pomoću `wire_ready` GSO paketi i paketi kojima treba dopuniti kontrolni zbroj prepisuju u obične pakete spremne za izravno slanje na mrežu.

Kada je `vnet_hdr` omogućen:

- Najprije se uklanjaju loši deskriptori koje bi jezgra odbila, kako jedan paket ne bi prouzročio neuspjeh cijelog kruga pisanja.
- Kada serija sadrži najmanje dva paketa, izvodi se spajanje istog toka; mali segmenti spajaju se u superpaket, a jezgra ga segmentira jednim potezom.
- Spajanje UDP-a omogućuje se samo ako je `TUN_F_USO6` uspješno pregovaran.
- Za svaki paket koristi se stalno prisutno 10-bajtno scratch zaglavlje za `writev`, bez izmjene izvornog paketa.

Kada slanje naiđe na `EAGAIN`, suspendira se i čeka da pisanje bude spremno. Kratko pisanje znači da je dio bajtova već otišao na mrežu; taj se paket odbacuje zajedno s pogreškom i neće se ponovno pokušati.

### Kontrolna ravnina

`LinuxTunCtl` preko izvornog `AF_NETLINK` dodaje i uklanja IPv6 adrese i statičke rute, bez pozivanja `ip` ili `ifconfig`.

- Pri umetanju adrese omogućuje se `IFA_F_NODAD` i preskače odgoda provjere duplikata adrese.
- Snimke adresa i ruta osvježavaju se pri otvaranju, uključivanju/isključivanju sučelja i sukobu prefiksa; obično dodavanje evidentira se prema potvrdi jezgre, a nakon brisanja adrese ponovno se čita snimka ruta jer jezgra istodobno oslobađa preferirani izvor prikvačene rute.
- Za jednu adresu čuva se samo jedan prefiks; drugi prefiks iste adrese najprije se briše pa dodaje, a brisanje uklanja preferirani izvor prikvačene rute.
- metric `0` normalizira se na zadanu prioritetnu vrijednost jezgre `1024`.
- Brišu se samo rute zabilježene u snimci; rute istog odredišta koje je uspostavio sustav ili drugi procesi neće se slučajno izbrisati.
- Kada se offload isključi, maska offloada uređaja postavlja se na nulu.

## Upotreba

```rust
use itun_linux::{LinuxTun, LinuxTunQueue};
use itun_pkt::{PktBatch, PktPool};
use itun_trait::{TunCfg, TunCtl, TunQueue};

fn open(cfg: &TunCfg) -> Result<(itun_linux::LinuxTunCtl, Vec<LinuxTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = LinuxTun::open(cfg)?;
  // Adrese i rute stupaju na snagu tek nakon što je sučelje u stanju up.
  ctl.set_up(true)?;
  if !ctl.udp_gso() {
    // Ako jezgra nije pregovarala UDP segmentni offload, strana slanja neće spajati UDP datagrame.
  }
  Ok((ctl, queue_li))
}

async fn serve(queue: &mut LinuxTunQueue, batch: &mut PktBatch) -> itun_trait::Result<()> {
  // Svaki red treba biti vezan uz vlastitu jezgru; ovdje se prikazuje samo poziv za primanje paketa na jednom redu.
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

Kontrolna ravnina dodaje i uklanja adrese i rute:

```rust
use itun_trait::{Ipv6Cidr, Ipv6Route, TunCtl};

fn configure(ctl: &mut impl TunCtl) -> itun_trait::Result<()> {
  let cidr: Ipv6Cidr = "fd00::1/64".parse()?;
  ctl.add_addr(cidr)?;
  // Preferirani izvor mora biti adresa koja je već deklarirana na ovom sučelju.
  ctl.add_route(Ipv6Route::new("fd00:1::/64".parse()?, Some(cidr.addr()), 100))?;
  Ok(())
}
```

## Dozvole

Otvaranje `/dev/net/tun`, `TUNSETIFF`, izmjena MTU-a i zastavica sučelja te dodavanje i uklanjanje adresa i ruta putem netlinka zahtijevaju `CAP_NET_ADMIN`; obično se izvodi kao root.

Kada dozvole nisu dovoljne, pogreška operacijskog sustava preslikava se u `TunError::PermissionDenied`. Crate sam ne podiže privilegije; kada je potrebno podizanje privilegija ili servisni način rada, može se upotrijebiti [elev](https://crates.io/crates/elev) uz značajku `hot` od `itun`.

## Sučelje

### `LinuxTun::open`

Stvara uređaj i vraća `(LinuxTunCtl, Vec<LinuxTunQueue>)`. Pogreška se vraća kada je konfiguracija nevaljana, broj redova veći od 256, rezervacija zaglavlja ne može primiti virtio zaglavlje, geometrija prelazi pool blok ili poziv operacijskog sustava ne uspije.

### `LinuxTunQueue`

Implementira `TunQueue<Batch = PktBatch>` i pruža `queue_idx`, `recv_batch`, `send_batch`. Svaki red treba biti vezan uz zasebnu jezgru.

### `LinuxTunCtl::set_up`

Pomoću `SIOCGIFFLAGS` / `SIOCSIFFLAGS` prebacuje se samo `IFF_UP`, zadržavaju se ostale zastavice i osvježavaju snimke adresa i ruta.

### `LinuxTunCtl::udp_gso`

Izvješćuje prihvaća li uređaj `TUN_F_USO6`. Samo kada je to istinito, strana slanja spaja UDP segmente.

### Implementacija `TunCtl` za `LinuxTunCtl`

Pruža `name`, `if_idx`, `mtu`, `set_mtu`, `add_addr`, `del_addr`, `addr_li`, `add_route`, `del_route`, `route_li`, `norm_route`. MTU ne smije biti veći od vrijednosti pri otvaranju; brisanje adresa i ruta usklađuje se prema identitetu uređaja, a već nepostojeće smatra se uspjehom.

## Ovisnosti

- [itun_trait](https://crates.io/crates/itun_trait): redovi, kontrolna ravnina i tipovi adresa.
- [itun_pkt](https://crates.io/crates/itun_pkt): pool, IPv6 parsiranje, kontrolni zbroj i GRO/GSO.
- [hio](https://atomgit.com/net3/hio): čekanje na spremnost datotečnog deskriptora koje pruža značajka `watch`.
- [libc](https://crates.io/crates/libc): TUN ioctl i netlink sustavni pozivi.

## Detalji procjene performansi

${ ./bench/detail.md }
