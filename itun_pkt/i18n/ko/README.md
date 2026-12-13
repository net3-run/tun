# itun_pkt

IPv6 전용 가상 NIC를 위한 패킷 풀, 헤더 파싱, 노이즈 필터링, 체크섬 및 GRO/GSO 엔진.

플랫폼 백엔드는 이를 통해 패킷 송수신을 담당하고, 가상 네트워크는 이를 통해 캡슐화 및 세그멘테이션을 구현합니다. 양측은 동일한 버퍼 기하 구조를 공유하여 핫패스에서 페이로드 이동이나 제로화를 방지합니다.

[hio_buf](https://crates.io/crates/hio_buf) 기반 단일 코어 메모리 풀로, 페이지 정렬 블록 단위로 분할하여 할당합니다.

## 성능 평가

${ ./bench.md }

## 핵심 기능

### 무 제로화 버퍼

`PktPool`은 `hio_buf::BufPool`을 패킷에 필요한 4개의 크기 단위로 축소하고, `alloc_one` 한 번으로 할당을 완료합니다.

`PktBuf`는 페이로드 시작 위치, 길이 및 초기화된 구간 `init_lo..init_hi`를 기록합니다. 새 블록은 제로화하지 않으며, API가 초기화되지 않은 바이트를 `&[u8]`로 노출해야 하는 경우에만 해당 경계를 채우므로 수신 패킷 경로에서는 제로화 트래픽이 전혀 발생하지 않습니다.

헤더 및 테일 리저브는 모두 포인터 오프셋입니다. `push_head` / `pull_head`, `push_tail` / `pull_tail` 편집은 페이로드를 이동하지 않으며, `spare_head_mut`와 `spare_tail_mut`는 커밋 전에 리저브 영역에 직접 씁니다.

기본 헤더 리저브 128바이트, 테일 리저브 32바이트, 배치당 64개 슬롯을 예약합니다. `block_byte`는 지정된 기하 구조에 해당하는 풀 블록 크기를 반환하고, `block_cap`는 동일 블록에서 헤더/테일 리저브를 차감한 후의 페이로드 용량을 반환합니다. `cfg_fits_block`은 수신 패킷 기하 구조가 최대 풀 블록(IPv6 고정 길이 헤더 포함)에 들어맞는지 판정하며, `max_block_byte`는 풀 블록 상한을 제공합니다.

### 파싱 및 필터링

`Ipv6View::parse`는 고정 길이 IPv6 헤더에 대해 경계 검사를 한 번 수행하고, 헤더에 선언된 페이로드 길이에 따라 뷰를 절단합니다. 버전이 6이 아니거나 선언된 길이가 버퍼 범위를 초과하면 `None`을 반환합니다.

`flow_hash`는 개별 패킷마다 변하지 않는 필드만 해싱합니다: 플로우 라벨, 소스/목적지 주소, 다음 헤더, 그리고 고정 길이 헤더에 바로 이은 TCP/UDP/SCTP 포트입니다. 페이로드 길이, 트래픽 클래스, 홉 카운트는 포함되지 않으므로 동일 플로우의 서로 다른 크기의 패킷은 동일한 큐에 배정됩니다.

포트 읽기는 전송 계층 헤더가 고정 길이 헤더에 바로 이어져야 합니다. 확장 헤더가 있는 경우 `src_port`와 `dst_port`는 `None`을 반환하며, 헤더를 순회하지 않습니다.

`should_keep`은 목적지 주소로만 필터링합니다. 목적지 주소가 패킷을 로컬 머신으로 보낼지를 결정하기 때문입니다. `FilterCfg::strict`는 `fe80::/10`과 `ff00::/8`를 모두 폐기하며, IPv6가 아닌 패킷은 항상 폐기합니다.

### 플로우 아이덴티티

`FlowKey`는 GRO와 mux가 공유하는 플로우 아이덴티티입니다. `FlowKey::new(src, dst)`는 두 `u128` 주소로 주소 페어만 포함하는 키를 생성하고, `addr_hash`는 주소 페어의 해시를 반환합니다. mux 플로우 캐시는 이 값으로 그룹을 선택합니다. 필드는 내부 구현에 속하며 공개 인터페이스에 노출되지 않습니다.

### 체크섬

체크섬 구현은 RFC 1071에 따라 네이티브 엔디안의 32비트 워드를 8개의 병렬 `u64` 누적 채널에서 합산한 후 16비트로 폴딩하여, 긴 의존 체인을 방지하고 자동 벡터화를 용이하게 합니다.

- `inet_csum`은 바이트 구간의 합을 호출자가 제공하는 초기 합에 누적합니다.
- `ipv6_pseudo_sum`은 IPv6 가상 헤더의 합을 누적하고, `compute_partial_csum`은 오프로드 디바이스가 바로 이어서 계산할 수 있는 부분 합을 반환합니다.
- `fill_l4_csum`은 고정 길이 IPv6의 TCP/UDP 패킷을 받아서 체크섬 필드를 제로화한 후 전체 값을 원지에 씁니다. 헤더가 잘렸거나, 길이 필드가 모순되거나, 프로토콜이 지원되지 않으면 `false`를 반환하고 패킷을 수정하지 않습니다.
- 계산 결과가 0이면 `0xffff`를 기록하여, 대피가 제로 필드를 "체크섬 미사용"으로 오해하지 않도록 합니다.

### 수신 집계

`GroTable::coalesce`는 하나의 배치 내에서 6-튜플(`NetId` 포함) 기준으로 동일 플로우의 세그먼트를 선형적으로 병합하고, 생존 패킷의 원본 순서를 보존하며, 병합된 개수를 반환합니다.

데이터가 포함된 TCP ACK 세그먼트만 병합합니다. 핸드셰이크, 체인 해제 및 다른 플래그가 있는 세그먼트는 대상에서 제외됩니다. UDP는 기본적으로 병합하지 않으며, `coalesce_with(batch, true)`를 호출해야 활성화됩니다. 이는 UDP 세그먼트 오프로드를 협상한 송신 경로에 사용됩니다.

집계는 IPv6 16비트 페이로드 길이 상한 및 풀 블록 상한을 준수합니다. 상한 초과 시 현재 집계는 종료되고, 후속 세그먼트는 새로운 집계 헤더가 됩니다. 수정된 각 집계는 배치 종료 시점에 전송 계층 체크섬을 한 번만 재계산하고, 수정되지 않은 패킷은 기존 체크섬을 유지합니다.

`UDP_GSO_SEG_MAX`는 커널이 단일 UDP GSO 슈퍼패킷에서 허용하는 세그먼트 상한(구형 커널은 64)이며, 송신 측 집계는 이 값을 초과하지 않아야 합니다.

### 송신 세그먼트

`gso_split`은 하나의 TCP/UDP 슈퍼패킷을 `PktMeta::gso_size` 기준으로 분할하여 출력 배치에 추가하고, 마지막 세그먼트는 나머지 바이트를 가져갑니다. 각 세그먼트는 원 패킷의 `net_id`와 `flow_hash`를 상속하고, GSO 설명자를 제거합니다. `gso_split_with`는 각 세그먼트의 헤더/테일 리저브를 지정할 수 있어, 큐가 자체 기하 구조 약속을 이행하도록 합니다.

`GSO_SEG_MAX`는 한 번에 전개되는 세그먼트 수를 제한하여, 극소 `gso_size`가 패킷 하나를 수만 번의 할당으로 부풀리는 것을 방지합니다. 페이로드가 없는 슈퍼패킷도 하나의 일반 패킷을 생성합니다. TCP 세그먼트는 시퀀스 번호를 증분하고, `FIN`/`PSH`는 마지막 세그먼트에서만 유지하며, 첫 세그먼트는 `CWR`를 유지합니다.

세그먼트 분할이 실패하면 출력 배치에 이미 추가된 선행 세그먼트는 여전히 존재하며, 호출자는 해당 배치를 롤백하거나 폐기해야 합니다. 반제품을 온라인에 올릴 수 없습니다.

`wire_ready`는 전체 배치를 오프로드 디바이스 없이 바로 전송 가능한 형태로 변환합니다. 슈퍼패킷은 원본 순서대로 세그먼트로 대체되고, 보충이 필요한 체크섬은 원지에 완료됩니다. 변환이 불가능한 패킷은 배치에서 제거되며, 전체 라운드를 실패시키지 않습니다. 남은 각 패킷은 그대로 온라인에 올려야 하므로 그렇습니다. 배치에 오프로드 패킷이 없으면 설명자 검사 한 번만 수행하고 데이터에는 접근하지 않습니다.

### 테스트 도구

`test-util` 기능은 체크섬이 정확한 `udp6`, `udp6_flow`, `tcp6` 패킷 빌더 및 주소를 스왑하고 체크섬을 재계산하는 `echo_swap`을 제공하여, 테스트, 예제 및 벤치마크 스위트에서 공유하게 합니다.

## 사용

아래 흐름은 `examples/pkt_pool.rs`와 동일합니다. 풀에서 패킷 하나를 할당하고, IPv6/UDP 페이로드를 기록한 후, 헤더를 파싱하고, 체크섬을 보충합니다.

```rust
use itun_pkt::{
  DEF_HEADROOM, DEF_TAILROOM, IPV6_HDR_LEN, Ipv6View, PROTO_UDP, PktPool, fill_l4_csum,
};
use itun_trait::{TunError, TunPkt};

const SRC: [u8; 16] = [0x20, 0x01, 0x0d, 0xb8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2];
const DST: [u8; 16] = [0x20, 0x01, 0x0d, 0xb8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1];

fn udp_packet(payload: &[u8]) -> Vec<u8> {
  let l4_len = 8 + payload.len();
  let mut wire = vec![0_u8; IPV6_HDR_LEN + l4_len];
  wire[0] = 0x60;
  wire[4..6].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[6] = PROTO_UDP;
  wire[7] = 64;
  wire[8..24].copy_from_slice(&SRC);
  wire[24..40].copy_from_slice(&DST);
  wire[40..42].copy_from_slice(&5000_u16.to_be_bytes());
  wire[42..44].copy_from_slice(&5001_u16.to_be_bytes());
  wire[44..46].copy_from_slice(&(l4_len as u16).to_be_bytes());
  wire[48..].copy_from_slice(payload);
  wire
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
  let raw = udp_packet(b"hello itun");
  let pool = PktPool::new();
  let mut pkt = pool.alloc_one(DEF_HEADROOM, DEF_TAILROOM, raw.len())?;
  if !pkt.put_payload(&raw) {
    return Err(TunError::NoSpace.into());
  }

  let (flow_hash, payload_len, dst_port) = {
    let view = Ipv6View::parse(pkt.payload()).ok_or("IPv6 패킷이 아닙니다")?;
    (view.flow_hash(), view.payload_len(), view.dst_port())
  };

  // 체크섬 필드는 원래 0이며, fill_l4_csum이 원지에 보충합니다.
  if !fill_l4_csum(pkt.payload_mut()) {
    return Err("체크섬 계산 실패".into());
  }
  println!(
    "flow_hash={flow_hash:#x}, payload_len={payload_len}, dst_port={dst_port:?}, headroom={}, tailroom={}",
    pkt.headroom(),
    pkt.tailroom()
  );
  Ok(())
}
```

## 인터페이스

### `PktPool::alloc_one`

`headroom + tailroom + cap`에 따라 사용 가능한 가장 작은 크기 단위를 선택하여 빈 패킷 하나를 할당합니다. 세 값이 모두 0이거나, 덧셈 오버플로우가 발생하거나, 어떤 단위도 수용할 수 없으면 `NoSpace`를 반환합니다. 크기 단위는 요청보다 클 수 있으며, 남는 여량은 테일 리저브에 통합됩니다.

### `PktBuf::rx_buf_mut`

`head - prefix`부터 블록 끝까지의 쓰기 가능 윈도우를 반환하며, 바이트는 "초기화되지 않았을 수 있다" 상태로 유지됩니다. 백엔드는 커널 읽기 포인터를 이 윈도우에 직접 배치하며, 사전 제로화를 하지 않습니다.

### `PktBuf::commit_rx`

수신 콜이 반환되면, 실제로 기록된 `total` 바이트를 페이로드로 커밋하고 시작 위치를 `prefix`만큼 앞으로 이동합니다. 이 방법은 `unsafe`입니다. `true`를 반환할 때 커널은 해당 윈도우의 앞 `total` 바이트를 이미 초기화해 두어야 합니다.

### `PktBuf::put_payload`

바이트 구간을 페이로드 테일에 추가하고, 사전 제로화 없이 대상 영역에 직접 씁니다. 공간이 부족하면 `false`를 반환하고 패킷은 변경되지 않습니다.

### `PktBatch`

`new`는 배치 슬롯을 예약하고, `with_capacity`는 용량을 사용자 지정합니다. `drain`과 `drain_prefix`는 기반 벡터를 보존하면서 요소를 비우고, `retain`은 조건을 충족하는 패킷을 원지에 유지합니다. 배치는 `TunBatch`도 동시에 구현하므로, `alloc_one`은 소속 풀에서 직접 할당할 수 있습니다.

### `Ipv6View::parse`

고정 길이 IPv6 헤더를 파싱하고 선언된 페이로드 길이를 검증합니다. 반환된 뷰는 패킷의 접두사를 빌리며, 후속 읽기/쓰기는 빌림을 최대한 조기에 종료해야 합니다.

### `Ipv6View::should_keep`

목적지 주소로 보존 여부를 판정합니다. 독립된 `should_keep(pkt, cfg)`와 동등하며, 후자는 파싱과 판정을 결합한 것입니다.

### `Ipv6View::flow_hash`

플로우 해시를 반환하여 큐 선택 및 플로우 부착성 유지를 합니다. 확장 헤더가 있어도 오류를 발생시키지 않으며, 포트 부분은 읽기 불가로 처리합니다.

### `FlowKey`

GRO와 mux가 공유하는 플로우 아이덴티티입니다. `FlowKey::new(src, dst)`는 두 `u128` 주소로 주소 페어만 포함하는 키를 생성하고, `addr_hash`는 주소 페어의 해시를 반환하여 mux 플로우 캐시의 버킷팅에 사용됩니다. 필드는 내부 구현에 속하며 공개 인터페이스에 포함되지 않습니다.

### `fill_l4_csum`

고정 길이 IPv6의 TCP/UDP 패킷에 체크섬을 보충합니다. 이 crate가 완전하게 디코딩할 수 있는 전송 계층 헤더만 허용하며, 다른 프로토콜이나 비정상적인 패킷은 `false`를 반환합니다.

### `GroTable::coalesce`

원지에 집합하여 병합 수를 반환합니다. `coalesce_with(batch, udp)`는 UDP 병합 여부를 제어합니다. UDP 세그먼트 오프로드를 협상하지 않은 송신 경로에서는 `false`를 전달해야 합니다.

### `gso_split` / `gso_split_with`

설명자 기준으로 슈퍼패킷을 분할하여 출력 배치에 추가합니다. 기본값은 128/32바이트 리저브이며, 큐가 다른 기하 구조를 약속한 경우 `gso_split_with`를 사용합니다.

### `GSO_SEG_MAX`

단일 `gso_split` 전개 시 세그먼트 상한으로, 2048로 고정됩니다.

### `wire_ready`

배치 내 GSO 또는 체크섬 보충이 필요한 모든 패킷을 바로 온라인에 올릴 수 있는 일반 패킷으로 변환합니다. 오프로드 패킷이 없으면 오버헤드는 패킷당 설명자 검사 한 번에 불과합니다.

### 체크섬 도우미 함수

- `inet_csum(data, initial)`: 바이트 구간을 RFC 1071에 따라 호출자의 64비트 초기 합에 누적합니다.
- `csum_fold(acc)`：64비트 누적기를 16비트 1의 보수 합으로 축소합니다.
- `ipv6_pseudo_sum(src, dst, l4_len, proto)`: IPv6 가상 헤더의 부분 합입니다.
- `compute_partial_csum(...)`: 오프로드 디바이스가 바로 이어서 계산할 수 있는 체크섬 시드를 반환합니다.

### 프로토콜 상수

`IPV6_HDR_LEN`은 40입니다. `PROTO_TCP`, `PROTO_UDP`, `PROTO_ICMPV6`은 각각 6, 17, 58이며, 패킷 구성 및 파싱 판단에 사용됩니다.

### 기하 구조 및 필터링 도우미 함수

- `block_byte(headroom, tailroom, mtu)`: 해당 기하 구조가 속하는 풀 블록 바이트 수를 반환하며, 수용할 수 없으면 `None`을 반환합니다.
- `block_cap(headroom, tailroom, mtu)`: 해당 풀 블록에서 헤더/테일 리저브를 차감한 후의 페이로드 용량을 반환하며, 수용할 수 없으면 `None`을 반환합니다.
- `cfg_fits_block(headroom, tailroom, mtu)`: 수신 패킷 기하 구조가 최대 풀 블록에 들어맞는지 판정합니다. IPv6 고정 길이 헤더가 이미 반영되어 있습니다.
- `max_block_byte()`: 풀 블록 상한입니다.
- `should_keep(pkt, cfg)`: 패킷을 파싱하여 보존 여부를 판정합니다. `FilterCfg::strict()`는 링크 로컬 및 멀티캐스트 목적지 주소를 폐기합니다.

### 테스트 패킷 빌더

`test-util` 기능은 `udp6`, `udp6_flow`, `tcp6`, `echo_swap`을 내보냅니다. 이들은 체크섬이 정확한 패킷을 생성하여 테스트, 예제 및 벤치마크 스위트에서 재사용하도록 하며, 릴리스 빌드에는 포함되지 않습니다.

## 의존성

- [itun_trait](https://crates.io/crates/itun_trait): 패킷 및 배치 계약, `PktMeta`, `TunError`.
- [hio_buf](https://crates.io/crates/hio_buf): 페이지 정렬 블록 풀 및 크기 분할.
- [ihash](https://crates.io/crates/ihash): 플로우 해싱.

## 성능 평가 상세

${ ./bench/detail.md }
