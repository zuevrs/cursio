# Recorded wires

Each `*.jsonl` file here is a real conversation between Cursio's engine and the program of one agent, written down as it went over the pipe and then scrubbed.
The tests `src/acp/tests/recorded_*.rs` play them against the engine with the player in `src/acp/tests/cassette.rs`.
So the engine is tested with the words of real agents, and not with words that somebody made up.

## The format

One JSON object a line: `{"t": 0.5, "d": "<", "line": "..."}`.

* `t` is the seconds since the start of the recording.
* `d` is the direction: `>` the engine wrote it to the agent, `<` the agent wrote it, `!` the agent's standard error, `x` the end (`exit 0`).
* `line` is the text as it went. For ACP it is one JSON-RPC message. For omp's own protocol (`omp --mode rpc`) it is one frame of omp.

## The files

| File | What it is | Agent | Recorded |
| --- | --- | --- | --- |
| `claude-0.99.0-handshake` | `initialize`, `session/new`, the commands of the agent | `@agentclientprotocol/claude-agent-acp` 0.99.0 | 2026-10-29 |
| `codex-2.3.0-handshake` | the same; Codex lists 8 models in its options and 44 pairs of a model and an effort in its old list | `@agentclientprotocol/codex-acp` 2.3.0 | 2026-10-29 |
| `omp-18.13.3-acp-handshake` | the same, for `omp acp` | omp 18.13.3 | 2026-10-29 |
| `dsh-0.0.1-handshake` | the same | `deepseek-harness-acp` 0.0.1 | 2026-10-29 |
| `pi-0.0.34-handshake-unsigned` | a `session/new` that fails: pi is not signed in | `pi-acp` 0.0.34 | 2026-10-29 |
| `dsh-0.0.1-pong` | a whole turn: "Reply with the single word PONG" | `deepseek-harness-acp` 0.0.1 | 2026-10-29 |
| `dsh-0.0.1-cancel` | a turn that runs a long command and is stopped | `deepseek-harness-acp` 0.0.1 | 2026-10-29 |
| `omp-18.13.3-rpc-pong` | a whole turn in omp's own protocol, the one Cursio uses for omp | omp 18.13.3 (`--mode rpc`) | 2026-10-29 |

A handshake file also holds the agent's `session/list` question and answer: that is what the recording tool asks, a Thread never does (the Sessions panel does), and the player leaves it out.

## The agents

Which of the agents of Cursio have a wire here, and why the others have none.
`src/acp/tests/recorded_readme.rs` reads this table, and it fails when the table and the files in this folder are not the same.

| Agent | Key | Wires | Not recorded |
| --- | --- | --- | --- |
| Claude Code | `claude` | `claude-0.99.0-handshake` | no turn yet |
| Codex | `codex` | `codex-2.3.0-handshake` | no turn yet |
| omp | `omp` | `omp-18.13.3-acp-handshake`, `omp-18.13.3-rpc-pong` | |
| pi | `pi` | `pi-0.0.34-handshake-unsigned` | signed in: that needs an account |
| Cursor Agent | `cursor` | none | its sessions are kept in a store that only it can edit, and the owner has not said yes |
| OpenCode | `opencode` | none | the same: its sessions are kept in a store that only it can edit |
| Gemini CLI | `gemini` | none | a real 0.68.0 was run once (2026-11-21: `initialize`, `session/new`, `session/list`, two turns, in a private home, with a router for the model), but not under the tap, so its answers are typed into `src/acp/tests/gemini_real_wires.rs` and no file is kept here; a turn on a model of its own needs a Google account or a key of a person |
| Grok Build | `grok` | none | run for real once (2026-11-21, a private home, no tap): its `initialize`, `session/new` and `session/list` answers and a turn that reads a file are typed from the scrubbed records into `src/acp/tests/grok_real_wire.rs`; no wire of it is kept here, and no turn with a real model was seen |
| dsh | `dsh` | `dsh-0.0.1-handshake`, `dsh-0.0.1-pong`, `dsh-0.0.1-cancel` | |
| Droid | `droid` | none | its answer to `initialize` was read once, with no sign-in, and typed into a test (`src/acp/tests/droid_dialect.rs`); nothing was recorded with the tap, and no signed-in session of it was seen |
| Hermes Agent | `hermes` | none | no wire of the real program is kept here: its handshake and three turns were looked at once and not scrubbed into a file; the capture under `src/vendors/traces/hermes/` is of a stand-in and is not a recording |
| Antigravity | `antigravity` | none | its `initialize` was answered by a real `agy acp` and nothing more was asked: no frame of it is kept here, and a turn needs a Google sign-in that only a person can give |
| Devin | `devin` | none | its handshake was read once and no wire of it is kept here, and a turn needs an account |

## Record another

1. Put `tools/wires/tap.py` in front of the agent's command. It passes everything through unchanged and writes each line, both ways, to a file:
   `python3 tools/wires/tap.py /tmp/raw/NAME.jsonl AGENT-COMMAND ARGS...`.
   The recording harness (it is outside this repository) does the same when `LIVE_TAP=FOLDER` is set.
   The tap is for recording. The product never runs it.
2. The file is RAW. It has the home folder, the folder of the work, ids, perhaps an account and the names of the models of the person. Do not commit it.
3. Scrub it, and write the result here:
   `python3 tools/wires/scrub.py RAW -o src/acp/tests/wires/NAME.jsonl`.
   `--model NAME` (said again for each) and `--provider NAME` rename the models and the providers of the person (`model-a`, `provider-a`).
   `--drop-skills` leaves the skills that the person installed out of the lists of commands.
4. Name it `AGENT-VERSION-WHAT`, as the others are, and add it to the two tables above.
5. Run `cargo test --locked --release --features offscreen acp::tests::wires_guard`. The guard fails if the file still has a home folder, an e-mail address, a key or a token, if a line is no JSON, or if the scrub would still change it.

## What the scrub does

* A home folder (`/Users/<name>`, `/home/<name>`, `C:\Users\<name>`) becomes `/Users/user`, and the name becomes `user` wherever else it stands.
* The folder of the work (the `cwd` of the agent) becomes `/tmp/work`.
* An e-mail address becomes `user@example.com`.
* A key or a token becomes `REDACTED`: `sk-`, `ghp_`, `AKIA`, `Bearer X`, a long value after a name that says key, token, secret or authorization.
* A session, message, tool call or response id becomes `S1`, `M1`, `T1`, `R1`, by the order of the first time it is met. The same id has the same name everywhere.
* The name of the account that the agent says it is signed in as becomes `ACCOUNT`. The address of a provider becomes `https://api.example.com/v1`.
* The times are the seconds from the first line.

It keeps every other word of the agent: the system prompt of an agent, its descriptions, its numbers.
Scrubbing a scrubbed wire changes nothing. The guard runs that check on every file here.

## How these eight were made

From the raw files of 2026-10-29, each with `python3 tools/wires/scrub.py`, with `--model` and `--provider` for the names of the models and of the router that the person who recorded them uses (they are not listed here), and with `--drop-skills` for the Claude handshake and for the omp turn in its own protocol.
The lists of commands in those two files are the agent's own and nothing more: the skills that the person had installed are left out.
