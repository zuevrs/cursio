// A plugin that uses every call of the SDK once, and the Rust probe of `plugin_sdk_scripts_tests.rs` does the same: both answer the same
// transcript and must write the same frames. It also prints and starts a program that prints, to see that neither reaches the wire.
import { execFileSync } from "node:child_process";
import { CliResult, CommandSpec, Doc, HostError, InitReply, Node, PanelSpec, Plugin, RailChip, Tone, ToolResult, run } from "./cursio_plugin.mjs";

// What each kind of event is written down with: its fields, after `ts`, in this order, and `-` for one that the event does not have.
const EVENT_FIELDS = {
  pane_started: ["pane", "name", "cwd", "process", "parent"],
  pane_exited: ["pane", "code"],
  agent_state: ["pane", "state", "agent", "message", "task", "activity"],
  subagent_wake: ["pane", "child", "wake_kind", "summary"],
  command_started: ["pane"],
  command_finished: ["pane", "exit", "duration_ms"],
  cwd_changed: ["pane", "cwd"],
};

function document(title) {
  return new Doc(
    Node.col([
      Node.card(title, [Node.text("one"), Node.badge("ok", Tone.GOOD), Node.progress(1.5, "p")]),
      Node.section("", [Node.kv([["k", "v"]]), Node.rule("r"), Node.spacer(true)]),
      Node.list([Node.item("a", "A").detail("d").value("1").checked(true), Node.item("b", "B")]).selected("a"),
      Node.tabs("t1", [["t1", "One"], ["t2", "Two"]]),
      Node.input("in", "typed", "hint"),
      Node.row([Node.button("Go", "go").tone(Tone.ACCENT), Node.button("Off", "off").disabled(true)]),
      Node.table(["A", "B"]).align(1, "end").textRow(["1", "2"]),
      Node.select("sel", "x", [["x", "X"], ["y", "Y"]]),
      Node.switch("sw", "Switch", true, "flip"),
      Node.code("rs", "fn main() {}"),
      Node.diff("+a\n-b"),
      Node.md("**bold**"),
      Node.spinner("wait"),
      Node.status([Node.text("s")]),
    ]),
  )
    .id("main_panel")
    .mode("screen");
}

class Probe extends Plugin {
  seen = [];

  async init(ctx, init) {
    const label = init.settingStr("greeting") ?? "none";
    const count = init.settingF64("n");
    const flag = init.settingBool("on");
    return new InitReply()
      .withEvents("pane_started", "pane_exited", "agent_state", "subagent_wake", "command_started", "command_finished", "cwd_changed")
      .withRailChip(new RailChip("agents", `${label} ${count} ${flag ? "on" : "off"}`, { tone: Tone.GOOD, command: "status" }))
      .withCommand(new CommandSpec("all", "All", { keywords: ["a", "b"], description: "d" }))
      .withPanel(new PanelSpec("main", "Main"));
  }

  async command(ctx, id, pane) {
    if (id === "all") await this.all(ctx, pane);
    else if (id === "report") await ctx.toast(Tone.INFO, "events", this.seen.join(","));
    else throw HostError.unknownMethod(`unknown command \`${id}\``);
  }

  async all(ctx, pane) {
    console.log("stray line from console.log");
    process.stdout.write("stray line from process.stdout\n");
    execFileSync(process.execPath, ["-e", "console.log('stray line from a program')"], { stdio: ["ignore", "pipe", "inherit"] });
    await ctx.hostInfo();
    await ctx.panesList();
    await ctx.panesFocused();
    await ctx.panesRead(pane, 20);
    await ctx.panesSend(pane, "ls", true);
    await ctx.panesKeys(pane, ["Enter"]);
    await ctx.panesSpawn({ name: "w", cwd: "/tmp", command: "sh", parent: pane, idem: "k" });
    await ctx.panesClose(9, true);
    await ctx.agentsStart({ name: "a", cwd: "/tmp", command: "sh -c x", prompt: "go", parent: pane, idem: "j" });
    await ctx.agentsPrompt(10, "more");
    await ctx.agentsWait({ panes: [10], states: ["done"], any: true, timeout_ms: 500 });
    await ctx.agentsAnswer(10, 2, "Yes");
    await ctx.agentsDeny(10);
    await ctx.agentsRoster();
    await ctx.agentsExplain(10);
    await ctx.kvGet("k");
    await ctx.kvGetStr("k");
    await ctx.kvGetI64("n");
    await ctx.kvSet("k", { a: [1, 2] });
    await ctx.kvDelete("k");
    await ctx.settingsGet();
    await ctx.settings();
    await ctx.log("info", "m");
    await ctx.info("i");
    await ctx.warn("w");
    await ctx.error("e");
    await ctx.uiToast(Tone.GOOD, "t", "s");
    await ctx.toast(Tone.WARN, "t2");
    await ctx.uiRailSet(new RailChip("agents", "1", { tone: Tone.ACCENT, command: "status" }));
    await ctx.railSet(new RailChip("x", "2"));
    await ctx.uiRailClear("agents");
    await ctx.railClear("x");
    await ctx.uiPanelSet("main", "T", document("Doc"));
    await ctx.panelSet("main", null, new Doc(Node.text("bare")));
    await ctx.uiOpen("https://example.com");
    await ctx.open("/tmp/f");
    await ctx.uiComposeInsert(pane, "hey");
    await ctx.composeInsert(pane, "yo");
    await ctx.callRaw("later.call", { x: 1 });
    try {
      await ctx.callRaw("panes.send", { pane: 1, text: "x", enter: false });
    } catch (error) {
      if (!(error instanceof HostError)) throw error;
      await ctx.log("info", `caught ${error.code} ${error.message}`);
    }
  }

  async event(ctx, event) {
    const fields = EVENT_FIELDS[event.kind];
    if (fields) this.seen.push([event.kind, ...["ts", ...fields].map((key) => event[key] ?? "-")].join(":"));
  }

  async open(ctx, call) {
    return document(`open ${call.id} ${call.path} ${call.pane}`);
  }

  async tool(ctx, name, args) {
    if (name === "echo") return new ToolResult(`echo:${JSON.stringify(args, Object.keys(args).sort())}`);
    throw HostError.refused(`no tool called ${name}`);
  }

  async cli(ctx, name, args) {
    return CliResult.ok(`hi ${args.join(" ")}`);
  }
}

run(new Probe());
