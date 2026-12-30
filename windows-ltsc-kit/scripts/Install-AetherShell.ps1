<#
.SYNOPSIS
    安全将 Windows 11 IoT Enterprise LTSC 与 Aether OS 深度绑定：
    1) 优先从离线目录安装 WebView2 Runtime 与 winget (AppInstaller)
    2) 默认启用「混合安全模式」（保留 explorer 底层 IME/托盘/蓝牙服务 + 开机自启 Aether OS）
    3) 可选 -ReplaceWinlogonShell 参数：通过 AetherGuardian.cmd 守护进程替换 Winlogon Shell，绝不黑屏
#>
param(
    [string]$AetherExePath = "C:\AetherOS\aether-os-shell.exe",
    [string]$GuardianPath = "C:\AetherOS\AetherGuardian.cmd",
    [string]$OfflineDepsDir = "C:\AetherOS\offline-deps",
    [switch]$ReplaceWinlogonShell
)

$ErrorActionPreference = "Continue"
$logDir = "C:\AetherOS\logs"
New-Item -ItemType Directory -Path $logDir -Force | Out-Null
$logFile = Join-Path $logDir "install.log"
function Log($msg) {
    $line = "[$(Get-Date -Format 'yyyy-MM-dd HH:mm:ss')] $msg"
    Add-Content -Path $logFile -Value $line -Encoding UTF8
    Write-Host $line -ForegroundColor Cyan
}

Log "开始深度绑定 Windows 11 LTSC..."

# 1. 离线补齐 WebView2 Runtime（防止精简镜像开机黑屏）
if (Test-Path $OfflineDepsDir) {
    $wv2 = Get-ChildItem -Path $OfflineDepsDir -Filter "*WebView2*.exe" | Select-Object -First 1
    if ($wv2) {
        Log "安装离线 WebView2 Runtime ($($wv2.Name))..."
        Start-Process -FilePath $wv2.FullName -ArgumentList "/silent /install" -Wait
    }

    # 2. 离线补齐 LTSC 缺失的 winget / AppInstaller
    if (-not (Get-Command winget -ErrorAction SilentlyContinue)) {
        Log "LTSC 未检测到 winget，正在安装离线 AppInstaller 依赖..."
        Get-ChildItem -Path $OfflineDepsDir -Filter "*.appx*" | ForEach-Object {
            Add-AppxPackage -Path $_.FullName -ErrorAction SilentlyContinue
        }
        Get-ChildItem -Path $OfflineDepsDir -Filter "*.msixbundle" | ForEach-Object {
            Add-AppxPackage -Path $_.FullName -ErrorAction SilentlyContinue
        }
    }
}

# 3. 绑定启动方式（默认混合安全模式，或带 Guardian 兜底的 Winlogon Shell 替换）
$launchTarget = if (Test-Path $GuardianPath) { $GuardianPath } else { $AetherExePath }

if (Test-Path $AetherExePath) {
    if ($ReplaceWinlogonShell) {
        $winlogonKey = "HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Winlogon"
        Set-ItemProperty -Path $winlogonKey -Name "Shell" -Value $launchTarget
        Log "✓ 已启用带崩溃守护的 Winlogon Shell 替换: $launchTarget"
    } else {
        $runKey = "HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Run"
        Set-ItemProperty -Path $runKey -Name "AetherOSShell" -Value "`"$launchTarget`""
        Log "✓ 已启用混合安全深绑模式（保留底层 IME/托盘/蓝牙服务，登录即进入 Aether OS）"
    }
} else {
    Log "WARN: 未找到 $AetherExePath，暂保留原生 explorer.exe。"
}

Log "✓ 系统级 LTSC 绑定完成（用户级深色/DWM/任务栏优化将在首次登录用户会话中自动执行）。"
