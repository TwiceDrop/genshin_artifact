# 名册展示、截图核对和导入突破判断

## 输入和口径

这两处读取的是不同的角色基础值。以 7.3.00 的公共接口和展示表为对照。

| 请求 | 输入来源 | 原生结果 |
|---|---|---|
| `ascension_hp` | 旧组合内核无圣遗物、无增益时的「角色基础生命」 | 批量返回所有角色在 20、40、50、60、70、80 级突破前后的整数对。导入时只请求一次公开表，不传入账号或存档 |
| `roster` 的 `panel` | [游戏展示表](../../../../beta-data/roster-attributes.mjs) | 角色、武器和圣遗物的未取整展示面板，保留无条件效果、空属性行和来源顺序。没有战斗状态、队友、共鸣或临时增益 |
| `roster` 的 `weapons` | 同一展示表 | 按输入顺序批量返回武器的基础攻击和副属性，含低星等级上限 |
| `roster` 的 `compare` | 展示表与[副词条档位表](../../../../src/algorithms/artifact-roll-tiers.mjs) | 由截图读数选取一组可以同时成立的强化记录，输出按游戏精度显示的数值字符串 |
| `roster` 的 `export` | 同上 | 单行副词条所有可能的未取整总和一致时用该总和，否则保留原值；只影响导出面板，保留原始条目 |

[前端适配](../../../../src/native/roster.mjs)只传面板必需的角色、武器、圣遗物字段和可选的来源标签或比对目标。属性和来源都以有序键值对跨端传输，再还原为原对象结构。导出在请求前固定所选条目，避免等待期间切换装备导致明细和合计错配。

突破判断保留原转换器的优先顺序。来源有明确突破字段时用该字段，否则在临界等级对照两侧基础生命。误差 3 点仍可判定，4 点不采用。转换前准备公开表，转换和存档写入的顺序不变。

## 独立核对

- 凯亚 1 级基础生命 975.6164，攻击力 18.6984 加上无锋剑的 23.245。两件角斗士的终幕礼提供的 18% 对该和生效。珊瑚宫心海的固有天赋保留暴击率 −100% 和治疗加成 25% 两条来源。
- 两件初始五星各有一条面板显示 7.8% 的暴击伤害。真实值为 7.77% × 2，加 50% 后显示 65.5%。截图写 65.6% 时返回可成立的 65.5%，不会把两条展示值直接相加。
- 每件的总次数等于星级减一或减二，再加等级除以 4 的整数部分。负的初始次数不可取，行数为总次数与 4 的较小者，单行最多增加等级除以 4 的整数部分。0 级五星出现需要两次强化值的同一行时，报出该件的 `artifacts[i].sub_stats`。
- 所有目标先比较不一致项数，再比较显示单位下的总差值。并列时保持档位和候选的原枚举顺序。没有读数的属性不计入差值。
- 例子「叶洛亚」在 80 级的突破前后生命为 10602、11134。合成导入验证前后值、显式突破字段优先、缺失生命与原对象保持不变。

## 可复现验证

以下命令从仓库根目录执行。所有名册与导入样例均由公开元数据和合成装备生成。

```powershell
$env:CARGO_TARGET_DIR = Join-Path (Get-Location) '.cache/test/native-potential'
cargo +stable test --offline --locked --release --manifest-path kuutar_core/Cargo.toml --test roster --test ascension
$exe = Join-Path $env:CARGO_TARGET_DIR 'release/kuutar_core.exe'
node beta-tools/native-roster/data.mjs
node --no-warnings beta-tools/native-roster/compare.mjs $exe
node --no-warnings beta-tools/native-ascension.mjs $exe
node --no-warnings --test --test-reporter=spec beta-tools/native-roster/ui.test.mjs tests/screenshot-ocr-retry.test.mjs tests/roster-attributes.test.mjs tests/roster-panel-rolls.test.mjs
```

`data.mjs` 默认只读比对 [Rust 静态表](../../../../kuutar_core/src/roster/tables.json)。公开展示表更新时可传 `--write` 重新生成。

- 145 名角色、259 把武器、65 套圣遗物和 1 至 5 星档位共 4300 次原生请求。3795 份面板逐值和来源顺序一致，5698 条武器数据、74 次截图推断和 172 次导出逐值一致。
- 145 名角色 × 6 个临界等级 × 2 种突破状态，共 1740 个整数，与公共组合内核逐值一致。全部检查正负 3 和 4 点的边界。
- Vue 组件验证为脚本与模板编译。截图重试、取消、导出换装和请求字段采用模拟宿主测试。以上不涉及真实账号、真实截图或浏览器存档。
