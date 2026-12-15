# 原生计算入口

[返回重构清单](spec.md)

原生工程在 [native-kernel](../../../native-kernel)，使用独立的 stable 工具链。根目录原有的 nightly 版本、发布内核、网页、Worker 和用户存储不变。命令行一次从标准输入读取一份 UTF-8 JSON，成功在标准输出返回对象或数组。失败使用非零退出码，标准错误的 `error` 包含 `stage`、`field`、`reason`。库调用为 `mona_native::execute_json`。

## 运行合成示例

在仓库根目录运行以下 PowerShell 命令。编译需要 Rust、相应目标的本地链接器和 Cargo 依赖。生成的可执行文件内含计算所需的数据。

```powershell
$env:CARGO_TARGET_DIR = Join-Path (Get-Location) '.cache/test/native-root'
cargo +stable build --locked --release --manifest-path native-kernel/Cargo.toml
Get-Content -Raw -LiteralPath native-kernel/examples/citlali.json | & "$env:CARGO_TARGET_DIR/release/mona-native.exe"
Get-Content -Raw -LiteralPath native-kernel/examples/rotation.json | & "$env:CARGO_TARGET_DIR/release/mona-native.exe"
```

- [茜特菈莉换沙](../../../native-kernel/examples/citlali.json) 有六件圣遗物，两套组合都需实际计分。精通沙 6 的目标值 6249.972 高于攻击沙 3 的 4325.6952。首档增加 23 精通，护盾增加 238.464。
- [莫娜泡影](../../../native-kernel/examples/rotation.json) 的时间单位是 1/3000 秒。第 317 帧命中时产生一条蒸发事件，事件的父节点为泡影伤害。前一次无伤害附着只触发冻结。

## 请求与返回

单人共用 `input`，含 `character`、`weapon`、`artifacts`、`buffs`、`enemy` 和 `artifact_config`。角色天赋使用从 0 开始的现有索引。敌人沿用原有 90 级、10% 抗性约定。属性比例按小数表示，BUFF 配置按原参数单位，例见[五入口输入](baseline/single.json)。

| operation | 其他字段 | 返回内容 |
| --- | --- | --- |
| panel | 无 | 面板、可转换精通、额外精通和逐来源明细 |
| hit | skill，可指定 branch | 指定技能的计算明细、普通／暴击／期望。未指定分支时读取 normal |
| dsl | source | result 及 print 读取值。prop 的 em 为可转换精通，em_all 含额外精通 |
| search | source、inventory、limit、verify | 按分数降序、五件编号升序排列。verify 为 true 时逐套核对直接解释与批量图，出现差异会指出装备和字段 |
| gain | source、stat、step、count | 各档数值、绝对和相对增量。基础分为零时相对增量不可定义，返回 null |

四人轴的 `replay`、`reaction_options` 和 `score_batch` 共用显式的 `axis.selections`，详见[四人轴样例和归属](baseline/team.md)。每个时间点先按根动作、事件顺序和因果步骤排列。旧轴保留在原入口，另存时再指定手动普通反应。新程序尚未接管已有应用。

## 已做的两端核对

- Windows x64，Rust stable、MSVC。本机命令行和 Android 模拟器使用相同的请求结构。执行程序的工作目录不依赖仓库，不加载 WASM 或 JS 计算代码。[核对脚本](../../../beta-tools/native-smoke.mjs) 只负责传送请求和比较返回值。
- Android NDK 28.2.13676358，链接目标 API 24，成功生成 x86_64 及 arm64 可执行文件。在 API 35 的只读 x86_64 模拟器内运行独立程序。18 份单人请求与 3 份反应请求的两端结果相同，排除计时字段。测试后已关闭只读模拟器。arm64 只验证链接，未运行。
- 另见[组合内核对照](baseline/single.md)、[基础成长](baseline/growth.md)、[特殊反应](baseline/special.md)。这些都是指定样例或数据表层面的核对。应用内通信、真机、完整的角色与装备效果及切换存档归后续任务。
