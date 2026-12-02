# itun_mac

Massivt vektorbasert mottak og sending med native BSD-styringsbakgrunn for macOS `utun`.

Med eit enkelt systemkall via XNU sine `recvmsg_x` / `sendmsg_x` flyttast opptil 64 datagram, og to `iovec`-segment skil den 4 byte store protokollfamilie-headen frå IPv6-lastet; mottaksvegen flyttar ikkje lastet og setjer ikkje null i det.

Styringsplanet brukar direkte BSD-`ioctl` og `PF_ROUTE`-routemeldingar, utan å starte `ifconfig`- eller `route`-prosessar.

## Ytsevurdering

${ ./bench.md }

## Kjerneevnar

### Massiv mottak og sending

Ei `utun`-styringsutstikk er ei kø, uavhengig av antalet konfigurerte køar; når fleirkjarna trengs, faner den øvste laga ut på den éin køa etter streamhasj.

`MacTunQueue` undersøkjer private symbol `recvmsg_x` og `sendmsg_x` ved opning:

- Når symbol er tilgjengelege, flyttar eitt kall opptil 64 pakkar.
- Når sandkasse skjuler symbol, går det automatisk tilbake til éin `recvmsg` / `sendmsg` per pakk.

Mottaksstasjonar preallokerer protte frå pula; andre iovec peikar direkte til pakkens last, fyrste til det 4 byte store protokollfamilie-området. Etter at kjernen har skrive, blir berre den faktiske lengda godkjend, utan kopiering og utan nullstill.

Ved sending gjennopprettar kvart stasjon IPv6-familiesmerket og sender deretter med to iovec-segment; ein mottaksrunde overskriv desse scratch-stasjonane, så kvar sending skriv dei berre inn om.

Tom køar setjast i vent via `hio` si kqueue-ferdigvent; køar som nettopp har mottatt protte gjer nokre umiddelbare forsøk før dei setjast i vent. Utan `hio`-kjøringsmiljø returnerast `NotSupported`.

Ramelengda eit mottaksstasjon kan romme er bestemt av pullegardet fratatt hovud- og bakkant-forbehandling, slik at `mtu_bound` kan vere mindre enn gardstorleik; rammer som overstig grensa vert ikkje mottatte.

### Styringsplan

`MacTunCtl` handterer grensesnitt oppe/nedde, MTU, IPv6-adressar og rutar:

- Grensesnitt-flagg og MTU går via `SIOCGIFFLAGS` / `SIOCSIFMTU`.
- Adressar går via `SIOCAIFADDR_IN6` / `SIOCDIFADDR_IN6`, med `IN6_IFF_NODAD` ved tillegging.
- Rutar går via `RTM_ADD` / `RTM_DELETE` på `PF_ROUTE`-utstikk.

Ved forflytting av adresseprefix vert den gamle formen fyrst fjerna og deretter lagt til, fordi Darwin godtek ein anna alias men bevarar det gamle masken. Fjerning av adresse skriv ikkje om kjernens ruteinnføring, men berre fjerne den festne primære kjelden i snapshottet: kjernen bevarer innføringa og lat systemet velje ein annan kjeladresse; å skrive om kan faktisk fjerne ruten.

Ved forflytting av adresseprefix vert ruten som er fest til den fanga fyrst, og ommontera etter at adressa ersett:

- Fjerning feila: snapshottet endrast til kildefri form.
- Fjerning lukkast men omlegg med kjelde feila: best-muleg omlegg av ei kildefri rute for å unngå ein målsvart hol; berre når også denne tilbaketrekkinga feilar, vert innføringa fjerna frå snapshottet.

Rutesnapshottet bevarer berre éin innføring per målprefix, fordi ruteutstikk samanliknar mål pluss maske. Ved tillegg kjemst `EEXIST` når ei rute allereie eigar prefixet, men det er ikkje trygt at det er denne handteringa som montra han, så han vert ikkje teken opp i snapshottet; fjerning send berre mål som er teken opp i snapshottet, for å unngå å ved feil fjern vertshaldaren sine eigne ruter.

## Bruk

`utun`-eningsnamn vert tildelt av kjernen, så køa opnast fyrst for å få namnet, deretter vert namn, MTU og øvre grense køa kan handtere overført til styringsplanet:

```rust
use itun_mac::{MacTunCtl, MacTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(MacTunCtl, MacTunQueue), Box<dyn std::error::Error>> {
  let queue = MacTunQueue::open(cfg)?;
  // Styringsplanet legg på MTU fyrst og tar grensesnittet opp.
  let mut ctl = MacTunCtl::open(queue.name(), cfg.mtu, queue.mtu_bound())?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue))
}
```

Mottak og sending av protte er likt for andre bakgrunnar:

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

## Rettar

Oppretting av `utun`-styringsutstikk, endring av grensesnitt-flagg og MTU, og til- og fjerning av adressar og ruter krev alle root-rettar.

Ved manglande rettar vert feilen karta til `TunError::PermissionDenied`. Crate'et rettar ikkje sjølv opp; når det skal køyrast som systemtjeneste eller rettsopphøving trengs, kan [elev](https://crates.io/crates/elev) brukast saman med `hot`-egenskapen til `itun`.

## Grensesnitt

### `MacTunQueue::open`

Opnar ei `utun`-kø etter `TunCfg`. Tomt namn eller `utun` lat kjernen tildele eninga; `utun<N>` krev bestemt ening. Returnerer feil ved ulgleg konfigurasjon, mottaksgeometri som ikkje passar i pullegardet, eller feil ved utstikk-setting; feil ved buffertuning påverkar ikkje opninga.

### `MacTunQueue::name`

Returnerer namnet på grensesnittet som kjernen tildelte.

### `MacTunQueue::mtu_bound`

Returnerer maksimal MTU som kan mottast under gjeldande pullegard og forbehandling. Styringsplanet brukar det til å avvisje MTU som ville verte korta av ved mottak.

### `MacTunCtl::open`

Opnar styringsplanet, legg på MTU og tar grensesnittet opp. `max_mtu` vert vanlegvis send som `queue.mtu_bound()`; MTU under IPv6-minimum returnerer `InvalidMtu`, over grensa returnerer `NoSpace`.

### `TunCtl`-implementasjonen for `MacTunCtl`

Gjev `name`, `if_idx`, `mtu`, `set_mtu`, til- og fjerning av adressar og rutar samt omlesing. Fjerning av adressar og rutar er begge idempotente; rutar vert samanhengde etter mål.

## Avhengigheiter

- [itun_trait](https://crates.io/crates/itun_trait): kø, styringsplan og addrestypar.
- [itun_pkt](https://crates.io/crates/itun_pkt): pula, IPv6-parsing, kontrollsum og fragmentering.
- [hio](https://atomgit.com/net3/hio): kqueue-ferdigvent som gjevst av `watch`-egenskapen.
- [libc](https://crates.io/crates/libc): Darwin-styringsutstikk, ioctl og routemeldingar.

## Detaljar for ytsevurdering

${ ./bench/detail.md }
