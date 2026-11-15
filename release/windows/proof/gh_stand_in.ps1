# The GitHub CLI of the proofs (see run.ps1), behind gh.cmd: a stand-in for `gh`, that Cursio finds on the PATH as it finds the real one (by its bare name and the
# endings of PATHEXT) and runs with the words it would give `gh`. It is no GitHub: it reaches no network and no sign-in, and answers from a small state that it keeps in
# a file, so that a pull request that was made is there to be seen, and a merge is a merge. Every call is one line of gh_calls.txt, with the words it was given, the
# folder it was run in and, for a call that has a body on its standard input, the body.
#
# Where it keeps things: the folder named by the variable PROOF_LOG (run.ps1 sets it to the folder of the run's results), else a folder under the system's temporary one.
#   gh_calls.txt   one line for each call
#   gh_state.json  the pull request that was made (number, title, draft, branch, base, whether it is merged) and how many times it was looked at
#
# What it answers
#   --version                          a version
#   auth status                        signed in (exit 0)
#   pr view --json FIELDS              no pull request for the branch until `pr create` was run (what gh says then, on its error stream, and exit 1); then the
#                                      pull request as JSON, with three checks: `build` passed, `deploy` a service's status that is passing, and `lint`, which is still
#                                      running the first time the pull request is looked at and has passed from the second
#   pr view TARGET --json FIELDS       an item that somebody wrote (a pull request of the project's own GitHub): number, title, body, url, labels, state
#   pr create --title=T --body-file=-  the pull request of the branch, with its body read from the standard input; its address is the last line (exit 0)
#   pr merge N --squash [...]          the pull request is merged (exit 0)
#   anything else                      nothing, exit 0
$ErrorActionPreference = 'Stop'
$utf8 = New-Object System.Text.UTF8Encoding $false
$logDir = $env:PROOF_LOG
if (-not $logDir) { $logDir = Join-Path ([System.IO.Path]::GetTempPath()) 'proof_stand_in' }
New-Item -ItemType Directory -Force -Path $logDir | Out-Null
$statePath = Join-Path $logDir 'gh_state.json'
$words = @($args)
$here = (Get-Location).Path

function Log([string]$what) { [System.IO.File]::AppendAllText((Join-Path $logDir 'gh_calls.txt'), $what + "`n", $utf8) }

function State-Read() {
    if (-not (Test-Path -LiteralPath $statePath)) { return $null }
    return [System.IO.File]::ReadAllText($statePath, $utf8) | ConvertFrom-Json
}

function State-Write($state) { [System.IO.File]::WriteAllText($statePath, ($state | ConvertTo-Json -Depth 6 -Compress), $utf8) }

# The text of git in the folder this was run in, or nothing when git cannot say.
function Ask-Git([string[]]$more) {
    try { $said = & git @more 2>$null; if ($LASTEXITCODE -eq 0) { return (($said | Out-String).Trim()) } } catch { }
    return ''
}

function Fail([string]$text) { [Console]::Error.WriteLine($text); exit 1 }

$head = if ($words.Count -ge 1) { $words[0] } else { '' }
$verb = if ($words.Count -ge 2) { $words[1] } else { '' }
$line = ($words -join ' ') + '  [in ' + $here + ']'

if ($words.Count -ge 1 -and $words[0] -eq '--version') { Log $line; Write-Output 'gh version 2.99.0 (stand-in)'; exit 0 }

if ($head -eq 'auth') { Log $line; Write-Output 'github.com'; Write-Output '  Logged in to github.com account stand-in (keyring)'; exit 0 }

if ($head -eq 'pr' -and $verb -eq 'create') {
    $body = [Console]::In.ReadToEnd()
    $title = ''
    $base = 'main'
    $draft = $false
    foreach ($word in $words) {
        if ($word -like '--title=*') { $title = $word.Substring(8) }
        if ($word -like '--base=*') { $base = $word.Substring(7) }
        if ($word -eq '--draft') { $draft = $true }
    }
    Log ($line + "  title=[$title] draft=$draft base=$base")
    Log ('  body of that call: [' + $body.Replace("`r", '').Replace("`n", ' / ') + ']')
    # The branch and its commit are read once, here: a call costs a second or more on a PC with a scanner, and every look at the pull request is one.
    $branch = Ask-Git @('branch', '--show-current')
    if (-not $branch) { $branch = 'main' }
    $sha = Ask-Git @('rev-parse', 'HEAD')
    State-Write @{ number = 7; title = $title; body = $body; draft = $draft; branch = $branch; sha = $sha; base = $base; merged = $false; views = 0 }
    Write-Output 'Creating pull request for the branch into the base branch in stand-in/sample'
    Write-Output ''
    Write-Output 'https://github.com/stand-in/sample/pull/7'
    exit 0
}

if ($head -eq 'pr' -and $verb -eq 'merge') {
    Log $line
    $state = State-Read
    if ($null -eq $state) { Fail 'no pull requests found' }
    $state.merged = $true
    State-Write $state
    Write-Output 'Squashed and merged pull request #7'
    exit 0
}

if ($head -eq 'pr' -and $verb -eq 'view') {
    Log $line
    # `pr view TARGET --json ...`: an item that somebody wrote, named by its number or its address.
    $target = ''
    if ($words.Count -ge 3 -and $words[2] -notlike '--*') { $target = $words[2] }
    if ($target) {
        $number = if ($target -match '(\d+)\s*$') { [int]$Matches[1] } else { 12 }
        $item = [ordered]@{ number = $number; title = "A change that somebody wrote (#$number)"; body = 'What it says, in its own words.'; url = "https://github.com/stand-in/sample/pull/$number"; labels = @(@{ name = 'stand-in' }); state = 'OPEN' }
        Write-Output ($item | ConvertTo-Json -Depth 5 -Compress)
        exit 0
    }
    $state = State-Read
    if ($null -eq $state) { Fail 'no pull requests found for branch "the one that is checked out"' }
    $state.views = [int]$state.views + 1
    State-Write $state
    $lint = if ([int]$state.views -le 1) { @{ status = 'IN_PROGRESS'; conclusion = ''; completedAt = '' } } else { @{ status = 'COMPLETED'; conclusion = 'SUCCESS'; completedAt = '2026-11-15T08:03:00Z' } }
    $checks = @(
        [ordered]@{ __typename = 'CheckRun'; name = 'build'; status = 'COMPLETED'; conclusion = 'SUCCESS'; detailsUrl = 'https://github.com/stand-in/sample/actions/runs/1'; workflowName = 'CI'; startedAt = '2026-11-15T08:00:00Z'; completedAt = '2026-11-15T08:02:00Z' },
        [ordered]@{ __typename = 'CheckRun'; name = 'lint'; status = $lint.status; conclusion = $lint.conclusion; detailsUrl = 'https://github.com/stand-in/sample/actions/runs/2'; workflowName = 'CI'; startedAt = '2026-11-15T08:00:00Z'; completedAt = $lint.completedAt },
        [ordered]@{ __typename = 'StatusContext'; context = 'deploy/preview'; state = 'SUCCESS'; targetUrl = 'https://example.invalid/preview' }
    )
    $pr = [ordered]@{
        number = 7; state = $(if ($state.merged) { 'MERGED' } else { 'OPEN' }); url = 'https://github.com/stand-in/sample/pull/7'; title = $state.title
        isDraft = [bool]$state.draft; mergeable = 'MERGEABLE'; reviewDecision = ''; statusCheckRollup = $checks
        headRefName = $state.branch; headRefOid = [string]$state.sha; baseRefName = $state.base
    }
    Write-Output ($pr | ConvertTo-Json -Depth 6 -Compress)
    exit 0
}

Log $line
exit 0
