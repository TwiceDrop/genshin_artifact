# 单人装备对照

适用范围为 7.3.00 的[目录](catalog.json)。[基础值](growth.md)独立核对，以下结果另含装备被动、套装件数、覆盖率与来源。所有输入均为合成数据。平台为 Windows x64、Node 24.19.0、Rust stable，未改生产入口。

## 已核对的范围

[面板与命中样例](../../../../beta-tools/native-baseline/equipment-reference.mjs) 为每个目录名生成下表各行请求，调用现有组合内核的公开入口。[Rust 测试](../../../../native-kernel/tests/equipment.rs) 用同一输入调用 `execute_json`。按 17 个面板字段逐项比较，并分别核对普攻、重击、下落、战技、爆发的非暴击、暴击与期望。数值容差为 `1e-8 × max(1, |参考值|)`。装备元数据 `weapon_effects` 和 `weapon_precision` 不参与面板求和。

| 目录 | 角色 | 索引 | 面板 | 命中 | 结果 |
| --- | --- | --- | ---: | ---: | --- |
| 单手剑 60 | 凯亚 | 0、5、7、10、11 | 296 | 1480 | 全部一致 |
| 双手剑 47 | 玛薇卡 | 0、4、5、8、19 | 235 | 1175 | 全部一致 |
| 长柄 43 | 香菱 | 0、8、9、12、13 | 215 | 1075 | 全部一致 |
| 弓 52 | 安柏 | 0、6、7、10、11 | 260 | 1300 | 全部一致 |
| 法器 57 | 茜特菈莉 | 0、3、4、8、10 | 285 | 1425 | 全部一致 |
| 套装 65 | 凯亚，另有安柏弓箭对照 | 同上，弓箭对照省去下落 | 353 | 1762 | 全部一致 |

武器按精一和精五使用目录默认配置，精二用下限，精三、精四取触发、部分覆盖及其他档位，具体参数以生成脚本为准。`PrizedIsshinBlade` 只有精一。赤角石溃杵、不灭月华、辰砂之纺锤的精三样例另开 150% 独立倍率，核对生命和防御倍率先计入本体。宗室系列按每次未暴击的概率计算暴击间隔，五层后按恒定概率求剩余期望，额外暴击只在攻击时加入。

套装按 1、2、4、5 件分别核对，45 套有配置的套装另测四件时显式空对象和指定参数。祈愿类单部位套装的多件样例仅用于核对计分器，不表示游戏内可获得这套组合。角斗士、乐团和来歆余响另测安柏，并开启 150% 独立倍率。西福斯的月光与绝缘之旗印四件另有独立预期，凯亚 165 精通时充能为 `1 + 0.267 + 0.2 + 0.00036 × 165`，爆发增伤为该值的四分之一。换成相同词条的散件或增加 23 精通分别复算面板、命中、DSL、排名和收益。

## 输入与历史差异

- `artifact_config` 未提供或为 `null` 时按原生默认，来歆余响的覆盖率为 0.5053。显式传入对象（含 `{}`）则按[静态字段](../../../../native-kernel/src/equipment/fields.rs)补齐缺项，包括水仙之梦三层、穹境与纺月满辉，以及另一档余响覆盖率。显式零值保留。冰风迷途四件的额外暴击在命中时加入，幻灭的额外暴击计入实际展示面板。
- 部分装备说明与发布内核不同。下表保留本次公开入口实测行为，交给后续核实。未据此改动旧计算或存档。

| 项目 | 对照结论 |
| --- | --- |
| 12 把扩展武器 | 旧角色使用发布表 90 级副词条加逐级差额。与扩展表的偏移及角色边界见[成长表](growth.md) |
| SturdyBone | 精一满覆盖加 0.16 白值，后续攻击百分比也会乘这项 |
| Predator | 普攻与重击实际增伤为 0.1 加层数 |
| PeakPatrolSong、FlowingPurity | 转换得到的元素增伤也进入物理增伤 |
| MountainBracingBolt | 普通角色实算为七元素加成，爆发也能受益 |
| MoonweaverDawn | 能量上限填 0 时仍按不高于 40 的一档取值 |
| CashflowSupervision | 老角色精一每层普攻实测加 5.2%，每精炼再加 4 个百分点。扩展路径按 16% 起算，待逐角色验证 |
| RingOfYaxche | 实算按生命整千计，覆盖率填 0 仍生效 |
| TheFirstGreatMagic | `diff_count` 为 0 时未出现同元素攻击加成 |
| Cloudforged | 本组 0、1、2 层都只加一档精通 |
| SilvershowerHeartstrings | 层数非零时按整档爆发暴击，`stack3_rate` 未按比例折减 |
| AstralVulturesCrimsonPlumage | 攻击、重击和爆发加成都乘覆盖率 |
| DaybreakChronicles | 魔导开启时实际增伤在原档基础上另乘 1.20、1.25、1.30、1.35、1.40 |
| HeavensGift | 凯亚、前台元素雷、秘仪激活样例的穿戴者只显示冰伤加成，队友前台元素另核 |

## 未核实与未覆盖

上述 1,644 组面板和 8,217 次普通直伤只覆盖表内角色和所列参数，不证明全部被动在所有分支生效。下列范围单列。

- `SwordOfDescension`、`ExaiphanesBlade` 的旅行者与奇偶限定、`Predator` 的埃洛伊限定待对应角色验证。扩展角色的武器替换及不同数据精度待逐角色复核。武器参数使用当前目录字段，历史别名尚未完整接入。未知装备、未登记字段、冲突的双状态交集及不支持的精炼报错。
- 纯初始武器没有被动。只触发其他事件的武器在本次普通直伤里不加额外段。需单独计时或指定受益人的项目包括祭礼和西风系列，以及 TheFlute、AmenomaKageuchi、FilletBlade、TravelersHandySword、SwordOfNarzissenkreuz、SnowTombedStarsilver、PrototypeArchaic、DebateClub、WhiteIronGreatsword、DragonspineSpear、CrescentPike、Halberd、RightfulReward、DialoguesOfTheDesertSages、PrototypeAmber、HakushinRing、Frostbearer、EyeOfPerception、OtherworldlyStory、ThrillingTalesOfDragonSlayers、AshGravenDrinkingHorn、TheViridescentHunt、RecurveBow、Messenger、Trawler、SequenceOfSolitude。其他武器的额外能量、治疗或独立追击同样不在本组命中范围。
- Adventurer、DefendersWill、Gambler、LuckyDog、MaidenBeloved、OceanHuedClam、Scholar、TheExile、TinyMiracle、TravelingDoctor 的四件触发、四套祈愿的持续时间、Lavawalker 和 Thundersoother 的自身抗性、ScrollOfTheHeroOfCinderCity 二件回能未模拟。没有将自身抗性当作敌人减抗。
- 蒸发、融化、其他普通反应、月曜和星烁专属字段不能用普通直伤验证。被动产生的反应加成、角色前后台、同源 BUFF 去重及治疗护盾分支待这些入口分别核实。缺少单人事件输入时，不能从一次面板推断队友广播、快照、次数消耗或持续时间。四人轴另按实际事件验收。

## 复核方式

在仓库根目录运行以下命令。字段生成器默认只读，明确更新目录时才加 `--write`。临时输入、结果与构建缓存放在 `.cache/test/native-equipment/`，用完清理。

```powershell
node beta-tools/native-baseline/equipment-fields.mjs
node beta-tools/native-baseline/equipment-reference.mjs
$env:CARGO_TARGET_DIR = Join-Path (Get-Location) '.cache/test/native-equipment'
cargo +stable test --offline --manifest-path native-kernel/Cargo.toml --test equipment -- --include-ignored
```
