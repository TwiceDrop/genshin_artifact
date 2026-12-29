# P1-12 冰元素角色、天赋和命座核对

覆盖 [原单](../issues/12-characters-cryo.md) **25 个角色 ID、46 个效果 ID**。4 个代表命中，已开放队友仅申鹤，自动发出 4 条申鹤效果。静态核对，合成例为独立预期。

**简化模式**　申鹤按代表命中类型匹配点按或长按。建议绫华取冲刺命中后爆发切割，甘雨取连续蓄力时同一目标的绽发。沿用首版有火无水判融化、普通冰击满足四人双冰时按已挂冰计算。

**专业模式**　首箭与后续箭、是否射地、敌人能否冻结和具体附着顺序按打法另调。 下文的时长、先后和失效例用于核对机制，不增加简化模式的提问或动作模拟。见[七组统一口径](00-index.md)。

**单击口径**　申鹤冰翎、爱可菲冷盘、茜特菈莉星刃等只判断选中这一击能否获得，符合就加一次。前后台只用于判断资格。不询问或模拟次数、分配和耗尽。普通冰伤、物理、星烁直伤各走原有乘区。

## 状态索引

每个 ID 按最需要处理的事项归一类。已确认指条件有依据，不代表简化模式已接入。未开放目标只给单段候选或暂缓原因。

| 状态 | 角色 ID | 效果 ID |
|---|---|---|
| 已确认 | Kaeya、Shenhe | ShenheE、ShenheQ、ShenheTalent1、ShenheTalent2、AloyTalent1、ChongyunTalent2、DionaC6G50、EulaE、GanyuTalent2、GanyuC1、KamisatoAyakaC4、RosariaTalent2、RosariaC6、LaylaC4 |
| 建议规则 | KamisatoAyaka、Ganyu、Aloy、Chongyun、Escoffier、Layla、Rosaria、Citlali、Lohen | EscoffierTalent3、EscoffierC1、EscoffierC2、CitlaliTalent1、CitlaliC1、CitlaliC6、LohenTalent2、LohenC2、AetherCryoTalent1、AetherCryoC2、AetherCryoC6、LumineCryoTalent1、LumineCryoC2、LumineCryoC6、DionaC6StellarConduct、QiqiTalent2StellarConduct、QiqiC6StellarConduct、SandroneTalent1、SandroneC1、OdetteTalent1、OdetteC2SoloDance、OdetteC4SnowSwanDream、OdetteC6MarvelousSplendor、AnastasyaBlessing、AnastasyaMercyBurst、AnastasyaA4、AnastasyaC2、AnastasyaC6 |
| 其他打法 | AetherCryo、LumineCryo、Eula、Freminet、Skirk、Wriothesley、Qiqi、Sandrone、Odette、Anastasya | OdetteMarvelousSplendor、OdetteC2MarvelousSplendor、AnastasyaHonors |
| 证据不足 | ManekinaCryo | — |
| 不适用 | Charlotte、Diona、Mika（首批主伤害） | Mika（现有冰命中均非物理） |

## 已开放命中

[场景](../../../../src/algorithms/simple-calculation.mjs) `simpleScene` 与[调用处](../../../../src/pages/NewArtifactPlanPage/useSimpleCalculation.js)按技能配置默认值组装一次期望，无外部附魔。角色参数沿用资料。取 [DSL 名称](../../../../beta-data/dsl-skill-names.json)、[行与倍率](../../../../kuutar_core/src/skills/tables.json)、[技能配置](../../../../src/assets/_gen_character.js) 和 [cryo.rs](../../../../kuutar_core/src/skills/cryo.rs) 同名键核对。下表倍率为显示等级 10 的单段攻击倍率。E、Q 分别表示战技、爆发，A1、A4 为突破一、四，C 为来源命座。

| 对象及行 | 游戏条件 | 当前行为与建议 |
|---|---|---|
| [`KamisatoAyaka`](https://keqingmains.com/q/ayaka-quickguide/) 12 Q1 | 冰爆发每次切割 202.14%，13 为绽放。冲刺结束的冰命中敌人，A4 获 18% 冰伤 10 秒。Q 可在前台施放时锁面板，之后切人不把所有动态增益一同锁住 | `after_dash` 只管普攻系附魔，不自动设置 `talent2_rate`。默认前者 true、后者 0。建议按冲刺命中再 Q，未命中为 0。A1 战技后的普重增伤和 C6 重击均不加给 12。首切与 C4 已触发的后续切割分开 |
| [`Ganyu`](https://keqingmains.com/q/ganyu-quickguide/) 9 Charged4 | 前台二段蓄力的绽发，冰重击 391.68%，不含 8 箭体。A1 发射霜华矢后 5 秒内后续箭与绽发暴击率 +20%。A4 另看 Q 圈 | `talent1_rate` 技能默认 0，`talent2_rate` 角色默认 0。建议按连续第二箭。C1 若箭体先打中同一敌人，首箭绽发已可吃减抗，射地只中绽发则没有此前箭体减抗。[首箭对照](https://library.keqingmains.com/evidence/characters/cryo/ganyu)。当前无自身 C1 自动绑定 |
| [`Kaeya`](https://library.keqingmains.com/characters/cryo/kaeya) 10 E1 | 前台霜袭单次冰战技 344.16%。11 为 Q 冰棱。C1 对冰附着或冻结目标的普重暴击不作用于 E，A4 冻结增加产球不增该击 | 无附魔或快照前置要求。E 对火底可融化，对无附着目标普通。不能因双冰给霜袭加上 C1 |
| [`Chongyun`](https://library.keqingmains.com/characters/cryo/chongyun) 10 Q1 | 前台云开星落一柄冰爆发 256.32%，不乘三或四。C6 对敌人剩余生命比例低于自身时伤害 +15%，并增加一柄 | 技能表无血线字段，未见 `cryo.rs` 处理 C6 差值。80% 对 70% 满足，等血量无。若算首柄融化，不推给其余剑。E 近战附魔与这柄冰剑无关 |

**双冰与反应**　当前有火无水时直接选融化，其余普通。四人有双冰且冰目标普通时发 `ResonanceCryo2` 满覆盖。实际暴击率 +15% 要命中前敌人有冰附着或冻结，适用于满足条件的伤害所有者。仅有水冰角色不能证明冻结，首击空白敌人、火底融化均不能直接领双冰。冰套另看冰附着与实际冻结，[冻结与冰套差异](https://keqingmains.com/q/ganyu-quickguide/)。简化只算所选绽发。按已挂冰取双冰暴击时，不额外推断所有敌人均可冻结。

## 申鹤与普通队友效果

下表按 P1-12 逐行给出条件和合成对照。内核见 [effects.json](../../../../kuutar_core/src/effects.json) 同名键，[归属](../../../../src/algorithms/buff-groups/ownership.json) 与 [bindBuffConfig](../../../../src/algorithms/buff-groups/index.mjs) 从来源资料绑定命座和技能，内部索引加一变为显示等级。20 与 60 级临界点须查突破标记。[prepareCompanion](../../../../src/native/simple-calculation.mjs) 用模拟换套五件计算面板，目前只附带非冰共鸣，未推导全部队友间加成。手填均取最终面板，不重复加成。同源效果不重复。

| 对象及效果 | 触发、受益者、时限 | 核对与建议 |
|---|---|---|
| [Shenhe · `ShenheE`](https://keqingmains.com/q/shenhe-quickguide/) | 施放 E 后点按 10 秒、长按 15 秒，队员普重落、E、Q 的冰伤可吃，前后台均可。按命中时申鹤**总攻击**与 E 等级动态加定额 | 已接。3000 攻击、E10 得 3000×0.8218 = 2465.4，加在受益者暴击、增伤等乘区之前。后台绫华切割可吃，火重击不吃。即使技能锁面板也单独判断冰翎 |
| [Shenhe · `ShenheQ`](https://library.keqingmains.com/characters/cryo/shenhe) | Q 领域中的敌人减冰抗、物抗，12 秒，C2 延长 6 秒。来源 Q 等级 | 已接。Q10 各减 15 个百分点。后台打圈内敌人可吃，敌人出圈不吃。未来物理目标也需判断 |
| Shenhe · `ShenheTalent1` | A1 前台处于 Q 圈，冰伤 +15%。C2 在圈内另加冰暴伤 15% | 已接，`c2` 自动读来源。C1→C2 增加的是暴伤，非暴击率。后台角色不能新获前台限定增益，已锁面板属性另看施放时刻 |
| Shenhe · `ShenheTalent2` | A4 点按 E 使全队 E/Q 伤害 +15% 持续 10 秒，长按使普重落 +15% 持续 15 秒。不限元素，动态判定 | 已接。`t=0` 点按匹配绫华、凯亚、重云，`t=1` 长按匹配甘雨和胡桃。当前按技能页分组，未来要看实际伤害类型。60 级未突破无，刚突破四有效。长按不加绫华 Q |
| [Aloy · `AloyTalent1`](https://keqingmains.com/q/aloy-quickguide/) | A1 获线圈后 10 秒，其他队员攻击 +8%，本人 +16% | 有一层触发即有效。没有获得线圈不算，不能把本人值给队友 |
| [Chongyun · `ChongyunTalent2`](https://keqingmains.com/q/chongyun-quickguide/) | A4 E 场消失后追击命中敌人，冰抗 −10%，8 秒 | 后续冰伤有效。只施放 E 但阵尚未消失不算 |
| [Diona · `DionaC6G50`](https://library.keqingmains.com/characters/cryo/diona) | C6 Q 圈内前台且血量 >50% 时精通 +200 | 51% 生效，50% 走治疗分支。半血胡桃不吃。后台快照另看锁定时 |
| [Escoffier · `EscoffierTalent3`](https://keqingmains.com/q/escoffier-quickguide/) | 突破四，E 或 Q 打中的敌人水冰抗降低 12 秒。计本人在内水冰共 1、2、3、4 人时减 5%、10%、15%、55%，不用冻结 | 团队键 `hydro_cryo_count` 是 0–3 选项，传人数减一。[自身分支](../../../../kuutar_core/src/skills/ordinary.rs) 却用实际人数。四水冰传 3 得 55%，混风传 2 得 15%，未命中无 |
| Escoffier · `EscoffierC1` | C1 四名水冰角色，施放 E 或 Q 后 15 秒全队冰伤暴伤 +60% | 四冰也符合，混风不符合。水伤不吃，无冻结仍可吃 |
| Escoffier · `EscoffierC2` | C2 开冷藏模式后 15 秒，其他前台角色普重落、E、Q 冰伤加爱可菲总攻击 240% | 2000 攻击给前台甘雨绽发 +4800。本人、后台和水伤为 0。无需四水冰，用当前场景最终攻击，具体锁定帧待核 |
| [Eula · `EulaE`](https://keqingmains.com/q/eula-quickguide/) | 长按 E 消耗冷酷之心才减附近敌人物抗、冰抗，持续 7 秒 | 来源 E10 各减 25%。点按或空层长按均无 |
| Ganyu · `GanyuTalent2` | A4 Q 圈内前台冰伤 +20%，领域期间 | 圈内射箭有效，圈外不计。快照看施放时 |
| Ganyu · `GanyuC1` | C1 霜华矢或绽发命中后 6 秒该目标冰抗 −15% | 同目标后续冰伤可用，未中的另一目标无。箭体与绽发见上 |
| KamisatoAyaka · `KamisatoAyakaC4` | C4 霜灭造成伤害后该敌人防御 −30%，6 秒 | 后续切割、队友直伤可吃，尚未受击的敌人不吃。非穿透 |
| [Rosaria · `RosariaTalent2`](https://keqingmains.com/q/rosaria-quickguide/) | A4 开 Q 时取本人暴击率，其他队员 10 秒获得其 15%，最多 +15%。可含已触发背击 A1 | `crit` 按百分数输入 70 得 10.5%，不能传 0.70。本人 0，不用敌方条件暴击倒推来源 |
| Rosaria · `RosariaC6` | C6 Q 命中该敌人后 10 秒物抗 −20% | 物理有效，普通冰伤无收益 |
| [`Mika` · `Mika`](https://keqingmains.com/q/mika-quickguide/) | E 灵风期间前台物伤每侦明层 +10%，A1 上限 3，A4 加 1，C6 再加 1 且物暴伤 +60%。群体命中、C2、E 与 Q 共存时暴击影响实际层 | 单敌未满足额外条件不默认满层。两层 +20% 物伤，冰伤或后台无。攻速不改变一次伤害 |
| [Layla · `LaylaC4`](https://keqingmains.com/q/layla-quickguide/) | C4 E 开始发射飞星后 3 秒内全队普重定额为莱依拉生命上限 5% | 40000 生命给合格重击 +2000，E 和 Q 为 0。自身 `cryo.rs` 旧快照不能替代队友最终生命 |
| [Citlali · `CitlaliTalent1`](https://keqingmains.com/q/citlali-quickguide/) | A1 伊兹帕帕在场，队员触发冻结或融化后该敌人水火抗 −20%，12 秒，C2 为 −40%。C2 另给其他受盾保护或被跟随角色 250 精通 | 无纯色要求。**内核把减抗和 C2 精通绑定同一 rate**。有盾未反应应为 +250、减抗 0。已融化但角色不受保护也未被跟随时，敌人仍减抗，角色无 250。本人 +125 另算 |
| Citlali · `CitlaliC1` | C1 施放 E 后伊兹帕帕在场，其他前台普重落、E、Q 得精通×2 定额 | 来源精通 800 时 +1600，本人或后台无。无需先冻结 |
| Citlali · `CitlaliC6` | C6 召唤后按消耗夜魂值取得秘律点，至多 40 点，全队每点 +1.5% 火、水伤。召唤物离场或再 E 清除 | 20 点 +30%，40 点 +60%，冰伤无。本人每点 2.5% 另算 |
| [Lohen · `LohenTalent2`](https://keqingmains.com/q/lohen-quickguide/) | A4 特殊状态中其他队员触发冰反应后 8 秒，洛恩与该触发者攻击 +15% | 触发融化者可吃，旁观队员无。不能全队广播 |
| Lohen · `LohenC2` | C2 特殊状态中强化 E 命中或施放 Q 后 4 秒内再普重命中触发追击，其他队员精通 +200，8 秒 | 完成追击后有效，只开 Q 无，本人无 |

## 星烁、辉映与跨元素效果

[公式作用域](../../../dev/formula-scope.md) 仅保留对应直伤分支，不恢复独立星反应。两类辉映互斥，极星辉域内优先星超导，星扩散按实际触发后的有效期。模式码按本组团队规则 0 无、1 星超导、2 星扩散。祝礼赋予反应能力与命中时处于某辉映状态须分开。除同名键，另核对 [手动适配](../../../../kuutar_core/src/buffs/support.rs)、[双分支映射](../../../../kuutar_core/src/effects.rs)、[已有来源适配](../../../../kuutar_core/src/support/buffs.rs)。本节「星烁」指适用的直接星超导或直接星扩散，普通冰命中不接受星烁专属加成。

| 对象及效果 | 机制与对应参数 | 合成例、差异或限制 |
|---|---|---|
| [AetherCryo · `AetherCryoTalent1`，LumineCryo · `LumineCryoTalent1`](https://library.keqingmains.com/characters/cryo/traveler-cryo) | 两个独立来源 ID，共用旅行者机制。祝礼按来源攻击每 100 点 +0.35% 相应星烁基础，最多 7%，核对 `radiance_mode` | 2000 攻击模式 1，星超导基础 +7%，模式 2 转星扩散。模式 0 内核不加，不能把空和荧同时计入 |
| AetherCryo · `AetherCryoC2`，LumineCryo · `LumineCryoC2` | C2 E 冰晶命中后 5 秒前台 +60 精通，期间触发或造成星烁则提升到 120 | `stellar_triggered=false` 是 60，true 是 120，不相加。后台或冰晶未中为 0 |
| AetherCryo · `AetherCryoC6`，LumineCryo · `LumineCryoC6` | C6 Q 实耗寒辉 0–8 层，其他队员 15 秒内每层 +5% 星烁增伤 | 3 层 +15%，8 层 +40%，本人或已过期为 0。非按持有上限 |
| [Diona · `DionaC6StellarConduct`](https://library.keqingmains.com/characters/cryo/diona) | C6 辉映下 Q 圈内角色对应反应增伤 40%。星超导模式为超导和星超导，星扩散模式为冰扩散和星扩散 | 不依赖 50% 血线。内核同时写两组属性，场景应只使用匹配分支。圈外或无辉映无 |
| [Qiqi · `QiqiTalent2StellarConduct`](https://library.keqingmains.com/characters/cryo/qiqi) | 七宝奉真，寒病鬼差在场且对应辉映，团队对应普通和星烁反应伤害 +50% | 来源适配用 `qiqiTalisman` 开关，符本身不能证明鬼差在场。手动 Rust 仅写两类星烁，普通超导、冰扩散需另核。鬼差离场无。资料将七宝奉真单列为新增强化，不能按 ID 推定为 A4，需核解锁记录 |
| Qiqi · `QiqiC6StellarConduct` | C6 Q 后 12 秒其他前台角色由技能或天赋造成星烁直伤，定额为七七总攻击×6 | 2000 攻击 +12000，普通冰伤、本人、后台无 |
| [Sandrone · `SandroneTalent1`](https://library.keqingmains.com/characters/cryo/sandrone) | 祝礼开启对应反应，来源每 100 攻击 +0.7% 星烁基础，最多 14% | 2000 攻击 +14%，1000 为 7%，普通伤害不吃 |
| Sandrone · `SandroneC1` | C1 解码模式全队星烁 +30% | 解码有效，退出后无。只看命座会误加 |
| [Odette · `OdetteTalent1`](https://library.keqingmains.com/characters/cryo/odette) | 祝礼按攻击每 100 点 +0.7% 对应星烁基础，最多 14%。来源适配要求模式非 0 并激活祝礼 | 2000 攻击模式 2 给星扩散 +14%，不同时给星超导。普通冰伤无 |
| Odette · `OdetteMarvelousSplendor` | A1 召唤独舞倒影获得 4 层华彩，离场后每秒转 1 层给其他队员。C1 改为 6 层、每秒 2 层。按受益者实际层数每层 +15% 星烁伤害 | 两层 +30%，倒影消失或再召唤时旧增益结束。代表时点未定，不能自动满层 |
| Odette · `OdetteC2MarvelousSplendor` | C2 同一华彩层数每层另加攻击 7% | 两层 +14%，无华彩 0。普通攻击倍率的冰伤也可受益 |
| Odette · `OdetteC2SoloDance` | C2 倒影在场且辉映时，附近敌人冰抗和对应雷或风抗 −20% | 模式 1 冰雷，2 冰风，0 无。仅有倒影不够 |
| Odette · `OdetteC4SnowSwanDream` | C4 Q 获雪鹄之梦时，其他队员获其一半星烁增伤。团队键按 5% + 2%×Q 显示等级 | Q10 +25%，无梦无。协同攻击另属本人，不并入队友伤害 |
| Odette · `OdetteC6MarvelousSplendor` | C6 受到华彩的角色星烁擢升 25% | 有华彩即为 25%，不逐层乘，零层无。本人额外 20% 不传 |
| [Anastasya · `AnastasyaBlessing`](https://library.keqingmains.com/characters/cryo/anastasya) | 祝礼开启星烁，攻击每 100 点加两类星烁基础 0.7%，最多 14% | 2000 攻击 +14%。本人由[角色分支](../../../../kuutar_core/src/branches/anastasya.rs)与转化处理，不重复发放 |
| Anastasya · `AnastasyaHonors` | A1 E 后 20 秒每份荣勋 +12% 暴伤。封存者份额均分至解除后 8 秒。C1 冰来源每份 +15% 攻击，非冰来源每份 +60 精通，女皇自身被封存时分出部分按三倍。C4 乘 1.3 | 一份 C1+C4 冰来源 +15.6% 暴伤、+19.5% 攻击。非冰来源 +15.6% 暴伤、+78 精通。`cryo_honors`、`non_cryo_honors` 分别传实际有效份额，未开 E 不给 |
| Anastasya · `AnastasyaMercyBurst` | 对应庇护下释放致新世界，有效期间全队星烁增伤，读 `q_level` | Q10 +30%，另一种爆发不共享。自身与团队路径分开 |
| Anastasya · `AnastasyaA4` | A4 在队，按[项目规则](../../../../kuutar_core/src/buffs.rs)极星辉域 1–11 层星超导按下一层基础系数，星扩散基础独立乘数 ×1.10 | 1 层变 2 层系数，冰雷增伤仍按 1 层，0 与 12 不变。普通冰伤无此系数 |
| Anastasya · `AnastasyaC2` | C2 全队星烁擢升 5%，E 选择 `protection=1` 后 30 秒另给星烁暴伤 50% | 模式 2 没有团队 50%。不能把模式 2 本人 130% 倍率发给队友 |
| Anastasya · `AnastasyaC6` | C6 E 的 `protection=1` 使全队星烁擢升 10%，持续 30 秒，触发间隔 15 秒 | 模式 2 的 20% 仅本人。非星烁无，不能用普通伤害加成代替 |

## 其他目标及表外能力

候选依据为上述技能表与 [中文行名](../../../../src/i18n/generated/zh-cn.json)，各自最多选一个命中。多路线保留待决。

| 角色 | 结论 |
|---|---|
| `AetherCryo`、`LumineCryo` | 各有 12 普通爆发与 13、14 星烁分支，须先定辉映和寒辉。两 ID 独立保留，通用旅行者效果转 01 |
| `Aloy` | 12 Q1 一次冰爆发。线圈影响自身普攻与加攻，不能把普攻附魔套到 Q |
| `Charlotte` | 输出用途不明确。枫丹与非枫丹人数、C2 命中数只取真实队伍与敌人，不靠人数虚构伤害 |
| `Diona` | 主用途盾与治疗，不选盾量或治疗作伤害。表内两条 C6 分别处理 |
| `Escoffier` | 8 冻霜芭菲一次，后台冰 E。`ordinary.rs` 的 `after_burst` 另写固定攻击 0.1382，有旧版面板注释，缺游戏侧证据，不转成团队攻击百分比 |
| `Eula` | 17 光降之剑为物理且依赖层数，冰初击与物理末击不同，待选。不能用角色元素给末击套冰增伤 |
| `Freminet` | 零阶冰、四阶物理及混合段分开。先定压力阶数、碎冰与命座状态 |
| `Layla` | 9 飞星单次，A4 按生命上限加 1.5% 定额，C6 检查个人 E/Q 增伤 |
| `Mika` | 不是首批伤害目标。物理队效果与同名角色 ID 已分别核查 |
| `Qiqi` | 普通 Q 17 与星超导 19 分开，治疗行不可作为伤害。先定辉映 |
| `Rosaria` | 14 Q2 后台持续冰伤一次。E 背击影响个人暴击、继而影响施放时团队分享 |
| `Shenhe` | 当前核心用途为队友。若单独比较，10 点按 E 单次，不能拿冰翎定额当作独立伤害 |
| [`Skirk`](https://keqingmains.com/q/skirk-quickguide/) | 七相一闪普攻与爆发路线待选，不能由队伍人数推断死河渡断层数。**表外** 仅水冰且两者均有时全队 E 等级 +1，涉及凯亚、申鹤等。四冰不触发，资料已含加级时不能重复 |
| [`Wriothesley`](https://library.keqingmains.com/characters/cryo/wriothesley) | 普攻强化、重击与星超导路线待选。极星辉域中的特定段转星超导，不能整套普攻统一改类型 |
| `ManekinaCryo` | 有 E、Q 与 `e_infusion`，缺常用伤害模式的外部依据，不借旅行者假设 |
| `Citlali` | 10 Q1 单次冰爆发，A4 加精通倍率，不能拿水火减抗增加该冰伤 |
| `Lohen` | 20 ECarve 一次，需明确争胜值。`cryo.rs` 上限 C0 为 100，C1 起 300，不能默认满值 |
| `Sandrone` | 同名光束有普通及星烁行，先定解码、过载和光束类型，不能仅按 DSL 字符串合并 |
| `Odette` | 独舞倒影、双人舞、星超导与星扩散路线待选。先确认辉映，再选对应分支 |
| `Anastasya` | 不同庇护及封印决定可用行，需先选队友辅助或本人输出，不能合并两种爆发 |

[甘雨 C4](https://library.keqingmains.com/characters/cryo/ganyu) 还会使领域内敌人受到伤害提高，初始 5%，每 3 秒再加 5%，最多 25%，离场残留 3 秒。目录未单列，需按项目规则核实乘区。重云 E 只影响可被附魔的相应近战攻击，不改本表四个代表命中。

**专业对照**　改成首箭时移除 A1 的 20% 暴击率，但如果箭体先命中同一敌人，绽发仍可吃 C1 减抗。这个分支不要求简化模式额外询问。
