# 简化模式 11 条角色增益核对记录

涉及 **9 名角色、11 条增益**，均已确定处理方式。其中 10 条可由当前简化模式的代表命中触发，妮露四破仅在丰穰之核上生效。

本文对照[七组角色报告](reports/00-index.md)、[接入明细](simple-roster.csv)和当前原生内核。下文的“报告”指项目收到的核对材料。“现行规则”指对应公式被调用时的行为。数值为公式对照，尚未在游戏内实测。增伤百分比属于对应增伤区，定额是进入后续乘区前的加值。

## 对照结论

**05–08 默认解锁。** 角色达到 70 级即按已完成对应[魔女的课业](https://wiki.biligame.com/ys/魔女的课业)或[魔女的谕示](https://wiki.biligame.com/ys/魔女的谕示·大妖怪之谕)处理，无需问答。低于 70 级时保留基础命座效果。只影响简化模式的自动配置。

| 处理状态 | 编号 | 结论与对简化模式的影响 |
| --- | --- | --- |
| 已修正 | 01 白术、02 叶洛亚、10 坎蒂丝、11 妮露 | 三项生命换算都保留不足整千的部分。白术另有系数和反应归属错误，叶洛亚四破计入本人。妮露当前代表技能是水伤，修正丰穰之核不会改变这一击。 |
| 保留现有倍率 | 04 莉奈娅一命 | 六命记录充足时单次定额为一命的 3 倍。自身重锤单独算，不能再叠队友定额。 |
| 已接入 | 03 莉奈娅四破 | 3,400 防御给 170 额外精通。参与受益角色的伤害计算，不参与二次转化。 |
| 已接入 | 05 温迪、06–07 八重神子、08 莫娜 | 达到任务等级时默认已解锁。命座、受益者、反应和伤害类型分别判断。莫娜普通一命仍有 15% 基础加成。 |
| 已接入 | 09 伊法 | 按伊法站场开战技，零至一命 80 点，二命起 160 点救援要义。其他角色的夜魂不计入。 |

**适用范围。** 默认场景只在简化模式设置。生命换算、莉奈娅额外精通及伊法星扩散增伤属于共用内核，专业模式使用这些效果时也按修正后的公式计算。四人轴没有跟随本次调整。

**账号资料的限制。** [展柜导入](../../../src/import/enka-showcase.mjs#L34)读取等级、突破、命座和技能等级。当前计算入口未见独立的课业或谕示完成标记。[魔导名单](../../../src/algorithms/single-artifact-effects.mjs#L8)按角色名判断，[双魔导判断](../../../src/algorithms/simple-party.mjs#L48)只统计名单人数。即使单人完成了课业，也可能没有双魔导。冰雷齐全同样不能证明神子已完成谕示。

下文保留原争议和可复核样例。资料来自公开技能文本、KQM 机制资料和两套公开计算器的源码。外部源码链接固定到核对时的提交，便于复查。公开实现一致能支持选定公式，仍有别于游戏内实测。

## 原争议索引

| 编号 | 角色与效果 | 需要确认的核心问题 | 最能区分两种结果的例子 |
| --- | --- | --- | --- |
| 01 | 白术四破 | 普通反应系数、月反应类型、生命取整 | 5 万生命，普通绽放加 10% 还是 100%，35% 给哪种月反应 |
| 02 | 叶洛亚爆发 | 水岩人数是否含本人 | 叶洛亚和兹白，另两人均非水岩，月结晶定额相差 480 |
| 03 | 莉奈娅四破 | 上限、受益者、能否再次转化 | 3,400 防御时给 150 还是 170 精通 |
| 04 | 莉奈娅一命 | 六命消耗翻倍是否也放大单次定额 | 2,000 防御，六命单次加 2,250 还是 4,500 |
| 05 | 温迪「自由的凛风」 | 魔导强化和四命是否都必须满足 | 三命温迪能否给前台魈加 25% 风伤 |
| 06 | 八重神子一命 | 普通超导能否触发强化效果 | 无辉映时，神子自己触发超导 |
| 07 | 八重神子二命 | 辉映要求与杀生樱位阶 | 有二阶樱时给 90，四阶给 200，无辉映是否给 |
| 08 | 莫娜一命 | 后台 24% 是否另需魔导强化 | 比较前台胡桃与后台香菱各自蒸发 |
| 09 | 伊法「救援要义」 | 夜魂点数如何取，是否影响直接星扩散 | 100 点时直接星扩散是否加 24% |
| 10 | 坎蒂丝四破 | 生命不足整千的部分是否计入 | 30,500 生命，加 15% 还是 15.25% |
| 11 | 妮露四破 | 超出 3 万生命的部分是否连续计算 | 30,500 生命，丰穰之核加 0% 还是 4.5% |

## 一、公式或代码路径有差异

### 01　白术四破「在地为化」 · `BaizhuTalent2`

来源为白术的生命上限，最多计 50,000。按报告，受益人须受到无郤气护盾的治疗。仅有白术入队或接受战技治疗，均不能据此发放这项增益。

| 50,000 生命，完整生效 | 修正前队友规则 | [草系报告](reports/16-characters-dendro.md)及修正后结果 |
| --- | ---: | ---: |
| 燃烧、绽放、超绽放、烈绽放 | +10% | +100% |
| 超激化、蔓激化 | +40% | +40% |
| 月绽放 | 0 | +35% |
| 月感电 | +35% | 0 |

**核对结论。** 已按报告修正。令 `n = min(白术生命上限, 50000) / 1000`，保留小数。三组分别为 `n × 2%`、`n × 0.8%`、`n × 0.7%`。普通绽放等每千系数已从 `0.002` 改为 `0.02`，月反应属性已从 `EnhanceMoonelectro` 改为 `EnhanceMoonbloom`。49,500 生命时激化加成应为 **39.6%**。白术四命的固定精通独立保留。见[白术天赋](https://wiki.biligame.com/ys/白术)、[gcsim](https://github.com/genshinsim/gcsim/blob/e86d15dd460a02491ad4d9305525c434d0763de4/internal/characters/baizhu/asc.go#L60-L82) 和 [Genshin Optimizer](https://github.com/frzyc/genshin-optimizer/blob/5ef2a36330492ce54ea3df5bffae99f4bcb34f0d/libs/gi/formula/src/data/char/Baizhu.ts#L119-L145)。

### 02　叶洛亚爆发「魇夜的莺歌」 · `IllugaQ`

按报告，前台角色符合条件的一次岩伤或直伤月结晶可获得定额。后台命中和独立谐奏不取。四破前仍有爆发基础定额，仅人数加成应为零。

**分歧在人数。** [岩系报告](reports/15-characters-geo.md)认为水岩人数包含叶洛亚本人，最多三档。[四人轴](../../../kuutar_core/src/team/lunar.rs#L133)统计后减一。队友规则直接读取传入的档位。

以叶洛亚、兹白、两名非水岩队友为例，叶洛亚爆发 10 级、精通 1,000。

| 人数档 | 普通岩伤定额 | 直伤月结晶定额 |
| --- | ---: | ---: |
| 未四破，只有基础值 | 604.8 | 4,066.6 |
| 四破，排除叶洛亚，计 1 人 | 674.8 | 4,546.6 |
| 四破，包含叶洛亚，计 2 人 | 744.8 | 5,026.6 |

**核对结论。** [KQM 叶洛亚指南](https://keqingmains.com/q/illuga-quickguide/)明示本人计入。四破后取 `min(3, 全队水岩人数)`，本例选最后一行，直伤月结晶定额 **5,026.6**。四破前取首行。四人全是水岩时两种算法都到三档，无法验证是否多减了本人。

### 03　莉奈娅四破「万类博物图鉴」 · `LinneaTalent3`

按[岩系报告](reports/15-characters-geo.md)，精通为莉奈娅防御的 5%。前台是月兆角色时给前台，否则只给莉奈娅本人。

- [自身公式](../../../kuutar_core/src/skills/lunar.rs#L108)与队友规则已统一按 5% 计算，不设 150 精通上限。
- 按已确认口径与[四人轴](../../../kuutar_core/src/team/lunar.rs#L98)一致，计入额外精通。

**直接收益可定。** [天赋文本](https://wiki.biligame.com/ys/莉奈娅)、[gcsim](https://github.com/genshinsim/gcsim/blob/e86d15dd460a02491ad4d9305525c434d0763de4/internal/characters/linnea/asc.go#L49-L91) 和 [Genshin Optimizer](https://github.com/frzyc/genshin-optimizer/blob/5ef2a36330492ce54ea3df5bffae99f4bcb34f0d/libs/gi/formula/src/data/char/Linnea.ts#L134-L146) 均支持按 5% 计算，未见 150 上限。3,400 防御时，兹白前台由兹白获得 **170 精通**。钟离前台则钟离获得 0，莉奈娅获得 170。莉奈娅本人前台只计一次。

**二次转化的游戏内复核方法。** 当前按不转化计算。 让莉奈娅成为全队最高精通者，钟离前台，纳西妲开大且精通分享未达上限。对照莉奈娅获得天赋前后的精通，检查钟离吃到的分享基数是否包含这 170 点。若计入，分享值应额外增加 `170 × 25% = 42.5`。仅查看莉奈娅自己的精通面板无法区分。

### 04　莉奈娅一命「历览编录」 · `LinneaC1`

普通月结晶定额和莉奈娅自身「百万吨重锤」走不同分支，同一击只取其中一种。普通岩伤不吃这笔定额。

以 2,000 防御为例，一命普通月结晶单次定额为 `2,000 × 75% = 1,500`。六命的分歧如下。

| 六命的解释 | 单次定额 |
| --- | ---: |
| 消耗两份记录，只将增量提高至原本的 150% | 2,250 |
| 消耗两份记录，同时将两份都计入伤害，再乘 150% | 4,500 |

**核对结论。** 记录充足时采用第二种，保留[现行队友规则](../../../kuutar_core/src/effects.json)和[自身倍率](../../../kuutar_core/src/skills/lunar.rs#L176-L186)。[gcsim](https://github.com/genshinsim/gcsim/blob/e86d15dd460a02491ad4d9305525c434d0763de4/internal/characters/linnea/cons.go#L45-L56) 的[六命参数](https://github.com/genshinsim/gcsim/blob/e86d15dd460a02491ad4d9305525c434d0763de4/internal/characters/linnea/cons.go#L225-L229)和 [Genshin Optimizer](https://github.com/frzyc/genshin-optimizer/blob/5ef2a36330492ce54ea3df5bffae99f4bcb34f0d/libs/gi/formula/src/data/char/Linnea.ts#L148-L196) 都将消耗份数和每份倍率分别相乘。

- 普通月结晶一命加 1,500，六命加 `2,000 × 75% × 2 × 1.5 = 4,500`。
- [简化模式选取的重锤](simple-roster.csv#L295)单次可用满记录时，一命加 `2,000 × 150% × 5 = 15,000`，六命加 `2,000 × 150% × 10 × 1.5 = 45,000`。这是同一次命中的定额，不再叠 4,500。六命满辉的月结晶擢升另算。

## 二、触发门槛或常用状态待确认

### 05　温迪「自由的凛风」 · `VentiTalentFreedom`

[归属表](../../../src/algorithms/buff-groups/ownership.json#L334)把最低命座记为零命。[风系报告](reports/14-characters-anemo.md)将团队效果列为魔导强化后的四命，战技或爆发后给温迪和当前前台角色 25% 风伤。基础四命的本人增益应单独判断。

**核对结论。** 团队效果需温迪四命、完成对应「魔女的课业」且已施放战技或爆发。队伍只有温迪一名魔导也能生效。三命即使双魔导也不给魈加风伤。四命完成课业后，温迪本人和前台魈各得 **25% 风伤**，其他后台角色不取，温迪自己前台也只算一次。未完成课业的基础四命只涉及温迪本人拾取元素微粒或晶球后的收益。见 [KQM 温迪命座](https://library.keqingmains.com/venti/) 和 [Genshin Optimizer 的课业与四命判断](https://github.com/frzyc/genshin-optimizer/blob/5ef2a36330492ce54ea3df5bffae99f4bcb34f0d/libs/gi/formula/src/data/char/Venti.ts#L127-L180)。

### 06　八重神子一命「野狐供真篇」 · `YaeMikoC1`

[雷系报告](reports/13-characters-electro.md)列出神子本人触发普通超导、星超导或造成星超导反应伤害后的团队增益，雷伤和星超导伤害对应加成各 50%。队友规则另要求 `stellar_conduct` 开启。

**核对结论。** 一命且完成「魔女的谕示·大妖怪之谕」后，神子本人触发普通超导即满足条件，无需再检查实时辉映。队友单独触发不能替代神子触发。只凭队伍有冰雷两色，无法判断触发归属。见 [KQM 神子强化命座](https://library.keqingmains.com/characters/electro/yae-miko) 和 [Genshin Optimizer 对谕示和辉映的分别判断](https://github.com/frzyc/genshin-optimizer/blob/5ef2a36330492ce54ea3df5bffae99f4bcb34f0d/libs/gi/formula/src/data/char/YaeMiko.ts#L107-L158)。

**简化场景。** 按神子持续布樱，有冰角色时假设杀生樱已触发一次超导或星超导。只给普通雷伤和直接星超导对应加成。沿用一命自身的 `stellar_conduct` 配置开关，不改变队伍的辉映判断，也不会把普通雷伤改为星超导。

### 07　八重神子二命「望月吼哕声」 · `YaeMikoC2`

[自身公式](../../../kuutar_core/src/branches/yae.rs#L13)检查辉映，队友规则只检查受益者和位阶。报告给出一至四阶依次增加 60、90、120、200 精通。神子本人和当前前台可受益，其他后台角色不取。

**核对结论。** 二命且已完成谕示，场上有杀生樱即可，未见实时辉映门槛。初始二阶给 **90**，三阶给 **120**，四阶给 **200**，无樱给 0。按常用持续输出并已布好三株相连的杀生樱时可取四阶，与[当前二命杀生樱代表技能](simple-roster.csv#L181)一致。神子前台只得一份。见 [KQM 神子二命](https://library.keqingmains.com/characters/electro/yae-miko) 和 [Genshin Optimizer 的受益者判断](https://github.com/frzyc/genshin-optimizer/blob/5ef2a36330492ce54ea3df5bffae99f4bcb34f0d/libs/gi/formula/src/data/char/YaeMiko.ts#L175-L180)。

### 08　莫娜一命「沉没的预言」 · `MonaC1`

现行规则按反应触发者的前后台取 15% 或 24%。涉及蒸发、感电、月感电、水扩散、月结晶。纯水直击和月绽放不在此列。

**核对结论。** 一命且已命中星异目标触发增益后，基础版前后台均为 **15%**。完成莫娜对应课业后，前台胡桃蒸发仍为 15%，后台香菱蒸发为 `15% × 160% = 24%`。看反应触发者的位置。无需第二名魔导，另行判断「水星天的辉光」。见 [KQM 莫娜基础与强化命座对照](https://library.keqingmains.com/characters/hydro/mona) 和 [Genshin Optimizer 的课业判定](https://github.com/frzyc/genshin-optimizer/blob/5ef2a36330492ce54ea3df5bffae99f4bcb34f0d/libs/gi/formula/src/data/char/Mona.ts#L162-L202)。

### 09　伊法「救援要义」 · `IfaTalent2`

[风系报告](reports/14-characters-anemo.md)将其列为一破天赋。需要伊法处于夜魂加持，并读取全队当前夜魂点数。仅凭队伍名单无法确定这个数值。

- 全队共 70 夜魂时，报告给出的零命值为 70 点，二命为 `70 + (70 − 60) × 4 = 110` 点。
- 队友规则每点给普通扩散和感电 1.5%、月感电 0.2%、星扩散 0.24%。

**已接入星扩散增伤。** [KQM 伊法天赋](https://library.keqingmains.com/characters/anemo/ifa)列出星扩散每点 0.24%，[Genshin Optimizer](https://github.com/frzyc/genshin-optimizer/blob/5ef2a36330492ce54ea3df5bffae99f4bcb34f0d/libs/gi/formula/src/data/char/Ifa.ts#L110-L143)也将其单列为星扩散反应增伤。对应[当前直接星扩散公式](../../../kuutar_core/src/branches/stellar.rs#L108-L116)的 `StellarSwirlBonus`。100 点应向该区加 **24 个百分点**，最终伤害还受同区其他加成影响。

**简化取值。** [伊法开战技获得的 80 点夜魂](https://keqingmains.com/q/ifa-quickguide/)对应 80 点救援要义，二命起为 `80 + (80 − 60) × 4 = 160` 点。不额外估计其他角色的夜魂。伊法站场时，后台伊涅芙的月感电分别增加 16% 或 32%，后台奥黛塔的星扩散分别增加 19.2% 或 38.4%。伊法本人的[秘药弹](simple-roster.csv#L233)为普通风伤，不直接受益。

## 三、原报告与当前源码的差异

原水系报告把以下两项描述为“自身连续计算、队友向下取整”。修正前两条路径均取整。[自身水系公式](../../../kuutar_core/src/skills/hydro.rs)和[队友规则](../../../kuutar_core/src/effects.json)现已统一保留不足整千的部分。其他效果仍沿用原先的 [`thousands()`](../../../kuutar_core/src/skills/mod.rs#L143) 规则。

### 10　坎蒂丝四破「漫沙陨穹」 · `CandaceTalent2`

取坎蒂丝最终生命上限，作用于祝祷下的前台元素普攻。爆发固定的 20% 仍保留。若手填最终生命已含二命加成，不再叠加。

**核对结论。** 按 `生命上限 / 1000 × 0.5%` 连续计算。30,500 生命时，四破应加 **15.25%**，连同爆发固定值为 **35.25%**。可用绫人瞬水剑验证，以那维莱特重击作不受益对照。见 [gcsim](https://github.com/genshinsim/gcsim/blob/e86d15dd460a02491ad4d9305525c434d0763de4/internal/characters/candace/asc.go#L29-L39) 和 [Genshin Optimizer](https://github.com/frzyc/genshin-optimizer/blob/5ef2a36330492ce54ea3df5bffae99f4bcb34f0d/libs/gi/formula/src/data/char/Candace.ts#L85-L90)。

### 11　妮露四破「翩舞永世之梦」 · `NilouTalent2`

只提高金杯条件下的丰穰之核伤害。取超过 30,000 的生命部分，每千加 9%，上限 400%。

**核对结论。** 按 `min(400%, max(0, 生命上限 − 30000) / 1000 × 9%)` 连续计算。30,500 生命加 **4.5%**，31,000 加 9%，按整数生命值计算首次封顶为 **74,445**。取整到千会推迟到 75,000。该项只需用丰穰之核核验。见 [BWIKI 妮露四破公式](https://wiki.biligame.com/ys/妮露)、[gcsim](https://github.com/genshinsim/gcsim/blob/e86d15dd460a02491ad4d9305525c434d0763de4/internal/characters/nilou/asc.go#L118-L126) 和 [Genshin Optimizer](https://github.com/frzyc/genshin-optimizer/blob/5ef2a36330492ce54ea3df5bffae99f4bcb34f0d/libs/gi/formula/src/data/char/Nilou.ts#L124-L138)。

---

**另有 4 条不在该表中。** 香菱四破已按前台或锁面板前拾取辣椒接入，加 10% 攻击力。多莉四命涉及低生命或低能量条件，梦见月瑞希一命的队友定额只给普通扩散，卡维爆发对应普通绽放，均不自动加入当前代表命中。详见[完整接入明细](simple-roster.csv)。
