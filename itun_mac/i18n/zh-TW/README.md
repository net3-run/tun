# itun_mac

macOS `utun` 批次向量收發與原生 BSD 控制後端。

透過 XNU 的 `recvmsg_x` / `sendmsg_x` 單次系統呼叫搬運最多 64 個資料包，並用兩段 `iovec` 把 4 位元組協定族頭與 IPv6 負載分開，接收路徑不搬移也不清零負載。

控制面直接使用 BSD `ioctl` 與 `PF_ROUTE` 路由報文，不啟動 `ifconfig` 或 `route` 行程。

## 效能評測

${ ./bench.md }

## 核心能力

### 批次收發

一條 `utun` 控制套接字就是一條佇列，無論配置的佇列數是多少；需要多核時由上層在單佇列上按流雜湊扇出。

`MacTunQueue` 在開啟時探測私有符號 `recvmsg_x` 與 `sendmsg_x`：

- 符號可用時，一次呼叫移動最多 64 個封包。
- 沙箱隱藏符號時，自動回退為每封包一次 `recvmsg` / `sendmsg`。

接收槽位預分配池封包，第二個 iovec 直接指向封包負載，第一個指向 4 位元組協定族 scratch 區。核心寫完後只提交實際長度，不複製、不清零。

發送時每個槽位恢復 IPv6 族標記，再用兩段 iovec 發送；一個接收輪次會覆蓋這些 scratch 槽，所以每次發送都重新寫入。

空佇列透過 `hio` 的 kqueue 就緒等待掛起；剛收到過封包的佇列先做幾次立即重試再掛起。沒有 `hio` 執行時回傳 `NotSupported`。

接收槽位能容納的幀長由池塊減去頭部與尾部預留決定，因此 `mtu_bound` 可能小於塊大小；超過界限的幀不會被接收。

### 控制面

`MacTunCtl` 管理介面啟停、MTU、IPv6 位址與路由：

- 介面標誌與 MTU 走 `SIOCGIFFLAGS` / `SIOCSIFMTU`。
- 位址走 `SIOCAIFADDR_IN6` / `SIOCDIFADDR_IN6`，新增時帶 `IN6_IFF_NODAD`。
- 路由走 `PF_ROUTE` 套接字上的 `RTM_ADD` / `RTM_DELETE`。

位址換前綴會先刪舊形狀再新增，因為 Darwin 接受二次 alias 但保留舊遮罩。刪除位址不會改寫核心路由行，只在快照中清掉釘住它的首選源：核心會保留該行並讓系統另選源位址，重寫反而可能把路由刪掉。

位址換前綴時，釘住它的路由會先被捕捉，位址裝回後重裝：

- 刪除失敗：快照改為無源形態。
- 刪除成功但重加帶源失敗：盡力重加一條無源路由，避免目的地黑洞；只有這次回退也失敗才從快照移除該條。

路由快照每個目的前綴只保留一條，因為路由套接字按目的地加遮罩匹配。新增遇到 `EEXIST` 表示已有路由擁有該前綴，但不保證是本句柄安裝的，因此不記入快照；刪除也只下發快照中記錄的目的地，避免誤刪宿主自己的路由。

## 使用

`utun` 由核心分配單元名，所以先開啟佇列拿到名字，再把名字、MTU 與佇列能承受的極限交給控制面：

```rust
use itun_mac::{MacTunCtl, MacTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(MacTunCtl, MacTunQueue), Box<dyn std::error::Error>> {
  let queue = MacTunQueue::open(cfg)?;
  // 控制面先套用 MTU 並把介面拉起來。
  let mut ctl = MacTunCtl::open(queue.name(), cfg.mtu, queue.mtu_bound())?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue))
}
```

收發封包與其他後端一致：

```rust
use itun_mac::MacTunQueue;
use itun_pkt::{PktBatch, PktPool};
use itun_trait::TunQueue;

async fn serve(queue: &mut MacTunQueue) -> itun_trait::Result<()> {
  let mut batch = PktBatch::new(PktPool::new());
  queue.recv_batch(&mut batch).await?;
  queue.send_batch(&mut batch).await?;
  Ok(())
}
```

## 權限

建立 `utun` 控制套接字、修改介面標誌與 MTU、增刪位址和路由都需要 root 權限。

權限不足時錯誤會映射為 `TunError::PermissionDenied`。crate 不會自行提權；需要以系統服務執行或提權時，可配合 `itun` 的 `hot` 特性使用 [elev](https://crates.io/crates/elev)。

## 介面

### `MacTunQueue::open`

依 `TunCfg` 開啟一條 `utun` 佇列。空名稱或 `utun` 讓核心分配單元，`utun<N>` 請求指定單元。配置無效、收包幾何裝不進池塊或套接字設定失敗時回傳錯誤；緩衝區調優失敗不影響開啟。

### `MacTunQueue::name`

回傳核心分配的介面名。

### `MacTunQueue::mtu_bound`

回傳目前池塊與預留下能接收的最大 MTU。控制面用它拒絕會在接收時被截斷的 MTU。

### `MacTunCtl::open`

開啟控制面、套用 MTU 並把介面拉起來。`max_mtu` 通常傳 `queue.mtu_bound()`；MTU 低於 IPv6 最小值回傳 `InvalidMtu`，高於上界回傳 `NoSpace`。

### `MacTunCtl` 的 `TunCtl` 實作

提供 `name`、`if_idx`、`mtu`、`set_mtu`、位址與路由增刪和回讀。位址與路由的刪除都是冪等的；路由按目的地匹配。

## 相依

- [itun_trait](https://crates.io/crates/itun_trait)：佇列、控制面與位址類型。
- [itun_pkt](https://crates.io/crates/itun_pkt)：池、IPv6 解析、校驗和與分段。
- [hio](https://atomgit.com/net3/hio)：`watch` 特性提供的 kqueue 就緒等待。
- [libc](https://crates.io/crates/libc)：Darwin 控制套接字、ioctl 與路由報文。

## 效能評測明細

${ ./bench/detail.md }
