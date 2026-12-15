# 角色与武器的基础面板

[静态表生成器](../../../../beta-tools/native-baseline/catalog-data.mjs) 读取本仓库的角色、武器目录，`roster-attributes` 成长与突破表、`mona_core` 数值数组和扩展武器逐级数据。[原生目录](../../../../native-kernel/src/catalog/mod.rs) 查询 145 个角色的基础生命、攻击、防御、突破属性、武器类型及元素，以及 259 把武器的白值、类型和副词条。天赋、命座、武器被动及套装效果由面板层另算。例如菈乌玛 90 级突破为 115 精通，额外 200 精通属于天赋。

## 取值规则

- 等级 20、40、50、60、70、80 分开保存突破前后值。以组合内核为对照，老角色按相邻锚点插值。安柏 43 级的三项基础值是 4557.5、107.5、289.3。玛薇卡 90 级为 12552、359、791.61。Anastasya 和 Danica 保留逐级整数。
- 老武器副词条按五级一档。一级取首项，二至四级落在零级档，可能略低于一级。`AThousandBlazingSuns` 一级暴击率 0.024，二级约 0.02303158。低星武器 70 级后保留原内核的封顶数值，供已有请求复算。扩展武器和部分新武器按逐级表取值。
- 12 把扩展武器的副词条在两个旧入口间存在精度差。普通角色从发布表 90 级副词条起算，再加扩展表当前等级相对 90 级的差值。新角色 Vesna、Vodyanitsa、Mitya、Valeriy、Anastasya、Danica 由扩展路径按逐级表取值。例如 `AthameArtis` 的 90 级暴击率分别为 0.331 和 0.3308。这一偏移仅用于发布表路径，见 [published_secondary_offset](../../../../native-kernel/src/catalog/tables.rs)。
- 展示表与实际组合内核存在差异。安柏 80 级未突破的生命为 8358，展示为 8385。旅行者 40 级突破后的生命为 5031，展示为 5013。爱诺 90 级实算突破加 24% 攻击力，展示加 96 精通。雷泽 40 级突破后到 50 级突破前，实算加 75% 物理伤害，展示加 7.5%。这里保留实算，差异待确认，未调整原数据。

## 合成对照

[对照生成器](../../../../beta-tools/native-baseline/catalog-reference.mjs) 通过组合内核公开的 `get_attribute` 读取空圣遗物输入，取角色与武器的基础来源。18 把扩展武器及 `StarsealedEdict` 的实算白值以额外 100% 攻击力的面板变化扣除角色白值求得。首轮副词条只与同源逐级表比较，后续[装备复核](equipment.md)发现了上面的精度差，现改为与同一角色使用初始武器时的面板比较并扣除精一常驻效果。其余特定武器按脚本明确的无额外层数配置提取副词条。

[原生测试](../../../../native-kernel/tests/catalog.rs) 核对 145 × 106 个角色状态和 259 × 96 个武器状态，合计 40,234 组均通过，数值容差 `1e-8 × max(1, |参考值|)`。这批只验证成长数值及属性类型。测试不读取玩家数据。

在仓库根目录执行下列命令。第一条只检查静态表，明确要重新生成 `tables.rs` 时再加 `--write`。常规测试可省去参考数据生成和 `-- --include-ignored`。临时参考数据与构建产物均置于 `.cache/test/native-catalog/`，用完清理。

```powershell
node beta-tools/native-baseline/catalog-data.mjs
node beta-tools/native-baseline/catalog-reference.mjs
$env:CARGO_TARGET_DIR = Join-Path (Get-Location) '.cache/test/native-catalog'
cargo +stable test --offline --manifest-path native-kernel/Cargo.toml --test catalog -- --include-ignored
```
