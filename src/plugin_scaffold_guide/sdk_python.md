## SDK Quick Reference (Python: `src/cursio_plugin.py`)

Subclass `Plugin`, override what you need, and pass an instance to `run(...)` last, under `if __name__ == "__main__":`:

- **`init(self, ctx, init)`**: subscribe to workspace events (`"pane_started"`, `"pane_exited"`, `"agent_state"`, `"subagent_wake"`, `"command_started"`, `"command_finished"`,
  `"cwd_changed"`) and return `InitReply(events=[...], rail_chips=[...], commands=[...], panels=[...])`. `init.id`, `init.dir`, `init.data_dir`, `init.setting("key", default)`
  and `init.setting_str("key")`, `setting_bool`, `setting_f64` read what the host gave you.
- **`command(self, ctx, id, pane)`**: handle a palette command or a rail chip click; `pane` is the focused pane or `None`.
- **`event(self, ctx, event)`**: react to subscribed events; `event.kind` and the fields of the event are attributes too (`event.pane`, `event.state`).
- Optional: `open(ctx, call)` returns a `Doc`; `tool(ctx, name, args)` returns text or `ToolResult`; `cli(ctx, name, args)` returns text or `CliResult`; `shutdown(ctx)`.
- **Host calls on `ctx`**: the names of the Rust SDK, each a method that waits for its answer and raises `HostError` (`.code`, `.message`) when the host refuses:
  - `ctx.host_info()`, `ctx.settings()`
  - `ctx.panes_list()`, `ctx.panes_focused()`, `ctx.panes_read(pane, lines)`, `ctx.panes_send(pane, text, enter=True)`, `ctx.panes_keys(pane, keys)`,
    `ctx.panes_spawn(name=..., cwd=..., command=...)`, `ctx.panes_close(pane, subtree=False)`
  - `ctx.agents_start(command=..., prompt=..., name=..., cwd=...)`, `ctx.agents_prompt(pane, text)`, `ctx.agents_wait(panes=[...], states=[...], any=False, timeout_ms=...)`,
    `ctx.agents_answer(pane, option, label)`, `ctx.agents_roster()`, `ctx.agents_explain(pane)`, `ctx.agents_deny(pane)` (the one answer a plugin may give at a helper's permission ask: the agent's own No)
  - `ctx.kv_get(key)`, `ctx.kv_get_str(key)`, `ctx.kv_get_i64(key)`, `ctx.kv_set(key, val)`, `ctx.kv_delete(key)` (stored in `<data_dir>/plugins/<id>/kv.json`, 256 KiB cap)
  - `ctx.info(msg)`, `ctx.warn(msg)`, `ctx.error(msg)` (written to `<data_dir>/plugins/<id>/log.txt`)
  - `ctx.toast(Tone.INFO, title, sub)`, `ctx.rail_set(RailChip("id", "label", Tone.ACCENT, "command"))`, `ctx.rail_clear(id)`, `ctx.panel_set(id, title, Doc(root))`, `ctx.open(path_or_url)`
  - `ctx.call_raw("ui.input", {"title": "Branch name"})` and `ctx.call_raw("ui.pick", {"title": "Which one?", "items": [...]})` ask the person a question (see **Asking the person** below)
- **Declarative surfaces (`Doc` & `Node`)**: build panels out of Cursio's native `tsp` blocks: `Node.col`, `Node.row`, `Node.card`, `Node.section`, `Node.text`, `Node.md`, `Node.code`,
  `Node.diff`, `Node.kv`, `Node.badge`, `Node.list`, `Node.item`, `Node.tabs`, `Node.input`, `Node.status`, `Node.spinner`, `Node.progress`, `Node.rule`, `Node.spacer`.
- **Plain Python**: `print()` and what a program that you start writes go to the plugin's log (`cursio plugin logs <id>`), never to the host, so a stray line cannot break the protocol. The
  program has one thread and a host call waits for its answer, so keep a callback under the 2 s budget and run slow things with `subprocess.run(..., capture_output=True, timeout=1.5)`. An
  exception in a callback is logged with its traceback and answered as an error of that call (`plugin_error`): the plugin keeps running.

