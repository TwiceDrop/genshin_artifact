# 四人联合搜索 GPU 核对

配套 [CPU 联合规则和独立枚举](joint.md) 与 [任务 09](../issues/09-team-search.md)。以下是 Windows 隔离试验，未切换正式计算入口。

## 执行范围

- [原生内核的数值输入](../../../../kuutar_core/src/numeric.rs) 启用 `numeric` 特性时导出。CPU 逐候选装配、重算反应时序、资源和随机决策，保留命中前面板及路径权重。默认 CPU 构建无需 D3D 或图形驱动。
- [独立 Windows 库](../../../../kuutar_gpu/src/lib.rs) 需要硬件 D3D11，要求支持 double 与 [ExtendedDoubles](https://learn.microsoft.com/en-us/windows/win32/api/d3d11/ns-d3d11-d3d11_feature_data_d3d11_options)。设备由调用方明确选择。设备不可用、缺少着色器能力或驱动出错时保留错误，不转用软件渲染。Android 只接原生 CPU。
- [命中计算](../../../../kuutar_gpu/shaders/contact.hlsl) 按每个目标分别计算普通乘区、星月直伤、多人反应。保留各个图鉴相关分支，枚举参与者暴击组合，再按该组合的实际大小和稳定角色顺序分配 60%、30%、5%、5%。[路径加权](../../../../kuutar_gpu/shaders/path.hlsl) 按命中顺序累加个人三值，写回乘过路径概率的小计。[候选汇总](../../../../kuutar_gpu/shaders/summary.hlsl) 在双精度下按路径顺序累加，最后用期望总伤除以期望轴长。将加权和下一次加法分开后，早期实现中约 `4.03e-16` 的相对差异在本次硬件样例中消失。
- [联合调度](../../../../kuutar_core/src/joint/workers.rs) 沿用 CPU 候选空间、过滤、套装剪枝、角色限制、次数和时间预算。GPU 使用一个调度器，每批最多 128 队。已完成路径的队伍在取消时仍完成本批，正在展开但未算完所有路径的候选整套丢弃。进度中可见实际完成量，部分结果不标全局最优。所有保留队伍在 CPU 上重新绑定并核对明细。

## 运行方式

在仓库根目录用 PowerShell。先枚举设备，再传入本机可用的硬件编号。示例中的 0 仅指本次核对机器。

```powershell
$env:CARGO_TARGET_DIR = Join-Path (Get-Location) '.cache/test/native-gpu'
$env:CARGO_INCREMENTAL = '0'
cargo +stable build --release --offline --locked --manifest-path kuutar_gpu/Cargo.toml
cargo +stable build --release --offline --locked --manifest-path kuutar_core/Cargo.toml --features numeric
$cpu = Join-Path $env:CARGO_TARGET_DIR 'release/kuutar_core.exe'
$gpu = Join-Path $env:CARGO_TARGET_DIR 'release/kuutar_gpu.exe'
& $gpu devices
$env:KUUTAR_GPU_ADAPTER = '0'
cargo +stable test --release --offline --locked --manifest-path kuutar_gpu/Cargo.toml -- --include-ignored
$env:KUUTAR_GPU_ROWS = '128'
node beta-tools/native-gpu/compare.mjs $cpu $gpu 0 --native-only lunar advance freeze-song freeze-omen stellar-beacon stellar-hunter stellar-sakura stellar-cryo stellar-swirl stellar-vortex healing refund near cap
node beta-tools/native-gpu/equipment.mjs $cpu $gpu 0
node beta-tools/native-gpu/joint.mjs $cpu $gpu 0
$env:KUUTAR_GPU_ROWS = '4'
node beta-tools/native-gpu/compare.mjs $cpu $gpu 0 cap lunar advance freeze-song freeze-omen stellar-beacon stellar-hunter stellar-sakura
node beta-tools/native-gpu/legacy.mjs $gpu 0 'C:\Program Files\Google\Chrome\Application\chrome.exe' lunar advance freeze-song freeze-omen stellar-beacon stellar-hunter stellar-sakura healing refund near cap
```

`execute <编号>` 接收原生 `joint` 或 `joint_batch` 请求。批量入口可选 `detail` 和 `verify`。请求明细时逐路径逐命中核对，回复带 `backend=rust_cpu_events_d3d11_f64` 和实际 `adapter`。`score <编号> [--detail]` 只接收 `team`、`inventory`、`candidates`，用于隔离测量。未启用 `--native-only` 的 [compare.mjs](../../../../beta-tools/native-gpu/compare.mjs) 另核对首套确定轴的旧逐事件记录。达妮卡守势、瓦列里暴击增益、普通水扩散等已有规则差异的轴，旧值变化由 [星烁队用例](../../../../kuutar_core/tests/team_stellar.rs) 独立定位，未冒充完全相同。

## 设备和结果

Windows x64，Rust stable 1.97.1，MSVC release，NVIDIA GeForce RTX 2070 8 GiB，驱动 560.94，实测编号 0。DXGI 的 2 也列出 RTX 2070，未当作第二张实测显卡。编号 1 的 Intel Graphics 缺少双精度支持，编号 3 是软件设备，均未用于算分。旧浏览器报告 NVIDIA Turing。

[独立硬件预期](../../../../kuutar_gpu/src/batch.rs) 用 65 套相同输入跨过 64 路线程组边界。普通命中无暴击按 `(100×1.25+5)×1.4×1.5×0.5×0.9×1.1`。两人反应的四种暴击组合概率为 0.375、0.125、0.375、0.125，只有第三种让排名互换，分别得到 `63.75×1.33` 和 `54×1.33`。两条路径按 0.25、0.75 加权，期望轴长 17.5 秒。另用 129 队验证首批后停止和再次执行。

下表含 12 组各 128 套、8 套临界样例和 4 套满暴边界样例，合计 1,548 套合成候选、10,394 条概率路径。逐队核对编号、路径数、概率总和、个人三值、总伤、轴长与 DPS，每组另取前四队的全部路径，共 15,184 条命中，核对事件位置、角色、目标和伤害三值。原生 CPU 与混合路径的最大绝对和相对差异均为 0，按同一输入序号稳定排序，换位 0。七条确定轴的首套另核对旧逐事件参考 672 条命中，最大相对差 5.82 × 10⁻¹⁶ 以内。

| 样例 | CPU 队/秒 | 混合队/秒 | GPU 计算与传输队/秒 | 逐个核对命中数 | 缓冲字节 | 进程峰值工作集字节 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| lunar | 6510 | 3816 | 10496 | 408 | 2097152 | 56975360 |
| advance | 6144 | 2385 | 4387 | 444 | 2269184 | 58675200 |
| freeze-song | 5133 | 3161 | 12697 | 328 | 1730560 | 55635968 |
| freeze-omen | 5930 | 3879 | 13358 | 312 | 1648640 | 56852480 |
| stellar-beacon | 9676 | 4645 | 10321 | 300 | 1587200 | 53325824 |
| stellar-hunter | 4560 | 2951 | 10235 | 428 | 2242560 | 53018624 |
| stellar-sakura | 5057 | 3299 | 11817 | 468 | 2447360 | 53223424 |
| stellar-cryo | 8063 | 4595 | 12080 | 248 | 1320960 | 56909824 |
| stellar-swirl | 5235 | 3300 | 10351 | 396 | 2054144 | 56754176 |
| stellar-vortex | 5213 | 3178 | 9718 | 420 | 2168832 | 57081856 |
| healing | 2854 | 2138 | 11101 | 768 | 4105216 | 58646528 |
| refund | 62 | 59 | 3844 | 9824 | 51429376 | 107634688 |
| near | 1423 | 332 | 437 | 408 | 131072 | 56328192 |
| cap | 826 | 184 | 246 | 432 | 72624 | 56520704 |

CPU 用准备与计分之和。混合路径含 CPU 重算、乘区打包、上传、执行和回读。两列均不含进程启动、JSON 传输和返回明细。GPU 设备及着色器首次打开另用 179.015 至 239.387 毫秒。缓冲字节来自本批输入、输出和读回缓冲的布局估算，不能代替显存仪表。进程峰值工作集是操作系统在取样时给出的进程累计值。healing 含 1,024 条有效路径，refund 含 8,064 条。此轮混合全程速度均低于同批 CPU，继续保留 CPU 作为默认入口。

[实际联合搜索](../../../../beta-tools/native-gpu/joint.mjs) 使用同样的 Rust CPU 和 GPU 请求。月结晶穷尽 30 套、3 套非暴击 DPS 上限、0 毫秒预算、带排除的 257 套跨批次、治疗暴击目标 30 套、退款 DPS 两套、星涡 132 套。七组的现有装备基线、保留结果、停止原因、完整性和复算数量均一致。Tauri 模拟 IPC 在首个正进度回调取消，GPU 完整保留第一批 128 套，前两名和 CPU 正好评估 128 套的全量明细相同。

## 装备换装、追加命中与满暴

[装备对照](../../../../beta-tools/native-gpu/equipment.mjs)复用 [CPU 专项样例](equipment-axis.md) 中的套装候选和旧组合内核。月结晶 23 行、冻结 41 行、星涡 6 行、信标 10 行，包含全部 65 套及换回原装备的对照。另测磐岩结绿、黑剑、宗室猎枪、流浪乐章、试作古华和信使。共 86 行、90 条概率路径，逐条核对 7,959 条命中的事件位置、角色、目标和三种伤害。CPU 与 GPU 数值差异和换位均为 0，与旧组合内核各角色贡献的最大绝对差为 `1.1641532182693481e-10`。

- 修复前，爱可菲的海染砗磲首个泡沫在 8.5 秒触发。CPU 显示下标 23，GPU 显示下标 82，总伤相同。两个后端都按角色命中、装备追加的顺序累加，CPU 另按事件位置排列明细。修复后 GPU 只在读回明细时按时间、根动作、顺序、子步骤稳定排序。同一位置多人的原顺序保留。针对该样例单独运行 `joint_batch` 的 `detail`、`verify`，下标同为 23，命中字段及整行一致。
- 爱可菲四命的三次持续治疗，初始暴击率 24.2%，花、羽、沙和冠增加 8.2%、10.9%、12.8%、31.1%。杯分别提供 12.4%、12.8%、13.2%，得到 99.6%、100%、100.4%。第一次有 8 条路径，中间两次各 1 条，伤害一致。换回首件后恢复 8 条路径，与第一组逐值相同。四组共 432 条命中，另与旧数值程序的 4 个概率分段复核。

## 旧数值程序

[回放脚本](../../../../beta-tools/native-gpu/legacy.mjs) 用隔离的 Chrome 临时目录和回环临时端口，运行原公开组合、旧 CPU 数值程序、旧 WebGPU 程序和原有概率分段执行器。提交给下一段之前逐输出比较。七个确定轴各取四套，每组 348 个数值输出。治疗 4 段分别 8、152、400、16 项，退款 7 段分别 8、192、512、744、1488、2080、288 项，临界 8 套 696 项，满暴 4 套分 4 段，分别为 8、114、250、12 项。所有段的 CPU 对 WebGPU 最大差异为 0。组间读回和计算 8.4 至 28.1 毫秒，缓冲估算 26,916 至 220,848 字节。该组规模与上表不同，不能据此推算旧版加速比。

同一批 48 套对照新路径，`abs(新−旧)/max(1,abs(旧))` 的最大值为 `1.5114332333090615e-15`。除临界组外无换位。临界组把首人的花额外防御变化压到双精度末位。旧 CPU、旧 WebGPU 顺序均为 `2 3 4 5 0 1 6 7`。旧版 0、1、6、7 四套同为 467560.46777315927，新版 0、1、7 为 467560.46777315903，6 为 467560.4677731591。一个可表示的双精度步长 `5.820766091346741e-11` 使 6 前移两位，三个位置变化。新 CPU 和新 GPU 顺序均为 `2 3 4 5 6 0 1 7`。该试验保留真实浮点顺序，未以容差合并候选。
