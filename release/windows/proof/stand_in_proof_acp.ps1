# The agent of the proofs (see run.ps1): a stand-in for an ACP agent that can do what the Thread's own doors need and the scene stand-in of
# scenes\stand_in_acp.ps1 cannot: fork a session (Ask on the side), go back to a session and tell it again (the switch between a Thread and the agent's own
# screen), change a setting of a session (the side asks for the mode that only reads) and edit files (the turn that Undo All takes back). It is no agent: it
# reads no model, runs no program of the project and reaches no network or sign-in. It keeps what was said in a session in a file of its own, so that a second
# process of it (the Thread that comes back, the fork) hears the same history, and writes one line for each request it gets to a log.
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File stand_in_proof_acp.ps1
#
# Where it keeps things: the folder named by the variable PROOF_LOG (run.ps1 sets it to the folder of the run's results, so the files come back with the
# pictures), else a folder under the system's temporary one.
#   acp_log.txt          one line for each request: process id, method, session, and the detail that a proof reads
#   sessions\ID.json     the session's folder, its mode and the turns that were said in it
#
# What it answers
#   initialize                 who it is; that it can go back to a session (loadSession) and fork one (sessionCapabilities.fork)
#   session/new                a session, standin-1 (standin-2 ... when that one is taken), in the folder it was asked for
#   session/load               the turns of that session told again, as a real agent tells them (user_message_chunk, agent_message_chunk); an error when it has none
#   session/fork               a new session with the turns of the first, and the settings that a Claude-like agent has: a mode, `default` or `plan`
#   session/set_config_option  the mode of the session, kept (and an error for a value that is not one of its two)
#   session/prompt             what is said back, by what the message asks:
#                                the word "edit"   it asks the window's leave (session/request_permission, Allow once or Reject) and, when it has it, changes README.md,
#                                                  src\lib.rs and makes docs\made_by_agent.txt in the folder of the session, and shows a tool call of kind edit with a
#                                                  diff for each; in the mode `plan` it asks nothing, changes nothing and says so
#                                "show FILE"       in one line: the file's length, how many carriage returns and lines it has and its last line (`README.md length=57 cr=0 lines=4
#                                                  last=[...]`), or that it is not there
#                                anything else     "You said: ..." and, for a session that is a fork, that it is
$ErrorActionPreference = 'Stop'
$utf8 = New-Object System.Text.UTF8Encoding $false
[Console]::OutputEncoding = $utf8
$reader = New-Object System.IO.StreamReader([Console]::OpenStandardInput(), $utf8)

$logDir = $env:PROOF_LOG
if (-not $logDir) { $logDir = Join-Path ([System.IO.Path]::GetTempPath()) 'proof_stand_in' }
$sessionsDir = Join-Path $logDir 'sessions'
New-Item -ItemType Directory -Force -Path $sessionsDir | Out-Null
$logFile = Join-Path $logDir 'acp_log.txt'

function Log([string]$method, [string]$session, [string]$detail) {
    $line = '{0} {1} {2} {3}' -f $PID, $method, $session, $detail
    # The fork and the Thread are two processes that write here: each line is one append that opens and closes the file.
    [System.IO.File]::AppendAllText($logFile, $line + "`n", $utf8)
}

function Send($message) {
    [Console]::Out.WriteLine(($message | ConvertTo-Json -Depth 12 -Compress))
    [Console]::Out.Flush()
}

function Update($session, $update) {
    Send @{ jsonrpc = '2.0'; method = 'session/update'; params = @{ sessionId = $session; update = $update } }
}

function Say($session, $text) {
    Update $session @{ sessionUpdate = 'agent_message_chunk'; content = @{ type = 'text'; text = $text } }
}

function Reply($id, $result) { Send @{ jsonrpc = '2.0'; id = $id; result = $result } }

function Refuse($id, $code, $words) { Send @{ jsonrpc = '2.0'; id = $id; error = @{ code = $code; message = $words } } }

# ---- what a session keeps ------------------------------------------------------------------------------------------------------------------------------

function Session-Path([string]$id) { Join-Path $sessionsDir ($id + '.json') }

function Session-Read([string]$id) {
    $path = Session-Path $id
    if (-not (Test-Path -LiteralPath $path)) { return $null }
    return [System.IO.File]::ReadAllText($path, $utf8) | ConvertFrom-Json
}

function Session-Write([string]$id, $folder, [string]$mode, $turns, [string]$forkOf) {
    $keep = @{ id = $id; folder = $folder; mode = $mode; forkOf = $forkOf; turns = @($turns) }
    [System.IO.File]::WriteAllText((Session-Path $id), ($keep | ConvertTo-Json -Depth 8 -Compress), $utf8)
}

# What Claude Code does with a session: it files it with the first message, as one line of a file named for the session, in the folder that it keeps for the project (the
# project's path with every character that is not a letter or a digit made a dash), under its own home (CLAUDE_CONFIG_DIR, else .claude in the person's profile; in a proof
# that is the scratch world's). The window goes back from the agent's own screen to a Thread of a session only when the agent HAS written it, so a stand-in that wants to be
# gone back to writes it too: the line has the folder, and what the person said.
function Claude-File([string]$id, [string]$folder, [string]$asked) {
    $claudeHome = $env:CLAUDE_CONFIG_DIR
    if (-not $claudeHome) { $claudeHome = Join-Path $env:USERPROFILE '.claude' }
    $project = [regex]::Replace($folder, '[^A-Za-z0-9]', '-')
    $dir = Join-Path (Join-Path $claudeHome 'projects') $project
    New-Item -ItemType Directory -Force -Path $dir | Out-Null
    $line = @{ type = 'user'; cwd = $folder; sessionId = $id; message = @{ role = 'user'; content = $asked } } | ConvertTo-Json -Compress -Depth 5
    [System.IO.File]::AppendAllText((Join-Path $dir ($id + '.jsonl')), $line + "`n", $utf8)
}

function Free-Id([string]$base) {
    $n = 1
    while (Test-Path -LiteralPath (Session-Path ("$base-$n"))) { $n++ }
    return "$base-$n"
}

# The settings of a Claude-like agent that a fork answers with: one `mode`, which is `default` or `plan`.
function Mode-Options([string]$current) {
    return @(@{
        id = 'mode'; name = 'Mode'; category = 'mode'; type = 'select'; currentValue = $current
        options = @(
            @{ value = 'default'; name = 'Default'; description = 'Prompts for approval' },
            @{ value = 'plan'; name = 'Plan'; description = 'Planning mode, no actual tool execution' }
        )
    })
}

# ---- the turn --------------------------------------------------------------------------------------------------------------------------------------------

function Write-File([string]$path, [string]$text) {
    $folder = Split-Path -Parent $path
    if ($folder -and -not (Test-Path -LiteralPath $folder)) { New-Item -ItemType Directory -Force -Path $folder | Out-Null }
    [System.IO.File]::WriteAllText($path, $text, $utf8)
}

function Read-File([string]$path) {
    if (-not (Test-Path -LiteralPath $path -PathType Leaf)) { return $null }
    return [System.IO.File]::ReadAllText($path, $utf8)
}

# One edit that the turn makes, shown as the tool call of an agent that edited: begun, then finished with the diff of the file.
function Edit-File($session, [string]$folder, [string]$relative, [string]$tool, [scriptblock]$change) {
    $path = Join-Path $folder $relative
    $old = Read-File $path
    $before = if ($null -eq $old) { '' } else { $old }
    $new = & $change $before
    Write-File $path $new
    Update $session @{ sessionUpdate = 'tool_call'; toolCallId = $tool; title = "Edit $relative"; kind = 'edit'; status = 'in_progress'; rawInput = @{ path = $path }; locations = @(@{ path = $path }) }
    Update $session @{ sessionUpdate = 'tool_call_update'; toolCallId = $tool; status = 'completed'; content = @(@{ type = 'diff'; path = $path; oldText = $before; newText = $new }) }
    Log 'edit' $session ("{0} {1} bytes -> {2} bytes" -f $relative, $before.Length, $new.Length)
}

# The leave of the window for the turn's edits, asked as an agent in its default mode asks it (session/request_permission): true when "Allow once" is chosen. The answer is the next
# message that has no method and the id of the ask; whatever else comes in meanwhile is let go. The window makes the snapshot of a turn's start while this ask waits (it goes to the agent
# at once, and only the agent's first ask for a tool is held for the snapshot), so an agent that edited with no ask would change the files before the snapshot was made.
$script:asked = 9000
function Ask-Leave($session) {
    $script:asked++
    $id = $script:asked
    Send @{ jsonrpc = '2.0'; id = $id; method = 'session/request_permission'; params = @{ sessionId = $session; toolCall = @{ toolCallId = "standin-leave-$id"; title = 'Edit README.md, src\lib.rs and docs\made_by_agent.txt'; kind = 'edit'; status = 'pending'; rawInput = @{ files = @('README.md', 'src\lib.rs', 'docs\made_by_agent.txt') } }; options = @(@{ optionId = 'allow-once'; name = 'Allow once'; kind = 'allow_once' }, @{ optionId = 'reject-once'; name = 'Reject'; kind = 'reject_once' }) } }
    Log 'permission' $session "asked id=$id"
    while ($true) {
        $line = $reader.ReadLine()
        if ($null -eq $line) { return $false }
        if (-not $line.Trim()) { continue }
        try { $heard = $line | ConvertFrom-Json } catch { continue }
        if ($null -eq $heard.method -and $heard.id -eq $id) {
            $chosen = if ($heard.result.outcome.outcome -eq 'selected') { [string]$heard.result.outcome.optionId } else { 'none' }
            Log 'permission' $session "answered id=$id chosen=$chosen"
            return ($chosen -eq 'allow-once')
        }
    }
}

function Answer-Prompt($got, $kept) {
    $session = $got.params.sessionId
    $said = (@($got.params.prompt) | ForEach-Object { $_.text }) -join ' '
    $folder = $kept.folder
    $words = ''
    if ($said -match '\bedit\b') {
        if ($kept.mode -eq 'plan') {
            $words = 'I am in plan mode: I change nothing here.'
            Say $session $words
        } else {
            Say $session "I will change three files.`n`n"
            # The turn's number in the session, so that a script that waits for the end of one edit turn is not answered by the end of an earlier one.
            $turn = @($kept.turns).Count + 1
            if (Ask-Leave $session) {
                Edit-File $session $folder 'README.md' 'standin-edit-1' { param($text) $text + "A line the stand-in agent added in its turn.`n" }
                Edit-File $session $folder 'src\lib.rs' 'standin-edit-2' { param($text) $text.Replace('a + b', 'b + a') }
                Edit-File $session $folder 'docs\made_by_agent.txt' 'standin-edit-3' { param($text) "made by the stand-in agent`n" }
                $words = "`n`nThe three files are changed (turn $turn)."
            } else {
                $words = "`n`nI was not let to change the files (turn $turn)."
            }
            Say $session $words
        }
    } elseif ($said -match '\bshow\s+(\S+)') {
        $name = $Matches[1]
        $text = Read-File (Join-Path $folder $name)
        if ($null -eq $text) {
            $words = "$name is not there."
        } else {
            # One line, so that a script that waits for the Thread to say it finds it in one row: the file's length, how many carriage returns and lines it has, its last line.
            $cr = ([regex]::Matches($text, "`r")).Count
            $plain = $text.Replace("`r", '')
            $rows = @($plain.Split("`n") | Where-Object { $_ -ne '' })
            $last = if ($rows.Count -gt 0) { $rows[$rows.Count - 1] } else { '' }
            $words = "$name length=$($text.Length) cr=$cr lines=$($rows.Count) last=[$last]"
        }
        Say $session $words
    } else {
        $words = "You said: $said"
        if ($kept.forkOf) { $words += "`n`n(This is the side, a fork of $($kept.forkOf) in the mode $($kept.mode).)" }
        Say $session $words
    }
    Log 'prompt' $session ("mode={0} said=[{1}]" -f $kept.mode, $said.Replace("`n", ' '))
    # A fork is a copy that a side asks in and a screen never goes back to: only a session that a Thread is in is filed.
    if (-not $kept.forkOf) { Claude-File $session $folder $said }
    $turns = @($kept.turns) + @(@{ user = $said; agent = $words })
    Session-Write $session $kept.folder $kept.mode $turns $kept.forkOf
    Reply $got.id @{ stopReason = 'end_turn' }
}

# ---- the requests ----------------------------------------------------------------------------------------------------------------------------------------

while ($true) {
    $line = $reader.ReadLine()
    if ($null -eq $line) { break }
    if (-not $line.Trim()) { continue }
    try { $got = $line | ConvertFrom-Json } catch { continue }
    # A message with no method is an answer to a request of ours, and this makes none.
    if ($null -eq $got.method) { continue }
    switch ($got.method) {
        'initialize' {
            Log 'initialize' '-' ''
            Reply $got.id @{ protocolVersion = 1; agentInfo = @{ name = 'claude-agent-acp'; title = 'Claude Code'; version = '1.0' }; agentCapabilities = @{ loadSession = $true; promptCapabilities = @{ image = $false; audio = $false; embeddedContext = $false }; sessionCapabilities = @{ fork = @{} } }; authMethods = @() }
        }
        'session/new' {
            $id = Free-Id 'standin'
            $folder = [string]$got.params.cwd
            Session-Write $id $folder 'default' @() ''
            Log 'session/new' $id "cwd=$folder"
            Reply $got.id @{ sessionId = $id }
        }
        'session/load' {
            $id = [string]$got.params.sessionId
            $kept = Session-Read $id
            if ($null -eq $kept) {
                Log 'session/load' $id 'unknown'
                Refuse $got.id -32602 "no such session: $id"
            } else {
                Log 'session/load' $id ("turns={0}" -f @($kept.turns).Count)
                foreach ($turn in @($kept.turns)) {
                    Update $id @{ sessionUpdate = 'user_message_chunk'; content = @{ type = 'text'; text = [string]$turn.user } }
                    Update $id @{ sessionUpdate = 'agent_message_chunk'; content = @{ type = 'text'; text = [string]$turn.agent } }
                }
                Reply $got.id @{}
            }
        }
        'session/fork' {
            $from = [string]$got.params.sessionId
            $kept = Session-Read $from
            if ($null -eq $kept) {
                Log 'session/fork' $from 'unknown'
                Refuse $got.id -32602 "no such session: $from"
            } else {
                $id = Free-Id "$from-fork"
                Session-Write $id $kept.folder 'default' $kept.turns $from
                Log 'session/fork' $id "of=$from turns=$(@($kept.turns).Count)"
                # `@(...)`: a function that returns one thing hands it back with no array round it, and the list of settings would go out as an object.
                Reply $got.id @{ sessionId = $id; configOptions = @(Mode-Options 'default') }
            }
        }
        'session/set_config_option' {
            $id = [string]$got.params.sessionId
            $kept = Session-Read $id
            $value = [string]$got.params.value
            if ($null -eq $kept -or [string]$got.params.configId -ne 'mode' -or @('default', 'plan') -notcontains $value) {
                Log 'session/set_config_option' $id ("refused {0}={1}" -f $got.params.configId, $value)
                Refuse $got.id -32602 "Invalid $($got.params.configId): $value"
            } else {
                Session-Write $id $kept.folder $value $kept.turns $kept.forkOf
                Log 'session/set_config_option' $id "mode=$value"
                Reply $got.id @{}
            }
        }
        'session/prompt' {
            $id = [string]$got.params.sessionId
            $kept = Session-Read $id
            if ($null -eq $kept) {
                Log 'session/prompt' $id 'unknown'
                Refuse $got.id -32602 "no such session: $id"
            } else {
                Answer-Prompt $got $kept
            }
        }
        'session/cancel' { }
        default {
            Log $got.method '-' 'not here'
            if ($null -ne $got.id) { Refuse $got.id -32601 'the stand-in agent has no such method' }
        }
    }
}
