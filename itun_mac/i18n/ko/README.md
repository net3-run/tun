# itun_mac

macOS `utun` 배치 벡터 수발 및 네이티브 BSD 제어 백엔드.

XNU의 `recvmsg_x` / `sendmsg_x` 단일 시스템 콜로 최대 64개 패킷을 전달하고, 두 세그먼트의 `iovec`로 4바이트 프로토콜 패밀리 헤더와 IPv6 페이로드를 분리하며, 수신 경로에서는 페이로드를 이동하지도 초기화하지도 않는다.

제어면은 BSD `ioctl`과 `PF_ROUTE` 라우팅 메시지를 직접 사용하며, `ifconfig` 또는 `route` 프로세스를 실행하지 않는다.

## 성능 평가

${ ./bench.md }

## 핵심 기능

### 배치 수발

`utun` 제어 소켓 하나면 큐 하나이며, 구성한 큐 수가 얼마든 마찬가지다. 멀티코어가 필요하면 상위 계층이 단일 큐에서 플로우 해시로 분산한다.

`MacTunQueue`는 열 때 비공개 심볼 `recvmsg_x`와 `sendmsg_x`를 탐지한다:

- 심볼 사용 가능 시 단일 호출로 최대 64개 패킷을 이동한다.
- 샌드박스가 심볼을 숨길 경우, 패킷당 `recvmsg` / `sendmsg` 한 번으로 자동 폴백한다.

수신 슬롯은 풀 패킷을 미리 배정하며, 두 번째 iovec는 패킷 페이로드를 직접 가리키고, 첫 번째는 4바이트 프로토콜 패밀리 scratch 영역을 가리킨다. 커널이 쓰기를 완료하면 실제 길이만 커밋하고, 복사하거나 초기화하지 않는다.

송신 시 각 슬롯에 IPv6 패밀리 마커를 복원한 후 두 세그먼트 iovec로 전송한다. 수신 라운드가 이 scratch 슬롯을 덮어쓰므로, 모든 송신마다 다시 기록한다.

비어 있는 큐는 `hio`의 kqueue 준비 대기로 일시정지한다. 방금 패킷을 받은 큐는 몇 번 즉시 재시도한 뒤 일시정지한다. `hio` 런타임이 없으면 `NotSupported`를 반환한다.

수신 슬롯이 수용할 수 있는 프레임 길이는 풀 블록에서 헤더 및 테일 예약분을 뺀 값으로 결정되므로, `mtu_bound`가 블록 크기보다 작을 수 있다. 한계를 초과한 프레임은 수신되지 않는다.

### 제어면

`MacTunCtl`은 인터페이스 시작/종료, MTU, IPv6 주소 및 라우팅을 관리한다:

- 인터페이스 플래그와 MTU는 `SIOCGIFFLAGS` / `SIOCSIFMTU`를 통해 처리한다.
- 주소는 `SIOCAIFADDR_IN6` / `SIOCDIFADDR_IN6`를 통해 처리하며, 추가 시 `IN6_IFF_NODAD`를 함께 지정한다.
- 라우팅은 `PF_ROUTE` 소켓의 `RTM_ADD` / `RTM_DELETE`를 통해 처리한다.

주소 접두사 변경 시 먼저 기존 형식을 삭제하고 추가한다. Darwin은 이차 alias를 허용하지만 기존 마스크를 유지하기 때문이다. 주소 삭제는 커널 라우팅 엔트리를 재작성하지 않으며, 스냅샷에서 해당 주소를 고정하고 있는 기본 소스만 제거할 뿐이다. 커널은 해당 항목을 유지하고 시스템이 다른 소스 주소를 선택하도록 하며, 강제로 재작성하면 오히려 라우팅이 삭제될 수 있다.

주소 접두사 변경 시, 해당 주소를 고정하고 있는 라우팅은 먼저 캡처한 뒤, 주소를 다시 설치하면 재설치한다:

- 삭제 실패: 스냅샷을 소스 없음 형태로 변경한다.
- 삭제 성공했지만 소스 포함 재추가 실패: 최선을 다해 소스 없는 라우팅을 재추가하여 목적지 블랙홀을 방지한다. 이번 폴백도 실패할 경우에만 스냅샷에서 해당 항목을 제거한다.

라우팅 스냅샷은 목적 접두사당 단 하나만 유지한다. 라우팅 소켓이 목적지에 마스크를 더해 매칭하기 때문이다. 추가 시 `EEXIST`를 만나면 해당 접두사를 가진 라우팅이 이미 존재한다는 뜻이며, 반드시 이 핸들에서 설치한 것은 보장되지 않으므로 스냅샷에 기록하지 않는다. 삭제 역시 스냅샷에 기록된 목적지만 하위발급하여 호스트 자체의 라우팅을 실수로 삭제하지 않도록 한다.

## 사용

`utun`은 커널이 유닛 이름을 대므로, 먼저 큐를 열어 이름을 얻은 뒤 이름, MTU, 큐가 감당할 수 있는 상한을 제어면에 전달한다:

```rust
use itun_mac::{MacTunCtl, MacTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(MacTunCtl, MacTunQueue), Box<dyn std::error::Error>> {
  let queue = MacTunQueue::open(cfg)?;
  // 제어면이 먼저 MTU를 적용하고 인터페이스를 활성화한다.
  let mut ctl = MacTunCtl::open(queue.name(), cfg.mtu, queue.mtu_bound())?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue))
}
```

패킷 수발은 다른 백엔드와 동일하다:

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

## 권한

`utun` 제어 소켓 생성, 인터페이스 플래그 및 MTU 변경, 주소와 라우팅 추가/삭제는 모두 root 권한이 필요하다.

권한 부족 시 오류는 `TunError::PermissionDenied`로 매핑된다. crate는 자체적으로 권한을 높이지 않으며, 시스템 서비스로 실행하거나 권한 상승이 필요하면 `itun`의 `hot` 기능과 [elev](https://crates.io/crates/elev)를 함께 사용할 수 있다.

## 인터페이스

### `MacTunQueue::open`

`TunCfg`에 따라 `utun` 큐 하나를 연다. 빈 이름 또는 `utun`이면 커널이 유닛을 대고, `utun<N>`이면 지정된 유닛을 요청한다. 구성이 불법이거나, 수신 패킷 기하가 풀 블록에 들어가지 않거나, 소켓 설정 실패 시 오류를 반환한다. 버퍼 튜닝 실패는 오픈에 영향이 없다.

### `MacTunQueue::name`

커널이 대는 인터페이스 이름을 반환한다.

### `MacTunQueue::mtu_bound`

현재 풀 블록과 예약분에서 수신 가능한 최대 MTU를 반환한다. 제어면은 수신 시 잘릴 MTU를 거부하는 데 이 값을 사용한다.

### `MacTunCtl::open`

제어면을 열고, MTU를 적용하고, 인터페이스를 활성화한다. `max_mtu`는 일반적으로 `queue.mtu_bound()`를 전달한다. MTU가 IPv6 최소값보다 낮으면 `InvalidMtu`를, 상한을 초과하면 `NoSpace`를 반환한다.

### `MacTunCtl`의 `TunCtl` 구현

`name`, `if_idx`, `mtu`, `set_mtu`, 주소 및 라우팅 추가/삭제와 리드를 제공한다. 주소와 라우팅 삭제는 모두 멱등이며, 라우팅은 목적지로 매칭한다.

## 의존성

- [itun_trait](https://crates.io/crates/itun_trait): 큐, 제어면 및 주소 형식.
- [itun_pkt](https://crates.io/crates/itun_pkt): 풀, IPv6 분석, 체크섬 및 세그멘테이션.
- [hio](https://atomgit.com/net3/hio): `watch` 기능이 제공하는 kqueue 준비 대기.
- [libc](https://crates.io/crates/libc): Darwin 제어 소켓, ioctl 및 라우팅 메시지.

## 성능 평가 상세

${ ./bench/detail.md }
