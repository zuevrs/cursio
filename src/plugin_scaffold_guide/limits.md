## Limits & Rules

- **Budgets**: each `init` or `command` call has a **2 s** timeout; each JSON line is at most
  **256 KiB**; resident memory is capped at **64 MiB**; events are rate-limited to **20/s** (`agent_state`
  bursts coalesce over 250 ms); **3 failures within 60 s** trip the circuit breaker to `Failed`.
- **Scrubbed environment**: plugins run with a clean environment. Secret keys (`ANTHROPIC_API_KEY`,
  `OPENAI_API_KEY`, `GITHUB_TOKEN`, etc.) are stripped unless the user explicitly lists them in
  `[plugin.<id>] env = ["GITHUB_TOKEN"]` in `~/.config/cursio/config.toml`.
- **Ownership & safety**: a plugin may only send keys to or close panes it spawned itself. Never
  start other coding agents (`agents_start`) unless the user explicitly asked for it in words, and
  never open pseudo-terminals (`pty`) inside a plugin.
