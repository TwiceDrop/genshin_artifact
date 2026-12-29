<p align="center">
  <img src="android/app/src/main/res/mipmap-xxxhdpi/ic_launcher.png" width="96" alt="霜月工坊月鸟图标">
</p>

<h1 align="center">霜月工坊 · KUUTAR LAB</h1>

<p align="center">
  《原神》圣遗物自动配装、伤害计算与四人队伍优化工具 · Windows / Android<br>
  <a href="README_en.md"><strong>English</strong></a> · <a href="#下载与安装">下载与安装</a> · <a href="#开源与维护">开源与维护</a> · <a href="https://github.com/TwiceDrop/genshin_artifact/issues">反馈问题</a>
</p>

两名队员都需要同一顶暴击头，给谁更划算？霜月工坊（原「莫娜占卜铺」）可以从同一份库存里为四名队员分配圣遗物，比较不同搭配下的全队伤害。只想换一件装备时，也可以固定其余四件，单独看这次替换的收益。

[TwiceDrop](https://github.com/TwiceDrop) 维护 Windows 和 Android 两个版本及其共用的 [Rust 计算内核](kuutar_core)。截至 2026 年 12 月 29 日 1.3.0 发布前，[GitHub Releases](https://github.com/TwiceDrop/genshin_artifact/releases) 共发布 **28 个版本**（含预发布），EXE、APK 和 ZIP 累计下载 **10,764 次**，含更新和重复下载，不含 CNB 镜像。

## 下载与安装

准备升级的玩家可先阅读 [1.3.0 更新说明](docs/release-1.3.0-final.md) 和 [存档备份与恢复指南](docs/user-guide.md)。升级前请导出所有本地账号并保留备份文件。

| 平台 | 下载 1.3.0 | 安装说明 |
| --- | --- | --- |
| Windows 10/11 64 位 | [CNB Tauri EXE](https://cnb.cool/twicedrop/genshin_artifact/-/releases/download/v8.0.2.0/genshin_artifact_V1.3.0_windows_desktop_tauri_x64.exe) · [GitHub](https://github.com/TwiceDrop/genshin_artifact/releases/download/v8.0.2.0/genshin_artifact_V1.3.0_windows_desktop_tauri_x64.exe) | 推荐 Tauri 桌面版。退出旧版后，直接运行下载的 EXE。 |
| Android | [CNB APK 安装包](https://cnb.cool/twicedrop/genshin_artifact/-/releases/download/v8.0.2.0/genshin_artifact_V1.3.0_android.apk) · [GitHub](https://github.com/TwiceDrop/genshin_artifact/releases/download/v8.0.2.0/genshin_artifact_V1.3.0_android.apk) | 日常使用选正式版，可覆盖安装旧正式版。 |
| Android 试用渠道 | [CNB mobiletest APK](https://cnb.cool/twicedrop/genshin_artifact/-/releases/download/v8.0.2.0/genshin_artifact_V1.3.0_mobiletest_android.apk) · [GitHub](https://github.com/TwiceDrop/genshin_artifact/releases/download/v8.0.2.0/genshin_artifact_V1.3.0_mobiletest_android.apk) | 可与正式版并存。两版的本地账号和存档相互独立。 |

完整附件见 [CNB 发布页](https://cnb.cool/twicedrop/genshin_artifact/-/releases/tag/v8.0.2.0) 或 [GitHub Releases](https://github.com/TwiceDrop/genshin_artifact/releases/tag/v8.0.2.0)。Windows 7.2.05EA 用户需手动替换一次桌面版，从 7.2.06 起可在软件内更新。

<details>
<summary>还在用 Windows 网页版？展开查看旧存档迁移步骤和下载链接</summary>

1. 用原来的浏览器和访问地址打开旧版。若旧版无法启动，可按原安装方式选择下方迁移包。
2. 在「设置 → 导出数据」备份全部本地账号。也可以从「计算器」或「多人优化」的迁移通知中直接导出。
3. 打开 Tauri 桌面版，在设置中导入备份。核对账号、圣遗物和预设后，再处理旧安装。

| 原安装方式 | 迁移包 | 使用方法 |
| --- | --- | --- |
| 网页安装版 | [CNB 安装器](https://cnb.cool/twicedrop/genshin_artifact/-/releases/download/v7.2.07/genshin_artifact_V7.2.07_windows_x64_setup.exe) · [GitHub](https://github.com/TwiceDrop/genshin_artifact/releases/download/v7.2.07/genshin_artifact_V7.2.07_windows_x64_setup.exe) | 运行安装器，按提示安装。 |
| 网页便携版 | [CNB ZIP 便携包](https://cnb.cool/twicedrop/genshin_artifact/-/releases/download/v7.2.07/genshin_artifact_V7.2.07_web.zip) · [GitHub](https://github.com/TwiceDrop/genshin_artifact/releases/download/v7.2.07/genshin_artifact_V7.2.07_web.zip) | 解压后运行 `启动7.2.07.exe`，用完可从托盘菜单退出。 |

</details>

## 霜月工坊界面

![霜月工坊首页，含计算器、多人优化和仓库入口](docs/screenshots/home.png)

## 用自己的圣遗物算一套配装

假设你想给香菱换一只沙漏，又担心换掉充能沙后跟不上队伍循环。可以这样比较两套装备。

1. **导入装备。** 用 UID 从 Enka 导入公开展柜中角色已穿戴的装备，或用「识图导入」读取米游社、HoYoLAB 战绩分享图。要让仓库里的闲置圣遗物也参与搜索，可导入包含库存的 GOOD 文件。
2. **设定目标。** 在计算器中选择香菱，以旋火轮的期望伤害为目标，填入队伍需要的最低元素充能效率，并设置队友提供的增益。
3. **比较结果。** 查看候选搭配与当前装备的面板和伤害差异。想单独比较两只沙漏，可以固定其余四件，查看替换后的收益。

## 1.3.0 更新亮点

- **简化计算模式。** 选好目标角色和队友，就能比较当前穿戴与仓库最优配装的期望伤害，看到提升比例和需要更换的部位。简化模式按代表技能的一次命中计算，完整循环请用「多人优化」。
- **带入专业模式。** 选中候选方案后继续微调，队友占用的圣遗物会保留。还可以恢复之前的专业模式草稿。
- **同词条换套。** 保留主副词条，模拟整套或逐件换套，固定伤害结果后比较收益。设置中可以切换游戏内面板和最终面板。
- **仓库和存档。** 新增双暴副词条筛选，改进 GOOD 锁定与穿戴信息保留，修复多人历史误删配置和 Android 大存档保存、导出及恢复时的闪退。
- **计算修正。** 调整部分角色、武器和圣遗物套装的增益判定，改进多名角色同时有充能要求时的四人联合搜索。[查看完整更新说明](docs/release-1.3.0-final.md)

## 主要功能

### 单人配装与评分

- **自动配装**可按技能伤害或面板属性搜索，支持设置属性上下限。查看结果时可按期望、暴击或非暴击伤害排序。
- **动态伤害评分**按所选技能或手法估算单件圣遗物的提升空间。可以固定主词条和套装，也可以放开这两项限制。想按角色词条权重看单件质量时，可切换到喵喵评分。
- **自定义手法**可用 `kuutar_dsl` 把多个技能、命中次数和各段状态组合成一个配装目标，适合比较一轮输出的总伤害。

### 四人轴与联合配装

按顺序安排四名角色的动作，查看一轮总伤害、每秒伤害（DPS）和各角色的伤害占比。联合配装会在同一份库存里为四名角色寻找搭配，方便比较一件装备分给谁时全队收益更高。

![丝柯克、芙宁娜、爱可菲和沃雅妮莎的动作时间轴](docs/screenshots/team-timeline.png)

Windows 和 Android 共用 Rust 原生计算内核 **Kuutar Core**，单人配装自动调度计算线程。四人联合配装在 Windows 上可选 [GPU 加速](kuutar_gpu)，Android 当前使用 CPU。

## 从莫娜占卜铺升级

1.3.0 沿用 7.2.07 的应用标识和存储位置。升级前建议先在「设置 → 导出数据」备份全部账号。原有手法文件仍可使用。

**旧四人轴需要重新计算。** 打开旧轴，点击「另存为新轴」，在新轴的时间轴中指定普通反应。如果这套手法无需手动指定反应，点击「确认无手动反应」后再计算。原轴会保留。

## 开源与维护

霜月工坊源自 **wormtql** 开发的「莫娜占卜铺」，基于 [1803233552/genshin_artifact](https://github.com/1803233552/genshin_artifact) 继续开发。项目按 [MIT 许可证](LICENSE) 发布，保留 wormtql 和 TwiceDrop 的版权声明。

主要维护者 **[TwiceDrop](https://github.com/TwiceDrop)** 负责处理玩家反馈和发布版本，设计了 [Kuutar Core](kuutar_core) 的架构，用 Rust 重写了计算内核，并优化了[配装搜索与剪枝算法](kuutar_core/src/search)。

[搜索测试](kuutar_core/tests/search_enumeration.rs)会检查原装备是否符合指定的套装要求，即使它伤害更高，也不能例外。

### 玩家反馈与修复

- **切换角色后，怎样避免两人抢同一件圣遗物？** [#5](https://github.com/TwiceDrop/genshin_artifact/issues/5) 中的玩家每次都要手动卸下五件装备。[7.2.04](docs/release-7.2.04-final.md) 增加了「清空已选」，并按来源角色过滤装备。[回归测试](tests/filter-kumi-source-7204.test.mjs)检查清空操作是否保留库存、保存组和设置。
- **炉火套增益重复生效。** 玩家在 [#8](https://github.com/TwiceDrop/genshin_artifact/issues/8) 反馈，调整两处覆盖率都会改变最终伤害。TwiceDrop 定位了问题，并在 [1.2.0 发布后确认修复](https://github.com/TwiceDrop/genshin_artifact/issues/8#issuecomment-7975610875)。

## 反馈与数据

- **问题反馈**可用软件内的「附加功能 → 反馈」、[GitHub Issues](https://github.com/TwiceDrop/genshin_artifact/issues) 或 QQ 群 `1087955401`。请附上版本号、平台、复现步骤和错误提示。
- **单次配装反馈**可在计算结束弹窗或配装结果栏点击「导出 Debug」。计算出错时，点击「导出错误报告」。包内含角色、装备和计算配置，请勿在公开 Issue 中上传含个人数据的文件。
- **存档与统计**可在设置中管理。统计内容包括功能和角色的使用情况，不含 UID、圣遗物或计算配置。

[1.3.0 更新说明](docs/release-1.3.0-final.md) · [1.2.0 更新说明](docs/release-1.2.0-final.md) · [1.1.4 更新说明](docs/release-1.1.4-final.md) · [1.1.3 更新说明](docs/release-1.1.3-final.md) · [1.1.2 更新说明](docs/release-1.1.2-final.md) · [1.1.1 更新说明](docs/release-1.1.1-final.md) · [1.1.0 更新说明](docs/release-1.1.0-final.md) · [7.2.07 更新日志](docs/release-7.2.07-final.md) · [开源许可](LICENSE) · [第三方模块说明](THIRD_PARTY_NOTICES.md)
