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
   - `hermes/hermes_read.jsonl`: captured from the stand-in agent `fake_acp_hermes.py` (a turn that reads a file and is answered in one chunk; its answer to `session/new` has the shapes of a real Hermes Agent 0.23.2's: the three options of its config, its three modes, its one model and the provenance ids that are one word). It is NOT a recording of a real Hermes, and it has no `.expected`: `acp::tests::hermes_wire` reads it, `trace_tests` does not replay it. The stand-in runs a turn on a thread of its own, so when it is captured again stdin stays open until the answer of the prompt (`"id": 3`) has come, which the plain recipe below does not do.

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
