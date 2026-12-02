# itun_mux

여러 독립 가상 네트워크가 동일한 TUN 장치를 재사용하도록 합니다.

제어 평면은 먼저 각 네트워크의 주소 및 라우팅 프리픽스가 상호 중복되지 않음을 확인한 후, 각 변경사항을 최소 증분으로 압축합니다. 데이터 평면은 목적 주소에 대한 가장 긴 프리픽스 매칭으로 트래픽을 분류하고, 유계 플로우 캐시를 사용하여 검증된 플로우를 해당 네트워크에 고정합니다.

동일한 호스트에서 여러 오버레이 네트워크를 실행하면서 모든 트래픽이 단일 가상 네트워크 카드와 단일 코어 바인드된 송수신 루프를 공유하기를 원하는 시나리오에 적합합니다.

## 성능 벤치마크

${ ./bench.md }

## 핵심 기능

### 상호 배제 선언

`MuxClaim`은 네트워크가 차지할 로컬 주소, 라우트 및 MTU를 설명합니다. 양쪽 목록 모두 집합으로 처리합니다: 정렬 및 중복 제거 후 비교하며, 호출자가 제공한 순서는 증분에 영향을 주지 않습니다.

동일한 선언 내에서는 같은 주소에 대해 가장 넓은 프리픽스만, 같은 목적 프리픽스에 대해 가장 낮은 metric만 유지합니다. 이는 커널이 최종적으로 유지하는 항목과 일치합니다.

`ClaimTable::upsert`는 먼저 모든 검증을 수행한 후 한꺼번에 제출합니다:

- 주소는 선언 가능해야 합니다. 링크 로컬, 멀티캐스트, 루프백 및 미지정 주소는 `NotSupported`를 반환합니다.
- 라우트의 우선 소스는 해당 네트워크의 주소에 속해야 하며, 그렇지 않으면 `Conflict`를 반환합니다. 커널은 주소가 사라지면 라우트의 우선 소스를 해제하므로, 다른 네트워크가 해당 주소를 제거하면 이 선언은 장치보다 영구히 앞서게 되며, 후속 증분으로 수정할 수 없습니다.
- 새 선언은 나머지 네트워크의 주소 및 라우팅 프리픽스와 중복될 수 없으며, 그렇지 않으면 `Conflict`를 반환합니다. 거부된 선언은 반쯤 적용되지 않습니다.

주소의 프리픽스가 변경되면 해당 주소를 고정하는 라우트와 함께 다시 작성되어, 주소가 재설치된 후 우선 소스가 복원됩니다. 주소가 영구 제거되면, 해당 네트워크의 라우트는 우선 소스를 비웁니다.

### 최소 증분 및 실패 복구

`MuxDelta`는 실제로 변경된 항목만 담습니다: 주소 추가/삭제, 라우트 추가/삭제, 새 최소 MTU, 또는 "마지막으로 MTU를 선언한 네트워크가 떠났다"는 마커.

`ClaimTable::sync_ctl`은 증분을 동기 장치 핸들에 재생하고, 세 번째 인자는 장치를 열 때의 MTU입니다: 마지막으로 MTU를 선언한 네트워크가 떠날 때 이를 사용하여 복원합니다.

- 재생 전 증분이 현재 테이블(공유 MTU 포함)에 여전히 해당하는지 확인합니다. 그 사이에 새 선언으로 증분이 생성된 경우, 구 증분은 `Superseded`를 반환하며 장치를 구 상태로 되돌리지 않습니다.
- 주소와 라우트가 먼저 적용되고, MTU는 마지막에 적용됩니다. 장치가 특정 MTU를 거부해도 같은 증분의 주소와 라우트가 연쇄적으로 중단되지 않습니다.
- 삭제가 추가보다 먼저 수행되어 주소가 일시적으로 두 번 나타나지 않습니다. 장치가 이미 매칭한 항목은 건너뛰므로, 동일한 증분을 다시 재생해도 멱등합니다.
- 주소 삭제로 고정된 라우트의 우선 소스가 비워지므로, 라우트 스냅샷은 주소 단계 이후에 읽어 이후 추가 시 해당 라인을 다시 쓸 수 있습니다.

어떤 단계에서든 실패가 발생하면 테이블을 수정 대기 상태로 표시합니다. 다음 선언 변경 시 현재 모든 항목을 재보고하고, 실패한 증분에서 완료되지 않은 삭제를 보충합니다. 그렇지 않으면 이미 제거된 네트워크의 주소나 라우트가 장치에 영구적으로 남아 있게 됩니다.

`ClaimTable::submit`은 비동기 `CtlSink`를 통해 제출하며, 동일한 신선도 검증 및 실패 계정을 재사용합니다. `MuxDelta::submit`은 테이블을 사용할 수 없는 경우의 원시 제출 진입점입니다: 장치 스냅샷을 비교하거나 증분이 여전히 유효한지 검증할 수 없으며, `ClaimTable`을 사용할 수 없는 환경에서만 적합합니다.

### 무락 분류

`MuxRouter`는 프리픽스 길이에 따라 해시 버킷을 구성하고, 가장 긴 프리픽스에서 가장 짧은 순서로 조회합니다. 동일한 플로우의 소스 주소가 목적 프리픽스에 포함되지 않으면, 매칭된 네트워크에 속해야 합니다.

송수신 경로 모두 락을 사용하지 않고, 원자 변수에 접근하지 않으며, 패킷 단위 힙 할당을 하지 않고, 중간 임시 배치도 거치지 않습니다:

- `dispatch_rx`는 목적 주소로 네트워크를 선택하고, 소스 주소 소속을 검증한 후 `PktMeta::net_id`에 기록하고, 원래 순서대로 콜백에 전달합니다.
- `collect_tx`는 목적 주소가 전송 네트워크에 속하는지만 검증합니다. 가상 네트워크는 장치 핸들을 보유한 동일 프로세스 코드이므로, 소스 주소 위조는 이 계층에서 막을 수 있는 경계가 아닙니다. 목적 주소만 검사하면 네트워크가 링크 로컬 소스 주소를 합법적으로 사용할 수도 있습니다.

`FlowCache`는 `itun_pkt::FlowKey`의 주소 쌍을 키로 사용하며, `addr_hash`로 세트를 선택하고, 4-way set associative를 적용하며, 고정 상한 `FLOW_CACHE_LIMIT`(4096개)를 가집니다. 항목은 `FLOW_TTL_SEC`(180초)간 미사용 시 만료됩니다. 타입은 `itun_pkt`에서 정의하며, `itun_mux`는 더 이상 동명 타입을 내보내지 않습니다. 전체 테이블 클리르는 세대 번호를 통해 상수 시간에 완료되며, 힙을 건드리지 않습니다.

프리픽스 목록이 변경되지 않은 핫 업데이트(예: MTU만 조정)는 플로우 캐시를 보존합니다. 프리픽스 변경이 있으면 캐시를 클리르하며, 캐시 내 네트워크가 해당 목적 주소를 더 이상 소유하지 않을 수 있기 때문입니다.

### 파사드

`Mux`는 `ClaimTable`과 `MuxRouter`를 동시에 보유합니다. 선언 변경 시 제어 테이블, 라우팅 프리픽스, 증분을 동시에 업데이트하여, 테이블만 갱신하고 라우트를 놓쳐 트래픽이 이미 제거된 네트워크로 계속 흐르는 것을 방지합니다.

두 객체는 독립적으로 사용할 수도 있습니다: 제어 평면과 데이터 평면을 서로 다른 코어에서 구동해야 하면, `ClaimTable`과 `MuxRouter`를 직접 조합하면 됩니다.

## 사용

다음 흐름은 `examples/claim_router.rs`와 일치합니다: 두 개의 중복되지 않는 프리픽스를 선언하고, 충돌 선언이 거부되는지 검증한 후, 패킷을 목적 프리픽스에 따라 해당 네트워크로 전달합니다.

```rust
use core::error::Error;
use std::net::Ipv6Addr;

use itun_mux::{ClaimTable, MuxClaim, MuxRouter};
use itun_pkt::{DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, PROTO_UDP, PktBatch, PktPool};
use itun_trait::{Ipv6Cidr, Ipv6Route, NetId, TunBatch, TunError, TunPkt};

/// IPv6/UDP 패킷을 구성합니다. 분류는 주소만 읽으며, 전송 계층 체크섬을 검증하지 않습니다.
fn udp_packet(src: Ipv6Addr, dst: Ipv6Addr, payload: &[u8]) -> Vec<u8> {
  let l4_len = 8 + payload.len();
  let mut wire = vec![0_u8; IPV6_HDR_LEN + l4_len];
  wire[0] = 0x60;
  wire[4..6].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[6] = PROTO_UDP;
  wire[7] = 64;
  wire[8..24].copy_from_slice(&src.octets());
  wire[24..40].copy_from_slice(&dst.octets());
  wire[40..42].copy_from_slice(&4000_u16.to_be_bytes());
  wire[42..44].copy_from_slice(&9_u16.to_be_bytes());
  wire[44..46].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[48..].copy_from_slice(payload);
  wire
}

fn main() -> Result<(), Box<dyn Error>> {
  let net_a = NetId(1);
  let net_b = NetId(2);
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

  let mut table = ClaimTable::new();
  let delta_a = table.upsert(net_a, claim_a.clone())?;
  let delta_b = table.upsert(net_b, claim_b.clone())?;
  println!(
    "net_a 주소 +{} 라우트 +{}；net_b 주소 +{} 라우트 +{}；유효 MTU={:?}"
    delta_a.add_addr_li.len(),
    delta_a.add_route_li.len(),
    delta_b.add_addr_li.len(),
    delta_b.add_route_li.len(),
    table.effective_mtu()
  );

  // 하나의 주소나 라우트는 하나의 네트워크에만 속할 수 있으며, 중복 선언은 적용 전에 거부됩니다.
  let conflict = table.upsert(
    NetId(3),
    MuxClaim {
      addr_li: vec![cidr_a],
      ..MuxClaim::default()
    },
  );
  assert!(conflict.is_err());

  let mut router = MuxRouter::new();
  router.upsert(net_a, &claim_a);
  router.upsert(net_b, &claim_b);

  let mut rx = PktBatch::new(PktPool::new());
  for raw in [
    udp_packet("2001:db8:a::2".parse()?, "2001:db8:a::9".parse()?, b"net-a"),
    udp_packet("2001:db8:b::2".parse()?, "2001:db8:b::9".parse()?, b"net-b"),
  ] {
    let mut pkt = rx.alloc_one(DEF_HEADROOM, DEF_TAILROOM, raw.len())?;
    if !pkt.put_payload(&raw) {
      return Err(TunError::NoSpace.into());
    }
    rx.push(pkt);
  }

  router.dispatch_rx(&mut rx, &mut |net, pkt| {
    println!("라우트 대상 {net:?}, 페이로드 {} 바이트", pkt.payload().len());
  });
  Ok(())
}
```

증분을 장치에 적용할 때 동기 핸들을 사용합니다:

```rust
use itun_mux::{ClaimTable, MuxClaim};
use itun_trait::{TunCfg, TunCtl};

fn apply(ctl: &mut impl TunCtl, table: &mut ClaimTable, cfg: &TunCfg) -> itun_trait::Result<()> {
  let delta = table.upsert(itun_trait::NetId(1), MuxClaim::default())?;
  // 세 번째 인자는 장치를 열 때의 MTU이며, 마지막 MTU 선언이 떠날 때 이를 사용하여 복원합니다.
  table.sync_ctl(ctl, &delta, cfg.mtu)
}
```

## 인터페이스

### `ClaimTable::upsert`

네트워크의 전체 선언을 교체하고 최소 증분을 반환합니다. 검증 실패 시 테이블과 장치는 모두 변경되지 않습니다.

### `ClaimTable::add_addr` / `del_addr`

기존 선언에 주소를 추가/삭제하고 증분을 반환합니다. 주소가 이미 선언에 있거나 존재하지 않으면 빈 증분을 반환하며, 시스템 콜이 발생하지 않습니다.

### `ClaimTable::add_route` / `del_route`

기존 선언에 라우트를 추가/삭제하고 증분을 반환합니다. 라우트는 먼저 네트워크 주소로 정규화한 후 비교에 참여합니다.

### `ClaimTable::remove`

네트워크를 제거하고, 방출된 모든 주소와 라우트를 반환합니다.

### `ClaimTable::claim` / `effective_mtu`

특정 네트워크의 현재 선언과 모든 마운트된 네트워크가 선언한 최소 MTU를 읽어옵니다.

### `ClaimTable::sync_ctl`

증분을 `TunCtl`에 재생합니다. 먼저 신선도를 확인하고, 실패 시 수정 대기 상태를 기록합니다. MTU는 마지막에 적용됩니다.

### `ClaimTable::submit`

증분을 `CtlSink`를 통해 비동기 제출하며, 검증 및 실패 계정은 `sync_ctl`과 동일합니다.

### `MuxDelta::is_empty`

증분이 어떤 장치 작업도 포함하지 않는지 판단합니다.

### `MuxDelta::submit`

`ClaimTable`이 없을 때 증분을 직접 제출합니다: 삭제 → 추가 → MTU 순서. 신선도를 검증할 수 없으며, 반복 제출은 장치 작업의 멱등성에만 의존하여 수렴합니다.

### `MuxRouter::upsert`

네트워크가 소유하는 목적 프리픽스를 설치하거나 교체합니다. 프리픽스 목록은 정규화 후 비교하며, 목록이 변경된 경우에만 버킷을 재구성하고 플로우 캐시를 클리르합니다.

### `MuxRouter::remove`

네트워크를 제거하고 고정된 플로우를 클리르합니다.

### `MuxRouter::dispatch_rx`

목적 주소에 대한 가장 긴 프리픽스 매칭으로 네트워크를 결정하고, 소스 주소 소속을 검증한 후 `net_id`를 기록하여 콜백에 전달합니다. 매칭되지 않거나 소스가 해당 네트워크에 속하지 않는 패킷은 버려집니다.

### `MuxRouter::collect_tx`

목적 주소가 `net`에 속하는 패킷을 NIC 출력 배치에 병합하고 `net_id`를 기록합니다. 나머지 패킷은 버립니다.

### `MuxRouter::flow_len`

현재 고정된 플로우 수를 반환하며, 캐시 진동을 관찰하는 데 사용합니다.

### `FlowCache::get` / `insert`

공개된 캐시 조회 및 쓰기 인터페이스로, 키 타입은 `itun_pkt`에서 제공합니다:

```rust
use itun_mux::FlowCache;
use itun_pkt::FlowKey;
use itun_trait::NetId;

fn pin_flow(cache: &mut FlowCache, src: u128, dst: u128, now_sec: u64) -> Option<NetId> {
  // 주소 쌍만 포함된 키. 나머지 필드는 itun_pkt의 내부 구현입니다.
  let key = FlowKey::new(src, dst);
  cache.insert(key, NetId(1), now_sec);
  cache.get(key, now_sec)
}
```

`get`은 타임스탬프를 갱신하지 않으며, `insert`는 세트가 가득 차면 만료된 항목 또는 가장 오래된 항목을 덮어씁니다.

### `Mux`

`new`, `upsert`, `remove`, `router_mut`. `upsert`는 선언 테이블과 라우팅 프리픽스를 동시에 갱신합니다. 거부 시 두 부분 모두 변경되지 않습니다.

## 의존성

- [itun_trait](https://crates.io/crates/itun_trait): 주소, 라우트, `TunCtl`, `CtlSink` 및 `NetId`.
- [itun_pkt](https://crates.io/crates/itun_pkt): IPv6 파싱, 패킷 배치 및 플로우 캐시 키 `FlowKey`.
- [ihash](https://crates.io/crates/ihash): 프리픽스 테이블 및 플로우 캐시 해시.
- [coarsetime](https://crates.io/crates/coarsetime): 플로우 캐시의 굵은 간격 시계.

## 성능 벤치마크 상세

${ ./bench/detail.md }
