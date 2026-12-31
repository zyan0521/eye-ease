# EyeEase

纯原生 Windows 11 Fluent 2 风格护眼与健康提醒工具（C# .NET 8 WPF + WPF-UI）。

## 核心特性

- **单进程极致轻量**：无 Electron、无 WebView2 多子进程，纯原生 WPF 运行，常驻内存低、弹窗毫秒级响应。
- **纯正 Windows 11 Fluent 2 界面**：原生 Mica 云母材质、固定黄金比例窗口、顶栏一键 **亮暗切换（太阳/月亮）** + **`STOP`（一键暂停/恢复）** + **设置**。
- **双独立自定义模块（「护眼」与「休息」）**：打开开关即开始计时，点击底部 `20m / 20s` 或 `60m / 3m` 随时通过快捷预设或精确数字调整。
- **三种原生提醒窗口（仅「开始休息 / 跳过」两个选择）**：
  - **角落轻浮窗**：`WS_EX_NOACTIVATE` 不抢占打字焦点，绕开系统通知中心拦截。
  - **居中弹窗**：Win11 `ContentDialog` 风格。
  - **全屏遮罩**：柔和半透明全屏 + 缓慢呼吸进度环，随时按 `Esc` 跳过。
- **系统托盘二级菜单与智能防打扰**：托盘右键可直接切换护眼/休息提醒方式、一键 `STOP` 暂停、临时免打扰 1 小时、全屏自动暂停与离开自动重置。

## 下载与构建

推送后由 GitHub Actions 自动产出两个单文件绿色版（见 Actions Artifacts `EyeEase-Windows-x64-WPF`）：
- `EyeEase-standalone.exe`：免安装任何运行环境，双击即用。
- `EyeEase-light.exe`：极简体积（需已安装微软 `.NET 8 Desktop Runtime`）。
