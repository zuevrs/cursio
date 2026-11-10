# A second stand-in for an agent, for the scenes of a Thread (see SCENES.md), beside stand_in_agent.ps1: it also shows a tool call. It is no agent: it speaks just
# enough of the Agent Client Protocol (one JSON message to a line, on its standard input and output) to start a session and to answer each message from a fixed script. It
# reads no file of the project, runs no program and reaches no network, so a scene never starts a real agent, a model or a sign-in.
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File stand_in_acp.ps1
#
# What it answers:
#   initialize       who it is, and that no sign-in is wanted
#   session/new      a session named standin-1
#   session/prompt   the message said back, in a chunk of the answer; a tool call (a read of README.md), begun and then finished with its words; a second chunk of the
#                    answer; and the end of the turn (end_turn). A message with the word "slow" in it is answered by one chunk for each moment until the turn is cancelled
#                    (session/cancel), and that turn ends as cancelled. A message with the word "long" is answered by sixty numbered lines. A message with the word
#                    "ask" is answered by a question (session/request_permission: Allow once, or Reject), and the turn goes on with the one that is chosen.
#   session/cancel   ends the turn that goes on, as cancelled; with none going on it is nothing
#   anything else    an error, when it was a request, so that a Thread that asks for more is told that it is not here
$ErrorActionPreference = 'Stop'
$utf8 = New-Object System.Text.UTF8Encoding $false
[Console]::OutputEncoding = $utf8
# The messages are read as UTF-8 from the pipe itself, and a read goes on in the background while a turn is answered, so that a cancel is heard while it goes on.
$script:reader = New-Object System.IO.StreamReader([Console]::OpenStandardInput(), $utf8)
$script:pending = $null
# Lines that came in the middle of a turn and are not a cancel: they are answered after it.
$script:later = New-Object System.Collections.Generic.Queue[string]

function Send($message) {
    [Console]::Out.WriteLine(($message | ConvertTo-Json -Depth 10 -Compress))
    [Console]::Out.Flush()
}

# The next line, within $waitMs: @{ line = text } for one, @{ line = $null } when the input has ended, nothing when none came in time.
function Next-Line([int]$waitMs) {
    if ($null -eq $script:pending) { $script:pending = $script:reader.ReadLineAsync() }
    if (-not $script:pending.Wait($waitMs)) { return $null }
    $text = $script:pending.Result
    $script:pending = $null
    return @{ line = $text }
}

function Update($session, $update) {
    Send @{ jsonrpc = '2.0'; method = 'session/update'; params = @{ sessionId = $session; update = $update } }
}

function Say($session, $text) {
    Update $session @{ sessionUpdate = 'agent_message_chunk'; content = @{ type = 'text'; text = $text } }
}

function Finish($id, $reason) {
    Send @{ jsonrpc = '2.0'; id = $id; result = @{ stopReason = $reason } }
}

function Answer-Prompt($got) {
    $session = $got.params.sessionId
    $said = (@($got.params.prompt) | ForEach-Object { $_.text }) -join ' '
    if ($said -match 'slow') {
        for ($n = 1; $n -le 200; $n++) {
            Say $session "Chunk $n of a slow answer. "
            $next = Next-Line 300
            if ($null -eq $next) { continue }
            if ($null -eq $next.line) { return }
            if ($next.line -match '"method"\s*:\s*"session/cancel"') { Finish $got.id 'cancelled'; return }
            $script:later.Enqueue($next.line)
        }
        Finish $got.id 'end_turn'
        return
    }
    if ($said -match 'long') {
        $lines = 1..60 | ForEach-Object { "Line $_ of a long answer from the stand-in agent." }
        Say $session ($lines -join "`n")
        Finish $got.id 'end_turn'
        return
    }
    if ($said -match '\bask\b') {
        Say $session 'I have to ask first.'
        $asked = 9001
        Send @{ jsonrpc = '2.0'; id = $asked; method = 'session/request_permission'; params = @{ sessionId = $session; toolCall = @{ toolCallId = 'standin-tool-2'; title = 'Run a command'; kind = 'execute'; status = 'pending'; rawInput = @{ command = 'echo stand-in' } }; options = @(@{ optionId = 'allow-once'; name = 'Allow once'; kind = 'allow_once' }, @{ optionId = 'reject-once'; name = 'Reject'; kind = 'reject_once' }) } }
        $reply = $null
        while ($null -eq $reply) {
            $next = Next-Line 300
            if ($null -eq $next) { continue }
            if ($null -eq $next.line) { return }
            if ($next.line -match '"method"\s*:\s*"session/cancel"') { Finish $got.id 'cancelled'; return }
            try { $heard = $next.line | ConvertFrom-Json } catch { continue }
            if ($null -eq $heard.method -and $heard.id -eq $asked) { $reply = $heard; continue }
            $script:later.Enqueue($next.line)
        }
        $outcome = $reply.result.outcome
        if ($outcome.outcome -eq 'selected') { Say $session ("`n`nYou chose: " + $outcome.optionId + '.') } else { Say $session "`n`nNothing was chosen." }
        Finish $got.id 'end_turn'
        return
    }
    Say $session "You said: $said"
    Update $session @{ sessionUpdate = 'tool_call'; toolCallId = 'standin-tool-1'; title = 'Read README.md'; kind = 'read'; status = 'in_progress'; rawInput = @{ path = 'README.md' }; locations = @(@{ path = 'README.md' }) }
    Update $session @{ sessionUpdate = 'tool_call_update'; toolCallId = 'standin-tool-1'; status = 'completed'; content = @(@{ type = 'content'; content = @{ type = 'text'; text = 'The stand-in read nothing: this is its answer to a read.' } }) }
    Say $session "`n`nThe tool call above is the stand-in's. This is the end of the turn."
    Finish $got.id 'end_turn'
}

while ($true) {
    if ($script:later.Count -gt 0) {
        $line = $script:later.Dequeue()
    } else {
        $next = Next-Line 1000
        if ($null -eq $next) { continue }
        if ($null -eq $next.line) { break }
        $line = $next.line
    }
    if (-not $line.Trim()) { continue }
    try { $got = $line | ConvertFrom-Json } catch { continue }
    # A message with no method is an answer to a request of ours, and this makes none.
    if ($null -eq $got.method) { continue }
    switch ($got.method) {
        'initialize' {
            Send @{ jsonrpc = '2.0'; id = $got.id; result = @{ protocolVersion = 1; agentInfo = @{ name = 'standin'; title = 'Stand-in Agent'; version = '1.0' }; agentCapabilities = @{ promptCapabilities = @{ image = $false; audio = $false; embeddedContext = $false } }; authMethods = @() } }
        }
        'session/new' {
            Send @{ jsonrpc = '2.0'; id = $got.id; result = @{ sessionId = 'standin-1' } }
        }
        'session/prompt' {
            Answer-Prompt $got
        }
        'session/cancel' {
        }
        default {
            if ($null -ne $got.id) { Send @{ jsonrpc = '2.0'; id = $got.id; error = @{ code = -32601; message = 'the stand-in agent has no such method' } } }
        }
    }
}
