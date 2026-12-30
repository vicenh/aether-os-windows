@echo off
chcp 65001 >nul
setlocal enabledelayedexpansion
set "LOG=C:\AetherOS\logs\guardian.log"
if not exist "C:\AetherOS\logs" mkdir "C:\AetherOS\logs"
set "APP=C:\AetherOS\aether-os-shell.exe"
set "FAILS=0"

:LAUNCH
if not exist "%APP%" (
    echo [%date% %time%] ERROR: %APP% missing, falling back to explorer.exe >> "%LOG%"
    start "" explorer.exe
    exit /b 1
)

echo [%date% %time%] Starting Aether OS Shell... >> "%LOG%"
set "START_SEC=%time:~6,2%"
"%APP%"
set "EXIT_CODE=%errorlevel%"
set "END_SEC=%time:~6,2%"

if "%EXIT_CODE%"=="0" exit /b 0

set /a FAILS+=1
echo [%date% %time%] Aether OS exited with code %EXIT_CODE% (fail count: !FAILS!) >> "%LOG%"
if !FAILS! GEQ 2 (
    echo [%date% %time%] Crash loop detected, auto-recovering native explorer.exe! >> "%LOG%"
    start "" explorer.exe
    exit /b 1
)
timeout /t 2 /nobreak >nul
goto LAUNCH
