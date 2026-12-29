# 构建与测试

构建命令、工具依赖或测试分组变化时更新。

## 首次准备

```powershell
npm ci --legacy-peer-deps
```

- 需要 Node.js 20 或更高版本和 Git。
- 生成的前端元数据和 OCR 资源已提交。

## 原生 Rust 构建

在仓库根目录使用 stable 工具链运行。

```powershell
$env:CARGO_TARGET_DIR = Join-Path (Get-Location) '.cache/test/native-root'
cargo +stable build --locked --manifest-path kuutar_core/Cargo.toml
cargo +stable test --locked --manifest-path kuutar_core/Cargo.toml --test potential
$env:KUUTAR_NATIVE_BIN = Join-Path $env:CARGO_TARGET_DIR "debug/kuutar_core.exe"
```

- 独立 CLI 不需要前端。
- Windows 联调使用 MSVC、WebView2 和实验性 Tauri。Android 联调使用 JBR 21、SDK 36、NDK 28.2.13676358 和 Rust 目标 `x86_64-linux-android`、`aarch64-linux-android`。隔离脚本的构建、只读模拟器及复现步骤见[双端实测](../specs/native-rust-kernel/baseline/windows.md)。

## 编译和联调

`package.json` 中的 `streamerEditionVersion` 与 `updateVersion` 相同时，默认构建主播特供版。此版保留静态图片加载、本地账号、文件导入导出和单人计算，移除登录、在线业务、软件更新、内容补丁与多人优化。桌面服务根据构建页面中的 `mona-streamer-edition` 标记选择可用接口。版本号变更后自动恢复主线。

同版本需要构建主线时，运行 `npx cross-env MONA_EDITION=mainline npm run build:local`。两个版本沿用相同的应用标识和存储位置，默认构建目录都是 `dist`。并行保留两份页面时可通过 `-- --dest <目录>` 指定不同输出位置。

`npm run build:local` 生成供原生宿主加载的页面。运行 `node beta-tools/check-native-assets.mjs dist` 核对计算用 WASM 已移除及 OCR 保留。前端热更新用 `npm run serve`，普通浏览器没有计算宿主。`npm start` 提供本机服务。

Windows 计算入口为 `tauri-exe`。旧版默认浏览器托盘包不适用于 V3。Android 的 `android/app/native.gradle` 自动为两种 ABI 编译 JNI 库，调试构建使用 `npx cap sync android` 和 `android/gradlew.bat -p android :app:assembleDebug`。签名、账号、端口和正式发版流程不在本轮调整范围内。

## 测试

- `npm run test:current` 运行当前工作区的常规测试。设置 `KUUTAR_NATIVE_BIN` 指向编译好的 CLI，才能执行含实际原生进程的用例。
- `npm run test:reference` 取本地 Git 的 `216935f` 快照，在隔离目录运行依赖旧引擎的历史测试。可追加单个路径，例如 `npm run test:reference -- tests/kernel-entry-composition.test.mjs`。旧横评脚本和私有夹具测试同样需要原版本环境，真实玩家数据不进入仓库。
- `npm run test:local` 依次运行以上两组。历史结果只说明旧版行为。分组见 [reference-tests.json](../../tests/reference-tests.json)。`npm run test:evidence` 指向原版证据测试。
- 手机布局回归使用 `node beta-tools/native-transport/phone-layout.mjs dist`，需要 Chrome 和可解析的 Playwright。该用例打开独立配置，导入合成示例，在三种屏宽下验证时间轴菜单与横向滚动。

## 临时文件

测试产物放在 `.cache/test/<用途>/`，每类用一个固定子目录，下次覆盖，用完删除。
