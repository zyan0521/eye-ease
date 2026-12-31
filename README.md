# EyeEase

轻量、克制的 Windows 11 原生 Fluent 2 风格护眼与健康提醒工具（Tauri v2 + Rust + React）。

## 核心特性

- **极致轻量（按需唤醒 WebView）**：关闭主窗口后自动销毁 WebView，后台仅保留纯 Rust 调度器与系统托盘（约 5–15 MB 内存）。
- **纯正 Windows 11 Fluent 2 设计**：调用原生 Mica / Acrylic 材质、32px 标题栏、原生 ToggleSwitch、浅色/暗色一键切换（太阳/月亮图标）。
- **双独立自定义模块（「护眼」与「休息」）**：打开开关即开始计时，关闭即停止；点击卡片底部 `20m / 20s` 即可通过快捷预设或精确数字框自由调整。
- **三种稳定提醒方式（全部自绘置顶窗口，不依赖系统通知中心）**：
  - **角落轻浮窗**：设置 `WS_EX_NOACTIVATE`，弹出不抢占打字焦点。
  - **居中弹窗**：Win11 `ContentDialog` 风格，清晰提示。
  - **全屏遮罩**：柔和亚克力全屏 + 缓慢呼吸进度环，随时按 `Esc` 跳过。
  - 所有提醒仅保留 **「开始休息」** 与 **「跳过」** 两个选择。
- **智能防打扰与托盘二级菜单**：支持全屏视频/游戏/演示自动暂停、键鼠空闲自动重置、休眠唤醒不补发积压提醒；系统托盘右键支持通过二级子菜单直接切换护眼/休息提醒方式。

## 获取 Windows 可执行文件

1. **GitHub Actions 自动构建（推荐，无需本机环境）**：将本目录推送至 GitHub 仓库后，自动触发 `.github/workflows/build-windows.yml`，在 Actions 的 Artifacts 中直接下载 `EyeEase-portable.exe`（绿色免安装）或 NSIS 安装包。
2. **Windows 本机一键构建**：在安装了 Node.js 22+ 与 Rust 的 Windows 电脑上运行：
   ```powershell
   .\scripts\build-windows.ps1
   ```
