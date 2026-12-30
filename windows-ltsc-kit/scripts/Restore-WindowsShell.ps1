<#
.SYNOPSIS
    一键应急回滚：恢复原生 Windows explorer.exe 桌面 Shell。
#>
$winlogonKey = "HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Winlogon"
Set-ItemProperty -Path $winlogonKey -Name "Shell" -Value "explorer.exe"
Write-Host "[Aether OS] ✓ 已恢复原生 Windows Shell (explorer.exe)。正在拉起桌面..." -ForegroundColor Green
Start-Process "explorer.exe"
