# 003 定义 `itun_abi` 热更新极简稳定 C ABI 契约

目标包: `itun_abi`
目标文件: `itun_abi/src/{lib.rs, error.rs}`, `itun_abi/tests/main.rs`
前置依赖: 无

## 一、背景与动机

`itun` 采用「极薄提权宿主进程 + 胖单态化 `cdylib` 核心」热更新方案（方案 A）：宿主仅负责提权驻留与动态库版本调度，实际运行态（`hio` + `itun` + 下游虚拟网络）全部静态编译进同一个 `cdylib`（开启 `lto = "fat"`）。宿主与动态库只在启动和就绪握手时跨 C ABI 边界通信，数据包热路径 0 FFI 损耗、0 `dyn` 开销。

## 二、核心设计与规范要求

1. 定义编译期常量：
   - `pub const ABI_VER: u32 = 1;`
   - `pub const ENTRY_SYM: &[u8] = b"itun_core_entry_v1\0";`
   - `pub const ENTRY_SYM_NAME: &str = "itun_core_entry_v1";`
2. 定义 `#[repr(i32)]` 状态码枚举 `ExitCode`：
   - `Ok = 0`（正常退出）
   - `ErrInit = 1`（初始化失败，触发热更新删除本版本并回退次高版本）
   - `ErrFatal = 2`（运行期致命错误）
   - `Reload = 3`（请求重扫描并热切换版本）
   - `AbiMismatch = 4`（ABI 版本不匹配）
   - 提供 `from_i32(code: i32) -> Option<Self>` 与 `as_i32(self) -> i32`。
3. 定义回调与上下文结构体（全部 `#[repr(C)]`）：
   - `pub type ReadyFn = unsafe extern "C" fn(user_data: *mut core::ffi::c_void);`
   - `pub type LogFn = unsafe extern "C" fn(user_data: *mut core::ffi::c_void, level: u8, ptr: *const u8, len: usize);`
   - `#[repr(C)] pub struct HostCtx`:
     - `pub abi_ver: u32`
     - `pub flags: u32`
     - `pub user_data: *mut core::ffi::c_void`
     - `pub ready_fn: ReadyFn`
     - `pub log_fn: Option<LogFn>`
     - `pub tun_fd_ptr: *const i32`（可选，Unix 父进程预打开并传入子进程的 TUN fd 列表）
     - `pub tun_fd_cnt: u32`
     - `pub arg_ptr: *const u8`（可选，透传给核心动态库的配置字节）
     - `pub arg_len: usize`
   - `pub type CoreEntryFn = unsafe extern "C" fn(ctx: *const HostCtx) -> i32;`
   - 为 `HostCtx` 编写安全的 `invoke_ready(&self)`（或辅助函数 `notify_ready(ctx: &HostCtx)`）供动态库侧调用。
4. 添加编译期布局与大小/对齐断言（`const _: () = assert!(...);`）。
5. 严格遵守 `./skill/rust.md`，不得引入热路径同步原语，注释使用英文。

## 三、相对参考路径

- `./skill/rust.md`
- `../../io/hio/trait/src/lib.rs`

## 四、验收标准与执行命令

1. `itun_abi/tests/main.rs` 验证 `HostCtx` 布局、`ExitCode` 往返转换及模拟 C 入口函数与 `ready_fn` 回调握手。
2. `./sh/clippy.sh -p itun_abi` 零警告通过。
3. `./test.sh -p itun_abi` 全部通过。
