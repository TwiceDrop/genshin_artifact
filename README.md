# 莫娜占卜铺

原神圣遗物配装与伤害计算工具。最新正式版 **7.2.07**。Windows 日常使用请下载 Tauri 桌面版，Android 可选择正式版或 mobiletest。Windows 网页安装和便携包用于迁移旧存档。

## 项目特色

在莫娜原有配装与伤害计算功能的基础上，本项目重点补充：

- **动态圣遗物评分**：按当前技能或 DSL 伤害目标评价装备，查看单件替换提升、参照配装和评分依据；支持进度、取消及结果缓存，保留喵喵评分供切换。
- **装备操作与外观**：圣遗物组按来源角色过滤，可一键清空当前五件已选装备；支持浅色、深色和跟随系统外观。
- **7.2.04 修复**：处理动态评分的词条浮点精度与四舍五入问题，修复组过滤误放行装备，以及茜特菈莉二命遗漏队友 250 点元素精通的问题。
- **国服／国际服角色导入**：输入 UID 可通过 Enka 导入公开展柜中的角色、武器和已穿戴圣遗物。米游社扫码登录暂时关闭，仍可使用 HoYoLAB 官方网页登录。支持多账号、UID 数据管理、荧的七元素身份及重复导入去重。支持 GOOD v3 导入。圣遗物仓库也支持 GOOD v1 和原 Mona 格式。
- **更直观的配装对比**：查看更换圣遗物前后的面板与伤害，结合动态伤害评分、角色喵喵评分、词条得分明细和 0～20 条最优词条收益曲线，判断提升方向。配装结果支持查看全部保留搭配、按期望／暴击／非暴击排序及点击换装。
- **组合目标与计算控制**：DSL 生成器可按技能、附魔、参数及次数／权重构建单人配装目标，并保存为预设；配装显示实时进度和阶段耗时，支持主动取消，不再设置 600 秒自动终止。沃雅妮莎新增最大生命值目标，直伤星扩散／星超导支持可编辑伤害明细。
- **四人固定轴DPS与联合配装**：导入四位角色的技能顺序，由内置角色规则派生命中、召唤物、天赋、命座和增益；支持CPU／GPU联合搜索、自动轴长、角色汇总与逐段倍率预览。当前动作轴支持丝柯克、芙宁娜、爱可菲、沃雅妮莎、莫娜、桑多涅、奥黛塔、阿罗夏、七七、八重神子、米提亚、瓦列里、砂糖、薇斯纳、珐露珊、兹白、哥伦比娅、莉奈娅和叶洛亚，共 19 人。
- **面板配装与计算历史**：支持七类面板属性目标及上下限约束；单人和多人计算可进入后台，按账号保存历史，支持筛选、查看装备和恢复配置。
- **计算页面与结果改版**：两列布局配合实时面板，目标函数在顶部展开；BUFF 分类管理，候选装备差异、DSL 组合与单段收益分别显示。曲线缓存刷新保留，程序重启或库存变化后失效。
- **星／月反应基础区自定义**：支持星超导、星扩散、月感电、月结晶和月绽放的基础提升百分比，沿用叠加、停用及预设流程。
- **米提亚／瓦列里修正**：米提亚默认目标适配三种炉心模式；核对正式服数据，修复附着与资源时序，并按实机计帧更新特殊重击首星段、长按 E 和 Q 的命中时间。
- **7.2.02 修复**：奥黛塔祝礼星超导基础加成按 14% 上限计算；米提亚 BUFF 分项，沃雅妮莎移除无效参数，闲云 A4／卡齐娜 C4 应用比例生效，修复手机套装图片尺寸。
- **7.2 新角色适配**：米提亚、瓦列里及秘星典谕接入单次伤害、单人配装、DSL和队友BUFF。
- **7.1 角色与直伤适配**：接入沃雅妮莎、薇斯纳、银釭及相关队友 BUFF，保留角色技能、天赋和命座自身造成的星／月直伤，支持单次伤害和单人配装优化；旅行者按男女实际重击倍率计算。
- **软件内更新与筛选**：优先通过 CNB 检查和下载更新，CNB 无更新或查询失败后检查 GitHub；绿色推荐按钮直接下载，点击灰色其他源按钮后才展开并测速。预设支持元素筛选、最近更新／元素排序，圣遗物组支持名称搜索、中文拼音排序与完整配装角色头像。五类 BUFF 可连续添加。
- **多端本地使用**：Windows 与 Android 均可使用，支持文件导出与互传；保留 Debug 开关和本地调试包导出，方便排查计算问题。

## 安装说明

在 [CNB 7.2.07 下载页（推荐）](https://cnb.cool/twicedrop/genshin_artifact/-/releases/tag/v7.2.07) 或 [GitHub 7.2.07 下载页](https://github.com/TwiceDrop/genshin_artifact/releases/tag/v7.2.07) 选择对应版本：

| 平台 | 下载与使用 |
| --- | --- |
| Windows 10/11 · Tauri 桌面版（推荐） | 下载 [CNB Tauri EXE](https://cnb.cool/twicedrop/genshin_artifact/-/releases/download/v7.2.07/genshin_artifact_V7.2.07_windows_desktop_tauri_x64.exe)（[GitHub](https://github.com/TwiceDrop/genshin_artifact/releases/download/v7.2.07/genshin_artifact_V7.2.07_windows_desktop_tauri_x64.exe)），退出旧版后打开下载的 EXE。7.2.05EA 用户需手动替换一次；从 7.2.06 起可在程序内更新。 |
| Windows · 网页安装迁移包（64 位） | 下载 [CNB 安装器](https://cnb.cool/twicedrop/genshin_artifact/-/releases/download/v7.2.07/genshin_artifact_V7.2.07_windows_x64_setup.exe)（[GitHub](https://github.com/TwiceDrop/genshin_artifact/releases/download/v7.2.07/genshin_artifact_V7.2.07_windows_x64_setup.exe)），运行后按提示安装，在原浏览器中导出旧存档。 |
| Android · 正式版 | 下载 [CNB APK 安装包](https://cnb.cool/twicedrop/genshin_artifact/-/releases/download/v7.2.07/genshin_artifact_V7.2.07_android.apk)（[GitHub](https://github.com/TwiceDrop/genshin_artifact/releases/download/v7.2.07/genshin_artifact_V7.2.07_android.apk)），在系统提示时允许安装。沿用本项目旧版包名和签名，可覆盖安装。 |
| Android · mobiletest | 下载 [CNB mobiletest APK](https://cnb.cool/twicedrop/genshin_artifact/-/releases/download/v7.2.07/genshin_artifact_V7.2.07_mobiletest_android.apk)（[GitHub](https://github.com/TwiceDrop/genshin_artifact/releases/download/v7.2.07/genshin_artifact_V7.2.07_mobiletest_android.apk)）。使用独立包名 `com.mona.artifact.local.mobiletest`，可与正式版并存。两版功能相同，数据各自保存，可在设置页导出或导入。 |
| Windows · 网页便携迁移包 | 下载 [CNB ZIP 便携包](https://cnb.cool/twicedrop/genshin_artifact/-/releases/download/v7.2.07/genshin_artifact_V7.2.07_web.zip)（[GitHub](https://github.com/TwiceDrop/genshin_artifact/releases/download/v7.2.07/genshin_artifact_V7.2.07_web.zip)），解压后运行 `启动7.2.07.exe`。在原浏览器中导出旧存档。ZIP 已附带 Node.js，可从托盘菜单退出。 |

新版网页包的「计算器」和「多人优化」会显示迁移通知。点通知里的「导出数据」备份全部本地账号，再把备份导入 Windows Tauri 桌面版。

## 其他

- **问题反馈**：请在 [Issues](https://github.com/TwiceDrop/genshin_artifact/issues) 提交，附上软件版本、操作步骤和错误截图。
- **BUG 反馈QQ群**：1087955401。
- **Debug 使用**：遇到计算报错时，开启“开始计算”下方的 Debug，复现后导出调试包。调试包包含当前角色、装备和计算配置，按需提供；刷新前先导出。
- **使用统计**：匿名统计功能和角色的使用情况，不包含 UID、圣遗物或计算配置；首次启动时告知，可随时在设置中关闭。
- **数据保存**：在「设置 → 导出数据」可备份全部本地账号，导入后各自保存为新账号。浏览器数据按访问地址分别保存，切换端口或浏览器不会自动共享。
- **HoYoLAB 登录**：当前为官方网页登录，Windows 已完成用户真实登录／同步验证；Android 已完成合成 WebView 测试，真实账号登录待实机验证。Windows 登录窗口需要 Microsoft Edge WebView2 Runtime。
- **更新说明**：完整改动见 [7.2.07 更新日志](docs/release-7.2.07-final.md)。
- **开源许可**：许可证见 [LICENSE](LICENSE)，第三方模块说明见 [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)。
