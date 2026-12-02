# itun_mac

Šachovcový vektorový odber a odoslanie na `utun` v systéme macOS a natívny BSD ovládaci backend.

Pomocou jedného systémového volania `recvmsg_x` / `sendmsg_x` XNU prenáša až 64 dátových paketov a dvomi segmentmi `iovec` oddelí 4-bytovú hlavičku protokólovej rodiny od IPv6 dátovej časti; príjemová cesta dátoú časť neprenáša ani nezeruje.

Ovládacia rovina priamo používa BSD `ioctl` a routové správy `PF_ROUTE`; neštartuje procesy `ifconfig` ani `route`.

## Vyhodnotenie výkonnosti

${ ./bench.md }

## Hlavné funkcie

### Šachovcové odber a odoslanie

Jeden `utun` ovládaci soket je jedna fronta, bez ohľadu na počet nakonfigurovaných front; pri potrebe viacjadrovosti vyššia vrstva rozkladá tok po jedinej fronte pomocou hashe toku.

`MacTunQueue` pri otvorení sonduje súkromné symboly `recvmsg_x` a `sendmsg_x`:

- Ak sú symboly dostupné, jedno volanie presunie až 64 paketov.
- Ak sandbox symboly skryje, automaticky sa prepní na jeden `recvmsg` / `sendmsg` na paket.

Príjemové sloty predalokujú poolové pakety; druhý iovec priamo ukazuje na dátovú časť paketu, prvý na 4-bytovú scratch oblasť protokólovej rodiny. Po dokončení písania kernel odovzdá len skutočnú dĺžku – neprekopíruje a nezeruje.

Pri odosielaní každý slot obnoví IPv6 rodinnú značku a odosle sa dvomi iovec segmentmi; jeden príjemový kolotoč tieto scratch sloty prepíše, preto sa pri každom odoslaní opäť zapíšu.

Prázdna fronta sa cez hotovostné čakanie kqueue v `hio` pozastaví; fronta, ktorá práve paket dostala, najprv niekoľkokrát okamžite skúsi znova a až potom sa pozastaví. Bez runtime `hio` sa vráta `NotSupported`.

Dĺžka rámcov, ktoré sloty vedia prijať, určuje veľkosť pool bloku mínus hlavičková a záverečná rezerva, preto `mtu_bound` môže byť menšia ako veľkosť bloku; rámy nad hranicu sa neprijímajú.

### Ovládacia rovina

`MacTunCtl` riadi zapínanie a vypínanie rozhrania, MTU, IPv6 adresy a routy:

- Vlajky rozhrania a MTU prebiehajú cez `SIOCGIFFLAGS` / `SIOCSIFMTU`.
- Adresy prebiehajú cez `SIOCAIFADDR_IN6` / `SIOCDIFADDR_IN6`; pri pridávaní s vlajkou `IN6_IFF_NODAD`.
- Routy prebiehajú cez `RTM_ADD` / `RTM_DELETE` na sokete `PF_ROUTE`.

Výmena predpony adresy najprv odstráni starú formu a potom prida novú, pretože Darwin prijme sekundárny alias, ale zachová starú masku. Odstránenie adresy neprepíše jadroú routovú záznam, len vo snímke vyčistí preferovaný zdroj, ktorý ju drží: kernel záznam zachová a nechal systém vybrať iný zdroj; prepísanie by ho mohlo hoci zrušiť.

Prí výmene predpony adresy sa najprv zachytí routa, ktorá ju drží; po opätovnom inštalovaní adresy sa routa preinštaluje:

- Neúspešné odstránenie: snímka sa mení na tvar bez zdroja.
- Odstránenie úspešné, ale opätovné pridanie so zdrojom zlyhalo: pokúsi sa pridať routu bez zdroja, aby sa predišlo čiernej diere cieľa; až keď aj toto ústavné riešenie zlyhá, sa daný záznam odstráni zo snímky.

Routová snímka pre každý cieľový predponoví záznam drží len jednu, pretože routový soket porovnáva cieľ plus masku. Pridanie, ktoré narazí na `EEXIST`, znamená, že predponu už má nejaká routa, nie je však isté, že ju inštaloval práve tento sokel, preto sa do snímky neeviduje; odstraňovanie sa podáva len cieľom, ktoré sú v snímke, aby sa nezmazali hostiteľské vlastné routy.

## Použitie

Kernel prideluje `utun` mená jednotiek, preto sa najprv otvorí fronta a získa sa meno, potom sa meno, MTU a horná hranica, ktorú fronta zvládne, odovzdajú ovládacej rovine:

```rust
use itun_mac::{MacTunCtl, MacTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(MacTunCtl, MacTunQueue), Box<dyn std::error::Error>> {
  let queue = MacTunQueue::open(cfg)?;
  // Ovládacia rovina najprv aplikuje MTU a rozhranie spustí.
  let mut ctl = MacTunCtl::open(queue.name(), cfg.mtu, queue.mtu_bound())?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue))
}
```

Príjem a odoslanie paketov je v súlade s ostatnými backendmi:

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

## Oprávnenia

Vytvorenie `utun` ovládacieho soketu, zmena vlajok rozhrania a MTU, pridávanie a odstraňovanie adries a rôt vyžadujú root oprávnenia.

Pri nedostatočných oprávneniach sa chyba mapuje na `TunError::PermissionDenied`. Crate sám nepovyšuje oprávnenia; ak je potrebné spustiť ako systémovú službu alebo povysiť oprávnenia, možno v kombinácii s vlastnosťou `hot` z `itun` použiť [elev](https://crates.io/crates/elev).

## Rozhranie

### `MacTunQueue::open`

Otvorenie `utun` fronty podľa `TunCfg`. Prázdne meno alebo `utun` necha kernel pridelovať jednotku; `utun<N>` požiada o konkrétnu jednotku. Neplatná konfigurácia, geometria príjmu paketov, ktorá sa nezmestí do pool bloku, alebo zlyhanie nastavenia soketu vrátia chybu; neúspech úpravy bufferu vplyv na otvorenie nemá.

### `MacTunQueue::name`

Vráta meno rozhrania pridelované kernelom.

### `MacTunQueue::mtu_bound`

Vráta maximálne MTU, ktoré sa dá prijať s aktuálnym pool blokom a rezervou. Ovládacia rovina ňou odmieta MTU, ktoré by pri príjme bolo strihané.

### `MacTunCtl::open`

Otvorenie ovládacej roviny, aplikovanie MTU a spustenie rozhrania. `max_mtu` sa zvyčajne prehodnotí ako `queue.mtu_bound()`; MTU pod minimálom IPv6 vráta `InvalidMtu`, nad hornou hranicou vráta `NoSpace`.

### Implementácia `TunCtl` pre `MacTunCtl`

Poskytuje `name`, `if_idx`, `mtu`, `set_mtu`, pridávanie a odstraňovanie adries a rôt a ich načítanie. Odstránenie adries a rôt je idempotentné; routy sa porovnávajú podľa cieľa.

## Závislosti

- [itun_trait](https://crates.io/crates/itun_trait): fronty, ovládacia rovina a typy adries.
- [itun_pkt](https://crates.io/crates/itun_pkt): pool, rozbor IPv6, kontrolný súčet a segmentácia.
- [hio](https://atomgit.com/net3/hio): hotovostné čakanie kqueue poskytnuté vlastnosťou `watch`.
- [libc](https://crates.io/crates/libc): Darwin ovládacie sokety, ioctl a routové správy.

## Podrobnosti vyhodnotenia výkonnosti

${ ./bench/detail.md }
