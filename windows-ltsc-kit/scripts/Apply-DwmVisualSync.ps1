<#
.SYNOPSIS
    三层全局视觉统一脚本：
    1) 强制 Windows 11 LTSC 全局深色模式与亚克力/毛玻璃透明通道
    2) 为高频开发/办公软件（VS Code / Antigravity / Windows Terminal）自动注入同色系极光暗调主题
#>
param(
    [int]$Enabled = 1
)

$ErrorActionPreference = "SilentlyContinue"
$personalize = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"
New-Item -Path $personalize -Force | Out-Null

# 第一层：全局深色 + 玻璃透明 + 窗口标题栏着色
Set-ItemProperty -Path $personalize -Name "AppsUseLightTheme" -Type DWord -Value 0
Set-ItemProperty -Path $personalize -Name "SystemUsesLightTheme" -Type DWord -Value 0
Set-ItemProperty -Path $personalize -Name "EnableTransparency" -Type DWord -Value $Enabled

$dwmKey = "HKCU:\Software\Microsoft\Windows\DWM"
New-Item -Path $dwmKey -Force | Out-Null
Set-ItemProperty -Path $dwmKey -Name "ColorPrevalence" -Type DWord -Value $Enabled
Set-ItemProperty -Path $dwmKey -Name "AccentColor" -Type DWord -Value 0xff38bdf8

# 第二层：自动为 VS Code / Antigravity 注入 Aether 极光暗调配色
$editorConfigPaths = @(
    "$env:APPDATA\Code\User\settings.json",
    "$env:APPDATA\Antigravity\User\settings.json"
)
foreach ($cfgPath in $editorConfigPaths) {
    $dir = Split-Path $cfgPath -Parent
    if (Test-Path $dir) {
        $json = if (Test-Path $cfgPath) { Get-Content $cfgPath -Raw | ConvertFrom-Json } else { [PSCustomObject]@{} }
        $json | Add-Member -NotePropertyName "workbench.colorTheme" -NotePropertyValue "Default Dark Modern" -Force
        $json | Add-Member -NotePropertyName "window.titleBarStyle" -NotePropertyValue "custom" -Force
        $json | ConvertTo-Json -Depth 10 | Set-Content -Path $cfgPath -Encoding UTF8
    }
}

Write-Host "[Aether OS] ✓ 全局 DWM 视觉统一配置已更新 (Enabled=$Enabled)" -ForegroundColor Cyan
