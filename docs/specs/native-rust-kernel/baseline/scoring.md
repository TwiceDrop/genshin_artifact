# 单人预览、动态评分和词条收益

属于[任务 06](../issues/06-single-catalog.md)。使用 Windows x64、Rust stable、Node.js 24 和 7.3.00 组合入口。所有输入均为合成装备，旧内核只用于测试侧的比较。

## 单人显示与配装比较

[预览](../../../../kuutar_core/src/analysis.rs)先计算一份面板，将同一角色的有效技能按实际元素和反应绑定。某一段未解锁时，该段保留字段和阶段，其他技能仍可查看。对所有角色和特殊模式共 163 组输入，逐组对照面板来源的合计与独立面板值，共 2,771 项。用旧入口列出应显示的反应，对照独立单次请求，3,765 个命中值一致，另有 177 项仅处于未激活或未解锁状态。独立公式和已确认差异见[通用角色](skills.md)、[特殊角色](branches.md)与[配装目标](targets.md)。

[候选比较](../../../../kuutar_core/src/analysis/builds.rs)将多套装备放入一次请求。装备集合、属性转化与反应伤害按每套重新计算。沿用页面既有的七项属性扰动和 1e−7 相关性阈值，暴击和非暴击结果不同则展示双暴。返回顺序与输入相同，逐套错误保留行号。在安柏合成样例里，空装攻击 505.92，换上羽毛后攻击 816.92、充能 120%。插入一条重复编号的错误记录后，前后两条空装结果仍相同。

## 收益与评分

- `bonus_per_stat` 逐个计算十种词条各一至十次强化的收益。用仅在 40 到 60 精通间有收益的手法验证中间点不会因末项为零而丢失。
- [最优收益曲线](../../../../beta-tools/native-skills/curve.mjs)按预算枚举合法分配。8 条合成曲线的 40 个预算点与 1,104 种分配经过对照。停止后保留已经完整求完的预算点，不把中断的预算列为完整。
- [动态评分](../../../../kuutar_core/src/scoring/dynamic.rs)保留两种评价基准。A 固定套装和主词条，B 可更换套装与主词条。对五个部位的 32 个子集逐一计分，按 Shapley 权重分摊贡献，单件分按去掉该部位后的增量与最佳替换比较。五件每件精通均为 140、目标只取精通、固定主词条时，基线 0、当前和参考均 700，每件 70 分，合计 350 分。将其中一件改成 117，整套减少 23，归一化后 338.5 分。零收益、约束不可行、取消和不合法强化记录有独立断言。
- 理论参照保留 7.3 的确定性局部搜索。返回 `certified=false`，区分局部停止和遍数预算耗尽。限制为一次遍历时，参照可能低于现有装备，按比值归一化的整套分可以高于 350。没有把数值截断，也没有把它当作全局最优。上述 700 精通的独立测试采用默认 12 遍预算。
- [页面请求对照](../../../../beta-tools/native-skills/dynamic.mjs)用 48 种合法五星套装，交叉两个评价基准与技能、DSL 两类目标。四次计算共 944 个数值字段在 `1e−8 × max(1, |参考值|)` 范围内。计时、平台消息和原请求副本不参与数值比较。装备合法性、潜力与静态评分的记录分别见[潜力与套装](potential.md)和[名册](roster.md)。

## 复跑

```powershell
$env:CARGO_TARGET_DIR = Join-Path (Get-Location) '.cache/test/native-scoring'
cargo +stable test --offline --locked --manifest-path kuutar_core/Cargo.toml --test scoring
$exe = Join-Path $env:CARGO_TARGET_DIR 'debug/kuutar_core.exe'
node beta-tools/native-skills/preview.mjs $exe
node beta-tools/native-skills/curve.mjs $exe
node beta-tools/native-skills/dynamic.mjs $exe
```
