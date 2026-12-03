# itun_trait

Kontraktslag for dataplan og kontrollplan for et rent IPv6-virtuelt nettverkskort.

Plattformbackendene, pakkebehandlingsmotoren og de overordnede virtuelle nettverkene er bare avhengige av typene og traitene som defineres her, slik at hvert lag bare må implementeres én gang og ikke trenger å vite om underlaget er Linux TUN, macOS `utun`, Wintun eller en minnesimulert enhet.

Denne crate-en eier ikke enheter, buffere eller en kjøretid, og den fastsetter heller ikke hvordan et virtuelt nettverk adresserer motparten.

Alle asynkrone metoder returnerer rå `impl Future`, med eksplisitte `use<..>`-fangstlister, uten `dyn`, boksede futures eller `Send`-begrensninger: kjøretiden reserverer kjerner eksklusivt per tråd, så en future kan holde `!Send`-lån gjennom hele sin levetid.

## Kjernefunksjonalitet

### Nullkopi-pakker og -batcher

`TunPkt` holder av et skrivbart område både før og etter nyttelasten: innkapslingshoder, AEAD-nonce og autentiseringstagger leses og skrives på stedet, og nyttelastbyttene flyttes ikke.

`TunBatch` bærer pakker i ankomstrekkefølge og gjenbruker den underliggende vektoren; sendestien kaller `alloc_one` direkte for å allokere fra poolen batchen tilhører, uten å ta på selve poolen.

### Asynkrone køer

`TunQueue` tilbyr batchvis mottak og sending. Mottak legger til i batchen som kalleren sendte inn, og returnerer antallet nye elementer denne gangen; `Ok(0)` betyr at det ikke finnes pakker akkurat nå. En avbrutt mottaks-future må la batchen forbli uendret, fordi kjøretiden lar den konkurrere med et stoppsignal.

Sending returnerer antallet ledende elementer som enheten faktisk konsumerte; resten blir igjen til neste runde. Backenden kan slå sammen pakker i samme strøm, så antallet kan være lavere enn antallet innsendte pakker. En mislykket sending kan allerede ha konsumert deler av batchen; kalleren kan bare forkaste hele batchen og må ikke prøve på nytt, for å unngå duplikater på tråden.

### Kontrollplan

`TunCtl` er et synkront håndtak på enhetskjernen, `CtlSink` er et asynkront innsendingspunkt som kan holdes på en vilkårlig kjerne, og `CtlCmd` er instruksjonssettet de deler: legge til og fjerne adresser, legge til og fjerne ruter, synkronisere hele tabeller og justere MTU.

- En adresse beholder bare én prefiks; sletting virker etter adresseidentitet, og hvis oppføringen allerede ikke finnes, regnes det som vellykket.
- En forvaltet destinasjonsprefiks beholder bare én rute; sletting virker etter identitet, og hvis den ikke finnes lenger, regnes det også som vellykket.
- Rader som systemet har opprettet selv, blir ikke fjernet av snapshot-avledede slettinger; vanlige tillegg og slettinger overskriver heller ikke systemrader.
- `sync_addr_li` og `sync_route_li` er avstemming for hele maskinen: de sammenligner etter adresse eller destinasjonsprefiks og sender bare ut differansene. Hvis samme adresse forekommer flere ganger, vinner den siste skrivemåten; et prefiksskifte er én sletting pluss én tilføying.
- Rutesammenligning går gjennom `norm_route` på begge sider. Standardimplementasjonen maskerer destinasjonsprefikset til nettverksadressen og folder en uspesifisert foretrukket kilde til `None`; Linux folder i tillegg metric `0` til kjernens standardprioritet `1024`, så `metric: 0` på Linux betyr standardprioritet, ikke jokertegn. Implementasjonen må være idempotent og la `add_route`, `del_route` og `route_li` bruke samme form.

### Kontrollplan-snapshot

`CtlCache` lagrer adressene og rutene som er installert på én enhet, slik at `TunCtl::addr_li` og `TunCtl::route_li` ikke trenger å lese kjernen hver gang.

Den vedlikeholder bare snapshottet og identitetsreglene; systemkall, errno-idempotens og de normaliserte formene for hver plattform ligger i backenden:

- En adresse beholder bare én prefiks; sletting virker etter adresseidentitet og fjerner alle prefiksformer for den adressen.
- Som standard beholder én destinasjonsprefiks bare én rute; forvaltede ruter på Linux skilles etter destinasjonsprefiks pluss metric, mens macOS, Windows og simulerte enheter dedupliserer etter destinasjonsprefiks.
- Når hele kjernetabellen brukes til å overskrive, fjernes bare helt identiske oppføringer; derfor er ruter med samme destinasjon og flere ulike metric fortsatt synlige i kjernen til backenden sletter de gamle radene.
- Etter at en adresse er slettet, tømmes bare den foretrukne kilden for ruter som er festet til den; selve raden beholdes.

### Livssyklus for virtuelle nettverk

`Vnet` fastsetter fire faser: montering, mottak av pakker, polling for utsending av pakker og avmontering. Kontrollhåndtak sendes inn per kall i stedet for å lagres i nettverket, slik at nettverket ikke kan holde håndtak som lever lenger enn enheten.

Reservert plass i starten, reservert plass i slutten og MTU som `VnetSpec` erklærer, kan bare være mindre enn eller lik verdiene som er konfigurert i `TunCfg`. Geometrien for mottaksbufferen bestemmes av enheten; `run_pinned` avviser bredere erklæringer før enheten åpnes, mens `serve_local` ikke har noen `TunCfg` å sammenligne med og overlater ansvaret til kalleren.

### Pakkebeskrivelse og adressetyper

`PktMeta` er alltid på høyst 16 byte og bærer strømhash, `NetId`, GSO-segmentstørrelse, sjekksumposisjon og -status. GSO-pakker har tre tilstander: ingen offload og fullstendig sjekksum, ingen offload men sjekksum som må fylles ut, og med segmentoffload; med offload utledes sjekksumfeltet fra offloadtypen, og `needs_csum` er ikke lenger autoritativ.

`Ipv6Cidr` beholder vertsbitene fra konstruksjonstidspunktet, fordi adresseerklæringer skal sendes uendret til kjernen; bare `network` og `Ipv6Route::masked` behandler det maskerte nettverket som identitet. `is_claimable` sjekker bare adressen og avviser link-local, multicast, loopback og uspesifiserte adresser; prefikslengden vurderes av kalleren, og backenden returnerer enhetlig `NotSupported` for slike erklæringer.

`pref_src` i `Ipv6Route` har effekt på Linux og macOS; videresendingsradene på Windows har ikke dette feltet, og det deltar bare i cacheforskjeller. `metric` har effekt på Linux og Windows; macOS-rutemeldinger har ikke dette feltet, og det deltar på samme måte bare i cacheforskjeller.

Standardverdiene for `TunCfg` kan allerede åpne et IPv6-nettverkskort med én kø: MTU 1500, 128 byte forhåndsreservert plass foran, 32 byte forhåndsreservert plass bak, filtrering av link-local- og multicast-støy og aktivering av `vnet_hdr`. Navnet er begrenset til bokstaver, tall, `_`, `-` og `.` innenfor 15 byte, og det kan ikke slutte med punktum eller mellomrom.

## Minimalimplementasjon

Implementer et nettverk som bare tømmer mottaksbatchen, og som erklærer én adresse ved montering:

```rust
use itun_trait::{CtlSink, Result, TunBatch, Vnet};

struct Drop;

impl<B: TunBatch, C: CtlSink> Vnet<B, C> for Drop {
  async fn on_attach(&mut self, ctl: &C) -> Result<()> {
    // Skriver den virtuelle IPv6-adressen ved montering; en feil avslutter denne kjøringen.
    ctl.add_addr("2001:db8::1/64".parse()?).await
  }

  async fn on_tun_rx(&mut self, batch: &mut B, _ctl: &C) -> Result<()> {
    // Batchen gjenbrukes; hvis nettverket vil beholde pakker, må det kopiere dem ut selv.
    batch.clear();
    Ok(())
  }

  async fn poll_tun_tx(&mut self, _batch: &mut B, _ctl: &C) -> Result<usize> {
    // Returnerer 0 når det ikke finnes pakker som venter på sending; sendestien venter til neste enhetshendelse før den poller.
    Ok(0)
  }
}
```

## Grensesnitt

### `Vnet`

Det eneste inngangspunktet for nettverkslivssyklusen. `on_attach` og `on_detach` lykkes som standard; `on_tun_rx` og `poll_tun_tx` må implementeres. Kjøretiden poller mottak og `poll_tun_tx` samtidig; hvis mottak fullføres først, forkastes sendefuturen, så nettverket kan legge pakker i batchen på forhånd, men hver pakke som allerede ligger i batchen, må kunne sendes individuelt.

### `VnetSpec`

Erklærer forhåndsreservert plass foran, forhåndsreservert plass bak og maksimal pakkelengde som nettverket trenger. Standardverdiene samsvarer med `TunCfg`.

### `TunQueue`

Enhetskø. `recv_batch` kan bare avbrytes mens den venter på pakker; `send_batch` er ikke garantert avbrytbar og forkastes bare når enheten rives ned.

### `TunCtl`

Synkront kontrollhåndtak. `apply_cmd` sender `CtlCmd` videre til den konkrete metoden; `sync_addr_li` og `sync_route_li` gir avstemming med minste differanse; `norm_route` definerer formen enheten lagrer ruter i.

### `CtlSink`

Asynkront innsendingspunkt for kontroll. `submit` sender inn én instruks og fullføres etter at enheten har anvendt den; de øvrige metodene er bekvemmelighetsinnpakninger rundt operasjoner med samme navn i `TunCtl`. Synkronisering av hele tabeller er også avstemming av hele enheten; når flere nettverk deler én enhet, bør tillegg og slettinger gjøres én etter én.

### `CtlCache`

Adresse- og rutesnapshot som deles av backender. `addr_li` / `route_li` returnerer en sortert, deduplisert skrivebeskyttet liste; `replace_addr_li` / `replace_route_li` overskriver med hele kjernetabellen; `record_addr` / `forget_addr` vedlikeholder én prefiks per adresseidentitet, `addr` henter den første formen for adressen, og `contains_addr` avgjør om den eksakte formen finnes; `record_route` / `forget_route` vedlikeholder én rute per destinasjonsprefiks, `record_route_at` / `forget_route_at` brukes av Linux til å vedlikeholde etter destinasjonsprefiks pluss metric; `route_other_metric` finner gamle rader med samme destinasjon og annen metric; `clear_pref_src` tømmer den foretrukne kilden for ruter som er festet til en adresse, etter at adressen er slettet. Systemkall og errno-håndtering ligger ikke i denne typen.

### `CtlCmd`

Enum for kontrollinstrukser: `SetMtu`, `AddAddr`, `DelAddr`, `SyncAddrList`, `AddRoute`, `DelRoute`, `SyncRouteList`.

### `TunPkt`

Grensesnitt for redigering av hode og hale på stedet i en enkeltpakke. Hver operasjon lykkes enten eller lar pakken være uendret: ved utilstrekkelig reservert plass returneres `false` eller `None`, og nyttelasten avkortes ikke.

### `TunBatch`

Ordnet batchbeholder: `push`, `pop`, `slice`, `slice_mut`, `drop_front`, `clear`, `alloc_one`. `drop_front` brukes til å fjerne ledende pakker som enheten allerede har mottatt.

### `TunCfg`

Enhetskonfigurasjon. `validate` kontrollerer minste MTU, at antall køer er ulikt null, og at grensesnittnavnet er gyldig før åpning; plattformen kan fortsatt avvise verdier som denne typen godtar, og det rapporteres av den konkrete backenden.

### `Ipv6Cidr`

Adresse pluss prefikslengde. Støtter `FromStr`: en bar adresse parses som `/128`, og `addr/prefix` parses som den tilsvarende prefiksen; en prefiks over 128 returnerer `InvalidCidr`. `is_claimable` avgjør om adressen kan erklæres.

### `Ipv6Route`

Destinasjonsprefiks, foretrukket kilde og metric. `masked` maskerer destinasjonen til nettverksadressen og folder en uspesifisert foretrukket kilde til `None`.

### `NetId`

Identifikator for virtuelt nettverk, som følger med pakken inn i `PktMeta`, slik at en splitter kan skille nettverk uten å parse nyttelasten på nytt.

### `TunError`

Fellesfeil for kontrakten. Backender mapper operativsystemfeil til semantiske varianter som `PermissionDenied`, `AlreadyExists`, `NotFound`, `NotSupported`, `Closed` osv.; feil som ikke kan klassifiseres, beholdes som `Io`.
