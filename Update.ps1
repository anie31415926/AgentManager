#Requires -Version 5.1
# Source checkouts only. CLI entry point, deliberately not exposed through HTTP.
[CmdletBinding(DefaultParameterSetName='Update')]
param(
    [Parameter(ParameterSetName='Local',Mandatory)][switch]$Local,
    [Parameter(ParameterSetName='Rollback',Mandatory)][switch]$Rollback,
    [Parameter(ParameterSetName='Check',Mandatory)][switch]$Check
)
$ErrorActionPreference = 'Stop'
$exe = Join-Path $PSScriptRoot 'AI-Hub.exe'
$homeDir = Join-Path $env:LOCALAPPDATA 'AI-Hub'
$backups = Join-Path $homeDir 'backups'
$db = Join-Path $homeDir 'hub.db'
$encoding = [Console]::OutputEncoding

function Read-HubApi([string]$Name) {
    $res = Invoke-WebRequest -UseBasicParsing -Method Post -Uri ('http://127.0.0.1:19427/api/'+$Name) -Body '{}' -TimeoutSec 10 -Headers @{'X-AI-Hub'='local'}
    $res.Content | ConvertFrom-Json
}
function Get-HubOwner {
    $entry = Get-NetTCPConnection -LocalAddress 127.0.0.1 -LocalPort 19427 -State Listen -ErrorAction SilentlyContinue
    if (!$entry) { return }
    $p = Get-Process -Id $entry.OwningProcess
    if ($p.Path -ne $exe) { throw 'Another application owns port 19427.' }
    return $p
}
function Get-HubIdentity {
    $info=Read-HubApi 'identity'
    if ($info.application -ne 'AI-Hub' -or $info.exe -ne $exe) { throw 'Unexpected service identity.' }
    return $info
}
function Stop-HubIdle {
    $p = Get-HubOwner
    if (!$p) { return }
    $info = Get-HubIdentity
    $state = Read-HubApi 'state'
    if ($state.busy -or $state.syncing) { throw 'Service busy. Retry after the task or sync completes.' }
    if ($Rollback -and $state.config.pricing.strict -and [version]$version -lt [version]'0.6.0') {
        throw 'The earlier release cannot enforce strict pricing.'
    }
    if ([version]$info.version -ge [version]'0.6.0') {
        if (!(Read-HubApi 'maintenance').idle) { throw 'Maintenance reservation failed.' }
    }
    Stop-Process -InputObject $p
    if (!$p.WaitForExit(5000)) { throw 'Service did not stop.' }
}
function Start-HubChecked {
    $script:started=Start-Process -FilePath $exe -ArgumentList 'serve' -WorkingDirectory $PSScriptRoot -WindowStyle Hidden -PassThru
    for ($n=0; $n -lt 50; $n++) {
        if ($script:started.HasExited) { throw 'New service exited.' }
        try { $info=Get-HubIdentity } catch { Start-Sleep -Milliseconds 200; continue }
        if ((Get-HubOwner).Id -ne $script:started.Id) { throw 'Unexpected service process.' }
        return $info
    }
    throw 'No response from the new service.'
}
function Get-HubDigest([string]$Path) {
    $sha = [Security.Cryptography.SHA256]::Create()
    $stream = [IO.File]::OpenRead($Path)
    try { [pscustomobject]@{ Hash=[BitConverter]::ToString($sha.ComputeHash($stream)).Replace('-','') } }
    finally { $stream.Dispose(); $sha.Dispose() }
}
function Assert-HubFile([string]$File, [string]$Hash) {
    if (!(Test-Path -LiteralPath $File -PathType Leaf) -or !$Hash -or (Get-HubDigest $File).Hash -ne $Hash) {
        throw "Verification failed for $File"
    }
}
function Sync-HubSource {
    $origin = git remote get-url origin
    if ($LASTEXITCODE -or $origin -notin @('https://github.com/anie31415926/AgentManager.git','https://github.com/anie31415926/AgentManager')) {
        throw 'Unexpected remote. Verify the checkout.'
    }
    $head = git rev-parse HEAD
    if ($LASTEXITCODE) { throw 'Use a source checkout.' }
    $remote = git ls-remote --exit-code origin refs/heads/main
    if ($LASTEXITCODE -or $remote -notmatch '^([a-f0-9]{40})\s+refs/heads/main$') { throw 'Cannot check origin/main.' }
    $next=$Matches[1]
    $dirty = git status --porcelain
    if ($LASTEXITCODE) { throw 'Failed to check local edits.' }
    "Checkout: $head"; "origin/main: $next"; "Local edits: $([bool]$dirty)"
    if ($Check) { return }
    if ($dirty -or (git branch --show-current) -ne 'main') {
        throw 'Local changes or non-main branch. No pull. Use -Local to build current files.'
    }
    if ($head -eq $next) { return }
    git fetch --no-tags origin main
    if ($LASTEXITCODE -or (git rev-parse FETCH_HEAD) -ne $next) { throw 'Fetch failed or remote changed.' }
    git merge-base --is-ancestor HEAD $next
    if ($LASTEXITCODE) { throw 'Not a fast-forward.' }
    git merge --ff-only $next
    if ($LASTEXITCODE) { throw 'Fast-forward failed.' }
}
function Build-HubRelease {
    if (Test-Path -LiteralPath '.\BuildEnv.local.ps1') { . .\BuildEnv.local.ps1 }
    $nodeVersion = node --version
    if ($LASTEXITCODE -or $nodeVersion -notmatch '^v(\d+)\.' -or [int]$Matches[1] -lt 22) { throw 'Node.js 22+ required.' }
    if (!$Local -or !(Test-Path -LiteralPath '.\node_modules\.bin\esbuild.cmd')) {
        npm.cmd ci --no-fund --no-audit
        if ($LASTEXITCODE) { throw 'Cannot install locked UI dependencies.' }
    }
    npm.cmd run build
    if ($LASTEXITCODE) { throw 'Frontend build failed.' }
    cargo test --release --locked --target-dir target
    if ($LASTEXITCODE) { throw 'Tests failed; service unchanged.' }
    cargo build --release --locked --target-dir target
    if ($LASTEXITCODE) { throw 'Build failed; service unchanged.' }
}
Push-Location -LiteralPath $PSScriptRoot
$mutex = [Threading.Mutex]::new($false,'Local\AI-Hub-Update-19427')
$owns = $false
try {
    [Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
    $owns = $mutex.WaitOne(0)
    if (!$owns) { throw 'Another update is in progress.' }
    if (!$Local -and !$Rollback) { Sync-HubSource }
    if ($Check) { return }
    if (!(Test-Path -LiteralPath $exe -PathType Leaf)) { throw 'Run Setup.ps1 -Build for a first installation.' }
    if ($Rollback) {
        $last=Get-ChildItem -LiteralPath $backups -Directory | Where-Object {
            $_.Name -match '^release-\d{8}-\d{6}-[a-f0-9]{8}$' -and (Test-Path -LiteralPath (Join-Path $_.FullName 'installed.json'))
        } | Sort-Object Name -Descending | Select-Object -First 1
        if (!$last) { throw 'No verified backup.' }
        $meta=Get-Content -LiteralPath (Join-Path $last.FullName 'installed.json') -Encoding UTF8 -Raw | ConvertFrom-Json
        $candidate=Join-Path $last.FullName 'AI-Hub.exe'
        Assert-HubFile $candidate $meta.oldHash
        Assert-HubFile $exe $meta.newHash
        if (!(Get-HubOwner)) { throw 'Start the current dashboard first to check the policy.' }
        $version=$meta.previous
    } else {
        Build-HubRelease
        $candidate=Join-Path $PSScriptRoot 'target\release\ai-hub.exe'
        $verLine = Get-Content '.\Cargo.toml' -Encoding UTF8 | Where-Object { $_ -match '^version\s*=' } | Select-Object -First 1
        if ($verLine -notmatch '^version\s*=\s*"(\d+\.\d+\.\d+)"') { throw 'Missing app version.' }
        $version=$Matches[1]
    }
    $newHash=(Get-HubDigest $candidate).Hash
    $oldHash=(Get-HubDigest $exe).Hash
    if ($newHash -eq $oldHash) {
        if (!(Get-HubOwner)) { [void](Start-HubChecked) }
        'Same build already installed.'; return
    }
    $previous = if (Get-HubOwner) { (Get-HubIdentity).version } else {
        $help = & $exe --help
        if (($help -join ' ') -notmatch 'AI Hub (\d+\.\d+\.\d+)') { throw 'Cannot verify previous version.' }
        $Matches[1]
    }
    $tag=(Get-Date -Format 'yyyyMMdd-HHmmss')+'-'+[guid]::NewGuid().ToString('N').Substring(0,8)
    $backup=Join-Path $backups ('release-'+$tag)
    [void][IO.Directory]::CreateDirectory($backup)
    $copy=Join-Path $backup 'AI-Hub.exe'
    Copy-Item -LiteralPath $exe -Destination $copy
    Assert-HubFile $copy $oldHash
    $staged=Join-Path $PSScriptRoot ("AI-Hub.stage-$tag.exe")
    $retired=Join-Path $PSScriptRoot ("AI-Hub.retired-$tag.exe")
    "Backup: $backup"
    $moved = $false
    $stopped = $false
    $script:started = $null
    try {
        Copy-Item -LiteralPath $candidate -Destination $staged
        Assert-HubFile $staged $newHash
        Stop-HubIdle
        $stopped=$true
        if (Test-Path -LiteralPath $db) {
            foreach ($suffix in @('-wal','-journal')) {
                if ((Test-Path -LiteralPath ($db+$suffix)) -and (Get-Item -LiteralPath ($db+$suffix)).Length) {
                    throw 'Database journal still active.'
                }
            }
            $snapshot=Join-Path $backup 'hub.db'
            Copy-Item -LiteralPath $db -Destination $snapshot
            Assert-HubFile $snapshot (Get-HubDigest $db).Hash
        }
        Assert-HubFile $exe $oldHash
        # Rename instead of terminating or overwriting running MCP clients.
        Rename-Item -LiteralPath $exe -NewName (Split-Path $retired -Leaf)
        $moved=$true
        Rename-Item -LiteralPath $staged -NewName 'AI-Hub.exe'
        $info=Start-HubChecked
        if ($info.version -ne $version) { throw 'Version mismatch after update.' }
        if ([version]$version -ge [version]'0.6.0') {
            $health=Read-HubApi 'health'
            if (!$health.dbOk -or !$health.settingsMatch -or (!$Rollback -and $health.source -ne 'match')) {
                throw 'Database, policy or build verification failed.'
            }
        }
        [ordered]@{oldHash=$oldHash;newHash=$newHash;previous=$previous;installed=$version} |
            ConvertTo-Json | Set-Content -LiteralPath (Join-Path $backup 'installed.json') -Encoding UTF8
        "Running AI Hub $version. Restart clients still using the earlier build."
        # The verified copy in backups remains available. An open MCP client may keep its image locked.
        if ((Get-HubDigest $retired).Hash -eq $oldHash) {
            Remove-Item -LiteralPath $retired -ErrorAction SilentlyContinue
        }
    } catch {
        $problem=$_
        if ($moved) {
            if ($script:started -and !$script:started.HasExited) {
                if ((Read-HubApi 'state').busy) { throw "Job in progress. Backup: $backup" }
                Stop-Process -InputObject $script:started
                if (!$script:started.WaitForExit(5000)) { throw 'Cannot restore while busy.' }
            }
            if (Get-HubOwner) { throw "Unexpected service. Backup: $backup" }
            if (Test-Path -LiteralPath $exe) { Rename-Item -LiteralPath $exe -NewName "AI-Hub.failed-$tag.exe" }
            Rename-Item -LiteralPath $retired -NewName 'AI-Hub.exe'
        }
        if ($stopped -and !(Get-HubOwner)) { [void](Start-HubChecked) }
        throw $problem
    } finally {
        if (Test-Path -LiteralPath $staged) { Remove-Item -LiteralPath $staged -ErrorAction SilentlyContinue }
    }
} finally {
    if ($owns) { $mutex.ReleaseMutex() }
    $mutex.Dispose()
    [Console]::OutputEncoding = $encoding
    Pop-Location
}
