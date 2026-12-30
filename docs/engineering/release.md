# Windows 打包与分发

## 1. 产物与构建

| 产物 | 说明 |
| --- | --- |
| `CairnSetup.exe` | 单文件安装器，内嵌 MSI，负责选择路径、提权和显示进度。 |
| `cairn.msi` | 按机器安装桌面应用、服务、CLI、Worker 和卸载程序。安装守卫限定路径在 Program Files 内。 |
| `SHA256SUMS.txt` | 安装器与 MSI 的 SHA-256 校验值。 |
| `latest.json` / `latest.json.sig` | 更新清单及其签名。Windows 下载地址直接指向安装器。 |
| `io.github.zyyyyynnn.cairn-<build>.nshpkg` | 仅在发布同版本 OTA 界面更新时上传。 |

按[本地验证](testing.md)配置 Forge，将匹配 [NSH 版本](../../scripts/nsh-version.ps1)的 CLI 加入 `PATH`。打包还需 [WiX 7 与同版本的全局 Util 扩展](../../scripts/install-wix.ps1)，以及 Windows SDK 的 `mt.exe`。

`./scripts/xtask.ps1 ci-release --smoke` 在[打包成功](../../xtask/src/package.rs)后替换 `dist/` 中的产物，再执行校验和冒烟测试。后续检查失败时，`dist/` 中仍是本次构建的产物。`CAIRN_MSI_COMPRESSION` 可指定压缩级别。

[CI](../../.github/workflows/ci.yml) 与[完整发布](../../.github/workflows/release.yml)共用[程序构建入口](../../.github/actions/release-programs/action.yml)。打包只接收同次运行的程序。CI 在桌面构建机上验证安装包，引擎程序上传后独立运行查询基准。[安装工具与引擎程序](../../xtask/src/ci/artifacts.rs)暂存于运行器临时目录，避免 Forge 将外部写入误判为过程宏的副作用。

## 2. 安装与更新

服务以 LocalSystem 身份运行。`%ProgramData%\Cairn` 与暂存目录 `%ProgramData%\CairnSetup` 仅允许 SYSTEM 和 Administrators 访问，正式版要求成功设置受保护的 DACL。

升级清理旧 `%APPDATA%\Cairn\settings.toml` 与 `%LOCALAPPDATA%\Cairn\logs\`，保留 `%LOCALAPPDATA%\Cairn\updates\`。卸载移除服务、IPC、程序目录、机器数据与全部本地用户数据。占用中的目录在程序退出后清理。

客户端验证清单签名后，按产品版本选择更新方式。

- 跨版本升级先按清单核对安装器大小和 SHA-256，再提权静默安装。安装器通过 `/expected-sha256` 复核自身。
- 同版本 OTA 须满足 `minRuntime` 和原生模块的 `requires` 约束。宿主在启动时试运行界面包，首启失败自动回滚。

### 更新签名与密钥保管

| 签名对象 | 凭据与作用域 | 客户端验签依据 |
| --- | --- | --- |
| 完整发布、刷新和 OTA 的 `latest.json` | `NSH_UPDATE_KEY` 仅存于 GitHub Actions 的 `release` 环境，限 `main` 分支和 `v*.*.*` 标签 | 已安装版本内置的清单公钥 |
| OTA 界面包 | [签包脚本](../../scripts/publish-ota.ps1)使用仓库级 `NSH_RELEASE_KEY` 和 `NSH_RELEASE_CERT` | 同版本宿主内置的 OTA 信任根 |

下次完整发布前轮换 OTA 信任根和发布证书，沿用清单签名密钥。用新根私钥 `root.secret` 离线签发证书，将新根公钥随完整安装包交付。发布前确认旧版能验证清单并发现完整升级，新版能验证使用新证书的界面包。

发布负责人加密离线备份签名材料，登记保管位置、恢复人和证书到期日。当前证书登记的到期日为 2027-12-19，提前 60 天演练恢复与续签。单独更换 OTA 发布密钥时，可用原根为新密钥签发证书。

[清单签名工具](../../xtask/src/sign_update.rs)用目标版本内置的公钥验签，签名密钥须与该公钥配对。轮换前须先实现并验证旧客户端能信任的公钥交接流程。

### OTA 发布

从 `main` 运行 [OTA 发布](../../.github/workflows/ota.yml)。默认使用触发时的提交，指定的 `source_ref` 须属于该提交的历史。OTA 与完整发布按目标标签串行执行。

OTA 沿用已发布的原生代码、扩展和宿主依赖。包的 build 须高于内置和已发布的 build，发布后将新值写回 `main` 的 `desktop/nsh.json`。变更原生接口须走完整发布，并用 `nsh compat record desktop/ext/<模块名>` 更新对应的 API 记录。签包前由绑定检查核对 TSX 调用与宿主声明。

## 3. 发布协调

`main` 推送涉及 `CHANGELOG.md` 或 `desktop/nsh.json` 时，CI 在计划内检查通过后调用[发布协调器](../../.github/workflows/release-coordinator.yml)。[发布计划](../../.github/scripts/release.py)按 `Unreleased` 内容决定下一步。

- 有待发布条目时，先核对这两个文件仍与 `main` 一致，再递增补丁版本和 build，更新 `release/prepare` 上的发布 PR。目标标签已存在时停止并报错。
- 条目为空时，自动打标签要求本次推送变更了产品版本。手动从 `main` 运行协调器可补建缺失的标签。两种入口都先核对发布说明，再为触发提交创建附注标签。

协调器先以只读权限计算计划。写入时用 `RELEASE_APP_CLIENT_ID` 与 `RELEASE_APP_PRIVATE_KEY` 申请仅限本仓库的短期令牌，授予 Contents 和 Pull requests 读写权限。

完整发布从标签提交构建和打包。独立签名作业使用工作流触发提交的工具，按目标版本的应用身份签署更新清单。

修订当前版本说明时，从 `main` 运行 [Release](../../.github/workflows/release.yml)，指定与 `desktop/nsh.json` 版本一致的标签并选择 `refresh`。签名前验证原清单和已发布安装器，保留高于内置 build 的 OTA 包。未绑定 `release` 环境的历史作业无法读取清单密钥，重签使用此入口。

## 4. 版本与兼容性

- 产品版本单调递增。发布标签采用 `vMAJOR.MINOR.PATCH`，打包前校验标签与产品版本一致。
- MSI `ProductVersion` 仅接受数字三段式（无前导零且符合 `xtask::versioning` 上限）。

### 4.1 版本登记

| 标识 | 单一来源 | 递增规则与消费方 |
| --- | --- | --- |
| 产品版本 | `desktop/nsh.json` 的 `version` | Windows 资源、安装包、更新器与发布标签使用同一产品版本。发布程序在构建时嵌入版本，NSH 开发宿主从当前工作区读取。私有包的 Cargo 身份独立于产品版本。 |
| NSH build 计数器 | `desktop/nsh.json` 的 `build` | 完整包与 OTA 共享递增计数器，协调器同时核对已发布的包。 |
| 清单公钥与 OTA 信任根 | [应用身份](../../crates/cairn-shared/identity.rs) | 版本门禁校验与 `desktop/nsh.json` 的 `updater` 一致。 |
| `PROTOCOL_VERSION` | `crates/cairn-protocol/src/message.rs` | 帧布局或消息语义变化时递增并完整发布。帧头与 `Hello` 校验版本。 |
| `INDEX_MAGIC` / `INDEX_VERSION` | `crates/cairn-core/src/index_file.rs` | 索引快照格式变更时递增，旧快照视作不兼容。 |
| `CONTENT_BACKFILL_SCHEMA` | `crates/cairn-service/src/sync_engine/content_pipeline/mod.rs` | 回填标记结构变更时递增，旧标记丢弃重建。 |
| 文件夹文档种子 | `crates/cairn-service/src/sync_engine/content_pipeline/mod.rs` | 结构变更时递增 schema，启动校验不匹配时重建。 |
| 安装器载荷 | `crates/cairn-setup/src/payload.rs` | 与同次构建的安装器配套。 |
| MSI 升级码 | `crates/cairn-setup/src/lib.rs` | 固定不变，用于升级识别。 |
| MSI 产品码 | WiX | 每次构建生成，用于区分同版本的安装包。 |
| WiX Toolset | `scripts/install-wix.ps1` | [打包时](../../xtask/src/package.rs)校验 WiX 7 稳定版的最低版本，Util 扩展须与 WiX 同版本。 |
| 服务端配置与客户端偏好 | `crates/cairn-service/src/config.rs` 与 `desktop/src/preferences.ts` | 新增字段须兼容已有配置。 |
| `skills-lock.json` `version` | 外部技能锁工具生成 | 不参与运行时版本。 |
| Common Controls assembly version | `crates/cairn-setup-bin/installer.manifest` | Windows 程序集版本，不参与项目版本。 |

技术选型与供应链约束见 [architecture.md](architecture.md)。
