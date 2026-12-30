# 测试、门禁与验证

## 1. 本地验证与仓库门禁

| 命令 | 用途 |
| --- | --- |
| `./scripts/xtask.ps1 verify` | 检查格式、仓库门禁和 Clippy。全量验证与 CI 共用引擎和桌面测试、查询基准及绑定检查。 |
| `./scripts/xtask.ps1 test-desktop --all` | 运行完整桌面套件。单独验证可选 `--headless`、`--integration` 或 `--windows-smoke`。 |
| `./scripts/xtask.ps1 check` | 运行仓库门禁。`--fail-fast` 首错即停，`--docs-only` 用于纯文档变更。 |
| `forge doc --locked --no-llvm-fallback --workspace --all-features --no-deps` | `RUSTDOCFLAGS=-D warnings` 零警告。 |
| `cargo deny check` | 按 `x86_64-pc-windows-msvc` 校验许可证与漏洞（例外见 [deny.toml](../../deny.toml)）。 |
| `./scripts/xtask.ps1 bench-query --check` | 内存与查询延迟回归门禁（口径见 [performance.md](performance.md)）。 |

提交前执行 `check`。失败时按报告中的重跑命令定位，修改后再运行完整检查。门禁范围以[检查定义](../../xtask/src/main.rs)为准。调整协议、版本或忽略用例时，同步核对[错误码](ipc-security.md)、[版本来源](release.md)和本文的真机测试登记。

### CI 耗时验收

[计时目标](../../xtask/ci-timing.ps1)从工作流创建算起，计入排队。PR 为 120 秒，main 为 180 秒，只有手动隔离共享缓存的 `cold` 全量验证采用 420 秒。原生输入变化沿用对应分支的目标。汇总作业对超标发出告警，作业执行上限独立控制超时。手动运行的 `read_only` 限制 R2 写入，保留 main 的 GitHub 快照发布。

用 `./scripts/xtask.ps1 ci-timing RUN_ID` 复核含收尾的墙钟。缺少目标记录的历史运行可指定 `warm` 或 `cold`。按 Finish 定位最后完成的作业。Queue 是获得 Runner 前的等待，Setup 已计入 Run，Windows 是对应作业的累计执行时间。

### Forge 构建与验证

Windows x64 MSVC 环境使用 [forge-toolchain.toml](../../forge-toolchain.toml) 锁定的发行包。各工作树共用 `FORGE_HOME`，默认安装到用户目录 `~/.local/share/cairn/tools`。CI 使用运行器指定的目录。

```powershell
$env:FORGE_HOME = ./scripts/install-forge.ps1
./scripts/xtask.ps1 forge diagnose
./scripts/xtask.ps1 ci-verify --help
./scripts/xtask.ps1 ci-release --smoke
```

[CI](../../.github/workflows/ci.yml) 与本地共用 `ci-verify` 入口。[变更分类](../../xtask/changes.ps1) 在分配 Windows runner 前选择检查范围。界面测试变更保留绑定和完整 UI 测试，共享输入或未知路径执行全量验证。PR 可复用宿主时，各套件按文件名排序后轮流分配到分片。main 和冷态作业在同一台机器上构建并运行三个宿主。

UI 测试联合构建调试用描述程序和两个宿主。字节码与绑定检查共用独立的描述程序。本地 NSH 构建记录和 CI 快照共用[宿主输入](../../xtask/native-sources.ps1)。NSH 会遍历工作区根清单声明的路径。宿主依赖的 Rust 测试放在 [crates/tests](../../crates/tests)，由原包的测试入口加载，保留模块可见性和测试名称。宿主锁文件之外的路径依赖由使用它的包声明。包外嵌入的源码和资源通过 `CARGO_CAIRN_HOST_INPUT` 参与 NSH 的构建指纹。恢复 UI 宿主后，工具快照只保存启动工具，宿主重建使用独立的临时存储。

Headless 和 Win32 各自按可用核心数并行执行。每个 Win32 测试文件使用独立桌面，集成测试和 Win32 测试按文件隔离 IPC。

Clippy、Rustdoc 覆盖整个工作区，与 NSH 字节码和绑定检查并行。查询基准复用优化构建。桌面原生测试包含安装预览，正式安装器单独构建。[清单对拍](../../scripts/forge-validation.ps1) 由 Nextest 独立枚举同一批链接产物，按二进制标识与用例名逐项核对 Forge JUnit。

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
