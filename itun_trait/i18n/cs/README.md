# itun_trait

Smluvní vrstva datové a ovládací roviny pro čistý IPv6 virtuální síťový adaptér.

Backends platforem, enginy zpracování balíčků a vyšší vrstvy virtuálních sítí se spoléhají výhradně na typy a znaky definované v této vrstvě, takže každá vrstva se implementuje pouze jednou a nemusí znát, zda podkladová vrstva je Linux TUN, macOS `utun`, Wintun nebo simulované zařízení v paměti.

Tento crate neobsahuje žádné zařízení, pole ani běhové prostředí a nepředpisuje, jak virtuální síť adresuje protějška.

Všechny asynchronní metody vrací holé `impl Future` s explicitním seznamem zachycení `use<..>`, bez `dyn`, balených future ani omezení `Send`: běhové prostředí drží jádro výhradně pro své vlákno, takže future může přes celou dobu držet `!Send` odkazy.

## Klíčové schopnosti

### Balíčky a šarže bez kopírování

`TunPkt` vyhradí zápisný prostor před a za datovou částí: hlavičky inkapsulace, AEAD nonce a autentizační štítky se čtou a zapisují na místě, bajty datové části se nepřesouvají.

`TunBatch` nese balíčky v pořadí doručení a znovupoužívá podkladový vektor; cesta odesílání volá `alloc_one` přímo pro alokaci z poolu, ke kterému šarž patří, a samotný pool se nedotýká.

### Asynchronní fronty

`TunQueue` poskytuje hromadné odesílání a příjem. Přijem doplní šarži předanou volajícím a vrátí počet nově přidaných balíčků; `Ok(0)` znamená, že aktuálně žádné balíček není. Zrušení future pro příjem musí nechat šarži v původním stavu, protože běhové prostředí ji srovnává se signálem ukončení.

Odeslání vrátí počet předních položek, které zařízení skutečně spotřebovalo; zbylé položky se ponechají pro další kolo. Backendy mohou slučovat balíčky ze stejného proudu, takže tento počet může být menší než počet předaných balíčků. Neúspěšné odeslání mohlo položky částečně spotřebovat; volající musí celou šarži zahodit a nesmí opakovat, aby se předešlo duplicitnímu odeslání.

### Ovládací rovina

`TunCtl` je synchronní úchyt na jádru zařízení; `CtlSink` je asynchronní odesílací port, který může držet libovolné jádro; `CtlCmd` je společný sad příkazů: přidávání a odstraňování adres, přidávání a odstraňování tras, synchronizace celé tabulky a úprava MTU.

- Adresa si uchovává pouze jednu předponu; odebrání se provede podle identity adresy, pokud položka již neexistuje, považuje se za úspěch.
- Spravovaná předpona destinace si uchovává pouze jednu trasu; odebrání se provede podle identity, pokud již neexistuje, považuje se rovněž za úspěch.
- Řádky, které vytvořil sám systém, neodstraňuje smažení odvozené ze snímku; běžné přidávání a odstraňování nemění systémové řádky.
- `sync_addr_li` a `sync_route_li` provádějí celozářízenou rekonciliaci: porovnání podle adresy nebo předpony destinace a odeslání pouze rozdílů. Pokud se stejná adresa opakuje, vyhrává poslední zápis; změna předpony je jedno odebrání a jedno přidání.
- Obě strany porovnání tras procházejí `norm_route`. Výchozí implementace zamaskuje předponu destinace na síťovou adresu a nezadanou preferovanou zdrojovou adresu přemění na `None`; Linux navíc promění metríku `0` na výchozí prioritu jádra `1024`, takže na Linuxu `metric: 0` znamená výchozí prioritu, ne zástupný znak. Implementace musí být idempotentní a `add_route`, `del_route` a `route_li` musí používat stejný formát.

### Snímek ovládací roviny

`CtlCache` ukládá nainstalované adresy a trasy daného zařízení, takže `TunCtl::addr_li` a `TunCtl::route_li` nemusí pokaždé číst jádro.

Udržuje pouze snímek a pravidla identity; systémová volání, idempotence errno a normalizační formáty jednotlivých platforem zůstávají na backendech:

- Adresa si uchovává pouze jednu předponu; odebrání se provede podle identity adresy a odstraní všechny formy předpony této adresy.
- Výchozí pravidlo: jedna předpona destinace uchovává jednu trasu; spravované trasy Linuxu se liší podle předpony destinace a metriky, macOS, Windows a simulační zařízení odstraňují duplikáty podle předpony destinace.
- Při přepsání celou tabulkou jádra se odstraní pouze přesné duplikáty, takže trasy se stejnou destinací a více metrikami zůstávají v jádře viditelné, dokud backend neodstraní staré řádky.
- Po odobrazení adresy se u tras k ní ukotvených vyprázdní pouze preferovaný zdroj; řádek se ponechá.

### Životní cyklus virtuální sítě

`Vnet` stanovuje čtyři fáze: připojení, příjem balíčků, opýtování odesílání a odpojení. Ovládací úchyt se předává s každým vyvoláním, neuložuje se v síti, takže síť nemůže držet úchyt, který by přežil životnost zařízení.

Hlavičková rezervace, závěrová rezervace a MTU hlášená v `VnetSpec` musí být menší nebo rovna hodnotám konfigurace `TunCfg`. Geometrii příjmového bufferu určuje zařízení; `run_pinned` odmítne širší hlášení před otevřením zařízení, `serve_local` nemá `TunCfg` ke srovnání, odpovědnost nese volající.

### Popis balíčků a adresní typy

`PktMeta` má pevně maximálně 16 bajtů, nese hash proudu, `NetId`, velikost segmentu GSO, pozici a stav kontrolního součtu. GSO balíčky mají tři stavy: bez offload s kompletním kontrolním součtem, bez offload s kontrolním součtem čekajícím na doplnění a se segmentačním offload; při offload se slot kontrolního součtu odvodí z typu offload a `needs_csum` již není autoritou.

`Ipv6Cidr` zachovává hostitelská bit z času konstrukce, protože deklarace adres se posílají do jádra beze změny; pouze `network` a `Ipv6Route::masked` považují zamaskovanou síť za identitu. `is_claimable` kontroluje pouze adresu, odmítá link-local, multicast, loopback a neurčené adresy; délku předpony posoudí volající, backendy pro tyto deklarace vracejí jednotně `NotSupported`.

`pref_src` v `Ipv6Route` se uplatní na Linuxu i macOS; řádky odesílání v Windows nemají toto pole, takže se podílí jen na diferenci cache; `metric` se uplatní na Linuxu a v Windows; záznamy tras v macOS nemají toto pole, stejně se podílí jen na diferenci cache.

Výchozí hodnoty `TunCfg` stačí k přímému otevření jednofrontového IPv6 adaptéru: MTU 1500, hlavičková rezervace 128 bajtů, závěrová rezervace 32 bajtů, filtrování link-local a multicast šumu, zapnutý `vnet_hdr`. Jméno je omezeno alfanumerickými znaky, `_`, `-`, `.` do 15 bajtů a nesmí končit tečkou ani mezerou.

## Minimální implementace

Implementace sítě, která pouze vyčistí šarži příjmu a při připojení deklaruje adresu:

```rust
use itun_trait::{CtlSink, Result, TunBatch, Vnet};

struct Drop;

impl<B: TunBatch, C: CtlSink> Vnet<B, C> for Drop {
  async fn on_attach(&mut self, ctl: &C) -> Result<()> {
    // Při připojení zapíše virtuální IPv6 adresu; selhání ukončí tento běh.
    ctl.add_addr("2001:db8::1/64".parse()?).await
  }

  async fn on_tun_rx(&mut self, batch: &mut B, _ctl: &C) -> Result<()> {
    // Šarž se znovupoužívá; pokud má síť balíčky uchovat, musí si je zkopírovat sama.
    batch.clear();
    Ok(())
  }

  async fn poll_tun_tx(&mut self, _batch: &mut B, _ctl: &C) -> Result<usize> {
    // Při nepřítomnosti čekajících balíčků k odeslání vrátí 0; cesta odesílání čeká na další událost zařízení a pak se znovu opýta.
    Ok(0)
  }
}
```

## Rozhraní

### `Vnet`

Jediný vchod do životního cyklu sítě. `on_attach` a `on_detach` jsou výchozí úspěšné; `on_tun_rx` a `poll_tun_tx` je nutné implementovat. Běhové prostředí současně opýtuje příjem i `poll_tun_tx`; když se příjem dokoná dříve, future pro odeslání se zahodí, takže síť může dopředu umístit balíčky do šarže, ale každý balíček již v šarži musí být samostatně odeslatelný.

### `VnetSpec`

Deklaruje hlavičkovou rezervaci, závěrovou rezervaci a maximální délku balíčku, které síť potřebuje. Výchozí hodnoty odpovídají `TunCfg`.

### `TunQueue`

Fronta zařízení. `recv_batch` lze zrušit pouze ve fázi čekání na balíček; `send_batch` nezaručuje bezpečnost zrušení, zahodí se pouze při demontáži zařízení.

### `TunCtl`

Synchronní ovládací úchyt. `apply_cmd` rozřadí `CtlCmd` na konkrétní metody; `sync_addr_li` a `sync_route_li` poskytují minimální rekonciliaci rozdílů; `norm_route` definuje formát, v jakém zařízení ukládá trasy.

### `CtlSink`

Asynchronní odesílací port ovládací roviny. `submit` odešle jeden příkaz a dokončí se po aplikaci na zařízení; zbylé metody jsou zkratkové obalovací vrstvy pro stejnojmenné operace na `TunCtl`. Synchronizace celé tabulky rovněž srovnává celé zařízení; pokud se více sítí dělí jedno zařízení, je třeba přidávat a odstraňovat položku po položce.

### `CtlCache`

Společný snímek adres a tras pro backendy. `addr_li` / `route_li` vrací setřídené, odlíčené seznamy jen pro čtení; `replace_addr_li` / `replace_route_li` přepíší celou tabulkou jádra; `record_addr` / `forget_addr` vedou jednu předponu podle identity adresy, `addr` vezme první formu dané adresy, `contains_addr` zjišťuje, zda daná přesná forma existuje; `record_route` / `forget_route` vedou jednu trasu podle předpony destinace, `record_route_at` / `forget_route_at` slouží Linuxu pro vedení podle předpony destinace a metriky; `route_other_metric` nachází staré řádky se stejnou destinací a jinou metrikou; `clear_pref_src` po odobrazení adresy vyprázdní preferovaný zdroj ukotvených tras. Systémová volání a zpracování errno nejsou součástí tohoto typu.

### `CtlCmd`

Enum ovládacích příkazů: `SetMtu`, `AddAddr`, `DelAddr`, `SyncAddrList`, `AddRoute`, `DelRoute`, `SyncRouteList`.

### `TunPkt`

Rozhraní pro in-place úpravu hlavičky a závěru jednotlivého balíčku. Každá operace buď uspěje, nebo balíček zůstane nezměněn: při nedostatečné rezervaci vrátí `false` nebo `None`, nikdy nezekracuje datovou část.

### `TunBatch`

Pořadový kontejner šarže: `push`, `pop`, `slice`, `slice_mut`, `drop_front`, `clear`, `alloc_one`. `drop_front` slouží k odstranění předních balíčků, které zařízení již přijalo.

### `TunCfg`

Konfigurace zařízení. `validate` před otevřením zkontroluje minimální MTU, nenulový počet front a platnost jména rozhraní; platforma stále může odmítnout hodnoty, které tento typ přijímá, a hlásí to konkrétní backend.

### `Ipv6Cidr`

Adresa s délkou předpony. Podporuje `FromStr`: holá adresa se parsuje jako `/128`, `addr/prefix` se parsuje na příslušnou předponu; předpona nad 128 vrací `InvalidCidr`. `is_claimable` posoudí, zda adresu lze deklarovat.

### `Ipv6Route`

Předpona destinace, preferovaný zdroj a metrika. `masked` zamaskuje destinaci na síťovou adresu a nezadaný preferovaný zdroj přemění na `None`.

### `NetId`

Identifikátor virtuální sítě, přenáší se s každým balíčkem v `PktMeta`, takže rozdělovač může sítě rozlišovat bez opakování parsování datové části.

### `TunError`

Sjednocená chyba smluvní vrstvy. Backendy mapují selhání operačního systému na sémantické varianty jako `PermissionDenied`, `AlreadyExists`, `NotFound`, `NotSupported`, `Closed`; chyby, které nelze klasifikovat, se ponechávají jako `Io`.
