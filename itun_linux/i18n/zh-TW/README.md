# itun_linux

Linux 原生多佇列與卸載加速 TUN 後端。

透過 `IFF_MULTI_QUEUE` 為每顆核心綁定獨立佇列描述符，透過 `IFF_VNET_HDR` 在封頭的預留區原地讀寫 virtio 卸載頭，並透過原生 `AF_NETLINK` 管理 IPv6 位址與路由。

適合在 Linux 上建構每核獨占佇列、需要 GSO/GRO 卸載與低系統呼叫開銷的覆蓋網路或轉送程式。

## 效能評測

${ ./bench.md }

## 核心能力

### 裝置與佇列

`LinuxTun::open` 建立一塊 TUN 介面，回傳控制句柄與依配置數量開啟的佇列。第一條佇列負責建立介面並由核心分配名稱，其餘佇列附加到同一介面；佇列數上限為 256。

啟用 `vnet_hdr` 時，每條佇列在封頭預留區中讀寫 10 位元組 `virtio_net_hdr`，頭部預留必須至少 10 位元組。

裝置開啟時協商卸載能力：

- 請求 `TUN_F_CSUM`、`TUN_F_TSO6` 與 `TUN_F_USO6`。
- 舊核心拒絕 `TUN_F_USO6` 時回退為僅 TCP 卸載，裝置仍可正常開啟；`LinuxTunCtl::udp_gso` 報告 UDP 分段卸載是否可用。
- 關閉 `vnet_hdr` 時把裝置層卸載遮罩清零，避免持久介面沿用上一個行程的設定。

開啟時用 `RTM_NEWLINK` + `IFLA_GSO_MAX_SIZE` 把裝置聚合上限壓到「池塊 − 頭部預留 − 尾部預留」，避免接近 64 KiB 的聚合讀取後沒有載體。舊核心不接受該屬性時跳過，只損失極接近上限的一個聚合，不影響開啟。

### 收包

佇列描述符以 `O_NONBLOCK` 開啟。每次收包嘗試一次非阻塞讀取；空佇列把描述符交給 `hio` 的 `wait_raw_fd`，就緒後再讀取，不空轉輪詢。

啟用 `vnet_hdr` 時使用兩段 `readv`：第一段直接讀入封頭預留區，第二段接一個可重用的 64 KiB 溢位緩衝區。超過首個 iovec 的 GSO 超級封包只複製一次到能容納它的池塊，然後正常提交。

收到封包後：

- 解碼 virtio 頭，剝離 10 位元組框架；無法解析的框架直接丟棄。
- 帶 GSO 描述符的封包按佇列幾何拆成普通段，拆失敗時回滾已追加的段。
- `needs_csum` 的封包就地補全檢查和並清除標記。
- 依目的位址做鏈路本機／多播過濾，再計算流雜湊。

剛收到過封包的佇列會額外做幾次立即重試，再掛起等待，以減少每批一次的排程往復；閒置佇列在第一次空讀後就掛起。

沒有 `hio` 執行時期，佇列回傳 `NotSupported`，不會 panic。

### 發包

未啟用 `vnet_hdr` 時，先用 `wire_ready` 把 GSO 與待補檢查和的封包改寫成可直接上線的普通封包。

啟用 `vnet_hdr` 時：

- 先剔除核心會拒絕的壞描述符，避免一個封包讓整輪寫入失敗。
- 批次內至少兩個封包時做同流合併，小段合成超級封包，由核心一次分段。
- UDP 合併只在 `TUN_F_USO6` 協商成功後啟用。
- 每封包用常駐的 10 位元組 scratch 頭做 `writev`，不修改原始封包。

傳送遇到 `EAGAIN` 時掛起等待寫就緒。短寫表示部分位元組已經上線，該封包隨錯誤一起丟棄，不會重試。

### 控制面

`LinuxTunCtl` 透過原生 `AF_NETLINK` 增刪 IPv6 位址與靜態路由，不調用 `ip` 或 `ifconfig`。

- 注入位址時啟用 `IFA_F_NODAD`，跳過重複位址偵測延遲。
- 位址與路由快照在開啟、介面啟停和前綴衝突時刷新；普通新增按核心確認記帳，刪除位址後重讀路由快照，因為核心會同時解開釘住路由的优选來源。
- 一個位址只保留一種前綴；同一位址的另一前綴會先刪後加，刪除會清掉釘住路由的优选來源。
- metric `0` 正規化為核心預設優先級 `1024`。
- 只刪除快照中記錄的路由；系統或其他行程建立的同目的路由不會被誤刪。
- 關閉卸載時清零裝置遮罩。

## 使用

```rust
use itun_linux::{LinuxTun, LinuxTunQueue};
use itun_pkt::{PktBatch, PktPool};
use itun_trait::{TunCfg, TunCtl, TunQueue};

fn open(cfg: &TunCfg) -> Result<(itun_linux::LinuxTunCtl, Vec<LinuxTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = LinuxTun::open(cfg)?;
  // 位址與路由要在介面處於 up 狀態後才生效。
  ctl.set_up(true)?;
  if !ctl.udp_gso() {
    // 核心未協商 UDP 分段卸載，傳送端不會合併 UDP 資料報。
  }
  Ok((ctl, queue_li))
}

async fn serve(queue: &mut LinuxTunQueue, batch: &mut PktBatch) -> itun_trait::Result<()> {
  // 每條佇列應綁定到自己的核心；這裡只演示單條佇列的收包呼叫。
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

控制面增刪位址與路由：

```rust
use itun_trait::{Ipv6Cidr, Ipv6Route, TunCtl};

fn configure(ctl: &mut impl TunCtl) -> itun_trait::Result<()> {
  let cidr: Ipv6Cidr = "fd00::1/64".parse()?;
  ctl.add_addr(cidr)?;
  // 优选來源必須是已在本介面宣告的位址。
  ctl.add_route(Ipv6Route::new("fd00:1::/64".parse()?, Some(cidr.addr()), 100))?;
  Ok(())
}
```

## 權限

開啟 `/dev/net/tun`、`TUNSETIFF`、修改介面 MTU 與旗標、透過 netlink 增刪位址和路由都需要 `CAP_NET_ADMIN`，通常以 root 執行。

權限不足時作業系統錯誤會映射為 `TunError::PermissionDenied`。crate 不會自行提權；需要提權或服務化時，可配合 `itun` 的 `hot` 特性使用 [elev](https://crates.io/crates/elev)。

## 介面

### `LinuxTun::open`

建立裝置並回傳 `(LinuxTunCtl, Vec<LinuxTunQueue>)`。設定非法、佇列數超過 256、頭部預留裝不下 virtio 頭、幾何超過池塊或作業系統呼叫失敗時回傳錯誤。

### `LinuxTunQueue`

實作 `TunQueue<Batch = PktBatch>`，提供 `queue_idx`、`recv_batch`、`send_batch`。佇列應各自綁定到獨立核心。

### `LinuxTunCtl::set_up`

用 `SIOCGIFFLAGS` / `SIOCSIFFLAGS` 只切換 `IFF_UP`，保留其他旗標，並刷新位址與路由快照。

### `LinuxTunCtl::udp_gso`

報告裝置是否接受 `TUN_F_USO6`。只有為真時，傳送端才合併 UDP 分段。

### `LinuxTunCtl` 的 `TunCtl` 實作

提供 `name`、`if_idx`、`mtu`、`set_mtu`、`add_addr`、`del_addr`、`addr_li`、`add_route`、`del_route`、`route_li`、`norm_route`。MTU 不能高於開啟值；位址與路由刪除按裝置身分匹配，已不存在視為成功。

## 相依

- [itun_trait](https://crates.io/crates/itun_trait)：佇列、控制面與位址型別。
- [itun_pkt](https://crates.io/crates/itun_pkt)：池、IPv6 解析、檢查和與 GRO/GSO。
- [hio](https://atomgit.com/net3/hio)：`watch` 特性提供的檔案描述符就緒等待。
- [libc](https://crates.io/crates/libc)：TUN ioctl 與 netlink 系統呼叫。

## 效能評測明細

${ ./bench/detail.md }
