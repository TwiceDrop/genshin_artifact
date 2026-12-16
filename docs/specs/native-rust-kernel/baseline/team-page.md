# 四人页面的离线浏览器验收

[页面脚本](../../../../beta-tools/native-team-baseline/page.mjs) · [四人队伍计分](team-score.md) · [动作展开](rotation.md) · [Windows 与 Android 宿主](windows.md)

## 环境与隔离

在 Windows x64 用 Node.js 24、Playwright 和本机 Chrome 的无头模式打开生产构建。每项使用独立临时浏览器上下文，禁用服务工作线程、自动更新及外部网络。脚本从本地构建目录响应页面请求，拦截在线头像等站外资源。登录和计算会话接口使用合成响应。没有启动本地网站服务器或连接已有浏览器。

桌面 IPC 由测试脚本接收，计算请求原样交给本地 `kuutar_core --json-lines`。设备列表为空，走 CPU。模拟 IPC 没有复现真实宿主的进度、取消与 GPU 调度。窄屏检查使用 Chrome 的 390 × 844 视口和移动端用户代理，仍由同一个本地 CLI 计算。设备实测另见宿主记录。

`native`、`events` 和 `table` 禁用页面的 `WebAssembly`，拦截所有 WASM 文件。回放旧轴的场景允许读取构建目录中的原内核。各桌面场景通过库存导入界面读入现生成的 20 件 GOOD 圣遗物。数据仅存在临时上下文中。窄屏新建场景不导入库存。

## 复跑

在仓库根目录执行。已有对应产物时可以直接运行最后一行。环境需能通过 Node 的 `createRequire` 读取 Playwright，并已安装 Chrome。在本机运行时通过 `NODE_PATH` 指向带有 Playwright 的环境依赖目录。

```powershell
$env:VUE_APP_KUUTAR_NATIVE = '1'
npm run build:local -- --dest .cache/test/kuutar-final/dist
$env:CARGO_TARGET_DIR = Join-Path (Get-Location) '.cache/test/native-root'
cargo +stable build --locked --manifest-path kuutar_core/Cargo.toml --bin kuutar_core
node beta-tools/native-team-baseline/page.mjs .cache/test/kuutar-final/dist .cache/test/native-root/debug/kuutar_core.exe
```

## 五条已通过的操作

最后一行命令不加其他参数时运行全部五项，也可以追加下表里的一项或多项。两份旧格式示例分别取自[兹白月结晶轴](../../../../examples/team-dps/zibai-lunar-crystallize.json)和[丝柯克旧事件轴](../../../../examples/team-dps/skirk-vodyanitsa-20_5.mona-axis.json)。

| 参数 | 页面操作 | 实际核对结果 |
| --- | --- | --- |
| `native` | 导入带空选择的新轴，给哥伦比娅第一段选蒸发，查看四人倍率和逐段构成，计算空槽配装，再用即时强度联合优化 | 空槽总伤 382136.83912578813，首段期望显示 4851.46，增幅 2.1743。第一套使用 20 件互斥装备，两套结果逐一打开复算，均与搜索返回值相同。恢复原装备后重新计算，整页刷新后原结果仍在。全程没有 Worker 或 WASM 请求 |
| `actions` | 旧 `mona-action-axis` 走原版 CPU 搜索和倍率预览，另存为新轴，手选首段蒸发，再切回旧轴并刷新 | 旧轴及副本各保留一项。旧轴通过 Worker 和 WASM 计算，切回与刷新后仍有原分数。副本重新选中后保留蒸发和空槽分数。旧轴阶段没有原生四人计分请求 |
| `events` | 导入完整 `mona-team-axis`，不启动旧搜索，直接另存并在新入口计算，最后切回原条目 | 56 行旧事件转换成 34 个动作，手动反应初始为空。副本总伤 547546.3711697048。重新打开旧条目，时间轴与原文件逐行相同 |
| `events-short` | 从同一旧事件轴保留所有切人、施放和一次荒性泡沫命中，用原版 CPU 搜索，再另存并计算 | 11 行转换成 10 个动作，原条目不变。旧轴只含一次显式命中，新轴按动作重新产生召唤物等派生事件。两次输入装备也不同，不比较两侧总伤 |
| `table` | 窄屏新建四人轴，添加哥伦比娅战技，设为 1.5 秒并选择蒸发。复制后把副本改成 2.1 秒，删除原动作并计算 | 计算请求中只剩 `action-2`，时刻 2100 毫秒，唯一反应为该动作的蒸发。页面显示总伤 259.60，没有 Worker 或 WASM 请求 |

另用[预览会话测试](../../../../tests/team-preview-session.test.mjs)核对旧轴预览在途时切至新轴再切回，旧回调失效，新请求仍能发出。[逐段测试](../../../../tests/native-axis.test.mjs)将六命芙宁娜的战技移到两个普攻之后，两段失去水附魔。可以逐一撤销失效的蒸发，仍有无效选择时整轴计分继续报错，全部撤销后可以计算。

搜索使用界面上的 5 秒预算。实际评估数量和候选总伤随机器负载变化，核对以本次返回与重算一致为准。

## 完整旧事件轴搜索的未通过项

以下复现与上述五项分开。使用同一份 56 行旧事件轴，直接在原入口以 CPU 即时强度搜索一套配装，随后打开管理页。该场景在两种构建中都出现过页面无响应。用开启原生模式的构建运行 `events-full` 时，等待“恢复原装备”超过 90 秒。关闭原生模式的对照构建运行 `events-control` 时，相同操作等待超过 30 秒。也观察到过已显示结果，点击管理页后无响应。

```powershell
node beta-tools/native-team-baseline/page.mjs .cache/test/kuutar-final/dist .cache/test/native-root/debug/kuutar_core.exe events-full
$env:VUE_APP_KUUTAR_NATIVE = '0'
npm run build:local -- --dest .cache/test/legacy-page/dist
node beta-tools/native-team-baseline/page.mjs .cache/test/legacy-page/dist .cache/test/native-root/debug/kuutar_core.exe events-control
```

两次均加载了相同的旧 Worker 和 WASM。开启原生模式时只有角色列表请求 `roster`，关闭时没有原生调用。另一次临时观测中旧 Worker 返回一套、207 条事件，浏览器完成了首批本地写入，之后仍可出现超时。上述证据排除了此次搜索由原生 Rust 执行的可能。另从 `089749f` 独立导出 7.3.00 的源代码，沿用本机前端依赖构建，在同一离线脚本下执行 `events-control`。该构建也在等待“恢复原装备”时超过 30 秒，接着读取页面正文也超过 2 秒。记录到 0 次原生调用、旧 Worker 及同一对 WASM 资源。故 7.3.00 源码已能复现该现象。未定位该旧入口卡住的具体原因，也未测试原安装包。
