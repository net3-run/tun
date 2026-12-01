# itun_bench

`itun` 的包处理与端到端性能基准套件。

统一采集吞吐、每单位 P50/P99 延迟、RSS、上下文切换计数与确定性输出指纹，既能在无特权的内存设备上运行，也能在真实 TUN 设备上对比其他实现。

这是工作区内使用、不对外发布的工具，入口是 `examples/bench.rs` 与两个 `harness = false` 的 `[[bench]]`。

## 性能评测

${ ./bench.md }

## 基本用法

```sh
# 运行两个套件并以 JSON 输出
cargo run --profile bench --example bench -p itun_bench -- --json all

# 只测包处理
cargo run --profile bench --example bench -p itun_bench -- pkt --json

# 追加真实 TUN 回环；需要打开 /dev/net/tun、utun 或 Wintun 的权限
cargo run --profile bench --example bench -p itun_bench --features cmp -- tun --real-tun --json
```

也可以直接运行单个 harness：

```sh
cargo bench -p itun_bench --bench pkt_bench
cargo bench -p itun_bench --bench tun_bench -- --real-tun
```

## 套件

### 包处理套件

不打开设备，直接测量 `itun_pkt` 与 `itun_mux` 的热路径。

| 场景 | 内容 | 单位 |
| --- | --- | --- |
| `ipv6_parse` | 解析定长 IPv6 头并按目的地址过滤，混合可路由、链路本地与组播包 | `pkt` |
| `l4_csum_tcp` / `l4_csum_udp` | 重写 TCP/UDP 校验和 | `pkt` |
| `gro_tcp` / `gro_udp` | 一批同流分段的接收聚合 | `batch` |
| `gso_tcp` / `gso_udp` | 一个超级包的发送分段 | `split` |
| `mux_cache_hit` | 流缓存命中后的分流 | `batch` |
| `mux_lpm_miss` | 清空缓存后走最长前缀匹配 | `batch` |

### 端到端套件

默认场景 `serve_local` 在 `MockTunPair` 上运行完整回环：对端注入请求，虚拟网络交换地址与端口后回送，对端消费回复。一次往返覆盖设备收包、过滤、池分配、网络分发与设备发送。

`--real-tun` 追加场景 `real_tun`，在真实设备上运行同样的回环：

- Linux：`itun+vnet_hdr` 与 `itun` 两种配置。
- macOS：`utun` 上的 `itun`。
- Windows：Wintun 上的 `itun`。

启用 `cmp` 特性后，真实场景还会运行 `tun-rs` 对照行。

### 测量口径

每个场景先校准一批工作量，使一个样本接近目标窗口，再采集 31 个样本。

两个套件都按设备实际搬运的负载字节统计，因此不同平台的行可以直接对读。

每行报告：

- `p50_ns` / `p99_ns`：每单位工作的中位与 99 分位耗时。
- `mpps` / `throughput_gbps`：由中位样本的包数与字节数推导。
- `rss_kib`：进程峰值常驻内存。
- `sys_cnt` / `ctx_sw`：自愿与非自愿上下文切换；Windows 没有对应计数，两列恒为零。
- `parity`：该场景输出的确定性指纹。

两个端到端场景的指纹都取自设备真正回送的字节，因此回错包会改变指纹，不回包会让该行变成跳过。

未达到目标往返数、设备打开失败或测量中出错的行整行标记为跳过，不参与报告指纹比对。

## 命令行参数

运行时参数位于 `--` 之后：

- 位置参数 `pkt`、`tun`、`all`：选择套件，默认 `all`。
- `--json`：在标准输出打印一份 JSON 报告，供多主机采集脚本解析。
- `--real-tun`：追加需要特权的真实设备场景。
- `--sec <秒>`：单个样本的目标窗口，范围 `0.001` 到 `1.0`，默认 `0.05`。
- `--filter <子串>`：只保留场景名或实现名包含该子串的行。
- `--bench`：Cargo 传给 `harness = false` 目标的标记，程序忽略。

`--features cmp` 是 Cargo 编译期特性，不是运行时参数；它把 `tun-rs` 对照实现编进二进制。

未知参数打印到标准错误后忽略，包装脚本可以附加自己的参数而不中止长时间采集。

## JSON 报告

```json
{
  "parity": "0123456789abcdef",
  "meta": {
    "os": "linux",
    "arch": "x86_64",
    "cpu": 8,
    "model": "CPU 型号"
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

数值字段只示位置，不是测量结果。

字段说明：

- `parity`：只覆盖未跳过行的 `场景/实现:输出指纹`，排序后哈希，与耗时无关，因此不同主机、不同构建只要输出一致就得到相同值。
- `meta`：操作系统、架构、可用并行度与尽力探测到的 CPU 型号。
- `unit`：一个计时单位执行的次数，例如一个包、一批或一次分段。
- `iter`：一个样本包含的单位数。
- `skip`：非空表示该行未测量，其余数值字段为零。

跳过行不进入报告指纹：一次权限失败或设备忙不等于输出不确定，采集脚本会单独比较哪些场景被跳过以及原因。

## 多主机采集

`bench/bench.js` 按 `~/.config/action/bench.js` 的主机清单逐台原生编译并采集，把原始报告写入 `bench/data/<主机>.json`，校验跨主机指纹后上传图表，并在每个被评测 crate 的 `i18n/zh/bench.md` 与 `bench/detail.md` 中渲染概述与明细：`itun`、`itun_pkt`、`itun_mux`、`itun_bench` 以及真实网卡行对应的 `itun_linux`、`itun_mac`、`itun_win`。

```sh
./itun_bench/bench/bench.js                 # 清单内全部主机
./itun_bench/bench/bench.js --local         # 仅本机
./itun_bench/bench/bench.js --host n1,winyx # 指定主机
./itun_bench/bench/bench.js --real-tun      # 追加真实设备行，并使用 --features cmp
./itun_bench/bench/bench.js --render        # 不采集，按缓存重渲染
./itun_bench/bench/bench.js --offline       # 保留已有 SVG 链接，不上传
./itun_bench/bench/bench.js --timeout 1800  # 单主机墙钟上限，默认 1800 秒
```

采集通过暂存目录写入，因此主机失败或超时时保留上一次的好结果，不会把半写文件混进本轮。

- 失败主机从本轮合并中剔除，其余主机继续校验与渲染；只有一台不剩才整轮中止。
- 比较跳过集合、报告指纹、回环族与真实设备族共享行的指纹，以及真实设备行内部指纹。
- `--render --offline` 只读取缓存重新生成表格与图表。

## 真实设备与对照

真实场景需要能打开 `/dev/net/tun`（Linux）、`utun`（macOS）或 Wintun（Windows）的权限，并会改动宿主的地址与路由表。建议在专用主机或隔离命名空间中运行。

- Linux 通常需要 `CAP_NET_ADMIN`，macOS 需要 root，Windows 需要管理员权限。
- 未授权的主机会把真实行标记为跳过，而不是中止整轮采集。
- Windows 两侧实现都自行解析 `wintun.dll`；需要非默认位置时设置 `ITUN_WINTUN_DLL`，采集脚本会把它传给远程运行环境。

`tun-rs` 对照只在启用 `cmp` 特性时存在。它使用相同的 IPv6 地址、MTU 与 UDP 回环流量，测量口径与 `itun` 行一致，因此同一主机上的行可以直接对读。

本套件的总览见文首「性能评测」，全部场景与真实网卡明细见文末「性能评测明细」；各 crate 的对应章节由同一轮数据生成。

## 测试

报告里最容易静默出错的算术由 `tests/` 覆盖：P50/P99 插值、速率换算，以及跳过行不参与报告指纹。启用 `test-util` 特性后运行：

```sh
cargo test -p itun_bench --features test-util
```

## 性能评测明细

${ ./bench/detail.md }
