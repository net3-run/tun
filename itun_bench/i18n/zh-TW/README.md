# itun_bench

`itun` 的封包處理與端對端效能基準套件。

統一採集吞吐、每單位 P50/P99 延遲、RSS、上下文切換計數與確定性輸出指紋，既能在無特權的記憶體裝置上運行，也能在真實 TUN 裝置上對比其他實作。

這是工作區內使用、不对外發布的工具，入口是 `examples/bench.rs` 與兩個 `harness = false` 的 `[[bench]]`。

## 效能評測

${ ./bench.md }

## 基本用法

```sh
# 運行兩個套件並以 JSON 輸出
cargo run --profile bench --example bench -p itun_bench -- --json all

# 只測封包處理
cargo run --profile bench --example bench -p itun_bench -- pkt --json

# 追加真實 TUN 迴圈；需要開啟 /dev/net/tun、utun 或 Wintun 的權限
cargo run --profile bench --example bench -p itun_bench --features cmp -- tun --real-tun --json
```

也可以直接運行單個 harness：

```sh
cargo bench -p itun_bench --bench pkt_bench
cargo bench -p itun_bench --bench tun_bench -- --real-tun
```

## 套件

### 封包處理套件

不開啟裝置，直接測量 `itun_pkt` 與 `itun_mux` 的熱路徑。

| 情境 | 內容 | 單位 |
| --- | --- | --- |
| `ipv6_parse` | 解析定長 IPv6 標頭並按目的位址過濾，混合可路由、鏈路本機與多播封包 | `pkt` |
| `l4_csum_tcp` / `l4_csum_udp` | 重寫 TCP/UDP 校驗和 | `pkt` |
| `gro_tcp` / `gro_udp` | 一批同流分段的接收聚合 | `batch` |
| `gso_tcp` / `gso_udp` | 一個超級封包的傳送分段 | `split` |
| `mux_cache_hit` | 流快取命中後的分流 | `batch` |
| `mux_lpm_miss` | 清空快取後走最長前綴比對 | `batch` |

### 端對端套件

預設情境 `serve_local` 在 `MockTunPair` 上運行完整迴圈：對端注入請求，虛擬網路交換位址與埠號後回送，對端消費回覆。一次往返涵蓋裝置收包、過濾、池分配、網路分發與裝置傳送。

`--real-tun` 追加情境 `real_tun`，在真實裝置上運行同樣的迴圈：

- Linux：`itun+vnet_hdr` 與 `itun` 兩種設定。
- macOS：`utun` 上的 `itun`。
- Windows：Wintun 上的 `itun`。

啟用 `cmp` 特性後，真實情境還會運行 `tun-rs` 對照行。

### 測量基準

每個情境先校準一批工作量，使一個樣本接近目標視窗，再採集 31 個樣本。

兩個套件都按裝置實際搬運的負載位元組統計，因此不同平台的行可以直接對讀。

每行報告：

- `p50_ns` / `p99_ns`：每單位工作的中位與 99 分位耗時。
- `mpps` / `throughput_gbps`：由中位樣本的封包數與位元組數推導。
- `rss_kib`：行程峰值常駐記憶體。
- `sys_cnt` / `ctx_sw`：自願與非自願上下文切換；Windows 沒有對應計數，兩列恆為零。
- `parity`：該情境輸出的確定性指紋。

兩個端對端情境的指紋都取自裝置真正回送的位元組，因此回錯封包會改變指紋，不回覆封包會讓該行變成跳過。

未達目標往返數、裝置開啟失敗或測量中出錯的行整行標記為跳過，不參與報告指紋比對。

## 命令列參數

執行時參數位於 `--` 之後：

- 位置參數 `pkt`、`tun`、`all`：選擇套件，預設 `all`。
- `--json`：在標準輸出印出一份 JSON 報告，供多主機採集腳本解析。
- `--real-tun`：追加需要特權的真實裝置情境。
- `--sec <秒>`：單個樣本的目標視窗，範圍 `0.001` 到 `1.0`，預設 `0.05`。
- `--filter <子串>`：只保留情境名或實作名包含該子串的行。
- `--bench`：Cargo 傳給 `harness = false` 目標的標記，程式忽略。

`--features cmp` 是 Cargo 編譯期特性，不是執行時參數；它把 `tun-rs` 對照實作編進二進位檔。

未知參數印出到標準錯誤後忽略，包裝腳本可以附加自己的參數而不中止長時間採集。

## JSON 報告

```json
{
  "parity": "0123456789abcdef",
  "meta": {
    "os": "linux",
    "arch": "x86_64",
    "cpu": 8,
    "model": "CPU 型號"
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

數值欄位只佔位置，不是測量結果。

欄位說明：

- `parity`：只覆蓋未跳過行的 `情境/實作:輸出指紋`，排序後雜湊，與耗時無關，因此不同主機、不同建置只要輸出一致就得到相同值。
- `meta`：作業系統、架構、可用並行度與盡力偵測到的 CPU 型號。
- `unit`：一個計時單位執行的次數，例如一個封包、一批或一次分段。
- `iter`：一個樣本包含的單位數。
- `skip`：非空表示該行未測量，其餘數值欄位為零。

跳過行不進入報告指紋：一次權限失敗或裝置忙不等於輸出不確定，採集腳本會單獨比較哪些情境被跳過以及原因。

## 多主機採集

`bench/bench.js` 按 `~/.config/action/bench.js` 的主機清單逐台原生編譯並採集，將原始報告寫入 `bench/data/<主機>.json`，校驗跨主機指紋後上傳圖表，並在每個被評測 crate 的 `i18n/zh/bench.md` 與 `bench/detail.md` 中渲染概述與明細：`itun`、`itun_pkt`、`itun_mux`、`itun_bench` 以及真實網卡行對應的 `itun_linux`、`itun_mac`、`itun_win`。

```sh
./itun_bench/bench/bench.js                 # 清單內全部主機
./itun_bench/bench/bench.js --local         # 僅本機
./itun_bench/bench/bench.js --host n1,winyx # 指定主機
./itun_bench/bench/bench.js --real-tun      # 追加真實裝置行，並使用 --features cmp
./itun_bench/bench/bench.js --render        # 不採集，按快取重新渲染
./itun_bench/bench/bench.js --offline       # 保留已有 SVG 連結，不上傳
./itun_bench/bench/bench.js --timeout 1800  # 單主機掛錶上限，預設 1800 秒
```

採集透過暫存目錄寫入，因此主機失敗或逾時時保留上一次的良好結果，不會把半寫檔案混入本輪。

- 失敗主機從本輪合併中剔除，其餘主機繼續校驗與渲染；只有一台不剩才整輪中止。
- 比較跳過集合、報告指紋、迴圈族與真實裝置族共用行的指紋，以及真實裝置行內部指紋。
- `--render --offline` 只讀取快取重新產生表格與圖表。

## 真實裝置與對照

真實情境需要能開啟 `/dev/net/tun`（Linux）、`utun`（macOS）或 Wintun（Windows）的權限，並會改動主機的位址與路由表。建議在專用主機或隔離命名空間中運行。

- Linux 通常需要 `CAP_NET_ADMIN`，macOS 需要 root，Windows 需要管理員權限。
- 未授權的主機會把真實行標記為跳過，而不是中止整輪採集。
- Windows 兩側實作都自行解析 `wintun.dll`；需要非預設位置時設定 `ITUN_WINTUN_DLL`，採集腳本會把它傳給遠端運行環境。

`tun-rs` 對照只在啟用 `cmp` 特性時存在。它使用相同的 IPv6 位址、MTU 與 UDP 迴圈流量，測量基準與 `itun` 行一致，因此同一主機上的行可以直接對讀。

本套件的總覽見文首「性能評測」，全部場景與真實網卡明細見文末「性能評測明細」；各 crate 的對應章節由同一輪數據生成。

## 測試

報告裡最容易靜默出錯的算術由 `tests/` 覆蓋：P50/P99 內插、速率換算，以及跳過行不參與報告指紋。啟用 `test-util` 特性後運行：

```sh
cargo test -p itun_bench --features test-util
```

## 效能評測明細

${ ./bench/detail.md }
