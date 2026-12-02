# itun_trait

Kontraktná vrstva dátovej a riadiacej roviny pre virtuálne sieťové adaptéry pracujúce výhradne s IPv6.

Backendy platforiem, enginy na spracovanie paketov a virtuálne siete vo vyšších vrstvách závisia iba od tu definovaných typov a traitov, takže každá vrstva sa musí implementovať iba raz a nemusí vedieť, či je pod ňou Linux TUN, macOS `utun`, Wintun alebo zariadenie simulované v pamäti.

Tento crate nevlastní zariadenia, buffre ani runtime a nepredpisuje, ako má virtuálna sieť adresovať protistrany.

Všetky asynchrónne metódy vracajú priame `impl Future` s explicitným zoznamom zachytávania `use<..>`, bez `dyn`, boxovaných futures alebo obmedzenia `Send`: runtime prideľuje každému vláknu výhradné jadro a future môže počas celého svojho trvania držať požičania `!Send`.

## Základné schopnosti

### Pakety a dávky s nulovým kopírovaním

`TunPkt` ponecháva pred dátovou časťou a za ňu zapisovateľný priestor: zapuzdrovacie hlavičky, AEAD nonce a autentifikačné tagy sa čítajú a zapisujú priamo na mieste, bez premiestňovania bajtov dátovej časti.

`TunBatch` obsahuje pakety v poradí ich príchodu a opakovane používa podkladový vektor; odosielacia cesta priamo volá `alloc_one` na alokáciu z poolu, ktorému dávka patrí, bez prístupu k samotnému poolu.

### Asynchrónne fronty

`TunQueue` poskytuje dávkové prijímanie a odosielanie. Príjem pridáva pakety do dávky odovzdanej volajúcim a vracia počet novo pridaných paketov; `Ok(0)` znamená, že momentálne nie sú k dispozícii žiadne pakety. Zrušenie future príjmu musí ponechať dávku nezmenenú, pretože runtime ho necháva súperiť so signálom vypnutia.

Odosielanie vracia počet úvodných položiek, ktoré zariadenie skutočne spotrebovalo; zostávajúce položky zostanú na ďalšie kolo. Backend môže zlučovať pakety rovnakého toku, preto môže byť tento počet menší ako počet odovzdaných paketov. Pri zlyhaní odosielania už mohla nastať čiastočná spotreba; volajúci preto môže iba zahodiť celú dávku a nesmie operáciu opakovať, aby nedošlo k duplicitnému odoslaniu.

### Riadiaca rovina

`TunCtl` je synchrónny handle na jadre zariadenia, `CtlSink` je asynchrónny odovzdávací kanál, ktorý môže držať ľubovoľné jadro, a `CtlCmd` je ich spoločná sada príkazov: pridávanie a odstraňovanie adries, pridávanie a odstraňovanie trás, synchronizácia celej tabuľky a úprava MTU.

- Pre každú adresu sa ponecháva iba jeden prefix; odstránenie sa vykonáva podľa identity adresy a ak položka už neexistuje, považuje sa to za úspech.
- Pre spravovaný cieľový prefix sa ponecháva iba jedna trasa; odstránenie sa uplatňuje podľa identity a ak už neexistuje, rovnako sa to považuje za úspech.
- Pri odstraňovaní odvodenom zo snímky sa neodstránia riadky vytvorené samotným systémom; ani bežné pridávanie a odstraňovanie neprepisuje systémové riadky.
- `sync_addr_li` a `sync_route_li` vykonávajú zosúladenie v rámci celého stroja: porovnávajú podľa adresy alebo cieľového prefixu a odosielajú iba rozdiely. Ak sa tá istá adresa opakuje, rozhoduje jej posledný zápis; zmena prefixu znamená jedno odstránenie a jedno pridanie.
- Obe strany porovnávania trás prechádzajú cez `norm_route`. Predvolená implementácia maskuje cieľový prefix na adresu siete a nešpecifikovaný preferovaný zdroj prevádza na `None`; Linux navyše prevádza metric `0` na predvolenú prioritu jadra `1024`, takže `metric: 0` v Linuxe znamená predvolenú prioritu, nie zástupnú hodnotu. Implementácia musí byť idempotentná a `add_route`, `del_route` a `route_li` musia používať rovnaký normalizovaný tvar.

### Snímka riadiacej roviny

`CtlCache` uchováva adresy a trasy nainštalované na jednom zariadení, takže `TunCtl::addr_li` a `TunCtl::route_li` nemusia zakaždým čítať údaje z jadra.

Spravuje iba snímku a pravidlá identity; systémové volania, idempotentné spracovanie errno a normalizované tvary jednotlivých platforiem zostávajú v backende:

- Pre jednu adresu sa ponecháva iba jeden prefix; odstránenie sa uplatňuje podľa identity adresy a odstráni všetky varianty prefixov tejto adresy.
- Predvolene sa pre jeden cieľový prefix ponecháva iba jedna trasa; spravované trasy v Linuxe sa rozlišujú kombináciou cieľového prefixu a metriky, v macOS, Windowse a simulovaných zariadeniach sa deduplikujú podľa cieľového prefixu.
- Pri prepísaní celou tabuľkou z jadra sa odstránia iba úplné duplikáty, preto viacero trás s rovnakým cieľom a rôznymi metrikami zostáva v jadre viditeľných, kým backend neodstráni staré riadky.
- Po odstránení adresy sa pri trasách viazaných na ňu vymaže iba preferovaný zdroj; samotný riadok zostane zachovaný.

### Životný cyklus virtuálnej siete

`Vnet` určuje štyri fázy: pripojenie, príjem paketov, pollovanie odosielania paketov a odpojenie. Riadiaci handle sa odovzdáva pri každom volaní, neukladá sa v sieti, takže sieť nemôže držať handle dlhšie, než je životnosť zariadenia.

Rezerva na začiatku, rezerva na konci a MTU deklarované vo `VnetSpec` môžu byť iba menšie alebo rovné hodnotám nakonfigurovaným v `TunCfg`. Geometriu prijímacích bufferov určuje zariadenie; `run_pinned` pred otvorením zariadenia odmietne väčšie deklarované hodnoty, zatiaľ čo `serve_local` nemá `TunCfg` na porovnanie, a preto zodpovedá volajúci.

### Popis paketov a typy adries

`PktMeta` má pevne danú veľkosť nepresahujúcu 16 bajtov a obsahuje hash toku, `NetId`, veľkosť segmentov GSO, umiestnenie a stav kontrolného súčtu. Pakety GSO majú tri stavy: bez offloadu a s kompletným kontrolným súčtom, bez offloadu s kontrolným súčtom čakajúcim na doplnenie a s offloadom segmentácie; pri offloade sa sloty kontrolného súčtu odvodzujú z typu offloadu a `needs_csum` už nie je smerodajný.

`Ipv6Cidr` zachováva bity hostiteľa zadané pri vytvorení, pretože deklarácie adries sa do jadra odosielajú v pôvodnom tvare; iba `network` a `Ipv6Route::masked` považujú zamaskovanú sieť za identitu. `is_claimable` kontroluje iba adresu a odmietne adresy typu link-local, multicast a loopback aj nešpecifikovanú adresu; dĺžku prefixu posudzuje volajúci a backend pre takéto deklarácie jednotne vracia `NotSupported`.

Pole `pref_src` typu `Ipv6Route` sa uplatňuje v Linuxe a macOS; smerovacie riadky vo Windowse tento atribút nemajú, takže slúži iba na porovnávanie rozdielov v cache; `metric` sa uplatňuje v Linuxe a Windowse, smerovacie správy macOS tento atribút nemajú a rovnako slúži iba na porovnávanie rozdielov v cache.

Predvolené hodnoty `TunCfg` umožňujú priamo otvoriť sieťovú kartu IPv6 s jediným frontom: MTU 1500, rezerva na začiatku 128 bajtov, rezerva na konci 32 bajtov, filtrovanie šumu z link-local a multicastových paketov a povolený `vnet_hdr`. Názov môže mať najviac 15 bajtov a obsahovať iba písmená, číslice, `_`, `-` a `.`; nesmie končiť bodkou ani medzerou.

## Minimálna implementácia

Implementujte sieť, ktorá iba vyprázdni dávku prijatých paketov a pri pripojení deklaruje jednu adresu:

```rust
use itun_trait::{CtlSink, Result, TunBatch, Vnet};

struct Drop;

impl<B: TunBatch, C: CtlSink> Vnet<B, C> for Drop {
  async fn on_attach(&mut self, ctl: &C) -> Result<()> {
    // Pri pripojení zapíše virtuálnu adresu IPv6; zlyhanie ukončí toto spustenie.
    ctl.add_addr("2001:db8::1/64".parse()?).await
  }

  async fn on_tun_rx(&mut self, batch: &mut B, _ctl: &C) -> Result<()> {
    // Dávky sa opakovane používajú, takže ak si ich sieť chce ponechať, musí si pakety sama skopírovať.
    batch.clear();
    Ok(())
  }

  async fn poll_tun_tx(&mut self, _batch: &mut B, _ctl: &C) -> Result<usize> {
    // Ak nie sú čakajúce pakety na odoslanie, vráti 0; odosielacia cesta počká s ďalším pollovaním na ďalšiu udalosť zariadenia.
    Ok(0)
  }
}
```

## Rozhrania

### `Vnet`

Jediný vstupný bod životného cyklu siete. `on_attach` a `on_detach` predvolene končia úspechom; `on_tun_rx` a `poll_tun_tx` je potrebné implementovať. Runtime súbežne polluje príjem paketov a `poll_tun_tx`; ak sa príjem dokončí prvý, future odosielania sa zahodí. Sieť preto môže pakety vložiť do dávky vopred, ale každý paket už vložený do dávky musí byť možné odoslať samostatne.

### `VnetSpec`

Deklaruje rezervu na začiatku, rezervu na konci a maximálnu dĺžku paketu, ktoré sieť potrebuje. Predvolené hodnoty sú zhodné s `TunCfg`.

### `TunQueue`

Fronty zariadenia. `recv_batch` možno zrušiť iba vo fáze čakania na pakety; `send_batch` nezaručuje bezpečnosť zrušenia a jeho future sa zahadzuje iba pri odstraňovaní zariadenia.

### `TunCtl`

Synchrónny riadiaci handle. `apply_cmd` rozdeľuje `CtlCmd` do konkrétnych metód; `sync_addr_li` a `sync_route_li` poskytujú zosúladenie s minimálnymi rozdielmi; `norm_route` určuje tvar, v ktorom zariadenie ukladá trasy.

### `CtlSink`

Asynchrónny kanál na odovzdávanie riadiacich príkazov. `submit` odošle jeden príkaz a dokončí sa po jeho aplikovaní zariadením; ostatné metódy sú pohodlnými obálkami rovnomenných operácií `TunCtl`. Synchronizácia celej tabuľky rovnako zosúladuje stav celého zariadenia, preto ak viacero sietí zdieľa jedno zariadenie, mali by sa položky pridávať a odstraňovať jednotlivo.

### `CtlCache`

Spoločná snímka adries a trás pre backendy. `addr_li` / `route_li` vracajú zoradené, deduplikované zoznamy iba na čítanie; `replace_addr_li` / `replace_route_li` ich prepíšu celou tabuľkou z jadra; `record_addr` / `forget_addr` spravujú jeden prefix podľa identity adresy, `addr` vráti prvý tvar tejto adresy a `contains_addr` zistí, či existuje presný tvar; `record_route` / `forget_route` spravujú jednu trasu podľa cieľového prefixu, `record_route_at` / `forget_route_at` slúžia v Linuxe na správu podľa cieľového prefixu a metriky; `route_other_metric` vyhľadá staré riadky s rovnakým cieľom a inou metrikou; `clear_pref_src` po odstránení adresy vymaže preferovaný zdroj trás viazaných na ňu. Systémové volania a spracovanie errno nie sú súčasťou tohto typu.

### `CtlCmd`

Výčet riadiacich príkazov: `SetMtu`, `AddAddr`, `DelAddr`, `SyncAddrList`, `AddRoute`, `DelRoute`, `SyncRouteList`.

### `TunPkt`

Rozhranie na úpravu hlavičky a konca jedného paketu priamo na mieste. Každá operácia buď uspeje, alebo ponechá paket nezmenený: pri nedostatočnej rezerve vráti `false` alebo `None` a neskráti dátovú časť.

### `TunBatch`

Kontajner usporiadanej dávky: `push`, `pop`, `slice`, `slice_mut`, `drop_front`, `clear`, `alloc_one`. `drop_front` slúži na odstránenie úvodných paketov, ktoré zariadenie prijalo.

### `TunCfg`

Konfigurácia zariadenia. `validate` pred otvorením kontroluje minimálne MTU, nenulový počet frontov a platnosť názvu rozhrania; platforma však stále môže odmietnuť hodnoty, ktoré tento typ akceptuje, a nahlási to konkrétny backend.

### `Ipv6Cidr`

Adresa a dĺžka prefixu. Podporuje `FromStr`: adresa bez prefixu sa parsuje ako `/128`, `addr/prefix` ako zodpovedajúci prefix; dĺžka prefixu nad 128 vráti `InvalidCidr`. `is_claimable` určuje, či možno adresu deklarovať.

### `Ipv6Route`

Cieľový prefix, preferovaný zdroj a metrika. `masked` maskuje cieľ na adresu siete a nešpecifikovaný preferovaný zdroj prevádza na `None`.

### `NetId`

Identifikátor virtuálnej siete, ktorý spolu s paketom vstupuje do `PktMeta` a umožňuje demultiplexoru rozlišovať siete bez opakovaného parsovania dátovej časti.

### `TunError`

Zjednotená chyba kontraktu. Backend mapuje zlyhania operačného systému na sémantické varianty ako `PermissionDenied`, `AlreadyExists`, `NotFound`, `NotSupported`, `Closed` a podobne; chyby, ktoré nemožno zaradiť, zostávajú zachované ako `Io`.
