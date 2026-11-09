# A stand-in for an agent, for the scenes of a Thread (see SCENES.md). It is no agent: it speaks just enough of the Agent Client Protocol
# (one JSON message to a line, on its standard input and output) to start a session and to answer each message with a fixed sentence.
# It reads no file, runs no program and reaches no network, so a scene never starts a real agent.
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File stand_in_agent.ps1
#
# What it answers: `initialize` and `session/new` (a session named standin-1), `session/prompt` (the message said back, in one chunk, and
# the end of the turn), and an error for any other request, so that a Thread that asks for more is told that it is not here.
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = New-Object System.Text.UTF8Encoding $false

function Send($message) {
    [Console]::Out.WriteLine(($message | ConvertTo-Json -Depth 8 -Compress))
    [Console]::Out.Flush()
}

while ($null -ne ($line = [Console]::In.ReadLine())) {
    if (-not $line.Trim()) { continue }
    try { $got = $line | ConvertFrom-Json } catch { continue }
    # A message with no method is an answer to a request of ours, and this makes none.
    if ($null -eq $got.method) { continue }
    switch ($got.method) {
        'initialize' {
            Send @{ jsonrpc = '2.0'; id = $got.id; result = @{ protocolVersion = 1; agentInfo = @{ name = 'standin'; title = 'Stand-in Agent'; version = '1.0' } } }
        }
        'session/new' {
            Send @{ jsonrpc = '2.0'; id = $got.id; result = @{ sessionId = 'standin-1' } }
        }
        'session/prompt' {
            $said = (@($got.params.prompt) | ForEach-Object { $_.text }) -join ' '
            $chunk = @{ sessionUpdate = 'agent_message_chunk'; content = @{ type = 'text'; text = "You said: $said" } }
            Send @{ jsonrpc = '2.0'; method = 'session/update'; params = @{ sessionId = $got.params.sessionId; update = $chunk } }
            Send @{ jsonrpc = '2.0'; id = $got.id; result = @{ stopReason = 'end_turn' } }
        }
        default {
            if ($null -ne $got.id) { Send @{ jsonrpc = '2.0'; id = $got.id; error = @{ code = -32601; message = 'the stand-in agent has no such method' } } }
        }
    }
}
