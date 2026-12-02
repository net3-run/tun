# itun

Façana multiplataforma d'adapters de xarxa virtual IPv6 basada en [hio](https://atomgit.com/net3/hio).

Amaga el codi d'aplicació les diferències d'interfície de nucli entre Linux, macOS i Windows; ofereix un bucle de recepció/enviament lligat al nucli, un pool de paquets per nucli, control d'adreces i rutes en temps d'execució, i la capacitat d'un sol adapter virtual per gestionar diverses xarxes virtuals.

Per implementar protocols de xarxa, túnel i de transport, només cal dependre d'aquest crate, sense haver d'elegir directament el backend de la plataforma.

## Avaluació de rendiment

${ ./bench.md }

## Estructura de mòduls

- [itun_trait](https://crates.io/crates/itun_trait): control de dispositius IPv6, canvis dinàmics d'adreces/rutes i el contracte asíncron de `TunQueue` i `Vnet`.
- [itun_pkt](https://crates.io/crates/itun_pkt): `PktPool` de nucli únic sense apantallat a zero (128 bytes de capçalera reservada i 32 bytes de cua reservada per defecte), anàlisi i filtratge IPv6, suma de control RFC 1071 i motor GRO/GSO.
- [itun_linux](https://crates.io/crates/itun_linux): cues independents per nucli amb `IFF_MULTI_QUEUE`, descarrega de GSO/GRO per TCP/UDP amb `IFF_VNET_HDR`, control per `AF_NETLINK` i `IFA_F_NODAD`.
- [itun_mac](https://crates.io/crates/itun_mac): `utun` amb `recvmsg_x` / `sendmsg_x` per a enviat/recepció vectorial per lots i `ioctl` / `PF_ROUTE` de BSD.
- [itun_win](https://crates.io/crates/itun_win): anell de memòria compartida de Wintun connectat a IOCP per a l'espera de paquets; IP Helper amb `DadTransmits = 0`.
- [itun_mock](https://crates.io/crates/itun_mock): adapter simulat bidireccional determinista sense privilegis.
- [itun_mux](https://crates.io/crates/itun_mux): taula de validació de superposició de prefijos, increment de control mínim i distribuïdor de fluxes amb memòria cau de nucli únic (activat per defecte amb el tret `mux`).
- [elev](https://crates.io/crates/elev) / [hotup](https://crates.io/crates/hotup): elevació de privilegis multiplataforma i serveis del sistema, supervisió d'actualització en calent de biblioteques dinàmiques i fitxers executables, i recollida asíncrona de versions anteriors (activat amb el tret `hot`).

El backend de plataforma s'Selecciona mitjançant els àlies en temps de compilació `PlatCtl`, `PlatQueue` i `open_plat`; ni el camí de paquets ni el camí de control fan ús de distribució `dyn`.

## Relació amb hio

L'entorn d'execució, els canals i el maneig de senyals s'han unificat a [hio](https://atomgit.com/net3/hio), i l'assignació de blocs de paquets a [hio_buf](https://crates.io/crates/hio_buf).

Aquest crate activa els trets `chan` i `signal` de hio:

- `CtlHandle` utilitza el canal MPMC sense bloqueig de `hio::chan` i l'unitat de resposta d'un sol ús per enviar ordres de control des de qualsevol nucli al nucli del dispositiu.
- `stop::ctrl_c` utilitza l'observació d'aturada d'un sol ús de `hio::signal` i comparteix el mateix llavero amb el backend de senyals del procés.

Cada backend de plataforma activa el tret `watch` i utilitza `hio::watch::wait_raw_fd` per esperar que el descriptor TUN, el socket de control o un esdeveniment de Wintun estiguin llestos, sense pol·lugar en buit.

El codi d'aplicació només depèn d'`itun`; no cal seleccionar ni configurar el controlador de plataforma de hio.

## Modes d'execució

`run_pinned` rep un `&TunCfg` i un tancament que «crea una xarxa virtual per índex»; `serve_local` rep les cues ja obertes, el pla de control, el pool de paquets i una xarxa virtual.

### `serve_local`

El fil actual té exclusivitat d'una cua; la recepció i l'enviament s'intercalen en el mateix cicle. Apt per a commutació de nucli únic, proves o escenaris on el crident gestiona els fils per si mateix.

El canal de control es pilota de forma concurrent al mateix nucli; per tant, les ordres de control enviades localment o des d'un altre nucli desperten el nucli de control, sense dependre de pol·lugeig periòdic.

### `run_pinned`

L'execució queda fixada als nuclis segons `queue_cnt`. La xarxa virtual de cada nucli es crea mitjançant el tancament per índex; el tancament s'invoca dues vegades: abans d'obrir el dispositiu només es llegeix `Vnet::spec` per descartar geometries que no hi caben, i després es crea la instància real a aquell nucli. El constructor no pot reservar recursos exclusius, ja que la instància d'exploració es descarta immediatament.

Correspondència entre el nombre de cues i el de nuclis:

- Quan el nombre de cues retornades pel backend és igual al de nuclis, cada nucli té una cua exclusiva i pilota el dispositiu directament.
- Quan el backend només exposa una cua (`utun`, Wintun), el nucli 0 reté el dispositiu i distribueix els paquets als altres nuclis segons la suma de control del flux.
- Si el nombre de cues no és ni el de nuclis ni 1 (ni 0, ni més d'una sense coincidir amb el de nuclis), es considera no admes pel backend i es retorna un error, en lloc de repartir forçadament les cues restants entre diversos nuclis.

La clau de enrutament de distribució és una suma de control unidireccional de cinc elements; les dues direccions d'una mateixa connexió cauen en nuclis diferents, per tant l'estat per flux s'ha de mantenir separat per direcció.

Quan el canal del circuit de distribució s'omple, es tracta com a pèrdua de paquets a l'adapter, sense bloquejar el nucli de control. Les respostes cap amunt ocupen com a màxim uns `64 - 64/(nº de nuclis+1)` per lot, deixant espai per a la sortida pròpia del nucli.

Les sortides de connexió directa, del propietari de distribució i dels nuclis de treball es pol·lugeixen en paral·lel amb la recepció / cap avall: fins i tot quan `poll_tun_tx` roman `Pending` durant molt de temps, es poden rebre paquets i respondre a l'aturada; ha de ser cancel·lable. Després de retornar `Ok(0)`, no es torna a pol·lugar fins al següent rebent, retorn o esdeveniment cap avall.

### Validació geomètrica

La geometria dels buffers de recepció la determina `TunCfg`; `Vnet::spec` només pot demanar menys. Quan la capçalera reservada, la cua reservada o el MTU superen els valors configurats, `run_pinned` rebutja la xarxa abans d'obrir el dispositiu i no li entrega blocs més estrets del que s'ha compromès.

`serve_local` no té accés a `TunCfg`; aquesta comparació corre a càrrec del crident.

### Aturada i errors

Quan qualsevol nucli finalitza (per error o aturada), s'emet una aturada per als altres nuclis; el comportament és el mateix en connexió directa i distribució.

Quan tots finalitzen, es retorna l'error del nucli fallit amb l'índex més petit, no el primer en temps; `Closed` només és un valor per defecte, i si hi ha un error real es retorna aquest.

`run_pinned` no porta cap paràmetre d'aturada; la font d'aturada mai no finalitza, per tant només pot acabar per error. Per a una aturada neta, utilitzeu `run_pinned_with_stop`; en finalitzar, cada nucli executa el `on_detach` normal i retorna `Ok(())`.

## Aturada correcta

`run_pinned_with_stop` rep una fàbrica d'aturada. La fàbrica s'invoca un cop per nucli, però en finalitzar **qualsevol** future, el runner difon l'esdeveniment d'aturada als nuclis restants; el permís d'emmagatzematge de `Notify::notify_one` és suficient per cobrir la finestra «encara no pol·lugada», mentre que `notify_waiters` perd l'esdeveniment quan no hi ha esperadors.

`itun::stop::ctrl_c` finalitza amb el primer Ctrl+C i a Unix també respon a `SIGTERM`. Cal pol·lugar-lo per primera vegada dins l'entorn d'execució de hio perquè quedi armat; els backends que no puguin armar senyals deixen el future en suspensió permanent, mantenint el dispositiu en funcionament en lloc de convertir la manca d'infraestructura de senyals en una aturada silenciosa.

```rust
use hio::topo::Placement;
use itun::{run_pinned_with_stop, stop::ctrl_c};
use itun_pkt::PktBatch;
use itun_trait::{CtlSink, Result, TunBatch, TunCfg, Vnet};

struct Idle;

impl<C: CtlSink> Vnet<PktBatch, C> for Idle {
  async fn on_tun_rx(&mut self, batch: &mut PktBatch, _ctl: &C) -> Result<()> {
    batch.clear();
    Ok(())
  }

  async fn poll_tun_tx(&mut self, _batch: &mut PktBatch, _ctl: &C) -> Result<usize> {
    Ok(0)
  }
}

fn main() -> Result<(), itun::Error> {
  let cfg = TunCfg::new().with_queue_cnt(2);
  // La fàbrica s'invoca un cop per nucli; en finalitzar qualsevol future s'aturen tots els nuclis.
  run_pinned_with_stop(&cfg, Placement::default(), ctrl_c, |_core| Idle)
}
```

El pla de control només existeix al nucli que reté el mà de control. Aquest nucli segueix processant ordres fins que el `on_detach` dels altres nuclis finalitzi; hi ha un límit de 5 segons per esperar el tancament del port, de manera que cada nucli pot netejar adreces i rutes al seu detach. Tanmateix, la finalització de la crida depèn de si els futures de cada nucli finalitzen; si la xarxa mateixa mai no retorna, no es cancel·la forçadament.

`serve_local` també accepta un future `stop`. Un exemple complet d'aturada local simulada es troba a `examples/ctrl_c.rs`.

Quan cal pol·lugar en un cicle de renderització sense esperar un future, utilitzeu el llavero `CtrlC` de [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c):

```rust
use hio_ctrl_c::CtrlC;

fn render_loop() {
  let sig = CtrlC::new();
  // Arma Ctrl+C i SIGTERM de Unix dins l'entorn d'execució de hio.
  if !sig.watch_shutdown() {
    // El fil actual no és dins l'entorn d'execució de hio; el senyal no està armat.
    return;
  }
  loop {
    // Renderitza un fotogram; un sol llegit atòmic per fotogram, sense crear futures.
    if sig.hit() {
      break;
    }
  }
}
```

`itun::stop::ctrl_c` i `hio_ctrl_c` comparteixen el mateix backend de senyals. Sempre que no es cridi `watch` / `watch_shutdown`, el fet de retindre el llavero per si sol no instal·la cap processador de procés ni produeix efectes secundaris globals.

## Control dinàmic

Cada punt d'entrada lliura un `CtlHandle` clonable a la xarxa virtual. Les tasques avals poden afegir o eliminar adreces IPv6 virtuals i rutes, o ajustar el MTU, mentre el dispositiu està en funcionament.

El mà envia una ordre i espera que el nucli de control la aplicui: tot el procés és sense bloqueig, l'ordre es mou en lloc de copiar-se, i la cua només s'assigna quan s'ha d'expandir.

- Un mà creat per a una execució ja finalitzada retorna `Closed` immediatament.
- Un mà creat quan encara no hi ha cap runner que retenti el servei de control espera la següent execució, perquè és llavors quan existeix el nucli de control i processa les ordres.
- El servei de control tanca la generació actual i n'obre una de buida en finalitzar l'execució; per tant, els enviaments tardans en una condició de cursa reben `Closed` en lloc d'una espera infinita.

## Demostració d'ús

### Xarxes virtuals personalitzades i control dinàmic

Implementeu `Vnet` per processar paquets IPv6 provinents del nucli i afegiu o elimineu adreces, rutes o ajusteu el MTU en temps d'execució mitjançant `CtlSink`:

```rust
use itun_pkt::{PktBatch, PktBuf};
use itun_trait::{
  CtlSink, Ipv6Cidr, Ipv6Route, Result as TunResult, TunBatch, TunPkt, Vnet,
};

const TAG: [u8; 4] = *b"ITUN";

struct EchoVnet {
  init_addr: Ipv6Cidr,
  dyn_addr: Ipv6Cidr,
  dyn_route: Ipv6Route,
  pending_li: Vec<PktBuf>,
  did_dyn: bool,
}

impl<C: CtlSink> Vnet<PktBatch, C> for EchoVnet {
  async fn on_attach(&mut self, ctl: &C) -> TunResult<()> {
    // Escriu les adreces IPv6 virtuals inicials en muntar.
    ctl.add_addr(self.init_addr).await
  }

  async fn on_tun_rx(&mut self, batch: &mut PktBatch, ctl: &C) -> TunResult<()> {
    while let Some(mut pkt) = batch.pop() {
      // S'afegeixen els marcadors d'encapsulament a la cua reservada in situ, sense desplaçar la dada de càrrega.
      if let Some(tail) = pkt.spare_tail_mut(TAG.len()) {
        tail.copy_from_slice(&TAG);
        pkt.push_tail(TAG.len());
      }
      self.pending_li.push(pkt);
    }
    // Al primer paquet, s'afegixen les adreces, les rutes i s'ajusta el MTU de cop; els lots posteriors no repeteixen les crides de sistema.
    if self.did_dyn {
      return Ok(());
    }
    self.did_dyn = true;
    ctl.add_addr(self.dyn_addr).await?;
    ctl.add_route(self.dyn_route).await?;
    ctl.set_mtu(1400).await
  }

  async fn poll_tun_tx(&mut self, batch: &mut PktBatch, _ctl: &C) -> TunResult<usize> {
    let cnt = self.pending_li.len();
    for pkt in self.pending_li.drain(..) {
      batch.push(pkt);
    }
    Ok(cnt)
  }
}
```

Un exemple complet i executable es troba a `examples/echo_mock.rs`.

### Execució local

```rust
use hio::Runtime;
use itun::{CtlServer, mock::MockTunPair, serve_local, stop::ctrl_c};
use itun_pkt::{PktBatch, PktPool};
use itun_trait::{
  CtlSink, Result as TunResult, TunBatch, TunCfg, TunError, Vnet,
};

struct Idle;

impl<C: CtlSink> Vnet<PktBatch, C> for Idle {
  async fn on_tun_rx(&mut self, batch: &mut PktBatch, _ctl: &C) -> TunResult<()> {
    batch.clear();
    Ok(())
  }

  async fn poll_tun_tx(&mut self, _batch: &mut PktBatch, _ctl: &C) -> TunResult<usize> {
    Ok(0)
  }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
  let cfg = TunCfg::new().with_queue_cnt(1);
  let pair = MockTunPair::new(&cfg)?;
  let mut queue = pair
    .side_a
    .queue_li
    .into_iter()
    .next()
    .ok_or(TunError::NotFound)?;
  let mut server = CtlServer::new(pair.side_a.ctl);
  let mut vnet = Idle;
  Runtime::new()?.block_on(serve_local(
    &mut queue,
    &mut server,
    PktPool::new(),
    &mut vnet,
    ctrl_c(),
  ))?;
  Ok(())
}
```

`MockTunPair` es troba a `itun::mock` i no es reexporta a l'arrel del crate; `CtlServer`, `serve_local` i `run_pinned_with_stop` s'importen directament de l'arrel d'`itun`.

### Distribució de diverses xarxes virtuals que comparteixen un sol adapter

El mòdul `mux`, activat per defecte, utilitza `ClaimTable` per validar superposicions de prefijos i emetre increments de control mínims, i distribueix per memòria cau de fluxos a la xarxa virtual corresponent mitjançant `MuxRouter`:

```rust
use itun::{
  mock::MockTunPair,
  mux::{ClaimTable, MuxClaim, MuxRouter},
};
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, Ipv6Route, NetId, TunBatch, TunCfg, TunCtl, TunError, TunPkt};

fn demo(raw_li: &[Vec<u8>]) -> Result<(), Box<dyn std::error::Error>> {
  let cidr_a: Ipv6Cidr = "2001:db8:a::1/64".parse()?;
  let cidr_b: Ipv6Cidr = "2001:db8:b::1/64".parse()?;
  let claim_a = MuxClaim {
    addr_li: vec![cidr_a],
    route_li: vec![Ipv6Route::new("2001:db8:a::/64".parse()?, Some(cidr_a.addr()), 10)],
    mtu: Some(1500),
  };
  let claim_b = MuxClaim {
    addr_li: vec![cidr_b],
    route_li: vec![Ipv6Route::new("2001:db8:b::/64".parse()?, Some(cidr_b.addr()), 10)],
    mtu: Some(1400),
  };

  let cfg = TunCfg::new();
  let mut table = ClaimTable::new();
  let mut pair = MockTunPair::new(&cfg)?;
  let delta_a = table.upsert(NetId(1), claim_a.clone())?;
  // El tercer paràmetre és el MTU propi del dispositiu: s'utilitza per restablir-lo quan l'última xarxa que ho declara marxi.
  table.sync_ctl(&mut pair.side_a.ctl, &delta_a, cfg.mtu)?;
  let delta_b = table.upsert(NetId(2), claim_b.clone())?;
  table.sync_ctl(&mut pair.side_a.ctl, &delta_b, cfg.mtu)?;

  let mut router = MuxRouter::new();
  router.upsert(NetId(1), &claim_a);
  router.upsert(NetId(2), &claim_b);

  let mut rx = PktBatch::new(PktPool::new());
  for raw in raw_li {
    let mut pkt = rx.alloc_one(DEF_HEADROOM, DEF_TAILROOM, raw.len())?;
    if !pkt.put_payload(raw) {
      return Err(TunError::NoSpace.into());
    }
    rx.push(pkt);
  }
  router.dispatch_rx(&mut rx, &mut |net, pkt| {
    println!("routed to {:?}, len={}", net, pkt.payload().len());
  });
  Ok(())
}
```

Un exemple complet es troba a `examples/mux_demo.rs`.

## Interfícies

### `serve_local`

```rust
pub async fn serve_local<Q, C, V>(
  queue: &mut Q,
  server: &mut CtlServer<C>,
  pool: PktPool,
  vnet: &mut V,
  stop: impl Future<Output = ()>,
) -> itun::Result<()>
```

Pilota una cua i una xarxa virtual al nucli actual. Primer es valida que `Vnet::spec` pugui encabir-se en un bloc del pool, després es munta la xarxa, s'intercalen recepció i enviament, i en cas d'aturada o error s'executa `on_detach`. Es dona prioritat a informar del fallit del cicle; si no, s'informa del fallit del desmuntament.

### `run_pinned`

```rust
pub fn run_pinned<V, F>(
  cfg: &TunCfg,
  place: hio::topo::Placement,
  mk_vnet: F,
) -> itun::Result<()>
where
  F: Fn(usize) -> V + Sync,
  V: Vnet<PktBatch, CtlHandle>;
```

Execució fixada als nuclis segons `queue_cnt`, amb una xarxa virtual per nucli. `Placement` tria la CPU; per defecte prioritza els nuclis de rendiment físics. Sense font d'aturada, només es retorna quan hi ha un error del dispositiu o finalitza un nucli de treball de distribució.

### `run_pinned_with_stop`

```rust
pub fn run_pinned_with_stop<V, F, S, St>(
  cfg: &TunCfg,
  place: hio::topo::Placement,
  stop: S,
  mk_vnet: F,
) -> itun::Result<()>
where
  F: Fn(usize) -> V + Sync,
  V: Vnet<PktBatch, CtlHandle>,
  S: Fn() -> St + Send + Sync,
  St: Future<Output = ()> + Send;
```

Igual que `run_pinned`, però cada nucli rep un future d'aturada; en finalitzar-ne qualsevol es difon l'aturada i s'acaba amb `Ok(())`. El nombre de nuclis, la topologia i la geometria es verifiquen abans d'obrir el dispositiu.

### `CtlServer::new`

Embolicada un mà de control de dispositiu síncron ja obert. Cada nucli de dispositiu hauria de tenir només una instància de servei.

### `CtlServer::handle`

Crea un `CtlHandle` que apunta a la generació de control actual. Després de finalitzar l'execució, el mà que envia ordres retorna `Closed`; un mà creat abans de l'execució espera la següent execució.

### `CtlServer::ctl`

Presta el mà de dispositiu síncron retinent pel servei; pot servir per configurar abans de l'execució o llegir de nou després.

### `CtlHandle`

Implementa `CtlSink`, amb `'static + Send + Sync + Clone`. `submit` envia `CtlCmd` a una cua sense bloqueig i finalitza quan el nucli de control l'ha aplicat; els mètodes d'atafeg per a adreces, rutes i MTU els proporciona `CtlSink`.

### `stop::ctrl_c`

Espera el primer Ctrl+C i, a Unix, també el `SIGTERM`. S'utilitza com a fàbrica per a `run_pinned_with_stop` o com a future d'aturada per a `serve_local`. Si no hi ha cap backend de senyals disponible, roman en suspensió permanent.

### `open_plat`

Obre el dispositiu segons la plataforma objectiu i retorna `(PlatCtl, Vec<PlatQueue>)`. A Linux, s'alça la interfície; a macOS, s'obren primer les cues i després, pel seu nom, s'estableix el pla de control; a Windows, s'obre o es crea l'adaptador i la sessió de Wintun.

### `PlatCtl` / `PlatQueue`

Els tipus de mà de control i cua de plataforma triats en temps de compilació: a Linux, `LinuxTunCtl` / `LinuxTunQueue`; a macOS, `MacTunCtl` / `MacTunQueue`; a Windows, `WinTunCtl` / `WinTunQueue`. Cadascun implementa respectivament `TunCtl` i `TunQueue<Batch = PktBatch>`.

### `Error`

Errors de la façana: `Tun(TunError)` per a fallits del contracte de reenviament; `Io(std::io::Error)` per a fallits del sistema operatiu de l'entorn d'execució o del dispositiu.

### `Result`

`Result<T>` és un àlies de `std::result::Result<T, Error>`; s'utilitza a `serve_local`, `run_pinned` i `run_pinned_with_stop`.

## Trets opcionals

- `mux` (per defecte): reexporta `itun_mux` com a `itun::mux`, per gestionar diverses xarxes virtuals amb un sol adapter.
- `mock`: reexporta `itun_mock` com a `itun::mock`, oferint dispositius de prova sense privilegis. `MockTunPair` només es pot importar d'aquí.
- `hot`: reexporta `elev` tal qual; reexporta `hotup` com a `itun::hot` i `hotup::abi` com a `itun::abi`, per a elevació de privilegis, serveis del sistema i actualització en calent de biblioteques dinàmiques i fitxers executables.
- `full`: activa simultàniament `mux`, `hot` i `mock`.

## Detall de l'avaluació de rendiment

${ ./bench/detail.md }
