# itun

[hio](https://atomgit.com/net3/hio) 기반 크로스 플랫폼 IPv6 가상 NIC 래퍼 라이브러리.

비즈니스 코드에서 Linux, macOS, Windows의 커널 인터페이스 차이를 숨기고, 코어에 바인딩된 송수신 루프, 싱글코어 패킷 풀, 런타임 주소 및 라우팅 제어, 그리고 단일 가상 NIC로 복수의 가상 네트워크를 수용하는 기능을 제공합니다.

네트워크, 터널 및 전송 프로토콜 구현을 커버하려면 이 crate에만 의존하면 되며, 플랫폼 백엔드를 직접 선택할 필요가 없습니다.

## 성능 평가

${ ./bench.md }

## 모듈 구조

- [itun_trait](https://crates.io/crates/itun_trait): IPv6 장치 제어, 동적 주소/라우팅 변경, `TunQueue` 및 `Vnet` 비동기 계약.
- [itun_pkt](https://crates.io/crates/itun_pkt): 제로 클리어 싱글코어 `PktPool`(기본 128바이트 헤더 리저브 및 32바이트 테일 리저브), IPv6 파싱 필터, RFC 1071 체크섬 및 GRO/GSO 엔진.
- [itun_linux](https://crates.io/crates/itun_linux): `IFF_MULTI_QUEUE` 코어별 독립 큐, `IFF_VNET_HDR` TCP/UDP GSO/GRO 오프로드, `AF_NETLINK` 제어 및 `IFA_F_NODAD`.
- [itun_mac](https://crates.io/crates/itun_mac): `utun`을 `recvmsg_x` / `sendmsg_x`와 결합하여 배치 벡터화 송수신 및 BSD `ioctl` / `PF_ROUTE` 지원.
- [itun_win](https://crates.io/crates/itun_win): Wintun 공유 메모리 링을 IOCP 대기 패킷에 연결하고, IP Helper로 `DadTransmits = 0` 설정.
- [itun_mock](https://crates.io/crates/itun_mock): 특권 없이 결정론적인 양방향 모의 NIC.
- [itun_mux](https://crates.io/crates/itun_mux): 프리픽스 중복 검증 테이블, 최소 제어 증분 및 싱글코어 플로우 캐시 분배기(`mux` 특징으로 기본적으로 활성화).
- [elev](https://crates.io/crates/elev) / [hotup](https://crates.io/crates/hotup): 크로스 플랫폼 권한 상승 및 시스템 서비스, 동적 라이브러리와 실행 파일 핫업그레이드 감독 및 이전 버전 비동기 회수(`hot` 특징으로 활성화).

플랫폼 백엔드는 컴파일 타임 별칭 `PlatCtl`, `PlatQueue`, `open_plat`으로 선택되며, 패킷 경로와 제어 경로 모두에 `dyn` 디스패치가 없습니다.

## hio와의 관계

런타임, 채널 및 시그널 처리는 [hio](https://atomgit.com/net3/hio)로 통합되고, 패킷 블록 할당은 [hio_buf](https://crates.io/crates/hio_buf)로 통합됩니다.

이 crate는 hio의 `chan`과 `signal` 특징을 활성화합니다:

- `CtlHandle`은 `hio::chan`의 로크리스 MPMC 채널과 원샷 응답 유닛을 사용해 제어 명령을 임의의 코어에서 장치 코어로 전달합니다.
- `stop::ctrl_c`는 `hio::signal`의 원샷 스톱 관측을 사용하며, 프로세스 시그널 백엔드와 동일한 래치를 공유합니다.

각 플랫폼 백엔드는 `watch` 특징을 각각 활성화하고, `hio::watch::wait_raw_fd`로 TUN 디스크립터, 제어 소켓 또는 Wintun 이벤트가 준비될 때까지 대기하며 빈 로딩 폴링을 하지 않습니다.

비즈니스 코드는 `itun`에만 의존하면 되며, hio의 플랫폼 드라이버를 직접 선택하거나 구성할 필요가 없습니다.

## 실행 방식

`run_pinned`은 `&TunCfg`와 "인덱스로 가상 네트워크 생성" 클로저를 받으며, `serve_local`은 이미 열린 큐, 제어 평면, 패킷 풀 및 가상 네트워크 하나를 받습니다.

### `serve_local`

현재 스레드는 한 큐를 독점하며, 송수신이 같은 라운드에서 교차 수행되어 싱글코어 포워딩, 테스트 또는 호출자에서 스레드를 직접 관리하는 시나리오에 적합합니다.

제어 채널은 같은 코어에서 병렬로 구동되므로, 로컬 또는 크로스 코어에서 제출한 제어 명령 모두 제어 코어를 깨울 수 있으며 주기적 폴링에 의존하지 않습니다.

### `run_pinned`

`queue_cnt`에 따라 코어 바인딩 실행. 각 코어의 가상 네트워크는 클로저가 인덱스로 생성하며, 클로저는 두 번 호출됩니다: 장치를 열기 전에 `Vnet::spec`만 읽어 들어맞지 않는 기하학을 거부하고, 이후 해당 코어에서 실제 실행 인스턴스를 생성합니다. 생성 함수는 독점 리소스를 점유하면 안 되며, 프로브 인스턴스는 즉시 폐기됩니다.

큐 수와 코어 수의 대응 관계:

- 백엔드가 반환한 큐 수가 코어 수와 같으면 각 코어가 한 큐를 독점하여 장치를 직접 구동합니다.
- 백엔드가 단일 큐만 노출할 때(`utun`, Wintun), 0번 코어가 장치를 보유하고 플로우 해시를 기반으로 패킷을 나머지 코어로 팬아웃합니다.
- 큐 수가 코어 수도 1도 아닌 경우(0, 또는 1보다 많지만 코어 수와 다름)에는 백엔드 미지원으로 간주하고 오류를 즉시 반환하며, 나머지 큐를 여러 코어에 강제로 분배하지 않습니다.

팬아웃 라우팅 키는 단방향 5-tuple 해시이며, 동일 연결의 양방향은 서로 다른 코어에 배치되므로 플로우별 상태를 방향으로 분리해야 합니다.

팬아웃 경로의 채널이 가득 차면 NIC 드롭으로 처리하며 제어 코어를 차단하지 않습니다. 업스트림 응답은 배치당 최대 약 `64 - 64/(코어 수+1)`를 점유하여 본 코어의 자체 아웃바운드에 여가를 확보합니다.

직결, 팬아웃 owner 및 워커 코어의 아웃바운드는 모두 패킷 수신/다운스트림과 병렬 폴링합니다: `poll_tun_tx`가 장기간 `Pending`이어도 패킷 수신과 스톱 응답이 가능해야 하며, 취소 가능해야 합니다. `Ok(0)` 반환 후에는 다음 수신, 응답 또는 다운스트림 이벤트가 발생해야 다시 폴링됩니다.

### 기오메트리 검증

수신 버퍼의 기오메트리는 `TunCfg`로 결정되며, `Vnet::spec`은 그보다 적게만 요청할 수 있습니다. 헤더 리저브, 테일 리저브 또는 MTU가 설정값을 초과하면 `run_pinned`은 장치를 열기 전에 해당 네트워크를 거부하여, 약속된 것보다 좁은 블록을 전달하지 않습니다.

`serve_local`은 `TunCfg`를 받을 수 없으므로 이 비교는 호출자가 책임집니다.

### 스톱 및 오류

어느 코어든 종료(오류 또는 스톱)되면 나머지 코어에 스톱을 브로드캐스트하며, 직결과 팬아웃 모두 동일한 동작을 합니다.

모두 종료 후 인덱스가 가장 작은 실패 코어의 오류를 반환하며, 시간적으로 가장 먼저 실패한 것이 아닙니다; `Closed`는 폴백으로만 사용되고, 실제 오류가 있으면 실제 오류를 반환합니다.

`run_pinned`에는 스톱 매개변수가 없으므로 스톱 소스는 절대 완료되지 않아 오류로만 종료됩니다. 깔끔한 스톱이 필요하면 `run_pinned_with_stop`을 사용하면, 종료 후 각 코어가 정상 `on_detach`를 거쳐 `Ok(())`를 반환합니다.

## 그라운트풀 스톱

`run_pinned_with_stop`은 스톱 팩토리를 받습니다. 팩토리는 코어당 한 번 호출되며, **어느 하나** future가 완료되면 런너는 나머지 코어에 스톱 이벤트를 브로드캐스트합니다; `Notify::notify_one`의 스토어드 퍼밋은 "아직 poll하지 않은" 창을 커버하기에 충분하고, `notify_waiters`는 대기자가 없으면 이벤트를 유실합니다.

`itun::stop::ctrl_c`는 첫 번째 Ctrl+C에서 완료되며, Unix에서는 동시에 `SIGTERM`에 응답합니다. hio 런타임 내에서 첫 poll 시에만 무장됩니다; 시그널을 무장할 수 없는 백엔드는 future를 영구 적체시켜 장치를 계속 실행하도록 하며, 누락된 시그널 인프라를 묵시적 스톱으로 만들지 않습니다.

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
  // 팩토리는 코어당 한 번 호출; 어느 future가 완료되면 모든 코어가 스톱됩니다.
  run_pinned_with_stop(&cfg, Placement::default(), ctrl_c, |_core| Idle)
}
```

제어 평면은 제어 핸들을 보유하는 코어에만 존재합니다. 해당 코어는 나머지 코어의 `on_detach`가 끝날 때까지 명령을 계속 처리하며, 포트 닫기 대기에는 5초 상한이 있어 각 코어가 detach에서 주소와 라우팅을 정리할 수 있습니다. 하지만 호출 반환은 각 코어의 future가 종료되는지에 달려 있고, 네트워크 자체가 결코 반환하지 않으면 강제 취소되지 않습니다.

`serve_local`도 동일하게 `stop` future를 받습니다. 완전한 로컬 모의 스톱 예제는 `examples/ctrl_c.rs`를 참조하세요.

렌더링 루프에서 future를 기다리지 않고 폴링할 필요가 있으면, [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c)의 `CtrlC` 래치를 사용하세요:

```rust
use hio_ctrl_c::CtrlC;

fn render_loop() {
  let sig = CtrlC::new();
  // hio 런타임 내에서 Ctrl+C와 Unix SIGTERM을 무장합니다.
  if !sig.watch_shutdown() {
    // 현재 스레드가 hio 런타임 내에 없으므로 시그널이 무장되지 않습니다.
    return;
  }
  loop {
    // 프레임 하나 렌더링; 프레임마다 원자 읽기 한 번만 수행하고 future를 생성하지 않습니다.
    if sig.hit() {
      break;
    }
  }
}
```

`itun::stop::ctrl_c`와 `hio_ctrl_c`는 동일한 시그널 백엔드를 공유합니다. `watch` / `watch_shutdown`을 호출하지 않는 한, 래치를 보유하는 것 자체로는 프로세스 핸들러를 설치하지 않으며 전역 부작용도 발생하지 않습니다.

## 동적 제어

모든 엔트리는 클로너블한 `CtlHandle`을 가상 네트워크에 전달합니다. 다운스트림 태스크는 장치 실행 중 가상 IPv6 주소와 라우팅을 추가/삭제하거나 MTU를 조정할 수 있습니다.

핸들은 명령 하나를 제출하고 제어 코어가 적용할 때까지 대기합니다: 전 과정 로크리스이며, 명령은 복사 대신 이동되고, 큐는 확장 시에만 할당됩니다.

- 이미 종료된 실행에 대해 생성된 핸들은 즉시 `Closed`를 반환합니다.
- 아직 런너가 제어 서비스를 보유하지 않을 때 생성된 핸들은 다음 실행을 대기합니다. 그 시점이 제어 코어가 존재하고 명령을 처리하는 때이기 때문입니다.
- 제어 서비스는 실행 종료 시 현재 제너션을 닫고 빈 새 제너션을 열기 때문에, 레이스에서 늦게 도착한 제출도 `Closed`를 반환하며 영구 응답 불가로 남지 않습니다.

## 사용 데모

### 커스텀 가상 네트워크 및 동적 제어

`Vnet`을 구현하여 커널에서 오는 IPv6 패킷을 처리하고, `CtlSink`를 통해 런타임에 주소를 추가/삭제하거나 라우팅을 조정 또는 MTU를 변경합니다:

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
    // 마운트 시 초기 가상 IPv6 주소를 기록합니다.
    ctl.add_addr(self.init_addr).await
  }

  async fn on_tun_rx(&mut self, batch: &mut PktBatch, ctl: &C) -> TunResult<()> {
    while let Some(mut pkt) = batch.pop() {
      // 리저브된 테일에서 인플레이스 엔캡슐레이션 마커를 추가하며 페이로드 데이터를 이동할 필요가 없습니다.
      if let Some(tail) = pkt.spare_tail_mut(TAG.len()) {
        tail.copy_from_slice(&TAG);
        pkt.push_tail(TAG.len());
      }
      self.pending_li.push(pkt);
    }
    // 첫 패킷에서 주소를 추가하고 라우팅을 설정한 후 MTU를 조정하며, 이후 배치는 시스템 콜을 반복하지 않습니다.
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

완전한 실행 가능한 예제는 `examples/echo_mock.rs`를 참조하세요.

### 로컬 실행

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

`MockTunPair`는 `itun::mock`에 있으며 crate 루트에서 재수출되지 않습니다; `CtlServer`, `serve_local`, `run_pinned_with_stop`은 `itun` 루트에서 직접 가져옵니다.

### 다중 가상 네트워크 단일 NIC 공유 분배

기본 활성화된 `mux` 모듈은 `ClaimTable`로 프리픽스 중복을 검증하고 최소 제어 증분을 배포하며, `MuxRouter`를 통해 플로우 캐시로 대응 가상 네트워크에 분배합니다:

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
  // 세 번째 매개변수는 장치 자체의 MTU입니다: 마지막 MTU를 선언한 네트워크가 떠날 때 이를 복원합니다.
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

완전한 예제는 `examples/mux_demo.rs`를 참조하세요.

## 인터페이스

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

현재 코어에서 큐 하나와 가상 네트워크 하나를 구동합니다. 먼저 `Vnet::spec`이 풀 블록으로 수용 가능한지 검증한 후 네트워크를 마운트하고 송수신을 교차 수행하며, 스톱 또는 오류 후 `on_detach`를 실행합니다. 루프 실패를 우선 보고하고, 그렇지 않으면 디테이치 실패를 보고합니다.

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

`queue_cnt`에 따라 코어 바인딩 실행, 코어당 가상 네트워크 하나. `Placement`가 CPU를 선택하며 기본적으로 물리적 퍼포먼스 코어를 우선합니다. 스톱 소스가 없으면 장치 오류 또는 팬아웃 워커 코어 종료 시에만 반환합니다.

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

`run_pinned`과 동일하지만 코어당 스톱 future 하나를 받습니다; 어느 하나 완료되면 스톱을 브로드캐스트하고 `Ok(())`으로 종료합니다. 코어 수, 토폴로지 및 기오메트리는 장치를 열기 전에 모두 확인됩니다.

### `CtlServer::new`

이미 열린 동기식 장치 제어 핸들을 래핑합니다. 각 장치 코어에는 서비스 인스턴스 하나만 있어야 합니다.

### `CtlServer::handle`

현재 제어 제너션을 가리키는 `CtlHandle`을 생성합니다. 실행 종료 후 해당 핸들이 명령을 제출하면 `Closed`를 반환하며, 실행 시작 전에 생성된 핸들은 다음 실행을 대기합니다.

### `CtlServer::ctl`

서비스가 보유한 동기식 장치 핸들을 참조하며, 실행 전 구성 또는 실행 후 읽기에 사용할 수 있습니다.

### `CtlHandle`

`CtlSink`를 구현하며, `'static + Send + Sync + Clone`입니다. `submit`은 `CtlCmd`를 로크리스 큐에 넣고 제어 코어가 적용한 후 완료합니다; 주소, 라우팅 및 MTU의 편의 메서드는 `CtlSink`가 제공합니다.

### `stop::ctrl_c`

첫 번째 Ctrl+C를 대기하며, Unix에서는 동시에 `SIGTERM`을 대기합니다. `run_pinned_with_stop`의 팩토리 또는 `serve_local`의 스톱 future로 사용합니다. 이용 가능한 시그널 백엔드가 없으면 영구 적체됩니다.

### `open_plat`

대상 플랫폼에 따라 장치를 열고 `(PlatCtl, Vec<PlatQueue>)`를 반환합니다. Linux는 인터페이스를 올리고, macOS는 먼저 큐를 연 뒤 그 이름으로 제어 평면을 구성하며, Windows는 Wintun 어댑터와 세션을 열거나 생성합니다.

### `PlatCtl` / `PlatQueue`

컴파일 타임에 선택된 플랫폼 제어 핸들 및 큐 타입: Linux는 `LinuxTunCtl` / `LinuxTunQueue`, macOS는 `MacTunCtl` / `MacTunQueue`, Windows는 `WinTunCtl` / `WinTunQueue`입니다. 각각 `TunCtl`과 `TunQueue<Batch = PktBatch>`를 구현합니다.

### `Error`

래퍼 레이어 오류: `Tun(TunError)`는 계약 실패를, `Io(std::io::Error)`는 런타임 또는 장치의 OS 실패를 전달합니다.

### `Result`

`Result<T>`는 `std::result::Result<T, Error>`의 별칭으로, `serve_local`, `run_pinned` 및 `run_pinned_with_stop`이 사용합니다.

## 선택적 특징

- `mux`(기본): `itun_mux`를 `itun::mux`로 재수출하여 단일 NIC로 복수의 가상 네트워크를 수용합니다.
- `mock`: `itun_mock`를 `itun::mock`로 재수출하여 특권 없이 테스트 장치를 제공합니다. `MockTunPair`는 여기에서만 가져올 수 있습니다.
- `hot`: `elev`를 그대로 재수출하며, `hotup`을 `itun::hot`으로, `hotup::abi`를 `itun::abi`로 재수출하여 권한 상승, 시스템 서비스, 동적 라이브러리 및 실행 파일 핫업그레이드에 사용합니다.
- `full`: `mux`, `hot`, `mock`를 동시에 활성화합니다.

## 성능 평가 상세

${ ./bench/detail.md }
