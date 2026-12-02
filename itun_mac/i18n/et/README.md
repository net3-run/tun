# itun_mac

macOS `utun` vektoriline massiülekande- ja -vastuvõtuseade ning natiivne BSD juhtimistagumine.

XNU `recvmsg_x` / `sendmsg_x` ühe süsteemikõne kaudu kantakse üle kuni 64 andmepakki, kasutades kahte `iovec` lõiku 4-bütsilise protokolliperekonna pea ja IPv6 koormuse eraldamiseks; vastuvõtutee ei liiguta ega nullida koormust.

Juhtimistase kasutab otse BSD `ioctl`-i ja `PF_ROUTE` marsruudi sõnumeid, ilma et ta käitaks `ifconfig` või `route` protsesse.

## Soorituse hindamine

${ ./bench.md }

## Tuumavõimed

### Massiline saatmine ja vastuvõtt

Üks `utun` juhtimissõrmik on üks järjekord, olenemata konfigureeritud järjekordade arvust; mitmenuklea vajadusel hajutab ülemine kiht ühe järjekorra pealt voohäälitsuse alusel.

`MacTunQueue` avamisel tuvastab privaatsümboleid `recvmsg_x` ja `sendmsg_x`:

- Sümboolid oleks saadaval, siis üks kõne liigutab kuni 64 pakki.
- Kui liivakast varjab sümboleid, toimub automaatne tagasilükkumine ühe `recvmsg` / `sendmsg` kohta pakki.

Vastuvõtukohad eelregistreerivad pooli pakke; teine `iovec` viitab otse pakki koormusele, esimene 4-bütsilisele protokolliperekonna ajutisele alale. Pärast tuuma kirjutamist kinnitatakse ainult tegelik pikkus, kopierimata ega nullimiseta.

Kohatäitja iga saatmiskoha puhul taastatakse IPv6 perekonna märk, seejärel saadetakse kahe `iovec` lõiguga; üks vastuvõturünd kirjutab need ajutised kohad üle, seega iga saatmine kirjutab uuesti.

Tühjad järjekorrad peatuvad `hio` kqueue valmisoleku ootel; järjekorrad, mis pakke just vastu võtsid, teevad paar kohest katset enne peatamist. Ilma `hio` ajakavaeta tagastatakse `NotSupported`.

Vastuvõtukoha mahutav kaadripikkus määratakse pooli plaki vähendamisega pea- ja sabareserviga, mistõttu `mtu_bound` võib olla plaku suurusest väiksem; piiri ületavaid kaadreid ei vastu võeta.

### Juhtimistase

`MacTunCtl` haldab liidese seadistamist ja lõpetamist, MTU-d, IPv6 aadresse ja marsruute:

- Liidese lipud ja MTU toimuvad kaudu `SIOCGIFFLAGS` / `SIOCSIFMTU`.
- Aadressid toimuvad kaudu `SIOCAIFADDR_IN6` / `SIOCDIFADDR_IN6`, lisamisel koos `IN6_IFF_NODAD`-iga.
- Marsruudid toimuvad `PF_ROUTE` sõrmikul kaudu `RTM_ADD` / `RTM_DELETE`.

Aadressi prefiksimuudetus eemaldab esmalt vana kuju ja lisab seejärel uue, kuna Darwin aktsepteerib teist alias'i, kuid säilitab vana maski. Aadressi eemaldamine ei kirjuta tuuma marsruudi kirjet üle, vaid puhastab pildist vaid selle kinnitatud eelistatud allika: tuum säilitab kirje ja laseb süsteemil valida teise allika, ülekirjutamine võib aga marsruudi hoopis kustutada.

Aadressi prefiksimuudusel kinnitatud marsruud püütakse esmalt kinni, seejärel paigaldatakse uuesti, pärast aadressi taastamist:

- Kustutamine ebaõnnestus: pildist muudetakse allikata kujuks.
- Kustutamine õnnestus, kuid allikaga uuesti lisamine ebaõnnestus: püütame lisada allikata marsruudi, et vältida sihipaiga musta auku; ainult siis, kui ka see tagasilükkumine ebaõnnestub, eemaldatakse kirje pildist.

Marsruudi pildis säilitatakse iga sihtrühma prefiksi kohta ainult üks kirje, kuna marsruudi sõrmik sobitab sihtpunkti ja maski alusel. `EEXIST`-i kohtamine lisamisel tähendab, et prefiksi marsruut on juba olemas, kuid ei ole kindel, et see paigaldas just see käepide, seetõttu ei kirjuta seda pildile; kustutamine saadab ainult pildis registreeritud sihtpunkte, vältides peremehe oma marsruutide ärahõimist.

## Kasutamine

`utun` ühikunimed määrab tuum, seega avatakse esmalt järjekord nime saamiseks, seejärel antakse juhtimistasemele nimi, MTU ja järjekorra mahutav ülemine piir:

```rust
use itun_mac::{MacTunCtl, MacTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(MacTunCtl, MacTunQueue), Box<dyn std::error::Error>> {
  let queue = MacTunQueue::open(cfg)?;
  // Juhtimistase rakendab esmalt MTU ja toob liidese aktiivseks.
  let mut ctl = MacTunCtl::open(queue.name(), cfg.mtu, queue.mtu_bound())?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue))
}
```

Pakete saatmine ja vastuvõtt on ülejäänud tagumikega ühilduv:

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

## Volitused

`utun` juhtimissõrmiku loomine, liidese lupade ja MTU muutmine, aadresside ja marsruutide lisamine või eemaldamine nõuavad kõiki juurivolitusi.

Piirangute korral kuvatakse viga kujul `TunError::PermissionDenied`. Crate ei eskaleeri volitusi iseenesest; süsteemteenuse käitamise või volituste tõstmise korral on võimalik kasutada [elev](https://crates.io/crates/elev) koos `itun` `hot` omadusega.

## Liides

### `MacTunQueue::open`

Avab `TunCfg` järgi ühe `utun` järjekorra. Tühi nimi või `utun` laseb tuumal ühiku määrata, `utun<N>` palgib konkreetse ühiku. Tagastab vea, kui konfiguratsioon on vigane, vastuvõtu geomeetria ei mahu pooli plaki sisse või sõrmiku seadmine ebaõnnestub; buferi hõõrdmise viga ei mõjuta avamist.

### `MacTunQueue::name`

Tagastab tuuma määratud liidese nime.

### `MacTunQueue::mtu_bound`

Tagastab praeguse pooli plaki ja reservi alusel vastuvõetava suurima MTU. Juhtimistase kasutab seda, et tagasi lükata MTU väärtused, mis vastuvõtul lükatuksid.

### `MacTunCtl::open`

Avab juhtimistase, rakendab MTU ja toob liidese aktiivseks. `max_mtu` edastatakse tavaliselt väärtuse `queue.mtu_bound()` kujul; kui MTU on IPv6 miinimumist väiksem, tagastatakse `InvalidMtu`, kui ülempiirist suurem, siis `NoSpace`.

### `MacTunCtl` `TunCtl` rakendus

Pakub `name`, `if_idx`, `mtu`, `set_mtu`, aadresside ja marsruutide lisamist, eemaldamist ning lugemist tagasi. Aadresside ja marsruutide eemaldamine on mõlemal puhul idempotentne; marsruudid sobitatakse sihtpunkti alusel.

## Sõltuvused

- [itun_trait](https://crates.io/crates/itun_trait): järjekorrad, juhtimistase ja aadressitüübid.
- [itun_pkt](https://crates.io/crates/itun_pkt): pool, IPv6 parsimine, kontrollsumma ja fragmenteerimine.
- [hio](https://atomgit.com/net3/hio): `watch` omaduse pakutav kqueue valmisoleku ootus.
- [libc](https://crates.io/crates/libc): Darwin juhtimissõrmik, ioctl ja marsruudi sõnumed.

## Soorituse hindamise üksikasjad

${ ./bench/detail.md }
