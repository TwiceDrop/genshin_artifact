# 技术栈

各部分用什么技术、版本锁在哪个文件。版本以锁定文件为准，本文件只记到主版本；升级依赖时改锁定文件，主版本变化时再改这里。架构和调用关系见 `docs/dev/architecture.md`。

## 一览

| 部分 | 技术 | 版本锁定位置 |
| --- | --- | --- |
| 前端框架 | Vue 3、Vue Router 4、Pinia 2、vue-i18n 9，TypeScript 4.5 与 JS 混写 | `package.json`、`package-lock.json` |
| 前端构建 | Vue CLI 5（webpack 5）、Babel、Sass | `package.json`、`vue.config.js` |
| 界面 | shadcn-vue 风格的 `Ui*` 封装、Radix Vue、Iconify、unplugin 自动导入、ECharts 5、Monaco Editor | `package.json`、`src/components/ui/` |
| 浏览器存储 | localforage（IndexedDB）与 localStorage | `package.json` |
| 原生计算 | Rust stable，Windows 通过 Tauri IPC 调用 Kuutar Core，Android 通过 Capacitor JNI 调用 | `kuutar_core/Cargo.lock`、`kuutar_android/Cargo.lock` |
| 四人轴 | Windows 支持 CPU 与 Direct3D 11 联合搜索，Android 使用 CPU。JS 负责编辑、存档和请求适配 | `kuutar_gpu/Cargo.lock`、`src/native/` |
| 本机服务 | Node.js 20 以上，使用标准库的 `node:http` | `server/` |
| Windows 发行 | Tauri 桌面 EXE，内含本机服务与 Node 运行时 | `tauri-exe/prepare-payload.py`、`script/stage-desktop-release.ps1` |
| Windows Tauri 封装 | Tauri 2（Rust），内嵌网页产物和 Node.js | `tauri-exe/Cargo.lock` |
| Android | Capacitor 8、Gradle 8、compileSdk 36、minSdk 24 | `package.json`、`android/variables.gradle` |
| 在线账号服务 | Node.js 24、PostgreSQL 17（`pg`）、nodemailer、Docker Compose、Caddy 2 | `online-service/package-lock.json`、`online-service/compose.yaml` |
| 测试 | `node --test`；页面组件测试用 jsdom；Android 用 JUnit 仪器测试；在线服务用 PGlite | `package.json` |
| 构建脚本 | PowerShell、Node、Python 3 | `script/`、`beta-tools/` |

## 语言分布

| 语言 | 用在哪里 |
| --- | --- |
| JavaScript／TypeScript | 前端、适配层、四人轴、本机服务、在线服务、测试 |
| Rust | Kuutar Core、Windows D3D11、Tauri 封装和 Android JNI |
| C# | Windows 托盘启动器、HoYoLAB 登录窗口 |
| Java | Android 壳与原生插件 |
| Python | 打包 Tauri 载荷、打包在线服务 |
| PowerShell | Windows 与 Android 的构建和发版脚本 |

## 本机需要安装的工具

| 做什么 | 需要 |
| --- | --- |
| 前端开发、跑测试 | Node.js 20 以上、Git |
| 打 Windows 包 | MSVC、Node.js 运行时目录和许可证、WebView2 |
| 打 Android 包 | JDK 21、Android SDK 36、NDK 28.2.13676358、Rust stable 双 ABI 目标、原签名目录 |
| 构建 Tauri 封装 | Rust stable、Python 3、`tauri-exe/prepare-payload.py` |
| 跑在线服务 | Node.js 24、Docker |

具体命令见 `docs/dev/build-and-test.md`。

## 已知的版本包袱

升级前先评估影响，升级本身按规格和任务走。

- Vue CLI 5 已停止功能开发，TypeScript 4.5、ESLint 7、axios 0.21 都落后多个主版本。评估和分步方案见 `docs/specs/dependency-upgrades/spec.md`。
- `.eslintrc.js` 的 `ignorePatterns` 排除了 `src/`，`npm run lint` 实际不检查前端源码。
- 根目录服务要求 Node.js 20，在线服务要求 Node.js 24，`THIRD_PARTY_NOTICES.md` 记录的随包运行时是 Node.js 22，三处不一致。
