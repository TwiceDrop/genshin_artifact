# P1-11 火元素角色、天赋和命座核对

覆盖 [原单](../issues/11-characters-pyro.md) **21 个角色 ID、28 个效果 ID**。6 个代表命中，2 名已开放队友，4 条效果已由简化模式发出。仅做静态核对，合成例均为独立预期。

**简化模式**　火目标有水队友就按蒸发。胡桃按开战技半血重击，玛薇卡沿用 200 战意，迪卢克取首段斩击。建议旋火轮按常用攻击增益就绪、切后台后命中计算。

**专业模式**　其他战意值、拾取辣椒、换人顺序及附着差异留给具体打法。 下文的时长、先后和失效例用于核对机制，不增加简化模式的提问或动作模拟。见[七组统一口径](00-index.md)。

**应核对的冲突**　半血胡桃不满足零命班尼特的生命门槛。一命后解除限制。旋火轮可保留施放时的攻击，但在后台不享受夜兰的动态前台增伤。

## 状态索引

每个 ID 按最需要处理的事项归一类。已确认指命中或规则有依据，接入状态另列。仅候选、无足够证据和本期不适用的 ID 不计入现有支持。

| 状态 | 角色 ID | 效果 ID |
|---|---|---|
| 已确认 | Amber、HuTao、Xiangling、Bennett | AmberC6、BennettC6、HuTaoTalent1、XianglingC1、XianglingC6、KleeC2、ThomaC6、XinyanC4、XinyanTalent2、YoimiyaTalent2 |
| 建议规则 | Mavuika、AetherPyro、LuminePyro、Lyney、Thoma、Yoimiya、Gaming、Arlecchino、Chevreuse、Nicole | XianglingTalent2、BennettQ、KleeC6、ChevreuseTalent1、ChevreuseTalent2、ChevreuseC6、MavuikaC2、DurinTalent2、DurinC1、DurinC2、DurinC6、NicoleE、NicoleC2、NicoleC4、NicoleC6 |
| 其他打法 | Dehya、Durin、Klee、Xinyan、Yanfei | MavuikaTalent2 |
| 证据不足 | Diluc、ManekinaPyro | — |
| 不适用 | — | KleeC1、ThomaTalent1 |

## 现有命中与实际取值

- [场景](../../../../src/algorithms/simple-calculation.mjs) 的 `simpleScene` 一律按一次期望、无外部附魔。火目标有水队友就选蒸发，否则普通。这里是场景约定，未检验水附着、元素附着冷却或消耗先后。例如水底的胡桃重击能反向蒸发，水底已被前一击消耗则不能。若要表现融化，必须另定冰底场景。队员排列不提供动作先后。
- [调用方](../../../../src/pages/NewArtifactPlanPage/useSimpleCalculation.js) `prepare` 从[角色技能默认配置](../../../../src/composables/character.ts)读取 [configSkill](../../../../src/assets/_gen_character.js)。角色参数沿用所选资料，场景显式覆盖胡桃血线。下表以 [DSL 行名](../../../../beta-data/dsl-skill-names.json) 与 [Kuutar 技能表](../../../../kuutar_core/src/skills/tables.json) 的角色键及行号为定位。倍率取对应天赋显示等级 10，未计加成、双暴、敌人和反应。
- 角色突破 A1、A4 分别指突破一、四，20、60 级临界点要看是否已突破。C 为来源命座，普攻、战技、爆发分别取 skill1、skill2、skill3。下文 E、Q 表示战技、爆发。资料中天赋索引加一转显示等级，已有命座加级不重复加。百分比攻击按受益者基础攻击算，固定攻击直接相加。

| 对象与行 | 机制和独立预期 | 当前实现、场景建议与反例 |
|---|---|---|
| [`Amber`](https://keqingmains.com/q/amber-quickguide/) 6 Charged2 | 前台满蓄力单箭，火重击，223.2%。不默认弱点、暴击、已有弱点命中加攻或第二箭 | [characters.rs](../../../../kuutar_core/src/characters.rs) A1 暴击只给 Q。C6 须先 Q，`manual_detonation` 只改兔兔伯爵。未满蓄的 5 不代替 6 |
| [`HuTao`](https://library.keqingmains.com/characters/pyro/hu-tao) 7 Charged | 前台 E 状态内重击，242.57%。进入 E 时取生命上限，E10 加攻 min(生命上限×6.26%, 基础攻击×4)。命中时 A4 且生命≤50% 另加 33% 火伤 | [pyro.rs](../../../../kuutar_core/src/skills/pyro.rs) 与 [ordinary.rs](../../../../kuutar_core/src/skills/ordinary.rs)。`le_50=true` 已指定，`after_e=true` 目前来自默认。建议显式绑定两者。30000 生命、700 白值加 1878，50000 生命封顶 2800。51% 血没 A4，E 结束则基础行回到物理 |
| [`Xiangling`](https://keqingmains.com/q/xiangling-quickguide/) 16 Q4 | 旋火轮转动一次火爆发，201.6%，不含起手 13–15。施放时锁可快照属性，换后台后仍可击中，命中时另看目标抗性、附着和动态增益 | 建议按施放前已站在班尼特领域且获加攻、切后台后转中一轮建模。先 Q 后获班尼特加攻不追溯，夜兰动态前台增伤也不能随快照带走。自身 C6 不加给 16，锅巴先命中可触发自身 C1。当前无自身 C1 自动分支 |
| [`Diluc`](https://library.keqingmains.com/characters/pyro/diluc) 12 Q1 | 前台黎明斩击，动态火爆发，367.2%。后续持续伤害、爆炸另算。A4 在黎明附魔期内给 20% 火伤 | `pyro.rs` 中 `pyro=true` 会给 12 加 A4，false 时 12 仍为火。缺首次斩击与 A4 先后的独立逐帧证据。需以无旧附魔、先前已附魔两组复核。C1 另看敌人生命是否大于 50%，不能从人物血线推断 |
| [`Bennett`](https://library.keqingmains.com/characters/pyro/bennett) 16 Q1 | 前台落地火爆发，419.04%。17 是治疗。建议按首次施放取值，不能用本次新领域的增益倒灌初击 | 当前未自动给自己发 Q。已有领域残留与首次施放分开，队友入场后的加攻另见下表 |
| [`Mavuika`](https://keqingmains.com/q/mavuika-quickguide/) 19 Q1 | 前台爆发首击。消耗夜魂值、队友普攻等积累战意，100 才能施放，上限 200。Q10 基础 800.64%，再加每点 2.88%。100 点为 1088.64%，200 点为 1376.64%，99 点不能开 Q | `ordinary.rs` 的 19 要 `after_q=true` 才计战意倍率，现默认 true。`characters.rs` 另读夜魂迸发 A1、A4、C1 与 C2/C6 状态。C2 生效时基础攻击另加 200，首击另加 120% 攻击。环减防与骑乘分开，C6 看额外环。简化沿用 200 战意，不推演队友夜魂消耗。战意满不等于其余增益全开 |

## 队友效果逐项核对

以下表格合并核对单的重复字段。每行均属 P1-11，链接指向机制依据。实现定位为 [effects.json](../../../../kuutar_core/src/effects.json) 同名键、[归属表](../../../../src/algorithms/buff-groups/ownership.json)、[绑定函数](../../../../src/algorithms/buff-groups/index.mjs) 与 [来源面板](../../../../src/native/simple-calculation.mjs)。表内除标“已接”外，均未由简化模式自动发出。普通伤害增益不外推给独立反应。没有写明叠层的单个效果，同一来源按一个有效窗口处理。条件不满足时相应贡献为零。

| 对象和效果 | 触发、对象、时限及来源 | 实现差异、正反例与建议 |
|---|---|---|
| Amber · `AmberC6` | C6 开 Q，全队含自己，10 秒攻击 +15%，移速不参与单击 | 后台攻击也可受益。C5 或已过期无。自身 `c6_active` 和外部同源不能重复 |
| Bennett · `BennettQ` 已接 | Q 领域 12 秒，场内前台生效，C0 要生命 **>70%**，C1 移除血线限制并增加基础攻击 20% 的固定攻击。只取来源等级、突破、武器形成的白值与 Q 等级 | 当前按目标是否吃攻击发放，缺少血线。800 白值 Q10，C0 71% 加 806.4，70% 加 0，C1 同血线加 966.4。半血胡桃与 C0 同时点为 0。后台只保留已快照或明确残留的贡献。最终白值不二次加武器 |
| [Bennett · `BennettC6`](https://keqingmains.com/q/bennett-quickguide/) 已接 | C6 领域内前台火伤 +15%，武器限制仅针对附魔。单手剑、双手剑、长柄武器才讨论可覆盖附魔 | 安柏弓箭火伤可吃，物理箭不能。当前按角色元素筛选，扩展时应看最终伤害元素。C5 没有，不与 Q 加攻门槛混用 |
| HuTao · `HuTaoTalent1` | A1 蝶引来生状态结束后，其他队员暴击率 +12% 持续 8 秒 | 切人结束后给下一人，本人重击不吃。排除来源自己 |
| [Xiangling · `XianglingTalent2`](https://library.keqingmains.com/characters/pyro/xiangling) | A4 锅巴结束留下辣椒，拾取者攻击 +10%，10 秒 | 未拾取、别人拾取、锁面板之后才拾取均不加到该快照。建议普通场景不假定拾取 |
| Xiangling · `XianglingC1` 已接 | C1 锅巴打中该敌人后 6 秒减火抗 15 个百分点。全队火伤看目标 | 当前只看命座和火目标。锅巴打甲后，后台打甲能吃，打乙不吃。建议先命中再算 |
| Xiangling · `XianglingC6` 已接 | C6 旋火轮存在时全队火伤 +15%，通常 10 秒，C4 延至 14 秒 | 其他火角色窗口内命中可吃，自身 Q4 锁面板时还没有。过期不再新获 |
| [Klee · `KleeC1`](https://keqingmains.com/q/klee-quickguide/) | C1 额外火花触发后的魔导强化，12 秒自身攻击 +60% | 内核要求 `Klee` 本人、`hexerei_secret_rite` 及 `effect_active`。满足则 +60%，队友始终 0。不得当团队增益 |
| Klee · `KleeC2` | C2 原版要求诡雷命中，魔导强化后战技命中即可，敌人防御降低 23%，10 秒 | 后续全队适用。只有战技本体命中时需区分是否已强化。区别于防御穿透 |
| Klee · `KleeC6` | C6 施放 Q 后 25 秒，队友火伤 +10%，魔导强化下自身 +50% | `is_self` 仅区分本人，未表示强化解锁。未强化本人按原始 10% 另核对，不能给队友 50% |
| [Thoma · `ThomaTalent1`](https://library.keqingmains.com/characters/pyro/thoma) | A1 前台获得或刷新烈烧佑命之侍护盾，护盾强效每层 +5%，6 秒，至多 5 层 | 5 层 25%，对单次伤害无直接加成。不能用盾强代替持盾 |
| [Thoma · `ThomaC6`](https://keqingmains.com/q/thoma-quickguide/) | C6 获得或刷新盾后全队普攻、重击、下落 +15%，6 秒 | 胡桃重击可用，迪卢克 Q 不用 |
| [Xinyan · `XinyanC4`](https://library.keqingmains.com/characters/pyro/xinyan) | C4 E 挥舞命中后敌人物抗 −15%，12 秒 | 物理命中有效，火命中无效。自身 `pyro.rs` 复用 `shield_rate`，盾碎与敌人减抗过期未必同步 |
| Xinyan · `XinyanTalent2` | A4 E 护盾保护下角色物伤 +15% | 有盾物伤生效，破盾失效，可与 C4 分开 |
| [Yoimiya · `YoimiyaTalent2`](https://keqingmains.com/q/yoimiya-quickguide/) | A4 开 Q 时读取 A1 实际层数 0–10，其他队员攻击 +(10+层数)%，15 秒 | 3 层 +13%，本人 0。不能仅因有 E 判 10 层 |
| [Chevreuse · `ChevreuseTalent1`](https://keqingmains.com/q/chevreuse-quickguide/) | A1 全员火雷且两者均有，队员超载后该敌人火雷抗 −40%，6 秒 | 火雷队已超载生效。混入风，或只选火雷未发生超载均不生效 |
| Chevreuse · `ChevreuseTalent2` | A4 超载获得弹头后长按 E 发射，全队火雷角色 30 秒加攻击。只问夏沃蕾生命上限，不要求纯火雷 | 40000 生命 +40%，混风的火角色仍有，风角色无。团队规则每满千取整，`pyro.rs` 自身按连续值，39500 为 39% 对 39.5%。需实测非整千，暂不统一 |
| Chevreuse · `ChevreuseC6` | C6 受到 E 治疗的队员获得火雷增伤，每次 +20%，独立 8 秒，至多 3 层。按每个受益人计 | 治疗 2 次 40%，没被治疗为 0。无纯火雷门槛，不能按队伍人数算层 |
| Mavuika · `MavuikaTalent2` | A4 开 Q 后前台伤害增加，起始 min(战意×0.2%,40%)，20 秒内衰减到 0，C4 额外 +10% 且不衰减 | 150 点初始 30%，C4 为 40%，后台或过期无。团队键没有时点字段，建议明确按初始值或某次后续命中。不要改小战意来模拟时间 |
| Mavuika · `MavuikaC2` | C2 夜魂加持下焚曜之环附近敌人防御 −20%，见[命座](https://keqingmains.com/q/mavuika-quickguide/) | 环存在且敌人在范围内有效，骑乘单形态无。C6 附加环和同源减防不得叠成 40% |
| [Durin · `DurinTalent2`](https://keqingmains.com/q/durin-quickguide/) | A1 白焰龙在场，队员触发燃烧、超载、火扩散、火结晶，或火草伤命中燃烧目标，6 秒降低火与对应元素抗性 20%，魔导秘仪下为 35%。目录后缀 2 不代表 A4 | 火雷超载降火雷，蒸发、融化不能触发此项。`reaction_element` 取另一个元素，不能再次写火。黑龙强化自身反应 |
| Durin · `DurinC1` | C1 白形态 Q 后 20 秒，限其他前台角色普、重、落、E、Q，单次定额为杜林总攻击 60% | 2000 攻击 +1200，后台及本人 0。规则只排除本人，需约束前台。黑形态仅本人 Q |
| Durin · `DurinC2` | C2 开 Q 后 20 秒内，上述反应及蒸发、融化触发全队火及对应元素 +50% 伤害，6 秒 | 蒸发后火水有效，其他元素无。不可用同次触发反推之前已生效 |
| Durin · `DurinC6` | C6 白形态 Q 或白龙命中敌人，防御 −30%，6 秒 | 白龙后续全队获益。黑龙的本人穿透不外发 |
| [Nicole · `NicoleE`](https://keqingmains.com/q/nicole-quickguide/) | E 后 20 秒，团队固定攻击取施放时尼可总攻和 E 等级。A1 队友前台满 3 秒升级，魔导角色立即升级，离场丢失升级。C2 再加 300 | E10、3000 攻击基础 +450，4000 起封顶 600。非魔导未满 3 秒无升级，升级 +300，C2 额外 +300。`ascended` 表示当前升级状态。取值避免把 E 自身加成回算进来源 |
| Nicole · `NicoleC2` | C2 升级祝福角色附近敌人，对应角色元素抗性 −25%，同元素不叠 | 升级火角色降低火抗，未升级不触发。`elements` 取已生效元素集合 |
| Nicole · `NicoleC4` | C4 升级祝福后 20 秒内普、重、落、E、Q 可获定额。仅判断代表命中资格，符合即计一次 | 3000 攻击 +2100，未触发祝福无。是否使用施放时还是命中时攻击待实测 |
| Nicole · `NicoleC6` | C6 受升级祝福者伤害忽略 40% 防御 | 生效时为穿透，未升级为 0。不能作为全队减防 |

## 未开放目标与目录外事项

下列候选按上方技能表、[角色行](../../../../src/assets/_gen_character.js) 与[中文名称](../../../../src/i18n/generated/zh-cn.json)核对。仅建议用作单次比较，不表示已接入。

| 对象 | 可选命中或暂缓理由 |
|---|---|
| `AetherPyro`、`LuminePyro` | 各取 10 焰烈之槛一次。按夜魂、Q 后、异火状态分开。表外 [C1](https://keqingmains.com/q/pyro-traveler-quickguide/) 有槛时前台 +6% 伤害，受益者处于夜魂加持再 +9%，后台或槛消失无。两主角互斥 |
| `Dehya` | 后台 E 协同和前台 Q 拳不同，待选。C2 受击强化不能给 Q，C6 层数不能给 E。减伤与抗打断不直接增伤 |
| `Durin` | 白黑龙 19、20 形态互斥，先定输出或辅助和秘仪资格 |
| `Klee` | 普通重击与爆裂火花增强重击分开，4 的 50% 及魔导徽章 0–3 层不能预设全满 |
| [`Lyney`](https://keqingmains.com/q/lyney-quickguide/) | 6 隐具魔术箭。查敌人火附着、其他火队员数和站场层数。表外 C4 火重击命中使目标火抗 −20% 持续 6 秒，首击前无，下一箭可吃 |
| `Thoma` | 11 炽火崩破一次，需 Q 后普攻触发。A4 另取生命上限 2.2% |
| `ManekinaPyro` | 有 9–12 及 `e_infusion`，缺模式和实际使用场景依据，不按旅行者规则 |
| `Xinyan` | 物理爆发与火持续伤害需选路线，盾强、盾是否存在和减抗分开 |
| `Yanfei` | 重击需先定丹火印数、是否 Q 后、C6 解锁，暴击追击另计 |
| `Yoimiya` | 0 普攻第一段单次，约定 E 内火箭。天赋层数按此前命中，不让首箭先吃满层 |
| `Chevreuse` | 12 超量装药弹头，先超载。无弹时 11 长按不等价 |
| `Gaming` | 9 踏云献瑞单次下落。看命中血线、C2 溢疗。`pyro.rs` 对索引小于 11 的加成范围另核，不能借此认定 Q 也是下落 |
| `Arlecchino` | 0 普攻首击，取扣减前生命之契，达到 30% 才转火和加倍率。C6 状态独立，不假定满契 |
| `Nicole` | 10 奥迹造影单次，确认魔导资格后再取强化。8 是盾量 |

另有 [胡桃 C4](https://library.keqingmains.com/characters/pyro/hu-tao) 击败带本人血梅香的敌人后给其他队员 15 秒 12% 暴击率，单体开场无击杀不计。与 A1 分别判断。[公式作用域](../../../dev/formula-scope.md) 规定手动添加表示条件已满足，不能反向证明这些场景已发生。

**复核重点**　迪卢克首斩能否吃到本次附魔产生的四破加成仍缺独立证据。先前附魔残留、班尼特领域残留和拾取辣椒均不作为常用打法的必要步骤。
