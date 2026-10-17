# Test Watch (`test-watch`)

First-party Cursio plugin that watches terminal panes for test runs (`cargo test`, `cargo nextest`, `pytest`, `vitest`, `jest`, `npm/pnpm/yarn/bun test`, `go test`) and summarizes pass/fail counts and failing tests in the rail and a right-dock `Tests` panel.

## Install

```sh
cursio plugin install plugins/test-watch
cursio plugin enable test-watch
```

## Capabilities & Permissions

- `panes.read` — reads the terminal output of finished test commands (`panes.send` is intentionally omitted so the plugin remains read-only).
- `ui.rail` — updates the `Tests` rail status chip (`Tests —`, `Tests · running`, `Tests · 42 ok`, `Tests · 2 failed`).
- `ui.panel` — renders the `Tests` panel with summary badge, failing test items, and failure output tail.
- `ui.toast` — shows transient toast notifications when re-running or clearing test results.
- `kv` — persists the most recent test run summary across reloads.

## Surfaces

- **Rail chip**: `Tests —` (idle), `Tests · running`, `Tests · <N> ok` (good), or `Tests · <K> failed` (bad).
- **Right-dock panel (`Tests`)**: Last run command, duration, status badge, failing test list with `file:line` locations, and a bounded `code` block with the last 40 lines of failure output.
- **Terminal pane header action**: `Re-run Tests` (`play` icon, `when = "terminal"`).
- **Commands**: `Test Watch: Re-run Last Test` (`rerun`), `Test Watch: Clear Test Results` (`clear`).
