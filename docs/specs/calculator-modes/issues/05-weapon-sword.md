# P1-05　单手剑佩戴者被动

Status: needs-triage

## 给核对代理的任务

负责单手剑 60 把。只读核对并返回报告，代码和测试由 P0 统一处理。按下表每个 ID 查一遍，优先处理会改变当前伤害或最优配装排名的疑点。已确认项可按 ID 合并报告，缺口、冲突和待决项逐条写。

简化模式比较同一代表技能一次命中的期望伤害。目标以预设或当前五件为基准，指定套装只约束仓库搜索。队友有预设时换套保留五件词条，跳过预设时只指定套装。等级、命座、天赋、武器及精炼从角色资料读取。仅对确实需要且缺失的来源面板提问，手填值为最终值。常用场景无需玩家调参。不要用手动默认值证明触发，也不要把编队顺序视为施放顺序。

## 需要查清的事

- 逐把区分固定属性、自身条件被动、团队效果、无关本次伤害。已能按等级精炼读取的属性只标已覆盖。
- 重点核对雾切印记层数、黎明神剑生命线、圣显之钥层数、西福斯取值、岩峰巡歌和苍古触发。区分预设保存的手动参数与本次场景能证明的状态。
- 对每个有歧义的字段说明触发、重置、持续、上限和精炼影响。随机、敌人距离、先后手、受击等不可从阵容推出时列为待决，不把满层当成事实。
- 队友佩戴时先核对自身面板是否改变。已有团队增益的受益者和转移规则交给 04。发现目录外的团队效果，写清武器 ID、依据和缺少的入口。

**对照案例**　同一角色与精炼，改变一个条件，给出命中类型匹配和不匹配时的面板或伤害差异。

## 可核对的依据

先看仓库的 `AGENTS.md`、`docs/dev/formula-scope.md`、`src/algorithms/simple-calculation.mjs`、`src/native/simple-calculation.mjs`。本组再查 src/assets/weapon.js、kuutar_core/src/equipment/weapons、kuutar_core/src/equipment/fields.rs、tests/expanded-weapons.test.mjs。目录原始字段在 `src/assets/_gen_*.js`，名称取自 `src/i18n/generated/zh-cn.json`。目录存在只说明有对应条目。不能访问仓库时明确写未核对源码，不虚构实现或引用。

## 交付格式

1. 先报覆盖数，按「已确认」「建议规则」「待拍板」「证据不足」「不适用」分组列出 ID。发现表外项单列。
2. 每个需要处理的条件复制以下格式。游戏机制事实与简化场景建议分开写。缺少依据的值留空，注明缺什么。对需要取舍的情形给选项和对结果的影响。
3. 给关键结论一个生效例和一个失效例，列出可独立复核的数值、表达式或预期生效名单。仅用合成输入。

```text
分组 P1-05 ｜对象 ID ｜效果 ID 或命中索引 ｜结论状态
触发者和触发动作 ｜受益者与前后台 ｜元素及伤害类型 ｜失效条件
所需字段及来源 ｜取值时点 ｜单位、层数与上限 ｜同类叠加或互斥
已有规则与证据（文件及定位或公开资料链接）
可自动推导的条件 ｜场景建议及理由 ｜仍需用户决定的具体问题
生效例和预期 ｜失效例和预期
```

## 逐项核对表

横线表示目录未列出配置字段。无字段的被动仍可能需要触发判断。

| 武器 ID | 武器 | 佩戴者配置字段 |
| --- | --- | --- |
| `MistsplitterReforged` | 雾切之回光 | `emblem_level` |
| `AquilaFavonia` | 风鹰剑 | — |
| `SummitShaper` | 斫峰之刃 | `stack, shield_rate` |
| `SkywardBlade` | 天空之刃 | — |
| `FreedomSworn` | 苍古自由之誓 | `rate` |
| `PrimordialJadeCutter` | 磐岩结绿 | — |
| `TheFlute` | 笛剑 | — |
| `TheBlackSword` | 黑剑 | — |
| `TheAlleyFlash` | 暗巷闪光 | `rate` |
| `SwordOfDescension` | 降临之剑 | — |
| `SacrificialSword` | 祭礼剑 | — |
| `RoyalLongsword` | 宗室长剑 | — |
| `PrototypeRancour` | 试作斩岩 | `stack` |
| `AmenomaKageuchi` | 天目影打刀 | — |
| `LionsRoar` | 匣里龙吟 | `rate` |
| `IronSting` | 铁蜂刺 | `stack` |
| `FesteringDesire` | 腐殖之剑 | — |
| `FavoniusSword` | 西风剑 | — |
| `CinnabarSpindle` | 辰砂之纺锤 | `rate` |
| `BlackcliffLongsword` | 黑岩长剑 | `stack` |
| `HarbingerOfDawn` | 黎明神剑 | `rate` |
| `FilletBlade` | 吃虎鱼刀 | — |
| `SkyriderSword` | 飞天御剑 | `rate` |
| `DarkIronSword` | 暗铁剑 | `rate` |
| `CoolSteel` | 冷刃 | `rate` |
| `TravelersHandySword` | 旅行剑 | — |
| `SilverSword` | 银剑 | — |
| `DullBlade` | 无锋剑 | — |
| `HaranGeppakuFutsu` | 波乱月白经津 | `stack` |
| `CursedBlade` | 笼钓瓶一心 | `rate` |
| `PrizedIsshinBlade` | 「一心传」名刀 | — |
| `SapwoodBlade` | 原木刀 | `rate` |
| `XiphosMoonlight` | 西福斯的月光 | `rate` |
| `KeyOfKhajNisut` | 圣显之钥 | `stack, rate` |
| `ToukabouShigure` | 东花坊时雨 | `rate` |
| `LightOfFoliarIncision` | 裁叶萃光 | `rate` |
| `WolfFang` | 狼牙 | `e_stack, q_stack` |
| `FinaleOfTheDeep` | 海渊终曲 | `rate1, rate2` |
| `FleuveCendreFerryman` | 灰河渡手 | `rate` |
| `TheDockhandsAssistant` | 船坞长剑 | `stack` |
| `SwordOfNarzissenkreuz` | 水仙十字之剑 | — |
| `SplendorOfTranquilWaters` | 静水流涌之辉 | `stack1, stack2` |
| `UrakuMisugiri` | 有乐御簾切 | `rate` |
| `Absolution` | 赦罪 | `stack` |
| `AthameArtis` | 黑蚀 | `rate, magus` |
| `FluteOfEzpitzal` | 息燧之笛 | `rate` |
| `SturdyBone` | 弥坚骨 | `rate` |
| `PeakPatrolSong` | 岩峰巡歌 | `stack, rate` |
| `CalamityOfEshu` | 厄水之祸 | `rate` |
| `Azurelight` | 苍耀 | `after_skill, zero_energy` |
| `MoonweaverDawn` | 织月者的曙色 | `max_energy` |
| `SerenitysCall` | 谧音吹哨 | `rate, full_moon` |
| `LightbearingMoonshard` | 朏魄含光 | `extra_active, rate` |
| `HereticsMoltenBlade` | 熔猎异端之刃 | `movement_rate, rate` |
| `Emberwell` | 引火之源 | `reaction_active, stellar_active, reaction_rate, stellar_rate` |
| `WhitelakeFrostfeather` | 白湖冬羽 | `stack, rate` |
| `ExaiphanesBlade` | 星锋剑 | `active, resonated_elements, rate` |
| `BeyondTheChrysalis` | 蝶变 | `loyal_rate, rebel_rate, plenty_rate, on_field` |
| `NewBough` | 新枝 | `stacks, radiance, rate` |
| `SilverLight` | 银釭 | `stacks` |
