<#
.SYNOPSIS
    一键封装 Aether OS × Windows 11 IoT Enterprise LTSC 物理机可安装 ISO 镜像。
.EXAMPLE
    .\Build-AetherOS-ISO.ps1 -SourceIso "D:\ISOs\Win11_24H2_IoT_LTSC_x64.iso" -AetherExe "..\..\src-tauri\target\release\aether-os-shell.exe" -OfflineDepsDir "D:\Deps" -WorkBuddyInstaller "D:\Setup\WorkBuddy-Setup.exe" -OutputIso "D:\AetherOS-Win11-LTSC.iso"
#>
param(
    [Parameter(Mandatory=$true)][string]$SourceIso,
    [Parameter(Mandatory=$true)][string]$AetherExe,
    [string]$OfflineDepsDir = "",
    [string]$WorkBuddyInstaller = "",
    [string]$OllamaInstaller = "",
    [string]$OutputIso = ".\AetherOS-Win11-LTSC.iso"
)

$ErrorActionPreference = "Stop"
$workDir = Join-Path $env:TEMP "AetherOS_ISO_Work"
if (Test-Path $workDir) { Remove-Item $workDir -Recurse -Force }
New-Item -ItemType Directory -Path $workDir | Out-Null

Write-Host "[1/5] 挂载并解包原版 Windows 11 LTSC ISO..." -ForegroundColor Cyan
$mount = Mount-DiskImage -ImagePath (Resolve-Path $SourceIso) -PassThru
$drive = ($mount | Get-Volume).DriveLetter + ":\"
try {
    robocopy $drive $workDir /E /NFL /NDL /NJH /NJS | Out-Null
    if ($LASTEXITCODE -ge 8) {
        throw "robocopy 解包 ISO 失败，退出码: $LASTEXITCODE"
    }
} finally {
    Dismount-DiskImage -ImagePath (Resolve-Path $SourceIso) | Out-Null
}

Write-Host "[2/5] 注入 autounattend.xml 无人值守低配友好应答文件..." -ForegroundColor Cyan
Copy-Item -Path "$PSScriptRoot\autounattend.xml" -Destination "$workDir\autounattend.xml" -Force

Write-Host "[3/5] 构建 `$OEM$` 目录并注入 Aether OS + Guardian + 离线依赖 + 预装包..." -ForegroundColor Cyan
$oemRoot    = "$workDir\sources\`$OEM`$"
$aetherDir  = "$oemRoot\`$1\AetherOS"
$scriptsDir = "$aetherDir\scripts"
$preDir     = "$aetherDir\preinstall"
$depsDir    = "$aetherDir\offline-deps"
$setupDir   = "$oemRoot\`$`$\Setup\Scripts"

New-Item -ItemType Directory -Path $scriptsDir, $preDir, $depsDir, $setupDir -Force | Out-Null

Copy-Item -Path (Resolve-Path $AetherExe) -Destination "$aetherDir\aether-os-shell.exe" -Force
Copy-Item -Path "$PSScriptRoot\..\scripts\AetherGuardian.cmd" -Destination "$aetherDir\AetherGuardian.cmd" -Force
Copy-Item -Path "$PSScriptRoot\..\scripts\*.ps1" -Destination $scriptsDir -Force
Copy-Item -Path "$PSScriptRoot\SetupComplete.cmd" -Destination "$setupDir\SetupComplete.cmd" -Force

if ($OfflineDepsDir -and (Test-Path $OfflineDepsDir)) {
    Copy-Item -Path "$OfflineDepsDir\*" -Destination $depsDir -Recurse -Force
    Write-Host "  ✓ 已打包离线依赖目录（WebView2 / winget AppInstaller）" -ForegroundColor Green
} else {
    Write-Warning "  ! 未指定 -OfflineDepsDir：建议放入 WebView2 与 winget 离线包以确保脱机装机 100% 成功。"
}

if ($WorkBuddyInstaller -and (Test-Path $WorkBuddyInstaller)) {
    Copy-Item -Path $WorkBuddyInstaller -Destination $preDir -Force
    Write-Host "  ✓ 已打包 WorkBuddy 离线预装程序" -ForegroundColor Green
}
if ($OllamaInstaller -and (Test-Path $OllamaInstaller)) {
    Copy-Item -Path $OllamaInstaller -Destination $preDir -Force
    Write-Host "  ✓ 已打包 Ollama 本地轻量模型引擎" -ForegroundColor Green
}

Write-Host "[4/5] 定位 Windows ADK oscdimg 镜像封装工具..." -ForegroundColor Cyan
$oscdimg = Get-ChildItem -Path "C:\Program Files (x86)\Windows Kits\10\Assessment and Deployment Kit\Deployment Tools\amd64\Oscdimg\oscdimg.exe" -ErrorAction SilentlyContinue
if (-not $oscdimg) {
    throw "未找到 oscdimg.exe，请先安装 Microsoft Windows ADK (仅勾选 Deployment Tools 即可，约 100MB)。"
}

Write-Host "[5/5] 正在生成支持 UEFI + Legacy 物理机引导的 Aether OS ISO..." -ForegroundColor Cyan
$etfsboot = "$workDir\boot\etfsboot.com"
$efisys   = "$workDir\efi\microsoft\boot\efisys.bin"
$bootData = "2#p0,e,b`"$etfsboot`"#pEF,e,b`"$efisys`""

& $oscdimg.FullName -m -o -u2 -udfver102 -bootdata:$bootData $workDir $OutputIso
if ($LASTEXITCODE -ne 0) {
    throw "oscdimg 镜像封装失败，退出码: $LASTEXITCODE"
}

Write-Host ""
Write-Host "============================================================" -ForegroundColor Green
Write-Host "✓ Aether OS 物理机定制镜像构建成功：$OutputIso" -ForegroundColor Green
Write-Host "  建议：先在 Hyper-V / VMware 虚拟机测试一次，确认无误再写入 U 盘刷物理机！" -ForegroundColor Cyan
Write-Host "============================================================" -ForegroundColor Green
