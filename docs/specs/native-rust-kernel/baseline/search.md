# 原生单人配装搜索实测

[08 任务](../issues/08-single-search.md) · [玛薇卡合成库存](search.json) · [茜特菈莉与安柏](single.json) · [原生入口](../native.md)

## 输入与计算规则

`operation: "search"` 保留 `input`、`inventory`、`limit`、`verify`。`input` 采用原生面板输入，含 `artifacts`，搜索时以候选装备替换。将旧优化器的 `constraint` 和 `filter` 提到请求顶层。合成库存与 `search.json` 一致。每件圣遗物可附加 `omit`、`owner` 或其别名 `equipped_by`。比例用小数。

- 目标传 `source` 字符串或 `goal` 对象，两者选一。`{"kind":"skill","skill":"Q1","branch":"normal","component":"e"}` 与显式伤害 DSL 走同一条计算图。`{"kind":"panel","metric":"elemental_mastery","direction":"asc","minArtifactLevel":16,"bounds":{"elemental_mastery":{"min":340,"max":527}}}` 按面板总精通升序。`gain` 同样接受这两种目标。原生目录的 148 个命名目标也可直接传入，见[目标对照](targets.md)。
- `filter` 可指定 `sand_main_stat`、`goblet_main_stat`、`head_main_stat` 数组，空列表不限。`min_artifact_level`、`min_star` 限制等级和星级。`excluded_ids`、`reserved_ids`、`excluded_sets` 排除指定编号或套装。`exclude_equipped` 排除其他角色已穿戴的装备，`excluded_owners` 可只排除指定的其他角色。`omit: true` 一直生效。
- `constraint.set_mode` 支持 `"Any"`、`{"Set2":"GladiatorsFinale"}`、`{"Set4":"GladiatorsFinale"}`、`{"Set22":["GladiatorsFinale","WanderersTroupe"]}`。双二件中的相同套装需四件。搜索用的七个下限是 `hp_min`、`atk_min`、`def_min`、`em_min`、`recharge_min`、`crit_min`、`crit_dmg_min`。`panel_max` 和面板目标的 `bounds` 均使用 `hp`、`atk`、`def`、`elemental_mastery`、`recharge`、`critical`、`critical_damage` 七个键。上下限包含端点。
- `em_min` 只算可转换精通。茜特菈莉攻击沙与精通沙分别有 115、302 精通，纳西妲另给 225 反应精通。面板总精通为 340、527，`em_min: 300` 仅精通沙合格。`crit_min` 使用截到 0 至 1 的暴击率，面板上下限取面板原值。
- `algorithm` 可选 `exhaustive` 和 `bounded`。未指定算法时使用穷举。未指定线程策略时使用单线程。显式 `threads` 优先于 `auto_threads`。实际线程数 `threads_used` 不超过最宽部位的候选件数，空搜索为 0，允许空部位的全空配装为一个候选。
- `time_limit_ms` 含准备时间，检查发生在候选或整组边界。停止后仍复算已保留结果。超时和主动取消时，各线程已覆盖的组合可能不同，部分结果不能当作全局最优。`execute_json_with_control` 的 `SearchControl` 接收共享的 `&AtomicBool` 和 `&(dyn Fn(SearchProgress) + Sync)`，回调串行发出。调用方可在其他线程设置取消标记。
- `candidates` 是过滤后五部位数量之积。`covered` 等于实际算面板的 `evaluated` 与三个剪枝计数之和。`matched` 是已知通过约束的候选数，按排名剪枝或提前退出时 `matched_is_exact` 为假。`complete` 必须覆盖整个空间，取消和超时分别标为 `cancelled`、`timed_out`。完整搜索结果按分数排序，精确同分时按花、羽、沙、杯、冠五个编号依次升序。
- `verify: true` 对每个合格 DSL 候选逐节点比较直接解释与批量图，`verified` 记录核验数。无论是否启用该选项，所有保留结果都重新组装装备并走直接复算，`rechecked` 记录复算数。出现差异会报错并指向装备编号。面板目标附带 `rows[].panel`。

## 自动线程与计分

原生单人配装和面板寻优页面传入 `auto_threads: true`。Rust 先过滤库存、编译目标，再按候选数和每套实际要算的内容选线程。多个表达式引用同一个已绑定命中时只计一次。阈值按本机预热对照确定，不影响评分和筛选。

| 目标 | 开始并行的候选数 | 桌面允许使用 6 线程的候选数 |
| --- | ---: | ---: |
| 额外面板状态、至少 4 个不同命中或至少 32 个标量节点 | 2,048 | 16,384 |
| 其余伤害和自定义目标 | 4,096 | 32,768 |
| 面板寻优 | 8,192 | 65,536 |

小于起点时使用 1 线程。达到起点后上限为 4，桌面大任务上限为 6，Android 和 iOS 上限始终为 4。自动策略同时受系统可用并行度限制。显式指定线程数仍可用于对照。

有界搜索指定套装时，先按部位统计每类套装的件数，复用套装可达性判定，按能满足套装条件的组合数量选线程。缺失部位只有一个空选项。例子中每个部位有一件 A 和九件 B，要求四件 A 或同名的 A 两件加两件，十万套中只有 `5 × 9 + 1 = 46` 套可行，走单线程。覆盖数仍为十万。显式穷举会访问所有组合，仍按原候选数调度。面板上下限和排名剪枝量与词条分布相关，调度前无法精确获知，强剪枝时开多线程也可能变慢。

普通无约束的优化搜索按连续区间分配任务，保留部位顺序，复用前四个部位已有的词条和。套装在读入时查表，实际穿戴时才按首次出现顺序应用效果或报告未知套装。只限制套装且无需面板区间时，只按是否属于所需套装分组。每套仍单独结算完整装备效果。

单面板目标复用资格筛选的面板。连续同状态、同伤害条件且仅攻击倍率和技能标识不同的普通伤害可共用乘区，每段单独求值，保留加法顺序。下落攻击、额外动态换算和星月直伤不走该复用。直接解释器逐次计算原命中，保留结果仍逐套核验。

## 剪枝范围

按部位分成同套装的候选组。双套装约束同时检查能放入第一套、第二套与两套并集的部位数，避免一件占用两个位置。五个套装名确定后，按每个属性在主副词条中的位置分别计算上下限，缺失贡献取零。保留同属性连续相加的顺序，支持负词条和重复词条。面板、伤害、DSL、配装和词条收益采用相同的部位次序，先累加同属性的圣遗物词条，再应用套装和换算，明细仍保留每件来源。

不限套装时，大库存按五个部位的同套关系分组。同套的部位共享真实套装名，落单的部位必须来自互不相同且未占用的套装。每组用词条上下界估算可达分数，各线程维护自己的前百并共享已确定的分数门槛。只有整组的最优可能分数低于门槛，或同分且装备编号也排不进结果，才能按排名排除。最终按同一比较器合并。

面板、内置技能、命名目标和可证明单调的 DSL 可以使用排名剪枝。计算先核对完整求值图，包括零权重项和未选中的分支。单调表达式取乐观面板，内置目标还可按原运算次序使用区间。例如爱诺按部位合并实际可达的充能值，对原始幂函数建立前缀最大值。普通与激化伤害来自同一击时，同时保留两项范围和两者之差的舍入误差范围。词条敏感度只用于决定先拆哪组，不参与结果分数和排除判定。不能证明上界时继续计算候选，保留原来的报错定位。

### V2 自定义公式的区间剪枝

自定义公式可以从 `source` 或 `goal.use_dsl` 传入。能用单个乐观面板证明上界的伤害公式仍走原路径。其余公式可复用内置目标的区间求值，包括纯属性、伤害与属性之差、命名状态下的命中。各状态分别计算装备面板区间，减法用左项上限减右项下限。预检会检查所有节点，包括未选中的分支。自定义公式中含变量分母，或无法证明整个表达式安全时，不按排名排除候选。评分、同分规则与前百复算保持不变。

[自定义搜索对照](../../../../kuutar_core/tests/search_parallel.rs) 用五个部位各八件的合成库存制造精确同分，检查三类目标均发生排名剪枝，并逐行核对单线程穷举的前百编号、排名和分数。

## 全角色计时

[计时脚本](../../../../beta-tools/native-baseline/roster-search.mjs) 使用 Node 22 以上和原生 Release 可执行文件。命令中的 `$inputFile` 指向本机导出文件，`$exe` 指向 `kuutar_core.exe`。原始库存和临时报告只在本地使用。

```powershell
node beta-tools/native-baseline/roster-search.mjs --input $inputFile --binary $exe --output .cache/test/native-search/roster.json
```

脚本按原生页面的目标顺序选择角色默认目标，无专属目标时使用首个通用目标。已有预设保留角色、武器与 BUFF，其他角色采用新建角色设置。默认使用未忽略且至少 16 级的圣遗物，不限套装和主词条，自动调度，返回前 100 套。每个角色预热一次，记录 7 轮耗时并逐行核对结果。完整请求时间包括序列化、原生进程通信和返回解析，核心时间单独记录。可用 `--roles Aino,Alhaitham` 指定范围。

## V1 回归验证

[线程对照](../../../../kuutar_core/tests/search_parallel.rs) 用同一份合成装备对照单段、重复引用、多段、多状态、长公式和面板，逐行核对前百结果及线程数。另覆盖过滤后缩小、显式线程优先、升序同分和未知套装。Windows x64 和六核 Android 15 x86_64 模拟器均运行这四项，移动端上限为四线程。ARM64 只验证了原生库构建。

[组合遍历](../../../../kuutar_core/tests/search_enumeration.rs) 覆盖缺槽、尾部拆块、套装计数及可行数量调度。[评分图](../../../../kuutar_core/tests/search_graph.rs) 覆盖不同加成和反应的合并边界，并保留非法表达式定位。[页面请求](../../../../tests/native-optimize.test.mjs) 通过模拟原生通信核对自动调度字段及错误、取消和进度处理。

```powershell
$env:CARGO_TARGET_DIR = Join-Path (Get-Location) '.cache/test/native-search'
cargo +stable test --offline --locked --manifest-path kuutar_core/Cargo.toml --release --test search_parallel --test search_enumeration --test search_graph
node --test tests/native-optimize.test.mjs
```

## 优化前的合成对照

Windows x64，Intel Family 6 Model 198，20 个逻辑处理器，Rust stable 1.97.1，MSVC release。仅测库和本地命令行。未核对应用内页面、安卓设备或存档迁移。

```powershell
$env:CARGO_TARGET_DIR = Join-Path (Get-Location) '.cache/test/native-search'
cargo +stable test --offline --locked --manifest-path kuutar_core/Cargo.toml --release --test search --test search_timing -- --include-ignored --nocapture --test-threads=1
node beta-tools/native-search.mjs "$env:CARGO_TARGET_DIR/release/kuutar_core.exe"
```

[搜索测试](../../../../kuutar_core/tests/search.rs) 中 10 项通过，覆盖单次伤害逐套对照、装备换序、精通门槛、全部七项区间、同分、条件反转、收益、仓库排除、取消与限时。另用调试构建复核 `single` 5 项、`equipment` 4 项，未在此轮重跑两项外部参考矩阵。[独立核对脚本](../../../../beta-tools/native-search.mjs) 读取组合内核公开单次接口，逐套比较原生结果。普通、单个命名状态、同一状态三次和三个同值状态四种目标合计 4,096 个分数，最大绝对差 7.28 × 10⁻¹²。前 100 套编号集合一致。最佳编号 `[2,6,12,14,18]`，原生得分 16947.26133009655。

与留档的组合内核相比，第 60 至 62、96 至 97 名内有次序变化。原始公开接口对同一份 `[4,8,12,14,17]` 反复求值会得到 14085.169929570022 或 14085.169929570025。原生穷举、单线程和四线程按同一目标复算，前百编号次序与分数完全相同。比较器没有引入近似相等规则。

### 计时

[本机计时](../../../../kuutar_core/tests/search_timing.rs) 在同一进程中运行。每个格子依次列出准备、批量计算和复算构建返回值所用微秒，排除外层 JSON 解码、传输和打印。`verify` 关闭，每次返回的 100 套仍全部复算。首个普通穷举请求含初始化，耗时 3342 / 343 / 89 微秒。下表取各自随后 11 次中位数，供本机复测参考。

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
