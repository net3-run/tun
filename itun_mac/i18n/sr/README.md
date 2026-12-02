# itun_mac

macOS `utun` poštarska vektorska primopredaja i nativni BSD kontrolni backend.

Jednim sistenskim pozivom `recvmsg_x` / `sendmsg_x` iz XNU prenosi se do 64 paketa, a dve `iovec` sekcije razdvajaju 4-bajtne zaglavlje porodiце protokola i IPv6 teret; putanja primanja niti premješta niti poništava teret.

Kontrolna rava direktno koristi BSD `ioctl` i `PF_ROUTE` rutinske poruke, ne pokreće `ifconfig` niti `route` proces.

## Procjena performansi

${ ./bench.md }

## Ključne mogućnosti

### Poštarska primopredaja

Jedan `utun` kontrolni socket je jedan red, bez obzira na broj konfigurisanih redova; za višekernu upotrebu gornji sloj na istom redu radi haširanje po struji i širenje.

`MacTunQueue` pri otvaranju detektuje privatne simbole `recvmsg_x` i `sendmsg_x`:

- Kada su simboli dostupni, jednim pozivom premješta se do 64 paketa.
- Kada sandbox sakriva simbole, automatski se vraća na `recvmsg` / `sendmsg` po jedan po paketu.

Slotovi za primanje preodređuju pakete iz bazena; drugi iovec direktno ukazuje na teret paketa, prvi na 4-bajtne scratch prostor porodiće protokola. Jezgro nakon pisanja predaje samo stvarnu dužinu, ne kopira niti poništava.

Prilikom slanja svaki slot obnovi IPv6 oznaku porodiće, pa se šalje preko dvije iovec sekcije; jedan krug primanja prekriva te scratch slotove, pa se pri svakom slanju ponovo piše.

Prazan red se suspenduje kqueue čekanjem spremnosti preko `hio`; red koji je upravo primio pakete prvo odmah ponovi par puta pa tek onda suspenduje. Bez `hio` u radu vraća se `NotSupported`.

Dužina okvira koju slotovi za primanje mogu da smjeste određena je blokom bazena minus rezervacije zaglavlja i repa, pa `mtu_bound` može biti manje od veličine bloka; okviri koji premašuju granicu neće biti primljeni.

### Kontrolna rava

`MacTunCtl` upravlja uključivanjem/isključivanjem sučelja, MTU, IPv6 adresama i rutama:

- Oznake sučelja i MTU idu preko `SIOCGIFFLAGS` / `SIOCSIFMTU`.
- Adrese idu preko `SIOCAIFADDR_IN6` / `SIOCDIFADDR_IN6`, pri dodavanju sa `IN6_IFF_NODAD`.
- Rute idu preko `RTM_ADD` / `RTM_DELETE` na `PF_ROUTE` socket-u.

Zamjena prefiksa adrese prvo briše staru formu pa dodaje novu, jer Darwin prihvata dupli alias ali zadržava staru masku. Brisanje adrese ne mijenja rutinu u jezgru, samo iz briše zakucani primarni izvor iz snapshot-a: jezgro zadržava tu liniju i sistem bira drugi izvor adrese; ponovno pisanje umjesto toga može i obrisati rutu.

Prilikom zamjene prefiksa adrese, ruta koja ga zakucava prvo se snimi, a nakon ponovne ugradnje adrese ponovo se instalira:

- Neuspješno brisanje: snapshot se mijenja u oblik bez izvora.
- Brisanje uspješno ali ponovno dodavanje sa izvorom neuspješno: maksimalno se pokušava dodati ruta bez izvora da se izbjegne crna rupa odredišta; tek kada i taj fallback ne uspije, ukloni se iz snapshot-a.

Snapshot ruta zadržava samo jednu liniju po prefiksu odredišta, jer rutinski socket podudara po odredištu sa maskom. Ako pri dodavanju naiđe na `EEXIST`, to znači da već postoji ruta sa tim prefiksom, ali ne garantuje da ju je instalirao ovaj handle, pa se ne bilježi u snapshot; brisanje šalje samo odredišta bilježena u snapshot-u, izbjegavajući pogrešno brisanje domaćinovih ruta.

## Upotreba

`utun` naziv jedinice dodjeljuje jezgro, pa se prvo otvori red i dobi naziv, a zatim se naziv, MTU i gornja granica koju red može podnijeti proslijede kontrolnoj ravni:

```rust
use itun_mac::{MacTunCtl, MacTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(MacTunCtl, MacTunQueue), Box<dyn std::error::Error>> {
  let queue = MacTunQueue::open(cfg)?;
  // Kontrolna rava prvo primjenjuje MTU i podiže sučelje.
  let mut ctl = MacTunCtl::open(queue.name(), cfg.mtu, queue.mtu_bound())?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue))
}
```

Slanje i primanje paketa usklađeno je sa drugim backend-ovima:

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

## Dozvole

Kreiranje `utun` kontrolnog socket-a, mijenjanje oznaka sučelja i MTU, te dodavanje/brisanje adresa i ruta zahtijeva root dozvolu.

Kada dozvola nije dovoljna, greška se mapira na `TunError::PermissionDenied`. Crate ne diže sam dozvolu; kada je potrebno pokretanje kao sistemsku uslugu ili podizanje dozvole, može se kombinovati sa `hot` karakteristikom `itun` i [elev](https://crates.io/crates/elev).

## Sučelje

### `MacTunQueue::open`

Otvori `utun` red prema `TunCfg`. Prazno ime ili `utun` dozvoljava jezgru da dodijeli jedinicu; `utun<N>` traži naznačenu jedinicu. Neispravna konfiguracija, geometrija primanja koja ne stane u blok bazena ili neuspjelo podešavanje socket-a vraćaju grešku; neuspjelo podešavanje bafera ne utiče na otvaranje.

### `MacTunQueue::name`

Vrati naziv sučelja koji jezgro dodijeli.

### `MacTunQueue::mtu_bound`

Vrati najveći MTU koji se može primati s obzirom na trenutni blok bazena i rezervacije. Kontrolna rava koristi ovo da odbije MTU koji bi bio presječen pri primanju.

### `MacTunCtl::open`

Otvori kontrolnu ravu, primijeni MTU i podigni sučelje. `max_mtu` obično se proslijeđuje kao `queue.mtu_bound()`; MTU ispod minimalne vrijednosti IPv6 vraća `InvalidMtu`, iznad gornje granice vraća `NoSpace`.

### Implementacija `TunCtl` za `MacTunCtl`

Obezbeđuje `name`, `if_idx`, `mtu`, `set_mtu`, dodavanje/brisanje adresa i ruta te čitanje nazad. Brisanje adresa i ruta je idempotentno; rute se podudaraju po odredištu.

## Zavisnosti

- [itun_trait](https://crates.io/crates/itun_trait): redovi, kontrolna rava i tipovi adresa.
- [itun_pkt](https://crates.io/crates/itun_pkt): bazen, IPv6 analiza, checksum i segmentacija.
- [hio](https://atomgit.com/net3/hio): kqueue čekanje spremnosti koje obezbeđuje `watch` karakteristika.
- [libc](https://crates.io/crates/libc): Darwin kontrolni socket, ioctl i rutinske poruke.

## Detalji procjene performansi

${ ./bench/detail.md }
