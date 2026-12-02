# itun_mock

특권이 없는 양방향 가상 NIC 시뮬레이터.

메모리 내에서 두 개의 가상 링크를 연결하여, 관리자 권한, 커널 드라이버, 실제 장치 없이 완전한 수신, 필터링, 트래픽 분배, 백프레시 및 제어면 플로우를 실행합니다.

단위 테스트, 예제, 벤치마크 스위트에 적합하며 Miri 환경에서도 실행할 수 있습니다.

## 핵심 기능

### 짝 단말

`MockTunPair::new`가 `TunCfg` 기준으로 양쪽 단말을 생성합니다. 각 단말에는 독립된 제어면과 `queue_cnt`개의 큐가 있습니다. 이름이 비어 있으면 두 단말은 각각 `mock0`과 `mock1`로 명명되며, 이름이 설정되어 있으면 두 단말이 동일한 이름을 공유합니다. 이는 동일한 가상 링크를 기술하기 때문입니다.

큐는 `Rc<RefCell<..>>` 기반이며, 전체 객체는 `!Send`입니다. 이를 대체하는 단일 스레드 런타임과 일치하므로, 생성한 스레드에 머물러 있어야 합니다.

### 데이터면

한 쪽으로 전송된 패킷은 먼저 해당 쪽 자체의 노이즈 및 MTU 필터링을 거친 후, IPv6 5-tuple 해시로 상대편의 특정 큐에 전달되어 실제 다중 큐 NIC의 RSS 동작을 모의합니다.

풀 블록은 상대 단말 간 직접 이관되며, 왕복 시 포인터 하나만 이동하고 페이로드 바이트를 복사하지 않습니다. 블록의 마지막 보유자가 해제하면 원래 풀로 귀환합니다.

각 큐당 최대 `QUEUE_CAP`(64)개의 패킷을 저장할 수 있습니다:

- `send_batch`는 순서대로 라우팅된 접두어 중 공간에 맞는 부분만 받아들입니다. 첫 패킷조차 넣을 수 없으면 0을 반환하고 나머지는 배치에 남깁니다.
- `recv_batch`는 큐가 비어 있으면 상대편이 작성하고 깨울 때까지 중단되며, 백프레시 및 취소 안전성을 검증하는 데 사용할 수 있습니다.

송신·수신 양쪽 모두에서 노이즈 및 MTU 초과 필터링을 수행합니다. 실제 백엔드는 수신 측면에서만 필터링하며, 스테이블은 더 엄격합니다.

수신 시 송신 측의 `PktMeta`를 그대로 재사용하며, `net_id`와 GSO 디스크립터를 포함합니다. 실제 장치에서 디스크립터를 재구성하는 것은 모의하지 않습니다. 장치 간 메타데이터에 의존하는 테스트는 스테이블에서만 성립합니다.

각 쪽의 큐 수는 정확히 `queue_cnt`와 일치하므로, 다중 큐 트래픽 분배 테스트 케이스는 Linux만 대표합니다. macOS와 Windows의 실제 백엔드는 큐 하나만 열립니다.

### 제어면

`MockTunCtl`은 메모리 내에서 MTU, 가상 IPv6 주소, 라우팅 테이블을 유지하며, 실시간으로 읽기하여 동적 제어 효과를 검증할 수 있습니다. 의미론은 실제 백엔드와 일치합니다:

- 주소 하나당 접두어 하나, 목적 접두어 하나당 라우트 하나, 삭제는 식별 기준으로 적용됩니다.
- 링크 로컬, 멀티캐스트, 루프백 및 지정되지 않은 주소는 `NotSupported`를 반환합니다.
- 주소 삭제 시 고정 라우트의 우선 소스가 제거됩니다.
- `add_route`는 metric이 다를 때만 행을 교체하며, Linux·Windows와 일치합니다. macOS는 기존 행을 유지하고, metric 변경에는 `sync_route_li`에서 삭제 한 번과 추가 한 번이 필요합니다.
- `del_route`는 목적 접두어 기준으로 삭제하며, macOS·Windows와 일치합니다. Linux는 목적지 + metric 기준으로 삭제하며 스냅샷 행만 삭제합니다.
- 접두어 변경 시 우선 소스를 지우지 않으며, macOS·Windows와 일치합니다. Linux는 지웁니다.
- `norm_route`는 Linux 기준으로 metric `0`을 `1024`로 축소합니다.

스테이블은 Linux의 metric 축소 규칙을 채택하여 동일한 선언이 세 가지 백엔드에서 일관되게 비교되게 합니다. `del_addr`는 고정 라우트의 우선 소스를 제거하며, Linux·macOS와 일치합니다. 엄격한 Linux 라우트 삭제 의미론이 필요하면 mux 테스트의 장치 스테이블을 사용하세요.

열 때 `vnet_hdr`의 10바이트 헤더 예약과 큐 수 상한 256을 검증하며, Linux와 일치합니다. `set_mtu`는 IPv6 최소값 미만 또는 열 때 MTU를 초과하는 값을 거부합니다: 수신 윈도우는 열 때 이미 결정되며, 실제 장치와 마찬가지로 다시 열어야만 넓힐 수 있습니다.

## 사용

아래 흐름은 `examples/pair_echo.rs`와 일치합니다: 한 쪽에 주소를 추가하고, 다른 쪽에서 IPv6/UDP 패킷 하나를 전송한 후, 상대편에서 수신하고 제어면을 읽어 봅니다.

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use hio::Runtime;
use itun_mock::MockTunPair;
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, TunBatch, TunCfg, TunCtl, TunError, TunPkt, TunQueue};

//// IPv6/UDP 패킷을 구성합니다. 시뮬레이션 장치는 IPv6 헤더만으로 필터링 및 트래픽 분배를 수행합니다.
fn udp_packet(src: Ipv6Addr, dst: Ipv6Addr, payload: &[u8]) -> Vec<u8> {
  let l4_len = 8 + payload.len();
  let mut wire = vec![0_u8; IPV6_HDR_LEN + l4_len];
  wire[0] = 0x60;
  wire[4..6].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[6] = PROTO_UDP;
  wire[7] = 64;
  wire[8..24].copy_from_slice(&src.octets());
  wire[24..40].copy_from_slice(&dst.octets());
  wire[40..42].copy_from_slice(&5000_u16.to_be_bytes());
  wire[42..44].copy_from_slice(&5001_u16.to_be_bytes());
  wire[44..46].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[48..].copy_from_slice(payload);
  wire
}

fn main() -> Result<(), Box<dyn Error>> {
  let cfg = TunCfg::new().with_queue_cnt(1).with_mtu(1500);
  let MockTunPair {
    mut side_a,
    mut side_b,
  } = MockTunPair::new(&cfg)?;
  let local: Ipv6Cidr = "2001:db8:1::1/64".parse()?;
  side_a.ctl.add_addr(local)?;

  let mut server = side_a.queue_li.remove(0);
  let mut client = side_b.queue_li.remove(0);
  let peer: Ipv6Addr = "2001:db8:1::2".parse()?;
  let rt = Runtime::new()?;

  rt.block_on(async {
    let raw = udp_packet(peer, local.addr(), b"ping");
    let mut tx = PktBatch::new(PktPool::new());
    let mut pkt = tx.alloc_one(DEF_HEADROOM, DEF_TAILROOM, raw.len())?;
    if !pkt.put_payload(&raw) {
      return Err(TunError::NoSpace.into());
    }
    tx.push(pkt);
    let sent = client.send_batch(&mut tx).await?;

    // 상대편은 IPv6 5-tuple 해시로 전달하며, 단일 큐라면 반드시 이 큐에 떨어집니다.
    let mut rx = PktBatch::new(PktPool::new());
    let got = server.recv_batch(&mut rx).await?;
    println!(
      "전송 {sent} 패킷，수신 {got} 패킷，첫 페이로드 {} 바이트",
      rx.slice().first().map_or(0, |pkt| pkt.payload().len())
    );
    Ok::<(), itun_mock::Error>(())
  })?;

  println!("MTU={}，주소={:?}", side_a.ctl.mtu(), side_a.ctl.addr_li());
  Ok(())
}
```

## 인터페이스

### `MockTunPair::new`

구성에 따라 양쪽 단말을 생성합니다. 구성이 유효하지 않거나, 수신 기하가 풀 블록에 맞지 않거나, `vnet_hdr` 헤더 예약이 10바이트 미만이거나, 큐 수가 0이거나 256을 초과하면 오류를 반환하며, 절반 생성된 객체를 남기지 않습니다.

### `MockSide`

한 쪽 단말의 공개 필드 두 개: `ctl`은 제어면, `queue_li`는 `queue_idx` 순서로 배열된 큐입니다.

### `MockTunQueue::rx_len`

해당 큐의 현재 대기 패킷 수를 반환합니다. 테스트에서는 `recv_batch`가 중단되기 전에 먼저 큐가 비어 있지 않은지 확인할 수 있습니다.

### `QUEUE_CAP`

단일 수신 큐의 용량으로, 64로 고정됩니다.

### `MockTunCtl`

`TunCtl`을 구현하며, `name`, `if_idx`, `mtu`, `set_mtu`, 주소 및 라우트의 추가·삭제와 읽기, 그리고 `norm_route`를 제공합니다. 추가와 삭제 모두 멱등이며, `sync_addr_li`와 `sync_route_li`는 특수 사례 없이 수렴합니다.

## 의존성

- [itun_trait](https://crates.io/crates/itun_trait)：장치, 큐, 제어면 및 가상 네트워크 계약.
- [itun_pkt](https://crates.io/crates/itun_pkt)：풀 블록, IPv6 파싱 및 노이즈 필터링.
- [hio](https://atomgit.com/net3/hio)：`sync` 기능이 제공하는 단일 스레드 웨이크업 원시.
