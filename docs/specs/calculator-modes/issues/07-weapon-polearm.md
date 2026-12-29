# P1-07　长柄武器佩戴者被动

Status: needs-triage

## 给核对代理的任务

负责长柄武器 43 把。只读核对并返回报告，代码和测试由 P0 统一处理。按下表每个 ID 查一遍，优先处理会改变当前伤害或最优配装排名的疑点。已确认项可按 ID 合并报告，缺口、冲突和待决项逐条写。

简化模式比较同一代表技能一次命中的期望伤害。目标以预设或当前五件为基准，指定套装只约束仓库搜索。队友有预设时换套保留五件词条，跳过预设时只指定套装。等级、命座、天赋、武器及精炼从角色资料读取。仅对确实需要且缺失的来源面板提问，手填值为最终值。常用场景无需玩家调参。不要用手动默认值证明触发，也不要把编队顺序视为施放顺序。

## 需要查清的事

- 逐把区分固定属性、自身条件被动、团队效果、无关本次伤害。已能按等级精炼读取的属性只标已覆盖。
- 重点核对护摩半血与胡桃、薙草开大与雷电将军、决斗之枪敌人数、息灾前后台、渔获命中类型。区分预设保存的手动参数与本次场景能证明的状态。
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
分组 P1-07 ｜对象 ID ｜效果 ID 或命中索引 ｜结论状态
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
| `EngulfingLightning` | 薙草之稻光 | `rate` |
| `SkywardSpine` | 天空之脊 | — |
| `PrimordialJadeWingedSpear` | 和璞鸢 | `stack, full_rate` |
| `CalamityQueller` | 息灾 | `stack, backend_rate` |
| `StaffOfHoma` | 护摩之杖 | `be50_rate` |
| `VortexVanquisher` | 贯虹之槊 | `stack, shield_rate` |
| `PrototypeStarglitter` | 试作星镰 | `stack` |
| `LithicSpear` | 千岩长枪 | `liyue_count` |
| `KitainCrossSpear` | 喜多院十文字 | — |
| `TheCatch` | 「渔获」 | — |
| `FavoniusLance` | 西风长枪 | — |
| `DragonspineSpear` | 龙脊长枪 | — |
| `DragonsBane` | 匣里灭辰 | `rate` |
| `Deathmatch` | 决斗之枪 | `ge2` |
| `CrescentPike` | 流月针 | — |
| `BlackcliffPole` | 黑岩刺枪 | `stack` |
| `WavebreakersFin` | 断浪长鳍 | `energy` |
| `RoyalSpear` | 宗室猎枪 | — |
| `Halberd` | 钺矛 | — |
| `BlackTassel` | 黑缨枪 | `rate` |
| `WhiteTassel` | 白缨枪 | — |
| `IronPoint` | 铁尖枪 | — |
| `BeginnersProtector` | 新手长枪 | — |
| `Moonpiercer` | 贯月矢 | `rate` |
| `MissiveWindspear` | 风信之锋 | `rate` |
| `StaffOfTheScarletSands` | 赤沙之杖 | `stack` |
| `BalladOfTheFjords` | 峡湾长歌 | `use_effect` |
| `RightfulReward` | 公义的酬报 | — |
| `ProspectorsDrill` | 勘探钻机 | `stack` |
| `DialoguesOfTheDesertSages` | 沙中伟贤的对答 | — |
| `CrimsonMoonsSemblance` | 赤月之形 | `rate1, rate2` |
| `LumidouceElegy` | 柔灯挽歌 | `stack` |
| `FootprintOfTheRainbow` | 虹的行迹 | `rate` |
| `MountainBracingBolt` | 镇山之钉 | `rate` |
| `TamayurateiNoOhanashi` | 且住亭御咄 | `rate` |
| `FracturedHalo` | 支离轮光 | `after_skill_burst, has_shield` |
| `SymphonistOfScents` | 香韵奏者 | `off_field_rate, sweet_echoes_rate` |
| `BloodsoakedRuins` | 血染荒城 | `after_burst_rate, elegy_active` |
| `SacrificersStaff` | 圣祭者的辉杖 | `stack` |
| `ProspectorsShovel` | 掘金之锹 | `moon_state` |
| `DisasterAndRemorse` | 灾悔 | `rate_wushe, rate_wuyu, is_secret_arts` |
| `Frostbreath` | 寒息 | `active, rate, energy_rate` |
| `SongOfTheVigil` | 戍望谣歌 | `stellar_active, rate, energy_rate` |
