# 单人配装的队友预设、自动 BUFF 和套装选项

[任务 06](../issues/06-single-catalog.md) · [任务 10](../issues/10-native-integration.md) · [配装入口](optimization-ui.md) · [独立对照](../../../../beta-tools/native-support/compare.mjs)

## 一次请求如何生成队伍上下文

[页面适配](../../../../src/native/support.mjs)导出 `nativeSingleTeamContext(recipient, selectedSources, presets, getArtifact, convertArtifact, options)`，末参接收 `signal`、`artifactConfig`、`artifactEffectMode`。返回原有的 `buffs`、`automatic`、`sources`、`issues`、`team_context` 及 `effectiveArtifactConfig`。无队友时仍会根据当前角色及手动 BUFF 推断套装选项。

1. [预设读取](../../../../src/algorithms/single-team-presets.mjs)按原顺序读取至多三名队友，检查重复角色、来源 ID、保存的装备和当前库存。只把选中队友的当前装备、解锁的 BUFF、触发设置及配装所需字段送入一次 `support` 请求。主角色手动 BUFF 只发送名称和来源字段。读取时对嵌套设置取快照，Vue 能跟踪深层修改，取消过期请求。页面不用写回存档。
2. [Rust 入口](../../../../kuutar_core/src/support/mod.rs)逐人解码，在副本上按 7.3 的[旧字段约定](../../../../kuutar_core/src/support/preset.rs)读取角色和武器。来源选择自定义套装时使用保存的选项，自动模式沿用旧入口的空配置。公共 `Loadout` 装备当前圣遗物后，[来源规则](../../../../kuutar_core/src/support/buffs.rs)从最终面板读取攻击力、生命值或元素精通。
3. 每人返回触发过的 `effectNames` 和经过手动覆盖后的 `automatic`，失败则返回 `error` 或 `occupied`。仅面板和触发都成功的队友占用圣遗物。单个预设出错保留其他来源及原有提示顺序。传输失败直接报错，取消不采用迟到结果。
4. 优先按 `source_effect` 覆盖，再按 `source_id` 和名称匹配。没有来源 ID 的旧手动条目只覆盖对应角色专属效果。不同武器的通用攻击或增伤效果保留独立来源。
5. [自动套装选项](../../../../kuutar_core/src/support/sets.rs)从生效的 BUFF 提取队友。来源角色依次取成功关联的预设、`source_character`、效果目录里 `source_buff` 或名称对应的角色。相同角色只算一次。只关联、没有任何生效 BUFF 的队友不增加套装人数。自定义模式保留原配置。配装搜索按每套候选的实际件数应用效果。

## 覆盖范围和已确认差异

- 7.3 选择器仍列出沃雅妮莎、薇斯纳、奥黛塔、七七和桑多涅。计算接口同时支持已保存的 `Mitya`、`Valeriy` 来源。黑蚀和尘光七谕的前台增益、沃雅妮莎专武层数、触发状态和精炼等级均由来源决定。纺夜天镜需要两状态同时生效时保留旧入口的队友反应未接入错误。两项都是部分覆盖时不能猜测重叠比例。
- 七七二命按[已确认的基础攻击力修正](branches.md#已记录的分歧)处理。90 级七七和无锋剑的基础攻击力合计为 287 + 185 = 472。辉映时旧版多加 0.5 点，六命传出 472.5。修正后多加 236 点，传出 708。对照脚本先断言 7.3 的二命项恰为 0.5，再按独立的角色与武器基础值修正预期，其他字段仍逐项核对。
- 沃雅妮莎二命的普通模式给普通冰伤增加 50% 暴击伤害。直接星扩散和直接星超导都要排除这部分加成。裸装零命桑多涅的第 18 号技能在仅有该项 BUFF 时，普通模式下非暴击 1339.03984，暴击 2008.55976，星模式下暴击 2811.983664。另测薇斯纳风星扩散、桑多涅冰星超导和凯亚普通冰伤。

## 对照与复现

[样例](../../../../beta-tools/native-support/cases.mjs)全由合成数据构造。[基准加载器](../../../../beta-tools/native-support/reference.mjs)用本地 Git 对象 `089749f8e3bbd617296cf5671f8200bcb32b6766` 解出 7.3.00 的独立计算入口和 WASM，只在基准进程中加载。原生端由模拟 Tauri 传输连接真实 Rust CLI。两边运行前后均检查输入、库存和预设未变化。字符串、顺序、来源、错误和配置键逐项比较，数值允许误差为 `1e-8 × max(1, |预期值|)`。

| 样例 | 数量 |
| --- | ---: |
| 145 名穿戴者各自无队友及多来源组合 | 290 |
| 按 7.3 BUFF 目录逐项查找角色来源 | 282 |
| 七名队友的命座、前后台、等级突破和自定义面板 | 105 |
| 七名队友与全部同类型武器组合 | 401 |
| 七名队友各自佩戴 65 套圣遗物 | 455 |
| 配队、模式、手动覆盖、触发和武器交互 | 25 |
| 旧存档、导入来源标识、完整套装配置 | 18 |
| 装备占用、遗漏、触发及武器参数错误 | 28 |
| **合计** | **1,604** |

其中 1,454 组直接对齐 7.3，150 组应用上述七七修正。[下游对照](../../../../beta-tools/native-support/targets.mjs)另从中取 87 组，覆盖面板、单次命中、DSL、词条收益和配装。收益用额外一条 5.8% 攻击力独立计算。两套候选换沙漏打破饰金之梦四件套，逐套核对面板、攻击排名、伤害排名和装备 ID。所有断言通过，数值最大绝对误差约 `1.46e-11`。

在 Windows、Node 24.19.0、Rust stable 1.97.1 下执行以下命令。Rust 专项 7 项及 Node 专项 11 项通过。单独禁用 WebAssembly 后，原生适配的 5 项也通过。此次未使用真实玩家数据，未做浏览器、桌面或安卓真机测试。

```powershell
cargo +stable test --manifest-path kuutar_core/Cargo.toml --offline --locked --target-dir .cache/test/native-support --test support
node --test tests/native-support.test.mjs tests/single-team-context.test.mjs
node --input-type=module -e "globalThis.WebAssembly=undefined;await import('./tests/native-support.test.mjs')"
node beta-tools/native-support/compare.mjs .cache/test/native-support/debug/kuutar_core.exe
```

编译目录和基准快照都位于 `.cache/test/native-support/`，复现结束后可一起清理。
