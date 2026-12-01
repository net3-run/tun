# 005 实现 `itun_hot` 免重授权动态库热更新监督框架

目标包: `itun_hot`
目标文件: `itun_hot/src/{lib.rs, error.rs, scan.rs, marker.rs, run.rs}`, `itun_hot/tests/main.rs`
前置依赖: `003`

## 一、背景与动机

为了在自动升级虚拟网卡与上层网络内核时不替换提权宿主二进制（避免用户每次升级重新输入 sudo / UAC 密码），采用方案 A（极薄提权宿主监督进程 + 版本化胖核心 `cdylib`）。本包负责扫描一个或多个动态库目录，基于平台后缀编译期剥离与 `sver` 解析降序选出最高版本试启动；若加载失败、初始化报错或启动期崩溃（含 `panic = "immediate-abort"`），立即删除损坏版本并顺延下一版本；一旦启动就绪，后台异步清理所有目录中更低版本的旧动态库。

## 二、核心设计与规范要求

1. 编译期后缀常量与名称解析（`scan.rs`）：
   - 用 `#[cfg]` 在编译期固化平台后缀常量 `pub const LIB_EXT: &str`：
     - `#[cfg(target_os = "linux")] pub const LIB_EXT: &str = ".so";`
     - `#[cfg(target_os = "macos")] pub const LIB_EXT: &str = ".dylib";`
     - `#[cfg(target_os = "windows")] pub const LIB_EXT: &str = ".dll";`
   - 提供纯 `const fn strip_lib_ext(name: &str) -> Option<&str>`：在编译期/运行时无分配剥离 `LIB_EXT` 后缀。
   - 文件名格式 `<name>-<sver><ext>`（例如 `itun_core-0.2.1.so`、`itun_core-0.2.1.dll`）：`parse_lib_name(prefix: &str, file_name: &str) -> Option<sver::Ver>` 先调用 `strip_lib_ext`，校验 `<prefix>-` 前缀后，剩余部分交给 `sver::Ver::try_parse` 解析。
   - `scan_dir_li(prefix: &str, dir_li: &[PathBuf]) -> Vec<LibEntry>`：扫描所有目录，按 `(ver 降序, dir_idx 升序)` 排序并对重复版本号去重（多目录同版本时先出现的目录优先）。
2. 崩溃标记（`marker.rs`）：
   - `CrashMarker`：在 `state_dir` 维护状态文件，启动候选版 `V` 前写入 `trying:<V>` 并 `sync_all()`；收到 `READY` 后清除标记。若上次残留 `trying:<V>`（极端情况下宿主本身也被重启），下次启动优先将未确认就绪的 `<V>` 视为损坏并删除。
3. 方案 A 进程监督与试启动回退（`run.rs`）：
   - `HotCfg`：`lib_prefix: String`、`dir_li: Vec<PathBuf>`、`state_dir: PathBuf`、`ready_timeout: Duration`、`arg_li: Vec<u8>`、`tun_fd_li: Vec<i32>`（Unix 可选继承 fd）。
   - Unix 实现（`libc::fork` + `pipe` 就绪通道 + `waitpid`）：
     - 父进程创建就绪 `pipe` 并 `fork`；子进程使用 `libloading::Library::new` 加载候选库，查找 `itun_abi::ENTRY_SYM`，构造 `HostCtx`（`ready_fn` 向 `pipe` 写入 `1u8`）并调用入口。
     - 若子进程在发出 `READY` 前退出、返回非 `ExitCode::Ok`/`Reload` 状态码或因 `abort`/段错误被信号终止，父进程立即关闭 pipe、回收子进程并删除该候选动态库文件，随即尝试列表中的下一个版本。
     - 若 `ExitCode::Reload` 触发，重新执行 `scan_dir_li` 并平滑切换。
   - Windows 实现（`std::process::Command` worker 自重启模式）：
     - 提供 `maybe_run_worker() -> Option<i32>`：当进程以约定环境变量 `ITUN_HOT_WORKER_LIB` 启动时，直接加载指定 `.dll` 并通过 stdout/匿名管道发送就绪字节后调用 `itun_core_entry_v1`。
     - 父监督进程通过 `Command::new(current_exe)` 拉起 worker 子进程；若 worker 在 `READY` 前异常退出，由于子进程已终止、Windows 内核自动释放 `.dll` 文件锁，父进程直接删除该 `.dll` 并继续尝试次高版本。
4. 旧版本后台异步清理：
   - 当版本 `V` 发出 `READY` 信号后，清除崩溃标记，并利用 `hio`（`hio::Runtime` / `spawn_blocking` 或异步文件任务）在后台异步遍历全部 `dir_li`，删除所有解析版本 `< V` 的旧版本文件。
5. 不做任何加密签名校验（按需求避免过度设计）。

## 三、相对参考路径

- `./skill/rust.md`
- `../../io/hio/hio/src/fs.rs`
- `../../io/hio/hio/src/watch.rs`

## 四、验收标准与执行命令

1. `itun_hot/tests/main.rs` 验证：
   - `strip_lib_ext` 与 `parse_lib_name`（含编译期 `const` 断言、`sver` 数值序 `0.10.0 > 0.2.0`、多目录同版本优先序、无效文件名过滤）。
   - 编译或加载真实小型测试 `cdylib` 夹具（在 `tests/` 内按当前平台构建或使用 Rust/C 编译出临时共享库：`0.9.0` 旧版、`1.0.0` 正常版、`2.0.0` 初始化返回 `ErrInit`、`3.0.0` 启动期触发 `abort` 崩溃），验证监督器自动淘汰并删除 `3.0.0` 与 `2.0.0`，成功运行 `1.0.0` 并异步删除 `0.9.0`。
2. `./sh/clippy.sh -p itun_hot` 零警告通过。
3. `./test.sh -p itun_hot` 全部通过。
