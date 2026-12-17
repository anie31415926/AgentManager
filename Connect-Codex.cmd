@echo off
setlocal
pushd "%~dp0"
if not exist "AI-Hub.exe" goto fail
where codex >nul 2>&1 || goto fail
call codex mcp get ai-hub >nul 2>&1
if not errorlevel 1 (
  echo ai-hub is already registered. Check with: codex mcp get ai-hub
  goto finish
)
call codex mcp list >nul 2>&1
if errorlevel 1 goto fail
call codex mcp add ai-hub -- "%~dp0AI-Hub.exe" --client codex mcp
if errorlevel 1 goto fail
echo Connected. Restart Codex to load the tools.
goto finish
:fail
echo Check AI-Hub.exe and the Codex CLI. See QUICKSTART.md.
popd
pause
exit /b 1
:finish
popd
pause
