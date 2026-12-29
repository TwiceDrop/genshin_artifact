<p align="center">
  <img src="android/app/src/main/res/mipmap-xxxhdpi/ic_launcher.png" width="96" alt="Kuutar Lab moonbird icon">
</p>

<h1 align="center">Kuutar Lab · 霜月工坊</h1>

<p align="center">
  Genshin Impact artifact optimizer and damage calculator for Windows and Android<br>
  <a href="README.md"><strong>简体中文</strong></a> · <a href="#download">Download</a> · <a href="#development-and-maintenance">Development and maintenance</a> · <a href="https://github.com/TwiceDrop/genshin_artifact/issues">Report an issue</a>
</p>

Who gets your best CRIT circlet when two characters need it? Kuutar Lab searches one shared inventory for four builds and compares the damage your team deals over a full rotation. To compare just two pieces, lock the other four slots on a character and check the difference.

[TwiceDrop](https://github.com/TwiceDrop) maintains both apps and their shared [Rust engine](kuutar_core). Before the 1.3.0 release on December 29, 2026, [GitHub Releases](https://github.com/TwiceDrop/genshin_artifact/releases) recorded **10,764 downloads** of EXE, APK and ZIP files across **28 releases**, including prereleases. The total includes updates and repeat downloads and excludes the CNB mirror.

## Download

Before upgrading, export all local accounts from **设置 → 导出数据** and keep a backup. See the [backup and restore guide](docs/user-guide.md) and [1.3.0 release notes](docs/release-1.3.0-final.md) in Chinese.

| Platform | Download 1.3.0 | Installation |
| --- | --- | --- |
| Windows 10/11 (64-bit) | [Desktop EXE](https://github.com/TwiceDrop/genshin_artifact/releases/download/v8.0.2.0/genshin_artifact_V1.3.0_windows_desktop_tauri_x64.exe) | Close the previous version and run the EXE. |
| Android | [Stable APK](https://github.com/TwiceDrop/genshin_artifact/releases/download/v8.0.2.0/genshin_artifact_V1.3.0_android.apk) | Install over an existing stable build. |
| Android testing | [Test APK](https://github.com/TwiceDrop/genshin_artifact/releases/download/v8.0.2.0/genshin_artifact_V1.3.0_mobiletest_android.apk) | Runs alongside the stable app with separate accounts and saves. |

[All release files](https://github.com/TwiceDrop/genshin_artifact/releases/tag/v8.0.2.0) · [CNB mirror](https://cnb.cool/twicedrop/genshin_artifact/-/releases/tag/v8.0.2.0) · [Migrating from the older Windows web app](README.md#下载与安装)

## What’s new in 1.3.0

- **Simple mode.** Pick your character and teammates to compare average damage for a representative hit. See which pieces to swap and how much damage you could gain. Use team optimization to evaluate a full rotation.
- **Professional mode.** Take the selected build into the full calculator while keeping teammates’ artifacts reserved. Restore your previous draft when you’re done.
- **Set comparison.** Try a different set with the same main stats and substats. Pin a damage result to compare builds without changing your inventory.
- **Inventory and saves.** Filter for artifacts with both CRIT substats. This release fixes issues with GOOD imports, deleting the wrong rotation from history, and saving or restoring large Android accounts.

## Try a build

Suppose you want to replace Xiangling’s Energy Recharge sands without delaying her next Burst.

1. **Import artifacts.** Load equipped pieces from a public Enka showcase or import a GOOD file to include unequipped pieces.
2. **Set a target.** Choose Pyronado’s average damage, set the minimum Energy Recharge your rotation needs and add teammate buffs.
3. **Compare builds.** Check the damage and stat changes against your current build. To see how a swap affects everyone, arrange the four characters’ actions on the timeline and compare total damage, DPS and each character’s share.

![A four-character rotation with actions arranged on a timeline](docs/screenshots/team-timeline.png)

## Development and maintenance

Kuutar Lab builds on **wormtql**’s *Mona’s Divination Shop*, using the codebase from [1803233552/genshin_artifact](https://github.com/1803233552/genshin_artifact). The [MIT license](LICENSE) retains both wormtql’s and TwiceDrop’s copyright notices. See also the [third-party notices](THIRD_PARTY_NOTICES.md).

[TwiceDrop](https://github.com/TwiceDrop) is the primary maintainer of Kuutar Lab. They designed [Kuutar Core](kuutar_core), rewrote the calculation engine in Rust and optimized [artifact search and pruning](kuutar_core/src/search). Windows can use [GPU acceleration](kuutar_gpu) for team optimization. Android uses the CPU.

The [search tests](kuutar_core/tests/search_enumeration.rs) check, for example, that the optimizer rejects a higher-scoring original build if it fails the player’s set requirements.

### Fixes from player reports

- **Switching characters.** A player [reported having to clear five slots by hand](https://github.com/TwiceDrop/genshin_artifact/issues/5) to keep two characters from sharing artifacts. [Version 7.2.04](docs/release-7.2.04-final.md) added a single action to clear all five slots and fixed filtering by source character. [Regression tests](tests/filter-kumi-source-7204.test.mjs) check that clearing the slots preserves inventory, saved groups and settings.
- **Double-counted set bonus.** A player [showed how two uptime settings changed the same damage calculation](https://github.com/TwiceDrop/genshin_artifact/issues/8). TwiceDrop investigated and [confirmed the fix in 1.2.0](https://github.com/TwiceDrop/genshin_artifact/issues/8#issuecomment-7975610875).

## Report a problem

[Open an issue](https://github.com/TwiceDrop/genshin_artifact/issues) with the app version, platform, steps to reproduce, expected result and actual result. For calculation issues, include the skill, equipment and buffs involved. Keep account exports and debug files containing personal data out of public issues.
