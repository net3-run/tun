# itun_bench

`itun`의 패킷 처리 및 엔드투엔드 성능 벤치마크 스위트.

초당 처리량, 단위당 P50/P99 지연 시간, RSS, 컨텍스트 스위치 카운트, 결정적 출력 지문을 일괄 수집합니다. 비특권 인메모리 디바이스에서도 실행 가능하며, 실제 TUN 디바이스에서는 다른 구현체와 비교할 수도 있습니다.

워크스페이스 내에서만 사용하고 외부에 배포하지 않는 도구입니다. 진입점은 `examples/bench.rs`와 `harness = false`인 두 개의 `[[bench]]`입니다.

## 성능 평가

${ ./bench.md }

## 기본 사용법

```sh
# 두 스위트 실행 및 JSON 출력
cargo run --profile bench --example bench -p itun_bench -- --json all

# 패킷 처리만 측정
cargo run --profile bench --example bench -p itun_bench -- pkt --json

# 실제 TUN 루프백 추가; /dev/net/tun, utun 또는 Wintun 오픈 권한 필요
cargo run --profile bench --example bench -p itun_bench --features cmp -- tun --real-tun --json
```

단일 하네스를 직접 실행할 수도 있습니다:

```sh
cargo bench -p itun_bench --bench pkt_bench
cargo bench -p itun_bench --bench tun_bench -- --real-tun
```

## 스위트

### 패킷 처리 스위트

디바이스를 열지 않고 `itun_pkt`와 `itun_mux`의 핫패스를 직접 측정합니다.

| 시나리오 | 내용 | 단위 |
| --- | --- | --- |
| `ipv6_parse` | 고정 길이 IPv6 헤더 파싱 및 목적 주소 필터링, 라우팅 가능·링크 로컬·멀티캐스트 패킷 혼합 | `pkt` |
| `l4_csum_tcp` / `l4_csum_udp` | TCP/UDP 체크섬 재계산 | `pkt` |
| `gro_tcp` / `gro_udp` | 동일한 흐름의 여러 분할 수신 패킷을 집계 | `batch` |
| `gso_tcp` / `gso_udp` | 슈퍼패킷 하나에 대한 송신 분단 | `split` |
| `mux_cache_hit` | 플로우 캐시 히트 이후 트래픽 분기 | `batch` |
| `mux_lpm_miss` | 캐시 클리어 후 최장 접두어 일치 실행 | `batch` |

### 엔드투엔드 스위트

기본 시나리오 `serve_local`은 `MockTunPair`에서 전체 루프백을 실행합니다: 대역에서 요청을 주입하고, 가상 네트워크가 주소와 포트를 교환한 뒤 회송하며, 대역이 응답을 소모합니다. 왕복 한 번으로 디바이스 수신, 필터링, 풀 할당, 네트워크 분배, 디바이스 송신을 커버합니다.

`--real-tun`은 `real_tun` 시나리오를 추가하여 실제 디바이스에서 동일한 루프백을 실행합니다:

- Linux: `itun+vnet_hdr`와 `itun` 두 가지 구성.
- macOS: `utun` 상의 `itun`.
- Windows: Wintun 상의 `itun`.

`cmp` 피처를 활성화하면, 실제 시나리오에서 `tun-rs` 대조 행도 함께 실행됩니다.

### 측정 기준

각 시나리오에서 먼저 작업량 한 배치를 캘리브레이션하여 샘플 하나를 목표 윈도우에 가깝게 만든 뒤, 31개 샘플을 수집합니다.

두 스위트 모두 디바이스가 실제로 운반하는 로드 바이트 기준으로 집계하므로, 서로 다른 플랫폼의 행을 직접 대조할 수 있습니다.

각 행은 다음을 보고합니다:

- `p50_ns` / `p99_ns`: 단위당 작업의 중앙값 및 99퍼센타일 소요 시간.
- `mpps` / `throughput_gbps`: 중앙값 샘플의 패킷 수와 바이트 수에서 유도.
- `rss_kib`: 프로세스 피크 상주 메모리.
- `sys_cnt` / `ctx_sw`: 자발적 및 비자발적 컨텍스트 스위치; Windows에는 해당 카운트가 없으므로 두 컬럼은 항상 0입니다.
- `parity`: 해당 시나리오 출력의 결정적 지문.

두 엔드투엔드 시나리오의 지문은 모두 디바이스가 실제로 회송한 바이트에서 취하므로, 잘못된 패킷을 회송하면 지문이 변하고, 회송하지 않으면 해당 행이 스킵으로 처리됩니다.

목표 왕복 횟수에 미달하거나, 디바이스 오픈 실패, 또는 측정 중 오류가 발생한 행은 전체를 스킵으로 표시하고 리포트 지문 비교에 참여하지 않습니다.

## 커맨드라인 인수

런타임 인수는 `--` 뒤에 위치합니다:

- 위치 인자 `pkt`, `tun`, `all`: 스위트 선택, 기본값은 `all`.
- `--json`: 표준 출력에 JSON 리포트 한 부를 인쇄하여 멀티호스트 수집 스크립트가 파싱하도록 합니다.
- `--real-tun`: 특권이 필요한 실제 디바이스 시나리오를 추가합니다.
- `--sec <초>`: 단일 샘플의 목표 윈도우, 범위 `0.001`~`1.0`, 기본값 `0.05`.
- `--filter <서브스트링>`: 시나리오명 또는 구현체명에 해당 서브스트링이 포함된 행만 유지합니다.
- `--bench`: Cargo가 `harness = false` 목표에 전달하는 마커로, 프로그램은 무시합니다.

`--features cmp`는 Cargo 컴파일 타임 피처이며 런타임 인수가 아닙니다. `tun-rs` 대조 구현을 바이너리에 포함시킵니다.

모르는 인수는 표준 오류로 인쇄한 뒤 무시하며, 래퍼 스크립트가 자체 인수를 추가해도 긴 수집이 중단되지 않습니다.

## JSON 리포트

```json
{
  "parity": "0123456789abcdef",
  "meta": {
    "os": "linux",
    "arch": "x86_64",
    "cpu": 8,
    "model": "CPU 모델명"
  },
  "row_li": [
    {
      "scene": "ipv6_parse",
      "imp": "itun",
      "unit": "pkt",
      "iter": 0,
      "p50_ns": 0.0,
      "p99_ns": 0.0,
      "mpps": 0.0,
      "throughput_gbps": 0.0,
      "rss_kib": 0,
      "sys_cnt": 0,
      "ctx_sw": 0,
      "parity": "fedcba9876543210",
      "skip": ""
    }
  ]
}
```

수치 필드는 자리 표시용이며 실제 측정 결과가 아닙니다.

필드 설명:

- `parity`: 스킵되지 않은 행의 `시나리오/구현:출력지문`만 커버하며, 정렬 후 해싱하여 계산합니다. 소요 시간과 무관하므로 다른 호스트·다른 빌드라도 출력이 동일하면 같은 값을 얻습니다.
- `meta`: OS, 아키텍처, 사용 가능한 병렬도, 그리고 최선을 다해 탐지한 CPU 모델명.
- `unit`: 하나의 타이밍 단위로 실행된 횟수, 예: 패킷 하나, 배치 하나, 분단 한 번.
- `iter`: 하나의 샘플에 포함된 단위 수.
- `skip`: 비어 있으면 해당 행이 측정되지 않았음을 의미하며, 나머지 수치 필드는 0입니다.

스킵 행은 리포트 지문에 포함되지 않습니다: 권한 실패 한 번이나 디바이스 대기 상태가 출력을 결정적이지 않음을 의미하지 않으므로, 수집 스크립트는 어떤 시나리오가 스킵되었고 그 이유는 무엇인지 별도로 비교합니다.

## 멀티호스트 수집

`bench/bench.js`는 `~/.config/action/bench.js`의 호스트 목록을 기준으로 각 호스트에서 네이티브 컴파일 및 수집을 수행하고, 원시 보고서를 `bench/data/<호스트>.json`에 작성합니다. 호스트 간 핑거프린트를 검증한 후 차트를 업로드하며, 각 평가 대상 crate의 `i18n/zh/bench.md`와 `bench/detail.md`에 개요 및 상세 내역을 렌더링합니다: `itun`, `itun_pkt`, `itun_mux`, `itun_bench` 및 물리 NIC 항목에 대응하는 `itun_linux`, `itun_mac`, `itun_win`.

```sh
./itun_bench/bench/bench.js                 # 목록 내 전체 호스트
./itun_bench/bench/bench.js --local         # 로컬만
./itun_bench/bench/bench.js --host n1,winyx # 지정 호스트
./itun_bench/bench/bench.js --real-tun      # 실제 디바이스 행 추가, --features cmp 사용
./itun_bench/bench/bench.js --render        # 수집 없이 캐시로 재렌더
./itun_bench/bench/bench.js --offline       # 기존 SVG 링크 유지, 업로드 안 함
./itun_bench/bench/bench.js --timeout 1800  # 단일 호스트 월시 제한, 기본 1800초
```

수집은 임시 디렉토리를 통해 쓰므로, 호스트 실패나 타임아웃 시 이전의 정상 결과를 유지하고 반쪽 파일이 이번 라운드에 섞이지 않습니다.

- 실패 호스트는 이번 라운드 병합에서 제외되고, 나머지 호스트는 검증 및 렌더링을 계속합니다. 한 대도 남지 않을 때만 전체 라운드가 중단됩니다.
- 스킵 세트, 리포트 지문, 루프백 패밀리와 실제 디바이스 패밀리가 공유하는 행의 지문, 그리고 실제 디바이스 행 내부 지문을 비교합니다.
- `--render --offline`은 캐시를 읽기만 하여 표와 차트를 재생성합니다.

## 실제 디바이스 및 대조

실제 시나리오는 `/dev/net/tun`(Linux), `utun`(macOS), 또는 Wintun(Windows)을 열 권한이 필요하며, 호스트의 주소와 라우팅 테이블을 변경합니다. 전용 호스트나 격리 네임스페이스에서 실행하는 것을 권장합니다.

- Linux에서는 일반적으로 `CAP_NET_ADMIN`이 필요하고, macOS는 root, Windows는 관리자 권한이 필요합니다.
- 권한이 없는 호스트는 실제 디바이스 행을 스킵으로 표시하며, 전체 수집 라운드를 중단하지 않습니다.
- Windows에서는 양쪽 구현 모두 `wintun.dll`을 자체 파싱합니다; 기본 위치가 아닌 경우 `ITUN_WINTUN_DLL`을 설정하면 수집 스크립트가 원격 실행 환경에 전달합니다.

`tun-rs` 대조는 `cmp` 피처를 활성화했을 때만 존재합니다. 동일한 IPv6 주소, MTU, UDP 루프백 트래픽을 사용하고 측정 기준이 `itun` 행과 일치하므로, 같은 호스트 내 행을 직접 대조할 수 있습니다.

이 스위트의 개요는 문서 상단의「성능 평가」에, 전체 시나리오 및 물리 NIC 상세 내역은 문서 하단의「성능 평가 상세」에 있습니다. 각 crate의 해당 섹션은 동일한 라운드 데이터로 생성됩니다.

## 테스트

리포트에서 가장 조용히 잘못될 수 있는 산술은 `tests/`로 커버합니다: P50/P99 보간, 속도 환산, 스킵 행이 리포트 지문에 참여하지 않음. `test-util` 피처를 활성화하여 실행합니다:

```sh
cargo test -p itun_bench --features test-util
```

## 성능 평가 상세

${ ./bench/detail.md }
