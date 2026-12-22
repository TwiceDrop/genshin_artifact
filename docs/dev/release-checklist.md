# 发版核对

版本字段、发布产物或发版步骤变化时更新。

正式发布、推送标签、创建 GitHub Release 都要当前开发者在对话里明确授权，一次授权只覆盖这一次。未公开的游戏版本内容，要等官方授权创作体验服视频正式解禁并公开后才能发布，也不能夹带其他未解禁内容。

从 7.2.06.04 之后的下一次发布起，公开附件使用 Windows 桌面版 EXE 和 Android APK。Windows 网页安装包和网页便携 ZIP 停止发布。

7.2.07 按本次发版要求保留两个 Windows 网页迁移包，方便旧用户导出存档。README 与发布说明将 Windows Tauri 版列为日常使用入口。

## 1. 同步版本号

界面和成品文件名使用 `package.json` 的 `displayVersion`。客户端检查更新、内容补丁适用范围和发布标签使用 `updateVersion`。仓库改名前的过渡版两项均为 `7.2.07`，GitHub 与 CNB 标签用 `v7.2.07`。仓库切换后计划从显示版本 `1.0.0`、更新版本 `8.0.0.0` 起算。此后每次发版都递增四段式 `updateVersion`，例如 `8.0.0.1`、`8.0.1.0`。

- [ ] `package.json` 核对 `displayVersion` 和 `updateVersion`，后者须大于上一个公开版本的更新号。`7.2.07` 的 Windows 文件版本写作 `7.2.7.0`。npm 包的 `version` 按内部构建需要更新。
- [ ] `android/app/build.gradle` 的 `versionName` 与 `displayVersion` 对齐，`versionCode` 大于上次发布值。`7.2.07` 使用 `70211`，上一版为 `70210`。
- [ ] `tauri-exe/Cargo.toml` 与 `tauri-exe/Cargo.lock` 里本包的 `version`（应用标识、包名和端口固定不变，见 ADR 0002）
- [ ] `online-service/compose.yaml` 镜像标签、`online-service/scripts/pack.py` 的 `root_name`
- [ ] TeamDPS 规则版本有变化时：`beta-data/team-engine/rules-version.mjs` 的 `TEAM_ACTION_RULES_VERSION`，以及引用它的示例和测试

这些会自动跟随 `package.json`，不用手改，但要核对产物：

- Windows 桌面版发布文件名由 [stage-desktop-release.ps1](../../script/stage-desktop-release.ps1) 读取 `displayVersion` 生成。

## 2. 更新文档

- [ ] `Update.Log` 顶部加本版条目。
- [ ] `docs/release-<displayVersion>-final.md` 写发布说明，便携包构建脚本会按此文件名打包。
- [ ] `docs/dev/current-state.md` 更新版本和本版变化。
- [ ] 玩家可见功能或入口变化时，同步更新 `docs/user-guide.md`。
- [ ] 新增或归档文档时，同步更新[文档导航](../README.md)。
- [ ] README 只在开发者要求时改；改的话，README、发布说明、启动器和成品的版本保持一致。

## 3. 构建与核对成品

- Windows 桌面版的默认在线服务地址取自构建机的 `server/desktop-cloud-url.local.json`，文件内容为一个 JSON 字符串，仅填写服务根地址。Git 忽略该文件，Tauri 载荷和托盘安装包会随包携带它。已保存的服务地址优先，其次为运行环境的 `VUE_APP_MONA_CLOUD_URL`。

- [ ] 新成品输出到新目录或带修订后缀，保留已验证的旧版成品，不覆盖。
- [ ] 运行 `script/stage-desktop-release.ps1`，用 `-BuildDirectory` 指定含有 `mona-tauri.exe` 的构建目录，用 `-OutputDirectory` 指定发版目录。核对 `genshin_artifact_V<版本>_windows_desktop_tauri_x64.exe` 的实际内容、版本和升级识别。
- [ ] `7.2.07` 继续提供以 `_tauri_x64.exe` 结尾的桌面包，便于尚未安装过渡版的客户端更新。过渡版同时能识别 `_windows_x64.exe`。
- [ ] Android APK 核对实际内容、版本和渠道。7.2.07 发布附件另含网页安装迁移包和网页便携迁移包。
- [ ] 用当前网页入口检查更新，CNB 和 GitHub 的下载按钮都指向 Windows 桌面版 EXE。桌面客户端和 Android 分别确认能够下载本平台的包。
- [ ] Android 用原签名目录构建，应用 ID、端口、主机名保持不变，保证能覆盖升级、保留用户存档。
- [ ] 发布包里没有账号、UID、库存、预设、Debug 导出、浏览器存储、密钥或签名资料。
- [ ] 使用统计：`.env.development.yaml` 的 `MONA_USAGE_STATS_URL` 为空时成品不上报。要启用时，按 `docs/dev/usage-stats-rollout.md` 的顺序：先部署并验证在线服务，再填上在线服务地址（只写 https 根地址）。
- [ ] 内容补丁：`.env.development.yaml` 的 `MONA_PATCH_BASE_URL` 或 `MONA_PATCH_PUBLIC_KEY` 任一为空时成品不检查补丁。要启用时先用 `node beta-tools/patch-tool.mjs keygen` 生成密钥对，私钥只留在本机，把打印出的公钥和补丁所在目录的 https 地址填进去。清单里的 `baseVersion.min` / `baseVersion.max` 按适用客户端的 `updateVersion` 填写。规格和任务见 `docs/specs/content-patch/`。
- [ ] 在持有私有夹具和证据文件的机器上跑一次 `npm run test:evidence` 和 `npm run smoke:fixtures`，失败项逐个核对是否与本版改动有关。

### 旧版覆盖升级验收

每种形态使用实际旧版和本次成品各验收一次。先用隔离环境和合成存档准备旧版，升级后确认应用能启动、原存档可读、界面显示 `displayVersion`，对同一发布标签再次检查时不会提示更新。启动器的「启动」前缀、安装器 AppId、Tauri identifier、Android 应用 ID 和签名沿用原值。

- [ ] 便携版在原目录用 `_web.zip` 测试包覆盖，核对旧更新器能按更新标签找到并重启 `启动<updateVersion>.exe`。
- [ ] 手动运行 `_windows_x64_setup.exe` 测试包覆盖安装版，核对安装路径沿用、快捷方式可用。过渡版的网页更新入口仅提供桌面版 EXE。
- [ ] 桌面版通过程序内更新替换原 `_windows_desktop_tauri_x64.exe`，核对重启后能读取原存档。
- [ ] Android 用原签名的 `_android.apk` 覆盖安装，核对系统保留应用数据与 `versionName`。

## 4. 发布源码

- [ ] 提供在线手法功能前，先部署兼容的在线服务，验证在线更新和从分享链接导入手法。旧服务对公开手法请求返回 401 时，客户端应保留登录会话和 Cookie 解密密钥，并显示请求错误。个人资料接口确认会话失效时仍需清理（审查 S7）。
- [ ] 发布源码接续已清理的公开历史，不导入本地工作目录或调试资料（如 `.build-target/`、`.cache/`）。
- [ ] GitHub 与 CNB 的发布标签均与 `updateVersion` 一致。公开附件沿用第 3 节的发布清单，旧版便携和安装器测试包留作升级验收。
- [ ] 改名前继续从 `genshin_artifact` 发布。客户端已预留同一所有者下的 `KuutarLab`、`kuutar-lab`、`kuutar_lab`。定名后核对新仓库的 GitHub / CNB Release 和旧地址的跳转。
- [ ] 推送和创建 Release 前，再向开发者确认一次具体要推的分支、标签和产物。
