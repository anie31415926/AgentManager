@echo off
setlocal
pushd "%~dp0"
powershell.exe -NoProfile -NonInteractive -Command "$ErrorActionPreference='Stop'; $exe=(Resolve-Path '.\AI-Hub.exe').Path; $app=Get-NetTCPConnection -LocalAddress 127.0.0.1 -LocalPort 19427 -State Listen -ErrorAction SilentlyContinue; if(!$app){exit 0}; $p=Get-Process -Id $app.OwningProcess; if($p.Path -ne $exe){throw 'Not the local AI Hub instance'}; $s=Invoke-RestMethod 'http://127.0.0.1:19427/api/state' -Method Post -Headers @{'X-AI-Hub'='local'} -Body '{}'; if($s.busy){throw 'A task is running. Please wait for it to finish.'}; Stop-Process -InputObject $p"
if errorlevel 1 pause
popd
