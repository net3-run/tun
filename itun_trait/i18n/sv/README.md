# itun_trait

Kontraktslager för dataplan och kontrollplan för en ren IPv6-virtuell nätverksadapter.

Plattformsbackendar, paketbehandlingsmotorer och överliggande virtuella nätverk beror endast på de typer och egenskaper som definieras här, varför varje lager behöver implementeras en gång och behöver inte veta om underlaget är Linux TUN, macOS `utun`, Wintun eller ett minnessimulerat enhet.

Den här crate:n innehar inte enheter, buffertar eller körningstider, och föreskriver inte heller hur virtuella nätverk adresserar motparten.

Alla asynkrona metoder returnerar rå `impl Future` med explicit `use<..>`-fångstlista, utan `dyn`, inpackade futures eller `Send`-begränsningar: körningstiden äger en kärna per tråd exklusivt, och en future kan hålla en `!Send`-lån över sin helhet.

## Kärnfunktioner

### Nollkopieringspaket och -batcher

`TunPkt` reserverar skrivbart utrymme före och efter lasten: inkapslingshuvud, AEAD-nonce och autenticitetsetikett läses och skrivs på plats, och lastbyte flyttas inte.

`TunBatch` bär paket i ankomstordning och återanvänder den underliggande vektorn; sändningsvägen anropar `alloc_one` direkt för att allokera från poolen som batchen tillhör, utan att röra poolen själv.

### Asynkrona köer

`TunQueue` tillhandahåller batchvis sändning och mottagning. Mottagning appenderar till den batch anroparen skickar in och returnerar antalet nyinkomna; `Ok(0)` innebär att inga paket finns just nu; att avbryta mottagnings-futuren måste låta batchen vara oförändrad, eftersom körningstiden tävlar den mot ett avstängningssignal.

Sändning returnerar antalet inledande poster enheten faktiskt konsumerat; återstående poster sparas till nästa runda. Backend kan slå ihop paket ur samma ström, så antalet kan vara mindre än inskickade paket. En misslyckad sändning kan ha konsumerat delvis; anroparen får bara kasta hela batchen, inte försöka igen, för att undvika dubbel publicering.

### Kontrollplan

`TunCtl` är ett synkront handtag på enhetskärnan, `CtlSink` är en asynkron inmatningsport som vilken kärna som helst kan hålla, och `CtlCmd` är det delade kommanduset mellan de två: lägga till/ta bort adresser, lägga till/ta bort rutter, synchronisera hela tabellen och justera MTU.

- En adress behåller endast ett prefix; borttagning verkar per adresses identitet, och en post som inte längre finns anses lyckad.
- Ett hanterat destinationsprefix behåller endast en ruta; borttagning verkar per identitet, och om den inte längre finns anses den lyckad.
- Rader som systemet självt skapat tas inte med av snapshotderiverad borttagning; vanliga tillägg och borttagningar ändrar inte systemrader.
- `sync_addr_li` och `sync_route_li` är en komplett enhetsreconciliation: jämför per adress eller destinationsprefix och skickar endast skillnaden. Om samma adress förekommer flera gånger vinner den sista stavningen; att byta prefix är en borttagning plus ett tillägg.
- Ruttnj jämförelse: bägge sidor går igenom `norm_route`. Standardimplementationen maskerar destinationsprefixet till nätverksadressen och viker en ej angiven primärkälla till `None`; Linux viker dessutom metric `0` till kärnans standardprioritet `1024`, så `metric: 0` på Linux betydar standardprioritet, inte ett jokertecken. Implementationen måste vara idempotent och låta `add_route`, `del_route` och `route_li` använda samma form.

### Kontrollplansnabbbild

`CtlCache` sparat de adresser och rutter som är installerade på en enhet, så att `TunCtl::addr_li` och `TunCtl::route_li` inte behöver läsa kärnan varje gång.

Den underhåller endast snabbbilden och identitetsreglerna; systemanrop, errno-idempotens och normaliserade former per plattform lämnas kvar i backenden:

- En adress behåller endast ett prefix; borttagning verkar per adresses identitet och rensar alla prefixformer för den adressen.
- Som standard behåller ett destinationsprefix endast en ruta; på Linux distingueras hanterade rutter per destinationsprefix plus metric, medan macOS, Windows och simulerade enheter deduplicerar per destinationsprefix.
- Vid fullständig kärntabellöverskrivning tas endast exakta dubbletter bort, så rutter med samma destination och flera metrics i kärnan förblir synliga tills backenden tar bort de gamla raderna.
- Efter att en adress tagits bort rensas endast primärkällan på rutter som är förankrade till den; raden själv bevaras.

### Virtuella nätverkens livscykel

`Vnet` definierar fyra faser: montering, paketmottagning, sändningspollning och avmontering. Kontrollhandtaget skickas in per anrop sparas inte i nätverket, så nätverket kan inte hålla ett handtag längre än enhetens livslängd.

Huvudreserv, svansreserv och MTU som deklarerar i `VnetSpec` får endast vara mindre än eller lika med `TunCfg`-värdet. Geometrin för mottagningsbufferten bestäms av enheten; `run_pinned` avvisar bredare deklarationer innan enheten öppnas, medan `serve_local` inte har en `TunCfg` att jämföra med – anroparen är ansvarig.

### Paketbeskrivning och adresstyper

`PktMeta` är fastslagen till högst 16 byte och bär strömhash, `NetId`, GSO-segmentsstorlek, summa-checkposition och -status. GSO-paket har tre tillstånd: utan offload med komplett summa-check, utan offload men summa-check att komplettera, med segmenterings-offload; vid offload härleds summa-checkfältet från offloadtypen, `needs_csum` är inte längre auktoritativ.

`Ipv6Cidr` bevarar värdet bitar vid konstruktion, eftersom adressdeklarationen skickas som den är till kärnan; endast `network` och `Ipv6Route::masked` behandlar den maskerade nätverksenheten som identitet. `is_claimable` kontrollerar endast adressen, avvisar länkslokala, multicast, loopback och ospecificerade adresser; prefixlängd avgörs av anroparen, och backenden returnerar enhetligt `NotSupported` för sådana deklarationer.

`Ipv6Route:s` `pref_src` är giltig på Linux och macOS; Windows framledningspostar saknar fältet, vilket endast deltar i cacheläggningsskillnader; `metric` är giltig på Linux och Windows, medan macOS ruttmeddelanden saknar fältet, vilket på samma sätt endast deltar i cacheläggningsskillnader.

`TunCfg:s` standardvärden gör att man direkt kan öppna en enkolkök IPv6-nätverksadapter: MTU 1500, 128 bytes huvudreserv, 32 bytes svansreserv, filtrering av länkslokalt och multicastbrus, aktiverad `vnet_hdr`. Namnet är begränsat till bokstäver, siffror, `_`, `-`, `.` upp till 15 byte, och får inte sluta med punkt eller mellanslag.

## Minimal implementation

Implementera ett nätverk som enbart rensar mottagningsbatchen och deklarerar en adress vid montering:

```rust
use itun_trait::{CtlSink, Result, TunBatch, Vnet};

struct Drop;

impl<B: TunBatch, C: CtlSink> Vnet<B, C> for Drop {
  async fn on_attach(&mut self, ctl: &C) -> Result<()> {
    // Skriv den virtuella IPv6-adressen vid montering; misslyckande avslutar körningen.
    ctl.add_addr("2001:db8::1/64".parse()?).await
  }

  async fn on_tun_rx(&mut self, batch: &mut B, _ctl: &C) -> Result<()> {
    // Batchen återanvänds; om nätverket ska bevara paket måste det kopiera dem själv.
    batch.clear();
    Ok(())
  }

  async fn poll_tun_tx(&mut self, _batch: &mut B, _ctl: &C) -> Result<usize> {
    // Returnerar 0 vid inga paket att skicka; sändningsvägen väntar till nästa enhetsbefinnelse för pollning.
    Ok(0)
  }
}
```

## Gränssnitt

### `Vnet`

Entrépén för nätverkets livscykel. `on_attach` och `on_detach` lyckas som standard; `on_tun_rx` och `poll_tun_tx` måste implementeras. Körningstiden pollar mottagning och `poll_tun_tx` parallellt; när mottagning slutförs först skärs sändnings-futuren, så nätverket kan lägga paket i batchen i förväg, men varje paket i batchen måste kunna skickas ensamt.

### `VnetSpec`

Deklarera den huvudreserv, svansreserv och maximala paketlängd som nätverket behöver. Standardvärdena är identiska med `TunCfg`.

### `TunQueue`

Enhetens kö. `recv_batch` får endast avbrytas i väntefasen för paket; `send_batch` har ingen garanti för avbrottsäkerhet, utan kastas bara vid enhetsnedbrytning.

### `TunCtl`

Synkront kontrollhandtag. `apply_cmd` dispatchar `CtlCmd` till specifika metoder; `sync_addr_li` och `sync_route_li` tillhandahåller minimal differensreconciliation; `norm_route` definierar formen som enheten lagrar rutter i.

### `CtlSink`

Asynkron kontrollinmatningsport. `submit` skickar in ett kommando och fullbordas när enheten har tillämpat det; övriga metoder är kortvägsinläpp för motsvarande operationer i `TunCtl`. Heltabellssynkronisering är också en reconciliation av hela enheten; när flera nätverk delar en enhet bör tillägg och borttagningar göras per post.

### `CtlCache`

Gemensam adress- och rutt-snabbbild för backendar. `addr_li` / `route_li` returnerar sorterade och deduplicerade skrivskyddade listor; `replace_addr_li` / `replace_route_li` överskrivs med kärnans fullständiga tabell; `record_addr` / `forget_addr` underhåller ett prefix per adresses identitet, `addr` hämtar den adressens första form, `contains_addr` avgör om exakt form finns; `record_route` / `forget_route` underhåller en ruta per destinationsprefix, `record_route_at` / `forget_route_at` för Linux att underhålla per destinationsprefix plus metric; `route_other_metric` söker gamla rader med samma destination och annan metric; `clear_pref_src` rensar primärkällan på förankrade rutter efter adressborttagning. Systemanrop och errno-hantering ingår inte i denna typ.

### `CtlCmd`

Kontrollkommandoenum: `SetMtu`, `AddAddr`, `DelAddr`, `SyncAddrList`, `AddRoute`, `DelRoute`, `SyncRouteList`.

### `TunPkt`

In-plats-redigeringsgränssnitt för en pakets huvud och svans. Varje operation lyckas eller lämnar paketet oförändrat: vid otillräcklig reserv returneras `false` eller `None`, lasten skärs aldrig.

### `TunBatch`

Ordnad batchbehållare: `push`, `pop`, `slice`, `slice_mut`, `drop_front`, `clear`, `alloc_one`. `drop_front` används för att ta bort de inledande paket som enheten redan mottagit.

### `TunCfg`

Enhetsskonfiguration. `validate` kontrollerar minsta MTU, icke-noll köantal och gränssnittsnamnets giltighet innan öppning; plattformen kan fortfarande avvisa värden som typen accepterar, rapporterat av respektive backend.

### `Ipv6Cidr`

Adress med prefixlängd. Stödjer `FromStr`: en bar adress parsas som `/128`, `addr/prefix` parsas som det motsvarande prefixet; prefix över 128 returnerar `InvalidCidr`. `is_claimable` avgör om adressen kan deklarerat.

### `Ipv6Route`

Destinationsprefix, primärkälla och metric. `masked` maskerar destinationen till nätverksadressen och viker en ej angiven primärkälla till `None`.

### `NetId`

Virtuellt nätverks-id som följer med paketet in i `PktMeta`, så att en trafiksplittare kan skilja nätverk åt utan att parsa lasten på nytt.

### `TunError`

Kontraktsenhetlig feltyp. Backend mappar operativsystemfel till semantiska varianter som `PermissionDenied`, `AlreadyExists`, `NotFound`, `NotSupported`, `Closed` m.fl.; fel som inte kan kategoriseras behålls som `Io`.
