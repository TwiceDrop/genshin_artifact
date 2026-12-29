# P1-09　弓佩戴者被动

Status: needs-triage

## 给核对代理的任务

负责弓 52 把。只读核对并返回报告，代码和测试由 P0 统一处理。按下表每个 ID 查一遍，优先处理会改变当前伤害或最优配装排名的疑点。已确认项可按 ID 合并报告，缺口、冲突和待决项逐条写。

简化模式比较同一代表技能一次命中的期望伤害。目标以预设或当前五件为基准，指定套装只约束仓库搜索。队友有预设时换套保留五件词条，跳过预设时只指定套装。等级、命座、天赋、武器及精炼从角色资料读取。仅对确实需要且缺失的来源面板提问，手填值为最终值。常用场景无需玩家调参。不要用手动默认值证明触发，也不要把编队顺序视为施放顺序。

## 需要查清的事

- 逐把区分固定属性、自身条件被动、团队效果、无关本次伤害。已能按等级精炼读取的属性只标已覆盖。
- 重点核对若水敌人距离、阿莫斯飞行时间、飞雷印记、冬极白星命中种类、终末叠层。区分预设保存的手动参数与本次场景能证明的状态。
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
分组 P1-09 ｜对象 ID ｜效果 ID 或命中索引 ｜结论状态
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
| `PolarStar` | 冬极白星 | `stack` |
| `ThunderingPulse` | 飞雷之弦振 | `stack` |
| `ElegyOfTheEnd` | 终末嗟叹之诗 | `rate` |
| `SkywardHarp` | 天空之翼 | — |
| `AmosBow` | 阿莫斯之弓 | `stack` |
| `AlleyHunter` | 暗巷猎手 | `stack` |
| `TheViridescentHunt` | 苍翠猎弓 | — |
| `TheStringless` | 绝弦 | — |
| `SacrificialBow` | 祭礼弓 | — |
| `Rust` | 弓藏 | — |
| `RoyalBow` | 宗室长弓 | — |
| `Predator` | 掠食者 | `stack` |
| `PrototypeCrescent` | 试作澹月 | `rate` |
| `MouunsMoon` | 曚云之月 | `energy` |
| `MitternachtsWaltz` | 幽夜华尔兹 | `rate1, rate2` |
| `Hamayumi` | 破魔之弓 | `rate` |
| `FavoniusWarbow` | 西风猎弓 | — |
| `CompoundBow` | 钢轮弓 | `stack` |
| `BlackcliffWarbow` | 黑岩战弓 | `stack` |
| `WindblumeOde` | 风花之颂 | `rate` |
| `RavenBow` | 鸦羽弓 | `rate` |
| `RecurveBow` | 反曲弓 | — |
| `Messenger` | 信使 | — |
| `SharpshootersOath` | 神射手之誓 | `rate` |
| `Slingshot` | 弹弓 | `is_effect, rate` |
| `SeasonedHuntersBow` | 历练的猎弓 | — |
| `HuntersBow` | 猎弓 | — |
| `EbonyBow` | 黑檀弓 | `rate` |
| `AquaSimulacra` | 若水 | `is_enemy_around` |
| `FadingTwilight` | 落霞 | `state` |
| `HuntersPath` | 猎人之径 | `rate` |
| `Trawler` | 竭泽 | — |
| `KingsSquire` | 王下近侍 | `rate` |
| `IbisPiercer` | 鹮穿之喙 | `stack` |
| `TheFirstGreatMagic` | 最初的大魔术 | `same_count, diff_count` |
| `ScionOfTheBlazingSun` | 烈阳之嗣 | `rate` |
| `SongOfStillness` | 静谧之曲 | `rate` |
| `RangeGauge` | 测距规 | `stack` |
| `Cloudforged` | 筑云 | `stack` |
| `SilvershowerHeartstrings` | 白雨心弦 | `stack, stack3_rate` |
| `ChainBreaker` | 碎链 | `count` |
| `FlowerWreathedFeathers` | 缀花之翎 | `stack` |
| `AstralVulturesCrimsonPlumage` | 星鹫赤羽 | `rate, different_count` |
| `RainbowSerpentsRainBow` | 虹蛇的雨弦 | `uptime` |
| `SequenceOfSolitude` | 冷寂迸音 | — |
| `SnareHook` | 罗网勾针 | `enable, moon_state` |
| `DaybreakChronicles` | 黎明破晓之史 | `rate, magus` |
| `GoldenFrostboundOath` | 霜结的誓金枝 | `rate, rate2` |
| `JadeVista` | 悬黎千钧 | `same_count, diff_count, rate` |
| `CovenantOfFrostAndSnow` | 霜雪誓约 | `active, rate` |
| `BreezeborneRefrain` | 柔风游弦 | `rate` |
| `Silverdawn` | 银昼 | `silverdawn` |
