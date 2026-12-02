# itun_mac

macOS `utun` – hromadové vektorové odesílání a přijímání a nativní BSD ovládací backend.

Přes systémové volání `recvmsg_x` / `sendmsg_x` XNU v jednom volání přesune až 64 datových paketů a dvěma segmenty `iovec` oddělí 4bajtovou hlavičku rodiny protokolů od IPv6 obsahu; přijímací cesta obsah nepřesouvá a nevynuluje.

Ovládací rovina přímo používá BSD `ioctl` a routovací zprávy `PF_ROUTE`, nespouští proces `ifconfig` ani `route`.

## Vyhodnocení výkonu

${ ./bench.md }

## Jádrové funkce

### Hromadové odesílání a přijímání

Jeden `utun` ovládací socket je jedna fronta, bez ohledu na počet nakonfigurovaných front; při potřebe více jader vrchní vrstva provádí na jedné frontě vějířové rozdělení podle streamového hashu.

`MacTunQueue` při otevírání zkontroluje privátní symboly `recvmsg_x` a `sendmsg_x`:

- Když jsou symboly dostupné, jedno volání přesune až 64 paketů.
- Když sandbox skryje symboly, automaticky se přepne na `recvmsg` / `sendmsg` po jednom paketu.

Přijímací sloty mají předpřiřazené pool pakety; druhý iovec přímo ukazuje na obsah paketu, první na 4bajtovou scratch oblast pro rodinu protokolů. Jádro po zápisu přijme jen skutečnou délku, nekopíruje a nevynuluje.

Odesílání u každého slotu obnoví IPv6 značku rodiny protokolů a odešle dvěma segmenty iovec; jedno přijímací kolo přepíše tyto scratch sloty, takže každé odeslání je přepíše znovu.

Prázdná fronta se zastaví přes kqueue ready čekání `hio`; fronta, která právě přijala pakety, nejdřív udělá několik okamžitých opakování, pak se zastaví. Bez `hio` vrací `NotSupported`.

Maximální délka rámu, kterou přijímací slot pojme, je určena pool blokem odečteným rezervami hlavičky a konce; proto `mtu_bound` může být menší než velikost bloku. Rámy přes limit se nepřijmou.

### Ovládací rovina

`MacTunCtl` spravuje zapnutí/vypnutí rozhraní, MTU, IPv6 adresy a routy:

- Značky rozhraní a MTU proběhnou přes `SIOCGIFFLAGS` / `SIOCSIFMTU`.
- Adresy proběhnou přes `SIOCAIFADDR_IN6` / `SIOCDIFADDR_IN6`, při přidání s `IN6_IFF_NODAD`.
- Routy proběhnou přes `RTM_ADD` / `RTM_DELETE` na `PF_ROUTE` socketu.

Změna prefixu adresy nejprve smaže starý tvar a pak přidá nový, protože Darwin přijme druhý alias, ale zachová starou masku. Smazání adresy jádrový záznam routy nepřepisuje, jen ze snapshotu odstraní pevně připojený preferovaný zdroj: jádro ten záznam zachová a systém si vybere jinou zdrojovou adresu; přepis by ho mohl spíš smazat.

Při změně prefixu adresy se k ní pevně připojené routy nejdřív zachytí a po přeinstalaci adresy se přeinstalují:

- Smazání selhalo: snapshot se změní na tvar bez zdroje.
- Smazání uspělo, ale přeinstalace se zdrojem selhala: zkusí se instalace routy bez zdroje, aby se předešlo černé díře; až když i toto selže, se tato položka odejde ze snapshotu.

Routovací snapshot pro každý cílový prefix drží jen jednu položku, protože routovací socket odpovídá podle cíle a masky. `EEXIST` při přidání znamená, že existující route vlastní tento prefix, ale nezaručuje, že ji nainstaloval tento handle, proto se nepřipisuje do snapshotu; smazání se provede jen pro cíle zapsané ve snapshotu, aby se náhodou nezmazaly vlastní routy hostitele.

## Použití

Název jednotky `utun` přiřadí jádro, takže se nejprve fronta otevře a získá se název, pak se název, MTU a horní limit, který fronta zvládne, předá ovládací rovině:

```rust
use itun_mac::{MacTunCtl, MacTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(MacTunCtl, MacTunQueue), Box<dyn std::error::Error>> {
  let queue = MacTunQueue::open(cfg)?;
  // Ovládací rovina nejprve aplikuje MTU a rozhraní zapne.
  let mut ctl = MacTunCtl::open(queue.name(), cfg.mtu, queue.mtu_bound())?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue))
}
```

Odesílání a přijímání je stejné jako u jiných backendů:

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

## Oprávnění

Vytvoření `utun` ovládacího socketu, změna značek rozhraní a MTU, přidávání a mazání adres a rout vyžaduje root oprávnění.

Při nedostatečných oprávněních se chyba mapuje na `TunError::PermissionDenied`. Crate se sám nepromuje; když je potřeba spustit jako systémovou službu nebo zvýšit oprávnění, lze použít s vlastností `hot` z `itun` a [elev](https://crates.io/crates/elev).

## Rozhraní

### `MacTunQueue::open`

Otevírá `utun` frontu podle `TunCfg`. Prázdný název nebo `utun` nechá jádro přiřadit jednotku, `utun<N>` požádá o konkrétní jednotku. Chyba se vrátí při neplatné konfiguraci, když geometrie přijímání se nevejde do pool bloku nebo selže nastavení socketu; selhání ladění bufferů neovlivní otevření.

### `MacTunQueue::name`

Vrací název rozhraní přiřazený jádrem.

### `MacTunQueue::mtu_bound`

Vrací maximální MTU, který se dá přijmout s aktuálním pool blokem a rezervami. Ovládací rovina jím odmítne MTU, který by se při přijímání ořízlo.

### `MacTunCtl::open`

Otevře ovládací rovinu, aplikuje MTU a rozhraní zapne. `max_mtu` se obvykle předá jako `queue.mtu_bound()`; MTU pod IPv6 minimum vrací `InvalidMtu`, nad horní limit vrací `NoSpace`.

### Implementace `TunCtl` pro `MacTunCtl`

Nabízí `name`, `if_idx`, `mtu`, `set_mtu`, přidávání a mazání adres a rout a čtení zpět. Mazání adres i rout je idempotentní; routy se odpovídají podle cíle.

## Závislosti

- [itun_trait](https://crates.io/crates/itun_trait): fronty, ovládací rovina a typy adres.
- [itun_pkt](https://crates.io/crates/itun_pkt): pool, IPv6 parsování, kontrolní součty a segmentace.
- [hio](https://atomgit.com/net3/hio): kqueue ready čekání z vlastnosti `watch`.
- [libc](https://crates.io/crates/libc): Darwin ovládací socket, ioctl a routovací zprávy.

## Detaily vyhodnocení výkonu

${ ./bench/detail.md }
