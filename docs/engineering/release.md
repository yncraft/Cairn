# Windows 打包与分发

## 1. 产物与构建

| 产物 | 说明 |
| --- | --- |
| `cairn.msi` | WiX v7 构建（v4 schema），安装 `Cairn.exe`、`CairnService.exe`、`CairnCli.exe`、`CairnWorker.exe`、`CairnUninstall.exe`，内嵌 `CairnInstallGuard.exe`（拒绝 Program Files 外路径）与 `cairn.ico`。 |
| `CairnSetup.exe` | NSH 单文件安装器，尾部追加 `cairn.msi` 载荷，负责路径、进度与提权启动。 |
| `SHA256SUMS.txt` | Windows 安装器与 MSI 的 SHA-256 校验清单。 |
| `latest.json` / `latest.json.sig` | NSH 更新清单及其签名。Windows 条目直接指向 `CairnSetup.exe`。 |
| `io.github.zyyyyynnn.cairn-<build>.nshpkg` | [OTA 发布](../../.github/workflows/ota.yml)时上传的同版本界面更新包。 |

[完整发布](../../.github/workflows/release.yml)上传安装器、MSI、校验清单和签名更新清单。修订当前版本说明时，从 `main` 运行该工作流并选择 `refresh`。签名前验证原清单和已发布安装器，保留高于内置 build 的 OTA 更新。

```powershell
./scripts/xtask.ps1 ci-release --smoke
```

将匹配 [`scripts/nsh-version.ps1`](../../scripts/nsh-version.ps1) 的 NSH CLI 加入 `PATH`。[打包入口](../../xtask/src/package.rs) 默认输出到 `dist/`，失败时保留上次成功的产物。`CAIRN_MSI_COMPRESSION` 可指定压缩级别。

## 2. 安装模式与更新

- **每机器安装**：`CairnSetup.exe` 声明 `requireAdministrator`，MSI 注册 `CairnService`（LocalSystem），`%ProgramData%\Cairn` 与暂存目录 `%ProgramData%\CairnSetup` 均施加仅 SYSTEM / Administrators 的受保护 DACL（无法加固时 release 拒绝继续）。
- **清理规则**：卸载移除服务、IPC、程序目录、机器数据与全部本地用户数据（占用中目录由退出后延迟清理）；升级安装清理旧 `%APPDATA%\Cairn\settings.toml` 与 `%LOCALAPPDATA%\Cairn\logs\`，保留 `%LOCALAPPDATA%\Cairn\updates\`。
- **应用内更新**：以签名清单 `latest.json` 为唯一分发源；`nsh/updater` 仅向同版本宿主提供 OTA，跨版本升级使用完整安装包。完整包校验清单 SHA-256/大小后交 `CairnSetup.exe` 提权静默安装（`/expected-sha256` 复核），保留 service 停启、MSI 升级、注册表清理与安装守卫。原生安装执行器固定为 `CairnSetup.exe`（perMachine MSI）；NSH archive 替换仅适用于可写安装布局。OTA 包由 `cairn-host` 启动时试运行，首启失败自动回滚，下发受 `minRuntime` 与 nshm `requires` 约束。

### 密钥与 OTA 发布

- 发布负责人应加密离线备份签名材料，登记保管位置、恢复人和到期日。`root.secret` 只用于离线签发 OTA 证书。当前证书于 2027-12-19 到期，提前 60 天演练恢复与续签。
- 迁移前，用 `NSH_UPDATE_KEY` 试签本地清单，用 `NSH_RELEASE_KEY` 和 `NSH_RELEASE_CERT` 试签界面包，分别按已发布标签中的[公钥和信任根](../../crates/cairn-shared/identity.rs)验签。复制到 `release` 环境后复验。确认旧标签重跑对仓库级密钥的依赖已解除，再经批准删除仓库级副本。
- OTA 发布密钥遗失时，用原根为新密钥签发证书。根私钥遗失时，通过仍受信任的完整更新交付新根。清单密钥轮换前，用原密钥签发包含新公钥的过渡版本。错过过渡版本的用户和原密钥失效后仍使用旧公钥的用户，需要从可信渠道手动安装。
- 从 `main` 运行 OTA，默认发布触发时的提交。指定 `source_ref` 时，提交须属于触发时的 `main` 历史。
- OTA 与完整发布按目标标签串行执行，共用 `release` 环境。OTA 沿用已发布的原生代码、扩展和宿主依赖，build 须高于内置与已发布的包。发布后将 build 写回默认分支的 `desktop/nsh.json`。
- 搜索应用的原生接口变更后，用 `nsh compat record desktop/ext/<模块名>` 更新对应的 API 记录。签包前复用绑定检查，核对 TSX 调用与实际宿主声明。

## 3. 发布门禁与自动化工作流

`main` 上的 `CHANGELOG.md` 或 `desktop/nsh.json` 变更由 CI 调用[发布协调器](../../.github/workflows/release-coordinator.yml)。涉及原生输入时，CI 先完成[验证](testing.md)与缓存发布。协调器更新发布 PR 前核对主分支上这两个文件，跳过过期计划。注解标签指向触发协调的提交。

手动发布从 `main` 调度。标签提交负责构建和打包，独立签名作业使用工作流触发提交的工具，按目标版本的应用身份签署安装包清单。

### 构建与缓存

MSVC 发布程序保留行号和同名 PDB 引用。C 与 C++ 编译共用路径映射。[发布链接入口](../../xtask/src/msvc_link.rs) 以构建目录为工作目录，向 LLD 传入相对路径，使 Forge 能跨目录复用程序及其符号。

[CI](../../.github/workflows/ci.yml) 与标签发布共用[程序构建入口](../../.github/actions/release-programs/action.yml)。打包只接收同次运行的程序。CI 由桌面构建机直接验证安装包，引擎上传后可独立执行基准。安装工具和引擎程序在运行器临时目录准备，避免 Forge 将编译目录中的外部写入判作过程宏副作用。

[统一入口](../../scripts/xtask.ps1) 用本地 Forge store 引导 xtask。业务构建复用该 store，在启用 R2 时为同步传输预留并发容量，显式并发设置优先。Forge 缓存键包含编译器绝对路径，预装 stable 与锁定版本一致时，构建和预热均使用 stable 目录。

PR 只读访问 Actions 缓存（L1）和 R2（L2）。主分支按工作负载发布 L1，完整构建只保留本次使用的单元。回收后编译单元与依赖归档相同的快照直接复用。主分支和发布标签通过受保护环境写入 R2。

- `cache warm <workload> --target snapshot` 刷新 L1，R2 保持只读。桌面发布与工作区检查共用字节码产物。独立预热时复用字节码宿主，缺失时在隔离的 store 中构建。UI 与字节码宿主核验原生程序及构建记录，其余工作负载以复用或新增的编译单元验收。
- `--target remote` 使用干净的运行器直接验证 R2，必须有远端命中或上传。用 `cache configure` 检查访问权限，`cache status` 查看用量。

每日维护任务负责删除。全桶达到 8 GB 时，按最后修改时间从早到晚回收 `forge/` 对象，目标为 7.5 GB；同时清理已关闭 PR 缓存，并将 `main` 各 L1 谱系收敛保留最近两代。用 `cache gc --remote --dry-run` 预览回收范围。

### 发布协调状态机

`release-coordinator.yml` 先以只读权限评估状态，仅写操作时 fail-closed 校验 `RELEASE_APP_CLIENT_ID` 与 `RELEASE_APP_PRIVATE_KEY`（私有单仓 GitHub App，最小权限 `Contents` + `Pull requests` 读写，短效令牌作业结束自动撤销）：

| 条件 | 动作 |
| --- | --- |
| `## Unreleased` 非空 | 协调器递增 `desktop/nsh.json` 的补丁版本与 build，切分发布节，在 `release/prepare` 分支维护发版 PR。 |
| `## Unreleased` 为空且 Tag 不存在 | 校验 `CHANGELOG.md` 存在对应发布节后创建并推送注解 Tag，触发 `release.yml`。 |
| `## Unreleased` 为空且 Tag 已存在 | 空操作成功退出。 |

## 4. 版本与兼容性

- 产品版本单调递增。发布标签采用 `vMAJOR.MINOR.PATCH`，打包前校验标签与产品版本一致。
- MSI `ProductVersion` 仅接受数字三段式（无前导零且符合 `xtask::versioning` 上限）。

### 4.1 版本登记

| 标识 | 单一来源 | 递增规则与消费方 |
| --- | --- | --- |
| 产品版本 | `desktop/nsh.json` 的 `version` | Windows 资源、安装包、更新器与发布标签使用同一产品版本。发布程序在构建时嵌入版本，NSH 开发宿主从当前工作区读取。私有包的 Cargo 身份独立于产品版本。 |
| NSH build 计数器 | `desktop/nsh.json` 的 `build` | 完整包与 OTA 包共享递增计数器。发版协调器取 `max(当前值, 已发布 package build) + 1`。 |
| 更新签名公钥与包 roots | `crates/cairn-shared/identity.rs` | 与 `desktop/nsh.json` 的 `updater` 块一致（`xtask check` parity 门禁）。 |
| `PROTOCOL_VERSION` | `crates/cairn-protocol/src/message.rs` | wire 布局或消息语义变化时递增；帧头与 `Hello` 校验，`codec::wire_layout` 锁字节。递增须走完整发布。 |
| `INDEX_MAGIC` / `INDEX_VERSION` | `crates/cairn-core/src/index_file.rs` | 索引快照格式变更时递增，旧快照视作不兼容。 |
| `CONTENT_BACKFILL_SCHEMA` | `crates/cairn-service/src/sync_engine/content_pipeline/mod.rs` | 回填标记结构变更时递增，旧标记丢弃重建。 |
| 文件夹文档种子 | `crates/cairn-service/src/sync_engine/content_pipeline/mod.rs`（魔数与 schema） | 结构变更递增 schema；启动由 `crates/cairn-service/src/sync_engine/content_pipeline/status.rs` 校验，不匹配即重建。 |
| installer payload | `crates/cairn-setup/src/payload.rs` | 无版本，与同次构建配套。 |
| MSI 升级码 | `crates/cairn-setup/src/lib.rs` | 固定不变，用于升级识别。 |
| MSI 产品码 | WiX 每构建生成 | 无常量，区分同版本不同构建。 |
| WiX Toolset | `scripts/install-wix.ps1` | CI 固定 WiX 和 Util 的相同版本。`xtask check_wix` 校验稳定版 7.x 的最低版本和匹配的扩展。 |
| 服务端配置与客户端偏好 | 无版本；`crates/cairn-service/src/config.rs` 与 `desktop/src/preferences.ts` | 仅做向后兼容字段增补。 |
| `skills-lock.json` `version` | 外部技能锁工具生成 | 不参与运行时版本。 |
| Common Controls assembly version | `crates/cairn-setup-bin/installer.manifest` | Windows 程序集版本，不参与项目版本。 |

技术选型与供应链约束见 [architecture.md](architecture.md)。
