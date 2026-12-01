# 014: 11 台实机全量测试、特权真实网卡验证与基准评测报告

## 目标

依据 `skill/test.md` 与 `skill/bench.md`，在 `~/.config/action/bench.js` 配置的全部 11 台实机上完成全量构建测试、特权真实虚拟网卡设备测试与端到端基准对比，并生成中文性能文档。

## 全量非特权测试矩阵（11/11 通过）

全部 11 台实机均完成全工作空间 68 passed / 0 failed（6 个特权 `#[ignore]` 测例按预期跳过）：

| 主机 | 平台 / 内核 / 后端 | 执行方式 | 结果 |
|---|---|---|---|
| `local` | linux/x86_64 (`io_uring`) | `rs.test --no-cache-clean` | 68 passed, 6 ignored |
| `m2` | macos/aarch64 (`kqueue` + `utun`) | `rs.test --no-cache-clean` | 68 passed, 6 ignored |
| `n1` | linux/aarch64 6.8 (`io_uring`) | `rs.test --no-cache-clean` | 68 passed, 6 ignored |
| `c1` | linux/x86_64 6.18 (`io_uring`) | `rs.test --no-cache-clean` | 68 passed, 6 ignored |
| `c2` | linux/x86_64 (`io_uring`) | `rs.test --no-cache-clean` | 68 passed, 6 ignored |
| `c3` | linux/x86_64 (`io_uring`) | `rs.test --no-cache-clean` | 68 passed, 6 ignored |
| `sea` | linux/x86_64 7.0 (`io_uring`) | `rs.test --no-cache-clean` | 68 passed, 6 ignored |
| `s1` | linux/x86_64 (`musl` 静态) | `rs.test --no-cache-clean` | 68 passed, 6 ignored |
| `winyx` | windows/x86_64 (`IOCP` + `Wintun`) | `rs.test --no-cache-clean` | 68 passed, 6 ignored |
| `warm` | windows/aarch64 (`IOCP` + `Wintun`) | `rs.test --no-cache-clean` | 68 passed, 6 ignored |
| `6t` | linux/aarch64 Android 4.9 (`epoll` 回退) | `musl` strip 上传执行 | 68 passed, 6 ignored |

## 特权真实网卡（`#[ignore]`）验证（8/8 通过）

| 主机 | 平台 / 驱动 | 用例覆盖 | 结果 |
|---|---|---|---|
| `local` | Linux `/dev/net/tun` (`io_uring`) | `itun_linux` (4/4) + `itun` (2/2) | 6 passed |
| `c1` | Linux `/dev/net/tun` (`io_uring`) | `itun_linux` (4/4) + `itun` (2/2) | 6 passed |
| `n1` | Linux `/dev/net/tun` (`io_uring`) | `itun_linux` (4/4) + `itun` (2/2) | 6 passed |
| `sea` | Linux `/dev/net/tun` (`io_uring`) | `itun_linux` (4/4) + `itun` (2/2) | 6 passed |
| `6t` | Linux 4.9 `/dev/net/tun` (`epoll` 回退) | `sudo -n unshare -n`: `itun_linux` (4/4) + `itun` (2/2) | 6 passed |
| `m2` | macOS `utun` | `itun_mac` (1/1) | 1 passed |
| `winyx` | Windows `Wintun` x86_64 | `itun_win` (1/1) | 1 passed |
| `warm` | Windows `Wintun` aarch64 | `itun_win` (1/1) | 1 passed |

说明：Android 4.9（`6t`）宿主根网络命名空间启用 `netd` 策略路由，新创建的 TUN 接口路由落入按 `1000 + ifindex` 编号的独立路由表（无指向 `main` 的 `ip rule`），在 `unshare -n` 隔离命名空间内可正常走通全部真实 TUN 控制面、UDP/GSO、ICMPv6 与端到端回环测试。

## 实机测试发现与修复

1. `itun_win/src/wintun.rs`：`wintun.dll` 导出符号区分大小写，修正 `WintunGetAdapterLuid` 为 `WintunGetAdapterLUID` 后，Windows x86_64 (`winyx`) 与 aarch64 (`warm`) 真实网卡控制面测试全部通过。
2. `itun_linux/tests/main.rs`：Ubuntu 6.8（`n1`）默认 `net.ipv4.ping_group_range = 1 0` 会阻止 `root` 创建 `SOCK_DGRAM` ICMPv6 套接字（`EACCES`），补充 `SOCK_RAW | SOCK_CLOEXEC` 回退分支并按包内容过滤回包。
3. `itun/tests/main.rs`：修复 `serve_local_round_trip`、`dynamic_ctl_and_zero_copy` 与 `two_networks_share_one_nic` 在出错/超时路径未触发 `notify.notify_one()` 的挂起风险，将 `serve_local_round_trip` 超时改为 `ErrorKind::TimedOut`，为 `spawn_sender` 增加 `SenderGuard` 停止与线程回收，并移除 `StopVnet` 中不会在空闲事件循环再次触发的冗余超时字段。
4. `itun_bench/bench/bench.js`：放宽 `--offline` 与 `--host` / `--all` 组合限制，支持在无 `s3up.js` 时增量采集并更新本地报告。

## 11 台实机性能评测摘要

指纹 `3c03a03f4120475c`（完整明细见 `itun/i18n/zh/bench/overview.md` 与 `detail.md`），端到端回环管线 11 机几何平均吞吐为 `27.75 Gbps`：

| 主机 | 平台 | 核心数 | 解析 (Mpps) | UDP校验 (Gbps) | GRO (Gbps) | GSO (Gbps) | 分流命中 (Mpps) | 回环P50 (ns) |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| `6t` | linux/aarch64 | 1 | 62.3 | 30.5 | 5.5 | 15.8 | 5.3 | 2,661.1 |
| `c1` | linux/x86_64 | 8 | 140.8 | 136.4 | 31.6 | 69.8 | 25.2 | 604.1 |
| `c2` | linux/x86_64 | 8 | 120.1 | 105.3 | 27.3 | 55.7 | 36.7 | 704.7 |
| `c3` | linux/x86_64 | 8 | 142.3 | 137.2 | 22.4 | 71.4 | 35.7 | 600.3 |
| `local` | linux/x86_64 | 32 | 546.1 | 261.6 | 68.8 | 157.1 | 62.6 | 254.4 |
| `m2` | macos/aarch64 | 12 | 686.5 | 230.4 | 57.3 | 135.3 | 76.8 | 286.2 |
| `n1` | linux/aarch64 | 6 | 275.3 | 121.9 | 27.2 | 75.4 | 21.9 | 711.9 |
| `s1` | linux/x86_64 | 4 | 144.4 | 137.6 | 27.5 | 66.7 | 39.7 | 722.2 |
| `sea` | linux/x86_64 | 4 | 132.3 | 113.0 | 17.1 | 60.2 | 28.7 | 745.9 |
| `warm` | windows/aarch64 | 8 | 317.1 | 32.8 | 5.9 | 16.2 | 6.6 | 2,517.7 |
| `winyx` | windows/x86_64 | 8 | 192.2 | 98.3 | 27.6 | 79.3 | 32.0 | 559.5 |

### Linux 真实 `/dev/net/tun` 对标（`--real-tun --features cmp`，指纹 `d3e5e8bbef47b51a`）

| 主机 | 实现 | P50 (ns) | P99 (ns) | Mpps | 吞吐 (Gbps) |
|---|---|---:|---:|---:|---:|
| `c1` (linux/x86_64) | `itun+vnet_hdr` | 8,091.7 | 9,396.1 | 0.25 | 2.47 |
| `c1` (linux/x86_64) | `itun` | 8,429.3 | 10,439.5 | 0.24 | 2.37 |
| `c1` (linux/x86_64) | `tun-rs` | 6,871.2 | 8,673.2 | 0.29 | 2.91 |
| `local` (linux/x86_64) | `itun+vnet_hdr` | 2,598.1 | 2,728.7 | 0.77 | 7.69 |
| `local` (linux/x86_64) | `itun` | 2,570.2 | 2,696.7 | 0.78 | 7.77 |
| `local` (linux/x86_64) | `tun-rs` | 2,286.4 | 2,420.5 | 0.87 | 8.73 |
| `n1` (linux/aarch64) | `itun+vnet_hdr` | 8,544.1 | 17,485.3 | 0.23 | 2.34 |
| `n1` (linux/aarch64) | `itun` | 9,951.8 | 11,442.6 | 0.20 | 2.01 |
| `n1` (linux/aarch64) | `tun-rs` | 8,857.8 | 10,832.5 | 0.23 | 2.25 |
