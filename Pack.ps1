param([switch]$WithPolicy)
$ErrorActionPreference = 'Stop'
Push-Location -LiteralPath $PSScriptRoot
try {
    $stage = New-Item -ItemType Directory -Path (Join-Path ([IO.Path]::GetTempPath()) ([guid]::NewGuid().ToString()))
    foreach ($file in @('AI-Hub.exe','Start.cmd','Stop.cmd','Connect-Codex.cmd','Repair-MCP.cmd','Repair-MCP.ps1','Setup.ps1','AGENTS.md','NOTICE.txt','QUICKSTART.md','README.md','TODO.md','skills/ai-hub/SKILL.md')) {
        $target = Join-Path $stage.FullName $file
        [void][IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($target))
        Copy-Item -LiteralPath $file -Destination $target
    }
    if ($WithPolicy) {
        $raw = & .\AI-Hub.exe export-policy
        if ($LASTEXITCODE -ne 0) { throw 'Policy export failed' }
        $policy = $raw | ConvertFrom-Json
        if ($policy.version -ne 0 -or @($policy.manual.PSObject.Properties | Where-Object MemberType -eq NoteProperty).Count -ne 0) { throw 'Unexpected policy' }
        [IO.File]::WriteAllText((Join-Path $stage.FullName 'policy.json'), ($policy | ConvertTo-Json -Depth 10), [Text.UTF8Encoding]::new($false))
    }
    $zip = Join-Path (Split-Path $PSScriptRoot -Parent) 'AI-Hub-Windows-x64.zip'
    Compress-Archive -Path (Join-Path $stage.FullName '*') -DestinationPath $zip -Force
    Get-FileHash -LiteralPath $zip
} finally {
    if ($stage -and $stage.Parent.FullName -eq [IO.Path]::GetFullPath([IO.Path]::GetTempPath()).TrimEnd('\') -and $stage.Name -match '^[a-f0-9-]{36}$') {
        Remove-Item -LiteralPath $stage.FullName -Recurse -Force
    }
    Pop-Location
}
