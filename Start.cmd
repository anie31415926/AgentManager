@echo off
setlocal
pushd "%~dp0"
powershell.exe -NoProfile -NonInteractive -Command "$ErrorActionPreference='Stop'; $exe=(Resolve-Path '.\AI-Hub.exe').Path; $app=Get-NetTCPConnection -LocalAddress 127.0.0.1 -LocalPort 19427 -State Listen -ErrorAction SilentlyContinue; if($app){if((Get-Process -Id $app.OwningProcess).Path -ne $exe){throw 'Port 19427 is already in use'}}else{$p=Start-Process -FilePath $exe -WindowStyle Hidden -PassThru; Start-Sleep -Milliseconds 800; if($p.HasExited){throw 'AI Hub could not start'}}; Start-Process 'http://127.0.0.1:19427/'"
if errorlevel 1 pause
popd
