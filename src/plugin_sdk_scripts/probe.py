# A plugin that uses every call of the SDK once, and the Rust probe of `plugin_sdk_scripts_tests.rs` does the same: both answer the same
# transcript and must write the same frames. It also prints and starts a program that prints, to see that neither reaches the wire.
import json
import subprocess
import sys

from cursio_plugin import (
    CliResult,
    CommandSpec,
    Doc,
    HostError,
    InitReply,
    Node,
    PanelSpec,
    Plugin,
    RailChip,
    Tone,
    ToolResult,
    run,
)


# What each kind of event is written down with: its fields, after `ts`, in this order, and `-` for one that the event does not have.
EVENT_FIELDS = {
    "pane_started": ("pane", "name", "cwd", "process", "parent"),
    "pane_exited": ("pane", "code"),
    "agent_state": ("pane", "state", "agent", "message", "task", "activity"),
    "subagent_wake": ("pane", "child", "wake_kind", "summary"),
    "command_started": ("pane",),
    "command_finished": ("pane", "exit", "duration_ms"),
    "cwd_changed": ("pane", "cwd"),
}


def document(title):
    return Doc(
        Node.col(
            [
                Node.card(title, [Node.text("one"), Node.badge("ok", Tone.GOOD), Node.progress(1.5, "p")]),
                Node.section("", [Node.kv([("k", "v")]), Node.rule("r"), Node.spacer(True)]),
                Node.list([Node.item("a", "A").detail("d").value("1").checked(True), Node.item("b", "B")]).selected("a"),
                Node.tabs("t1", [("t1", "One"), ("t2", "Two")]),
                Node.input("in", "typed", "hint"),
                Node.row([Node.button("Go", "go").tone(Tone.ACCENT), Node.button("Off", "off").disabled(True)]),
                Node.table(["A", "B"]).align(1, "end").text_row(["1", "2"]),
                Node.select("sel", "x", [("x", "X"), ("y", "Y")]),
                Node.switch("sw", "Switch", True, "flip"),
                Node.code("rs", "fn main() {}"),
                Node.diff("+a\n-b"),
                Node.md("**bold**"),
                Node.spinner("wait"),
                Node.status([Node.text("s")]),
            ]
        )
    ).id("main_panel").mode("screen")


class Probe(Plugin):
    def __init__(self):
        self.seen = []

    def init(self, ctx, init):
        label = init.setting_str("greeting") or "none"
        count = init.setting_f64("n")
        flag = init.setting_bool("on")
        return (
            InitReply()
            .with_events("pane_started", "pane_exited", "agent_state", "subagent_wake", "command_started", "command_finished", "cwd_changed")
            .with_rail_chip(RailChip("agents", "%s %d %s" % (label, count, "on" if flag else "off"), tone=Tone.GOOD, command="status"))
            .with_command(CommandSpec("all", "All", keywords=["a", "b"], description="d"))
            .with_panel(PanelSpec("main", "Main"))
        )

    def command(self, ctx, id, pane):
        if id == "all":
            self.all(ctx, pane)
        elif id == "report":
            ctx.toast(Tone.INFO, "events", ",".join(self.seen))
        else:
            raise HostError.unknown_method("unknown command `%s`" % id)

    def all(self, ctx, pane):
        print("stray line from print")
        subprocess.run([sys.executable, "-c", "print('stray line from a program')"])
        ctx.host_info()
        ctx.panes_list()
        ctx.panes_focused()
        ctx.panes_read(pane, 20)
        ctx.panes_send(pane, "ls", True)
        ctx.panes_keys(pane, ["Enter"])
        ctx.panes_spawn(name="w", cwd="/tmp", command="sh", parent=pane, idem="k")
        ctx.panes_close(9, True)
        ctx.agents_start(name="a", cwd="/tmp", command="sh -c x", prompt="go", parent=pane, idem="j")
        ctx.agents_prompt(10, "more")
        ctx.agents_wait(panes=[10], states=["done"], any=True, timeout_ms=500)
        ctx.agents_answer(10, option=2, label="Yes")
        ctx.agents_deny(10)
        ctx.agents_roster()
        ctx.agents_explain(10)
        ctx.kv_get("k")
        ctx.kv_get_str("k")
        ctx.kv_get_i64("n")
        ctx.kv_set("k", {"a": [1, 2]})
        ctx.kv_delete("k")
        ctx.settings_get()
        ctx.settings()
        ctx.log("info", "m")
        ctx.info("i")
        ctx.warn("w")
        ctx.error("e")
        ctx.ui_toast(Tone.GOOD, "t", "s")
        ctx.toast(Tone.WARN, "t2")
        ctx.ui_rail_set(RailChip("agents", "1", tone=Tone.ACCENT, command="status"))
        ctx.rail_set(RailChip("x", "2"))
        ctx.ui_rail_clear("agents")
        ctx.rail_clear("x")
        ctx.ui_panel_set("main", "T", document("Doc"))
        ctx.panel_set("main", None, Doc(Node.text("bare")))
        ctx.ui_open("https://example.com")
        ctx.open("/tmp/f")
        ctx.ui_compose_insert(pane, "hey")
        ctx.compose_insert(pane, "yo")
        ctx.call_raw("later.call", {"x": 1})
        try:
            ctx.call_raw("panes.send", {"pane": 1, "text": "x", "enter": False})
        except HostError as error:
            ctx.log("info", "caught %s %s" % (error.code, error.message))

    def event(self, ctx, event):
        fields = EVENT_FIELDS.get(event.kind)
        if fields is not None:
            self.seen.append(":".join([event.kind] + ["-" if event.get(key) is None else str(event.get(key)) for key in ("ts",) + fields]))

    def open(self, ctx, call):
        return document("open %s %s %s" % (call.id, call.path, call.pane))

    def tool(self, ctx, name, args):
        if name == "echo":
            return ToolResult("echo:%s" % json.dumps(args, sort_keys=True, separators=(",", ":")))
        raise HostError.refused("no tool called %s" % name)

    def cli(self, ctx, name, args):
        return CliResult.ok("hi " + " ".join(args))


if __name__ == "__main__":
    run(Probe())
