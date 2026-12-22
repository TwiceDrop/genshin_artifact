# 四人联合配装与概率计算

[09 任务](../issues/09-team-search.md) · [原生入口](../native.md) · [单人筛选规则](search.md) · [合成月结晶轴](team-lunar-input.json)

## 两个入口

`joint` 和 `joint_batch` 都传 `team`、`inventory`。`team` 沿用单次四人轴的 `rotation` 和四份 `profiles`。所有编号按轴中角色顺序排列，每人依次是花、羽、沙、杯、冠。仅用合成数据的最小调用见[联合搜索测试](../../../../kuutar_core/tests/joint.rs)。

| 请求 | 用法 |
| --- | --- |
| `operation: "joint"` | 从共享库存查找前 `limit` 队，结果在 `results`。可指定 `threads`。默认按期望总伤排序，`metric` 可取 `expectation`、`critical`、`non_critical`，`objective` 可取 `damage`、`dps`。 |
| `operation: "joint_batch"` | `candidates` 直接输入一批 4 × 5 编号矩阵，结果在 `rows`，顺序与输入相同。每组检查编号、部位和二十件互斥。`verify: true` 将每组重构为独立的 `team` 输入，逐路径重新绑定并比较。 |

每队返回 `ids`、期望总伤 `damage`、轴长 `duration`、期望 `dps`、四人期望贡献 `contributions`、全暴和不暴贡献 `critical` 与 `non_critical`、有效概率路径数 `branches` 和权重总和 `probability_mass`。联合搜索另给当前指标的 `value`。`detail: true` 返回各条路径的 `weight` 和逐事件 `report`，批量核对同时比较命中、治疗、随机读取等明细。多分支时明细体积随路径数增加，批量求分默认只累计数值。

## 共享库存与预算

- 顶层 `filter` 和 `roles` 中每人的 `filter`、`constraint` 沿用单人字段，`roles` 共四项。全局排除已穿戴时保留本队四人的装备。每人的 `locked_ids` 按实际部位锁件，`lock_current` 锁住现有编号。锁定冲突、同一部位锁两件或已锁定又被筛掉时给出具体字段。`minimum_artifact_level` 对所有角色生效。
- 默认用各自 `profiles[].artifacts` 读取现有配置。提供 `initial_ids` 时按四份编号读取。未保存、空数组或缺失装备时 `baseline` 为 `null`，搜索照常进行。旧预设的 `-1` 和 `null` 均表示空槽，锁当前装备只锁非空编号。入选队伍仍需二十件互斥装备。基线按原始库存重建，保持和候选相同的时序规则。
- 四人配装按每名角色穿上候选装备后的游戏内面板筛选，与单人配装共用范围判断。生命、攻击、防御和精通按整数比较，百分比按一位小数比较，包含上下限。固定套装加成计入筛选，队伍共鸣和战斗增益仍参与整队评分和战斗面板计算。暴击伤害下限支持 `crit_damage_min` 和 `crit_dmg_min`。
- 每个部位以 16 个角色子集累计互斥分配数，五个部位相乘得到套装限制前的候选数。超过平台整数范围时 `candidate_space_known` 为假，`candidates` 为 0 表示总数未知，仍可按预算计算。游标只维护当前的二十件分配和少量邻近候选。套装需求无法达到时跳过该分支。总量可表示时，通过扣除已选装备计算该分支覆盖的完整分配数。
- `max_evaluations` 限制送进面板检查和计分的整队数量。`time_limit_ms` 限制搜索阶段，支持旧名 `search_duration_ms`，结果数量也可用 `result_count`。计时不含准备基线及入选后的逐队复算。短预算时从第一组满足部位与套装要求的配置开始，轮流尝试各人的单件替换和合法交换，再按原遍历继续并去重。固定次数预算下，各线程领取相同候选序列。定时截断可能落在不同位置。
- 进度和取消复用 `execute_json_with_control`。`evaluated` 是完整检查过的队伍数，`matched` 是满足限制并算完全部概率路径的队伍数。取消时丢弃尚未完成概率积分的队伍，保留已经完成的合法结果。`search_stop_reason` 分为 `exhausted`、`time_limit`、`evaluation_limit` 和 `cancelled`。只有穷尽遍历或精确证明全部分配均已覆盖，且所有领取的候选均完成时，`complete` 与 `search_complete` 才为真。还需有合法结果才会标为 `global_optimum`。部分搜索的 `legal_teams` 返回 `null`。
- 分数相同按二十个编号依次数值升序。每个保留候选都经原生单队入口复算，对比三种分量、各人贡献、总伤、DPS、轴长、分支数与权重总和，差异报错并带候选编号。`rechecked` 是复算数量。

## 候选的状态变化

命中自身的暴击等数值由单次伤害规则取期望。影响将来状态的随机事件按当前路径实际读取的 `Roll.key` 分支。相同事件再次出现必须复用第一次选择。未发生的后续脉冲不参与抽取。候选间可共享静态动作与技能绑定，每次重新生成面板、治疗和随机概率。退款成功可能增加后续脉冲，因此按成功退款前缀重新编轴。缓存只保留当前深度的祖先，治疗判定不复制一份新轴。计算过程中没有按小概率删除路径。

- [概率用例](../../../../kuutar_core/tests/joint_probability.rs) 将四命爱可菲短轴限制为 3 个治疗判定。换冠后概率从 24.2% 改为 55.3%，再升至 100%，分别有 8、8、1 条有效路径。逐个枚举布尔组合后，总伤和每个人的期望贡献均一致。最后换回第一件装备，明细与初次完全相同。
- 六命 Mitya 在信标短轴上没有退款时触发 5 次脉冲，有退款时可触发第 6 次。共 63 条实际路径，命中数为 38 或 39。对照完整的 64 个六位选择串，并用前五次均不返还的概率 `0.66⁵` 单独复核，期望总伤 232797.56976438942。
- 二命芙宁娜在 2.5 秒重击切换，歌者第一次治疗发生在第 63 帧后。生命沙和攻击沙的后续间隔分别为 105 和 109 帧。5.35 秒结束时前者触发两次，后者一次。
- [冰套用例](../../../../kuutar_core/tests/joint_equipment.rs) 用同一命中的可冻结与不可冻结两个目标比较三件、四件和再次三件。原有手填暴击加成及编轴标志不会重复计入。二件冰伤保留，四件暴击按该目标命中前的冰附着和冻结状态决定。

## CPU 核对记录

Windows x64，Intel Family 6 Model 198，20 个逻辑处理器，Rust stable 1.97.1，MSVC release。开发机上的合成测试，未用用户库存。

```powershell
$env:CARGO_TARGET_DIR = Join-Path (Get-Location) '.cache/test/native-joint'
cargo +stable test --offline --locked --manifest-path kuutar_core/Cargo.toml --release --features numeric --test joint --test joint_probability --test joint_equipment -- --test-threads=1
cargo +stable test --offline --locked --manifest-path kuutar_core/Cargo.toml --release --features numeric --lib joint::
node beta-tools/native-joint.mjs "$env:CARGO_TARGET_DIR/release/kuutar_core.exe"
& .\beta-tools\native-joint-cpu.ps1 -Executable "$env:CARGO_TARGET_DIR/release/kuutar_core.exe" -Count 1024
```

8 项联合搜索、3 项候选概率与生命、6 项[装备时序与换装](equipment-axis.md)、3 项内部概率及分配计数测试通过。两名角色从三件沙中选择的 6 种队伍与独立双循环逐套核对，单线程、三线程的顺序与贡献完全一致。复核 4 组既有月结晶样例。启用 `numeric` 此处只确认相同 CPU 测试仍然通过。

[合成批量核对](../../../../beta-tools/native-joint.mjs) 每轴构造 40 件装备，每套 20 个不同编号。三轴各 128 队全部与重新绑定的单队结果一致，另选四队比较逐事件记录，共 1,036 条命中。[工作集计数脚本](../../../../beta-tools/native-joint-cpu.ps1) 以同一生成器另取每轴 1,024 队，用独立进程单线程执行显式批量入口，关闭复算和明细。计分时间包括按编号取装备和状态求值，排除进程启动、解码和输出。峰值为进程存活期间每 2 毫秒所读峰值工作集计数器的最大值，可能漏掉退出前的最后一次增长。

| 轴 | 准备微秒 | 计分微秒 | 队／秒 | 观测峰值工作集（字节） |
| --- | ---: | ---: | ---: | ---: |
| 月结晶 | 4630 | 93149 | 10993 | 14749696 |
| 冻结歌队 | 4035 | 125270 | 8174 | 15302656 |
| 信标 | 888 | 74046 | 13829 | 10698752 |

表中吞吐和内存为引入完整装备时序前的 CPU 基线。装备接入后，三轴各 128 个候选及逐事件记录均已重新核对。原有 1,024 队计时仍保留作参考。GPU、混合执行与双端环境分别验收。
