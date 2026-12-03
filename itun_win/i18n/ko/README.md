# itun_win

Windows Wintun 공유 메모리 링과 IP Helper 제어 백엔드.

`wintun.dll`을 동적으로 로드하고, 읽기 이벤트를 `hio`의 IOCP 대기 패킷 메커니즘에 연결하며, 공유 링과 풀 패킷 사이에서 필요한 복사를 한 번 수행한다.

제어 평면은 인터페이스 LUID로 IP Helper를 호출하여 MTU를 구성하고, 중복 주소 검출을 비활성화하며, IPv6 주소와 라우트를 관리한다.

## 성능 평가

${ ./bench.md }

## 핵심 기능

### 동적 Wintun 바인딩

`Wintun`은 최초 사용 시 라이브러리를 로드하고 모든 진입점을 확인하며, 핫 경로에서는 함수 포인터만 호출한다.

기본 로드 순서:

1. 환경 변수 `ITUN_WINTUN_DLL`이 지정한 경로.
2. 실행 파일과 같은 디렉터리에 있는 `wintun.dll`.
3. 시스템 기본 검색 순서.

처음 두 단계를 먼저 수행하는 것은 악의적인 `PATH` 항목이 맨 파일 이름을 통해 DLL을 하이재킹하는 것을 피하기 위해서다. 기본 검색을 완전히 피해야 할 때는 배포 시 환경 변수를 설정하거나 DLL을 실행 파일 옆에 두어야 한다.

같은 이름의 어댑터가 이미 있으면 그대로 열고, 없으면 생성한다. 어댑터 GUID는 이름에서 파생되므로 재시작 후에도 정체성이 안정적으로 유지된다.

Wintun은 어댑터마다 공유 링이 한 쌍뿐이므로 `queue_cnt` 설정과 무관하게 큐를 하나만 연다. 멀티 코어는 상위 계층이 플로 해시로 분산한다. 어댑터 하나에는 세션 하나만 허용되며, 같은 이름의 어댑터를 다른 프로세스가 열고 있으면 `AlreadyExists`를 반환한다.

### 수신

`WinTunQueue`는 수신 링에서 패킷을 가져와 IPv6를 파싱하고 필터링한 뒤 풀 패킷으로 복사한 다음, 곧바로 링 슬롯을 해제한다.

링이 비면 세션의 read-wait 이벤트를 `hio`의 IOCP 대기 패킷 브리징에 넘기므로 폴링 스레드를 점유하지 않는다. 동기 이벤트는 끊김이나 오류를 보고하지 않으므로 대기에는 1초 상한을 둔다. 다음 수신 시 사라진 어댑터는 `ERROR_HANDLE_EOF`로 바뀌며 영구적으로 중단되지 않는다.

한 번의 수신에서 최대 64라운드만 처리하여 필터 폭풍이 코어 전체를 점유하지 않게 한다. 이번 라운드에서 아직 패킷을 얻지 못했을 때만 대기하고, 패킷을 얻었으면 즉시 호출자에게 반환한다.

### 송신

Wintun에는 세그멘테이션 또는 체크섬 오프로드가 없으므로, 송신 전에 먼저 `wire_ready`로 GSO 슈퍼 패킷을 일반 세그먼트로 나누고 체크섬을 보완한다.

이어서 각 패킷에 대해 송신 링 슬롯을 예약하고 페이로드를 복사한 뒤 커밋한다:

- 링이 가득 차면 먼저 실행 권한을 몇 번 양보하여 어댑터 스레드가 배출할 시간을 준다.
- 그래도 가득 차면 남은 패킷을 다음 라운드까지 보관하고, 이미 보낸 수량을 반환한다.
- 빈 페이로드 패킷은 바로 소비된 것으로 간주한다.

실패 시 이미 커밋된 선행 패킷은 배치 밖에 남으며, 호출자는 이 항목들을 폐기하여 재시도로 인한 중복을 피한다.

### 제어 평면

`WinTunCtl`은 인터페이스 LUID로 주소를 지정하므로, 어댑터 이름이 바뀌어도 명령이 다른 인터페이스로 리디렉션되지 않는다.

열 때 인터페이스 행을 다음으로 설정한다:

- `DadTransmits = 0`이므로 새 주소는 중복 주소 검출을 기다릴 필요가 없다.
- 라우터 광고와 관리형/상태 저장 구성을 비활성화하여, 시스템이 터널이 나중에 삭제할 주소를 주입하는 것을 피한다.
- `NlMtu`는 구성 값을 사용한다.

주소와 라우트 스냅샷은 열 때 커널에서 시드되므로, 장치를 다시 열어도 멱등성이 유지된다:

- 주소를 추가할 때 이미 존재하지만 프리픽스가 다르면 기존 행을 읽어 새 프리픽스로 갱신한다.
- 존재하지 않는 주소 삭제는 성공으로 간주한다.
- 라우트는 인터페이스, 목적지 프리픽스, 다음 홉으로 주소를 지정한다. `MIB_IPPROTO_NETMGMT`의 on-link 행만 설치하고 삭제한다.
- 라우트 삭제 시에는 스냅샷에 기록된 목적지 프리픽스만 내려보내, `open` 이후 다른 프로세스가 만든 행을 잘못 삭제하지 않도록 한다.
- 시스템이 인터페이스 주소에 대해 자동으로 만든 행은 재작성되거나 삭제되지 않는다.
- Windows 전달 행에는 기본 소스 필드가 없으므로 `pref_src`는 캐시 차이에만 관여한다. metric은 충돌 행에 요청 값을 다시 기록한다.

## 사용

기본 검색 순서로 열기:

```rust
use itun_win::{WinTunCtl, WinTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(WinTunCtl, Vec<WinTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = itun_win::open(cfg)?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue_li))
}
```

DLL 경로 지정:

```rust
use std::path::Path;

use itun_trait::TunCfg;

fn open_with_dll(cfg: &TunCfg, dll: &Path) -> Result<(), Box<dyn std::error::Error>> {
  // 경로가 없거나 라이브러리를 로드할 수 없으면 LibLoad를 반환한다.
  let (_ctl, _queue_li) = itun_win::open_with_dll(cfg, dll)?;
  Ok(())
}
```

패킷 송수신은 다른 백엔드와 동일하다:

```rust
use itun_pkt::{PktBatch, PktPool};
use itun_trait::TunQueue;
use itun_win::WinTunQueue;

async fn serve(queue: &mut WinTunQueue) -> itun_trait::Result<()> {
  let mut batch = PktBatch::new(PktPool::new());
  queue.recv_batch(&mut batch).await?;
  queue.send_batch(&mut batch).await?;
  Ok(())
}
```

## 권한 및 배포

Wintun 어댑터를 생성하거나 열고, 인터페이스와 IP Helper 주소/라우트를 구성하려면 관리자 권한이 필요하다.

`wintun.dll`은 반드시 프로그램과 함께 배포해야 한다. 로드에 실패하면 `Error::LibLoad`를, 진입점이 없으면 `Error::Symbol`을 반환한다. 권한이 부족하면 Win32 상태가 `TunError::PermissionDenied`로 매핑된다.

크레이트는 스스로 권한을 승격하지 않으며 드라이버 패키지도 제거하지 않는다. Wintun 드라이버는 머신 수준 공유 리소스로 배포 담당자가 관리한다.

## 인터페이스

### `itun_win::open`

기본 검색 순서로 Wintun을 로드하고, 어댑터를 열거나 생성하며, 세션을 시작하고 `(WinTunCtl, Vec<WinTunQueue>)`를 반환한다. 구성이 유효하지 않거나, 지오메트리가 풀 블록에 맞지 않거나, 라이브러리 로드 또는 Win32 호출이 실패하면 오류를 반환한다.

### `itun_win::open_with_dll`

`open`과 같지만 명시적 경로에서 DLL을 로드한다. 경로를 사용할 수 없으면 `LibLoad`를 반환한다.

### `DLL_ENV`

DLL 경로를 재정의하는 환경 변수 이름이며, 값은 `ITUN_WINTUN_DLL`이다.

### `WinTunQueue`

`TunQueue<Batch = PktBatch>`를 구현하며, `queue_idx`는 항상 0이다. 수신 패킷은 풀 패킷으로 복사하고, 송신 패킷은 분할 후 공유 링에 기록한다.

### `WinTunCtl`

`TunCtl`을 구현하며 `name`, `if_idx`, `mtu`, `set_mtu`, 주소 및 라우트 추가/삭제와 읽기를 제공한다. MTU는 열기 시의 값보다 높을 수 없다. 이미 존재하지 않는 주소나 라우트 삭제는 성공으로 간주한다.

## 의존성

- [itun_trait](https://crates.io/crates/itun_trait): 큐, 제어 평면, 주소 타입.
- [itun_pkt](https://crates.io/crates/itun_pkt): 풀, IPv6 파싱, `wire_ready` 세그멘테이션.
- [hio](https://atomgit.com/net3/hio): `watch` 기능이 제공하는 IOCP 대기 패킷 브리징.
- [windows-sys](https://crates.io/crates/windows-sys): Wintun 로드와 IP Helper 호출.

## 성능 평가 세부 사항

${ ./bench/detail.md }
