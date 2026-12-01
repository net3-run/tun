# itun_win

Windows Wintun 共享内存环与 IP Helper 控制后端。

动态加载 `wintun.dll`，把读取事件接入 `hio` 的 IOCP 等待包机制，并在共享环与池包之间完成一次必要的复制。

控制面按接口 LUID 调用 IP Helper，配置 MTU、关闭重复地址检测，并管理 IPv6 地址与路由。

端到端吞吐、延迟与竞品对比见 [itun 的性能评测](https://atomgit.com/net3/tun/blob/main/itun/i18n/zh/README.md#性能评测)。

## 核心能力

### 动态绑定 Wintun

`Wintun` 在首次使用时加载库并解析全部入口点，热路径只调用函数指针。

默认加载顺序：

1. 环境变量 `ITUN_WINTUN_DLL` 指定的路径。
2. 可执行文件同目录的 `wintun.dll`。
3. 系统默认搜索顺序。

前两步先执行，是为了避免恶意 `PATH` 项通过裸文件名劫持 DLL；需要完全避免默认搜索时，部署应设置环境变量或把 DLL 放在可执行文件旁。

同名适配器已存在时直接打开，否则创建；适配器 GUID 由名字派生，重启后身份保持稳定。

Wintun 每个适配器只有一对共享环，因此无论 `queue_cnt` 配置多少都只打开一条队列，多核由上层按流哈希扇出。一个适配器只允许一个会话，同名适配器被另一个进程打开时返回 `AlreadyExists`。

### 收包

`WinTunQueue` 从接收环取包，解析并过滤 IPv6 后复制到池包，然后立即释放环槽位。

环空时把会话的 read-wait 事件交给 `hio` 的 IOCP 等待包桥接，不占用轮询线程。同步事件不会报告挂断或错误，所以等待带 1 秒上限；下一次收包会把消失的适配器转成 `ERROR_HANDLE_EOF`，不会永久挂起。

单次收包最多处理 64 轮，避免过滤风暴占住整颗核心；只有本轮还没拿到包时才等待，已拿到包则立即返回给调用方。

### 发包

Wintun 没有分段或校验和卸载，发送前先用 `wire_ready` 把 GSO 超级包拆成普通段并补全校验和。

随后为每个包预留发送环槽位、复制负载并提交：

- 环满时先让出执行权几次，给适配器线程时间排空。
- 仍满则保留剩余包到下一轮，返回已发送数量。
- 空负载包直接视为已消费。

失败时已提交的前导包保留在批外，调用方丢弃这些条目，避免重试造成重复。

### 控制面

`WinTunCtl` 按接口 LUID 寻址，适配器改名不会把命令重定向到另一块接口。

打开时把接口行设为：

- `DadTransmits = 0`，新建地址无需等待重复地址检测。
- 关闭路由通告与托管/有状态配置，避免系统注入隧道随后会删除的地址。
- `NlMtu` 使用配置值。

地址与路由快照在打开时从内核播种，因此重开设备仍保持幂等：

- 添加地址时若已存在但前缀不同，读取现有行使之更新为新前缀。
- 删除不存在的地址视为成功。
- 路由按接口、目的前缀与下一跳寻址；只安装并删除 `MIB_IPPROTO_NETMGMT` 的 on-link 行。
- 删除路由只下发快照记录过的目的前缀，避免误删 `open` 之后由其他进程建立的行。
- 系统为接口地址自动建立的行不会被改写或删除。
- Windows 前转行没有首选源字段，`pref_src` 只参与缓存差异；metric 在冲突行上会写回请求值。

## 使用

从默认搜索顺序打开：

```rust
use itun_win::{WinTunCtl, WinTunQueue};
use itun_trait::{TunCfg, TunCtl};

fn open(cfg: &TunCfg) -> Result<(WinTunCtl, Vec<WinTunQueue>), Box<dyn std::error::Error>> {
  let (mut ctl, queue_li) = itun_win::open(cfg)?;
  ctl.add_addr("fd00::1/64".parse()?)?;
  Ok((ctl, queue_li))
}
```

指定 DLL 路径：

```rust
use std::path::Path;

use itun_trait::TunCfg;

fn open_with_dll(cfg: &TunCfg, dll: &Path) -> Result<(), Box<dyn std::error::Error>> {
  // 路径不存在或库无法加载时返回 LibLoad。
  let (_ctl, _queue_li) = itun_win::open_with_dll(cfg, dll)?;
  Ok(())
}
```

收发包与其他后端一致：

```rust
use itun_pkt::{PktBatch, PktPool};
use itun_trait::TunQueue;
use itun_win::WinTunQueue;

async fn serve(queue: &mut WinTunQueue) -> itun_trait::Result<()> {
  let mut batch = PktBatch::new(PktPool::new());
  queue.recv_batch(&mut batch).await?;
  queue.send_batch(&mut batch).await?;
  Ok(())
}
```

## 权限与部署

创建或打开 Wintun 适配器、配置接口与 IP Helper 地址/路由都需要管理员权限。

`wintun.dll` 必须随程序部署；加载失败返回 `Error::LibLoad`，缺少入口点返回 `Error::Symbol`。权限不足时 Win32 状态映射为 `TunError::PermissionDenied`。

crate 不会自行提权，也不会卸载驱动包：Wintun 驱动是机器级共享资源，由部署方管理。

## 接口

### `itun_win::open`

从默认搜索顺序加载 Wintun，打开或创建适配器，启动会话并返回 `(WinTunCtl, Vec<WinTunQueue>)`。配置非法、几何装不进池块、库加载失败或 Win32 调用失败时返回错误。

### `itun_win::open_with_dll`

与 `open` 相同，但从显式路径加载 DLL；路径不可用时返回 `LibLoad`。

### `DLL_ENV`

覆盖 DLL 路径的环境变量名，值为 `ITUN_WINTUN_DLL`。

### `WinTunQueue`

实现 `TunQueue<Batch = PktBatch>`，`queue_idx` 恒为 0。收包复制进池包，发包拆包后写入共享环。

### `WinTunCtl`

实现 `TunCtl`，提供 `name`、`if_idx`、`mtu`、`set_mtu`、地址与路由增删和回读。MTU 不能高于打开值；删除已不存在的地址或路由视为成功。

## 依赖

- [itun_trait](https://crates.io/crates/itun_trait)：队列、控制面与地址类型。
- [itun_pkt](https://crates.io/crates/itun_pkt)：池、IPv6 解析与 `wire_ready` 分段。
- [hio](https://atomgit.com/net3/hio)：`watch` 特性提供的 IOCP 等待包桥接。
- [windows-sys](https://crates.io/crates/windows-sys)：Wintun 加载与 IP Helper 调用。
