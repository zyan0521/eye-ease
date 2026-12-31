# EyeEase (Rust Native — `rust-native` Branch)

超轻量级 Windows 11 原生护眼与久坐健康提醒工具。  
基于 **纯 Rust + Win32 + Direct2D / DirectWrite** 构建，零 Electron、零 WebView2、零 .NET 运行时。

## 核心特性

- **极致轻量**：单文件 `.exe` 仅约 1–2 MB，后台托盘驻留内存约 2–5 MB，打开主界面约 8–18 MB。
- **严格独立双轨计时**：`护眼`（默认 `20m / 20s`）与 `休息`（默认 `60m / 3m`）完全独立维护，跳过或完成任一轨道绝不干扰另一轨道。
- **Windows 11 原生质感**：支持 Win11 Mica 云母背景、系统主题强调色、浅色/深色一键切换、`STOP` 一键暂停、最小化与关闭（固定紧凑尺寸）。
- **三种原生提醒方式**（仅保留「开始休息」与「跳过」）：
  - **角落轻浮窗**：不抢焦点，无操作 15 秒自动收起。
  - **居中弹窗**：Win11 Mica 弹窗，支持 `Esc` 快速跳过。
  - **全屏遮罩**：原生 DWM GPU Acrylic 模糊毛玻璃 + 径向磨砂渐变 + 柔和呼吸进度环。
- **智能防打扰与系统托盘**：全屏/勿扰自动暂停、离开电脑自动重置、开机自启，以及完整托盘右键二级菜单。

## 本地编译（Windows）

```powershell
.\scripts\build-windows.ps1
```

产物位于 `dist-release/EyeEase.exe`。

> 注：原有的 C# WPF v0.3.0 版本完整保留在 `main` 分支。
