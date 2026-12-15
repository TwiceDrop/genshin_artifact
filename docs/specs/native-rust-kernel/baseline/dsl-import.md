# 手法文件导入与生成器预览

## 文件导入

原生开关启用时，手法管理页沿用文件格式、角色目录、生成器配置和源码一致性检查。随后只传 `{"operation":"validate_dsl","source":"result = 1"}`。Rust 复用执行路径的分词和语法解析，成功返回 `true`，失败给出 `dsl` 阶段、`source[行:列]` 和原因。没有当前角色、武器或圣遗物时也能检查文件。

导入期间会解析逐段状态、BUFF 规则名和别名，允许先引用再声明，并检查已移除的独立星月反应、动态伤害索引、常量类型和除零。普通技能参数可引用待绑定的名字，逐段技能参数需要常量表达式，逐段 BUFF 与状态字段需要常量值。语法通过不保证能执行。实际 `dsl` 或目标求值时还会绑定技能所属角色、技能名称、属性、附魔、装备参数和目标值。

账号切换、同账号重载、云恢复或组件销毁会中止待处理的原生校验。写入前仍使用既有账号与重载代数检查，旧响应不能写入手法库。校验失败会显示错误，不调用旧内核重试。普通构建保留原有 `DSLInterface.validateSource`。本次只调整原先执行语法校验的本地文件导入，在线目录与分享链接沿用既有校验流程。

## 生成器

管理页和配装页共用 `DslGenerator.vue`。原生预览按可见技能索引去重，通过 `single.preview` 一次提交当前分段配置、BUFF、武器覆盖值、技能配置和附魔。响应按技能索引匹配，沿用已有反应标签和“显示全部”行为，逐技能错误与请求错误分别展示。切换角色后先清除旧命中映射，隐藏选择器或退出组件时取消请求。

分段配置的纯合并函数位于 `beta-data/dsl-segment-state.mjs`。生成器直接读取该函数，避免仅为合并输入而加载旧版逐段求值器及其 BUFF 规则表。`dsl-segment-target.mjs` 沿用原导出，旧入口继续调用同一函数。

## 合成验收

| 检查 | 结果 |
| --- | --- |
| 旧组合内核 `api.DSLInterface.validateSource` 对照原生 CLI | 176 条源码，两端均接受 94 条、拒绝 82 条，判定差异 0。原生拒绝项均带阶段和行列号 |
| Rust `dsl_import` 和 `dsl` | 4 + 5 项通过，覆盖语法与执行绑定的差异、前向引用、源码定位、独立反应和已有执行结果 |
| Node `dsl-link-context` | 25 项通过，含原生与旧入口、错误不写库、4 类取消和原有分享上下文 |
| Node `native-dsl-generator` | 4 项通过，编译两个 Vue 单文件组件，运行生成器 setup、真实 Vue 响应和单人预览适配器，模拟原生传输 |
| Node `dsl-generator-7201` 与 `dsl-segment-states` | 2 + 14 项通过，覆盖原有生成源码、状态合并和逐段求值 |

在 Windows 工作区复验时使用以下命令。输入全部由测试代码创建，Node 组件测试未启动实际浏览器、Tauri 或 Android 宿主。此处的 176 条只比较是否接受，不要求错误文字相同，不能推断全部 DSL 语法或整端功能已验收。

```powershell
$env:CARGO_TARGET_DIR = Join-Path (Get-Location) '.cache/test/kuutar-dsl'
cargo +stable test --locked --offline --manifest-path kuutar_core/Cargo.toml --test dsl_import --test dsl
node --no-warnings beta-tools/native-baseline/dsl-import.mjs .cache/test/kuutar-dsl/debug/kuutar_core.exe
node --test tests/dsl-link-context.test.mjs tests/native-dsl-generator.test.mjs tests/dsl-generator-7201.test.mjs tests/dsl-segment-states.test.mjs
```
