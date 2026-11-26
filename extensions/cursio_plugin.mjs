// cursio-plugin-sdk: 1.1
/**
 * Single-file Node SDK for Cursio plugins.
 *
 * A Cursio plugin is a program that the session server starts beside itself and talks to over stdin and
 * stdout with newline-delimited JSON-RPC messages. This file is copied into each Node plugin by
 * `cursio plugin new ID --node` (`src/cursio_plugin.mjs`): it needs Node 18 or newer and nothing else, so a
 * plugin has no build step, no npm install and no network.
 *
 * Every call from the host (`init`, `command`, `event`, ...) runs on your `Plugin` with a `Ctx` that can call
 * back into the host (`panesList`, `agentsStart`, `kvSet`, `settingsGet`, `log`, `uiToast`, ...) over the same
 * pipes before the callback returns. Callbacks and host calls are `async`: `await` every host call. A host call
 * waits for its answer, and what arrives meanwhile is kept and handled after the callback returns.
 *
 * stdout is the wire. `run()` points `console.log` and every other write to `process.stdout` at stderr (the
 * plugin's log, `cursio plugin logs ID`), so a stray line cannot break the protocol. A program that the plugin
 * starts must have its output captured (`execFile`, `spawn` with the default pipes), never `stdio: "inherit"`.
 *
 * An exception in a callback is written to the log and answered as an error of that call (`plugin_error`); the
 * plugin keeps running. A `HostError` that you throw is answered with its own code.
 *
 * The names are the Rust SDK's in camelCase (`panes_list` is `panesList`): the same host calls, the same events,
 * the same builders for the panel's document (`Doc`, `Node`). The options of a call keep the wire's own names
 * (`{ panes, states, any, timeout_ms }`).
 */

import { Console } from "node:console";

/** Wire protocol version spoken by this SDK and checked during `init`. */
export const PROTOCOL_VERSION = 1;

/** The stamp on line 1 of this file: its MAJOR number, and its MINOR number (`1.1`). A method that is new in this file raises the MINOR number, in every language of the SDK at once. */
export const SDK_VERSION = 1;
export const SDK_MINOR = 1;

/** Most bytes in one JSON line on stdin or stdout (256 KiB). */
export const MAX_LINE_BYTES = 256 * 1024;

export const ERR_REFUSED = "refused";
export const ERR_BUSY_TYPING = "busy_typing";
export const ERR_CAP_REACHED = "cap_reached";
export const ERR_UNKNOWN_METHOD = "unknown_method";
export const ERR_BAD_PARAMS = "bad_params";
export const ERR_TIMEOUT = "timeout";
export const ERR_NOT_YOURS = "not_yours";

/** The events that a plugin can ask for in the reply to `init` (`events`). */
export const EVENT_KINDS = Object.freeze([
  "pane_started",
  "pane_exited",
  "agent_state",
  "subagent_wake",
  "command_started",
  "command_finished",
  "cwd_changed",
]);

/** A failed host call, or the error that a callback answers with: a short word in `code`, one line in `message`. */
export class HostError extends Error {
  constructor(code, message = "") {
    super(message);
    this.name = "HostError";
    this.code = code;
  }

  toString() {
    return `${this.code}: ${this.message}`;
  }

  static refused(message) {
    return new HostError(ERR_REFUSED, message);
  }

  static badParams(message) {
    return new HostError(ERR_BAD_PARAMS, message);
  }

  static unknownMethod(message) {
    return new HostError(ERR_UNKNOWN_METHOD, message);
  }

  static timeout(message) {
    return new HostError(ERR_TIMEOUT, message);
  }
}

/** Semantic colour words that the window maps to the active theme. */
export const Tone = Object.freeze({
  NEUTRAL: "neutral",
  ACCENT: "accent",
  GOOD: "good",
  WARN: "warn",
  BAD: "bad",
  INFO: "info",
});

function given(fields) {
  const out = {};
  for (const [key, value] of Object.entries(fields)) {
    if (value !== undefined && value !== null) out[key] = value;
  }
  return out;
}

function plain(value) {
  if (value !== null && typeof value === "object") {
    if (typeof value.toValue === "function") return value.toValue();
    if (typeof value.toJSON === "function") return value.toJSON();
  }
  return value;
}

// ---- What `init` brings and what it answers ---------------------------------------------------------

/** The parameters of `init`: `protocol`, `id`, `dir`, `data_dir`, `settings` and `machine`. */
export class Init {
  constructor(raw = {}) {
    this.protocol = raw.protocol ?? PROTOCOL_VERSION;
    this.id = raw.id ?? "";
    this.dir = raw.dir ?? "";
    this.data_dir = raw.data_dir ?? "";
    this.settings = raw.settings ?? {};
    this.machine = raw.machine ?? null;
  }

  setting(key, fallback = null) {
    return key in this.settings ? this.settings[key] : fallback;
  }

  settingStr(key) {
    const value = this.setting(key);
    return typeof value === "string" ? value : null;
  }

  settingBool(key) {
    const value = this.setting(key);
    return typeof value === "boolean" ? value : null;
  }

  settingF64(key) {
    const value = this.setting(key);
    return typeof value === "number" ? value : null;
  }
}

/** A live status chip in the rail and the window's status bar. `tone` is a `Tone`; `command` is run when the chip is clicked. */
export class RailChip {
  constructor(id, label, { tone = null, command = null } = {}) {
    this.id = id;
    this.label = label;
    this.tone = tone;
    this.command = command;
  }

  toValue() {
    return given({ id: this.id, label: this.label, tone: this.tone, command: this.command });
  }
}

/** A palette command (`Cmd-P`) that the plugin adds on top of `plugin.toml`. */
export class CommandSpec {
  constructor(id, title, { keywords = [], description = null } = {}) {
    this.id = id;
    this.title = title;
    this.keywords = [...keywords];
    this.description = description;
  }

  toValue() {
    const out = { id: this.id, title: this.title };
    if (this.keywords.length > 0) out.keywords = [...this.keywords];
    if (this.description !== null) out.description = this.description;
    return out;
  }
}

/** A panel of the right-hand dock (`Files | Changes | <Panel>`). */
export class PanelSpec {
  constructor(id, title) {
    this.id = id;
    this.title = title;
  }

  toValue() {
    return { id: this.id, title: this.title };
  }
}

/** What `init` answers: commands, rail chips, panels and the events that the plugin wants to be told of. */
export class InitReply {
  constructor({ commands = [], railChips = [], panels = [], events = [] } = {}) {
    this.commands = [...commands];
    this.railChips = [...railChips];
    this.panels = [...panels];
    this.events = [...events];
  }

  withEvents(...names) {
    this.events.push(...names);
    return this;
  }

  withRailChip(chip) {
    this.railChips.push(chip);
    return this;
  }

  withCommand(command) {
    this.commands.push(command);
    return this;
  }

  withPanel(panel) {
    this.panels.push(panel);
    return this;
  }

  toValue() {
    return {
      protocol: PROTOCOL_VERSION,
      commands: this.commands.map(plain),
      rail_chips: this.railChips.map(plain),
      panels: this.panels.map(plain),
      events: [...this.events],
    };
  }
}

// ---- Events -------------------------------------------------------------------------------------------

function eventFrom(params) {
  if (params === null || typeof params !== "object" || typeof params.kind !== "string") return null;
  const data = { ...params };
  if (data.kind === "subagent_wake") {
    if (!("pane" in data) && "parent" in data) data.pane = data.parent;
    if (!("wake_kind" in data) && "wake" in data) data.wake_kind = data.wake;
    data.wake_kind ??= "";
    data.summary ??= "";
  } else if (data.kind === "pane_started") {
    data.process ??= "";
  }
  return data;
}

// ---- The document of a panel (`Doc` and `Node`) -------------------------------------------------------

/**
 * One node of the declarative surface that a panel draws (`col`, `row`, `card`, `list`, `item`, ...).
 * The builders change the node and give it back, so they chain: `Node.card("Agents", [Node.text("none")])`.
 */
export class Node {
  constructor(kind) {
    this._id = null;
    this._kind = kind;
    this._props = {};
    this._children = [];
  }

  static custom(kind) {
    return new Node(kind);
  }

  id(id) {
    this._id = id;
    return this;
  }

  prop(key, value) {
    this._props[key] = value;
    return this;
  }

  tone(tone) {
    this._props.tone = tone;
    return this;
  }

  onClick(action) {
    this._props.actions = { click: action };
    return this;
  }

  child(node) {
    this._children.push(node);
    return this;
  }

  children(nodes) {
    this._children.push(...nodes);
    return this;
  }

  static col(children) {
    return new Node("col").children(children);
  }

  static row(children) {
    return new Node("row").children(children);
  }

  static card(head, children) {
    const node = new Node("card").children(children);
    if (head) node._props.head = head;
    return node;
  }

  static section(head, children) {
    const node = new Node("section").children(children);
    if (head) node._props.head = head;
    return node;
  }

  static text(text) {
    return new Node("text").prop("text", text);
  }

  static markdown(text) {
    return new Node("md").prop("text", text);
  }

  static md(text) {
    return Node.markdown(text);
  }

  static code(lang, text) {
    const node = new Node("code").prop("text", text);
    if (lang) node._props.lang = lang;
    return node;
  }

  static diff(text) {
    return new Node("diff").prop("text", text);
  }

  static kv(pairs) {
    return new Node("kv").prop("items", [...pairs].map(([k, v]) => ({ k, v })));
  }

  static badge(text, tone) {
    return new Node("badge").prop("text", text).tone(tone);
  }

  static list(items) {
    return new Node("list").children(items);
  }

  selected(id) {
    this._props.selected = id;
    return this;
  }

  static item(id, label) {
    return new Node("item").id(id).prop("label", label);
  }

  detail(detail) {
    this._props.detail = detail;
    return this;
  }

  value(value) {
    this._props.value = value;
    return this;
  }

  checked(checked) {
    if (checked) this._props.icon = "check";
    else delete this._props.icon;
    return this;
  }

  static tabs(active, items) {
    return new Node("tabs").prop("active", active).prop("items", [...items].map(([id, label]) => ({ id, label })));
  }

  static input(id, text, placeholder) {
    return new Node("input").id(id).prop("text", text).prop("placeholder", placeholder);
  }

  static status(children) {
    return new Node("status").children(children);
  }

  static spinner(label) {
    return new Node("spinner").prop("label", label);
  }

  static progress(value, label) {
    return new Node("progress").prop("value", Math.max(0, Math.min(1, Number(value)))).prop("label", label);
  }

  static rule(label = null) {
    const node = new Node("rule");
    if (label) node._props.label = label;
    return node;
  }

  static spacer(grow = false) {
    const node = new Node("spacer");
    if (grow) node._props.grow = true;
    return node;
  }

  static button(label, action) {
    return new Node("button").prop("label", label).onClick(action);
  }

  disabled(disabled) {
    this._props.disabled = Boolean(disabled);
    return this;
  }

  static table(cols) {
    return new Node("table").prop("cols", [...cols].map((label) => ({ label })));
  }

  align(index, how) {
    const cols = this._props.cols;
    if (Array.isArray(cols) && index >= 0 && index < cols.length) cols[index].align = how;
    return this;
  }

  textRow(cells) {
    if (!Array.isArray(this._props.rows)) this._props.rows = [];
    this._props.rows.push([...cells].map(String));
    return this;
  }

  static select(id, value, choices) {
    return new Node("select").id(id).prop("value", value).prop("choices", [...choices].map(([key, label]) => ({ id: key, label })));
  }

  static switch(id, label, on, action) {
    return new Node("switch").id(id).prop("label", label).prop("value", Boolean(on)).onClick(action);
  }

  _copy() {
    const node = new Node(this._kind);
    node._id = this._id;
    node._props = this._props;
    node._children = this._children;
    return node;
  }

  toValue() {
    return this._numbered(null, { next: 1 });
  }

  _numbered(forcedId, counter) {
    let nodeId;
    if (forcedId !== null) {
      nodeId = forcedId;
    } else if (this._id !== null) {
      nodeId = this._id;
    } else {
      nodeId = `n${counter.next}`;
      counter.next += 1;
    }
    const children = this._children.map((child) => child._numbered(null, counter));
    const out = { id: nodeId, k: this._kind };
    if (Object.keys(this._props).length > 0) out.p = { ...this._props };
    if (children.length > 0) out.c = children;
    return out;
  }
}

/** The document of a panel (`uiPanelSet`) and of an opener (`Plugin.open`): a root `Node` with an id and a mode. */
export class Doc {
  constructor(root) {
    this._id = "panel";
    this._mode = "inline";
    this._root = root;
  }

  id(id) {
    this._id = id;
    return this;
  }

  mode(mode) {
    this._mode = mode;
    return this;
  }

  root() {
    return this._root;
  }

  toValue() {
    const mainId = this._id === "main" ? "root" : "main";
    const mainNode =
      this._root._kind === "col" && this._root._id === null ? this._root._copy().id(mainId) : Node.col([this._root]).id(mainId);
    const mainValue = mainNode._numbered(mainId, { next: 1 });
    const rootValue = this._root.toValue();
    return {
      id: this._id,
      mode: this._mode,
      listen: true,
      k: rootValue.k,
      p: rootValue.p ?? {},
      c: rootValue.c ?? [],
      ops: [["add", mainId, this._id, null, mainValue]],
    };
  }
}

// ---- What a tool and a CLI command answer -------------------------------------------------------------

/** The answer of `Plugin.tool`: blocks of text, and `is_error` when the tool ended in an error of its own. */
export class ToolResult {
  constructor(text = "", isError = false) {
    this.content = [{ type: "text", text }];
    this.isError = isError;
  }

  static json(value) {
    return new ToolResult(JSON.stringify(value, null, 2));
  }

  static error(text) {
    return new ToolResult(text, true);
  }

  toValue() {
    const out = { content: [...this.content] };
    if (this.isError) out.is_error = true;
    return out;
  }
}

/** The answer of `Plugin.cli`: what `cursio plugin run ID NAME` prints, and the code it ends with. */
export class CliResult {
  constructor(stdout = "", stderr = null, code = 0) {
    this.stdout = stdout;
    this.stderr = stderr;
    this.code = code;
  }

  static ok(stdout) {
    return new CliResult(stdout);
  }

  static err(code, stderr) {
    return new CliResult("", stderr, code);
  }

  toValue() {
    const out = { stdout: this.stdout, code: this.code };
    if (this.stderr !== null) out.stderr = this.stderr;
    return out;
  }
}

// ---- The plugin ---------------------------------------------------------------------------------------

/** Subclass it, give `run` an instance. Every callback is optional and may be `async`. */
export class Plugin {
  /** Called once when the host starts the plugin. Returns an `InitReply`: commands, rail chips, panels, event names. */
  async init(ctx, init) {
    return new InitReply();
  }

  /** Called when the person runs one of the plugin's commands; `pane` is the focused pane, if any. */
  async command(ctx, id, pane) {
    throw HostError.unknownMethod(`unknown command \`${id}\``);
  }

  /** Called when an event that `init` asked for happens. */
  async event(ctx, event) {}

  /** Called when the person chose `Open with` for one of the plugin's `[[openers]]`: `call.id`, `call.path`, `call.pane`. Returns a `Doc`. */
  async open(ctx, call) {
    throw HostError.unknownMethod(`no way to open files with \`${call.id}\``);
  }

  /** Called just before the host stops the plugin cleanly. */
  async shutdown(ctx) {}

  /** Called when an agent uses one of the plugin's `[[tools]]`. Returns a `ToolResult`, or the text of one. */
  async tool(ctx, name, args) {
    throw HostError.unknownMethod(`unknown tool \`${name}\``);
  }

  /** Called by `cursio plugin run ID NAME [args...]` (`[[cli]]`). Returns a `CliResult`, or the text of its stdout. */
  async cli(ctx, name, args) {
    throw HostError.unknownMethod(`unknown cli command \`${name}\``);
  }
}

// ---- Host calls ---------------------------------------------------------------------------------------

/**
 * The client of the host's calls that every callback is given.
 *
 * A call writes a request and waits for the answer that has its id; requests that arrive while it waits are kept
 * and handled, in order, once the callback has returned. A call that the host refuses throws `HostError`.
 */
export class Ctx {
  constructor(wire) {
    this._wire = wire;
    this._nextId = 0;
    this._pending = [];
  }

  /** Sends any call to the host and waits for its answer: the `result`, or a `HostError` for an `error`. */
  async callRaw(method, params = {}) {
    this._nextId += 1;
    const id = this._nextId;
    await this._wire.write({ id, method, params });
    for (;;) {
      const frame = await this._wire.read();
      if (frame === null) throw new HostError("eof", `host closed pipe while waiting for \`${method}\``);
      if (typeof frame !== "object" || Array.isArray(frame)) continue;
      if ("method" in frame) {
        this._pending.push(frame);
        continue;
      }
      if (frame.id === id) {
        if (frame.error) throw new HostError(frame.error.code ?? "plugin_error", frame.error.message ?? "");
        return frame.result ?? null;
      }
    }
  }

  /** The server's version, build stamp, safe-mode flag and machine name (`host.info`). */
  hostInfo() {
    return this.callRaw("host.info", {});
  }

  /** Every open pane (`panes.list`). */
  async panesList() {
    return (await this.callRaw("panes.list", {})).panes;
  }

  /** The id of the focused pane, or `null` (`panes.focused`). */
  async panesFocused() {
    return (await this.callRaw("panes.focused", {})).pane ?? null;
  }

  /** The last `lines` of the screen and scrollback of a pane, as text (`panes.read`). */
  async panesRead(pane, lines = null) {
    return (await this.callRaw("panes.read", { pane, ...given({ lines }) })).text;
  }

  /** Types `text` into a pane that this plugin started, and presses Return when `enter` (`panes.send`). */
  async panesSend(pane, text, enter = true) {
    await this.callRaw("panes.send", { pane, text, enter: Boolean(enter) });
  }

  /** Sends keys (`Enter`, `Escape`, `C-c`, ...) to a pane that this plugin started (`panes.keys`). */
  async panesKeys(pane, keys) {
    await this.callRaw("panes.keys", { pane, keys: [...keys] });
  }

  /** Starts a pane that this plugin owns; `name`, `cwd`, `command`, `parent` and `idem` are all optional. Returns its id (`panes.spawn`). */
  async panesSpawn(opts = {}) {
    return (await this.callRaw("panes.spawn", given(opts))).pane;
  }

  /** Closes a pane that this plugin owns, and its helpers when `subtree` (`panes.close`). */
  async panesClose(pane, subtree = false) {
    await this.callRaw("panes.close", { pane, subtree: Boolean(subtree) });
  }

  /** Starts an agent in a pane that this plugin owns: `command`, `prompt`, `name`, `cwd`, `parent`, `idem`. Returns its pane (`agents.start`). */
  async agentsStart(opts = {}) {
    return (await this.callRaw("agents.start", given(opts))).pane;
  }

  /** Sends a prompt to an agent pane that this plugin owns (`agents.prompt`). */
  async agentsPrompt(pane, text) {
    await this.callRaw("agents.prompt", { pane, text });
  }

  /** Waits for agent panes to reach states: `panes`, `states`, `any` (false: all of them), `timeout_ms` (`agents.wait`). */
  agentsWait(opts = {}) {
    const params = { panes: [...(opts.panes ?? [])], any: Boolean(opts.any ?? false) };
    if (opts.states && opts.states.length > 0) params.states = [...opts.states];
    if (opts.timeout_ms !== undefined && opts.timeout_ms !== null) params.timeout_ms = opts.timeout_ms;
    return this.callRaw("agents.wait", params);
  }

  /** Answers a pending question in an agent pane that this plugin owns (`agents.answer`). */
  agentsAnswer(pane, option = null, label = null) {
    return this.callRaw("agents.answer", { pane, ...given({ option, label }) });
  }

  /** Says No to what a helper's agent pane asks to be allowed. The refusal is the agent's own, and no answer that lets the helper go on can be sent this way (`agents.answer` with `deny`). */
  agentsDeny(pane) {
    return this.callRaw("agents.answer", { pane, deny: true });
  }

  /** The active agents of the panes (`agents.roster`). */
  agentsRoster() {
    return this.callRaw("agents.roster", {});
  }

  /** The signals behind the state of one pane, or of every pane (`agents.explain`). */
  async agentsExplain(pane = null) {
    return (await this.callRaw("agents.explain", given({ pane }))).explained;
  }

  /** A value of the plugin's own store, or `null` (`kv.get`). */
  async kvGet(key) {
    return (await this.callRaw("kv.get", { key })).value ?? null;
  }

  async kvGetStr(key) {
    const value = await this.kvGet(key);
    return typeof value === "string" ? value : null;
  }

  async kvGetI64(key) {
    const value = await this.kvGet(key);
    return Number.isInteger(value) ? value : null;
  }

  /** Writes a JSON value to the plugin's own store (`kv.set`, 1 MiB at most). */
  async kvSet(key, value) {
    await this.callRaw("kv.set", { key, value });
  }

  async kvDelete(key) {
    await this.callRaw("kv.delete", { key });
  }

  /** The plugin's settings, from `plugin.toml` and `config.toml` (`settings.get`). */
  async settingsGet() {
    return (await this.callRaw("settings.get", {})).settings;
  }

  settings() {
    return this.settingsGet();
  }

  /** Appends a line to the plugin's log (`log`). */
  async log(level, message) {
    await this.callRaw("log", { level, message });
  }

  info(message) {
    return this.log("info", message);
  }

  warn(message) {
    return this.log("warn", message);
  }

  error(message) {
    return this.log("error", message);
  }

  /** Shows a short note in the windows; `level` is a `Tone` (`ui.toast`). */
  async uiToast(level, title, sub = null) {
    await this.callRaw("ui.toast", { level, title, ...given({ sub }) });
  }

  toast(level, title, sub = null) {
    return this.uiToast(level, title, sub);
  }

  /** Sets or updates one of the plugin's rail chips (`ui.rail.set`). */
  async uiRailSet(chip) {
    await this.callRaw("ui.rail.set", plain(chip));
  }

  railSet(chip) {
    return this.uiRailSet(chip);
  }

  async uiRailClear(id) {
    await this.callRaw("ui.rail.clear", { id });
  }

  railClear(id) {
    return this.uiRailClear(id);
  }

  /** Draws the document of one of the plugin's panels; `content` is a `Doc` (`ui.panel.set`). */
  async uiPanelSet(id, title, content) {
    await this.callRaw("ui.panel.set", { id, ...given({ title }), content: plain(content) });
  }

  panelSet(id, title, content) {
    return this.uiPanelSet(id, title, content);
  }

  /** Opens a file or an `https://` address in the window (`ui.open`). */
  async uiOpen(pathOrUrl) {
    await this.callRaw("ui.open", { path_or_url: pathOrUrl });
  }

  open(pathOrUrl) {
    return this.uiOpen(pathOrUrl);
  }

  /** Puts words on the composer line of the chat in `pane`, never sent: the person reads them and sends them or not (`ui.compose.insert`). */
  async uiComposeInsert(pane, text) {
    await this.callRaw("ui.compose.insert", { pane, text });
  }

  composeInsert(pane, text) {
    return this.uiComposeInsert(pane, text);
  }
}

// ---- The wire -----------------------------------------------------------------------------------------

/** Lines of a byte stream, one at a time, with the size of a line held to `MAX_LINE_BYTES`. */
class Lines {
  constructor(stream) {
    this._partial = Buffer.alloc(0);
    this._lines = [];
    this._waiting = null;
    this._ended = false;
    stream.on("data", (chunk) => this._take(chunk));
    stream.on("end", () => this._end());
    stream.on("close", () => this._end());
    stream.on("error", () => this._end());
  }

  _take(chunk) {
    let buffer = this._partial.length === 0 ? chunk : Buffer.concat([this._partial, chunk]);
    for (;;) {
      const at = buffer.indexOf(0x0a);
      if (at < 0) break;
      const line = buffer.subarray(0, at);
      buffer = buffer.subarray(at + 1);
      this._lines.push(
        line.length > MAX_LINE_BYTES ? new HostError(ERR_CAP_REACHED, `incoming JSON-RPC line exceeds ${MAX_LINE_BYTES} B limit`) : line.toString("utf8"),
      );
    }
    if (buffer.length > MAX_LINE_BYTES) {
      this._lines.push(new HostError(ERR_CAP_REACHED, `incoming JSON-RPC line exceeds ${MAX_LINE_BYTES} B limit`));
      buffer = Buffer.alloc(0);
    }
    this._partial = buffer;
    this._wake();
  }

  _end() {
    if (this._ended) return;
    this._ended = true;
    if (this._partial.length > 0) this._lines.push(this._partial.toString("utf8"));
    this._partial = Buffer.alloc(0);
    this._wake();
  }

  _wake() {
    if (this._waiting !== null) {
      const resolve = this._waiting;
      this._waiting = null;
      resolve();
    }
  }

  /** The next line as text, `null` when the stream is over; a line that is too long is a thrown `HostError`. */
  async next() {
    for (;;) {
      if (this._lines.length > 0) {
        const line = this._lines.shift();
        if (line instanceof HostError) throw line;
        return line;
      }
      if (this._ended) return null;
      await new Promise((resolve) => {
        this._waiting = resolve;
      });
    }
  }
}

/** The two ends of the wire as `serve` takes them: `read()` gives the next frame (`null` at the end), `write(frame)` sends one. */
export class Wire {
  constructor(lines, writeLine) {
    this._lines = lines;
    this._writeLine = writeLine;
  }

  async read() {
    for (;;) {
      const line = await this._lines.next();
      if (line === null) return null;
      const text = line.trim();
      if (text === "") continue;
      try {
        return JSON.parse(text);
      } catch (error) {
        throw new HostError(ERR_BAD_PARAMS, error.message);
      }
    }
  }

  async write(frame) {
    let line;
    try {
      line = JSON.stringify(frame);
    } catch (error) {
      throw new HostError(ERR_BAD_PARAMS, `cannot write as JSON: ${error.message}`);
    }
    if (line === undefined) throw new HostError(ERR_BAD_PARAMS, "cannot write as JSON: nothing to write");
    const bytes = Buffer.byteLength(line);
    if (bytes > MAX_LINE_BYTES) {
      throw new HostError(ERR_CAP_REACHED, `outgoing JSON-RPC line (${bytes} B) exceeds ${MAX_LINE_BYTES} B`);
    }
    try {
      await this._writeLine(`${line}\n`);
    } catch (error) {
      throw new HostError("io_error", error.message);
    }
  }
}

/** A wire over Node's own stdin and stdout, with what the plugin prints taken off stdout so that only frames are on it. */
function stdioWire() {
  const wire = process.stdout;
  const writeWire = wire.write.bind(wire);
  wire.on("error", () => {});
  wire.write = (...args) => process.stderr.write(...args);
  globalThis.console = new Console({ stdout: process.stderr, stderr: process.stderr });
  const writeLine = (text) =>
    new Promise((resolve, reject) => {
      writeWire(text, (error) => (error ? reject(error) : resolve()));
    });
  return new Wire(new Lines(process.stdin), writeLine);
}

// ---- The loop -----------------------------------------------------------------------------------------

function logFault(error) {
  process.stderr.write(`${error && error.stack ? error.stack : String(error)}\n`);
}

/** Runs a callback that has an answer and writes the answer: `make()` is its result as a JSON value. */
async function answer(wire, requestId, what, make) {
  let frame;
  try {
    frame = { id: requestId, result: await make() };
    await wire.write(frame);
    return;
  } catch (error) {
    if (error instanceof HostError) {
      if (error.code === "eof" || error.code === "io_error") throw error;
      frame = { id: requestId, error: { code: error.code, message: error.message } };
    } else {
      logFault(error);
      frame = { id: requestId, error: { code: "plugin_error", message: `${error && error.name ? error.name : "Error"} in ${what}: ${error && error.message ? error.message : error}` } };
    }
  }
  await wire.write(frame);
}

function initValue(reply) {
  const value = { ...plain(reply ?? new InitReply()) };
  value.protocol = PROTOCOL_VERSION;
  return value;
}

function toolValue(result) {
  return plain(typeof result === "string" ? new ToolResult(result) : result);
}

function cliValue(result) {
  if (result === undefined || result === null) return new CliResult().toValue();
  return plain(typeof result === "string" ? new CliResult(result) : result);
}

/** Runs a callback that has no answer to wait for: a fault in it is written to the log and nothing else happens. */
async function quietly(callback) {
  try {
    await callback();
  } catch (error) {
    if (error instanceof HostError && (error.code === "eof" || error.code === "io_error")) throw error;
    logFault(error);
  }
}

/** Drives a plugin over a `Wire` until the host closes the pipe or says `shutdown`. */
export async function serve(plugin, wire) {
  const ctx = new Ctx(wire);
  for (;;) {
    let request = ctx._pending.shift();
    if (request === undefined) {
      request = await wire.read();
      if (request === null) break;
    }
    if (typeof request !== "object" || Array.isArray(request)) continue;
    const { method } = request;
    const params = request.params !== null && typeof request.params === "object" && !Array.isArray(request.params) ? request.params : {};
    const requestId = request.id ?? null;
    const replyId = requestId ?? 1;
    if (method === "init") {
      await answer(wire, replyId, "init", async () => initValue(await plugin.init(ctx, new Init(params))));
    } else if (method === "command") {
      await answer(wire, replyId, "command", async () => {
        await plugin.command(ctx, params.id, params.pane ?? null);
        return { ok: true };
      });
    } else if (method === "open") {
      await answer(wire, replyId, "open", async () => ({ doc: plain(await plugin.open(ctx, { ...params })) }));
    } else if (method === "event") {
      const event = eventFrom(params);
      if (event !== null) await quietly(() => plugin.event(ctx, event));
      if (requestId !== null) await wire.write({ id: requestId, result: { ok: true } });
    } else if (method === "shutdown") {
      await quietly(() => plugin.shutdown(ctx));
      if (requestId !== null) await wire.write({ id: requestId, result: { ok: true } });
      break;
    } else if (method === "tool") {
      await answer(wire, replyId, "tool", async () => toolValue(await plugin.tool(ctx, params.name, params.arguments ?? null)));
    } else if (method === "cli") {
      await answer(wire, replyId, "cli", async () => cliValue(await plugin.cli(ctx, params.name, [...(params.args ?? [])])));
    } else if (requestId !== null) {
      await wire.write({ id: requestId, error: { code: ERR_UNKNOWN_METHOD, message: `unknown method \`${method}\`` } });
    }
  }
}

/** Runs a plugin over this process's stdin and stdout until the host closes the pipe or says `shutdown`; exits with 1 on a protocol error. */
export async function run(plugin) {
  const wire = stdioWire();
  let code = 0;
  try {
    await serve(plugin, wire);
  } catch (error) {
    process.stderr.write(`cursio-plugin: ${error}\n`);
    code = 1;
  }
  await new Promise((resolve) => process.stderr.write("", resolve));
  process.exit(code);
}
