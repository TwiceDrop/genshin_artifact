# 武器计算差异复核清单

Status: done

沿用用户提供的 P1 汇总编号。下表保留修正前的原生计算器复现值，数值以精一示例为主。处理后的规则见文末。验证使用合成数据，未进游戏验证。

## 共用内核的 15 项

| 编号 | 武器 | 本地复核结果 | 与说明的差异或处理方式 | 源码 |
| --- | --- | --- | --- | --- |
| 1 | 掠食者 | 0、1、2 层分别增加 10%、110%、210%，平台资格另判 | 精一各层应为 0%、10%、20% | [bow.rs](../../../kuutar_core/src/equipment/weapons/bow.rs) |
| 2 | 最初的大魔术 | 同色 3 人，异色 0 → 1，攻击加成由 0 变 48% | 四火队应保留同元素加攻 | [bow.rs](../../../kuutar_core/src/equipment/weapons/bow.rs) |
| 3 | 筑云 | 0 层与 2 层均为 40 | 应为 0 和 80 | [bow.rs](../../../kuutar_core/src/equipment/weapons/bow.rs) |
| 4 | 白雨心弦 | 1 层且三层覆盖为零仍加 28%。达过三层后另有 4 秒宽限 | 未曾达到三层时应为 0 | [bow.rs](../../../kuutar_core/src/equipment/weapons/bow.rs) |
| 5 | 星鹫赤羽 | 两名异色、未扩散时，这两项均为 0 | 应保留 48% 重击与 24% 爆发，仅攻击依赖扩散 | [bow.rs](../../../kuutar_core/src/equipment/weapons/bow.rs) |
| 6 | 黎明破晓之史 | 满覆盖魔导时 72% | 魔导只加快恢复，精一上限仍为 60% | [bow.rs](../../../kuutar_core/src/equipment/weapons/bow.rs) |
| 7 | 弥坚骨 | 基础攻击增加 0.16 | 应给普攻附加总攻击的 16% 作为定额 | [sword.rs](../../../kuutar_core/src/equipment/weapons/sword.rs) |
| 8 | 岩峰巡歌 | 凯亚物理增伤多出 12.589% | 应只给七元素 | [sword.rs](../../../kuutar_core/src/equipment/weapons/sword.rs) |
| 9 | 金流监督 | 莱欧斯利三层 15.6%，沃雅妮莎 48%。两人都多出 42% 星超导 | 普攻每层应为 16%，说明无星超导增伤 | [catalyst.rs](../../../kuutar_core/src/equipment/weapons/catalyst.rs)、[mod.rs](../../../kuutar_core/src/catalog/mod.rs) |
| 10 | 木棉之环 | 覆盖率 0 的丽莎仍有 7.8% 普攻增伤 | 应受战技触发条件限制 | [catalyst.rs](../../../kuutar_core/src/equipment/weapons/catalyst.rs) |
| 11 | 镇山之钉 | 覆盖率 0 仍给七元素各 12% | 应只加战技伤害 | [polearm.rs](../../../kuutar_core/src/equipment/weapons/polearm.rs) |
| 12 | 纯水流华 | 按总生命整千计算，转换部分还会加物理 | 应只看清除的生命之契且只加元素，非整千的取值仍需核实 | [catalyst.rs](../../../kuutar_core/src/equipment/weapons/catalyst.rs)、[weapons.rs](../../../kuutar_core/src/equipment/weapons.rs) |
| 13 | 千夜浮梦 | 一名异色队友给七种元素各 10% | 应只给佩戴者自身元素 | [catalyst.rs](../../../kuutar_core/src/equipment/weapons/catalyst.rs) |
| 16 | 苍古、松籁、终末 | 三个 20% 同时加成，合计 60% | 同类攻击只取一份，保留各自独有增益 | [support.rs](../../../kuutar_core/src/buffs/support.rs) |
| 17 | 千夜、西福斯、玛海菈，另涉及晚星 | 双千夜仅 40 精通，双西福斯仅 10.8% 充能，双水色或双晚星仅 72 攻击。后三例来源精通各 1000 | 可叠加的同名来源应各算一份，例中分别应为 80、21.6%、144 | [buffs.rs](../../../kuutar_core/src/buffs.rs)、[buffs.rs](../../../kuutar_core/src/buffs.rs) |

## 技能条件、输入、路径或文案的 4 项

| 编号 | 武器 | 本地复核结果 | 与说明的差异或处理方式 | 源码 |
| --- | --- | --- | --- | --- |
| 14 | 悬黎千钧 | 接受 3＋3，给 192 精通和 36% 攻击。简化只按实际队员数 | 两类合计上限 3 层 | [bow.rs](../../../kuutar_core/src/equipment/weapons/bow.rs) |
| 15 | 弹弓 | 精一命中 +36%，超时 −10%，开启且覆盖为零时为 0。简化按及时命中 | 场景设置。按命中开启并取 100% 覆盖，不改处罚公式 | [bow.rs](../../../kuutar_core/src/equipment/weapons/bow.rs) |
| 18 | 圣显之钥 | 生命 40000 产生的 80 精通在两条路径上分类不同 | 单人队友精通可再转化，四人轴及自身团队部分不可再转化。游戏机制待核 | [support.rs](../../../kuutar_core/src/buffs/support.rs)、[sword.rs](../../../kuutar_core/src/equipment/weapons/sword.rs)、[party.rs](../../../kuutar_core/src/equipment/axis/weapons/party.rs) |
| 19 | 尘光七谕 | 手动正确传入时 2000 攻击给前台 20%、后台魔导 10%、后台非魔导 0。预设自动关联遗漏后台魔导分支 | 文案写错半效对象，自动关联也需补分支 | [support.rs](../../../kuutar_core/src/buffs/support.rs)、[buffs.rs](../../../kuutar_core/src/support/buffs.rs) |

## 修正结果

简化和专业模式的单次计算共用修正后的 Rust 规则。重新计算旧方案时结果可能改变，未改写已保存的数据。原始发布 WASM 保持原样。

- 1–6 按层数、队伍构成、增益覆盖分别计算。白雨心弦只有三层时才按三层覆盖率给爆发暴击，单次计算不推演掉层后的 4 秒。掠食者沿用已有层数输入，不新增平台检测。
- 7–11 弥坚骨只给普攻附加攻击定额。岩峰巡歌只加元素伤害。金流监督对各角色使用相同倍率，三层有攻速，去掉星超导加成。木棉之环读取覆盖率。镇山之钉只加战技伤害。
- 12 单次计算以[纯水流华自身产生的生命之契](https://wiki.hoyolab.com/pc/genshin/entry/3988?lang=zh-tw)为准。精一按生命上限 × 24% × 0.002% 连续换算，上限 12%，再乘清除覆盖率。四人轴保留实际清除量。
- 13–15 千夜浮梦只加装备者自身元素。悬黎千钧同元素优先，异元素补足至多三人。弹弓简化模式固定及时命中，专业模式保留超时和覆盖率的区别。
- 16–17 千年的大乐章按属性取最高值，含目标自身武器。千夜、西福斯、玛海菈和晚星按独立来源叠加，同一来源重复传入只算一次。
- 18 圣显之钥的自身与团队精通均计入反应，不再转化为另一项面板增益。[KQM 机制记录](https://library.keqingmains.com/equipment/weapons/swords)核对了万叶天赋和千年的大乐章的同类效果。
- 19 尘光七谕的自动预设关联按受益人判定。前台全额，后台需满足魔导·秘仪且受益人是魔导角色才取一半。手动添加仍遵循手动声明规则，已订正简体中文说明。

回归用例见 [Rust 武器测试](../../../kuutar_core/tests/weapon_corrections.rs)及[简化模式联测](../../../tests/simple-calculation.test.mjs)。
