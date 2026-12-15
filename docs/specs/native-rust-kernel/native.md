# 原生计算入口

[返回重构清单](spec.md)

[kuutar_core](../../../kuutar_core) 使用独立的 Rust stable 工具链。Windows 的实验性 Tauri 封装和 Android 的 [kuutar_android](../../../kuutar_android) 调用同一份代码。Windows 还可显式选择 [kuutar_gpu](../../../kuutar_gpu) 参与联合计算。默认使用 CPU。

只有设置 `VUE_APP_KUUTAR_NATIVE=1` 的隔离构建才选用原生入口。新计算请求由页面经[客户端](../../../src/native/client.mjs)交给宿主，宿主缺失或返回错误时保留错误信息。正式入口、原始发布物和玩家存储位置均未切换。Windows 两种封装的存储位置差异见 [ADR 0002](../../adr/0002-tauri-shell-stays-experimental.md)。

## 运行合成示例

在仓库根目录运行以下 PowerShell 命令。编译需要 Rust、相应目标的本地链接器和 Cargo 依赖。生成的可执行文件内含计算所需的数据。

```powershell
$env:CARGO_TARGET_DIR = Join-Path (Get-Location) '.cache/test/native-root'
cargo +stable build --locked --release --manifest-path kuutar_core/Cargo.toml
Get-Content -Raw -LiteralPath kuutar_core/examples/citlali.json | & "$env:CARGO_TARGET_DIR/release/kuutar_core.exe"
Get-Content -Raw -LiteralPath kuutar_core/examples/rotation.json | & "$env:CARGO_TARGET_DIR/release/kuutar_core.exe"
```

- [茜特菈莉换沙](../../../kuutar_core/examples/citlali.json) 有六件圣遗物，两套组合都需实际计分。精通沙 6 的目标值 6249.972 高于攻击沙 3 的 4325.6952。首档增加 23 精通，护盾增加 238.464。
- [莫娜泡影](../../../kuutar_core/examples/rotation.json) 的时间单位是 1/3000 秒。第 317 帧命中时产生一条蒸发事件，事件的父节点为泡影伤害。前一次无伤害附着只触发冻结。

## 请求与返回

命令行默认读取一份 UTF-8 JSON，成功时在标准输出返回 JSON。失败时退出码非零，标准错误中的 `error` 包含 `stage`、`field`、`reason`。使用 `--json-lines` 可连续提交请求，每行返回一个结果或结构化错误。库函数是 `kuutar_core::execute_json`，进度与取消由 `execute_json_with_control` 接收。

[请求定义](../../../kuutar_core/src/api.rs)按 `operation` 分派。单人共用 `input`，含 `character`、`weapon`、`artifacts`、`buffs`、`enemy` 和 `artifact_config`。角色天赋沿用从 0 开始的索引，属性比例用小数，BUFF 配置沿用原参数单位。参见[五入口样例](baseline/single.json)和[跨端请求](../../../beta-tools/native-transport/fixtures.mjs)。

| 用途 | operation | 复核记录 |
| --- | --- | --- |
| 角色成长、名册、队友效果 | `ascension_hp`、`roster`、`support` | [基础成长](baseline/growth.md)、[名册](baseline/roster.md)、[队友](baseline/support.md) |
| 面板和技能明细 | `panel`、`attributes`、`analysis`、`character_preview`、`hit`、`transformative` | [技能](baseline/skills.md)、[反应分支](baseline/branches.md)、[特殊反应](baseline/special.md) |
| 手法及目标 | `validate_dsl`、`dsl`、`score` | [导入和生成器](baseline/dsl-import.md)、[目标函数](baseline/targets.md) |
| 单人配装、预览、评分和收益 | `search`、`build_previews`、`gain`、`curve`、`dynamic_score`、`bonus_per_stat` | [搜索](baseline/search.md)、[评分](baseline/scoring.md)、[完整页面](baseline/optimization-ui.md) |
| 潜力和库存 | `potential`、`artifact_marks`、`artifact_rank`、`theoretical_set` | [潜力与理论配装](baseline/potential.md) |
| 事件、反应选项和动作展开 | `replay`、`reaction_options`、`score_batch`、`rotation` | [反应归属](baseline/team.md)、[动作](baseline/rotation.md) |
| 队伍复算、概率与倍率 | `team`、`team_expectation`、`team_result`、`team_preview` | [队伍计分](baseline/team-score.md)、[装备时序](baseline/equipment-axis.md) |
| 联合配装 | `joint_batch`、`joint` | [联合搜索](baseline/joint.md)、[显卡核对](baseline/gpu.md) |

## 旧轴与撤回

保存的轴缺少 `selections` 时，仍由旧入口回放，允许加载旧 Worker 与 WASM。另存为新轴时保留原件，普通反应按动作与伤害段手动选择。`selections: []` 表示已使用新格式且未选普通反应。冻结、月结晶和星反应由 Rust 自动计算。手动事件不耗用自动机制的元素余量，蒸发和融化互斥，同类星／月事件优先。[页面实测](baseline/team-page.md)列出了导入、编辑、复算、刷新与旧事件轴的覆盖边界。

撤回时关闭原生构建开关，按原入口重新构建，保留原预设和旧轴。旧入口不会把新轴当作旧轴计算。[双端实测与复现](baseline/windows.md)记录了 Windows WebView2、Android 15 x86_64 模拟器的 38 组请求和实际页面操作。Android ARM64 已编译和打包，尚未验证真机、正式签名覆盖升级或浏览器与 WebView2 之间的存档迁移。
