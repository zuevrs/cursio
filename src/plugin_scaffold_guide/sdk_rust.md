## SDK Quick Reference (`src/cursio_plugin.rs`)

Implement `cursio_plugin::Plugin` and pass your struct to `cursio_plugin::run(...)`:

- **`init(&mut self, ctx: &mut Ctx, init: Init) -> Result<InitReply, Error>`**:
  Subscribe to workspace events (`"pane_started"`, `"pane_exited"`, `"agent_state"`,
  `"subagent_wake"`, `"command_started"`, `"command_finished"`, `"cwd_changed"`) and return initial
  rail chips, dynamic commands, or panels.
- **`command(&mut self, ctx: &mut Ctx, id: &str, pane: Option<u32>) -> Result<(), Error>`**:
  Handle a palette command or rail chip click.
- **`event(&mut self, ctx: &mut Ctx, event: Event)`**:
  React to subscribed workspace events.
- **Host calls on `Ctx`**:
  - `ctx.host_info()`, `ctx.settings()`
  - `ctx.panes_list()`, `ctx.panes_focused()`, `ctx.panes_read(pane, lines)`,
    `ctx.panes_send(pane, text, enter)`, `ctx.panes_keys(pane, keys)`,
    `ctx.panes_spawn(SpawnOpts::new())`, `ctx.panes_close(pane, subtree)`
  - `ctx.agents_start(AgentStartOpts::new(agent, prompt))`, `ctx.agents_prompt(pane, text)`,
    `ctx.agents_wait(opts)`, `ctx.agents_answer(pane, option, label)`, `ctx.agents_roster()`,
    `ctx.agents_explain(pane)`, `ctx.agents_deny(pane)` (the one answer a plugin may give at a
    worker's permission ask: the agent's own No)
  - `ctx.kv_get(key)`, `ctx.kv_get_str(key)`, `ctx.kv_get_i64(key)`, `ctx.kv_set(key, val)`,
    `ctx.kv_delete(key)` (stored in `<data_dir>/plugins/<id>/kv.json`, 256 KiB cap)
  - `ctx.info(msg)`, `ctx.warn(msg)`, `ctx.error(msg)` (written to `<data_dir>/plugins/<id>/log.txt`)
  - `ctx.toast(Tone::Info, title, sub)`, `ctx.rail_set(chip)`, `ctx.rail_clear(id)`,
    `ctx.panel_set(id, title, Doc::new(root))`, `ctx.open(path_or_url)`
  - `ctx.call_raw("ui.input", json!({ "title": "Branch name" }))` and `ctx.call_raw("ui.pick", json!({ "title": "Which one?", "items": [..] }))` ask the person a question
    (see **Asking the person** below)
- **Declarative surfaces (`Doc` & `Node`)**:
  Build panels out of Cursio's native `tsp` blocks: `Node::col`, `Node::row`, `Node::card`,
  `Node::section`, `Node::text`, `Node::md`, `Node::code`, `Node::diff`, `Node::kv`, `Node::badge`,
  `Node::list`, `Node::item`, `Node::tabs`, `Node::input`, `Node::status`, `Node::spinner`,
  `Node::progress`, `Node::rule`, `Node::spacer`.

