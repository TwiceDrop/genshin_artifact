# Windows 与 Android 原生传输核对

配合 [任务 10](../issues/10-native-integration.md) 和 [GPU 核对](gpu.md)。分别核对共享客户端的 38 组请求，以及编译后业务页面的导入、配装、详情、评分和新动作轴往返。两轮都使用真实原生宿主、隔离存储与合成数据。

## 命令与任务生命周期

[共享客户端](../../../../src/native/client.mjs) 只有隔离构建打开 `VUE_APP_KUUTAR_NATIVE=1`。Windows 通过 [Tauri 命令](../../../../tauri-exe/src/native.rs)，Android 通过 [Capacitor 插件](../../../../android/app/src/main/java/com/mona/artifact/local/KuutarCorePlugin.java) 和 [JNI](../../../../kuutar_android/src/lib.rs)。两个宿主调用同一份 Rust 内核和 [任务登记表](../../../../kuutar_core/src/jobs.rs)。

| 客户端调用 | Windows | Android |
| --- | --- | --- |
| 发现设备 | `kuutar_devices` | `KuutarCore.devices` |
| 计算 | `kuutar_calculate`，通过 `Channel` 回传进度 | `KuutarCore.calculate`，通过 `progress` 事件回传 |
| 取消 | `kuutar_cancel` | `KuutarCore.cancel` |

- 发现设备返回 `{cpu,gpu,gpu_error}`。Windows 枚举适配器及不可用原因，CPU 是默认选择。GPU 需显式提供设备编号，只接联合搜索和批量队伍。Android 启动原生库成功后报告 CPU，GPU 列表为空。
- 计算发送 `{id,request,backend,adapter}`。两端通知均为 `{id,progress}`。Android 的 `PluginCall.resolve` 需对象，成功值包在 `{result}` 中，以支持数组类型的反应选项和原始批量评分。客户端统一解包。错误以 `{stage,field,reason}` 到达调用方，Android 把三项放在异常的 `data` 中。
- 任务排队前登记 ID，重复活动 ID 报错。取消返回 `{id,found}`。原生工作线程与图形锁独立于取消通路。Android 的串行执行器只调度请求，单次搜索仍可在 Rust 中多线程运行，回调经 Capacitor 的插件队列送达。队列中的任务也可以取消，结束时释放登记。
- [Tauri 能力](../../../../tauri-exe/capabilities/native.json) 只允许主窗口的 `http://127.0.0.1:47504/*` 调用 [三个命令](../../../../tauri-exe/permissions/native.toml)。模拟 IPC 对其他域名、端口、`localhost`、Tauri 本地页面和第二个窗口均拒绝调用。可参考 [Tauri 权限配置](https://v2.tauri.app/security/capabilities/) 及 [Rust 命令](https://v2.tauri.app/develop/calling-rust/)。
- [Android 构建](../../../../android/app/native.gradle) 沿用现有应用 ID、签名配置、最低 API 24 和 `https://localhost`。只有隔离标志启用时才执行 Cargo 双目标构建并注册插件。通过 [NDK Clang](https://developer.android.com/ndk/guides/other_build_systems) 显式指定两个目标和最低 API。按 [JNI 线程约束](https://developer.android.com/ndk/guides/jni-tips) 只共享 JavaVM 和全局监听引用，每个报告线程各自取得环境。

## 复现

Windows x64，Rust stable 1.97.1 MSVC，Node 24.19.0。Android Studio JBR 21，SDK 36，NDK 28.2.13676358，Gradle 8.14.3。需要本地 Cargo 和 Gradle 依赖缓存、两个 Android Rust 目标、空闲模拟器端口、已有 AVD `MonaOfflineTest`、WebView2 和空闲的应用回环端口。下例 0 为这台机器的实测硬件编号。先按 [GPU 核对](gpu.md) 枚举本机设备。

```powershell
& .\beta-tools\native-gpu\tauri-verify.ps1 -Adapter 0
& .\beta-tools\native-android\build.ps1
& .\beta-tools\native-android\verify.ps1 -Port 5570
& .\beta-tools\native-gpu\tauri-verify.ps1 -Adapter 0 -WebView -ReuseNativeSnapshot
```

1. 第一条在 `.cache/test/native-tauri` 用空 tar 和正式注册表测试 Tauri 模拟 IPC、访问限制、CPU 与 GPU 请求、无效设备和跨批取消。另用无测试特性的 Cargo check 检查过桌面宿主。
2. [准备脚本](../../../../beta-tools/native-transport/prepare.ps1) 复制对应版本的 Rust 代码到 `.cache/test/native-transport`，并构建 Windows CPU 参考程序。[合成请求](../../../../beta-tools/native-transport/fixtures.mjs) 来源于仓库单人、手动反应和兹白队样例。[探针](../../../../beta-tools/native-transport/probe.mjs) 只打包客户端与两端公开调用库。新快照从不带 `-ReuseNativeSnapshot` 的构建开始。重用时要求已存在同一轮的完整源文件副本。
3. [Android 构建](../../../../beta-tools/native-android/build.ps1) 在副本里同步 Capacitor，离线构建调试 APK 和测试 APK，检查双 ABI 文件、[16 KB 对齐](https://developer.android.com/guide/practices/page-sizes) 与 WASM 缺席。[模拟器测试](../../../../beta-tools/native-android/verify.ps1) 只启动无窗口、无快照的临时只读实例，指定序列号和 AVD 名称，若已有同名调试包就停止安装。通过 AndroidJUnitRunner 在真实 WebView 中读取探针结果，结束后退出模拟器。
4. [Windows 隔离宿主](../../../../beta-tools/native-gpu/webview.rs) 使用正式命令、ACL 和 Tauri 配置，以隐藏 WebView2 加载同一套合成请求。[临时服务器](../../../../beta-tools/native-gpu/webview.mjs) 仅绑定 127.0.0.1 的固定应用端口，若被占用直接失败。临时页面使用随机地址和独立的隐私浏览目录，结束时关闭宿主并清理该目录。未启动正式本机服务。

旧原始发布内核、桥接内核、扩展内核及追踪 WASM 均未放入测试页面。页面没有加载 JS 伤害或配装实现。Android 包的公开资源仅有合成请求、测试 HTML、客户端脚本和 Capacitor 同步的 Cordova 占位文件、许可文本。首次调试发现生产打包丢弃 Tauri Resource 声明，保留了其字段初始化表达式，导致 Android 页面提前报错。共享客户端改为从 Tauri 对外提供的 CommonJS 导出加载桌面能力，随后两端页面均完成核对。

## 同一组原生请求的实测

本轮以 `kuutar_core`、`kuutar_gpu`、`kuutar_android` 构建。Windows 和 Android 的 38 项请求覆盖全部 32 个操作。两个宿主对请求和模式列表计算的 SHA-256 均为 `796a3265be3233f2af5ca952dd320b3a48111bbfe3699154508570d82d986d71`。快照的 `branches/stellar.rs` 与源文件 SHA-256 均为 `e19d219f1c4d55bbe2299576d475902c5455c7bb4581ba805caa2fa84c46ad39`，包含冰、水暴伤修正。本轮同时核对 `team/trace.rs` 的 SHA-256 为 `95157282f9abf62ae51efc65920ab12b7ff3ac012342877e694a30ddf687b6ee`，`dsl/parser/syntax.rs` 为 `0be66e4f7a41c8061274454ca8a6f0fea0136d63f23ccc0434b29a89092478f5`。新版静态评分输入及四人轴逐段明细均包含在核对范围内。

剔除 `prepare_us`、`evaluate_us`、`return_us`、`elapsed_us` 和动态评分的 `referenceMs`、`totalMs` 后递归核对所有键、数组顺序和数值。38 项均与同一份 Windows Rust CPU 参考输出一致，未按容差合并。换装预览的三组充能依次为 100%、165%、100%，首尾明细相同。另检查了非法请求、错误设备、取消与取消后再次搜索。两端完成后的排名、轴和个人贡献都未换位。

| 请求 | Windows 毫秒 | Android 毫秒 | 发送字节 | 回复字节 |
| --- | ---: | ---: | ---: | ---: |
| panel | 3.1 | 19.4 | 348 | 962 |
| hit | 5.5 | 16.8 | 386 | 1156 |
| attributes | 1.4 | 8.7 | 353 | 433 |
| analysis | 1.2 | 5.6 | 391 | 630 |
| character_preview | 1.4 | 11.8 | 403 | 1509 |
| ascension_hp | 2.9 | 90.6 | 28 | 16884 |
| build_previews | 2 | 12.5 | 1485 | 2179 |
| support | 1.6 | 8.6 | 497 | 1611 |
| transformative | 1.4 | 3.8 | 357 | 399 |
| validate_dsl | 1.1 | 3.8 | 150 | 4 |
| dsl | 2.5 | 24 | 468 | 30 |
| score | 3.2 | 5.5 | 470 | 17 |
| gain | 2.4 | 7.7 | 515 | 250 |
| bonus_per_stat | 1.8 | 6.8 | 412 | 553 |
| curve | 2.1 | 22.2 | 513 | 2283 |
| dynamic_score | 8.3 | 36.6 | 1589 | 7135 至 7140 |
| potential | 5.2 | 67.1 | 49145 | 5893 |
| artifact_rank | 1.9 | 4.1 | 1068 | 70 |
| theoretical_set | 45.8 | 48.7 | 424 | 10278 |
| search | 1.7 | 4.1 | 1242 | 371 至 372 |
| reaction_options | 1.6 | 2.4 | 782 | 29 |
| replay | 1.6 | 2.8 | 742 | 5502 |
| score_batch | 1.6 | 3 | 1004 | 320 |
| rotation | 7.6 | 41.2 | 4733 | 165865 |
| team | 5.5 | 21.8 | 9374 | 45403 |
| team_expectation | 5.3 | 20.8 | 9386 | 45839 |
| team_result | 13.8 | 74.4 | 9381 | 216678 |
| team_preview | 4.7 | 15.8 | 9382 | 25458 |
| joint_batch | 6.3 | 14.3 | 12803 | 1139 至 1140 |
| joint | 8.9 | 13.9 | 12728 | 1949 |
| artifact_marks.build | 2.1 | 3.3 | 903 | 420 |
| artifact_marks.details | 1.2 | 2.2 | 397 | 149 |
| artifact_marks.inventory | 1.4 | 2.6 | 1709 | 188 |
| artifact_marks.ranking | 6.3 | 19.5 | 46421 | 5916 |
| roster.panel | 3.4 | 5 | 1513 | 1359 |
| roster.weapons | 1.6 | 1.8 | 166 | 116 |
| roster.compare | 2.3 | 3.8 | 1234 | 64 |
| roster.export | 1.7 | 3.5 | 1167 | 1062 |

毫秒从共享客户端调用开始至 Promise 返回，包含通道与进度。字节为 UTF-8 JSON 请求和成功回复的有效内容，未计入外层协议。搜索、批量、联合的 Windows 内核自计用时依次为 0.085、1.256、6.067 毫秒，Android 依次为 0.108、2.149、4.937 毫秒。差额含序列化、线程调度、进度及宿主处理，不能全归于数据复制。

完成首轮后，针对不同大小的输入和返回值各重复七次，使用同一份数据并逐次核对结果。下表为端到端时间，单位毫秒。批量评分内核自计用时中位数 Windows 为 1.215 毫秒，Android 为 1.128 毫秒。

| 操作 | Windows 中位数 | Windows 范围 | Android 中位数 | Android 范围 |
| --- | ---: | ---: | ---: | ---: |
| panel | 1.4 | 1.1–3 | 2.4 | 2.1–3.3 |
| potential，256 件 | 4.8 | 4–5.5 | 22.4 | 21.6–23 |
| rotation | 7.6 | 7.2–8.7 | 49.7 | 34.2–81.5 |
| joint_batch | 6.2 | 6–7.6 | 11.4 | 9.9–29.3 |

- Windows 从启动隔离宿主到页面首次查询设备为 1,329 毫秒，设备枚举 354.1 毫秒。启动至收到最终报告 2,282.59 毫秒，宿主峰值工作集 131,096,576 字节，未合计子渲染进程。另测 RTX 2070 的 `joint_batch` 14.2 毫秒、`joint` 9.8 毫秒，返回队伍和 CPU 一致。两线程 CPU 搜索在首个正进度取消，8 毫秒后收到结果，24 队已评，保留并复算 2 队。
- Android 15 API 35，x86_64 模拟器，4 KB 页面，WebView 124.0.6367.219。启动 Activity 至页面首次查询设备为 1,165 毫秒，设备查询 15 毫秒。测试内累计 2,741 毫秒，PSS 132,557 KiB，宿主峰值 RSS 321,608 KiB。两线程取消 9 毫秒，25 队已评，保留并复算 2 队。两端取消结果均标明部分结果。
- 以上是一次功能验收，设备和调度状态影响计时。arm64-v8a 只完成交叉构建和打包，两个 SO 的 LOAD 段对齐量均为 0x4000，未实测 ARM 设备或 16 KB 内存页环境。没有在 Android 上提供 GPU 后端。

## 完整站点的双端实测

完成上面的原生请求核对后，沿用同一份 Rust 快照。如果已构建相同的 WebView2 测试宿主并准备好站点，可直接运行 `node beta-tools/native-gpu/webview.mjs 0 --page`。以下命令在仓库根目录执行。

```powershell
$env:VUE_APP_KUUTAR_NATIVE = '1'
npm run build:local -- --dest .cache/test/kuutar-final/dist
& .\beta-tools\native-gpu\tauri-verify.ps1 -Adapter 0 -WebView -ReuseNativeSnapshot -PageProbe
& .\beta-tools\native-android\build.ps1 -ReuseNativeSnapshot -PageProbe
& .\beta-tools\native-android\verify.ps1 -Port 5570
```

[页面准备脚本](../../../../beta-tools/native-transport/page.mjs) 首次从上述构建目录复制站点，跳过所有 WASM 文件。后续命令沿用 `.cache/test/native-transport/source-page`，即使在此期间重编了前端也不会混入另一套页面。换用新页面时需先将测试目录中的 `source-page` 和 `site` 两份副本移出。隔离版 `site` 的 HTML 增加本地资源策略和 [合成操作脚本](../../../../beta-tools/native-transport/page-check.js)，不重写 Vue 业务逻辑。源副本、WebView2 副本与 Android 调试 APK 内的两份主脚本分别逐字节相同。请求测试 APK 与完整站点 APK 的两个 ABI 的原生库也分别逐字节相同。

| 脚本 | SHA-256 |
| --- | --- |
| `app.ba54a8a5.js` | `7de9ae8fb0e7b4d22f541835875f9e6e0bca6d6adb7236222c311501fda69832` |
| `chunk-vendors.24d03547.js` | `1718713996ee8e04ae0e9cc6bf6d8ff4bab2e5973bade9a83ab657ea49b4d95d` |
| `page-check.js` | `b8f29657cb59827dc68b15e214928bbb85a9af336fa0f69917a60597c5c19954` |

测试要求新建空白存储，关闭自动更新与内容补丁。账号、会话等服务使用合成响应。站点仍含旧入口的 JS 代码，测试禁用 WebAssembly 和 Worker，两个宿主均未请求 WASM。计算请求分别经 Tauri IPC 和 Capacitor JNI 到达 Rust。

操作从离线入口开始，桌面直接选“导入”，手机从“更多”进入。用文件控件导入 6 件合成 GOOD 圣遗物，包括攻击与生命两件沙漏。确认库存总数为 6，转入多人优化页面导入合成动作轴，再返回单人页保存合成预设 `kuutar-lab-test`。脚本监听 IndexedDB 的真实事务完成事件，待预设写入后直接将当前 URL 设为 `#/calculate?preset=kuutar-lab-test` 并重新加载文档。这一步绕过已挂载页面的路由切换，单独检查首次进入时能否读到预设。

校验预设按钮显示已保存的名称后，运行配装并查看两套搭配，打开第一套详情，选择第二套后进入“新评分”并计算。计入随后导出动作轴和计算四人配装，两端共记录到相同的 10 种原生调用，分别为 `analysis`、`artifact_marks`、`build_previews`、`character_preview`、`dynamic_score`、`roster`、`search`、`support`、`team_preview` 和 `team_result`。

| 宿主 | 窗口宽度（CSS 像素） | 第一套详情 | 评分显示 | 页面流程耗时（毫秒） |
| --- | ---: | --- | --- | ---: |
| Windows WebView2 | 1440 | 攻击力 1878.3，暴击率 57.6%，暴击伤害 112.2% | 36.1 / 350 C | 1749 |
| Android 15 模拟器 | 412 | 攻击力 1878.3，暴击率 57.6%，暴击伤害 112.2% | 36.1 / 350 C | 7251 |

耗时从页面探针执行到读取四人复算结果并完成异步检查，包括文档重新加载、界面轮询与一次 180 毫秒的等待。此次 Windows 宿主启动到收到报告为 2,769.09 毫秒，峰值工作集 138,588,160 字节。Android 测试内累计 8,233 毫秒，PSS 170,034 KiB，宿主峰值 RSS 329,252 KiB。以上仅用于复现功能验收，未据此判断搜索算法快慢。

## 新动作轴往返

在完整站点探针中增加一次文件导入。以 [兹白月结晶示例](../../../../examples/team-dps/zibai-lunar-crystallize.json) 为基础，在 `columbina-e` 的 `skill.cycle` 段显式选择 `Vaporize`。合成文件通过页面的文件控件导入，保存后随预设直链一起重载文档。随后进入“管理计算配置”并点击“导出”。桌面读取下载链接实际指向的 Blob，Android 在 `MonaLocal.saveFile` 边界读取参数，不在下载目录落盘。核对文件名、MIME 类型、完整 JSON 的所有字段及顺序，包括 28 条时间轴记录和反应选择。再点击“用于计算”和“计算当前配装”，等待逐段明细出现，按 [四人页面核对](team-page.md) 检查总伤害显示为 382,136.84。

最终生产站点在隔离 WebView2 与 Android 模拟器上均通过导入、保存、重载、导出和复算。合成文件 `synthetic.mona-axis.json` 的 SHA-256 为 `98fd2846978e325ed0998640493e338d54635b1f57bb76aa7c0a4bb6f3098440`。两端导出的 JSON 解析结果与导入对象完全相同，复算总伤害均为 382,136.84。此处没有调用系统下载器、写入外部存储或测试系统文件选择器。

## 切换与撤回

隔离测试副本未改动正式的持久化位置、主机名、端口、包名、签名或已有存档。清除本次构建环境的 `VUE_APP_KUUTAR_NATIVE` 后从原入口重新构建即可撤回选择。运行时选中的原生入口若遇错误会返回原因，未隐式切换计算实现。此处没有用测试包覆盖正式安装，也未核验已签名版本的原位升级。
