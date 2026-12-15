# Windows 与 Android 原生传输核对

配合 [任务 10](../issues/10-native-integration.md) 和 [GPU 核对](gpu.md)。本页测的是共享客户端、真实原生宿主和隔离的合成页面。正式业务页、导入导出和安装升级另行验收。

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

## 首轮实测

测试开始时的单人和四人输入共 17 项。剔除 `prepare_us`、`evaluate_us`、`return_us`、`elapsed_us` 后递归核对所有键、数组顺序和数值，不按容差合并。17 项均与同一份 Windows Rust CPU 参考输出一致。随后检查非法请求、错误设备、取消及取消后再次搜索。两端完成后的排名、轴和个人贡献都未换位。

| 请求 | Windows 毫秒 | Android 毫秒 | 发送字节 | 回复字节 |
| --- | ---: | ---: | ---: | ---: |
| panel | 4.4 | 12.6 | 348 | 962 |
| hit | 5.3 | 15.1 | 386 | 1156 |
| transformative | 1.5 | 9.5 | 357 | 399 |
| dsl | 1.3 | 18.8 | 468 | 30 |
| score | 1.1 | 4.8 | 470 | 17 |
| gain | 1.1 | 8.5 | 515 | 250 |
| search | 1.4 | 8.8 | 1242 | 372 至 374 |
| reaction_options | 2.9 | 39.3 | 782 | 29 |
| replay | 1.6 | 14.2 | 742 | 5502 |
| score_batch | 1.3 | 15.6 | 1004 | 320 |
| rotation | 6.7 | 306.4 | 4733 | 165865 |
| team | 5.2 | 90.6 | 9374 | 45403 |
| team_expectation | 3.8 | 69.3 | 9386 | 45839 |
| team_result | 10.0 | 53.9 | 9381 | 156358 |
| team_preview | 4.6 | 13.2 | 9382 | 25458 |
| joint_batch | 6.0 | 12.1 | 12803 | 1139 |
| joint | 6.5 | 11.9 | 12728 | 1949 |

毫秒从共享客户端调用开始至 Promise 返回，包含通道与进度。字节为 UTF-8 JSON 请求和成功回复的有效内容，未计入外层协议。搜索、批量、联合的 Windows 内核自计用时依次为 0.144、1.219、4.350 毫秒，Android 依次为 0.262、1.227、5.779 毫秒。差额含序列化、线程调度、进度及宿主处理，不能全归于数据复制。

- Windows 首次枚举设备用时 332.9 毫秒。启动测试进程至收到最终报告 1,979.43 毫秒，宿主峰值工作集 131,444,736 字节，未合计子渲染进程。另测真实 RTX 2070 上的 `joint_batch` 13.5 毫秒、`joint` 12.0 毫秒，返回队伍和 CPU 一致。两线程 CPU 搜索在首个正进度取消，5.8 毫秒后收到结果，25 队已评，保留并复算 2 队。
- Android 15 API 35，x86_64 模拟器，4 KB 页面，WebView 124.0.6367.219。首次设备查询 17.2 毫秒，启动 Activity 865 毫秒，测试内累计 1,711 毫秒，PSS 140,288 KiB，宿主峰值 RSS 288,336 KiB。两线程取消 6.8 毫秒，19 队已评，保留并复算 2 队。两端均为部分结果，不显示全局最优。
- 以上是一次功能验收，设备和调度状态影响计时。arm64-v8a 只完成交叉构建和打包，两个 SO 的 LOAD 段对齐量均为 0x4000，未实测 ARM 设备或 16 KB 内存页环境。没有在 Android 上提供 GPU 后端。

## 切换与撤回

隔离测试副本未改动正式的持久化位置、主机名、端口、包名、签名或已有存档。清除本次构建环境的 `VUE_APP_KUUTAR_NATIVE` 后从原入口重新构建即可撤回选择。运行时选中的原生入口若遇错误会返回原因，未隐式切换计算实现。此处没有用测试包覆盖正式安装，也未核验已签名版本的原位升级。
