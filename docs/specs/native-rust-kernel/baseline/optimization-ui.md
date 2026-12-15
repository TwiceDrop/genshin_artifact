# 单人配装与面板搜索入口

[任务 10](../issues/10-native-integration.md) · [搜索协议](search.md) · [角色目标](targets.md) · [合成对照脚本](../../../../beta-tools/native-optimization/compare.mjs)

## 调用约定

页面继续调用 `wasmSingleOptimize` 和 `wasmPanelOptimize`。仅当 `nativeEnabled()` 为真时，[搜索适配层](../../../../src/native/optimize.mjs)通过 `nativeRequest` 发送一次 `operation: "search"`。普通构建沿用原有两个 Worker。原生宿主缺失或计算失败会直接报错。

| 页面输入 | Rust 请求与页面结果 |
| --- | --- |
| 单人目标 | `target_function` 原样作为 `goal`。`AStar` 对应 `bounded`，`Naive` 对应 `exhaustive`，保留前 100 套。`allow_partial: true` 允许普通目标与普通 DSL 留空缺失部位。Rust 根据编译后的声明识别逐段 DSL，逐段仍需五件。 |
| 面板目标 | `panel_search.resultLimit` 转为 `limit`。其余字段和 `kind: "panel"` 一起作为 `goal`，按指定方向搜索，保留等级下限和七项区间。面板搜索要求五件齐全。 |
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
- 未启动完整 Vue 页面、Tauri WebView 或 Android 应用。实际设备的进度和取消、搜索前的面板基线、应用搭配和结果比较由任务 10 的整页联调继续核对。
