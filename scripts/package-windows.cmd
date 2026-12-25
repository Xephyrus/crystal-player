@echo off
setlocal
cd /d "%~dp0.."

where pwsh >nul 2>nul
if errorlevel 1 (
    echo PowerShell 7 ^(pwsh^) was not found. Install PowerShell 7 and try again.
    pause
    exit /b 1
)

echo Packaging Crystal Player ^(release^)...
echo.
pwsh -NoProfile -ExecutionPolicy Bypass -File "%~dp0package-windows.ps1" %*
set "EXITCODE=%ERRORLEVEL%"
echo.
if "%EXITCODE%"=="0" (
    echo Package ready under the dist folder.
) else (
    echo Packaging failed with exit code %EXITCODE%.
)

rem Keep the window open for double-click launches and interactive runs.
pause
exit /b %EXITCODE%
