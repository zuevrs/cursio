<#
  run.ps1 - runs a PROOF: a script of the harness (the steps are the header of src\harness.rs, SCENES.md says how a scene runs) that drives a window of the offscreen
  build in a world of its own, against a stand-in for an agent or for `gh`, and then READS what came out and says, line by line, whether it is what the proof expects.
  A scene looks at a window; a proof asserts. Windows PowerShell 5.1, no module, ASCII only.

    powershell -NoProfile -ExecutionPolicy Bypass -File release\windows\proof\run.ps1 -Exe C:\path\cursio.exe [-Proof 01_ask_on_the_side]

  -Exe     a build of the `offscreen` shape (`cargo build --release --features offscreen`), as for a scene.
  -Proof   the name of a file of this folder without its ending (01_ask_on_the_side), or none: all of them, one after the other (one app at a time, as tools\scene.ps1 says).
  -OutRoot where the results go (C:\cp\logs): the run of a proof is in OutRoot\scene_proof_NAME\ (the pictures, the dumps, and the logs that the stand-ins wrote), the
           tools of the run in OutRoot\proof_bin\.
  -TimeoutSec  how long the app may run before the tool ends it (400): a stand-in that is a script costs a second or more at each start on a PC with a scanner, and a proof
           of `cli` steps starts one for every call of `gh`.
  -Check   reads the results of the last run of the proof again and evaluates its asserts, without starting anything: for the asserts that were mended after a run.

  It runs tools\scene.ps1 as it is (the world, the sample project, the scratch folders, the end of the app's processes: all of that is that tool's) and adds three things.
  1. The stand-ins that are programs: gh.cmd, claude-agent-acp.cmd and the agent of stand_in_proof_acp.ps1 are copied into OutRoot\proof_bin\, and claude_screen.rs is
     compiled there into claude.exe with `rustc` (the one program that a script cannot be: a pane takes a program for an agent by the name of its file). That folder is put
     on the app's PATH, after the system's own folders and the app's, and before git's, so a proof finds `gh` and `claude` in it as it finds the real ones.
  2. Tokens in the script of a proof, filled in before the tool reads it: {{PROOFBIN}} (that folder), {{EXEDIR}} (the folder of the program), {{GITDIR}} (the folder of git),
     {{SYSTEM}} (the system's folder), {{PATH}} (the app's PATH as the tool makes it, with the folder of the stand-ins in it) and {{PATHNPX}} (the same with the folder of the
     npx stand-in, npx\npx.cmd, as well: the PATH of a proof that has an npx, where {{PATH}} is that of one that has none). The tool's own tokens ({{OUT}}, {{PROJECT}},
     {{WORLD}}) are filled in by the tool. The line `#@ env PROOF_LOG={{OUT}}` makes the stand-ins write their logs where the run's results go.
  3. The asserts. A line of the proof that starts with `#?` is a comment to the harness and a check here, after the run, on a file of its results:
       #? has FILE TEXT          the file holds TEXT
       #? hasnt FILE TEXT        it does not
       #? match FILE REGEX       a line of it matches the regular expression
       #? nomatch FILE REGEX     none does
       #? count FILE N REGEX     exactly N places of the file match the regular expression (a line start `^` and `$` are those of each line)
       #? same FILE OTHER        the two files of the run hold the same text, to the byte
       #? seq FILE REGEX         the first group of the regular expression (the whole match when it has none), taken from each place of the file that matches it, is a number,
                                 and the numbers go up by one from the first place to the last (at least two places): none is missing and none is twice
       #? gaps FILES LOW HIGH REGEX   (a measurement: it says how many of the numbers LOW to HIGH, the first group of the regular expression, are on none of the files that the name matches, and which; it never fails)
       #? nogaps FILES LOW HIGH REGEX   the same count as a check: it passes when none of the numbers LOW to HIGH is on none of the files that the name matches (and there is a file)
       #? exists FILE            the run wrote the file (a `*` in the name stands for the scale that a picture's name has: 2_open@*x.png)
     TEXT and REGEX are the rest of the line. The run ends with `PROOF NAME: N checks, M passed, K failed` and the exit code is 0 only when the scene ended well and none failed.
     One more check is made with no line of its own, and counted only when it fails: a step of the proof that names a control that is not there is skipped by the app with
     `cursio: there is no control called "NAME"` on its error stream and the scene ends well all the same, so each such line in the run's stderr.txt fails the proof.

  What it never does: what tools\scene.ps1 never does, and it writes nowhere but under OutRoot. No real agent, no `gh`, no sign-in: a proof that wants an agent has the stand-in
  on its PATH and a PATH of nothing else that is the person's.
#>
param(
    [Parameter(Mandatory = $true)][string]$Exe,
    [string]$Proof = '',
    [string]$OutRoot = 'C:\cp\logs',
    [int]$TimeoutSec = 400,
    [switch]$Check
)

$ErrorActionPreference = 'Stop'
$here = $PSScriptRoot
$sceneTool = Join-Path (Join-Path (Split-Path -Parent $here) 'tools') 'scene.ps1'

function Fail([string]$words) { [Console]::Error.WriteLine("proof: $words"); exit 2 }

if (-not (Test-Path -LiteralPath $Exe -PathType Leaf)) { Fail "the program is not there: $Exe" }
if (-not (Test-Path -LiteralPath $sceneTool -PathType Leaf)) { Fail "the scene tool is not there: $sceneTool" }
$Exe = (Resolve-Path -LiteralPath $Exe).Path

# ---- the stand-ins that are programs ---------------------------------------------------------------------------------------------------------------------

$bin = Join-Path $OutRoot 'proof_bin'
New-Item -ItemType Directory -Force -Path $bin | Out-Null
foreach ($name in 'gh.cmd', 'gh_stand_in.ps1', 'claude-agent-acp.cmd', 'stand_in_proof_acp.ps1', 'wt_settings.json', 'mouse.vim', 'right_edge.ps1') {
    Copy-Item -LiteralPath (Join-Path $here $name) -Destination (Join-Path $bin $name) -Force
}
# The stand-in of npm's npx has a folder of its own: it is on the PATH only of a proof that says {{PATHNPX}}, because a proof of what happens where no npx is there (11) must not find it.
$binNpx = Join-Path $bin 'npx'
New-Item -ItemType Directory -Force -Path $binNpx | Out-Null
Copy-Item -LiteralPath (Join-Path (Join-Path $here 'npx') 'npx.cmd') -Destination (Join-Path $binNpx 'npx.cmd') -Force
$source = Join-Path $here 'claude_screen.rs'
$screen = Join-Path $bin 'claude.exe'
if (-not (Test-Path -LiteralPath $screen) -or (Get-Item -LiteralPath $screen).LastWriteTime -lt (Get-Item -LiteralPath $source).LastWriteTime) {
    $rustc = Get-Command rustc.exe -ErrorAction SilentlyContinue | Select-Object -First 1
    if (-not $rustc) { Fail 'rustc is not on the PATH: it compiles claude_screen.rs into the stand-in of the agent''s own screen' }
    $made = & $rustc.Source --edition 2021 -O -o $screen $source 2>&1 | Out-String
    if (-not (Test-Path -LiteralPath $screen)) { Fail "rustc did not make $screen : $made" }
}

# ---- the app's PATH, as tools\scene.ps1 makes it, with the stand-ins in it ----------------------------------------------------------------------------------

$system = $env:SystemRoot
$exeDir = Split-Path -Parent $Exe
$git = Get-Command git.exe -ErrorAction SilentlyContinue | Select-Object -First 1
$gitDir = if ($git) { Split-Path -Parent $git.Source } else { '' }
$path = @("$system\System32", $system, "$system\System32\Wbem", "$system\System32\WindowsPowerShell\v1.0", $exeDir, $bin)
if ($gitDir) { $path += $gitDir }
$pathText = $path -join ';'
$pathNpx = @()
foreach ($dir in $path) { if ($dir -eq $bin) { $pathNpx += $binNpx }; $pathNpx += $dir }
$pathNpxText = $pathNpx -join ';'

# ---- the proofs --------------------------------------------------------------------------------------------------------------------------------------------------

$names = @()
if ($Proof) {
    $names = @($Proof)
} else {
    $names = @(Get-ChildItem -LiteralPath $here -Filter '*.txt' -File | Where-Object { $_.Name -match '^\d\d_' } | Sort-Object Name | ForEach-Object { $_.BaseName })
}
if ($names.Count -eq 0) { Fail 'no proof to run' }

function Read-Utf8([string]$file) { return [System.IO.File]::ReadAllText($file, (New-Object System.Text.UTF8Encoding $false)) }

function Run-One([string]$name) {
    $file = Join-Path $here ($name + '.txt')
    if (-not (Test-Path -LiteralPath $file -PathType Leaf)) { Fail "no such proof: $file" }
    $tag = "proof_$name"
    $work = Join-Path $OutRoot $tag
    New-Item -ItemType Directory -Force -Path $work | Out-Null
    $checks = New-Object System.Collections.Generic.List[object]
    $notes = New-Object System.Collections.Generic.List[object]
    $verdict = New-Object System.Collections.Generic.List[string]
    function Say([string]$text) { Write-Host $text; $verdict.Add($text) }
    $lines = New-Object System.Collections.Generic.List[string]
    foreach ($line in (Get-Content -LiteralPath $file -Encoding UTF8)) {
        if ($line -match '^#\?\s+(has|hasnt|match|nomatch|count|seq|gaps|nogaps|exists|same)\s+(\S+)\s*(.*)$') {
            $one = @{ kind = $Matches[1]; file = $Matches[2]; text = $Matches[3]; line = $line.Trim() }
            if ($one.kind -eq 'gaps') { $notes.Add($one) } else { $checks.Add($one) }
        }
        $line = $line.Replace('{{PROOFBIN}}', $bin).Replace('{{EXEDIR}}', $exeDir).Replace('{{GITDIR}}', $gitDir).Replace('{{SYSTEM}}', $system).Replace('{{PATHNPX}}', $pathNpxText).Replace('{{PATH}}', $pathText)
        $lines.Add($line)
    }
    $script = Join-Path $work 'script.txt'
    [System.IO.File]::WriteAllText($script, (($lines -join "`n") + "`n"), (New-Object System.Text.UTF8Encoding $false))
    $results = Join-Path $OutRoot "scene_$tag"
    $sceneExit = 0
    if ($Check) {
        if (-not (Test-Path -LiteralPath $results -PathType Container)) { Fail "-Check: there is no run to read, $results" }
        Write-Host "proof ${name}: -Check, the run of $results is read again, nothing is started"
    } else {
        # What the tool says on its error stream is a word to be read here and not a reason to stop.
        $before = $ErrorActionPreference
        $ErrorActionPreference = 'Continue'
        $said = & powershell.exe -NoProfile -ExecutionPolicy Bypass -File $sceneTool -Exe $Exe -Script $script -Tag $tag -OutRoot $OutRoot -TimeoutSec $TimeoutSec 2>&1 | Out-String
        $sceneExit = $LASTEXITCODE
        $ErrorActionPreference = $before
        Write-Host ($said.TrimEnd())
    }
    $passed = 0
    $failed = 0
    foreach ($check in $checks) {
        $target = Join-Path $results $check.file
        # A picture's name has the window's scale in it (2_side_open@1x.png), which only the run knows: `exists` takes a `*` for it.
        $have = if ($check.kind -eq 'exists' -or $check.kind -eq 'nogaps') { @(Get-ChildItem -Path $target -File -ErrorAction SilentlyContinue).Count -gt 0 } else { Test-Path -LiteralPath $target -PathType Leaf }
        $body = if ($have -and $check.kind -ne 'exists' -and $check.kind -ne 'nogaps') { Read-Utf8 $target } else { '' }
        $ok = $false
        switch ($check.kind) {
            'exists' { $ok = $have }
            'has' { $ok = $have -and $body.Contains($check.text) }
            'hasnt' { $ok = $have -and -not $body.Contains($check.text) }
            'match' { $ok = $have -and [regex]::IsMatch($body, $check.text, 'Multiline') }
            'nomatch' { $ok = $have -and -not [regex]::IsMatch($body, $check.text, 'Multiline') }
            'same' {
                $other = Join-Path $results $check.text.Trim()
                $ok = $have -and (Test-Path -LiteralPath $other -PathType Leaf) -and ($body -ceq (Read-Utf8 $other))
            }
            'seq' {
                if ($have) {
                    $numbers = @([regex]::Matches($body, $check.text, 'Multiline') | ForEach-Object { if ($_.Groups.Count -gt 1) { $_.Groups[1].Value } else { $_.Value } })
                    $ok = $numbers.Count -ge 2
                    for ($i = 1; $ok -and $i -lt $numbers.Count; $i++) { if ([int]$numbers[$i] -ne [int]$numbers[$i - 1] + 1) { $ok = $false } }
                }
            }
            'count' {
                if ($check.text -match '^(\d+)\s+(.*)$') { $ok = $have -and ([regex]::Matches($body, $Matches[2], 'Multiline').Count -eq [int]$Matches[1]) }
            }
            'nogaps' {
                if ($have -and $check.text -match '^(\d+)\s+(\d+)\s+(.*)$') {
                    $low = [int]$Matches[1]; $high = [int]$Matches[2]; $pattern = $Matches[3]
                    $seen = New-Object 'System.Collections.Generic.HashSet[int]'
                    foreach ($page in @(Get-ChildItem -Path $target -File -ErrorAction SilentlyContinue)) {
                        foreach ($hit in [regex]::Matches((Read-Utf8 $page.FullName), $pattern, 'Multiline')) {
                            $word = if ($hit.Groups.Count -gt 1) { $hit.Groups[1].Value } else { $hit.Value }
                            $number = 0
                            if ([int]::TryParse($word, [ref]$number)) { [void]$seen.Add($number) }
                        }
                    }
                    $ok = @($low..$high | Where-Object { -not $seen.Contains($_) }).Count -eq 0
                }
            }
        }
        if ($ok) { $passed++ ; Say ('  PASS  ' + $check.line) } else { $failed++ ; Say ('  FAIL  ' + $check.line + $(if ($have) { '' } else { '   (the run wrote no such file)' })) }
    }
    # A step that names a control that is not there is skipped by the app, with a line on its error stream (`cursio: there is no control called "NAME"`), and the scene
    # still ends well: a proof whose premise is a step that hit nothing would pass on what is left. Such a line is a check of its own, and only then is it counted.
    $errFile = Join-Path $results 'stderr.txt'
    if (Test-Path -LiteralPath $errFile -PathType Leaf) {
        $dead = @((Read-Utf8 $errFile) -split "`r?`n" | Where-Object { $_ -match '^cursio: there is no control called ' })
        if ($dead.Count -gt 0) {
            $checks.Add(@{ kind = 'dead'; file = 'stderr.txt'; text = ''; line = '#? no dead step stderr.txt' })
            $failed++
            Say ('  FAIL  #? no dead step: stderr.txt has {0} line(s) that say a step of the script hit no control, the first is: {1}' -f $dead.Count, $dead[0])
        }
    }
    # A `gaps` line is a measurement and never a check: it says how many numbers of LOW..HIGH are on none of the pages (the files that the name matches), and which.
    foreach ($note in $notes) {
        $found = @(Get-ChildItem -Path (Join-Path $results $note.file) -File -ErrorAction SilentlyContinue)
        $parsed = $note.text -match '^(\d+)\s+(\d+)\s+(.*)$'
        if ($found.Count -eq 0 -or -not $parsed) { Say ('  NOTE  ' + $note.line + '   (no such pages)'); continue }
        $low = [int]$Matches[1]; $high = [int]$Matches[2]; $pattern = $Matches[3]
        $seen = New-Object 'System.Collections.Generic.HashSet[int]'
        foreach ($page in $found) {
            foreach ($hit in [regex]::Matches((Read-Utf8 $page.FullName), $pattern, 'Multiline')) {
                $word = if ($hit.Groups.Count -gt 1) { $hit.Groups[1].Value } else { $hit.Value }
                $number = 0
                if ([int]::TryParse($word, [ref]$number)) { [void]$seen.Add($number) }
            }
        }
        $missing = @($low..$high | Where-Object { -not $seen.Contains($_) })
        Say ('  NOTE  {0}: {1} pages, {2} of {3} numbers are on no page{4}' -f $note.file, $found.Count, $missing.Count, ($high - $low + 1), $(if ($missing.Count) { ' (' + ($missing -join ', ') + ')' } else { '' }))
    }
    $good = ($sceneExit -eq 0) -and ($failed -eq 0)
    Say ("PROOF {0}: {1} checks, {2} passed, {3} failed, scene exit {4}{5}" -f $name, $checks.Count, $passed, $failed, $sceneExit, $(if ($good) { '  -> GREEN' } else { '  -> RED' }))
    # What was said above is kept with the run's own files, so that the pictures and texts of a run and the verdict on them are in one folder.
    if (Test-Path -LiteralPath $results -PathType Container) { [System.IO.File]::WriteAllText((Join-Path $results 'proof_result.txt'), (($verdict -join "`n") + "`n"), (New-Object System.Text.UTF8Encoding $false)) }
    return $good
}

$allGood = $true
foreach ($name in $names) {
    if (-not (Run-One $name)) { $allGood = $false }
}
if ($allGood) { exit 0 } else { exit 1 }
