# Valkyrie Dual Studio

面向 Windows x64 的双屏控制台，用 Rust 编写。可以在同一个窗口里为 VK03 机箱触控屏和 B360 水冷屏搭配画面，分别调整布局、亮度、方向和帧率。未连接设备时也能预览。

**[下载 Windows 版 v4.4.0](https://github.com/Carrylin104/valkyrie-studio-rs/releases/download/v4.4.0/ValkyrieStudio-4.4.0-win64.zip)** · [发布说明与校验文件](https://github.com/Carrylin104/valkyrie-studio-rs/releases/tag/v4.4.0) · [可导入的主题示例](examples)

| VK03 机箱触控屏 · 960 × 360 | B360 水冷屏 · 320 × 240 |
| --- | --- |
| ![雨夜自习室的专注计时](docs/preview/rain_study-vk03.jpg) | ![雨夜自习室的时钟](docs/preview/rain_study-b360.jpg) |
| ![青山月历的日期与时钟](docs/preview/jade_peaks-vk03.jpg) | ![青山月历的本月日历](docs/preview/jade_peaks-b360.jpg) |
| ![快捷计时的预设和控制](docs/preview/paper_timer-vk03.jpg) | ![快捷计时的剩余时间](docs/preview/paper_timer-b360.jpg) |
| ![喝水打卡与撤销](docs/preview/paper_water-vk03.jpg) | ![今日饮水进度](docs/preview/paper_water-b360.jpg) |

以上为程序渲染的双屏样例。版本已通过软件测试，尚未完成实物双屏验收。

## 第一次运行

1. 下载并完整解压运行包。请将 `WebView2Loader.dll` 保留在 `ValkyrieDualStudio.exe` 旁。系统需要 Microsoft Edge WebView2 Runtime。
2. 双击 `独立预览.cmd`，在「主题中心」点击封面预览。独立预览使用单独的配置，不连接 USB 设备。
3. 正式使用时先从托盘退出旧版 Studio。确认其他程序已释放设备后，启动 `ValkyrieDualStudio.exe`，在「设备与校准」核对两块屏幕。
4. 关闭窗口会收起到托盘。要完全退出，请在托盘菜单选择「退出程序并释放双屏」。

完整图文手册在解压目录里的 `使用说明.html`，支持离线查看。程序未做数字签名。可用 PowerShell 的 `Get-FileHash` 计算下载包的 SHA-256，与发布页上的校验文件核对。

## 功能

- **主题中心**提供 25 套可编辑双屏主题、23 张内置壁纸和 6 套控制台配色。可以搜索、收藏、分别应用到单屏或双屏。
- **实用壁纸**包括喝水打卡、快捷计时、三件事、重要日、下班时刻和年度进度。支持跨午夜班次。快捷计时和番茄钟独立运行。
- **布局与场景**支持调整文字、时钟、图表、图片和触控按钮的位置，按时间、温度、前台应用或媒体状态自动切换。
- **媒体与监控**支持本地媒体、音乐频谱、歌词、硬件数据与网络速率。视频播放需要另行安装 FFmpeg，元数据读取使用 ffprobe。
- **显卡选择**在受支持的电脑上为控制台指定核显，找不到受支持的核显时请求软件渲染。用 `显卡自检.cmd` 可查看 WebView2 渲染器。Windows 桌面合成仍可能使用独显。

## 数据与升级

默认数据目录为 `%LOCALAPPDATA%\ValkyrieDualStudio`。首次运行可读取 4.3、4.2、4.1、4.0 或更早的设置。4.4 使用 `config/studio_v44.json` 和 `config/scenes_v44.json` 保存新配置。升级前建议备份数据目录。

待办和日期保存在 `config/desk.json`，饮水与计时记录保存在 `config/paper_tools.json`。它们不会随场景导出。导出场景中的自定义文字、图片和图片元数据可能包含个人信息，分享前请检查。

## 源码构建

在 Windows x64 安装 Rust、MinGW-w64 和 PowerShell，确保 `windres` 在 PATH 中。本版本使用 `x86_64-pc-windows-gnu` 工具链构建。前端使用原生 HTML、CSS 和 JavaScript，编译时一并嵌入程序。

```powershell
git clone https://github.com/Carrylin104/valkyrie-studio-rs.git
Set-Location valkyrie-studio-rs
.\build.ps1
```

输出位于 `dist-v44`。依赖已缓存时可以加 `-Offline`。测试需要 Python 3.10 或更高版本以及 requests、Pillow、psutil。

```powershell
python -m pip install requests Pillow psutil
.\build.ps1 -RunTests
python -X utf8 -B tests/desktop_check.py dist-v44/ValkyrieDualStudio.exe
```

`-RunTests` 运行 Rust 单元测试和独立预览回归测试。桌面自检需要可用的 WebView2 环境。实物触控、USB 拔插重连和真实媒体会话仍需在对应硬件上验证。

## 项目结构

| 目录 | 内容 |
| --- | --- |
| [src](src) | 桌面窗口、托盘、本机接口、场景管理、屏幕通信和渲染 |
| [assets](assets) | 控制台、主题定义、图标和 Windows 资源 |
| [wallpapers](wallpapers) | 内置壁纸及素材说明 |
| [tests](tests) | 独立预览、主题兼容性与原生窗口自检 |
| [release-files](release-files) | 离线手册和启动脚本 |

本项目面向现有设备和驱动，不负责安装 USB 驱动。随附的 DLL、媒体、图像和第三方依赖沿用各自的授权条件。本仓库未指定开源许可证。
