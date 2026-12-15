# 原生单人配装搜索实测

[08 任务](../issues/08-single-search.md) · [玛薇卡合成库存](search.json) · [茜特菈莉与安柏](single.json) · [原生入口](../native.md)

## 输入与计算规则

`operation: "search"` 保留 `input`、`inventory`、`limit`、`verify`。`input` 采用原生面板输入，含 `artifacts`，搜索时以候选装备替换。将旧优化器的 `constraint` 和 `filter` 提到请求顶层。合成库存与 `search.json` 一致。每件圣遗物可附加 `omit`、`owner` 或其别名 `equipped_by`。比例用小数。

- 目标传 `source` 字符串或 `goal` 对象，两者选一。`{"kind":"skill","skill":"Q1","branch":"normal","component":"e"}` 与显式伤害 DSL 走同一条计算图。`{"kind":"panel","metric":"elemental_mastery","direction":"asc","minArtifactLevel":16,"bounds":{"elemental_mastery":{"min":340,"max":527}}}` 按面板总精通升序。`gain` 同样接受这两种目标。预设的 147 个命名目标也可直接传入，见[目标对照](targets.md)。
- `filter` 可指定 `sand_main_stat`、`goblet_main_stat`、`head_main_stat` 数组，空列表不限。`min_artifact_level`、`min_star` 限制等级和星级。`excluded_ids`、`reserved_ids`、`excluded_sets` 排除指定编号或套装。`exclude_equipped` 排除其他角色已穿戴的装备，`excluded_owners` 可只排除指定的其他角色。`omit: true` 一直生效。
- `constraint.set_mode` 支持 `"Any"`、`{"Set2":"GladiatorsFinale"}`、`{"Set4":"GladiatorsFinale"}`、`{"Set22":["GladiatorsFinale","WanderersTroupe"]}`。双二件中的相同套装需四件。搜索用的七个下限是 `hp_min`、`atk_min`、`def_min`、`em_min`、`recharge_min`、`crit_min`、`crit_dmg_min`。`panel_max` 和面板目标的 `bounds` 均使用 `hp`、`atk`、`def`、`elemental_mastery`、`recharge`、`critical`、`critical_damage` 七个键。上下限包含端点。
- `em_min` 只算可转换精通。茜特菈莉攻击沙与精通沙分别有 115、302 精通，纳西妲另给 225 反应精通。面板总精通为 340、527，`em_min: 300` 仅精通沙合格。`crit_min` 使用截到 0 至 1 的暴击率，面板上下限取面板原值。
- `algorithm` 可选 `exhaustive` 和 `bounded`。未指定时沿用单线程穷举。`threads` 指定 CPU 线程数，最多使用最宽部位的候选件数。`time_limit_ms` 含准备时间，检查发生在候选或整组边界。停止后仍复算已保留结果。`execute_json_with_control` 的 `SearchControl` 接收共享的 `&AtomicBool` 和 `&(dyn Fn(SearchProgress) + Sync)`，回调串行发出。调用方可在其他线程设置取消标记。
- `candidates` 是过滤后五部位数量之积。`covered` 等于实际算面板的 `evaluated` 与三个剪枝计数之和。`matched` 是已知通过约束的候选数，按排名剪枝或提前退出时 `matched_is_exact` 为假。`complete` 必须覆盖整个空间，取消和超时分别标为 `cancelled`、`timed_out`。完整搜索结果按分数排序，精确同分时按花、羽、沙、杯、冠五个编号依次升序。
- `verify: true` 对每个合格 DSL 候选逐节点比较直接解释与批量图，`verified` 记录核验数。无论是否启用该选项，所有保留结果都重新组装装备并走直接复算，`rechecked` 记录复算数。出现差异会报错并指向装备编号。面板目标附带 `rows[].panel`。

## 剪枝范围

按部位分成同套装的候选组。双套装约束同时检查能放入第一套、第二套与两套并集的部位数，避免一件占用两个位置。五个套装名确定后，按每个属性在主副词条中的位置分别计算上下限，缺失贡献取零。保留同属性连续相加的顺序，支持负词条和重复词条。面板、伤害、DSL、配装和词条收益采用相同的部位次序，先累加同属性的圣遗物词条，再应用套装和换算，明细仍保留每件来源。

原生面板只有在基础数值非负、无角色和武器动态转换时才构造上述区间。条件宽松的伤害搜索省略区间构造，所有候选仍逐套检查边界。自定义 DSL 只按套装和面板资格剪枝，目标含条件、零分或负分也不能直接丢弃。只有面板目标才按排名剪枝，且整个区间必须严格差于当前最差入选分数。各线程保留自己的前若干名，最后按同一比较器合并。

## 合成对照

Windows x64，Intel Family 6 Model 198，20 个逻辑处理器，Rust stable 1.97.1，MSVC release。仅测库和本地命令行。未核对应用内页面、安卓设备或存档迁移。

```powershell
$env:CARGO_TARGET_DIR = Join-Path (Get-Location) '.cache/test/native-search'
cargo +stable test --offline --locked --manifest-path native-kernel/Cargo.toml --release --test search --test search_timing -- --include-ignored --nocapture --test-threads=1
node beta-tools/native-search.mjs "$env:CARGO_TARGET_DIR/release/mona-native.exe"
```

[搜索测试](../../../../native-kernel/tests/search.rs) 中 10 项通过，覆盖单次伤害逐套对照、装备换序、精通门槛、全部七项区间、同分、条件反转、收益、仓库排除、取消与限时。另用调试构建复核 `single` 5 项、`equipment` 4 项，未在此轮重跑两项外部参考矩阵。[独立核对脚本](../../../../beta-tools/native-search.mjs) 读取组合内核公开单次接口，逐套比较原生结果。普通、单个命名状态、同一状态三次和三个同值状态四种目标合计 4,096 个分数，最大绝对差 7.28 × 10⁻¹²。前 100 套编号集合一致。最佳编号 `[2,6,12,14,18]`，原生得分 16947.26133009655。

与留档的组合内核相比，第 60 至 62、96 至 97 名内有次序变化。原始公开接口对同一份 `[4,8,12,14,17]` 反复求值会得到 14085.169929570022 或 14085.169929570025。原生穷举、单线程和四线程按同一目标复算，前百编号次序与分数完全相同。比较器没有引入近似相等规则。

### 计时

[本机计时](../../../../native-kernel/tests/search_timing.rs) 在同一进程中运行。每个格子依次列出准备、批量计算和复算构建返回值所用微秒，排除外层 JSON 解码、传输和打印。`verify` 关闭，每次返回的 100 套仍全部复算。首个普通穷举请求含初始化，耗时 3342 / 343 / 89 微秒。下表取各自随后 11 次中位数，供本机复测参考。

| 目标 | 穷举单线程 | 优化单线程 | 优化四线程 |
| --- | --- | --- | --- |
| 普通 | 15 / 291 / 72 | 15 / 290 / 66 | 24 / 252 / 80 |
| 单个命名状态 | 15 / 288 / 67 | 13 / 287 / 66 | 25 / 324 / 89 |
| 同一状态三次 | 20 / 306 / 72 | 18 / 298 / 80 | 29 / 263 / 86 |
| 三个同值状态 | 24 / 315 / 85 | 24 / 307 / 80 | 33 / 335 / 90 |

1,024 套全部合格，线程启动开销可抵消并行收益。另将同一合成库存复制成每部位十二件并重新编号，搜索暴击伤害下限 1.6 的前百套。三条路径复算结果完全相同。下面是一次独立测量。

| 算法 | 算面板 | 资格剪枝 | 排名剪枝 | 批量微秒 |
| --- | ---: | ---: | ---: | ---: |
| 穷举单线程 | 248832 | 0 | 0 | 51379 |
| 优化单线程 | 2664 | 153576 | 92592 | 1271 |
| 优化四线程 | 10125 | 164754 | 73953 | 2122 |
