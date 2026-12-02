# itun_mac

macOS `utun` masovni vektorski slanje i primanje te nativni BSD kontrolni pozadi.

Kroz XNU `recvmsg_x` / `sendmsg_x` jedan sustavni poziv prenosi do 64 paketa, a dvama `iovec` segmentima razdvajaju se 4-bajtne protokolske obitelji i IPv6 opterećenje; putanja primanja ne premješta ni ne poništava opterećenje.

Kontrolna ravnina izravno koristi BSD `ioctl` i `PF_ROUTE` rutne poruke, bez pokretanja `ifconfig` ili `route` procesa.

## Procjena performansi

${ ./bench.md }

## Ključne sposobnosti

### Masovno slanje i primanje

Jedan `utun` kontrolni soket jest jedna red, bez obzira na konfiguriran broj redova; kada je potrebno više jezgri, gornji sloj vrši fan-out po hashu toka na jednom redu.

`MacTunQueue` pri otvaranju detektira privatne simbole `recvmsg_x` i `sendmsg_x`:

- Kada su simboli dostupni, jedan poziv premješta do 64 paketa.
- Kada sandbox sakrije simbole, automatski se povlači na jedan `recvmsg` / `sendmsg` po paketu.

Slotovi za primanje preodvajaju pakete iz spremišta; drugi iovec izravno pokazuje na opterećenje paketa, a prvi na 4-bajtnu privremenu zonu protokolske obitelji. Nakon pisanja jezgra predaje samo stvarnu duljinu — bez kopiranja ni poništavanja.

Slanje na svakom slotu obnovi IPv6 oznaku obitelji, a zatim šalje kroz dva iovec segmenta; jedna vrsta primanja prekriće te privremene slotove, pa se pri svakom slanju ponovno upisuju.

Prazni redovi suspendiraju se kroz `hio` kqueue čekanje spremnosti; redovi koji su upravo primili pakete prvo izvrše nekoliko neposrednih ponovnih pokušaja prije suspenzije. Bez `hio` runtimea vraća se `NotSupported`.

Duljina okvira koju slot za primanje može primiti određena je veličinom bloka spremišta minus zaoblažne i repne rezerve, pa `mtu_bound` može biti manji od veličine bloka; okviri veći od granice ne primaju se.

### Kontrolna ravnina

`MacTunCtl` upravlja uključivanjem/isključivanjem sučelja, MTU, IPv6 adresama i rutama:

- Zastavice sučelja i MTU provode se kroz `SIOCGIFFLAGS` / `SIOCSIFMTU`.
- Adrese se provode kroz `SIOCAIFADDR_IN6` / `SIOCDIFADDR_IN6`, pri dodavanju uz `IN6_IFF_NODAD`.
- Rute se provode kroz `RTM_ADD` / `RTM_DELETE` na `PF_ROUTE` socketu.

Zamjena prefiksa adrese prvo briše stari oblik pa zatim dodaje novi, jer Darwin prihvaća dvostruki alias, ali zadržava staru masku. Brisanje adrese ne prepisuje rutni redak u jezgri, nego samo uklanja fiksirani preferirani izvor iz snapshota: jezgra zadržava taj redak i dopušta sustavu da odabere drugu izvorišnu adresu — ponovno pisanje, naprotiv, moglo bi izbrisati rutu.

Pri zamjeni prefiksa adrese, ruta fiksirana na nju prvo se uhvati, pa se ponovno postavi nakon vraćanja adrese:

- Neuspjelo brisanje: snapšot se promijeni u oblik bez izvora.
- Brisanje uspjelo ali ponovno dodavanje s izvorom nije: pokušava se ponovno dodati ruta bez izvora da se izbjegne crna rupa odredišta; taj se red uklanja iz snapšota tek ako i taj fallback nije uspio.

Rutski snapshot zadržava samo jednu stavku po odredišnom prefiksu, jer rutni soket uparuje prema odredištu i masci. `EEXIST` pri dodavanju znači da već postoji ruta koja posjeduje taj prefiks, ali ne jamči da ju je instalirao ovaj handle, pa se ne bilježi u snapshot; brisanje također šalje samo odredišta zapisana u snapshotu, kako bi se izbjeglo slučajno brisanje vlastitih ruta domaćina.

## Korištenje

`utun` jezgra dodjeljuje naziv jedinice, pa se prvo otvori red da se dobije naziv, a zatim se naziv, MTU i gornja granica koju red može podnijeti prebace kontrolnoj ravnini:

```rust
use itun_mac::{MacTunCtl, MacTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(MacTunCtl, MacTunQueue), Box<dyn std::error::Error>> {
  let queue = MacTunQueue::open(cfg)?;
  // Kontrolna ravnina prvo primijeni MTU i podigni sučelje.
  let mut ctl = MacTunCtl::open(queue.name(), cfg.mtu, queue.mtu_bound())?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue))
}
```

Slanje i primanje paketa ista je kao s drugim pozadi:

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

## Privilegije

Stvaranje `utun` kontrolnog soketa, promjena zastavica i MTU sučelja te dodavanje i brisanje adresa i ruta zahtijevaju root privilegije.

Nedovoljne privilegije preslikavaju se u `TunError::PermissionDenied`. Crate ne podiže privilegije sam; kada je potrebno pokretanje kao sustavna usluga ili podizanje privilegija, može se kombinirati s `itun` `hot` značajkom i [elev](https://crates.io/crates/elev).

## API

### `MacTunQueue::open`

Otvori `utun` red prema `TunCfg`. Prazan naziv ili `utun` dopuštaju jezgri da dodijeli jedinicu; `utun<N>` traži specificiranu jedinicu. Vraća se greška ako je konfiguracija nevažeća, ako geometrija primanja ne stane u blok spremišta ili ako postavke soketa ne uspiju; neuspjela optimizacija međuspremnika ne utječe na otvaranje.

### `MacTunQueue::name`

Vrati naziv sučelja koji je dodijelila jezgra.

### `MacTunQueue::mtu_bound`

Vraća maksimalni MTU koji se može primiti uz trenutni blok spremišta i rezerve. Kontrolna ravnina ga koristi kako bi odbila MTU koji bi se pri primanju skratio.

### `MacTunCtl::open`

Otvori kontrolnu ravninu, primijeni MTU i podigni sučelje. `max_mtu` se obično prenosi kao `queue.mtu_bound()`; MTU ispod IPv6 minimuma vraća `InvalidMtu`, iznad gornje granice vraća `NoSpace`.

### Implementacija `TunCtl` za `MacTunCtl`

Pruža `name`, `if_idx`, `mtu`, `set_mtu`, dodavanje i brisanje adresa i ruta te čitanje natrag. Brisanje adresa i ruta idempotentno je; rute se uparuju po odredištu.

## Ovisnosti

- [itun_trait](https://crates.io/crates/itun_trait): redovi, kontrolna ravnina i adresni tipovi.
- [itun_pkt](https://crates.io/crates/itun_pkt): spremište, IPv6 analiza, zbrojevi provjere i segmentacija.
- [hio](https://atomgit.com/net3/hio): kqueue čekanje spremnosti preko `watch` značajke.
- [libc](https://crates.io/crates/libc): Darwin kontrolni soket, ioctl i rutne poruke.

## Detalji procjene performansi

${ ./bench/detail.md }
