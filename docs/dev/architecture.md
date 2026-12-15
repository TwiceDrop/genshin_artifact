# 计算架构

## 客户端

单人计算、面板和伤害配装、词条收益、评分、角色面板及四人轴通过 [src/native](../../src/native) 创建请求。[客户端](../../src/native/client.mjs)按平台选择宿主。进度、取消、结果与错误按请求编号关联。没有宿主时，计算会报告 IPC 错误。

```text
Vue 页面 → src/native → Windows Tauri IPC → kuutar_core
                     ↘ Android Capacitor → JNI → kuutar_core
```

Windows 的部分联合计算可显式选择 [kuutar_gpu](../../kuutar_gpu) 的 Direct3D 11 设备。Android 调试包内含 ARM64、x86_64 两种原生库，目前使用 CPU。普通浏览器只能用于前端调试，开发验证可注入测试桥。客户端内的 WASM 用于 OCR。

## 四人轴

[动作目录](../../beta-data/team-engine/character-packages.mjs)提供编辑器所需的角色、动作和参数。技能时长、效果、命中与得分由 Rust 求值。缺少 `selections` 的存档保留原件，另存副本后逐段补反应或选择「确认无手动反应」。[联合搜索](../../kuutar_core/src/joint/workers.rs)在发现首个可行候选时开始报告所选暴击口径的最高 DPS，搜索目标仍可选择总伤害或 DPS。

## 与旧发行版的关系

项目保留共享元数据、导入、存档、在线分享与 OCR。旧 WASM 工程、计算 Worker 和 JS 引擎的对照代码在 Git 版本 `216935f`。复现方式见[构建与测试](build-and-test.md)。旧版托盘启动器会打开外部浏览器，无法提供原生计算桥。Windows 原生客户端用 Tauri，旧浏览器存档与 WebView2 的存储差异见 [ADR 0002](../adr/0002-tauri-shell-stays-experimental.md)。本轮未迁移玩家存储，也未更改正式发布渠道。
