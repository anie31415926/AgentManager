@echo off
setlocal
powershell.exe -NoProfile -File "%~dp0Update.ps1" %*
set "code=%errorlevel%"
if "%~1"=="" pause
exit /b %code%
