@echo off
setlocal
cd /d "%~dp0"

echo =======================================================
echo   GO BO DRIVER CAMERA AO (UNITY VIDEO CAPTURE)
echo =======================================================
echo.

net session >nul 2>&1
if %errorLevel% neq 0 (
    echo Dang yeu cau quyen Administrator de go bo driver...
    powershell -NoProfile -Command "Start-Process -FilePath '%~f0' -Verb RunAs"
    exit /b
)

echo 1. Dang huy dang ky driver khoi Windows...
if exist "%~dp0UnityCaptureFilter64.dll" regsvr32.exe /u /s "%~dp0UnityCaptureFilter64.dll"
if exist "%~dp0UnityCaptureFilter32.dll" regsvr32.exe /u /s "%~dp0UnityCaptureFilter32.dll"

echo.
echo 2. Giai phong file DLL neu trinh duyet / Zoom dang giu...
set /p KILL_PROC="Dong tien trinh chay ngam cua Chrome/Edge/Brave/Zoom de giai phong DLL? (Y/N, mac dinh N): "
if /i "%KILL_PROC%"=="Y" (
    taskkill /F /IM brave.exe >nul 2>&1
    taskkill /F /IM chrome.exe >nul 2>&1
    taskkill /F /IM msedge.exe >nul 2>&1
    taskkill /F /IM Zoom.exe >nul 2>&1
    timeout /t 1 >nul
    echo Da dong cac tien trinh nen.
)

echo.
echo =======================================================
echo   HOAN TAT! Da go dang ky Unity Video Capture khoi Windows.
echo =======================================================
echo.
pause
exit /b 0
