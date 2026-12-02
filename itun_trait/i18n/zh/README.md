# itun_trait

纯 IPv6 虚拟网卡的数据面与控制面契约层。

平台后端、包处理引擎和上层虚拟网络都只依赖这里定义的类型与特征，因此每一层只需实现一次，不必知道底层是 Linux TUN、macOS `utun`、Wintun 还是内存模拟设备。

本 crate 不持有设备、缓冲区或运行时，也不规定虚拟网络如何寻址对端。

所有异步方法返回裸 `impl Future`，带显式 `use<..>` 捕获列表，没有 `dyn`、装箱 future 或 `Send` 约束：运行时按线程独占核心，future 可以整段持有 `!Send` 借用。

## 核心能力

### 零拷贝包与批

`TunPkt` 在负载前后各保留一段可写空间：封装头、AEAD nonce 与认证标签都在原地读写，负载字节不搬移。

`TunBatch` 按到达顺序携带包，并复用底层向量；发送路径直接调用 `alloc_one` 从批所属的池分配，不接触池本身。

### 异步队列

`TunQueue` 提供批量收发。接收追加到调用方传入的批并返回本次新增数量，`Ok(0)` 表示当前无包；取消接收 future 必须让批保持原样，因为运行时会把它与停机信号竞速。

发送返回设备真正消费的前导条目数，剩余条目留到下一轮。后端可以合并同流包，因此该数量可能小于传入包数。发送失败可能已经部分消费，调用方只能丢弃整批，不能重试，避免重复上线。

### 控制面

`TunCtl` 是设备核上的同步句柄，`CtlSink` 是任意核可持有的异步提交口，`CtlCmd` 是两者共用的指令集：增删地址、增删路由、整表同步与调整 MTU。

- 一个地址只保留一种前缀；删除按地址身份生效，条目已不存在视为成功。
- 一个受管目的前缀只保留一条路由；删除按身份生效，已不存在同样视为成功。
- 系统自行建立的行不会被快照派生删除带走；普通增删也不改写系统行。
- `sync_addr_li` 与 `sync_route_li` 是整机对账：按地址或目的前缀比较，只下发差异。同一地址重复出现时最后一个拼写胜出；换前缀是一次删除加一次添加。
- 路由比较两侧都经过 `norm_route`。默认实现把目的前缀掩到网络地址，并把未指定首选源折成 `None`；Linux 另外把 metric `0` 折成内核默认优先级 `1024`，所以 Linux 上的 `metric: 0` 表示默认优先级，不是通配。实现必须幂等，并让 `add_route`、`del_route`、`route_li` 使用同一形态。

### 控制面快照

`CtlCache` 保存一台设备已安装的地址与路由，使 `TunCtl::addr_li` 与 `TunCtl::route_li` 不必每次读内核。

它只维护快照与身份规则，系统调用、errno 幂等和各平台的归一化形态留在后端：

- 一个地址只保留一种前缀；删除按地址身份生效，清掉该地址的所有前缀形态。
- 默认一个目的前缀只保留一条路由；Linux 的受管路由按目的前缀加 metric 区分，macOS、Windows 与模拟设备按目的前缀去重。
- 用内核整表覆盖时只去掉完全重复项，因此内核中同目的多条 metric 的路由仍可见，直到后端删掉旧行。
- 地址删除后，钉住它的路由只清空首选源，行本身保留。

### 虚拟网络生命周期

`Vnet` 规定挂载、收包、发包轮询与卸载四个阶段。控制句柄按调用传入而非保存在网络里，网络因此不能持有超过设备寿命的句柄。

`VnetSpec` 声明的头部预留、尾部预留与 MTU 只能小于等于 `TunCfg` 的配置值。收包缓冲的几何由设备决定；`run_pinned` 会在打开设备前拒绝更宽的声明，`serve_local` 没有 `TunCfg` 可比较，由调用方负责。

### 包描述与地址类型

`PktMeta` 固定不超过 16 字节，携带流哈希、`NetId`、GSO 段大小、校验和位置与状态。GSO 包分三种状态：无卸载且校验和完整、无卸载但校验和待补、带分段卸载；带卸载时校验和槽位由卸载类型推导，`needs_csum` 不再是权威。

`Ipv6Cidr` 保留构造时的主机位，因为地址声明要原样送到内核；只有 `network` 与 `Ipv6Route::masked` 把掩码后的网络当作身份。`is_claimable` 只检查地址，拒绝链路本地、组播、回环与未指定地址；前缀长度由调用方判断，后端对这些声明统一返回 `NotSupported`。

`Ipv6Route` 的 `pref_src` 在 Linux、macOS 上生效，Windows 的前转行没有该字段，只参与缓存差异；`metric` 在 Linux、Windows 上生效，macOS 路由报文没有该字段，同样只参与缓存差异。

`TunCfg` 的默认值已可直接打开一个单队列 IPv6 网卡：MTU 1500、头部预留 128 字节、尾部预留 32 字节、过滤链路本地与组播噪声、启用 `vnet_hdr`。名字限制为 15 字节以内的字母、数字、`_`、`-`、`.`，且不能以点或空格结尾。

## 最小实现

实现一个只清空收包批的网络，并在挂载时声明一个地址：

```rust
use itun_trait::{CtlSink, Result, TunBatch, Vnet};

struct Drop;

impl<B: TunBatch, C: CtlSink> Vnet<B, C> for Drop {
  async fn on_attach(&mut self, ctl: &C) -> Result<()> {
    // 挂载时写入虚拟 IPv6 地址；失败会终止本次运行。
    ctl.add_addr("2001:db8::1/64".parse()?).await
  }

  async fn on_tun_rx(&mut self, batch: &mut B, _ctl: &C) -> Result<()> {
    // 批会复用，网络若要保留包必须自行复制出去。
    batch.clear();
    Ok(())
  }

  async fn poll_tun_tx(&mut self, _batch: &mut B, _ctl: &C) -> Result<usize> {
    // 没有待发包时返回 0，发送路径等到下一次设备事件再轮询。
    Ok(0)
  }
}
```

## 接口

### `Vnet`

网络生命周期的唯一入口。`on_attach` 与 `on_detach` 默认成功；`on_tun_rx` 与 `poll_tun_tx` 必须实现。运行时会并发轮询收包与 `poll_tun_tx`，收包先完成时丢弃发包 future，因此网络可以提前把包放进批，但已放进批的每个包都必须能单独发送。

### `VnetSpec`

声明网络需要的头部预留、尾部预留与最大包长。默认值与 `TunCfg` 一致。

### `TunQueue`

设备队列。`recv_batch` 只允许在包等待阶段被取消；`send_batch` 不保证取消安全，只在拆设备时丢弃。

### `TunCtl`

同步控制句柄。`apply_cmd` 把 `CtlCmd` 分派到具体方法；`sync_addr_li` 与 `sync_route_li` 提供最小差异对账；`norm_route` 定义设备保存路由的形态。

### `CtlSink`

异步控制提交口。`submit` 提交一条指令并在设备应用后完成；其余方法是对 `TunCtl` 同名操作的快捷封装。整表同步同样是对账整台设备，多网络共享一台设备时应逐条增删。

### `CtlCache`

后端共用的地址与路由快照。`addr_li` / `route_li` 返回排序去重后的只读列表；`replace_addr_li` / `replace_route_li` 用内核整表覆盖；`record_addr` / `forget_addr` 按地址身份维护一份前缀，`addr` 取该地址的第一个形状，`contains_addr` 判断精确形状是否存在；`record_route` / `forget_route` 按目的前缀维护一条路由，`record_route_at` / `forget_route_at` 供 Linux 按目的前缀加 metric 维护；`route_other_metric` 查找同目的、其他 metric 的旧行；`clear_pref_src` 在地址删除后清空钉住路由的首选源。系统调用与 errno 处理不在本类型内。

### `CtlCmd`

控制指令枚举：`SetMtu`、`AddAddr`、`DelAddr`、`SyncAddrList`、`AddRoute`、`DelRoute`、`SyncRouteList`。

### `TunPkt`

单包的头尾原地编辑接口。每次操作要么成功，要么保持包不变：预留不足时返回 `false` 或 `None`，不会截断负载。

### `TunBatch`

有序批容器：`push`、`pop`、`slice`、`slice_mut`、`drop_front`、`clear`、`alloc_one`。`drop_front` 用于移除设备已接收的前导包。

### `TunCfg`

设备配置。`validate` 在打开前检查最小 MTU、队列数非零与接口名合法性；平台仍可能拒绝本类型接受的值，由具体后端报告。

### `Ipv6Cidr`

地址加前缀长度。支持 `FromStr`：裸地址解析为 `/128`，`addr/prefix` 解析为对应前缀；前缀超过 128 返回 `InvalidCidr`。`is_claimable` 判断地址是否可声明。

### `Ipv6Route`

目的前缀、首选源与 metric。`masked` 把目的掩到网络地址，并把未指定首选源折成 `None`。

### `NetId`

虚拟网络标识，随包进入 `PktMeta`，供分流器在不重复解析负载的情况下区分网络。

### `TunError`

契约统一错误。后端把操作系统失败映射为 `PermissionDenied`、`AlreadyExists`、`NotFound`、`NotSupported`、`Closed` 等语义变体；无法归类的错误保留为 `Io`。
