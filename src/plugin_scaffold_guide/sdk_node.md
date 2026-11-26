## SDK Quick Reference (Node: `src/cursio_plugin.mjs`)

Extend `Plugin`, override what you need, and pass an instance to `run(...)` last. The names are the Rust SDK's in camelCase, every callback and every host call is `async`, and each host call
is `await`ed:

- **`async init(ctx, init)`**: subscribe to workspace events (`"pane_started"`, `"pane_exited"`, `"agent_state"`, `"subagent_wake"`, `"command_started"`, `"command_finished"`,
  `"cwd_changed"`) and return `new InitReply({ events: [...], railChips: [...], commands: [...], panels: [...] })`. `init.id`, `init.dir`, `init.data_dir`, `init.setting("key", fallback)`
  and `init.settingStr("key")`, `settingBool`, `settingF64` read what the host gave you.
- **`async command(ctx, id, pane)`**: handle a palette command or a rail chip click; `pane` is the focused pane or `null`.
- **`async event(ctx, event)`**: react to subscribed events; `event.kind` and the fields of the event are properties (`event.pane`, `event.state`).
- Optional: `open(ctx, call)` returns a `Doc`; `tool(ctx, name, args)` returns text or `ToolResult`; `cli(ctx, name, args)` returns text or `CliResult`; `shutdown(ctx)`.
- **Host calls on `ctx`**: each waits for its answer and throws `HostError` (`.code`, `.message`) when the host refuses; the options keep the wire's own names (`timeout_ms`):
  - `ctx.hostInfo()`, `ctx.settings()`
  - `ctx.panesList()`, `ctx.panesFocused()`, `ctx.panesRead(pane, lines)`, `ctx.panesSend(pane, text, enter = true)`, `ctx.panesKeys(pane, keys)`,
    `ctx.panesSpawn({ name, cwd, command })`, `ctx.panesClose(pane, subtree = false)`
  - `ctx.agentsStart({ command, prompt, name, cwd })`, `ctx.agentsPrompt(pane, text)`, `ctx.agentsWait({ panes, states, any, timeout_ms })`,
    `ctx.agentsAnswer(pane, option, label)`, `ctx.agentsRoster()`, `ctx.agentsExplain(pane)`, `ctx.agentsDeny(pane)` (the one answer a plugin may give at a helper's permission ask: the agent's own No)
  - `ctx.kvGet(key)`, `ctx.kvGetStr(key)`, `ctx.kvGetI64(key)`, `ctx.kvSet(key, val)`, `ctx.kvDelete(key)` (stored in `<data_dir>/plugins/<id>/kv.json`, 256 KiB cap)
  - `ctx.info(msg)`, `ctx.warn(msg)`, `ctx.error(msg)` (written to `<data_dir>/plugins/<id>/log.txt`)
  - `ctx.toast(Tone.INFO, title, sub)`, `ctx.railSet(new RailChip("id", "label", { tone: Tone.ACCENT, command: "command" }))`, `ctx.railClear(id)`, `ctx.panelSet(id, title, new Doc(root))`,
    `ctx.open(pathOrUrl)`
  - `ctx.callRaw("ui.input", { title: "Branch name" })` and `ctx.callRaw("ui.pick", { title: "Which one?", items: [...] })` ask the person a question (see **Asking the person** below)
- **Declarative surfaces (`Doc` & `Node`)**: build panels out of Cursio's native `tsp` blocks: `Node.col`, `Node.row`, `Node.card`, `Node.section`, `Node.text`, `Node.md`, `Node.code`,
  `Node.diff`, `Node.kv`, `Node.badge`, `Node.list`, `Node.item`, `Node.tabs`, `Node.input`, `Node.status`, `Node.spinner`, `Node.progress`, `Node.rule`, `Node.spacer`.
- **Plain Node**: `console.log` and every other write to `process.stdout` go to the plugin's log (`cursio plugin logs <id>`), never to the host, so a stray line cannot break the protocol; a
  program that you start must have its output captured (`execFile`, or `spawn` with the default pipes), never `stdio: "inherit"`. The program has one thread and a host call waits for its answer,
  so keep a callback under the 2 s budget (`execFile` takes a `timeout`). An exception in a callback is logged and answered as an error of that call (`plugin_error`): the plugin keeps running.

