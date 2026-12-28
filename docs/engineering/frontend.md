# NSH 桌面工程

## 1. 入口与宿主封装

主程序和维护程序各自嵌入匹配的字节码，只注册各自的原生扩展。静默维护命令在创建窗口前处理。

## 2. 依赖锁定与源码边界

- 升级 NSH 时复核 Windows 明暗主题下的[图标着色](https://github.com/longbridge/nsh/pull/5077)与 [Canvas 着色](https://github.com/longbridge/nsh/pull/5078)。
- 应用自行维护 [shadcn-nsh 派生组件](../../desktop/components/NOTICE)，[来源锁](../../desktop/nsh-ui.json)记录上游版本。本地 [nsh-icon](../../desktop/ext/nsh-icon/LICENSE) 与工作区共用 `nsh-core`，按需收录 [Lucide 图标](../../desktop/lib/icons.LICENSE)。

## 3. 窗口生命周期与状态归属

- **单实例与隐藏**：`desktop/nsh.json` 启用单实例，后续参数经 `secondInstance` 转交；关闭到托盘时暂停 `IndexWatch` 并释放行数据与空闲管道连接，保留查询与视口，恢复时重查活动标签。
- **状态分工**：TSX `SearchTab` 持有导航历史、修订号与选区；`cairn-native` 持有服务端会话与分页缓存（128 行/页）；配置与索引状态归 `CairnService`，修改提交须带修订号。
- **弹窗与动效规范**：布局、交互与动效原则维护于 [ui.md](../product/ui.md)；弹窗关闭后焦点返回触发控件，异步提交仅更新发起操作的弹窗。

## 4. 本地命令与验证

在 `desktop/` 运行 `nsh run --target windows` 连接本机服务。运行[桌面测试](testing.md)时，每个集成与隔离桌面测试文件独享模拟服务。仅非 `application` 构建接受 `CAIRN_TEST_PIPE`。连接模拟服务的测试窗口将全局快捷键留给交互式应用。

IME（搜索框、文件夹路径、行内重命名）、150%/200% 多屏缩放与测试分层见 [testing.md](testing.md)。
