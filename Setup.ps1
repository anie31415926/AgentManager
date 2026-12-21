# PowerShell 7, Windows x64. No project writes or registration without explicit flags.
#Requires -Version 7.0
param(
    [string]$Project,
    [switch]$Register,
    [switch]$Build,
    [switch]$InstallCodeBuddy
)
$ErrorActionPreference = 'Stop'
$exe = Join-Path $PSScriptRoot 'AI-Hub.exe'
$utf8 = [Text.UTF8Encoding]::new($false, $true)

function Install-ProjectRules([string]$Path) {
    $root = Get-Item -LiteralPath $Path -Force
    if (!$root.PSIsContainer -or !$root.Parent -or $root.FullName -eq $HOME -or $root.PSProvider.Name -ne 'FileSystem') {
        throw 'Specify a project directory, not your home or a drive root.'
    }
    $rules = Join-Path $root.FullName 'AGENTS.md'
    $skill = Join-Path $root.FullName '.agents/skills/ai-hub/SKILL.md'
    foreach ($part in @($root.FullName,$rules,(Join-Path $root.FullName '.agents'),(Join-Path $root.FullName '.agents/skills'),(Split-Path $skill),$skill)) {
        $item = Get-Item -LiteralPath $part -Force -ErrorAction SilentlyContinue
        if ($item -and ($item.Attributes -band [IO.FileAttributes]::ReparsePoint)) { throw "Refusing linked path: $part" }
    }
    $source = Join-Path $PSScriptRoot 'skills/ai-hub/SKILL.md'
    $template = [IO.File]::ReadAllText((Join-Path $PSScriptRoot 'AGENTS.md'),$utf8)
    $block = [regex]::Match($template,'(?s)<!-- ai-hub:begin -->.*?<!-- ai-hub:end -->').Value
    if (!$block) { throw 'Missing AI Hub rules.' }
    $existing = if ([IO.File]::Exists($rules)) { [IO.File]::ReadAllText($rules,$utf8) } else { '' }
    if ($existing.Contains([char]0)) { throw 'Existing AGENTS.md must be UTF-8.' }
    $present = $existing.Replace("`r`n","`n").Contains($block.Replace("`r`n","`n"))
    if (!$present -and $existing -match '<!-- ai-hub:') { throw 'Existing AI Hub instructions differ. Review them manually.' }
    if ([IO.File]::Exists($skill)) {
        if ((Get-FileHash -LiteralPath $skill).Hash -ne (Get-FileHash -LiteralPath $source).Hash) { throw 'Existing skill differs. No files replaced.' }
    } else {
        [void][IO.Directory]::CreateDirectory((Split-Path $skill))
        [IO.File]::Copy($source,$skill,$false)
    }
    if (!$present) {
        $nl = [Environment]::NewLine
        [IO.File]::AppendAllText($rules,($nl+$nl+$block+$nl),$utf8)
    }
    'project-rules: ready'
}

function Connect-Hub {
    $codex = Get-Command codex.cmd,codex.exe -ErrorAction SilentlyContinue | Select-Object -First 1
    if (!$codex) {
        if ($Register) { throw 'Install the Codex CLI or use AI-Hub.exe mcp-config.' }
        return 'MCP: Codex CLI not detected'
    }
    $info = & $codex.Source mcp get ai-hub --json 2>$null
    if ($LASTEXITCODE -ne 0) {
        if (!$Register) { return 'MCP: missing or unreadable; check codex mcp list' }
        $list = & $codex.Source mcp list --json
        if ($LASTEXITCODE -ne 0 -or !$list) { throw 'Could not verify MCP registrations.' }
        if (($list | ConvertFrom-Json).name -contains 'ai-hub') { throw 'Existing registration is unreadable.' }
        & $codex.Source mcp add ai-hub -- $exe --client codex mcp
        if ($LASTEXITCODE -ne 0) { throw 'MCP registration failed.' }
        return 'MCP: registered; restart Codex'
    }
    $entry = $info | ConvertFrom-Json
    if (!$entry.enabled -or $entry.transport.command -ne $exe -or ($entry.transport.args -join ' ') -notin @('mcp','--client codex mcp')) {
        if ($Register) { throw 'Another ai-hub registration exists. Review it manually.' }
        return 'MCP: existing registration differs or is disabled'
    }
    'MCP: ready'
}

Push-Location -LiteralPath $PSScriptRoot
try {
    if ($Build -and !(Test-Path -LiteralPath $exe)) {
        if (Test-Path -LiteralPath '.\BuildEnv.local.ps1') { . .\BuildEnv.local.ps1 }
        npm.cmd ci
        if ($LASTEXITCODE) { throw 'npm ci failed' }
        npm.cmd run build
        if ($LASTEXITCODE) { throw 'Frontend build failed' }
        cargo build --locked --release --target-dir target
        if ($LASTEXITCODE) { throw 'Rust build failed' }
        [IO.File]::Copy((Join-Path $PSScriptRoot 'target/release/ai-hub.exe'),$exe,$false)
    }
    if (![IO.File]::Exists($exe)) { throw 'Use -Build in a trusted checkout, or unpack the Windows x64 package.' }
    if ($InstallCodeBuddy -and !(Get-Command codebuddy.cmd -ErrorAction SilentlyContinue)) {
        npm.cmd install -g @tencent-ai/codebuddy-code
        if ($LASTEXITCODE) { throw 'CodeBuddy installation failed' }
    }
    Connect-Hub
    $s = & $exe doctor | ConvertFrom-Json
    if ($LASTEXITCODE -ne 0 -or !$s.installation) { throw 'AI Hub doctor failed; check port 19427 and policy.json.' }
    $system = $s.installation.system
    for ($i=0; $i -lt 45 -and $s.syncing; $i++) {
        Start-Sleep -Seconds 1
        $s = & $exe status | ConvertFrom-Json
        if ($LASTEXITCODE -ne 0) { throw 'AI Hub status failed' }
    }
    foreach ($item in @(
        @('doubao',$system.doubaoCli,'doubao auth login'),
        @('grok',$system.grokCli,'grok login'),
        @('antigravity',$system.antigravityCli,'agy login'),
        @('workbuddy',$system.codebuddyCli,'codebuddy.cmd (Chinese Site)')
    )) {
        $id, $installed, $login = $item
        $p = $s.providers.$id
        $state = if (!$installed) {'missing CLI or dependency; see QUICKSTART.md'}
            elseif ($s.syncing) {'still syncing; recheck later'}
            elseif (!$p.online) {"check network and login: $login"}
            elseif ($id -eq 'workbuddy' -and !$p.verified) {"catalog only; verify login: $login; first authorized task required"}
            elseif (!$s.config.enabled.$id) {'disabled by policy'}
            elseif ($id -eq 'antigravity' -and $p.manualOnly) {'manual only; automatic routing is disabled'}
            elseif (!$p.ready) {'seen; check quota and limits'}
            else {'available at last check'}
        "$id : $state"
    }
    "Agent dispatch enabled: $($s.config.mcp); today: $($s.today)/$($s.config.daily)"
} finally {
    Pop-Location
}
if ($Project) { Install-ProjectRules $Project }
