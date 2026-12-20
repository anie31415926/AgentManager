#Requires -Version 5.1
# Explicit local operation. Do not modify global instructions, trust settings or custom servers.
$ErrorActionPreference = 'Stop'
$oldEncoding = [Console]::OutputEncoding
try {
    [Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
    $exe = (Get-Item -LiteralPath (Join-Path $PSScriptRoot 'AI-Hub.exe')).FullName
    $cli = (Get-Command codex.exe,codex.cmd -ErrorAction SilentlyContinue | Select-Object -First 1).Source
    if (!$cli) { throw 'Install the Codex CLI first.' }
    $list = & $cli mcp list --json
    if ($LASTEXITCODE -or !$list) { throw 'Could not verify existing registrations.' }
    $found = @($list | ConvertFrom-Json | ForEach-Object { $_ } | Where-Object { $_.name -eq 'ai-hub' })
    if ($found.Count -gt 1) { throw 'Ambiguous registration.' }
    if ($found.Count) {
        $entry = $found[0]
        $previous = $entry.transport.command
        $argsText = $entry.transport.args -join ' '
        if (!$entry.enabled -or !$previous -or $argsText -notin @('mcp','--client codex mcp')) {
            throw 'Disabled or customized registration. No changes.'
        }
        if ($previous -eq $exe) { 'MCP path and arguments match.'; return }
        if ($previous -notmatch '^[A-Za-z]:\\.+\\AI-Hub\.exe$' -or (Test-Path -LiteralPath $previous) -or
            $entry.transport.cwd -or $entry.transport.env -or $entry.transport.env_vars.Count -gt 0 -or
            $entry.enabled_tools -or $entry.disabled_tools -or $entry.startup_timeout_sec -or $entry.tool_timeout_sec) {
            throw 'Existing registration is custom or points to another installation. No changes.'
        }
        "Replacing missing path: $previous"
    }
    & $cli mcp add ai-hub -- $exe --client codex mcp
    if ($LASTEXITCODE) { throw 'Registration failed.' }
    $verify = & $cli mcp get ai-hub --json | ConvertFrom-Json
    if ($LASTEXITCODE -or !$verify.enabled -or $verify.transport.command -ne $exe -or
        ($verify.transport.args -join ' ') -ne '--client codex mcp') { throw 'Registration could not be verified.' }
    'Verified. Restart Codex to load the new path.'
} finally { [Console]::OutputEncoding = $oldEncoding }
