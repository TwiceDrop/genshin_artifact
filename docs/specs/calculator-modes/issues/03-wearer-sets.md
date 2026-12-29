# P1-03　穿戴者自身圣遗物

Status: needs-triage

## 给核对代理的任务

负责套装 65 套。只读核对并返回报告，代码和测试由 P0 统一处理。按下表每个 ID 查一遍，优先处理会改变当前伤害或最优配装排名的疑点。已确认项可按 ID 合并报告，缺口、冲突和待决项逐条写。

简化模式比较同一代表技能一次命中的期望伤害。目标以预设或当前五件为基准，指定套装只约束仓库搜索。队友有预设时换套保留五件词条，跳过预设时只指定套装。等级、命座、天赋、武器及精炼从角色资料读取。仅对确实需要且缺失的来源面板提问，手填值为最终值。常用场景无需玩家调参。不要用手动默认值证明触发，也不要把编队顺序视为施放顺序。

## 需要查清的事

- 按二件、四件分别判断。无需场景、内核已有固定属性的直接标已覆盖。四种单部位祈愿套无需构造四件套。
- 对比原生自动选项和穿戴者实际条件，重点看冰套附着与冻结、逐影生命变化、饰金人数、黄金剧团后台、魔女叠层、黑曜夜魂、绝缘充能、月曜和星烁。查明哪些设置只是已有手动默认值。
- 核对目标当前穿戴、候选换装、队友模拟换套三种调用。区分只改变穿戴者面板与另发团队效果。团队增益的触发归 02。
- 区分无条件效果、可按队伍推导、需要动作或历史状态的条件。指出可能改变最优配装排名的反例。

**对照案例**　同词条三件换四件，分别满足和不满足触发条件。再给一个 2+2 与同名团队套共存的例子。

## 可核对的依据

先看仓库的 `AGENTS.md`、`docs/dev/formula-scope.md`、`src/algorithms/simple-calculation.mjs`、`src/native/simple-calculation.mjs`。本组再查 kuutar_core/src/support/sets.rs、kuutar_core/src/equipment/sets.rs、src/assets/artifacts/effect-fields.mjs、kuutar_core/tests/single_artifact_effects.rs。目录原始字段在 `src/assets/_gen_*.js`，名称取自 `src/i18n/generated/zh-cn.json`。目录存在只说明有对应条目。不能访问仓库时明确写未核对源码，不虚构实现或引用。

## 交付格式

1. 先报覆盖数，按「已确认」「建议规则」「待拍板」「证据不足」「不适用」分组列出 ID。发现表外项单列。
2. 每个需要处理的条件复制以下格式。游戏机制事实与简化场景建议分开写。缺少依据的值留空，注明缺什么。对需要取舍的情形给选项和对结果的影响。
3. 给关键结论一个生效例和一个失效例，列出可独立复核的数值、表达式或预期生效名单。仅用合成输入。

```text
分组 P1-03 ｜对象 ID ｜效果 ID 或命中索引 ｜结论状态
触发者和触发动作 ｜受益者与前后台 ｜元素及伤害类型 ｜失效条件
所需字段及来源 ｜取值时点 ｜单位、层数与上限 ｜同类叠加或互斥
已有规则与证据（文件及定位或公开资料链接）
可自动推导的条件 ｜场景建议及理由 ｜仍需用户决定的具体问题
生效例和预期 ｜失效例和预期
```

## 逐项核对表

横线表示目录未列出配置字段。无字段的被动仍可能需要触发判断。

| 套装 ID | 套装 | 二件字段 | 四件字段 |
| --- | --- | --- | --- |
| `Adventurer` | 冒险家 | — | — |
| `ArchaicPetra` | 悠古的磐岩 | — | `element, rate` |
| `Berserker` | 战狂 | — | `rate` |
| `BlizzardStrayer` | 冰风迷途的勇士 | — | `critical_bonus` |
| `BloodstainedChivalry` | 染血的骑士道 | — | `rate` |
| `BraveHeart` | 勇士之心 | — | `rate` |
| `CrimsonWitchOfFlames` | 炽烈的炎之魔女 | — | `level` |
| `DeepwoodMemories` | 深林的记忆 | — | `rate` |
| `DefendersWill` | 守护之心 | — | — |
| `EchoesOfAnOffering` | 来歆余响 | — | `rate` |
| `EmblemOfSeveredFate` | 绝缘之旗印 | — | — |
| `FlowerOfParadiseLost` | 乐园遗落之花 | — | `stack` |
| `Gambler` | 赌徒 | — | — |
| `DesertPavilionChronicle` | 沙上楼阁史话 | — | `rate` |
| `GildedDreams` | 饰金之梦 | — | `same_count, diff_count, rate` |
| `GladiatorsFinale` | 角斗士的终幕礼 | — | — |
| `GoldenTroupe` | 黄金剧团 | — | `rate` |
| `HeartOfDepth` | 沉沦之心 | — | `rate` |
| `HuskOfOpulentDreams` | 华馆梦醒形骸记 | — | `level` |
| `Instructor` | 教官 | — | `rate` |
| `Lavawalker` | 渡过烈火的贤人 | — | `rate` |
| `LuckyDog` | 幸运儿 | — | — |
| `MaidenBeloved` | 被怜爱的少女 | — | — |
| `MarechausseeHunter` | 逐影猎人 | — | `stack` |
| `MartialArtist` | 武人 | — | `rate` |
| `NoblesseOblige` | 昔日宗室之仪 | — | `rate` |
| `NymphsDream` | 水仙之梦 | — | `w1, w2, w3, rate` |
| `OceanHuedClam` | 海染砗磲 | — | — |
| `PaleFlame` | 苍白之火 | — | `avg_level, full_rate` |
| `PrayersForDestiny` | 祭水之人 | — | 无四件套 |
| `PrayersForIllumination` | 祭火之人 | — | 无四件套 |
| `PrayersForWisdom` | 祭雷之人 | — | 无四件套 |
| `PrayersToSpringtime` | 祭冰之人 | — | 无四件套 |
| `ResolutionOfSojourner` | 行者之心 | — | — |
| `RealmMirrorNight` | 穹境示现之夜 | — | `moon_state, moon_reaction_bonus` |
| `RetracingBolide` | 逆飞的流星 | — | `rate` |
| `Scholar` | 学士 | — | — |
| `ShimenawasReminiscence` | 追忆之注连 | — | `rate` |
| `SpinMoonSerenade` | 纺月的夜歌 | — | `moon_state, moon_reaction_bonus` |
| `TenacityOfTheMillelith` | 千岩牢固 | — | `rate` |
| `TheExile` | 流放者 | — | — |
| `ThunderingFury` | 如雷的盛怒 | — | — |
| `Thundersoother` | 平息鸣雷的尊者 | — | `rate` |
| `TinyMiracle` | 奇迹 | — | — |
| `TravelingDoctor` | 游医 | — | — |
| `VermillionHereafter` | 辰砂往生录 | — | `rate_q, stack` |
| `ViridescentVenerer` | 翠绿之影 | — | `element, rate` |
| `VourukashasGlow` | 花海甘露之光 | — | `stack` |
| `WanderersTroupe` | 流浪大地的乐团 | — | — |
| `SongOfDaysPast` | 昔时之歌 | — | `regeneration, rate` |
| `NighttimeWhispersInTheEchoingWoods` | 回声之林夜话 | — | `rate1, rate2` |
| `FragmentOfHarmonicWhimsy` | 谐律异想断章 | — | `level` |
| `UnfinishedReverie` | 未竟的遐思 | — | `rate` |
| `ScrollOfTheHeroOfCinderCity` | 烬城勇者绘卷 | — | `elements, rate1, rate2` |
| `ObsidianCodex` | 黑曜秘典 | `set2_rate` | `set4_rate` |
| `LongNightsOath` | 长夜之誓 | — | `level` |
| `FinaleOfTheDeepGalleries` | 深廊终曲 | — | `rate1, rate2` |
| `AubadeOfMorningstarAndMoon` | 晨星与月的晓歌 | — | `rate, is_ascendant_gleam` |
| `ADayCarvedFromRisingWinds` | 风起之日 | — | `rate, is_completed_witch_homework` |
| `HeavensGift` | 天之美赐 | — | `rate, is_completed_witch_homework, is_secret_arts, on_field_element` |
| `DisenchantmentInDeepShadow` | 影中沉凝的幻灭 | — | `rate` |
| `ScarletProof` | 血红之证 | — | `rate` |
| `HeartOfTheFurnace` | 炉火融炼之心 | — | `rate` |
| `EpochalAdvent` | 肇史之遗 | — | `rate` |
| `EmpyreanSojourn` | 遥天奉翠华引 | — | — |
