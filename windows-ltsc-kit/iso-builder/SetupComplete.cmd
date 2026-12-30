@echo off
chcp 65001 >nul
title Aether OS Machine-Level First-Boot Provisioning
if not exist "C:\AetherOS\logs" mkdir "C:\AetherOS\logs"
echo [%date% %time%] [SetupComplete/SYSTEM] 开始系统级初始化... >> "C:\AetherOS\logs\firstboot.log"

REM 注意：SetupComplete.cmd 运行在 SYSTEM 账户上下文，仅执行机器级配置！
REM 用户级 HKCU 主题、DWM 透明与任务栏优化已移至 autounattend.xml 的 FirstLogonCommands 中，确保精准作用于 AetherUser。
powershell -NoProfile -ExecutionPolicy Bypass -File "C:\AetherOS\scripts\Provision-WorkBuddy.ps1"
powershell -NoProfile -ExecutionPolicy Bypass -File "C:\AetherOS\scripts\Install-AetherShell.ps1"

echo [%date% %time%] [SetupComplete/SYSTEM] 系统级初始化完成。 >> "C:\AetherOS\logs\firstboot.log"
exit /b 0
