# itun_pkt

面向純 IPv6 虛擬網卡的封包池、標頭解析、雜訊過濾、檢驗和與 GRO/GSO 引擎。

平台後端用它承載收發封包，虛擬網路用它實現封裝與分段；兩側共享同一套緩衝幾何，避免在熱路徑上搬移或清零負載。

基於 [hio_buf](https://crates.io/crates/hio_buf) 的單核記憶體池，按頁對齊區塊分檔配置。

## 效能評測

${ ./bench.md }

## 核心能力

### 零清零緩衝

`PktPool` 把 `hio_buf::BufPool` 收窄為封包需要的四個尺寸檔，一次 `alloc_one` 完成申請。

`PktBuf` 記錄負載起點、長度與已初始化區間 `init_lo..init_hi`。新區塊不清零，只有 API 必須把未初始化位元組暴露為 `&[u8]` 時才補齊對應邊界，所以收封包路徑可以完全不產生清零流量。

標頭與尾部預留都是指標偏移：`push_head` / `pull_head`、`push_tail` / `pull_tail` 的編輯不搬移負載，`spare_head_mut` 與 `spare_tail_mut` 在提交前直接寫入預留區。

預設標頭預留 128 位元組、尾部預留 32 位元組，一批預配置 64 個槽位。`block_byte` 回傳給定幾何落入的池區塊大小，`block_cap` 回傳同一區塊在扣除頭尾預留後的負載容量，`cfg_fits_block` 判斷收封包幾何能否裝進最大池區塊（含 IPv6 定長標頭），`max_block_byte` 給出池區塊上限。

### 解析與過濾

`Ipv6View::parse` 對定長 IPv6 標頭做一次邊界檢查，並按標頭中聲明的負載長度截取檢視；版本不是 6 或聲明長度超出緩衝區時回傳 `None`。

`flow_hash` 只雜湊不隨單個封包變化的欄位：流標籤、來源/目的地址、下一標頭，以及緊接定長標頭的 TCP/UDP/SCTP 埠號。負載長度、流量類別與跳數不參與，因此同一條流的不同大小資料封包落在同一佇列。

埠號讀取要求傳輸層標頭緊接定長標頭；帶擴展標頭時 `src_port` 與 `dst_port` 回傳 `None`，不做標頭巡遊。

`should_keep` 只按目的地址過濾，因為目的地址決定封包是否發給本機。`FilterCfg::strict` 同時捨棄 `fe80::/10` 與 `ff00::/8`；非 IPv6 封包始終捨棄。

### 流身分

`FlowKey` 是 GRO 與 mux 共用的流身分。`FlowKey::new(src, dst)` 以兩個 `u128` 位址建構只含位址對的鍵，`addr_hash` 回傳位址對的雜湊，mux 流快取用它選組。欄位屬於內部實作，不進入公開介面。

### 檢驗和

檢驗和實作按 RFC 1071 以原生端序 32 位字在 8 條並行 `u64` 累加通道上求和，再摺疊成 16 位，避免長相依鏈並便於自動向量化。

- `inet_csum` 把一段位元組累加進呼叫方給的初始和。
- `ipv6_pseudo_sum` 累加 IPv6 偽首部；`compute_partial_csum` 回傳卸載裝置可直接續算的部分和。
- `fill_l4_csum` 接受定長 IPv6 的 TCP/UDP 封包，原地清零檢驗和欄位並寫入完整值；標頭被截斷、長度欄位自相矛盾或協定不支援時回傳 `false` 且不改變封包。
- 計算結果為 0 時寫 `0xffff`，避免對端把零欄位解釋為「未啟用檢驗和」。

### 接收聚合

`GroTable::coalesce` 在一個批內按六元組（含 `NetId`）線性合併同流分段，保留存活封包的原始順序，回傳被合併掉的數量。

只合併帶資料的 TCP ACK 段；握手、拆鏈與帶其他旗標的段不參與。UDP 預設不合併，`coalesce_with(batch, true)` 才啟用，供已協商 UDP 分段卸載的傳送路徑使用。

聚合遵守 IPv6 16 位負載長度上限與池區塊上限：超限時目前聚合結束，後續分段成為新的聚合標頭。每個被修改的聚合只在批次結束時重算一次傳輸層檢驗和，未修改的封包保持原檢驗和。

`UDP_GSO_SEG_MAX` 是核心在單一 UDP GSO 超級封包中接受的分段上限（舊核心為 64），傳送側聚合不應越過它。

### 傳送分段

`gso_split` 把一個 TCP/UDP 超級封包按 `PktMeta::gso_size` 切分並追加到輸出批，最後一段取剩餘位元組；每段繼承源封包的 `net_id` 與 `flow_hash`，並清除 GSO 描述元。`gso_split_with` 允許指定每段的頭尾預留，供佇列兌現自己的幾何承諾。

`GSO_SEG_MAX` 限制一次展開的分段數，避免極小 `gso_size` 把一個封包放大成數萬次配置。零負載超級封包仍產生一個普通封包。TCP 分段會遞增序號，並只在最後一段保留 `FIN`/`PSH`；首段保留 `CWR`。

分段失敗時，已經追加到輸出批的前導段仍然存在，呼叫方必須回滾或捨棄該批，不能把半成品上線。

`wire_ready` 把整批改寫成無卸載裝置可直接傳送的形態：超級封包按原順序取代為分段，待補檢驗和就地完成。無法改寫的封包從批中移除，而不是讓整輪失敗，因為剩下每個封包都必須能原樣上線。批裡沒有卸載封包時只做一次描述元檢查，不觸碰資料。

### 測試工具

`test-util` 特性提供檢驗和正確的 `udp6`、`udp6_flow`、`tcp6` 封包建構器，以及交換位址與埠號並重算檢驗和的 `echo_swap`，供測試、範例與基準套件共用。

## 使用

下面的流程與 `examples/pkt_pool.rs` 一致：從池配置一個封包，寫入 IPv6/UDP 負載，解析標頭，再補齊檢驗和。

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
    let view = Ipv6View::parse(pkt.payload()).ok_or("不是 IPv6 封包")?;
    (view.flow_hash(), view.payload_len(), view.dst_port())
  };

  // 檢驗和欄位原為零，fill_l4_csum 會原地補全。
  if !fill_l4_csum(pkt.payload_mut()) {
    return Err("檢驗和計算失敗".into());
  }
  println!(
    "flow_hash={flow_hash:#x}, payload_len={payload_len}, dst_port={dst_port:?}, headroom={}, tailroom={}",
    pkt.headroom(),
    pkt.tailroom()
  );
  Ok(())
}
```

## 介面

### `PktPool::alloc_one`

依 `headroom + tailroom + cap` 選最小可用尺寸檔並配置一個空封包。三者全為零、加法溢位或沒有檔位能容納時回傳 `NoSpace`。尺寸檔可能大於請求，餘量併入尾部預留。

### `PktBuf::rx_buf_mut`

回傳從 `head - prefix` 到區塊尾的可寫入視窗，位元組保持「可能未初始化」狀態。後端把核心讀指標直接放進這個視窗，不先清零。

### `PktBuf::commit_rx`

接收呼叫回傳後，把實際寫入的 `total` 位元組提交為負載，並把起點前移 `prefix`。這是 `unsafe` 方法：回傳 `true` 時，核心必須已經初始化該視窗的前 `total` 位元組。

### `PktBuf::put_payload`

把一段位元組追加到負載尾部，直接寫目標區而不預先清零。空間不足回傳 `false`，封包保持不變。

### `PktBatch`

`new` 預配置一批槽位，`with_capacity` 自訂容量；`drain` 與 `drain_prefix` 保留底層向量並清空元素；`retain` 原地保留符合條件的封包。批同時實作 `TunBatch`，因此 `alloc_one` 可直接從所屬池配置。

### `Ipv6View::parse`

解析定長 IPv6 標頭並校驗聲明負載長度。回傳的檢視借用封包的前綴，後續讀寫應儘早結束借用。

### `Ipv6View::should_keep`

依目的地址判斷是否保留。與獨立的 `should_keep(pkt, cfg)` 等價，後者只是解析加判斷的組合。

### `Ipv6View::flow_hash`

回傳流雜湊，用於選佇列與保持流親和。擴展標頭不會報錯，只是埠號部分按不可讀處理。

### `FlowKey`

GRO 與 mux 共用的流身分。`FlowKey::new(src, dst)` 以兩個 `u128` 位址建構只含位址對的鍵，`addr_hash` 回傳位址對的雜湊，供 mux 流快取分桶。欄位是內部實作，不屬於公開介面。

### `fill_l4_csum`

為定長 IPv6 的 TCP/UDP 封包補全檢驗和。只接受本 crate 能完整解碼的傳輸層標頭；其他協定或畸形封包回傳 `false`。

### `GroTable::coalesce`

原地聚合併回傳合併數量。`coalesce_with(batch, udp)` 控制是否合併 UDP；未協商 UDP 分段卸載的傳送路徑應傳 `false`。

### `gso_split` / `gso_split_with`

依描述元切分超級封包並追加到輸出批。預設使用 128/32 位元組預留；佇列承諾其他幾何時用 `gso_split_with`。

### `GSO_SEG_MAX`

單次 `gso_split` 展開的分段上限，固定為 2048。

### `wire_ready`

把批中所有帶 GSO 或待補檢驗和的封包改寫為可直接上線的普通封包。沒有卸載封包時開銷只有每封包一次描述元檢查。

### 檢驗和輔助函數

- `inet_csum(data, initial)`：把一段位元組按 RFC 1071 累加進呼叫方的 64 位初始和。
- `csum_fold(acc)`：把 64 位累加器摺疊成 16 位一補數和。
- `ipv6_pseudo_sum(src, dst, l4_len, proto)`：IPv6 偽首部的部分和。
- `compute_partial_csum(...)`：回傳卸載裝置可直接續算的檢驗和種子。

### 協定常數

`IPV6_HDR_LEN` 為 40；`PROTO_TCP`、`PROTO_UDP`、`PROTO_ICMPV6` 分別是 6、17、58，供組封包與解析判斷使用。

### 幾何與過濾輔助函數

- `block_byte(headroom, tailroom, mtu)`：回傳該幾何落入的池區塊位元組數，裝不下時回傳 `None`。
- `block_cap(headroom, tailroom, mtu)`：回傳該池區塊扣除頭尾預留後的負載容量，裝不下時回傳 `None`。
- `cfg_fits_block(headroom, tailroom, mtu)`：判斷收封包幾何能否裝進最大池區塊，已計入 IPv6 定長標頭。
- `max_block_byte()`：池區塊上限。
- `should_keep(pkt, cfg)`：解析並判斷一個封包是否應保留；`FilterCfg::strict()` 捨棄鏈路本機與組播目的地址。

### 測試封包建構器

`test-util` 特性匯出 `udp6`、`udp6_flow`、`tcp6` 與 `echo_swap`。它們產生檢驗和正確的封包，供測試、範例與基準套件重用，不進入發布建置。

## 相依

- [itun_trait](https://crates.io/crates/itun_trait)：封包與批的契約、`PktMeta` 與 `TunError`。
- [hio_buf](https://crates.io/crates/hio_buf)：頁對齊區塊池與尺寸分檔。
- [ihash](https://crates.io/crates/ihash)：流雜湊。

## 效能評測明細

${ ./bench/detail.md }
