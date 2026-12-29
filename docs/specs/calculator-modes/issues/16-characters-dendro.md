# P1-16　草元素角色、天赋和命座

Status: needs-triage

## 给核对代理的任务

负责15 个角色条目，13 条角色效果。只读核对并返回报告，代码和测试由 P0 统一处理。按下表每个 ID 查一遍，优先处理会改变当前伤害或最优配装排名的疑点。已确认项可按 ID 合并报告，缺口、冲突和待决项逐条写。

简化模式比较同一代表技能一次命中的期望伤害。目标以预设或当前五件为基准，指定套装只约束仓库搜索。队友有预设时换套保留五件词条，跳过预设时只指定套装。等级、命座、天赋、武器及精炼从角色资料读取。仅对确实需要且缺失的来源面板提问，手填值为最终值。常用场景无需玩家调参。不要用手动默认值证明触发，也不要把编队顺序视为施放顺序。

## 需要查清的事

- 优先核对纳西妲最高精通与二命，白术治疗与反应加成，菈乌玛与月绽放，激化、绽放的触发归属和草共鸣。
- 已有代表命中核对技能索引、伤害类型、反应、附魔、血线、层数、前后台与快照。其他角色只对有明确伤害用途的提出一条代表命中候选，注明依据和命中段。多种打法或没有合适命中时标待决，不自行指定。
- 逐项核对能给队友的技能、突破、命座与特殊身份。列出天赋等级来源、解锁门槛、触发行为、范围、受益人、持续和可取的来源面板。区分基础攻击与总攻击、前台与全队、直接伤害与独立反应。
- 已有武器或套装的触发规则交给对应组，只报与本角色相关的例外。目录没有列出的团队效果注明依据，不把零条目直接当成没有辅助能力。

**对照案例**　选择一个影响本元素常用配队的天赋或命座，给出刚好解锁前后、前后台切换或技能类型不符的对照。

## 可核对的依据

先看仓库的 `AGENTS.md`、`docs/dev/formula-scope.md`、`src/algorithms/simple-calculation.mjs`、`src/native/simple-calculation.mjs`。本组再查 src/algorithms/buff-groups/ownership.json、src/algorithms/buff-groups/index.mjs、beta-data/dsl-skill-names.json、kuutar_core/src/skills、kuutar_core/src/effects.json、kuutar_core/src/buffs/support.rs。目录原始字段在 `src/assets/_gen_*.js`，名称取自 `src/i18n/generated/zh-cn.json`。目录存在只说明有对应条目。不能访问仓库时明确写未核对源码，不虚构实现或引用。

## 交付格式

1. 先报覆盖数，按「已确认」「建议规则」「待拍板」「证据不足」「不适用」分组列出 ID。发现表外项单列。
2. 每个需要处理的条件复制以下格式。游戏机制事实与简化场景建议分开写。缺少依据的值留空，注明缺什么。对需要取舍的情形给选项和对结果的影响。
3. 给关键结论一个生效例和一个失效例，列出可独立复核的数值、表达式或预期生效名单。仅用合成输入。

```text
分组 P1-16 ｜对象 ID ｜效果 ID 或命中索引 ｜结论状态
触发者和触发动作 ｜受益者与前后台 ｜元素及伤害类型 ｜失效条件
所需字段及来源 ｜取值时点 ｜单位、层数与上限 ｜同类叠加或互斥
已有规则与证据（文件及定位或公开资料链接）
可自动推导的条件 ｜场景建议及理由 ｜仍需用户决定的具体问题
生效例和预期 ｜失效例和预期
```

## 逐项核对表

横线表示目录未列出配置字段。无字段的被动仍可能需要触发判断。

| 角色 ID | 角色 | 现有代表命中索引及名称 | 角色参数 | 技能参数 |
| --- | --- | --- | --- | --- |
| `AetherDendro` | 空(草) | 未开放 | `p1_stacks, burst_transform` | — |
| `Alhaitham` | 艾尔海森 | 未开放 | `c2_stack, c4_stack, c6_rate` | `under_e` |
| `Baizhu` | 白术 | 未开放 | `hp_below_50` | — |
| `Collei` | 柯莱 | 未开放 | `background` | — |
| `Kaveh` | 卡维 | 未开放 | `talent2_stack, c2_rate` | `after_q` |
| `Nahida` | 纳西妲 | 未开放 | `c4_e_count` | `q_bonus, q_bonus_count` |
| `Tighnari` | 提纳里 | 未开放 | `talent1_ratio, c2_ratio` | — |
| `ManekinaDendro` | 奇偶·草 | 未开放 | — | `e_infusion` |
| `Yaoyao` | 瑶瑶 | 未开放 | `c4_rate` | — |
| `Kirara` | 绮良良 | 未开放 | — | — |
| `Emilie` | 艾梅莉埃 | 未开放 | — | `enemy_burn, c2_res_minus, use_c6` |
| `Kinich` | 基尼奇 | 未开放 | — | `hunters_exp` |
| `Nefer` | 奈芙尔 | 未开放 | `talent1_active, full_moon, veil_stacks, c4_shadow_dance_active` | — |
| `Lauma` | 菈乌玛 | 未开放 | `talent1_active, talent2_mode, skill_res_minus_active, pale_hymn_active, grass_count` | `grass_count` |
| `LumineDendro` | 荧-草 | 未开放 | `p1_stacks, burst_transform` | — |

### 角色增益

| 效果 ID | 名称 | 来源 / 目录最低命座 | 配置字段 |
| --- | --- | --- | --- |
| `LaumaTalent1` | 菈乌玛-「月兆祝赐·千籁恩宠」 | Lauma / 0 | `em` |
| `LaumaTalent2` | 菈乌玛-「奉向霜夜的明光」 | Lauma / 0 | `mode` |
| `LaumaSkillResMinus` | 菈乌玛-霜林圣域抗性降低 | Lauma / 0 | `skill_level, debuff_active` |
| `LaumaBurst` | 菈乌玛-「苍色祷歌」 | Lauma / 0 | `em, skill_level, constellation, full_moon, stacks_available` |
| `LaumaC6` | 菈乌玛-「我愿将这血与泪奉予月明」 | Lauma / 6 | `full_moon` |
| `NeferTalent1` | 奈芙尔-「月兆祝赐·廊下暮影」 | Nefer / 0 | `em` |
| `TighnariC4` | 提纳里-「由片叶管窥枯荣」 | Tighnari / 4 | `after_reaction` |
| `NahidaTalent1` | 纳西妲-「净善摄受明论」 | Nahida / 0 | `max_em` |
| `NahidaC2` | 纳西妲-「正等善见之根」 | Nahida / 2 | `def_minus, marked` |
| `KavehQ` | 卡维Q | Kaveh / 0 | `q_level, rate` |
| `BaizhuTalent2` | 白术-「在地为化」 | Baizhu / 0 | `hp, rate` |
| `BaizhuC4` | 白术-「法古观冥」 | Baizhu / 4 | `rate` |
| `EmilieC2` | 艾梅莉埃-「湖光顶调」 | Emilie / 2 | `rate` |

最低命座取自归属表。0 只表示未设命座门槛，突破、技能等级、命中和场上条件仍需核对。
