# Vendor Trace Corpus (`src/vendors/traces/`)

Golden regression corpus for `src/acp/trace_tests.rs`. Every trace replays in-process in milliseconds without starting an agent or touching real user state.

## Folder layout

Each agent has a subfolder (`pi/`, `claude/`, `codex/`, `omp/`, `cursor/`, `opencode/`):

1. **Session store traces (`<vendor>/session.jsonl`)** — replayed through `VendorSessionStore` (`sessions`, `session_exists`, `new_fold` / `sessions::digest`, and `handoff_line` / `handoff::read_file`):
   - `pi/session.jsonl`: real Pi 0.73.1 JSONL v3 session (`session`, `model_change`, `thinking_level_change`, `message`, `custom`, `session_info`).
   - `claude/session.jsonl`: Claude Code 2.1.114 JSONL session (`queue-operation`, `attachment`, duplicate `message.id` streaming snapshots, `Edit` + `TodoWrite`, `isSidechain: true` subagent, multi-model turn switch, `last-prompt`).
   - `codex/session.jsonl`: Codex 0.121.0 rollout JSONL (`session_meta`, `developer` and `<environment_context>` skipped, `turn_context` model switch, `apply_patch` and `update_plan` function calls, cumulative `token_count` deltas, `agent_message`).
   - `omp/session.jsonl`: omp JSONL v3 session (space-padded line-1 `title` header, `session`, `model_change`, `thinking_level_change`, `toolCall` `edit` + `todo_write`, `custom`).

2. **ACP wire transcripts (`<vendor>/<name>.jsonl` + `<vendor>/<name>.expected`)** — JSON-RPC 2.0 lines from an agent's stdout, replayed through `acp::Engine` (`Ev::Start` followed by `Ev::Agent(wire::parse(line))`):
   - `cursor/cursor_read.jsonl`: Cursor Agent `read_file` 1-indexed line range, `edit_file` diff synthesis, and `todo_write`.
   - `codex/codex_patch.jsonl`: Codex `apply_patch` (`*** Begin Patch`), `update_plan`, and OpenAI token `usage_update` (where `cached_tokens` is a subset of `input_tokens`).
   - `opencode/opencode_bash.jsonl`: OpenCode `bash` exit-code failure (`metadata.exit: 1`) vs zero-exit deduplication, `edit` `metadata.filediff`, and `todowrite` `metadata.todos`.
   - `pi/pi_todo.jsonl`: Pi `_meta.pi.tool` `edit` unified diff (`rawOutput.details.diff`), `todo` (`rawOutput.details.todos`), and `subagent` (`rawOutput.details.subagents`).
   - `omp/omp_subagent.jsonl`: captured from the stand-in agent `fake_omp_chat.py` (`Task` tool call, `subagent_progress` running/completed, `usage_update` with cost, `task_done`).
   - `claude/claude_rows.jsonl`: captured from the stand-in agent `fake_acp_toolrows.py` (`Bash` with ANSI/truncation and non-zero exit code, `Read` with `cat -n` line-number stripping and missing-file failure, `Edit`, `Write`, `Grep`, `Glob`, `WebFetch`, MCP tool call).
   - `hermes/hermes_read.jsonl`: the REAL wire of Hermes Agent 0.23.2 reading `notes.txt` (2026-12-04, recorded from its own `hermes acp`): the handshake, its answer to `session/new` (three options, three modes, one model, the provenance ids), the fourteen commands, the read (an em dash in the header of the answer, a blank line before its numbered fence, no `status` on the first frame of the call) and a reply in eleven pieces. It replaces the copy that was typed from a stand-in agent (`fake_acp_hermes.py`); `acp::tests::hermes_wire` reads it for the words and `trace_tests` replays it (`hermes_read.expected`).
   - `droid/droid_tools.jsonl`, `hermes/hermes_tools.jsonl`, `antigravity/antigravity_tools.jsonl`, `gemini/gemini_tools.jsonl`, `grok/grok_tools.jsonl`: the real calls of Cursio's `pane_list` by Droid 1.25.0, Hermes Agent 0.23.2, Antigravity 1.5.14, Gemini CLI 0.68.0 and Grok 1.0.89 (what each agent sent, in the order it sent it, cut to the frames of the handshake, the call and the answer; the scratch folder is written `/work/project` and Grok's own `hostname` field the fixed sample `host`; no credential is in a frame). Each agent words the same call another way (`cursio: Pane list`, `mcp__editor_cursio_86ff2559__pane_list`, `Run mcp_cursio_pane_list`, `pane_list (cursio MCP Server)`, `use_tool` with the name in its input), and the replay pins that each card says it as `mcp__cursio__pane_list` (`reword_call`).
   - The replays of `antigravity_tools`, `gemini_tools` and `grok_tools` HOLD the request that the agent made to be let call the tool (`session/request_permission`) as the card that the window is told: the `.expected` file has one `Ask` line for each card (`Ask what=permission title="..." offers=[...]`, the title as the window gets it and each offer in order, by what it does in the protocol and then its own words as the card shows them), and then the replay answers it with the first offer that allows once, so that the trace goes on. Grok asked twice, the other two once. Every other trace is allowed at once (`--approve all`) and shows no card. A request with no offer that allows once is not answered: the replay fails and says so.
   - `droid/droid_read.jsonl`, `devin/devin_read.jsonl`, `antigravity/antigravity_read.jsonl`, `gemini/gemini_read.jsonl`: the real read of `notes.txt` by Droid 1.25.0, Devin 3000.14.30821, Antigravity 1.5.14 and Gemini CLI 0.68.0 (one line in the file, `ORANGE grows on trees`; cut as the tool traces above are). The titles that the four sent are `Read notes.txt`, `Read file`, `File notes.txt` and `notes.txt`; the replay pins that every row names the file and that the cards of Devin, Antigravity and Gemini say it from the place that the call named (`reword_call`).
   - `grok/grok_read.jsonl`: the whole REAL wire of Grok Build 1.0.89 reading `notes.txt` (2026-12-04, 106 lines, its scratch folder and its own build folder rewritten to `/work/project` and `/work/workflows`, and its `hostname` field to the fixed sample `host`): the handshake, the setup and queue notices of its own namespace (`_x.ai/...`), the thought in pieces, `read_file` and its two updates, the interaction notices round them (`pending_interaction`, `interaction_resolved`: no ask), the completion whose text is `1→alpha line` and then the lines of the file with no number, the reply in pieces and the notices of the turn's end. `acp::tests::grok_read_real` reads it line by line.
   - `grok/grok_loop.jsonl`: the REAL wire of Grok Build 1.0.89 running `/loop 1m say ok`, cut to its first fire (2026-12-06, 27 lines, from a longer recording): the handshake, the call that makes the schedule (`scheduler_create`) and its notice, the notice of the fire (`_x.ai/scheduled_task_fired`) and right after it `subagent_spawned` for the helper that runs the fire (its `description` begins `loop: `), the frames of that helper's own session, its progress and its end (`will_wake`), and the turn that Grok begins by itself after that, with no prompt open (thoughts and words). Long runs of thought and message pieces are cut to a few, the request to be let call the tool and the notices round it are left out, the scratch folder is written `/work/project` and the `hostname` field the fixed sample `host`, the ids are neutral (`grok-sess-1`, `grok-sess-2`, `task-1`, `id-N`) and the three results are numbered 1, 2 and 3. It is replayed with the Thread left open when the first turn ends (`TRACES_THAT_GO_ON`), since the turn that follows the end of the helper is part of what it shows; the replay pins that the helper of a fire has no row. `acp::tests::grok_loop_helper` has the shapes that look like it and are not.
   - `hermes/hermes_fork.jsonl`: the whole REAL output (2026-12-04, 49 lines, no scratch path in it) of Hermes Agent 0.23.2 that read `notes.txt`, was asked to `session/fork` that session and was then asked in the fork which line had been asked about before: the answer to the fork (a new `sessionId`, the options, the models and the modes, and `_meta.hermes.sessionProvenance` with the old session as its parent), the commands of the fork, two late updates that still name the old session, and the fork's reply from the earlier turn. It has no `.expected`: the replay table starts a plain Thread, and a Fork row starts another; `acp::tests::hermes_fork_real` feeds it to that Thread.

## Recording a new ACP wire trace from a stand-in

The stand-in agents are scripts of the test harness, which is not part of this repository. Feed `initialize` (`id: 1`), `session/new` (`id: 2`), and `session/prompt` (`id: 3`) on stdin with `FAKE_PAUSE=0` and keep stdout through the `"id": 3` response:

```sh
FAKE_PAUSE=0 python3 fake_acp_toolrows.py <<'EOF' > src/vendors/traces/claude/claude_rows.jsonl
{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":1}}
{"jsonrpc":"2.0","id":2,"method":"session/new","params":{"cwd":"/work/project"}}
{"jsonrpc":"2.0","id":3,"method":"session/prompt","params":{"sessionId":"sess-rows","prompt":[{"type":"text","text":"rows"}]}}
EOF
```

## Blessing `.expected` snapshots

When an intentional change to `acp::Engine` or `acp::dialect` alters the emitted `chat::Event` stream, regenerate the `.expected` files and inspect `git diff`:

```sh
CURSIO_BLESS=1 cargo test --locked --release --features offscreen acp::trace_tests
```

## Privacy and safety rule

Never read or copy real session files from `~/.claude`, `~/.codex`, `~/.omp`, `~/.pi`, `~/.cursor`, or `~/.local/share/opencode` on a user's machine. Traces in this folder must come from stand-in agents, from probes of an agent's own help and files, or from synthetic fixtures with no real paths, prompts, or credentials.

A recording of a REAL agent is masked before it is saved, and what the agent says about the machine it ran on gets a fixed sample, the way a user name is masked: the scratch folder is `/work/project` and the agent's own `hostname` field is `host`. No file in this folder may hold a private-range address (`10.x.x.x`, `172.16.x.x` to `172.31.x.x`, `192.168.x.x`, `169.254.x.x`): `acp::tests::trace_files_clean` fails on one, so a next recording cannot bring the address of the computer that made it.
