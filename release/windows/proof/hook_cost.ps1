<#
  hook_cost.ps1 - times the hook line of Claude Code, the one that proof 06 writes into the settings file, as the program that runs it runs it: outside a pane and with no
  session server, so what is measured is the start of the shell and of Cursio's hook program, which every event of a real agent pays. Four timings, N runs each, in milliseconds:
  the line as written; the start of powershell.exe alone (the floor of that line); the line with CURSIO_BIN set, so that `cursio hook claude` really runs; and `cmd /c exit`, the
  floor of any start. Windows PowerShell 5.1, no module, ASCII only. It starts nothing that stays, writes nothing, and runs no agent.

    powershell -NoProfile -ExecutionPolicy Bypass -File release\windows\proof\hook_cost.ps1 -Exe C:\path\cursio.exe -Settings C:\cp\logs\scene_proof_06_hooks_round_trip\settings_1_installed.json
#>
param(
    [Parameter(Mandatory = $true)][string]$Exe,
    [Parameter(Mandatory = $true)][string]$Settings,
    [int]$N = 10
)
$ErrorActionPreference = 'Stop'
$json = Get-Content -LiteralPath $Settings -Raw -Encoding UTF8 | ConvertFrom-Json
$line = $json.hooks.Stop[0].hooks[0].command

function Time-Many([string]$what, [scriptblock]$run, [int]$n) {
    $ms = New-Object System.Collections.Generic.List[double]
    for ($i = 0; $i -lt $n; $i++) {
        $sw = [System.Diagnostics.Stopwatch]::StartNew()
        & $run | Out-Null
        $sw.Stop()
        $ms.Add($sw.Elapsed.TotalMilliseconds)
    }
    $s = $ms | Sort-Object
    '{0}: n={1} min={2:N0} ms median={3:N0} ms max={4:N0} ms' -f $what, $n, $s[0], $s[[int]($n / 2)], $s[$n - 1]
}

Time-Many 'hook line as written (no pane, no server)' { cmd /c "$line < NUL > NUL 2>&1" } $N
Time-Many 'powershell.exe -NoProfile -NonInteractive -Command exit (the start alone)' { cmd /c "powershell.exe -NoProfile -NonInteractive -Command exit 0 < NUL > NUL 2>&1" } $N
$env:CURSIO_BIN = $Exe
try {
    Time-Many 'hook line with CURSIO_BIN set (cursio hook claude runs, no server)' { cmd /c "$line < NUL > NUL 2>&1" } $N
}
finally {
    Remove-Item Env:\CURSIO_BIN -ErrorAction SilentlyContinue
}
Time-Many 'cmd /c exit (the floor)' { cmd /c "exit 0" } $N
