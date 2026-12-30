# Aether OS × Windows 11 IoT Enterprise LTSC 物理机定制镜像工程

本工程将 **Aether OS 极光空间 AI 桌面** 与 **Windows 11 IoT Enterprise LTSC** 深度融合，提供：
1. **低配流畅桌面壳（Rust + Tauri v2 + WebView2）**：常驻内存约 80–150MB，支持核显低配省电降级。
2. **彻底替换原生 Windows Shell**：开机直达 Aether OS 主界面，预装 **WorkBuddy**，点击任意已装软件即可自主打开操作。
3. **开放双轨 AI 大脑**：支持 **本地轻量大模型（Ollama 闲置 5 分钟自动卸载省内存）** 与 **任意第三方 OpenAI 协议 API 接口** 热切换。
4. **人机双控**：支持 AI 全局接管，物理鼠标一动或键盘一敲 **0.1 秒内立即交还控制权**。
5. **物理机 `.iso` 镜像一键封装套件**：基于微软官方 LTSC 原版镜像自动注入生成可用 Rufus / Ventoy 刷入物理机的定制 ISO。

---

## 目录结构

* `index.html` / `src/`：Aether OS 空间桌面前端（1:1 还原定稿蓝图）。
* `src-tauri/`：Rust + Tauri v2 Windows 系统深绑后端（`sysinfo` 硬件遥测、`.exe` 启动、`winget` 静默装机、双轨 AI 推理、DWM 视觉控制、50ms 物理键鼠接管守护）。
* `windows-ltsc-kit/scripts/`：
  * `Install-AetherShell.ps1`：替换 `Winlogon\Shell` 并补齐 LTSC 离线 `winget`。
  * `Restore-WindowsShell.ps1`：一键应急恢复原生 `explorer.exe`。
  * `Apply-DwmVisualSync.ps1`：三层 DWM 毛玻璃 + 高频软件暗调主题注入。
  * `Provision-WorkBuddy.ps1`：静默预装 **WorkBuddy** 与配置 Ollama 低配休眠参数。
* `windows-ltsc-kit/iso-builder/`：
  * `autounattend.xml`：低配友好无人值守应答文件（自动跳过 TPM/RAM/微软账号限制）。
  * `SetupComplete.cmd`：系统装完首次开机自动完成全套装配。
  * `Build-AetherOS-ISO.ps1`：一键打包可引导物理机 `.iso`。

---

## 三步制作并安装到物理机

### 第 1 步：编译 Windows 桌面可执行文件
在 Windows 电脑（或直接推送到 GitHub 触发 `.github/workflows/build-windows.yml` 云端自动编译）执行：
```powershell
npm install
npm run tauri build
```
编译产物位于 `src-tauri\target\release\aether-os-shell.exe`。

### 第 2 步：一键封装物理机 `.iso` 镜像
准备微软官方原版 `Win11_IoT_Enterprise_LTSC_x64.iso` 与 `WorkBuddy` 安装包，在管理员 PowerShell 中运行：
```powershell
cd windows-ltsc-kit\iso-builder
.\Build-AetherOS-ISO.ps1 `
  -SourceIso "D:\ISOs\Win11_IoT_LTSC_x64.iso" `
  -AetherExe "..\..\src-tauri\target\release\aether-os-shell.exe" `
  -WorkBuddyInstaller "D:\Setup\WorkBuddy-Setup.exe" `
  -OutputIso "D:\AetherOS-Win11-LTSC.iso"
```

### 第 3 步：写入 U 盘安装物理机
使用 **Rufus** 或 **Ventoy** 将生成的 `AetherOS-Win11-LTSC.iso` 写入 U 盘，插入目标物理机从 U 盘引导安装；安装完毕首次开机即自动完成 WorkBuddy 预装与 Shell 替换，直达 Aether OS 智能空间桌面！
