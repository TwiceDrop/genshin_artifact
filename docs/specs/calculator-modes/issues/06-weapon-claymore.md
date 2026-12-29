# P1-06　双手剑佩戴者被动

Status: needs-triage

## 给核对代理的任务

负责双手剑 47 把。只读核对并返回报告，代码和测试由 P0 统一处理。按下表每个 ID 查一遍，优先处理会改变当前伤害或最优配装排名的疑点。已确认项可按 ID 合并报告，缺口、冲突和待决项逐条写。

简化模式比较同一代表技能一次命中的期望伤害。目标以预设或当前五件为基准，指定套装只约束仓库搜索。队友有预设时换套保留五件词条，跳过预设时只指定套装。等级、命座、天赋、武器及精炼从角色资料读取。仅对确实需要且缺失的来源面板提问，手填值为最终值。常用场景无需玩家调参。不要用手动默认值证明触发，也不要把编队顺序视为施放顺序。

## 需要查清的事

- 逐把区分固定属性、自身条件被动、团队效果、无关本次伤害。已能按等级精炼读取的属性只标已覆盖。
- 重点核对焚曜千阳强化状态、螭骨剑层数、狼末目标生命、松籁印记、森林王器拾取。区分预设保存的手动参数与本次场景能证明的状态。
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
分组 P1-06 ｜对象 ID ｜效果 ID 或命中索引 ｜结论状态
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
| `WolfsGravestone` | 狼的末路 | `rate` |
| `SkywardPride` | 天空之傲 | — |
| `TheUnforged` | 无工之剑 | `stack, shield_rate` |
| `SongOfBrokenPines` | 松籁响起之时 | `rate` |
| `RedhornStonethresher` | 赤角石溃杵 | — |
| `Akuoumaru` | 恶王丸 | `energy` |
| `RoyalGreatsword` | 宗室大剑 | — |
| `Whiteblind` | 白影剑 | `stack` |
| `TheBell` | 钟剑 | `rate` |
| `SnowTombedStarsilver` | 雪葬的星银 | — |
| `FavoniusGreatsword` | 西风大剑 | — |
| `KatsuragikiriNagamasa` | 桂木斩长正 | — |
| `SacrificialGreatsword` | 祭礼大剑 | — |
| `SerpentSpine` | 螭骨剑 | `stack` |
| `BlackcliffSlasher` | 黑岩斩刀 | `stack` |
| `Rainslasher` | 雨裁 | `rate` |
| `PrototypeArchaic` | 试作古华 | — |
| `LuxuriousSeaLord` | 衔珠海皇 | — |
| `LithicBlade` | 千岩古剑 | `liyue_count` |
| `SkyriderGreatsword` | 飞天大御剑 | `stack` |
| `DebateClub` | 以理服人 | — |
| `BloodstainedGreatsword` | 沐浴龙血的剑 | `rate` |
| `WhiteIronGreatsword` | 白铁大剑 | — |
| `FerrousShadow` | 铁影阔剑 | `rate` |
| `OldMercsPal` | 佣兵重剑 | — |
| `WasterGreatsword` | 训练大剑 | — |
| `Quartz` | 石英大剑 | `rate` |
| `ForestRegalia` | 森林王器 | `rate` |
| `MakhairaAquamarine` | 玛海菈的水色 | `rate` |
| `BeaconOfTheReedSea` | 苇海信标 | `rate_atk, rate_hp` |
| `MailedFlower` | 饰铁之花 | `rate` |
| `TalkingStick` | 聊聊棒 | `rate1, rate2` |
| `TidalShadow` | 浪影阔剑 | `rate` |
| `PortablePowerSaw` | 便携动力锯 | `stack` |
| `UltimateOverlordsMegaMagicSword` | 「究极霸王超级魔剑」 | `rate` |
| `Verdict` | 裁断 | `stack` |
| `EarthShaker` | 撼地者 | `rate` |
| `FangOfTheMountainKing` | 山王长牙 | `stack` |
| `FruitfulHook` | 硕果钩 | `rate` |
| `AThousandBlazingSuns` | 焚曜千阳 | `rate1, rate2` |
| `MasterKey` | 万能钥匙 | `enable, moon_state` |
| `GestOfTheMightyWolf` | 狼的武功歌 | `stack, ritual_active` |
| `FlameForgedInsight` | 拾慧铸熔 | `uptime` |
| `ATeaspoonOfTranscendence` | 超越之匙 | `atk_active, transcend_stacks` |
| `ForgedByTheGoldenMelody` | 金律铸影 | `state, counterpoint_active, counterpoint_state, rate, counterpoint_rate` |
| `BladeOfAtonement` | 救赎之斩 | `reaction_active, stellar_active, reaction_rate, stellar_rate` |
| `TorrentsOfSpring` | 春潮 | `standard_active, stellar_hit` |
