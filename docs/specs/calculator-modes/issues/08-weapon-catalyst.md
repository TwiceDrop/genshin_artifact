# P1-08　法器佩戴者被动

Status: needs-triage

## 给核对代理的任务

负责法器 57 把。只读核对并返回报告，代码和测试由 P0 统一处理。按下表每个 ID 查一遍，优先处理会改变当前伤害或最优配装排名的疑点。已确认项可按 ID 合并报告，缺口、冲突和待决项逐条写。

简化模式比较同一代表技能一次命中的期望伤害。目标以预设或当前五件为基准，指定套装只约束仓库搜索。队友有预设时换套保留五件词条，跳过预设时只指定套装。等级、命座、天赋、武器及精炼从角色资料读取。仅对确实需要且缺失的来源面板提问，手填值为最终值。常用场景无需玩家调参。不要用手动默认值证明触发，也不要把编队顺序视为施放顺序。

## 需要查清的事

- 逐把区分固定属性、自身条件被动、团队效果、无关本次伤害。已能按等级精炼读取的属性只标已覆盖。
- 重点核对万世流涌大典生命变化、遗祀玉珑前后台、流浪乐章随机分支、千夜浮梦队伍人数、漩流颂歌治疗及强化。区分预设保存的手动参数与本次场景能证明的状态。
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
分组 P1-08 ｜对象 ID ｜效果 ID 或命中索引 ｜结论状态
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
| `LostPrayerToTheSacredWinds` | 四风原典 | `stack` |
| `SkywardAtlas` | 天空之卷 | — |
| `EverlastingMoonglow` | 不灭月华 | — |
| `MemoryOfDust` | 尘世之锁 | `stack, shield_rate` |
| `WindAndSong` | 暗巷的酒与诗 | `rate` |
| `TheWidsith` | 流浪乐章 | `t1_rate, t2_rate, t3_rate` |
| `SolarPearl` | 匣里日月 | `rate1, rate2` |
| `SacrificialFragments` | 祭礼残章 | — |
| `RoyalGrimoire` | 宗室秘法录 | — |
| `PrototypeAmber` | 试作金珀 | — |
| `MappaMare` | 万国诸海图谱 | `stack` |
| `HakushinRing` | 白辰之环 | — |
| `Frostbearer` | 忍冬之果 | — |
| `FavoniusCodex` | 西风秘典 | — |
| `EyeOfPerception` | 昭心 | — |
| `DodocoTales` | 嘟嘟可故事集 | `rate1, rate2` |
| `BlackcliffAgate` | 黑岩绯玉 | `stack` |
| `KagurasVerity` | 神乐之真意 | `stack, full_rate` |
| `OathswornEye` | 证誓之明瞳 | `rate` |
| `MagicGuide` | 魔导绪论 | `rate` |
| `OtherworldlyStory` | 异世界行记 | — |
| `EmeraldOrb` | 翡玉法球 | `rate` |
| `ThrillingTalesOfDragonSlayers` | 讨龙英杰谭 | — |
| `TwinNephrite` | 甲级宝珏 | `rate` |
| `PocketGrimoire` | 口袋魔导书 | — |
| `ApprenticesNotes` | 学徒笔记 | — |
| `AmberBead` | 琥珀玥 | `stack` |
| `FruitOfFulfillment` | 盈满之实 | `stack` |
| `WanderingEvenstar` | 流浪的晚星 | `rate` |
| `AThousandFloatingDreams` | 千夜浮梦 | `same_count, diff_count` |
| `TulaytullahsRemembrance` | 图莱杜拉的回忆 | `stack` |
| `JadeFallsSplendor` | 碧落之珑 | `rate` |
| `SacrificialJade` | 遗祀玉珑 | `rate` |
| `FlowingPurity` | 纯水流华 | `rate1, rate2` |
| `BalladOfTheBoundlessBlue` | 无垠蔚蓝之歌 | `stack` |
| `CashflowSupervision` | 金流监督 | `stack` |
| `TomeOfTheEternalFlow` | 万世流涌大典 | `stack` |
| `CranesEchoingCall` | 鹤鸣余音 | `rate` |
| `AshGravenDrinkingHorn` | 苍纹角杯 | — |
| `RingOfYaxche` | 木棉之环 | `rate` |
| `SurfsUp` | 冲浪时光 | `stack` |
| `WaveridingWhirl` | 乘浪的回旋 | `rate, hydro_count` |
| `StarcallersWatch` | 祭星者之望 | `use_buff, rate` |
| `SunnyMorningSleepIn` | 寝正月初晴 | `rate1, rate2, rate3` |
| `VividNotions` | 溢彩心念 | `rate1, rate2` |
| `NightweaversLookingGlass` | 纺夜天镜 | `northernmost_runo_active, crescent_verse_active, skill_rate, lunar_rate, overlap_rate` |
| `ReliquaryOfTruth` | 真语秘匣 | `false_secret_active, true_moon_active, skill_rate, lunar_rate, overlap_rate` |
| `DawningFrost` | 霜辰 | `rate_charged, rate_skill` |
| `EtherlightSpindlelute` | 天光的纺琴 | `rate` |
| `BlackmarrowLantern` | 乌髓孑灯 | `moon_state` |
| `NocturnesCurtainCall` | 帷间夜曲 | `sacred_wine_uptime` |
| `AngelosHeptades` | 尘光七谕 | `shield_rate` |
| `ClashOfKings` | 群王局戏 | `active, rate` |
| `EchoesOfTheHeart` | 寸心余响 | `reaction_active, stellar_active, reaction_rate, stellar_rate` |
| `HymnOfTheMaelstrom` | 漩流颂歌 | `hp, stacks, boosted, on_field` |
| `WintersHeavyHeart` | 凝雪沉心 | `cryo_count, electro_count, radiance, rate` |
| `StarsealedEdict` | 秘星典谕 | `skill_active, stacks, radiance` |
