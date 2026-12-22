# 单人配装与面板搜索入口

[任务 10](../issues/10-native-integration.md) · [搜索协议](search.md) · [角色目标](targets.md) · [合成对照脚本](../../../../beta-tools/native-optimization/compare.mjs)

## 调用约定

页面继续调用 `wasmSingleOptimize` 和 `wasmPanelOptimize`。仅当 `nativeEnabled()` 为真时，[搜索适配层](../../../../src/native/optimize.mjs)通过 `nativeRequest` 发送一次 `operation: "search"`。普通构建沿用原有两个 Worker。原生宿主缺失或计算失败会直接报错。

| 页面输入 | Rust 请求与页面结果 |
| --- | --- |
| 单人目标 | `target_function` 原样作为 `goal`。`AStar` 对应 `bounded`，`Naive` 对应 `exhaustive`，保留前 100 套。`allow_partial: true` 允许普通目标与普通 DSL 留空缺失部位。Rust 根据编译后的声明识别逐段 DSL，逐段仍需五件。 |
| 面板目标 | `panel_search.resultLimit` 转为 `limit`，`bounds` 转为 `roster_bounds`。其余字段和 `kind: "panel"` 一起作为 `goal`，按指定方向搜索。面板搜索要求五件齐全。 |
| 面板范围 | 单人伤害配装和面板配装都用 `roster_bounds` 筛选。生命、攻击、防御、精通按游戏内面板显示的整数比较，充能、暴击、暴伤按百分数一位小数比较，包含上下限。固定套装加成计入范围，战斗增益只参与目标计算。 |
| 原装备 | `input.artifacts` 传入计算前装备。搜索返回的 `original_in_range` 表示原装备同时符合限定套装和游戏内面板范围。有合格候选时，只有原装备满足这两项条件、未占用受保护预设的圣遗物且目标值严格更优才保留原装备，否则应用第一套。原装备始终参与换装前后对比。 |
| 装备与队友 | 页面先处理预设占用、队友穿戴、圣遗物组、主词条、忽略状态和等级。传入的候选直接作为 `inventory`，`constraint` 和 `filter` 放在顶层。[共享输入转换](../../../../src/native/input.mjs)传递生效的 BUFF、来源和套装配置。历史和 Debug 仍使用页面原始输入。 |
| 排名与历史 | 按 Rust 返回次序将 `ids` 展为 `flower`、`feather`、`sand`、`goblet`、`head`，空位为 `null`。伤害目标的最优值大于零时保留得分比值，否则 `ratio` 为 `null`。面板结果保留目标值和七项面板总值。 |
| 进度与取消 | `covered` 包含剪枝，`evaluated` 仅计实际计算。最终进度取自完成报告，避免通道重复发送 100%。取消后抛出 `AbortError`，丢弃部分结果和迟到消息。失败时保留 `stage`、`field`、`reason` 和错误堆栈。 |

## 复测

Windows x64，Node 24.19.0，Rust 调试构建。只使用合成数据。

```powershell
cargo +stable build --offline --locked --manifest-path kuutar_core/Cargo.toml --target-dir .cache/test/native-optimization --bin kuutar_core
node beta-tools/native-optimization/compare.mjs .cache/test/native-optimization/debug/kuutar_core.exe
node --test tests/native-optimize.test.mjs tests/native-client.test.mjs tests/progress-cancel.test.mjs tests/panel-search-7203.test.mjs
```

[入口测试](../../../../tests/native-optimize.test.mjs) 8 项，与客户端、取消和原有面板测试合计 19 项通过。模拟 Tauri 消息覆盖提前取消、结束时取消、部分结果、迟到进度、空宿主及结构化错误。普通构建仍启动并释放各自的 Worker。

合成脚本用 Tauri 的 `mockIPC` 将两个页面入口发出的请求交给本机 Rust CLI。47 次搜索完成，Rust 复算 862 套，另有一次错误 DSL 按预期拒绝。

- 玛薇卡的普通手法、单个命名状态、同状态三次和三个同值状态，各在 1,024 套中取前百。两种算法的编号与得分完全相同。与[留档](search.json)逐套比较，前百编号集合相同，最大绝对差 5.46 × 10⁻¹²。第 60–62、96–97 名内有近同分换序，第一名均为 `[2,6,12,14,18]`。
- 凯亚的普通目标缺花或只剩花时，得分分别为 1362.824 和 408，与原有入口一致。茜特菈莉缺花时，普通 DSL 有两套，逐段 DSL 和面板搜索均为空。另核对安柏的敌人抗性、独立倍率与增伤配置。
- 茜特菈莉总精通 340、527，基础精通门槛 300 只允许精通沙。面板七个指标各按升降序取前两名，14 份排名和七项总值均与原面板入口一致。另测主词条、本人和他人穿戴、保留及排除编号、忽略、等级、编号 0 与同分顺序。
- 用[页面输入夹具](../../../../tests/helpers/single-calculator-inputs.mjs)调用 Vue 页面的两个参数生成函数。黑曜秘典四件套自动配置时暴击率 76.1%，手动关闭套装效果后为 36.1%。

## 差异和覆盖边界

- 凯亚 `KaeyaDefault` 融化比例 0.5，角斗士与乐团双二件。原有批量入口两种算法各重复 12 次，均观察到返回 1 套或 2 套。原有入口逐套独立计算得 1845.2632705785281 和 1729.6492110078443。Rust 两种算法均返回两套，得分在容差内一致。此处按逐套结果核对。
- 普通 DSL 常数 0、−1 在原有批量入口可得到空结果。Rust 按[搜索约定](search.md)保留合格的零分与负分。前端保留其顺序，不计算相对比例。
- 另用 Webpack 单独打包两个入口并在 Node 加载。关闭原生开关时观察到两个不同的 Worker 地址。开启后禁用 WebAssembly 和资源请求，模拟宿主转交 Rust 仍得到安柏的伤害 409.8233、337.7088 和面板精通 0、187。该定向打包仍产出旧 Worker 与 WASM 资源，原生搜索执行时未加载它们。
- 以上为单人入口的定向验证。任务 10 另用完整页面测试如下，真实双端宿主的覆盖见[Windows 与 Android](windows.md)。

## 整页与切换复测

在 Windows x64、Node 24、本机 Chrome 与 Playwright 环境运行[整页脚本](../../../../beta-tools/native-transport/application.mjs)。需能通过 Node 的模块搜索路径加载 Playwright。测试使用全新的临时上下文与合成数据，拦截登录、会话和站外访问。模拟桌面 IPC 将原始请求逐项交给本机 Rust CLI，测试不连接真实玩家存储。

```powershell
$env:CARGO_TARGET_DIR = Join-Path (Get-Location) '.cache/test/native-root'
cargo +stable build --locked --manifest-path kuutar_core/Cargo.toml
$env:VUE_APP_KUUTAR_NATIVE = '1'
npm run build:local -- --dest .cache/test/kuutar-final/dist
$env:VUE_APP_KUUTAR_NATIVE = '0'
npm run build:local -- --dest .cache/test/legacy-page/dist
node beta-tools/native-transport/application.mjs .cache/test/native-root/debug/kuutar_core.exe .cache/test/kuutar-final/dist .cache/test/legacy-page/dist
```

- 导入 6 件 GOOD 圣遗物，打开两套候选，第一套详情攻击力 1878.3。切换第二套后复核动态评分、单次明细 920.5557、词条收益曲线和最优收益曲线。面板搜索取到两套，基线攻击力 1491.0，应用第一套后切回伤害配装。
- 用 `prop x = Amber.atk` 和 `result = x` 计分，排名为 1878.27、1491.02。保存具名预设，导出五件装备，打开生成器并核对手法文件导入和导出源码。下载对比读取页面生成的 Blob，未检查操作系统的文件保存对话框。
- 同一浏览器上下文依次打开原生版、旧入口、原生版。后两次都从预设直链冷启动，核对名称、手法源码、目标值 859 和五件装备导出内容。此前首次挂载可能早于 IndexedDB 账号加载，路由已在进入单人和四人计算前等待已有的账号就绪状态。
- 本轮单人原生路径覆盖 13 种调用，禁用 WebAssembly 后观察到 0 次 WASM 请求和 0 个 Worker。旧入口有 3 次 WASM 请求。两次重新载入均能恢复预设。此处覆盖同一浏览器存储内的切换，未跨主机或浏览器搬迁存档。
