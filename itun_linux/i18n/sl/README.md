# itun_linux

Izvorno TUN-zaledje za Linux z več čakalnimi vrstami in pospeševanjem razkladanja.

Z `IFF_MULTI_QUEUE` vsakemu jedru dodeli samostojen deskriptor čakalne vrste, z `IFF_VNET_HDR` na mestu bere in piše glavo razkladanja virtio v rezerviranem območju glave paketa, prek izvornega `AF_NETLINK` pa upravlja naslove IPv6 in usmeritve.

Primerno je za izgradnjo prekrivnih omrežij ali programov za posredovanje v Linuxu, ki zahtevajo izključne čakalne vrste za vsako jedro, razkladanje GSO/GRO in majhne režijske stroške sistemskih klicev.

## Preskus zmogljivosti

${ ./bench.md }

## Ključne zmogljivosti

### Naprave in čakalne vrste

`LinuxTun::open` ustvari vmesnik TUN ter vrne krmilni ročaj in čakalne vrste, odprte v nastavljenem številu. Prva čakalna vrsta ustvari vmesnik, jedro pa mu dodeli ime; preostale čakalne vrste se pridružijo istemu vmesniku. Največje število čakalnih vrst je 256.

Ko je `vnet_hdr` omogočen, vsaka čakalna vrsta v rezerviranem območju glave paketa bere in piše 10-bajtni `virtio_net_hdr`; rezervirani prostor v glavi mora obsegati vsaj 10 bajtov.

Ob odpiranju naprave se poteka pogajanje o zmogljivostih razkladanja:

- Zahtevajo se `TUN_F_CSUM`, `TUN_F_TSO6` in `TUN_F_USO6`.
- Če starejše jedro zavrne `TUN_F_USO6`, se preklopi na razkladanje samo za TCP, naprava pa se še vedno običajno odpre; `LinuxTunCtl::udp_gso` sporoča, ali je na voljo razkladanje segmentacije UDP.
- Ko je `vnet_hdr` onemogočen, se maska razkladanja na ravni naprave nastavi na nič, da trajni vmesnik ne prevzame nastavitev prejšnjega procesa.

Ob odpiranju se z `RTM_NEWLINK` + `IFLA_GSO_MAX_SIZE` zgornja meja združevanja naprave zniža na »blok zaloge − rezervirani prostor v glavi − rezervirani prostor na repu«, da za skoraj 64 KiB velika združena branja ne zmanjka nosilnega bloka. Če starejše jedro tega atributa ne sprejme, se ga preskoči; izgubi se le en združen paket tik pod zgornjo mejo, kar ne vpliva na odpiranje naprave.

### Prejemanje paketov

Deskriptorji čakalnih vrst se odprejo z `O_NONBLOCK`. Pri vsakem prejemanju se enkrat poskusi neblokirajoče branje; prazna čakalna vrsta preda deskriptor funkciji `wait_raw_fd` iz `hio`, po pripravljenosti pa znova prebere, brez aktivnega anketiranja.

Ko je `vnet_hdr` omogočen, se uporabi dvostopenjski `readv`: prvi del bere neposredno v rezervirano območje glave paketa, drugi pa priključi večkrat uporabljiv 64 KiB velik medpomnilnik za preliv. Superpaket GSO, ki preseže prvi iovec, se samo enkrat kopira v blok zaloge, ki ga lahko sprejme, nato pa se običajno odda.

Po prejemu paketa:

- Dekodira se glava virtio in odstrani 10-bajtno ogrodje; ogrodja, ki jih ni mogoče razčleniti, se takoj zavržejo.
- Paketi z deskriptorji GSO se po geometriji čakalne vrste razdelijo na običajne segmente; če razdelitev spodleti, se že dodani segmenti razveljavijo.
- Pri paketih z oznako `needs_csum` se kontrolna vsota dopolni na mestu, oznaka pa se počisti.
- Glede na ciljni naslov se izvede filtriranje povezavno-lokalnega in večoddajnega prometa, nato se izračuna zgoščena vrednost pretoka.

Čakalna vrsta, ki je pravkar prejela paket, pred zaustavitvijo in čakanjem še nekajkrat takoj ponovi poskus, da zmanjša število krogov razporejanja na enega na serijo; nedejavna čakalna vrsta se zaustavi že po prvem praznem branju.

Brez izvajalnega okolja `hio` čakalna vrsta vrne `NotSupported` in ne povzroči panike.

### Pošiljanje paketov

Ko `vnet_hdr` ni omogočen, `wire_ready` najprej pretvori pakete GSO in pakete, ki potrebujejo dopolnitev kontrolne vsote, v običajne pakete, pripravljene za neposredno pošiljanje v omrežje.

Ko je `vnet_hdr` omogočen:

- Najprej se odstranijo neveljavni deskriptorji, ki bi jih jedro zavrnilo, da en paket ne povzroči neuspeha celotnega kroga pisanja.
- Če so v seriji vsaj dva paketa, se združijo paketi istega pretoka; majhni segmenti se sestavijo v superpaket, ki ga jedro segmentira v enem koraku.
- Združevanje UDP je omogočeno le po uspešnem pogajanju o `TUN_F_USO6`.
- Za vsak paket se s stalno 10-bajtno delovno glavo izvede `writev`, ne da bi se spremenil izvirni paket.

Če med pošiljanjem pride do `EAGAIN`, se pošiljanje zaustavi in počaka na pripravljenost za pisanje. Kratko pisanje pomeni, da so nekateri bajti že odšli v omrežje; ta paket se ob napaki zavrže in se ne poskusi poslati znova.

### Krmilna ravnina

`LinuxTunCtl` prek izvornega `AF_NETLINK` dodaja in odstranjuje naslove IPv6 ter statične usmeritve, ne da bi klical `ip` ali `ifconfig`.

- Pri vnašanju naslova se omogoči `IFA_F_NODAD`, s čimer se preskoči zamuda zaradi zaznavanja podvojenih naslovov.
- Posnetka naslovov in usmeritev se osvežita ob odpiranju, vklopu ali izklopu vmesnika in sporu predpon; običajna dodajanja se vodijo v evidenci na podlagi potrditev jedra, po izbrisu naslova pa se posnetek usmeritev znova prebere, ker jedro hkrati odstrani prednostni izvorni naslov pritrjenih usmeritev.
- Za vsak naslov se ohrani le ena predpona; druga predpona istega naslova se najprej odstrani in nato doda, brisanje pa odstrani prednostni izvorni naslov pritrjenih usmeritev.
- Metrika `0` se normalizira v privzeto prioriteto jedra `1024`.
- Izbrišejo se le usmeritve, zabeležene v posnetku; usmeritve z istim ciljem, ki jih je ustvaril sistem ali drug proces, so varne pred nenamernim brisanjem.
- Ob onemogočanju razkladanja se maska naprave nastavi na nič.

## Uporaba

```rust
use itun_linux::{LinuxTun, LinuxTunQueue};
use itun_pkt::{PktBatch, PktPool};
use itun_trait::{TunCfg, TunCtl, TunQueue};

fn open(cfg: &TunCfg) -> Result<(itun_linux::LinuxTunCtl, Vec<LinuxTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = LinuxTun::open(cfg)?;
  // Naslovi in usmeritve začnejo veljati šele, ko je vmesnik v stanju up.
  ctl.set_up(true)?;
  if !ctl.udp_gso() {
    // Če z jedrom ni dogovorjeno razkladanje segmentacije UDP, pošiljateljska stran ne združuje datagramov UDP.
  }
  Ok((ctl, queue_li))
}

async fn serve(queue: &mut LinuxTunQueue, batch: &mut PktBatch) -> itun_trait::Result<()> {
  // Vsaka čakalna vrsta naj bo vezana na svoje jedro; tukaj je prikazan le klic prejemanja ene čakalne vrste.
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

Dodajanje in brisanje naslovov ter usmeritev prek krmilne ravnine:

```rust
use itun_trait::{Ipv6Cidr, Ipv6Route, TunCtl};

fn configure(ctl: &mut impl TunCtl) -> itun_trait::Result<()> {
  let cidr: Ipv6Cidr = "fd00::1/64".parse()?;
  ctl.add_addr(cidr)?;
  // Prednostni izvorni naslov mora biti naslov, ki je že prijavljen na tem vmesniku.
  ctl.add_route(Ipv6Route::new("fd00:1::/64".parse()?, Some(cidr.addr()), 100))?;
  Ok(())
}
```

## Dovoljenja

Odpiranje `/dev/net/tun`, klic `TUNSETIFF`, spreminjanje MTU in zastavic vmesnika ter dodajanje in brisanje naslovov in usmeritev prek netlink zahtevajo `CAP_NET_ADMIN`, zato se običajno izvaja kot root.

Ob nezadostnih dovoljenjih se napaka operacijskega sistema preslika v `TunError::PermissionDenied`. Knjižnica sama ne dviguje privilegijev; za dvig privilegijev ali izvajanje kot storitev lahko uporabite [elev](https://crates.io/crates/elev) skupaj z lastnostjo `hot` paketa `itun`.

## Programski vmesnik

### `LinuxTun::open`

Ustvari napravo in vrne `(LinuxTunCtl, Vec<LinuxTunQueue>)`. Napako vrne ob neveljavni konfiguraciji, več kot 256 čakalnih vrstah, premajhnem rezerviranem prostoru v glavi za glavo virtio, geometriji, ki presega blok zaloge, ali neuspešnem klicu operacijskega sistema.

### `LinuxTunQueue`

Implementira `TunQueue<Batch = PktBatch>` ter zagotavlja `queue_idx`, `recv_batch` in `send_batch`. Vsaka čakalna vrsta naj bo vezana na samostojno jedro.

### `LinuxTunCtl::set_up`

Z `SIOCGIFFLAGS` / `SIOCSIFFLAGS` preklopi samo `IFF_UP`, ohrani druge zastavice in osveži posnetka naslovov ter usmeritev.

### `LinuxTunCtl::udp_gso`

Sporoča, ali naprava sprejme `TUN_F_USO6`. Samo če je rezultat resničen, pošiljateljska stran združuje segmente UDP.

### Implementacija `TunCtl` za `LinuxTunCtl`

Zagotavlja `name`, `if_idx`, `mtu`, `set_mtu`, `add_addr`, `del_addr`, `addr_li`, `add_route`, `del_route`, `route_li` in `norm_route`. MTU ne sme biti višji od vrednosti ob odpiranju; brisanje naslovov in usmeritev se ujema po identiteti naprave, brisanje že neobstoječega naslova ali usmeritve pa šteje za uspeh.

## Odvisnosti

- [itun_trait](https://crates.io/crates/itun_trait): čakalne vrste, krmilna ravnina in tipi naslovov.
- [itun_pkt](https://crates.io/crates/itun_pkt): pomnilniške zaloge, razčlenjevanje IPv6, kontrolne vsote in GRO/GSO.
- [hio](https://atomgit.com/net3/hio): čakanje na pripravljenost deskriptorjev datotek, ki ga zagotavlja lastnost `watch`.
- [libc](https://crates.io/crates/libc): sistemski klici TUN ioctl in netlink.

## Podrobnosti preskusa zmogljivosti

${ ./bench/detail.md }
