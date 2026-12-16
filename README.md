# Valkyrie Dual Studio

面向 Windows x64 的双屏控制台，用 Rust 编写。可以在同一个窗口里为 VK03 机箱触控屏和 B360 水冷屏搭配画面，分别调整布局、亮度、方向和帧率。未连接设备时也能预览。

**[下载 Windows x64 v4.4.3](https://github.com/Carrylin104/valkyrie-studio-rs/releases/download/v4.4.3/ValkyrieStudio-4.4.3-win64.zip)** · [发布说明与校验文件](https://github.com/Carrylin104/valkyrie-studio-rs/releases/tag/v4.4.3) · [可导入的主题示例](examples)

### 4.4.3 · 双屏工作台

- 首页按两块屏的实际比例显示当前画面。点 VK03 进入布局设计，点 B360 打开水冷屏专区。
- B360 有 8 款实时表盘、4 张风景版画和 9 张插画。点画面切换水冷屏，点心形收藏。点「恢复上一款」可恢复上一次切换前的画面、动效和角标设置。
- 版画默认静态显示并关闭角标。插画沿用 B360 当前的动效与角标，可在「双屏壁纸」中调整。
- 表盘每秒采样。「双环总览」显示 CPU 和内存占用、核显温度、CPU 频率。「流量波形」显示上传与下载速率以及下载历史。缺失读数显示为 --。

### 4.4.1 本地优化版

- 静态壁纸关闭监控叠层后，画面没有变化时可复用上一帧和编码结果。实用壁纸、监控读数和校准画面仍会刷新。在「设备与校准」查看静态复用计数。
- 展开预览和更改设置时主动唤醒对应渲染线程。VK03 默认方向的画面在转换颜色时直接旋转，省去一张中间图。
- 单屏掉线时更新连接状态，清除该屏旧帧率和序列号，优先重查缺失设备。正式使用前请验证实物重连。
- 沿用 4.4 配置路径。可用 [4.4.0 运行包](https://github.com/Carrylin104/valkyrie-studio-rs/releases/tag/v4.4.0) 回退。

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

- **主题中心**提供 25 套可编辑双屏主题、23 张通用内置壁纸和 6 套控制台配色。可以搜索、收藏、分别应用到单屏或双屏。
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
# 在本版本源码根目录执行
.\build.ps1
```

输出位于 `dist-v443`。依赖已缓存时可以加 `-Offline`。测试需要 Python 3.10 或更高版本以及 requests、Pillow、psutil。

```powershell
python -m pip install requests Pillow psutil
.\build.ps1 -RunTests
python -X utf8 -B tests/desktop_check.py dist-v443/ValkyrieDualStudio.exe
# 可选：需已安装 Playwright 和 Chromium，检查 B360 专区交互
python -X utf8 -B tests/b360.py dist-v443/ValkyrieDualStudio.exe --ui
```

`-RunTests` 运行 Rust 单元测试、独立预览、主题兼容和双屏性能回归测试。桌面自检需要可用的 WebView2 环境。实物触控、USB 拔插重连和真实媒体会话仍需在对应硬件上验证。

## 项目结构

| 目录 | 内容 |
| --- | --- |
| [src](src) | 桌面窗口、托盘、本机接口、场景管理、屏幕通信和渲染 |
| [assets](assets) | 控制台、主题定义、图标和 Windows 资源 |
| [wallpapers](wallpapers) | 内置壁纸及素材说明 |
| [tests](tests) | 独立预览、主题兼容性与原生窗口自检 |
| [release-files](release-files) | 离线手册和启动脚本 |

本项目面向现有设备和驱动，不负责安装 USB 驱动。随附的 DLL、媒体、图像和第三方依赖沿用各自的授权条件。本仓库未指定开源许可证。
