# itun_trait

Kontraktlag for dataplane og kontrollplane for eit reint IPv6-virtuelt nettverkskort.

Platformbakendar, pakkebehandlingsmotorar og dei øvste virtuelle nettverka avheng berre av typane og trekkene som er definerte her, slik at kvart lag berre treng implementerast éin gong utan å vite om det underliggande laget er Linux TUN, macOS `utun`, Wintun eller eit minnesimulert utstyr.

Denne crate-hald ikkje nokor utstyr, buffer eller køyringsmiljø, og skriv ikkje fast korleis eit virtuelt nettverk adresserer motparten.

Alle asynkrone metodar returar ein rå `impl Future` med eksplisitt `use<..>`-fanglist, utan `dyn`, boksade future eller `Send`-restriksjonar: køyringsmiljøet eiggjernar kjernar tråd for tråd, så ein future kan halde `!Send`-lån over heile varigheita si.

## Kjerneevner

### Nullopslag-pakkar og -batchar

`TunPkt` reserverer ein skrivbar region både framfor og bak lasten: innpakkingshovud, AEAD-nonce og autentiseringstag lesast og skrivast på staden, og lastbyte flyttast aldri.

`TunBatch` bær pakkar i ankomstrekke og gjenbrukar den underliggjande vektoren; sendestien kallar `alloc_one` direkte for å allokerer frå poolen som batchen tilhøyrer, utan å røyre selve poolen.

### Asynkone køar

`TunQueue` gir batchmottak og -sending. Mottak legg til i batchen som kallararen har send inn og returar talet på nytilkomne; `Ok(0)` betyr at det for tida ikkje er nokon pakke; avbrot av mottaks-futuren må lat batchen uendra, fordi køyringsmiljøet kappløypar han mot stengingssignalet.

Sende returar talet på framste element utstyret faktisk har forbrukt; gjenværande element vert att til neste runde. Bakenden kan slå saman pakkar frå same straum, så talet kan vere mindre enn talet på overførte pakkar. Ei mislukka sende kan allereie delvis ha vorte forbruk; kallararen kan berre kaste heile batchen og ikkje gjentake, for å unngå doble frelmingar på nettet.

### Kontrollplane

`TunCtl` er ein samstundes hankel på utstyrets kjerne, `CtlSink` er ein asynkron innsendingstutt som kva som helst kjerne kan halde, og `CtlCmd` er det felles kommandusettet: legg til/fjern adressar, legg til/fjern rutar, heile-tabell-synkronisering og juster MTU.

- Ei adresse verner berre éin prefiks; sletting gjeld etter adresseidentitet, og eit element som ikkje finst vert rekna som suksess.
- Eit styrt destinasjonsprefiks verner berre éin rute; sletting gjeld etter identitet, og at det ikkje finst vert òg rekna som suksess.
- Rader som systemet sjølv har oppretta vert ikkje fjerna ved snottbaserte slettingar; vanlege legg-til/slett-operasjonar endrar ikkje systemradene.
- `sync_addr_li` og `sync_route_li` er heile-maskin-rekneskift: samanlikning etter adresse eller destinasjonsprefiks, berre avvika vert overførte. Når same adresse dukkar opp fleire gonger, vinn den siste skrivinga; prefiksbytte er ei sletting pluss ei tillegging.
- Begge sidene av rutesamanlikninga går gjennom `norm_route`. Standardimplementasjonen maskerer destinasjonsprefikset til nettverksadressa og faltar ein uspecificert foretrekt kilde til `None`; Linux faltar i tillegg metrik `0` til kjernets standardprioritet `1024`, så `metric: 0` på Linux betyr standardprioritet, ikkje vilkårglob. Implementasjonen må vere idempotent, og `add_route`, `del_route` og `route_li` må bruke same form.

### Snott av kontrollplane

`CtlCache` lagrar adressane og rutingane som er installerte på eit utstyr, slik at `TunCtl::addr_li` og `TunCtl::route_li` ikkje treng lese kjernen kvar gong.

Den vedheld berre snotten og identitetsreglane; systemkall, errno-idempotens og normaliserte former på dei ulike platformene er attlate bakenden:

- Ei adresse verner berre éin prefiks; sletting gjeld etter adresseidentitet og ryddar bort alle prefiksformer for adressa.
- I utgangspunktet verner berre éin rute per destinasjonsprefiks; styrtede Linux-rutar skiljer seg med destinasjonsprefiks pluss metrik, medan macOS, Windows og simulerte utstyr fjernar duplisar per destinasjonsprefiks.
- Ved overskriving med heile kjernetabellen vert berre heilt like element fjerna, så fleire rutar med same destinasjon men ulike metrikker forblir synlege i kjernen inntil bakenden slettar dei gamle radene.
- Etter at ei adresse er sletta, vert berre foretrekte kilden på festa rutar tømte; selve raden blir att.

### Levetid for virtuelt nettverk

`Vnet` fastset fire faser: kopling, mottak, sendepolling og frakopling. Kontrollhankelen vert overført per kall og ikkje lagra i nettverket, slik at nettverket ikkje kan halde ein hankel som overstig utstyrets levetid.

Hovudreservering, bakkantreservering og MTU som er deklarerte i `VnetSpec` må vere mindre enn eller lik dei konfigurerte verdiane i `TunCfg`. Geometrien til mottaksbufferen er bestemt av utstyret; `run_pinned` avvís bredare deklarasjonar før utstyret vert opna, medan `serve_local` ikkje har nokon `TunCfg` å samanlikne med – det er kallararen som er ansvarleg.

### Pakkebeskrivelser og adressetypar

`PktMeta` er fastsett til maksimum 16 byte og bær straumhash, `NetId`, GSO-segmentstorleik, kontrollsumposisjon og tilstand. GSO-pakkar har tre tilstandar: ingen offloading med fullstendig kontrollsum, ingen offloading men kontrollsum som ventar, og segmentoffloading; ved offloading vert kontrollsumslaget utleid frå offlootypinga, og `needs_csum` er ikkje lenger autoritativ.

`Ipv6Cidr` vernar vertbitane frå konstruksjonen, fordi adressedeklarasjonar skal sendast til kjernen slik dei er; berre `network` og `Ipv6Route::masked` tek den maskerte netten som identitet. `is_claimable` sjekkar berre adressa og avvís lenke-lokale, multicast, loopback og uspecificerte adressar; prefikslengde vert dømt av kallararen, og bakendar gir uniformt `NotSupported` for slike deklarasjonar.

Eigenskapen `pref_src` på `Ipv6Route` gjeld på Linux og macOS; Windows' fremsendingsrader manglar dette feltet og deltek berre i snott-avvik; `metric` gjeld på Linux og Windows, medan macOS-rutemeldingar manglar feltet og òg berre deltek i snott-avvik.

Standardverdiane i `TunCfg` er tilstrekkelege for å opne eit enkeltkø-IPv6-nettverkskort direkte: MTU 1500, 128 byte hovudreservering, 32 byte bakkantreservering, filtrering av lenke-lokale og multicast-støy, og `vnet_hdr` aktivert. Namn er avgrensa til bokstavar, siffer, `_`, `-` og `.` innan 15 byte, og kan ikkje slutte med prikk eller mellomrom.

## Minimal implementasjon

Implementer eit nettverk som berre ryddar mottaksbatchen og deklarerer ei adresse ved kopling:

```rust
use itun_trait::{CtlSink, Result, TunBatch, Vnet};

struct Drop;

impl<B: TunBatch, C: CtlSink> Vnet<B, C> for Drop {
  async fn on_attach(&mut self, ctl: &C) -> Result<()> {
    // Skriv inn virtuell IPv6-adresse ved kopling; mislukk avsluttar denne køyrgangen.
    ctl.add_addr("2001:db8::1/64".parse()?).await
  }

  async fn on_tun_rx(&mut self, batch: &mut B, _ctl: &C) -> Result<()> {
    // Batchen gjenbrukast; dersom nettverket skal halde pakkar, må det kopiere dei ut sjølv.
    batch.clear();
    Ok(())
  }

  async fn poll_tun_tx(&mut self, _batch: &mut B, _ctl: &C) -> Result<usize> {
    // Retur 0 når det ikkje er nokon pakke å sende; sendestien ventar på neste utstyrshending før polling.
    Ok(0)
  }
}
```

## Grensesnitt

### `Vnet`

Einsamle inngang for nettverkets levetid. `on_attach` og `on_detach` har standard suksess; `on_tun_rx` og `poll_tun_tx` må implementerast. Køyringsmiljøet pollar mottak og `poll_tun_tx` samstundes; når mottak fullførst først vert sende-futuren forkast, så nettverket kan i forkveleg legge pakkar i batchen, men kvar pakke som allereie er i batchen må kunne sendast for seg sjølv.

### `VnetSpec`

Deklarer hovudreservering, bakkantreservering og maksimum pakkestorleik som nettverket krev. Standardverdiene er like dei i `TunCfg`.

### `TunQueue`

Utstyrskø. `recv_batch` kan berre avbrytast i pakkeventefasen; `send_batch` gir ikkje garant for avbrotssikkerheit, og vert berre forkasta ved utstyrsrivning.

### `TunCtl`

Samstundes kontrollhankel. `apply_cmd` distribuerer `CtlCmd` til konkret metode; `sync_addr_li` og `sync_route_li` gir minimal avviksrekneskap; `norm_route` definerer forma utstyret lagrar rutar i.

### `CtlSink`

Asynkron kontrollinnsendingstutt. `submit` innsender ei kommando og fullførst etter at utstyret har utført han; dei øvrige metodane er snøggversjonar av liknamna operasjonar på `TunCtl`. Heile-tabell-synkronisering er òg ein rekneskift for heile utstyret; når fleire nettverk deler eit utstyr bør ein legge til/slette éin for éin.

### `CtlCache`

Adresse- og rute-snott delte mellom bakendar. `addr_li` / `route_li` returar sorterte, dedupliserte skrivebeskutte lister; `replace_addr_li` / `replace_route_li` overskriv med heile kjernetabellen; `record_addr` / `forget_addr` vedheld éin prefiks per adresseidentitet, `addr` hentar den første forma for adressa, `contains_addr` testar om ein nøyaktig form finst; `record_route` / `forget_route` vedheld éin rute per destinasjonsprefiks, `record_route_at` / `forget_route_at` gjev Linux mogelegheit til å vedhalde per destinasjonsprefiks pluss metrik; `route_other_metric` finst ein gamal rad med same destinasjon men annan metrik; `clear_pref_src` tømmar foretrekte kilden på festa rutar etter at ei adresse er sletta. Systemkall og errno-handtering er ikkje del av denne typen.

### `CtlCmd`

Kontrollkommandoenum: `SetMtu`, `AddAddr`, `DelAddr`, `SyncAddrList`, `AddRoute`, `DelRoute`, `SyncRouteList`.

### `TunPkt`

Inn-staden redigering av hovud og bakkant for éin pakke. Kvart operasjon vert enten suksess eller kvar pakka uendra: ved utilstrekkeleg reservering vert `false` eller `None` returd, utan at lasten vert kappast.

### `TunBatch`

Ordna batch-kontenar: `push`, `pop`, `slice`, `slice_mut`, `drop_front`, `clear`, `alloc_one`. `drop_front` brukast til å fjerne framste pakkar som utstyret allereie har mottatt.

### `TunCfg`

Utstyrskonfigurasjon. `validate` sjekkar minimum MTU, ikkje-null køtal og gyldigheitsen for grensesnittnamn før opning; platformen kan likevel avvise verdiar denne typen aksepterer – dette rapporterast av den konkrete bakenden.

### `Ipv6Cidr`

Adresse med prefikslengde. Støttar `FromStr`: rå adresse parsast som `/128`, `addr/prefix` parsast som tilsvarande prefiks; prefiks over 128 gir `InvalidCidr`. `is_claimable` avgjer om adressa kan deklareras.

### `Ipv6Route`

Destinasjonsprefiks, foretrekt kilde og metrik. `masked` maskerer destinasjonen til nettverksadressa og faltar ein uspecificert foretrekt kilde til `None`.

### `NetId`

Virtuelt nettverks-ID, følgjer pakken inn i `PktMeta`, og gjev deltaren mogelegheit til å skilje nettverk utan å analysere lasten på nytt.

### `TunError`

Kontrakt-unifisert feil. Bakendar kartlegg operativsystemfeil til semantiske variasjonar som `PermissionDenied`, `AlreadyExists`, `NotFound`, `NotSupported`, `Closed`; feil som ikkje kan kategoriserast vert halde som `Io`.
