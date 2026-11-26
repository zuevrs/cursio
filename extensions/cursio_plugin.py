# cursio-plugin-sdk: 1.1
"""Single-file Python SDK for Cursio plugins.

A Cursio plugin is a program that the session server starts beside itself and talks to over stdin and
stdout with newline-delimited JSON-RPC messages. This file is copied into each Python plugin by
`cursio plugin new ID --python` (`src/cursio_plugin.py`): it needs Python 3.8 or newer and nothing else,
so a plugin has no build step, no pip and no network.

Every call from the host (`init`, `command`, `event`, ...) runs on your `Plugin` with a `Ctx` that can
call back into the host (`panes_*`, `agents_*`, `kv_*`, `settings_get`, `log`, `ui_*`) over the same
pipes before the callback returns. The program has one thread: a host call waits for its answer, and
what arrives meanwhile is kept and handled after the callback returns.

stdout is the wire. `run()` points `print()` and every program that your plugin starts at stderr (the
plugin's log, `cursio plugin logs ID`), so a stray line cannot break the protocol.

An exception in a callback is written to the log with its traceback and answered as an error of that call
(`plugin_error`); the plugin keeps running. A `HostError` that you raise is answered with its own code.

The names are the Rust SDK's (`src/cursio_plugin.rs`): the same host calls, the same events, the same
builders for the panel's document (`Doc`, `Node`).
"""

import json
import os
import sys
import traceback
from collections import deque

# Wire protocol version spoken by this SDK and checked during `init`.
PROTOCOL_VERSION = 1

# The stamp on line 1 of this file: its MAJOR number, and its MINOR number (`1.1` is MAJOR 1 and MINOR 1).
# A method that is new in this file raises the MINOR number, in every language of the SDK at once.
SDK_VERSION = 1
SDK_MINOR = 1

# Most bytes in one JSON line on stdin or stdout (256 KiB).
MAX_LINE_BYTES = 256 * 1024

ERR_REFUSED = "refused"
ERR_BUSY_TYPING = "busy_typing"
ERR_CAP_REACHED = "cap_reached"
ERR_UNKNOWN_METHOD = "unknown_method"
ERR_BAD_PARAMS = "bad_params"
ERR_TIMEOUT = "timeout"
ERR_NOT_YOURS = "not_yours"

# The events that a plugin can ask for in the reply to `init` (`events`).
EVENT_KINDS = (
    "pane_started",
    "pane_exited",
    "agent_state",
    "subagent_wake",
    "command_started",
    "command_finished",
    "cwd_changed",
)


class HostError(Exception):
    """A failed host call, or the error that a callback answers with: a short word in `code`, one line in `message`."""

    def __init__(self, code, message=""):
        Exception.__init__(self, "%s: %s" % (code, message))
        self.code = code
        self.message = message

    @classmethod
    def refused(cls, message):
        return cls(ERR_REFUSED, message)

    @classmethod
    def bad_params(cls, message):
        return cls(ERR_BAD_PARAMS, message)

    @classmethod
    def unknown_method(cls, message):
        return cls(ERR_UNKNOWN_METHOD, message)

    @classmethod
    def timeout(cls, message):
        return cls(ERR_TIMEOUT, message)


class Obj(dict):
    """A dict that a reply of the host comes in. Its keys can be read as attributes too, and a key that is not there is `None`."""

    def __getattr__(self, name):
        if name.startswith("__"):
            raise AttributeError(name)
        return self.get(name)


def _wrap(value):
    if isinstance(value, dict) and not isinstance(value, Obj):
        return Obj((key, _wrap(item)) for key, item in value.items())
    if isinstance(value, list):
        return [_wrap(item) for item in value]
    return value


def _plain(value):
    """The JSON value of something that a builder made, or the value itself."""
    if hasattr(value, "to_dict"):
        return value.to_dict()
    if hasattr(value, "to_value"):
        return value.to_value()
    return value


class Tone:
    """Semantic colour words that the window maps to the active theme."""

    NEUTRAL = "neutral"
    ACCENT = "accent"
    GOOD = "good"
    WARN = "warn"
    BAD = "bad"
    INFO = "info"


# ---- What `init` brings and what it answers ---------------------------------------------------------


class Init(Obj):
    """The parameters of `init`: `protocol`, `id`, `dir`, `data_dir`, `settings` and `machine`."""

    def setting(self, key, default=None):
        return (self.get("settings") or {}).get(key, default)

    def setting_str(self, key):
        value = self.setting(key)
        return value if isinstance(value, str) else None

    def setting_bool(self, key):
        value = self.setting(key)
        return value if isinstance(value, bool) else None

    def setting_f64(self, key):
        value = self.setting(key)
        return float(value) if isinstance(value, (int, float)) and not isinstance(value, bool) else None


class RailChip:
    """A live status chip in the rail and the window's status bar. `tone` is a `Tone`; `command` is run when the chip is clicked."""

    def __init__(self, id, label, tone=None, command=None):
        self.id = id
        self.label = label
        self.tone = tone
        self.command = command

    def to_dict(self):
        out = {"id": self.id, "label": self.label}
        if self.tone is not None:
            out["tone"] = self.tone
        if self.command is not None:
            out["command"] = self.command
        return out


class CommandSpec:
    """A palette command (`Cmd-P`) that the plugin adds on top of `plugin.toml`."""

    def __init__(self, id, title, keywords=None, description=None):
        self.id = id
        self.title = title
        self.keywords = list(keywords or [])
        self.description = description

    def to_dict(self):
        out = {"id": self.id, "title": self.title}
        if self.keywords:
            out["keywords"] = list(self.keywords)
        if self.description is not None:
            out["description"] = self.description
        return out


class PanelSpec:
    """A panel of the right-hand dock (`Files | Changes | <Panel>`)."""

    def __init__(self, id, title):
        self.id = id
        self.title = title

    def to_dict(self):
        return {"id": self.id, "title": self.title}


class InitReply:
    """What `init` answers: commands, rail chips, panels and the events that the plugin wants to be told of."""

    def __init__(self, commands=None, rail_chips=None, panels=None, events=None):
        self.commands = list(commands or [])
        self.rail_chips = list(rail_chips or [])
        self.panels = list(panels or [])
        self.events = list(events or [])

    def with_events(self, *names):
        self.events.extend(names)
        return self

    def with_rail_chip(self, chip):
        self.rail_chips.append(chip)
        return self

    def with_command(self, command):
        self.commands.append(command)
        return self

    def with_panel(self, panel):
        self.panels.append(panel)
        return self

    def to_dict(self):
        return {
            "protocol": PROTOCOL_VERSION,
            "commands": [_plain(item) for item in self.commands],
            "rail_chips": [_plain(item) for item in self.rail_chips],
            "panels": [_plain(item) for item in self.panels],
            "events": list(self.events),
        }


# ---- Events -------------------------------------------------------------------------------------------


class Event(Obj):
    """A workspace event: `kind` is one of `EVENT_KINDS` and the other keys are its fields (`pane`, `ts`, `state`, ...)."""


def _event_from(params):
    if not isinstance(params, dict) or not isinstance(params.get("kind"), str):
        return None
    data = dict(params)
    if data["kind"] == "subagent_wake":
        if "pane" not in data and "parent" in data:
            data["pane"] = data["parent"]
        if "wake_kind" not in data and "wake" in data:
            data["wake_kind"] = data["wake"]
        data.setdefault("wake_kind", "")
        data.setdefault("summary", "")
    elif data["kind"] == "pane_started":
        data.setdefault("process", "")
    return Event(_wrap(data))


# ---- The document of a panel (`Doc` and `Node`) -------------------------------------------------------


class Node:
    """One node of the declarative surface that a panel draws (`col`, `row`, `card`, `list`, `item`, ...).

    The builders change the node and give it back, so they chain: `Node.card("Agents", [Node.text("none")])`.
    """

    def __init__(self, kind):
        self._id = None
        self._kind = kind
        self._props = {}
        self._children = []

    @staticmethod
    def custom(kind):
        return Node(kind)

    def id(self, id):
        self._id = id
        return self

    def prop(self, key, value):
        self._props[key] = value
        return self

    def tone(self, tone):
        self._props["tone"] = tone
        return self

    def on_click(self, action):
        self._props["actions"] = {"click": action}
        return self

    def child(self, node):
        self._children.append(node)
        return self

    def children(self, nodes):
        self._children.extend(nodes)
        return self

    @staticmethod
    def col(children):
        return Node("col").children(children)

    @staticmethod
    def row(children):
        return Node("row").children(children)

    @staticmethod
    def card(head, children):
        node = Node("card").children(children)
        if head:
            node._props["head"] = head
        return node

    @staticmethod
    def section(head, children):
        node = Node("section").children(children)
        if head:
            node._props["head"] = head
        return node

    @staticmethod
    def text(text):
        return Node("text").prop("text", text)

    @staticmethod
    def markdown(text):
        return Node("md").prop("text", text)

    @staticmethod
    def md(text):
        return Node.markdown(text)

    @staticmethod
    def code(lang, text):
        node = Node("code").prop("text", text)
        if lang:
            node._props["lang"] = lang
        return node

    @staticmethod
    def diff(text):
        return Node("diff").prop("text", text)

    @staticmethod
    def kv(pairs):
        return Node("kv").prop("items", [{"k": key, "v": value} for key, value in pairs])

    @staticmethod
    def badge(text, tone):
        return Node("badge").prop("text", text).tone(tone)

    @staticmethod
    def list(items):
        return Node("list").children(items)

    def selected(self, id):
        self._props["selected"] = id
        return self

    @staticmethod
    def item(id, label):
        return Node("item").id(id).prop("label", label)

    def detail(self, detail):
        self._props["detail"] = detail
        return self

    def value(self, value):
        self._props["value"] = value
        return self

    def checked(self, checked):
        if checked:
            self._props["icon"] = "check"
        else:
            self._props.pop("icon", None)
        return self

    @staticmethod
    def tabs(active, items):
        return Node("tabs").prop("active", active).prop("items", [{"id": key, "label": label} for key, label in items])

    @staticmethod
    def input(id, text, placeholder):
        return Node("input").id(id).prop("text", text).prop("placeholder", placeholder)

    @staticmethod
    def status(children):
        return Node("status").children(children)

    @staticmethod
    def spinner(label):
        return Node("spinner").prop("label", label)

    @staticmethod
    def progress(value, label):
        return Node("progress").prop("value", max(0.0, min(1.0, float(value)))).prop("label", label)

    @staticmethod
    def rule(label=None):
        node = Node("rule")
        if label:
            node._props["label"] = label
        return node

    @staticmethod
    def spacer(grow=False):
        node = Node("spacer")
        if grow:
            node._props["grow"] = True
        return node

    @staticmethod
    def button(label, action):
        return Node("button").prop("label", label).on_click(action)

    def disabled(self, disabled):
        self._props["disabled"] = bool(disabled)
        return self

    @staticmethod
    def table(cols):
        return Node("table").prop("cols", [{"label": label} for label in cols])

    def align(self, index, how):
        cols = self._props.get("cols")
        if isinstance(cols, list) and 0 <= index < len(cols):
            cols[index]["align"] = how
        return self

    def text_row(self, cells):
        rows = self._props.get("rows")
        if not isinstance(rows, list):
            rows = []
            self._props["rows"] = rows
        rows.append([str(cell) for cell in cells])
        return self

    @staticmethod
    def select(id, value, choices):
        return Node("select").id(id).prop("value", value).prop("choices", [{"id": key, "label": label} for key, label in choices])

    @staticmethod
    def switch(id, label, on, action):
        return Node("switch").id(id).prop("label", label).prop("value", bool(on)).on_click(action)

    def _copy(self):
        node = Node(self._kind)
        node._id = self._id
        node._props = self._props
        node._children = self._children
        return node

    def to_value(self):
        return self._numbered(None, [1])

    def _numbered(self, forced_id, counter):
        if forced_id is not None:
            node_id = forced_id
        elif self._id is not None:
            node_id = self._id
        else:
            node_id = "n%d" % counter[0]
            counter[0] += 1
        children = [child._numbered(None, counter) for child in self._children]
        out = {"id": node_id, "k": self._kind}
        if self._props:
            out["p"] = dict(self._props)
        if children:
            out["c"] = children
        return out


class Doc:
    """The document of a panel (`ui_panel_set`) and of an opener (`Plugin.open`): a root `Node` with an id and a mode."""

    def __init__(self, root):
        self._id = "panel"
        self._mode = "inline"
        self._root = root

    def id(self, id):
        self._id = id
        return self

    def mode(self, mode):
        self._mode = mode
        return self

    def root(self):
        return self._root

    def to_value(self):
        main_id = "root" if self._id == "main" else "main"
        if self._root._kind == "col" and self._root._id is None:
            main_node = self._root._copy().id(main_id)
        else:
            main_node = Node.col([self._root]).id(main_id)
        main_value = main_node._numbered(main_id, [1])
        root_value = self._root.to_value()
        return {
            "id": self._id,
            "mode": self._mode,
            "listen": True,
            "k": root_value["k"],
            "p": root_value.get("p", {}),
            "c": root_value.get("c", []),
            "ops": [["add", main_id, self._id, None, main_value]],
        }


# ---- What a tool and a CLI command answer -------------------------------------------------------------


class ToolResult:
    """The answer of `Plugin.tool`: blocks of text, and `is_error` when the tool ended in an error of its own."""

    def __init__(self, text="", is_error=False):
        self.content = [{"type": "text", "text": text}]
        self.is_error = is_error

    @classmethod
    def json(cls, value):
        return cls(json.dumps(value, indent=2, ensure_ascii=False))

    @classmethod
    def error(cls, text):
        return cls(text, True)

    def to_dict(self):
        out = {"content": list(self.content)}
        if self.is_error:
            out["is_error"] = True
        return out


class CliResult:
    """The answer of `Plugin.cli`: what `cursio plugin run ID NAME` prints, and the code it ends with."""

    def __init__(self, stdout="", stderr=None, code=0):
        self.stdout = stdout
        self.stderr = stderr
        self.code = code

    @classmethod
    def ok(cls, stdout):
        return cls(stdout)

    @classmethod
    def err(cls, code, stderr):
        return cls("", stderr, code)

    def to_dict(self):
        out = {"stdout": self.stdout, "code": self.code}
        if self.stderr is not None:
            out["stderr"] = self.stderr
        return out


# ---- The plugin ---------------------------------------------------------------------------------------


class Plugin:
    """Subclass it, give `run` an instance in `if __name__ == "__main__":`. Every callback is optional."""

    def init(self, ctx, init):
        """Called once when the host starts the plugin. Returns an `InitReply`: commands, rail chips, panels, event names."""
        return InitReply()

    def command(self, ctx, id, pane):
        """Called when the person runs one of the plugin's commands; `pane` is the focused pane, if any."""
        raise HostError.unknown_method("unknown command `%s`" % id)

    def event(self, ctx, event):
        """Called when an event that `init` asked for happens."""

    def open(self, ctx, call):
        """Called when the person chose `Open with` for one of the plugin's `[[openers]]`: `call.id`, `call.path`, `call.pane`. Returns a `Doc`."""
        raise HostError.unknown_method("no way to open files with `%s`" % call.id)

    def shutdown(self, ctx):
        """Called just before the host stops the plugin cleanly."""

    def tool(self, ctx, name, args):
        """Called when an agent uses one of the plugin's `[[tools]]`. Returns a `ToolResult`, or the text of one."""
        raise HostError.unknown_method("unknown tool `%s`" % name)

    def cli(self, ctx, name, args):
        """Called by `cursio plugin run ID NAME [args...]` (`[[cli]]`). Returns a `CliResult`, or the text of its stdout."""
        raise HostError.unknown_method("unknown cli command `%s`" % name)


# ---- Host calls ---------------------------------------------------------------------------------------


def _given(**fields):
    return dict((key, value) for key, value in fields.items() if value is not None)


class Ctx:
    """The client of the host's calls that every callback is given.

    A call writes a request and waits for the answer that has its id; requests that arrive while it waits are kept
    and handled, in order, once the callback has returned. A call that the host refuses raises `HostError`.
    """

    def __init__(self, reader, writer):
        self._reader = reader
        self._writer = writer
        self._next_id = 0
        self._pending = deque()

    def _encode(self, frame):
        try:
            line = json.dumps(frame, separators=(",", ":"), ensure_ascii=False, allow_nan=False).encode("utf-8", "replace")
        except (TypeError, ValueError) as error:
            raise HostError(ERR_BAD_PARAMS, "cannot write as JSON: %s" % error)
        if len(line) > MAX_LINE_BYTES:
            raise HostError(ERR_CAP_REACHED, "outgoing JSON-RPC line (%d B) exceeds %d B" % (len(line), MAX_LINE_BYTES))
        return line

    def _write(self, line):
        try:
            self._writer.write(line + b"\n")
            self._writer.flush()
        except (OSError, ValueError) as error:
            raise HostError("io_error", str(error))

    def _send(self, frame):
        self._write(self._encode(frame))

    def _read(self):
        """The next frame the host sent, or `None` when it closed the pipe."""
        while True:
            try:
                raw = self._reader.readline(MAX_LINE_BYTES + 1)
            except (OSError, ValueError) as error:
                raise HostError("io_error", str(error))
            if not raw:
                return None
            if len(raw) > MAX_LINE_BYTES and not raw.endswith(b"\n"):
                raise HostError(ERR_CAP_REACHED, "incoming JSON-RPC line exceeds %d B limit" % MAX_LINE_BYTES)
            try:
                text = raw.decode("utf-8").strip()
            except UnicodeDecodeError as error:
                raise HostError(ERR_BAD_PARAMS, "invalid UTF-8 in JSON-RPC line: %s" % error)
            if not text:
                continue
            try:
                return json.loads(text)
            except ValueError as error:
                raise HostError(ERR_BAD_PARAMS, str(error))

    def call_raw(self, method, params=None):
        """Sends any call to the host and waits for its answer: the `result`, or `HostError` for an `error`."""
        self._next_id += 1
        request_id = self._next_id
        self._send({"id": request_id, "method": method, "params": {} if params is None else params})
        while True:
            frame = self._read()
            if frame is None:
                raise HostError("eof", "host closed pipe while waiting for `%s`" % method)
            if not isinstance(frame, dict):
                continue
            if "method" in frame:
                self._pending.append(frame)
                continue
            if frame.get("id") == request_id:
                error = frame.get("error")
                if error:
                    raise HostError(error.get("code", "plugin_error"), error.get("message", ""))
                return _wrap(frame.get("result"))

    def host_info(self):
        """The server's version, build stamp, safe-mode flag and machine name (`host.info`)."""
        return self.call_raw("host.info", {})

    def panes_list(self):
        """Every open pane (`panes.list`)."""
        return self.call_raw("panes.list", {})["panes"]

    def panes_focused(self):
        """The id of the focused pane, or `None` (`panes.focused`)."""
        return self.call_raw("panes.focused", {}).get("pane")

    def panes_read(self, pane, lines=None):
        """The last `lines` of the screen and scrollback of a pane, as text (`panes.read`)."""
        return self.call_raw("panes.read", dict(_given(lines=lines), pane=pane))["text"]

    def panes_send(self, pane, text, enter=True):
        """Types `text` into a pane that this plugin started, and presses Return when `enter` (`panes.send`)."""
        self.call_raw("panes.send", {"pane": pane, "text": text, "enter": bool(enter)})

    def panes_keys(self, pane, keys):
        """Sends keys (`Enter`, `Escape`, `C-c`, ...) to a pane that this plugin started (`panes.keys`)."""
        self.call_raw("panes.keys", {"pane": pane, "keys": list(keys)})

    def panes_spawn(self, opts=None, **fields):
        """Starts a pane that this plugin owns; `name`, `cwd`, `command`, `parent` and `idem` are all optional. Returns its id (`panes.spawn`)."""
        return self.call_raw("panes.spawn", _given(**dict(opts or {}, **fields)))["pane"]

    def panes_close(self, pane, subtree=False):
        """Closes a pane that this plugin owns, and its helpers when `subtree` (`panes.close`)."""
        self.call_raw("panes.close", {"pane": pane, "subtree": bool(subtree)})

    def agents_start(self, opts=None, **fields):
        """Starts an agent in a pane that this plugin owns: `command`, `prompt`, `name`, `cwd`, `parent`, `idem`. Returns its pane (`agents.start`)."""
        return self.call_raw("agents.start", _given(**dict(opts or {}, **fields)))["pane"]

    def agents_prompt(self, pane, text):
        """Sends a prompt to an agent pane that this plugin owns (`agents.prompt`)."""
        self.call_raw("agents.prompt", {"pane": pane, "text": text})

    def agents_wait(self, opts=None, **fields):
        """Waits for agent panes to reach states: `panes`, `states`, `any` (False: all of them), `timeout_ms` (`agents.wait`)."""
        given = dict(opts or {}, **fields)
        params = {"panes": list(given.get("panes") or []), "any": bool(given.get("any", False))}
        if given.get("states"):
            params["states"] = list(given["states"])
        if given.get("timeout_ms") is not None:
            params["timeout_ms"] = given["timeout_ms"]
        return self.call_raw("agents.wait", params)

    def agents_answer(self, pane, option=None, label=None):
        """Answers a pending question in an agent pane that this plugin owns (`agents.answer`)."""
        return self.call_raw("agents.answer", dict(_given(option=option, label=label), pane=pane))

    def agents_deny(self, pane):
        """Says No to what a helper's agent pane asks to be allowed. The refusal is the agent's own, and no answer that lets the helper go on can be sent this way (`agents.answer` with `deny`)."""
        return self.call_raw("agents.answer", {"pane": pane, "deny": True})

    def agents_roster(self):
        """The active agents of the panes (`agents.roster`)."""
        return self.call_raw("agents.roster", {})

    def agents_explain(self, pane=None):
        """The signals behind the state of one pane, or of every pane (`agents.explain`)."""
        return self.call_raw("agents.explain", _given(pane=pane))["explained"]

    def kv_get(self, key):
        """A value of the plugin's own store, or `None` (`kv.get`)."""
        return self.call_raw("kv.get", {"key": key}).get("value")

    def kv_get_str(self, key):
        value = self.kv_get(key)
        return value if isinstance(value, str) else None

    def kv_get_i64(self, key):
        value = self.kv_get(key)
        return value if isinstance(value, int) and not isinstance(value, bool) else None

    def kv_set(self, key, value):
        """Writes a JSON value to the plugin's own store (`kv.set`, 1 MiB at most)."""
        self.call_raw("kv.set", {"key": key, "value": value})

    def kv_delete(self, key):
        self.call_raw("kv.delete", {"key": key})

    def settings_get(self):
        """The plugin's settings, from `plugin.toml` and `config.toml` (`settings.get`)."""
        return self.call_raw("settings.get", {})["settings"]

    def settings(self):
        return self.settings_get()

    def log(self, level, message):
        """Appends a line to the plugin's log (`log`)."""
        self.call_raw("log", {"level": level, "message": message})

    def info(self, message):
        self.log("info", message)

    def warn(self, message):
        self.log("warn", message)

    def error(self, message):
        self.log("error", message)

    def ui_toast(self, level, title, sub=None):
        """Shows a short note in the windows; `level` is a `Tone` (`ui.toast`)."""
        self.call_raw("ui.toast", dict(_given(sub=sub), level=level, title=title))

    def toast(self, level, title, sub=None):
        self.ui_toast(level, title, sub)

    def ui_rail_set(self, chip):
        """Sets or updates one of the plugin's rail chips (`ui.rail.set`)."""
        self.call_raw("ui.rail.set", _plain(chip))

    def rail_set(self, chip):
        self.ui_rail_set(chip)

    def ui_rail_clear(self, id):
        self.call_raw("ui.rail.clear", {"id": id})

    def rail_clear(self, id):
        self.ui_rail_clear(id)

    def ui_panel_set(self, id, title, content):
        """Draws the document of one of the plugin's panels; `content` is a `Doc` (`ui.panel.set`)."""
        self.call_raw("ui.panel.set", dict(_given(title=title), id=id, content=_plain(content)))

    def panel_set(self, id, title, content):
        self.ui_panel_set(id, title, content)

    def ui_open(self, path_or_url):
        """Opens a file or an `https://` address in the window (`ui.open`)."""
        self.call_raw("ui.open", {"path_or_url": path_or_url})

    def open(self, path_or_url):
        self.ui_open(path_or_url)

    def ui_compose_insert(self, pane, text):
        """Puts words on the composer line of the chat in `pane`, never sent: the person reads them and sends them or not (`ui.compose.insert`)."""
        self.call_raw("ui.compose.insert", {"pane": pane, "text": text})

    def compose_insert(self, pane, text):
        self.ui_compose_insert(pane, text)


# ---- The loop -----------------------------------------------------------------------------------------


def _answer(ctx, request_id, what, make):
    """Runs a callback that has an answer and writes the answer: `make()` is its result as a JSON value."""
    try:
        line = ctx._encode({"id": request_id, "result": make()})
    except HostError as error:
        if error.code in ("eof", "io_error"):
            raise
        ctx._send({"id": request_id, "error": {"code": error.code, "message": error.message}})
    except Exception as error:
        sys.stderr.write(traceback.format_exc())
        sys.stderr.flush()
        message = "%s in %s: %s" % (type(error).__name__, what, error)
        ctx._send({"id": request_id, "error": {"code": "plugin_error", "message": message}})
    else:
        ctx._write(line)


def _init_value(reply):
    if reply is None:
        reply = InitReply()
    value = dict(_plain(reply))
    value["protocol"] = PROTOCOL_VERSION
    return value


def _tool_value(result):
    if isinstance(result, str):
        result = ToolResult(result)
    return _plain(result)


def _cli_value(result):
    if result is None:
        result = CliResult()
    elif isinstance(result, str):
        result = CliResult(result)
    return _plain(result)


def serve(plugin, reader, writer):
    """Drives a plugin over a binary reader and writer until the host closes the pipe or says `shutdown`."""
    ctx = Ctx(reader, writer)
    while True:
        if ctx._pending:
            request = ctx._pending.popleft()
        else:
            request = ctx._read()
            if request is None:
                break
        if not isinstance(request, dict):
            continue
        method = request.get("method")
        params = request.get("params")
        if not isinstance(params, dict):
            params = {}
        request_id = request.get("id")
        reply_id = 1 if request_id is None else request_id
        if method == "init":
            _answer(ctx, reply_id, "init", lambda: _init_value(plugin.init(ctx, Init(_wrap(params)))))
        elif method == "command":
            def run_command():
                plugin.command(ctx, params.get("id"), params.get("pane"))
                return {"ok": True}
            _answer(ctx, reply_id, "command", run_command)
        elif method == "open":
            _answer(ctx, reply_id, "open", lambda: {"doc": _plain(plugin.open(ctx, Obj(_wrap(params))))})
        elif method == "event":
            event = _event_from(params)
            if event is not None:
                try:
                    plugin.event(ctx, event)
                except HostError as error:
                    if error.code in ("eof", "io_error"):
                        raise
                    sys.stderr.write("cursio-plugin: event: %s\n" % error)
                except Exception:
                    sys.stderr.write(traceback.format_exc())
                    sys.stderr.flush()
            if request_id is not None:
                ctx._send({"id": request_id, "result": {"ok": True}})
        elif method == "shutdown":
            try:
                plugin.shutdown(ctx)
            except HostError as error:
                if error.code in ("eof", "io_error"):
                    raise
            except Exception:
                sys.stderr.write(traceback.format_exc())
                sys.stderr.flush()
            if request_id is not None:
                ctx._send({"id": request_id, "result": {"ok": True}})
            break
        elif method == "tool":
            _answer(ctx, reply_id, "tool", lambda: _tool_value(plugin.tool(ctx, params.get("name"), params.get("arguments"))))
        elif method == "cli":
            _answer(ctx, reply_id, "cli", lambda: _cli_value(plugin.cli(ctx, params.get("name"), list(params.get("args") or []))))
        elif request_id is not None:
            ctx._send({"id": request_id, "error": {"code": ERR_UNKNOWN_METHOD, "message": "unknown method `%s`" % method}})


def _take_stdio():
    """The wire, kept apart: what the plugin or a program it starts writes to stdout goes to stderr, and a program it starts reads nothing of the host's lines."""
    reader = sys.stdin.buffer
    writer = sys.stdout.buffer
    try:
        sys.stdout.flush()
        writer = os.fdopen(os.dup(1), "wb")
        os.dup2(2, 1)
        reader = os.fdopen(os.dup(0), "rb")
        quiet = os.open(os.devnull, os.O_RDONLY)
        os.dup2(quiet, 0)
        os.close(quiet)
    except (OSError, ValueError, AttributeError):
        pass
    sys.stdout = sys.stderr
    return reader, writer


def run(plugin):
    """Runs a plugin over this process's stdin and stdout until the host closes the pipe or says `shutdown`; exits with 1 on a protocol error."""
    reader, writer = _take_stdio()
    try:
        serve(plugin, reader, writer)
    except HostError as error:
        sys.stderr.write("cursio-plugin: %s\n" % error)
        sys.stderr.flush()
        sys.exit(1)
