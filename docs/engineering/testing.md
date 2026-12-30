# 测试、门禁与验证

## 1. 本地验证与仓库门禁

在 Windows x64 MSVC 环境安装[锁定的 Forge](../../forge-toolchain.toml)。工作树共用用户目录下的工具链，设置 `FORGE_HOME` 可指定安装位置。

```powershell
$env:FORGE_HOME = ./scripts/install-forge.ps1
./scripts/xtask.ps1 forge diagnose
```

直接运行 `forge` 命令时，在当前 PowerShell 会话中启用 Windows 目标并设置命令路径。通过 `xtask` 调用时由脚本配置。

```powershell
$env:FORGE_EXPERIMENTAL_WINDOWS = '1'
$env:PATH = "$env:FORGE_HOME\bin;$env:PATH"
```

| 命令 | 验证范围 |
| --- | --- |
| `./scripts/xtask.ps1 verify` | 格式、仓库门禁、Clippy、[Rust 测试套件](../../xtask/src/test_groups.rs)、查询基准和绑定检查。 |
| `./scripts/xtask.ps1 test-desktop --all` | 完整 NSH 界面测试。按需选择 `--headless`、`--integration` 或 `--windows-smoke`。 |
| `./scripts/xtask.ps1 check` | [仓库门禁](../../xtask/src/main.rs)。纯文档变更可用 `--docs-only`。 |
| `./scripts/xtask.ps1 ci-verify automation` | 仓库门禁、actionlint 和 zizmor。 |
| `./scripts/xtask.ps1 ci-verify rust-quality` | 工作区静态检查、工作流检查和 Rustdoc 零警告验证。 |
| `cargo deny check` | [许可证与依赖策略](../../deny.toml)。 |
| `./scripts/xtask.ps1 bench-query --check` | [内存与查询延迟预算](performance.md)。 |

### CI 范围与耗时

[CI](../../.github/workflows/ci.yml) 对面向 `main` 的 PR 在创建、更新提交或重新打开时运行。`main` 推送须命中工作流的路径过滤器。[变更分类](../../xtask/changes.ps1)再决定执行哪些检查。仅改界面测试时仍运行绑定检查和完整 UI 套件。

[耗时目标](../../xtask/ci-timing.ps1)为 PR 120 秒、main 180 秒。原生输入变化沿用分支目标，仅手动隔离共享缓存的 `cold` 全量运行采用 420 秒。超标发出告警，作业超时由执行上限控制。

首次运行从创建时计时，包含排队。重跑从本次尝试开始计时。汇总步骤报告当时耗时，运行结束后用 `./scripts/xtask.ps1 ci-timing RUN_ID` 复核总耗时。按 Finish 找到最后完成的作业，再对照 Queue 与 Run 区分调度等待和执行时间。Setup 已计入 Run，Windows 是各 Windows 作业的累计执行时间。

### 宿主与缓存

UI 测试共用一组调试宿主，字节码编译与绑定检查共用独立的描述程序。本地 NSH 构建记录和 CI 快照按[同一组输入](../../xtask/native-sources.ps1)判断宿主能否复用。

NSH 会遍历根清单中的路径依赖。[宿主锁文件](../../xtask/nsh.lock)之外的本地依赖由使用方在自己的包清单中声明。宿主依赖包的测试放在 [crates/tests](../../crates/tests)，由原包加载，避免测试改动使宿主缓存失效。包外嵌入的源码和资源通过 `CARGO_CAIRN_HOST_INPUT` 纳入指纹。

CI 单独缓存 UI 启动工具，仅在 UI 宿主快照缺失时恢复其专用编译缓存。字节码任务独立恢复自己的 Forge 缓存。

PR 命中可见的 UI 宿主快照时分两组运行 UI 文件，其余情况在同一台运行器上执行，避免重复编译。Headless 和 Win32 按可用核心并行。每个 Win32 文件使用独立桌面，集成测试和 Win32 测试按文件隔离 IPC。

Forge 缓存键包含编译器绝对路径。预装 stable 与锁定版本一致时，构建和预热共用 stable 目录。[发布链接](../../xtask/src/msvc_link.rs)向 LLD 传入相对路径，保留行号和同名 PDB 引用，便于跨目录复用产物。

PR 只读访问 Actions 快照（L1）和 R2（L2）。`main` 按工作负载发布快照，手动运行的 `read_only` 仅限制 R2 写入。主分支和发布标签通过 `forge-publish` 环境写入 R2。

[发布快照](../../.github/actions/save-forge-cache/snapshot.ps1)时，仅完整构建可按本次使用记录回收旧单元。部分构建可能遗漏其他任务仍需的依赖。同一缓存键前缀下，编译单元和依赖归档未变时复用已有快照。

从 `main` 运行 [Cache Warmup](../../.github/workflows/forge-warmup.yml)。`xtask cache warm` 负责构建和验证，工作流负责保存快照。

- `snapshot` 只读访问 R2。NSH 宿主检查原生程序与构建记录，其余工作负载须复用或新增编译单元。
- `remote` 直接验证 R2，须有远端命中或上传。

每日[清理 Actions 缓存](../../.github/scripts/cache_gc.py)时删除已关闭 PR 的条目，`main` 的 Forge L1 快照按工作负载保留最近两代。[R2 回收](../../xtask/src/cache.rs)按全桶用量触发，达到 8 GB 后从最早修改的 `forge/` 对象开始删除，目标为 7.5 GB。用 `./scripts/xtask.ps1 cache gc --remote --dry-run` 预览。

## 2. 测试分层与规则

| 层 | 适用对象 | 位置 |
| --- | --- | --- |
| 纯逻辑 | 值到值计算（AST、排序、预算、过滤、错误码） | `#[cfg(test)]` 模块 |
| 公开入口与协议 | crate 公开 API、内存/伪造端口协调与命名管道往返 | `src` 或 `crates/tests/` 或 `crates/*/tests/` |
| 属性与差分 | 解析无 panic、独立参考实现差分与 `NamePool` 不变量（默认 `PROPTEST_CASES=256`） | `crates/tests/` 或 `crates/*/tests/` |
| UI 与无障碍 | 控件行为、服务交互与 Win32 焦点 | [桌面验证](frontend.md) |
| 性能与真机 | `bench-query --check` 与权限/SCM/UAC/MSI/IME 实机验收 | `xtask` / `--ignored` / 手工 |

- 每项行为在最贴近用户的层级验证一次，断言外部可观察结果。跨模块观测使用 `#[cfg(test)]` 只读访问器。
- **回归与隔离**：修缺陷先复现红测，重复缺陷须同步溯源并固化回归；临时目录用 `tempfile`，异步测试统一设 30s 超时（虚拟时钟除外）。
- **变异测试**（不阻塞合入，全量经 [.github/workflows/mutants.yml](../../.github/workflows/mutants.yml) 手动触发）：

```powershell
New-Item -ItemType Directory -Force scratch | Out-Null
git diff origin/main --output=scratch/changes.diff
./scripts/xtask.ps1 mutants --in-diff scratch/changes.diff
```

## 二进制夹具偏移

测试夹具按以下外部格式偏移构造，与生产解析器共同受测试约束：

| 结构 | 偏移 |
| --- | --- |
| NTFS FILE 记录 | 签名 `0`、USA 偏移 `4`、USA 数 `6`、序列 `0x10`、首属性 `0x14`、标志 `0x16`、已用长度 `0x1C`、记录号 `0x2C`、USA 数组 `48`、扇区尾 `510` / `1022` |
| MFT 属性头 | 类型 `0`、长度 `4`、非驻留标志 `8`、值长度 `16`、值偏移 `20`、驻留值 `24`；非驻留 Runlist 偏移 `32`、分配大小 `40`、实际大小 `48`、Runlist `64` |
| 文件名属性 | 父 FRN `0`、创建时间 `8`、修改时间 `16`、标志 `56`、名称长度 `64`、命名空间 `65`、名称 `66` |
| NTFS 引导扇区 | OEM `3`、每扇区字节 `0x0B`、每簇扇区 `0x0D`、MFT LCN `0x30`、每 MFT 记录簇数 `0x40` |
| USN 记录 | 长度 `0`、主版本 `4`、FRN `8`、父 FRN `16`、时间戳 `32`、原因 `40`、属性 `52`、名称长度 `56`、名称偏移 `58`、名称 `60` |
| 媒体容器夹具 | MP4：`mvhd` timescale `12`/duration `16`，`tkhd` width `76`/height `80`，`mdhd` timescale `12`/duration `16`，`stts` entry_count `4`/sample_count `8`/sample_delta `12`，`hdlr` type `8`，`data` type `3`；BMP：header `14`/width `18`/height `22`；FLAC：sample rate `10–12`/total samples `14–17`；JPEG 使用 SOI/SOF0（`0xFFC0`）；PDF 用 `lopdf` 构造 |

## 3. 真机与权限验证清单

仅真机出现的差异（权限、SCM、UAC、DPI、真实 IME）走人工验证；提权脚本集中一次 UAC 并在结束时恢复服务与临时文件：

- **热键、托盘与自启**：`Ctrl+Alt+Space` 呼出/隐藏（被占用启动提示一次）；关闭到托盘工作集回落，退出客户端服务仍响应；`--autostart` 隐藏启动并可恢复查询。
- **权限与事务**：开启属性索引后用 `CairnCli "probe dimensions:<宽>x<高>"` 验 USN 增量重抽；提权运行 `forge test --locked --no-llvm-fallback -p cairn-service a_secure_write_replaces_only_restricted_contents_and_leaves_no_temporary` 验 `service.toml` ACL；独立目录验证安装/升级/卸载、应用内更新 UAC 与回收站批量操作。
- **中文 IME**（微软拼音、搜狗拼音、微信输入法，覆盖 `1.0×`–`2.0×` 与多屏）：长拼音选词零丢字/零重复、组字期 Backspace/方向/数字键稳定、候选窗贴光标不遮挡输入行、Shift/CapsLock 切换无乱码、已有中文前缀续输光标精确。

## 被忽略的测试

`#[ignore]` 仅用于默认验证环境无法提供前置条件的测试，增删须同步更新本表。

| 测试 | 忽略理由 | 运行方式与前条件 |
| --- | --- | --- |
| `cairn-service` `sync_engine::journal_reconciliation::tests::test_live_scan_reconciles_with_the_real_change_journal` | 需要启用 USN 日志的真实 NTFS 卷，并以管理员身份读取裸卷。 | 提权后执行 `forge test --locked --no-llvm-fallback -p cairn-service test_live_scan_reconciles_with_the_real_change_journal -- --ignored`；`C:` 必须已启用 USN 日志。 |
| `cairn-desktop` `os::tests::a_deleted_file_lists_and_restores_through_the_shell` | 手工验证删除/列举/还原均经 Shell 真实回收站。 | 手动运行 `forge test --locked --no-llvm-fallback -p cairn-desktop a_deleted_file_lists_and_restores_through_the_shell -- --ignored`，会触碰真实回收站中 `cairn-bin-round-trip.txt`。 |
| `cairn-desktop` `update::tests::the_update_manifest_reaches_the_release` | 需要访问 GitHub Release 的 `latest.json`。 | WinHTTP 传输、TLS 策略或代理配置变更后，执行 `forge test --locked --no-llvm-fallback -p cairn-desktop the_update_manifest_reaches_the_release -- --ignored` 验证实际请求。 |
| `cairn-setup` `platform::tests::staging_root_is_locked_to_administrators` | 需要管理员权限对安装包暂存目录写入 `SYSTEM` 与 `Administrators` 受保护 DACL。 | 提权后执行 `forge test --locked --no-llvm-fallback -p cairn-setup --features gui staging_root_is_locked_to_administrators -- --ignored`。 |
| `xtask` `package::tests::real_package_builds_msi_and_setup` | 需要 WiX 7、`mt.exe` 与 `CARGO_TARGET_DIR` 对应的发布二进制。 | 本地构建 release 资产后执行 `forge test --locked --no-llvm-fallback -p xtask --features package real_package_builds_msi_and_setup -- --ignored`。 |
