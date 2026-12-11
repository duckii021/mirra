@echo off
setlocal
cd /d "%~dp0"

echo =======================================================
echo   CAI DAT DRIVER CAMERA AO CHO ZOOM / GOOGLE MEET
echo =======================================================
echo.

net session >nul 2>&1
if %errorLevel% neq 0 (
    echo Dang yeu cau quyen Administrator de dang ky driver...
    powershell -NoProfile -Command "Start-Process -FilePath '%~f0' -Verb RunAs"
    exit /b
)

if not exist "%~dp0UnityCaptureFilter64.dll" (
    echo [LOI] Khong tim thay UnityCaptureFilter64.dll trong thu muc driver!
    pause
    exit /b 1
)

echo Dang dang ky UnityCapture Virtual Camera (64-bit)...
regsvr32.exe /s "%~dp0UnityCaptureFilter64.dll"
set EC64=%errorLevel%

if exist "%~dp0UnityCaptureFilter32.dll" (
    echo Dang dang ky UnityCapture Virtual Camera (32-bit)...
    regsvr32.exe /s "%~dp0UnityCaptureFilter32.dll"
    set EC32=%errorLevel%
) else (
    set EC32=0
)

echo.
if %EC64% neq 0 (
    echo [LOI] Dang ky driver 64-bit that bai ^(ma loi: %EC64%^).
    echo Hay dam bao ban dang chay voi quyen Administrator va khong bi antivirus chan.
    pause
    exit /b %EC64%
)

echo =======================================================
echo   THANH CONG! Da dang ky "Unity Video Capture".
echo   Luu y: Khong di chuyen hay xoa thu muc driver nay
echo   neu chua chay uninstall_driver.bat.
echo =======================================================
echo.
pause
exit /b 0
