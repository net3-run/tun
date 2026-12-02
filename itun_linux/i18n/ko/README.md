# itun_linux

Linux 네이티브 멀티 큐 및 오프로드 가속 TUN 백엔드.

`IFF_MULTI_QUEUE` 를 통해 각 코어에 독립적인 큐 디스크립터를 바인딩하고, `IFF_VNET_HDR` 를 통해 패킷 헤더의 예약 영역에서 virtio 오프로드 헤더를 제자리에서 읽고 쓰며, 네이티브 `AF_NETLINK` 를 통해 IPv6 주소와 라우트를 관리한다.

Linux 에서 코어별 전용 큐, GSO/GRO 오프로드 및 낮은 시스템 콜 오버헤드가 필요한 오버레이 네트워크나 포워딩 프로그램을 구축하는 데 적합하다.

## 성능 평가

${ ./bench.md }

## 핵심 기능

### 디바이스와 큐

`LinuxTun::open` 은 TUN 인터페이스 하나를 생성하고, 제어 핸들과 설정된 개수만큼 열린 큐를 반환한다. 첫 번째 큐가 인터페이스 생성을 담당하며 이름은 커널이 할당하고, 나머지 큐는 동일한 인터페이스에附加（附加）된다; 큐 수의 상한은 256 이다.

`vnet_hdr` 를 활성화하면 각 큐가 패킷 헤더 예약 영역에서 10 바이트 `virtio_net_hdr` 를 읽고 쓰며, 헤더 예약은 반드시 최소 10 바이트여야 한다.

디바이스를 열 때 오프로드 기능을 협상한다:

- `TUN_F_CSUM`, `TUN_F_TSO6`, `TUN_F_USO6` 를 요청한다.
- 구형 커널이 `TUN_F_USO6` 를 거부하면 TCP 오프로드만으로 폴백하되 디바이스는 여전히 정상적으로 열 수 있다; `LinuxTunCtl::udp_gso` 는 UDP 세그먼트 오프로드 사용 가능 여부를 보고한다.
- `vnet_hdr` 를 끄면 디바이스 수준 오프로드 마스크를 0 으로 초기화하여, 영속 인터페이스가 이전 프로세스의 설정을 이어받지 않도록 한다.

열 때 `RTM_NEWLINK` + `IFLA_GSO_MAX_SIZE` 로 디바이스 집계 상한을 "풀 블록 − 헤더 예약 − 테일 예약"까지 낮춰, 64 KiB 에 근접한 집계가 읽힌 뒤 갈 곳이 없는 상황을 방지한다. 구형 커널이 이 속성을 받아들이지 않으면 건너뛰며, 상한에 극히 근접한 집계 하나만 손실될 뿐 열기에는 영향을 주지 않는다.

### 수신

큐 디스크립터는 `O_NONBLOCK` 으로 연다. 수신할 때마다 논블로킹 읽기를 한 번 시도한다; 비어 있는 큐는 디스크립터를 `hio` 의 `wait_raw_fd` 에 넘기고 준비된 뒤에 다시 읽으며, 바쁜 대기(busy polling)를 하지 않는다.

`vnet_hdr` 를 활성화하면 두 구간 `readv` 를 사용한다: 첫 번째 구간은 패킷 헤더 예약 영역으로 바로 읽어들이고, 두 번째 구간은 재사용 가능한 64 KiB 오버플로 버퍼로 이어진다. 첫 번째 iovec 을 초과하는 GSO 슈퍼 패킷은 이를 담을 수 있는 풀 블록으로 한 번만 복사한 뒤 정상적으로 제출한다.

패킷을 수신한 후:

- virtio 헤더를 디코딩하고 10 바이트 프레임을 벗겨낸다; 파싱할 수 없는 프레임은 즉시 버린다.
- GSO 디스크립터가 있는 패킷은 큐 지오메트리에 따라 일반 세그먼트로 분할하며, 분할에 실패하면 이미追加（追加）된 세그먼트를 롤백한다.
- `needs_csum` 패킷은 제자리에서 체크섬을 보완하고 플래그를 지운다.
- 목적지 주소에 따라 링크 로컬/멀티캐스트 필터링을 수행한 뒤 플로우 해시를 계산한다.

방금 패킷을 수신한 큐는 즉시 재시도를 몇 번 더 수행한 뒤 대기 상태로 전환하여, 매 배치마다 한 번씩 발생하는 스케줄링 왕복을 줄인다; 유휴 큐는 첫 번째 빈 읽기 후에 바로 대기 상태로 들어간다.

`hio` 런타임이 없으면 큐는 `NotSupported` 를 반환하며, panic 은 발생하지 않는다.

### 송신

`vnet_hdr` 를 비활성화하면 먼저 `wire_ready` 로 GSO 및 체크섬 보완이 필요한 패킷을 바로 회선에 올릴 수 있는 일반 패킷으로 다시 쓴다.

`vnet_hdr` 를 활성화하면:

- 커널이 거부할 잘못된 디스크립터를 먼저 제거하여, 패킷 하나 때문에 쓰기 전체가 실패하는 일을 피한다.
- 배치에 패킷이 최소 두 개 이상이면 동일 플로우 병합을 수행하여, 작은 세그먼트를 슈퍼 패킷으로 합치고 커널이 한 번에 분할한다.
- UDP 병합은 `TUN_F_USO6` 협상이 성공한 뒤에만 활성화한다.
- 각 패킷은 상주하는 10 바이트 scratch 헤더로 `writev` 를 수행하며, 원본 패킷을 수정하지 않는다.

송신 중 `EAGAIN` 을 만나면 쓰기 준비될 때까지 대기한다. 숏 라이트는 일부 바이트가 이미 회선에 올라갔음을 의미하므로, 해당 패킷은 에러와 함께 버려지며 재시도하지 않는다.

### 제어 평면

`LinuxTunCtl` 은 네이티브 `AF_NETLINK` 를 통해 IPv6 주소와 정적 라우트를 추가/삭제하며, `ip` 나 `ifconfig` 를 호출하지 않는다.

- 주소를 주입할 때 `IFA_F_NODAD` 를 활성화하여 중복 주소 탐지 지연을 건너뛴다.
- 주소와 라우트 스냅샷은 열기, 인터페이스 시작/정지, 프리픽스 충돌 시 갱신된다; 일반적인 추가는 커널 확인에 따라 기록하고, 주소 삭제 후에는 라우트 스냅샷을 다시 읽는데, 이는 커널이 고정된(pinned) 라우트의 선호 소스를 함께 해제하기 때문이다.
- 하나의 주소에는 하나의 프리픽스만 유지한다; 동일 주소의 다른 프리픽스는 먼저 삭제한 뒤 추가하며, 삭제하면 고정된 라우트의 선호 소스가 지워진다.
- metric `0` 은 커널 기본 우선순위 `1024` 로 정규화된다.
- 스냅샷에 기록된 라우트만 삭제한다; 시스템이나 다른 프로세스가 만든 동일 목적지 라우트는 실수로 삭제되지 않는다.
- 오프로드를 끄면 디바이스 마스크를 0 으로 초기화한다.

## 사용법

```rust
use itun_linux::{LinuxTun, LinuxTunQueue};
use itun_pkt::{PktBatch, PktPool};
use itun_trait::{TunCfg, TunCtl, TunQueue};

fn open(cfg: &TunCfg) -> Result<(itun_linux::LinuxTunCtl, Vec<LinuxTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = LinuxTun::open(cfg)?;
  // 주소와 라우트는 인터페이스가 up 상태가 된 뒤에야 적용된다.
  ctl.set_up(true)?;
  if !ctl.udp_gso() {
    // 커널이 UDP 세그먼트 오프로드를 협상하지 않았으므로 송신 측은 UDP 데이터그램을 병합하지 않는다.
  }
  Ok((ctl, queue_li))
}

async fn serve(queue: &mut LinuxTunQueue, batch: &mut PktBatch) -> itun_trait::Result<()> {
  // 각 큐는 자신의 코어에 바인딩해야 한다; 여기서는 단일 큐의 수신 호출만 보여준다.
  queue.recv_batch(batch).await?;
  Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
  let cfg = TunCfg::new().with_queue_cnt(4).with_vnet_hdr(true);
  let (_ctl, mut queue_li) = open(&cfg)?;
  let mut batch = PktBatch::new(PktPool::new());
  let _queue = queue_li.first_mut();
  let _ = &mut batch;
  Ok(())
}
```

제어 평면의 주소 및 라우트 추가/삭제:

```rust
use itun_trait::{Ipv6Cidr, Ipv6Route, TunCtl};

fn configure(ctl: &mut impl TunCtl) -> itun_trait::Result<()> {
  let cidr: Ipv6Cidr = "fd00::1/64".parse()?;
  ctl.add_addr(cidr)?;
  // 선호 소스는 반드시 이 인터페이스에 선언된 주소여야 한다.
  ctl.add_route(Ipv6Route::new("fd00:1::/64".parse()?, Some(cidr.addr()), 100))?;
  Ok(())
}
```

## 권한

`/dev/net/tun` 열기, `TUNSETIFF`, 인터페이스 MTU 와 플래그 변경, netlink 를 통한 주소와 라우트 추가/삭제에는 `CAP_NET_ADMIN` 이 필요하며, 보통 root 로 실행한다.

권한이 부족하면 운영체제 에러가 `TunError::PermissionDenied` 로 매핑된다. 이 크레이트는 스스로 권한을 승격하지 않는다; 권한 승격이나 서비스화가 필요하면 `itun` 의 `hot` 피처와 함께 [elev](https://crates.io/crates/elev) 를 사용할 수 있다.

## 인터페이스

### `LinuxTun::open`

디바이스를 생성하고 `(LinuxTunCtl, Vec<LinuxTunQueue>)` 를 반환한다. 설정이 유효하지 않거나, 큐 수가 256 을 초과하거나, 헤더 예약 영역이 virtio 헤더를 담지 못하거나, 지오메트리가 풀 블록을 초과하거나, 운영체제 호출이 실패하면 에러를 반환한다.

### `LinuxTunQueue`

`TunQueue<Batch = PktBatch>` 를 구현하며, `queue_idx`, `recv_batch`, `send_batch` 를 제공한다. 큐는 각각 독립된 코어에 바인딩하는 것이 좋다.

### `LinuxTunCtl::set_up`

`SIOCGIFFLAGS` / `SIOCSIFFLAGS` 로 `IFF_UP` 만 토글하고 다른 플래그는 유지하며, 주소와 라우트 스냅샷을 갱신한다.

### `LinuxTunCtl::udp_gso`

디바이스가 `TUN_F_USO6` 를 지원하는지 보고한다. 참일 때만 송신 측이 UDP 세그먼트를 병합한다.

### `LinuxTunCtl` 의 `TunCtl` 구현

`name`, `if_idx`, `mtu`, `set_mtu`, `add_addr`, `del_addr`, `addr_li`, `add_route`, `del_route`, `route_li`, `norm_route` 를 제공한다. MTU 는 열 때의 값보다 높을 수 없다; 주소와 라우트 삭제는 디바이스 아이덴티티로 매칭하며, 이미 존재하지 않으면 성공으로 간주한다.

## 의존성

- [itun_trait](https://crates.io/crates/itun_trait): 큐, 제어 평면 및 주소 타입.
- [itun_pkt](https://crates.io/crates/itun_pkt): 풀, IPv6 파싱, 체크섬 및 GRO/GSO.
- [hio](https://atomgit.com/net3/hio): `watch` 피처가 제공하는 파일 디스크립터 준비 대기.
- [libc](https://crates.io/crates/libc): TUN ioctl 과 netlink 시스템 콜.

## 성능 평가 세부사항

${ ./bench/detail.md }
