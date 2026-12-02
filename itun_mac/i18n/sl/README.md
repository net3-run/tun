# itun_mac

macOS `utun` – skupinska vektorska izmenjava (prejem in pošiljanje) ter izvirni BSD nadzorni backend.

S pomočjo XNU-jevih `recvmsg_x` / `sendmsg_x` en sam sistemski klic prenese največ 64 datagramov; dva `iovec` odseka ločita 4-byte glavo protokolske družine od IPv6 naloge, prejemna pa pot naloge ne premika in ne počisti.

Nadzorna raven neposredno uporablja BSD `ioctl` in `PF_ROUTE` rutne poruke, ne zažene pa `ifconfig` ali `route` procesov.

## Ocena zmogljivosti

${ ./bench.md }

## Ključne zmogljivosti

### Skupinski prejem in pošiljanje

En `utun` nadzorni vtič je ena vrsta, ne glede na število konfiguriranih vrst; kadar je potrebno večjedrno delovanje, zgornja plast razvejava po tokovnem hashu na eni vrsti.

`MacTunQueue` ob odpiranju preveri privates simbole `recvmsg_x` in `sendmsg_x`:

- Kadar so simboli na voljo, en klic premakne največ 64 paketov.
- Kadar peščik skrije simbole, se samodejno povrne na po en `recvmsg` / `sendmsg` na paket.

Prejemni sloti predhodno dodelijo pakete iz skladišča; drugi iovec neposredno kaže na nalog paketa, prvi pa na 4-byte scratch področje protokolske družine. Ko jedro konča pisanje, se odda le dejanska dolžina – brez kopiranja in brez ničenja.

Pri pošiljanju vsak slot obnovi IPv6 družbeno oznako, nato pošlje z dvema iovec odseoma; en prejemni krog prepiše te scratch slot, zato se pri vsakem pošiljanju znova zapiše.

Praze vrste se prek `hio` kqueue čakanja na pripravljenost ustavijo; vrsta, ki je pravkar prejela pakete, najprej opravi nekaj takojšnjih ponovnih poskusov, nato se ustavi. Brez `hio` pogonskega okolja se vrne `NotSupported`.

Dolžino okvira, ki ga prejemni slot lahko vsebuje, določa blok skladišča minus rezerva glave in repa, zato je `mtu_bound` lahko manjši od velikosti bloka; okviri, ki presegajo mejo, se ne prejmejo.

### Nadzorna raven

`MacTunCtl` upravlja vklop/izklop vmesnika, MTU, IPv6 naslove in rute:

- Zastavice vmesnika in MTU potekajo prek `SIOCGIFFLAGS` / `SIOCSIFMTU`.
- Naslovi potekajo prek `SIOCAIFADDR_IN6` / `SIOCDIFADDR_IN6`, ob dodajanju z `IN6_IFF_NODAD`.
- Rute potekajo prek `RTM_ADD` / `RTM_DELETE` na `PF_ROUTE` vtiču.

Pri menjavi predpone naslova se najprej izbriše stara oblika, nato doda, ker Darwin sprejme drugi alias, a ohrani staro masko. Brisanje naslova ne prepiše jedrskega rutnega vnosa, ampak le izbriše pripeto izbirno izvirno v posnetku: jedro ohrani vnos in sistemu omogoči izbiro drugega izvornega naslova; prepis bi ruto pravzaprav izbrisal.

Pri menjavi predpone naslova se pripeta ruto najprej ujameta, nato pa po ponovni namestitvi naslova znova namesti:

- Brisanje ni uspelo: posnetek se spremeni v obliko brez izvora.
- Brisanje je uspelo, ponovno dodajanje z virom pa ni: po najboljših močih se doda ruto brez izvora, da se izogne slemni temi namena; le če tudi ta nadomestitev ne uspe, se vnos iz posnetka odstrani.

Posnetek rut ohrani le en vnos na vsako namensko predpono, ker rutni vtič ujema po namenu z maso. Dodajanje, ki naleti na `EEXIST`, pomeni, da ruto s to predpono že obstaja, ni pa zagotovljeno, da jo je namestil ta ročaj, zato se ne zapiše v posnetek; brisanje se izvede le za namene, zabeležene v posnetku, da se izogne nepremišljenemu brisanju gostiteljevih lastnih rut.

## Uporaba

Jedro dodeli `utun` enotsko ime, zato se najprej odpre vrsto da se dobi ime, nato se ime, MTU in zgornja meja zmogljivosti vrste izročita nadzorni ravni:

```rust
use itun_mac::{MacTunCtl, MacTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(MacTunCtl, MacTunQueue), Box<dyn std::error::Error>> {
  let queue = MacTunQueue::open(cfg)?;
  // Nadzorna raven najprej upošteva MTU in vzpostavi vmesnik.
  let mut ctl = MacTunCtl::open(queue.name(), cfg.mtu, queue.mtu_bound())?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue))
}
```

Prejem in pošiljanje sta skladna z drugimi backendi:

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

## Privilegiji

Ustvarjanje `utun` nadzornih vtičev, spreminjanje zastavic vmesnika in MTU ter dodajanje/odstranjevanje naslovov in rut zahtevajo root privilegije.

Kadar privilegije niso zadostne, se napaka preslika v `TunError::PermissionDenied`. Crate se ne samostojno poveliča; kadar je treba zagnati kot sistemsko storitev ali poveličiti, se lahko s `hot` lastnostjo `itun` uporabi [elev](https://crates.io/crates/elev).

## Vmesnik

### `MacTunQueue::open`

Odpre `utun` vrsto po `TunCfg`. Prazno ime ali `utun` pusti jedru dodeliti enoto; `utun<N>` zahteva določeno enoto. Napaka se vrne ob neveljavnih nastavitvah, kadar prejemna geometrija ne ustreza bloku skladišča ali ob neuspehu nastavitev vtiča; neuspeh pri uravnavanju buferjev ne vpliva na odpiranje.

### `MacTunQueue::name`

Vrne jedru dodeljeno ime vmesnika.

### `MacTunQueue::mtu_bound`

Vrne največji MTU, ki ga mogoče prejeti glede na trenutni blok skladišča in rezerve. Nadzorna raven ga uporablja za zavrnitev MTU, ki bi bil ob prejemu trunciran.

### `MacTunCtl::open`

Odpre nadzorno raven, upošteva MTU in vzpostavi vmesnik. `max_mtu` se običajno poda kot `queue.mtu_bound()`; MTU pod IPv6 minimalno vrednostjo vrne `InvalidMtu`, nad zgornjo mejo pa `NoSpace`.

### `TunCtl` implementacija `MacTunCtl`

Ponuja `name`, `if_idx`, `mtu`, `set_mtu`, dodajanje in odstranjevanje naslovov in rut ter ponovno branje. Brisanje naslovov in rut je oboje idempotentno; rute se ujemajo po namenu.

## Odvisnosti

- [itun_trait](https://crates.io/crates/itun_trait): vrste, nadzorna raven in tipi naslovov.
- [itun_pkt](https://crates.io/crates/itun_pkt): skladišče, IPv6 razlaga, kontrolna vsota in fragmentacija.
- [hio](https://atomgit.com/net3/hio): kqueue čakanje na pripravljenost, ki ga zagotavlja lastnost `watch`.
- [libc](https://crates.io/crates/libc): Darwin nadzorni vtiči, ioctl in rutne poruke.

## Podrobnosti ocene zmogljivosti

${ ./bench/detail.md }
