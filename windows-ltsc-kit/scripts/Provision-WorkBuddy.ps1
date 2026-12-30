<#
.SYNOPSIS
    出厂预装脚本（系统级）：静默安装 WorkBuddy + 配置低配友好的本地轻量模型运行时（Ollama 5分钟闲置自动休眠）。
    所有步骤写入 C:\AetherOS\logs\firstboot.log，不再静默吞掉错误。
#>
param(
    [string]$InstallerDir = "C:\AetherOS\preinstall"
)

$ErrorActionPreference = "Continue"
$logDir = "C:\AetherOS\logs"
New-Item -ItemType Directory -Path $logDir -Force | Out-Null
$logFile = Join-Path $logDir "firstboot.log"
function Log($msg) {
    $line = "[$(Get-Date -Format 'yyyy-MM-dd HH:mm:ss')] $msg"
    Add-Content -Path $logFile -Value $line -Encoding UTF8
    Write-Host $line -ForegroundColor Cyan
}

Log "开始执行出厂预装（WorkBuddy + 低配轻量 AI 运行时）..."

# 1. 优先从镜像离线包静默安装 WorkBuddy
$wbSetup = if (Test-Path $InstallerDir) { Get-ChildItem -Path $InstallerDir -Filter "*WorkBuddy*.exe" | Select-Object -First 1 } else { $null }
if ($wbSetup) {
    Log "正在静默预装离线 WorkBuddy ($($wbSetup.Name))..."
    $proc = Start-Process -FilePath $wbSetup.FullName -ArgumentList "/S" -Wait -PassThru
    Log "WorkBuddy 安装程序退出码: $($proc.ExitCode)"
} elseif (Get-Command winget -ErrorAction SilentlyContinue) {
    Log "未提供离线包，尝试通过 winget 搜索并安装 WorkBuddy..."
    winget install --name "WorkBuddy" --silent --accept-package-agreements --accept-source-agreements 2>&1 | Out-File -Append -FilePath $logFile
} else {
    Log "WARN: 未找到 WorkBuddy 离线安装包且无 winget 源，请在构建 ISO 时通过 -WorkBuddyInstaller 传入安装包。"
}

# 2. 配置本地模型低配节能参数：闲置 5 分钟自动卸载模型释放内存
[Environment]::SetEnvironmentVariable("OLLAMA_KEEP_ALIVE", "5m", "Machine")
[Environment]::SetEnvironmentVariable("OLLAMA_MAX_LOADED_MODELS", "1", "Machine")
Log "✓ 已写入低配节能环境变量 OLLAMA_KEEP_ALIVE=5m, OLLAMA_MAX_LOADED_MODELS=1"

$ollamaSetup = if (Test-Path $InstallerDir) { Get-ChildItem -Path $InstallerDir -Filter "*Ollama*.exe" | Select-Object -First 1 } else { $null }
if ($ollamaSetup) {
    Log "正在静默安装本地轻量模型引擎 Ollama ($($ollamaSetup.Name))..."
    $proc2 = Start-Process -FilePath $ollamaSetup.FullName -ArgumentList "/VERYSILENT /NORESTART" -Wait -PassThru
    Log "Ollama 安装程序退出码: $($proc2.ExitCode)"
} else {
    Log "INFO: 未打包离线 Ollama 安装包，用户可在联网后一键安装或直接使用第三方 API。"
}

Log "✓ 系统级出厂预装流程结束。"
