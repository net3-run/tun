# itun_mac

macOS `utun`: masuma vektor-I/O kaj nativa BSD-stirplana backendo.

Per XNU `recvmsg_x` / `sendmsg_x`, unuopa sistemo-voko translozas ĝis 64 datenojn, kaj per du `iovec`-segmentoj separas la 4-bajan protokolfamilian kapon de la IPv6-paŭto; la ricevvojo nek translozas nek nuligas la paŭton.

La stirplano rekte uzas BSD `ioctl` kaj `PF_ROUTE`-routerajn mesaĝojn, sen lanĉi `ifconfig`-n aŭ `route`-procezon.

## Rendimentaj pruvoj

${ ./bench.md }

## Esencaj kapabloj

### Masumaj send- kaj ricevopoj

Unu `utun` stir-ŝuko estas unu vico, sendepende de la konfigura vic-nombro; kiam plurkerneco bezonatas, la supra nivelo dissendas per flu-hashado sur la ununura vico.

`MacTunQueue` ĉe malfermo serĉas privatajn simbolojn `recvmsg_x` kaj `sendmsg_x`:

- Kiam simboloj uzeblas, unu voko translozas ĝis 64 paŝtojn.
- Kiam sandbokso kaŝas simbolojn, aŭtomate retroiras al `recvmsg` / `sendmsg` po unu paŝto.

Ricev-slagoj antaŭ-alogas pulajn paŝtojn; la dua `iovec` rekte indikas la paŝta paŭton, la unua la 4-bajan protokolfamilian krusan areon. Post kerna skribo nur la fakta longo estas komitita — nek kopio nek nuligo.

Sendado restarigas la IPv6-familan markon ĉiu slago, tiam sendas per du `iovec`-segmentoj; unu ricev-rondo kovras tiujn krusajn slagojn, do ĉiu sendado reinformigas ilin.

Malsena vico suspendiĝas per `hio`-kqueue pret-atendo; vico kiu ĵus ricevis paŝtojn unue provas kelkfoje tuj, poste suspendiĝas. Sen `hio`-temporta medio, revenas `NotSupported`.

La kadrolongo kiun ricev-slago povas enhavi decidas per pulo-bloko minus kapo- kaj vosto-rezervoj; do `mtu_bound` povas esti pli malgranda ol la blokolongeco; kadroj super la limo ne estas ricevataj.

### Stirplano

`MacTunCtl` administras interfacojn (ŝalti/malŝalti), MTU-n, IPv6-adresojn kaj routerojn:

- Interfaco-flagoj kaj MTU iras per `SIOCGIFFLAGS` / `SIOCSIFMTU`.
- Adresoj iras per `SIOCAIFADDR_IN6` / `SIOCDIFADDR_IN6`; aldono portas `IN6_IFF_NODAD`.
- Routeroj iras per `RTM_ADD` / `RTM_DELETE` sur la `PF_ROUTE`-ŝuko.

Adresskambio de prefikso forigas la malnovan formon antaŭ aldono, ĉar Darwin akceptas duan aliason sed konservas la malnovan maskon. Adres-forigo ne redefinas kernalan routeran linion, nur en la snapŝoto forigas ĝian ankrivan ĉeffonton: la kerno konservas la linion kaj la sistemo elektas alian fontadreson; redefino eĉ forigus la routeron.

Ĉe addresskambio de prefikso, la routero kiu ĝin ankras kaptiĝas unue, kaj reinstaliĝas post adres-realdono:

- Forigo malsukcesas: snapŝoto ŝanĝiĝas al senfonta formo.
- Forigo sukcesas sed reinstalado kun fonto malsukcesas: kiel eble pleje reinstali senfontan routeron, por eviti celan nigran truon; nur se tiu ankaŭ malsukcesas oni forigas la eron el la snapŝoto.

La routera snapŝoto konservas nur unu eniron por ĉiu celprefikso, ĉar la routera ŝuko kongruas laŭ celo-pli-masoko. Aldono kun `EEXIST` signifas ke ekzistas routero havanta tiun prefikson, sed ne garantias ke ĝi estis instalita de ĉi tiu manipulo; do ĝi ne registriĝas en la snapŝoto; forigo sendas nur la celojn registritajn en la snapŝoto, por eviti felaĉon de la gastiganta propra routeroj.

## Uzo

`utun` unuonomojn asignas la kerno, do unue malfermu la vicon por akiri la nomon, tiam transdonu la nomon, MTU-n kaj la maksimumon kiun la vico povas porteblon al la stirplano:

```rust
use itun_mac::{MacTunCtl, MacTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(MacTunCtl, MacTunQueue), Box<dyn std::error::Error>> {
  let queue = MacTunQueue::open(cfg)?;
  // Stirplano unue aplikas MTU-n kaj ŝaltas la interfacon.
  let mut ctl = MacTunCtl::open(queue.name(), cfg.mtu, queue.mtu_bound())?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue))
}
```

Paŝto send- kaj ricevado estas kongrua al aliaj backendoj:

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

## Permesoj

Kreado de `utun` stir-ŝuko, modifado de interfaco-flagoj kaj MTU, al- kaj forigo de adresoj kaj routeroj bezonas root-permesojn.

Permeso-manko mapas erarojn al `TunError::PermissionDenied`. La pakaĵo ne mem plibonigas permesojn; kiam bezonatas ruli kiel sistemservo aŭ plibonigi permesojn, uzu [elev](https://crates.io/crates/elev) kun la `hot`-faro de `itun`.

## Interfaco

### `MacTunQueue::open`

Laŭ `TunCfg` malfermas `utun`-vicon. Malplena nomo aŭ `utun` lasas la kernon asigni la unuon; `utun<N>` postulas specifan unuon. Nelegala konfiguro, ricevpaŝta geometrio ne eniranta pulon-blokon aŭ ŝuko-agi-eraro rezultas eraron; bufer-tunada malsukceso ne influas la malfermon.

### `MacTunQueue::name`

Revenas la kerna-asignita interfaca nomo.

### `MacTunQueue::mtu_bound`

Revenas la maksimuma MTU ricev-ebla sub la nuna pulo-bloko kaj rezervoj. La stirplano per ĝi rifuzas MTU-n kiun ricevado trankonigus.

### `MacTunCtl::open`

Malfermas la stirplanon, aplikas MTU-n kaj ŝaltas la interfacon. `max_mtu` kutime estas `queue.mtu_bound()`; MTU sub la IPv6-minimumo revenas `InvalidMtu`, super la limo revenas `NoSpace`.

### La `TunCtl`-impliĝo de `MacTunCtl`

Provizas `name`, `if_idx`, `mtu`, `set_mtu`, adresa kaj routera al- kaj forigo kaj re-legadon. Adres- kaj routera forigo ambaŭ estas idempotentaj; routeroj kongruas laŭ celo.

## Dependoj

- [itun_trait](https://crates.io/crates/itun_trait): vicoj, stirplano kaj adrestipoj.
- [itun_pkt](https://crates.io/crates/itun_pkt): pulo, IPv6-analizo, kontrolsumoj kaj sekcioj.
- [hio](https://atomgit.com/net3/hio): kqueue pret-atendo provizita de la `watch`-faro.
- [libc](https://crates.io/crates/libc): Darwin stir-ŝukoj, `ioctl` kaj routeraj mesaĝoj.

## Detaloj de la rendimento-pruvo

${ ./bench/detail.md }
