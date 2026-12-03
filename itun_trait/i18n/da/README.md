# itun_trait

Kontraktlaget for data- og kontrolplan for et rent IPv6-virtuelt netkort.

Platformsbackends, pakkebehandlingsmotoren og de øverste virtuelle netværk afhænger kun af de typer og traits, der er defineret her, så hvert lag skal kun implementeres én gang uden at kende til, om underlaget er Linux TUN, macOS `utun`, Wintun eller en simuleret hukommelsesenhed.

Denne crate ejer ikke enheder, buffere eller runtime og foreskriver heller ikke, hvordan det virtuelle netværk adresserer modparten.

Alle asynkrone metoder returnerer en bar `impl Future` med eksplicit `use<..>`-fangstliste, uden `dyn`, boxede futures eller `Send`-begrænsninger: runtimes ejer en kerne per tråd, så en future kan holde et `!Send`-lån gennem hele sit forløb.

## Kernefunktioner

### Nulkopi-pakker og batches

`TunPkt` reserverer et skrivbart område før og efter payloaden: indkapslingsheadere, AEAD-nonce og autentificeringstag læses og skrives på stedet, og payload-bytes flyttes ikke.

`TunBatch` bærer pakker i ankomstorden og genbruger den underliggende vektor; sendestien kalder `alloc_one` direkte for at allokere fra den pool, som batchen tilhører, uden at røre poolen selv.

### Asynkrone køer

`TunQueue` tilbyder batchvis modtagelse og afsendelse. Modtagelse tilføjer til den batch, som kalderen har angivet, og returnerer antallet af nye elementer; `Ok(0)` betyder, at der i øjeblikket ikke er nogen pakker; annullering af modtagelses-future'en skal lade batchen forblive uændret, fordi runtimes vil lade den konkurrere mod et nedlukningssignal.

Afsendelse returnerer antallet af førende elementer, som enheden faktisk har forbrugt, og de resterende elementer gemmes til næste runde. Backenden kan slå pakker fra samme flow sammen, så antallet kan være mindre end antallet af indsendte pakker. En fejl under afsendelse kan have forbrugt en del, og kalderen kan kun kassere hele batchen og må ikke prøve igen for at undgå dubletter på linjen.

### Kontrolplan

`TunCtl` er et synkront håndtag på enhedskernen, `CtlSink` er en asynkron indsendelsesport, som enhver kerne kan holde, og `CtlCmd` er det instruktionssæt, som de to deler: tilføj/fjern adresser, tilføj/fjern ruter, synkronisering af hele tabeller og justering af MTU.

- En adresse beholder kun én præfiks; sletning sker ud fra adresseidentiteten, og det betragtes som succes, hvis posten ikke findes længere.
- Et administreret destinationspræfiks beholder kun én rute; sletning sker ud fra identiteten, og det betragtes også som succes, hvis den ikke findes længere.
- Rækker, som systemet selv har oprettet, fjernes ikke af sletninger afledt af snapshots; almindelige tilføjelser og sletninger ændrer heller ikke systemrækker.
- `sync_addr_li` og `sync_route_li` er afstemning af hele maskinen: de sammenligner efter adresse eller destinationspræfiks og sender kun forskellene. Hvis den samme adresse optræder flere gange, vinder den sidste stavemåde; et præfiksskift er én sletning plus én tilføjelse.
- Ved rutesammenligning går begge sider gennem `norm_route`. Standardimplementeringen masker destinationspræfikset til netværksadressen og folder en uspecificeret foretrukken kilde til `None`; Linux folder desuden metric `0` til kernerens standardprioritet `1024`, så `metric: 0` på Linux betyder standardprioritet og ikke jokertegn. Implementeringen skal være idempotent og lade `add_route`, `del_route` og `route_li` bruge samme form.

### Snapshot af kontrolplan

`CtlCache` gemmer de adresser og ruter, der er installeret på en enhed, så `TunCtl::addr_li` og `TunCtl::route_li` ikke behøver at læse kernen hver gang.

Den vedligeholder kun snapshots og identitetsregler, mens systemkald, errno-idempotens og de platformspecifikke normaliserede former overlades til backenden:

- En adresse beholder kun én præfiks; sletning sker ud fra adresseidentiteten og fjerner alle præfiksformer for den pågældende adresse.
- Som standard beholder et destinationspræfiks kun én rute; Linux' administrerede ruter skelnes efter destinationspræfiks plus metric, mens macOS, Windows og simulerede enheder afduplicerer efter destinationspræfiks.
- Ved overskrivning med kernens fulde tabel fjernes kun fuldstændigt identiske poster, så ruter i kernen med samme destination og flere forskellige metrics forbliver synlige, indtil backenden sletter de gamle rækker.
- Når en adresse er slettet, tømmes kun den foretrukne kilde i ruter, der er knyttet til den, mens selve rækken bevares.

### Livscyklus for det virtuelle netværk

`Vnet` definerer fire faser: tilslutning, modtagelse af pakker, polling for afsendelse og afmontering. Kontrolhåndtaget sendes ind ved kaldet i stedet for at blive opbevaret i netværket, og derfor kan netværket ikke holde et håndtag, der lever længere end enheden.

Den headerreservation, hale-reservation og MTU, som `VnetSpec` erklærer, må kun være mindre end eller lig med de konfigurerede værdier i `TunCfg`. Geometrien for modtagelsesbufferen bestemmes af enheden; `run_pinned` afviser en bredere erklæring, før enheden åbnes, mens `serve_local` ikke har nogen `TunCfg` at sammenligne med, så det er kalderens ansvar.

### Pakkebeskrivelse og adressetyper

`PktMeta` fylder fast højst 16 bytes og bærer flow-hash, `NetId`, GSO-segmentstørrelse samt kontrolsumposition og -tilstand. GSO-pakker har tre tilstande: ingen offload og fuld kontrolsum, ingen offload men kontrolsum mangler, og segmentoffload; ved offload udledes kontrolsumfeltet af offloadtypen, og `needs_csum` er ikke længere autoritativ.

`Ipv6Cidr` bevarer værtsbittene fra konstruktionen, fordi adresseerklæringer skal sendes uændret til kernen; kun `network` og `Ipv6Route::masked` behandler det maskerede netværk som identitet. `is_claimable` kontrollerer kun adressen og afviser link-lokale, multicast-, loopback- og uspecificerede adresser; præfikslængden overlades til kalderen, og backenden returnerer ensartet `NotSupported` for disse erklæringer.

`Ipv6Route`s `pref_src` har virkning på Linux og macOS; Windows' videresendelsesrækker har ikke dette felt, og det indgår kun i cache-forskelle; `metric` har virkning på Linux og Windows, macOS' rutebeskeder har ikke dette felt, og det indgår ligeledes kun i cache-forskelle.

Standardværdierne i `TunCfg` kan allerede åbne et IPv6-netkort med én kø direkte: MTU 1500, headerreservation på 128 bytes, hale-reservation på 32 bytes, filtrering af link-lokal og multicast-støj samt aktiveret `vnet_hdr`. Navnet er begrænset til bogstaver, tal, `_`, `-` og `.` inden for 15 bytes og må ikke slutte med et punktum eller mellemrum.

## Minimal implementering

Implementer et netværk, der kun tømmer modtagelsesbatchen, og som erklærer én adresse ved tilslutning:

```rust
use itun_trait::{CtlSink, Result, TunBatch, Vnet};

struct Drop;

impl<B: TunBatch, C: CtlSink> Vnet<B, C> for Drop {
  async fn on_attach(&mut self, ctl: &C) -> Result<()> {
    // Skriv den virtuelle IPv6-adresse ved tilslutning; en fejl afslutter denne kørsel.
    ctl.add_addr("2001:db8::1/64".parse()?).await
  }

  async fn on_tun_rx(&mut self, batch: &mut B, _ctl: &C) -> Result<()> {
    // Batchen genbruges, så netværket skal selv kopiere pakker ud, hvis det vil beholde dem.
    batch.clear();
    Ok(())
  }

  async fn poll_tun_tx(&mut self, _batch: &mut B, _ctl: &C) -> Result<usize> {
    // Returnerer 0, når der ikke er pakker at sende; sendestien venter på næste enhedshændelse og poller derefter.
    Ok(0)
  }
}
```

## Interface

### `Vnet`

Det eneste indgangspunkt for netværkets livscyklus. `on_attach` og `on_detach` lykkes som standard; `on_tun_rx` og `poll_tun_tx` skal implementeres. Runtimen poller modtagelse og `poll_tun_tx` samtidigt, og hvis modtagelsen fuldføres først, kasseres afsendelses-future'en; netværket kan derfor lægge pakker i batchen før tid, men hver pakke, der allerede er lagt i batchen, skal kunne sendes individuelt.

### `VnetSpec`

Erklærer den headerreservation, hale-reservation og maksimale pakkelængde, som netværket har brug for. Standardværdierne svarer til `TunCfg`.

### `TunQueue`

Enhedskø. `recv_batch` må kun annulleres i pakkeafventningsfasen; `send_batch` er ikke garanteret annulleringssikker og kasseres kun ved nedrivning af enheden.

### `TunCtl`

Synkront kontrolhåndtag. `apply_cmd` sender `CtlCmd` videre til de konkrete metoder; `sync_addr_li` og `sync_route_li` tilbyder minimal differensafstemning; `norm_route` definerer den form, enheden gemmer ruter i.

### `CtlSink`

Asynkron kontrolindsendelsesport. `submit` indsender én instruktion og fuldføres, når enheden har anvendt den; de øvrige metoder er genveje til de tilsvarende operationer på `TunCtl`. Synkronisering af hele tabeller er ligeledes afstemning af hele enheden, og når flere netværk deler én enhed, bør man tilføje og fjerne post for post.

### `CtlCache`

Snapshot af adresser og ruter, som deles af backender. `addr_li` / `route_li` returnerer en sorteret og afdupliceret skrivebeskyttet liste; `replace_addr_li` / `replace_route_li` overskriver med kernens fulde tabel; `record_addr` / `forget_addr` vedligeholder én præfiks per adresseidentitet, `addr` henter den første form for adressen, og `contains_addr` afgør, om den præcise form findes; `record_route` / `forget_route` vedligeholder én rute per destinationspræfiks, og `record_route_at` / `forget_route_at` bruges af Linux til vedligeholdelse efter destinationspræfiks plus metric; `route_other_metric` finder gamle rækker med samme destination og en anden metric; `clear_pref_src` tømmer den foretrukne kilde i knyttede ruter, når en adresse er slettet. Systemkald og errno-håndtering ligger ikke i denne type.

### `CtlCmd`

Enum for kontrolinstruktioner: `SetMtu`, `AddAddr`, `DelAddr`, `SyncAddrList`, `AddRoute`, `DelRoute`, `SyncRouteList`.

### `TunPkt`

Interface til redigering af en enkelt pakkes hoved og hale på stedet. Hver operation lykkes enten eller efterlader pakken uændret: ved utilstrækkelig reservation returneres `false` eller `None`, og payloaden afkortes ikke.

### `TunBatch`

Ordnet batch-container: `push`, `pop`, `slice`, `slice_mut`, `drop_front`, `clear`, `alloc_one`. `drop_front` bruges til at fjerne de førende pakker, som enheden allerede har modtaget.

### `TunCfg`

Enhedskonfiguration. `validate` kontrollerer før åbning minimums-MTU, at antallet af køer er ikke-nul, og at interfacenavnet er gyldigt; platformen kan stadig afvise værdier, som denne type accepterer, og det rapporteres af den konkrete backend.

### `Ipv6Cidr`

Adresse plus præfikslængde. Understøtter `FromStr`: en bar adresse parses som `/128`, og `addr/prefix` parses som det tilsvarende præfiks; et præfiks over 128 returnerer `InvalidCidr`. `is_claimable` afgør, om adressen kan erklæres.

### `Ipv6Route`

Destinationspræfiks, foretrukken kilde og metric. `masked` masker destinationen til netværksadressen og folder en uspecificeret foretrukken kilde til `None`.

### `NetId`

Identifikator for det virtuelle netværk; den følger pakken ind i `PktMeta`, så en splitter kan skelne netværk uden at parse payloaden igen.

### `TunError`

Kontraktens ensartede fejl. Backenden mapper operativsystemfejl til semantiske varianter som `PermissionDenied`, `AlreadyExists`, `NotFound`, `NotSupported`, `Closed`; fejl, der ikke kan klassificeres, bevares som `Io`.
