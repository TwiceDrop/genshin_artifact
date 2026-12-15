# Windows 与 Android 原生传输核对

配合 [任务 10](../issues/10-native-integration.md) 和 [GPU 核对](gpu.md)。分别核对共享客户端的 38 组请求，以及编译后业务页面的导入、配装、详情和评分。两轮都使用真实原生宿主、隔离存储与合成数据。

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

本轮以 `kuutar_core`、`kuutar_gpu`、`kuutar_android` 构建。Windows 和 Android 的 38 项请求覆盖全部 32 个操作。两个宿主对请求和模式列表计算的 SHA-256 均为 `9c7cf7290e30fdd24864c01c470e85faf672687c3d00300084c5c9d405a3dfa5`。快照的 `branches/stellar.rs` 与源文件 SHA-256 均为 `e19d219f1c4d55bbe2299576d475902c5455c7bb4581ba805caa2fa84c46ad39`，包含冰、水暴伤修正。

剔除 `prepare_us`、`evaluate_us`、`return_us`、`elapsed_us` 和动态评分的 `referenceMs`、`totalMs` 后递归核对所有键、数组顺序和数值。38 项均与同一份 Windows Rust CPU 参考输出一致，未按容差合并。换装预览的三组充能依次为 100%、165%、100%，首尾明细相同。另检查了非法请求、错误设备、取消与取消后再次搜索。两端完成后的排名、轴和个人贡献都未换位。

| 请求 | Windows 毫秒 | Android 毫秒 | 发送字节 | 回复字节 |
| --- | ---: | ---: | ---: | ---: |
| panel | 4.3 | 20.1 | 348 | 962 |
| hit | 5.4 | 20.3 | 386 | 1156 |
| attributes | 1.3 | 8.6 | 353 | 433 |
| analysis | 1.2 | 3.9 | 391 | 630 |
| character_preview | 1.2 | 6.9 | 403 | 1509 |
| ascension_hp | 1.7 | 92.5 | 28 | 16884 |
| build_previews | 3.3 | 6.6 | 1485 | 2179 |
| support | 1.6 | 5.5 | 497 | 1611 |
| transformative | 1.3 | 6 | 357 | 399 |
| validate_dsl | 1.1 | 9.4 | 150 | 4 |
| dsl | 1 | 6.1 | 468 | 30 |
| score | 1.1 | 4.7 | 470 | 17 |
| gain | 1.2 | 5.4 | 515 | 250 |
| bonus_per_stat | 1.4 | 6 | 412 | 553 |
| curve | 1.2 | 15.2 | 513 | 2283 |
| dynamic_score | 6.7 | 37.3 | 1589 | 7140 至 7147 |
| potential | 4.8 | 89.7 | 49145 | 5893 |
| artifact_rank | 1.5 | 7.6 | 1068 | 70 |
| theoretical_set | 44.2 | 68.9 | 424 | 10278 |
| search | 1.4 | 4 | 1242 | 371 至 372 |
| reaction_options | 1.1 | 2 | 782 | 29 |
| replay | 1.6 | 3.8 | 742 | 5502 |
| score_batch | 1.3 | 2.5 | 1004 | 320 |
| rotation | 7.3 | 37.8 | 4733 | 165865 |
| team | 5 | 18.2 | 9374 | 45403 |
| team_expectation | 4 | 15.6 | 9386 | 45839 |
| team_result | 11.5 | 44.2 | 9381 | 164706 |
| team_preview | 4.6 | 13.1 | 9382 | 25458 |
| joint_batch | 6.2 | 10.1 | 12803 | 1139 |
| joint | 7.9 | 13.3 | 12728 | 1949 |
| artifact_marks.build | 3.2 | 2.8 | 903 | 420 |
| artifact_marks.details | 2 | 3.2 | 397 | 149 |
| artifact_marks.inventory | 1.5 | 3.8 | 1709 | 188 |
| artifact_marks.ranking | 5.5 | 16.7 | 29059 | 5916 |
| roster.panel | 3.5 | 4.2 | 1513 | 1359 |
| roster.weapons | 3.2 | 3.6 | 166 | 116 |
| roster.compare | 2.1 | 3.6 | 1234 | 64 |
| roster.export | 1.7 | 3 | 1167 | 1062 |

毫秒从共享客户端调用开始至 Promise 返回，包含通道与进度。字节为 UTF-8 JSON 请求和成功回复的有效内容，未计入外层协议。搜索、批量、联合的 Windows 内核自计用时依次为 0.078、1.264、5.018 毫秒，Android 依次为 0.085、1.051、6.205 毫秒。差额含序列化、线程调度、进度及宿主处理，不能全归于数据复制。

完成首轮后，针对不同大小的输入和返回值各重复七次，使用同一份数据并逐次核对结果。下表为端到端时间，单位毫秒。批量评分内核自计用时中位数 Windows 为 1.241 毫秒，Android 为 1.488 毫秒。

| 操作 | Windows 中位数 | Windows 范围 | Android 中位数 | Android 范围 |
| --- | ---: | ---: | ---: | ---: |
| panel | 1.4 | 1.2–3.8 | 2.3 | 2.0–2.6 |
| potential，256 件 | 4.9 | 4.1–5.8 | 17.5 | 15.5–48.1 |
| rotation | 7.1 | 6.1–7.7 | 42.1 | 38.5–95.8 |
| joint_batch | 5.6 | 5.4–7.6 | 11.2 | 9.8–16.8 |

- Windows 从启动隔离宿主到页面首次查询设备为 1,366 毫秒，设备枚举 323.7 毫秒。启动至收到最终报告 2,250.95 毫秒，宿主峰值工作集 131,342,336 字节，未合计子渲染进程。另测 RTX 2070 的 `joint_batch` 13.6 毫秒、`joint` 8.8 毫秒，返回队伍和 CPU 一致。两线程 CPU 搜索在首个正进度取消，5.5 毫秒后收到结果，21 队已评，保留并复算 2 队。
- Android 15 API 35，x86_64 模拟器，4 KB 页面，WebView 124.0.6367.219。启动 Activity 至页面首次查询设备为 1,591 毫秒，设备查询 82.5 毫秒。测试内累计 3,113 毫秒，PSS 135,051 KiB，宿主峰值 RSS 326,760 KiB。两线程取消 6.4 毫秒，32 队已评，保留并复算 2 队。两端取消结果均标明部分结果。
- 以上是一次功能验收，设备和调度状态影响计时。arm64-v8a 只完成交叉构建和打包，两个 SO 的 LOAD 段对齐量均为 0x4000，未实测 ARM 设备或 16 KB 内存页环境。没有在 Android 上提供 GPU 后端。

## 完整站点的双端实测

完成上面的原生请求核对后，沿用同一份 Rust 快照。以下命令在仓库根目录执行。

```powershell
$env:VUE_APP_KUUTAR_NATIVE = '1'
npm run build:local -- --dest .cache/test/kuutar-page/dist
& .\beta-tools\native-gpu\tauri-verify.ps1 -Adapter 0 -WebView -ReuseNativeSnapshot -PageProbe
& .\beta-tools\native-android\build.ps1 -ReuseNativeSnapshot -PageProbe
& .\beta-tools\native-android\verify.ps1 -Port 5570
```

[页面准备脚本](../../../../beta-tools/native-transport/page.mjs) 首次从上述构建目录复制站点，跳过所有 WASM 文件。后续命令沿用 `.cache/test/native-transport/source-page`，即使在此期间重编了前端也不会混入另一套页面。换用新页面时需先将测试目录中的 `source-page` 和 `site` 两份副本移出。隔离版 `site` 的 HTML 增加本地资源策略和 [合成操作脚本](../../../../beta-tools/native-transport/page-check.js)，不重写 Vue 业务逻辑。源副本、WebView2 副本与 Android 调试包资源目录中的两份主脚本分别逐字节相同。

| 脚本 | SHA-256 |
| --- | --- |
| `app.020565e6.js` | `23f6875cf1a26f168b0991746b7d6458dcb9cba7bea37a56f3a2a17af92f5d08` |
| `chunk-vendors.24d03547.js` | `1718713996ee8e04ae0e9cc6bf6d8ff4bab2e5973bade9a83ab657ea49b4d95d` |
| `page-check.js` | `cbd102c9deea30514f90393afb0a4875e773dcba9b681e0e1360b31476feb2b2` |

测试要求新建空白存储，关闭自动更新与内容补丁。账号、会话等服务使用合成响应。站点仍含旧入口的 JS 代码，测试禁用 WebAssembly 和 Worker，两个宿主均未请求 WASM。计算请求分别经 Tauri IPC 和 Capacitor JNI 到达 Rust。

操作从离线入口开始，桌面直接选“导入”，手机从“更多”进入。用文件控件导入 6 件合成 GOOD 圣遗物，包括攻击与生命两件沙漏。库存总数确认为 6，保存合成预设 `kuutar-lab-test`。脚本监听 IndexedDB 的真实事务完成事件，待预设写入后直接将当前 URL 设为 `#/calculate?preset=kuutar-lab-test` 并重新加载文档。这一步绕过已挂载页面的路由切换，单独检查首次进入时能否读到预设。

校验预设按钮显示已保存的名称后，运行配装并查看两套搭配，打开第一套详情，选择第二套后进入“新评分”并计算。两端在这一流程中记录到相同的 8 种原生调用，分别为 `analysis`、`artifact_marks`、`build_previews`、`character_preview`、`dynamic_score`、`roster`、`search` 和 `support`。

| 宿主 | 窗口宽度（CSS 像素） | 第一套详情 | 评分显示 | 页面流程耗时（毫秒） |
| --- | ---: | --- | --- | ---: |
| Windows WebView2 | 1440 | 攻击力 1878.3，暴击率 57.6%，暴击伤害 112.2% | 36.1 / 350 C | 1343 |
| Android 15 模拟器 | 412 | 攻击力 1878.3，暴击率 57.6%，暴击伤害 112.2% | 36.1 / 350 C | 6096 |

耗时从页面探针执行到读取评分并完成异步检查，包括文档重新加载、界面轮询与一次 180 毫秒的等待。此次 Windows 宿主启动到收到报告为 2123.2 毫秒，峰值工作集 88,641,536 字节。Android 测试内累计 7893 毫秒，PSS 153,744 KiB，宿主峰值 RSS 312,376 KiB。以上仅用于复现功能验收，未据此判断搜索算法快慢。

## 切换与撤回

隔离测试副本未改动正式的持久化位置、主机名、端口、包名、签名或已有存档。清除本次构建环境的 `VUE_APP_KUUTAR_NATIVE` 后从原入口重新构建即可撤回选择。运行时选中的原生入口若遇错误会返回原因，未隐式切换计算实现。此处没有用测试包覆盖正式安装，也未核验已签名版本的原位升级。
