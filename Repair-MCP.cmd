@echo off
setlocal
powershell.exe -NoProfile -File "%~dp0Repair-MCP.ps1"
if errorlevel 1 (
    pause
    exit /b 1
)
echo Done.
exit /b 0
