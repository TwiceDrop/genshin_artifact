# 构建与测试

构建命令、工具依赖或测试分组变化时更新。

## 首次准备

```powershell
npm ci --legacy-peer-deps
```

- 需要 Node.js 20 或更高版本和 Git。
- 原始发布内核、浏览器入口和生成的元数据都已提交，新克隆的仓库不需要再提取。

## 原生 Rust 隔离构建

在仓库根目录用 stable 工具链运行，原扩展内核的 nightly 配置保持不变。

```powershell
$env:CARGO_TARGET_DIR = Join-Path (Get-Location) '.cache/test/native-root'
cargo +stable build --locked --manifest-path kuutar_core/Cargo.toml
cargo +stable test --locked --manifest-path kuutar_core/Cargo.toml --test potential
node beta-tools/native-potential-marks.mjs .cache/test/native-root/debug/kuutar_core.exe
```

- 独立 CLI 不需要前端。原生页面构建使用 `VUE_APP_KUUTAR_NATIVE=1`，须由支持对应命令的宿主加载。普通网页构建清除该环境变量。见[整页验证及切换](../specs/native-rust-kernel/baseline/optimization-ui.md)和[四人轴用例](../specs/native-rust-kernel/baseline/team-page.md)。
- Windows 联调使用 MSVC、WebView2 和实验性 Tauri。Android 联调使用 JBR 21、SDK 36、NDK 28.2.13676358 和 Rust 目标 `x86_64-linux-android`、`aarch64-linux-android`。隔离脚本的构建、只读模拟器及复现步骤见[双端实测](../specs/native-rust-kernel/baseline/windows.md)。

## 重新提取原始发布内核

只在需要从上游发布包恢复原始文件时运行 `npm run setup:release`。它需要 7-Zip（默认路径 `C:/Program Files/7-Zip/7z.exe`，可以用 `SEVEN_ZIP` 指定），会下载上游 v5.33.58 发布包，按 `THIRD_PARTY_NOTICES.md` 记录的 SHA-256 校验后，改写 `public/release-assets/`、`mona_wasm/pkg/`、`src/assets/_gen_*.js` 和 `src/i18n/generated/`。

其中 `mona_wasm/pkg/index.js` 会被换成上游的简化入口，丢掉本项目的适配层包装。运行后用 `git diff` 检查，除了确实要更新的文件，其余用 `git checkout -- <文件>` 还原，`index.js` 一定要还原。

## 运行与构建

| 目的 | 命令 |
| --- | --- |
| 本机服务（米游社导入、更新） | `npm run build:local` 后 `npm start`，打开首页 `http://127.0.0.1:4183/#/` |
| 前端热更新与同源本机 API 联调，见[服务与多端打包](services-and-platforms.md) | `npm run serve` |
| 桌面网页 | `npm run build:local` |
| Android | `script/build-android.ps1`，显式传 `-SigningDirectory <原签名目录>` |
| Rust 扩展内核 | `npm run build:beta-kernel`，需要先把 `compiler-source.json` 里的 MinGW 解到 `beta-tools/mingw64/`；它只编译和生成绑定，构建后的检查见下文「测试」 |
| 效果桥接内核 | `npm run build:effect-bridge`（Python） |
| 逐段 DSL 表达式内核 | `npm run build:dsl-expression`，使用与 Rust 扩展内核相同的工具链 |

签名、密码不进入源码。`npm start` 默认端口是 4183，Windows 托盘启动器（`installer/TrayLauncher.cs`，由 `script/build-tray-launcher.ps1` 编译）固定用 `MONA_PORT=4184`。改端口或在 localhost 与 127.0.0.1 之间切换，会进入另一份浏览器存储。

## 测试

- 单个文件：`node --test tests/<文件>.test.mjs`。按改动挑选，每轮不超过五项验证。
- `npm run test:local` 会跑 `tests/` 下全部 200 多个测试文件，耗时很长。全量跑过一次时，有进程长时间无输出、占用约 4 GB 内存，所以默认不跑全量。
- `tests/evidence/` 下的测试需要本机预先存在、不提交的文件，用 `npm run test:evidence` 单独跑，`test:local` 不包含它们。需要的文件有两类：
  - `.build-target/` 下的证据，由对应脚本在本机生成，例如 `beta-tools/full-audit-contracts-7201.mjs` 生成 `linkage-fix-7201` 读取的 `contracts.json`。
  - 真实账号夹具 `beta-data/skirk-fixture.json`、`beta-data/mizuki-fixture.json`，被 `.gitignore` 排除，只在持有者本机存在。
- 重新构建扩展内核后，先跑这三份确认扩展内核能加载、走公共入口能算出结果，它们不需要私有夹具：`node --test tests/release-7106.test.mjs tests/unified-kernel.test.mjs tests/stellar-swirl-multiplier-7108.test.mjs`。
- `npm run smoke:fixtures` 依次跑 `beta-tools/smoke*.mjs` 六个冒烟脚本，它们全部要读上面两份私有夹具，只能在持有夹具的机器上跑，适合发版前。结果写到 `.build-target/smoke/`。
- `tests/` 下的测试会把报告写到 `.build-target/`，目录不存在时自己创建。
- 依赖缺失（`Cannot find package`）时先确认已经执行过 `npm ci`。

## 临时文件

测试产物放在 `.cache/test/<用途>/`，每类用一个固定子目录，下次覆盖，用完删除。
