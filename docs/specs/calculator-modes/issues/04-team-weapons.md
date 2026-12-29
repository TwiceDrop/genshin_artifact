# P1-04　队友武器增益

Status: needs-triage

## 给核对代理的任务

负责团队武器 25 条。只读核对并返回报告，代码和测试由 P0 统一处理。按下表每个 ID 查一遍，优先处理会改变当前伤害或最优配装排名的疑点。已确认项可按 ID 合并报告，缺口、冲突和待决项逐条写。

简化模式比较同一代表技能一次命中的期望伤害。目标以预设或当前五件为基准，指定套装只约束仓库搜索。队友有预设时换套保留五件词条，跳过预设时只指定套装。等级、命座、天赋、武器及精炼从角色资料读取。仅对确实需要且缺失的来源面板提问，手填值为最终值。常用场景无需玩家调参。不要用手动默认值证明触发，也不要把编队顺序视为施放顺序。

## 需要查清的事

- 核对讨龙交接人、苍古／终末／松籁的触发与同系列重叠、狼末血线、千夜的持有者和受益对象。
- 西福斯、晚星、水色、圣显、岩峰、漩流颂歌分别查取值时点、属性来源、是否允许二次转化、上限和层数。不要把穿戴者被动再当成队友增益。
- 白辰、原木刀／森林王器、贯月矢查反应和拾取人。祭星、香韵、鹤鸣、黑蚀、尘光查护盾、治疗、命中类型、魔导资格和前后台。
- 纺夜、霜结、支离、柔风、春潮查月曜或星烁分支、层数和持续条件。其余武器发现目录外团队效果时，由对应武器类型组报告。
- 每条记录武器 ID 与 BUFF ID。精炼和已有养成资料可直接读取，仅标注缺失的事实。

**对照案例**　西福斯给绝缘佩戴者、讨龙切给生命收益目标、漩流颂歌强化开关。区分属性变化与最终命中变化。

## 可核对的依据

先看仓库的 `AGENTS.md`、`docs/dev/formula-scope.md`、`src/algorithms/simple-calculation.mjs`、`src/native/simple-calculation.mjs`。本组再查 kuutar_core/src/buffs/support.rs、kuutar_core/src/support/buffs.rs、kuutar_core/src/equipment/weapons、tests/team-weapon-runtime.test.mjs。目录原始字段在 `src/assets/_gen_*.js`，名称取自 `src/i18n/generated/zh-cn.json`。目录存在只说明有对应条目。不能访问仓库时明确写未核对源码，不虚构实现或引用。

## 交付格式

1. 先报覆盖数，按「已确认」「建议规则」「待拍板」「证据不足」「不适用」分组列出 ID。发现表外项单列。
2. 每个需要处理的条件复制以下格式。游戏机制事实与简化场景建议分开写。缺少依据的值留空，注明缺什么。对需要取舍的情形给选项和对结果的影响。
3. 给关键结论一个生效例和一个失效例，列出可独立复核的数值、表达式或预期生效名单。仅用合成输入。

```text
分组 P1-04 ｜对象 ID ｜效果 ID 或命中索引 ｜结论状态
触发者和触发动作 ｜受益者与前后台 ｜元素及伤害类型 ｜失效条件
所需字段及来源 ｜取值时点 ｜单位、层数与上限 ｜同类叠加或互斥
已有规则与证据（文件及定位或公开资料链接）
可自动推导的条件 ｜场景建议及理由 ｜仍需用户决定的具体问题
生效例和预期 ｜失效例和预期
```

## 逐项核对表

横线表示目录未列出配置字段。无字段的被动仍可能需要触发判断。

| 效果 ID | 名称 | 武器 ID | 配置字段 |
| --- | --- | --- | --- |
| `FreedomSworn` | 苍古自由之誓-「千年的大乐章·抗争之歌」 | `FreedomSworn` | `refine` |
| `AthameArtis` | 黑蚀-白昼之刃 | `AthameArtis` | `refine, magus` |
| `SongOfBrokenPines` | 松籁响起之时-「千年的大乐章·揭旗之歌」 | `SongOfBrokenPines` | `refine` |
| `WolfsGravestone` | 狼的末路-「如狼般狩猎者」 | `WolfsGravestone` | `refine` |
| `ThrillingTalesOfDragonSlayers` | 讨龙英杰谭-「传承」 | `ThrillingTalesOfDragonSlayers` | `refine, ratio` |
| `AThousandFloatingDreams` | 千夜浮梦-「万夜协同」 | `AThousandFloatingDreams` | `refine` |
| `ElegyOfTheEnd` | 终末嗟叹之诗-「千年的大乐章·别离之歌」 | `ElegyOfTheEnd` | `refine` |
| `HakushinRing` | 白辰之环-「樱之斋宫」 | `HakushinRing` | `refine, element, ratio` |
| `SapwoodBlade` | 原木刀/森林王器-「种识之叶」 | `SapwoodBlade / ForestRegalia` | `refine, rate` |
| `Moonpiercer` | 贯月矢-「苏生之叶」 | `Moonpiercer` | `refine, ratio` |
| `XiphosMoonlight` | 西福斯的月光-「镇灵的低语」 | `XiphosMoonlight` | `refine, em` |
| `MakhairaAquamarine` | 玛海菈的水色-「沙上楼阁」 | `MakhairaAquamarine` | `refine, em` |
| `KeyOfKhajNisut` | 圣显之钥-「沉入沙海的史诗」 | `KeyOfKhajNisut` | `refine, hp` |
| `PeakPatrolSong` | 岩峰巡歌-「不凋的盛年」 | `PeakPatrolSong` | `def, refine, rate` |
| `NightweaversLookingGlass` | 纺夜天镜-千年的祷咏歌 | `NightweaversLookingGlass` | `refine, northernmost_runo_active, crescent_verse_active, overlap_rate` |
| `StarcallersWatch` | 祭星者之望-「照夜之镜」 | `StarcallersWatch` | `refine, rate` |
| `GoldenFrostboundOath` | 霜结的誓金枝-「月笼」 | `GoldenFrostboundOath` | `refine, rate, favor_active, moondrift_present, recipient_is_wielder` |
| `WanderingEvenstar` | 流浪的晚星-「白夜皓星」 | `WanderingEvenstar` | `refine, em` |
| `CranesEchoingCall` | 鹤鸣余音-「永续韵声」 | `CranesEchoingCall` | `refine, rate` |
| `AngelosHeptades` | 尘光七谕-「先导之光」 | `AngelosHeptades` | `refine, atk, secret_arts_offfield` |
| `SymphonistOfScents` | 香韵奏者-「甘美回奏」 | `SymphonistOfScents` | `refine, rate` |
| `FracturedHalo` | 支离轮光-「流电圣敕」 | `FracturedHalo` | `refine, rate, edict_active` |
| `VodyanitsaSignature` | 漩流颂歌（队友武器特效） | `HymnOfTheMaelstrom` | `hp, on_field, refine, stacks, boosted` |
| `BreezeborneRefrainSupport` | 柔风游弦·蛇信的死毒 | `BreezeborneRefrain` | `refine, rate` |
| `TorrentsOfSpringSupport` | 春潮·侍者的律准 | `TorrentsOfSpring` | `refine, stellar_hit` |
