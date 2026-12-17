@echo off
setlocal
pushd "%~dp0"
if not exist "AI-Hub.exe" goto fail
where grok >nul 2>&1 || goto fail
call grok mcp list >nul 2>&1
if errorlevel 1 goto fail
call grok mcp list 2>nul | findstr /i /c:"ai-hub" >nul
if not errorlevel 1 (
  echo ai-hub is already registered. Check with: grok mcp list
  goto finish
)
call grok mcp add ai-hub -- "%~dp0AI-Hub.exe" --client grok mcp
if errorlevel 1 goto fail
echo Connected. Restart Grok to load the tools.
goto finish
:fail
echo Check AI-Hub.exe and the Grok CLI. See QUICKSTART.md.
popd
pause
exit /b 1
:finish
popd
pause
