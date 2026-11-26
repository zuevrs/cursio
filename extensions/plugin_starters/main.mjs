// Counts the agents that are working and shows the count as a chip in the rail.
//
// Cursio starts this program beside its session server and talks to it over stdin and stdout; `cursio_plugin.mjs`, beside this
// file, does the talking. There is nothing to build: edit the program, then `cursio plugin reload <id>`.

import { InitReply, Plugin, RailChip, Tone, run } from "./cursio_plugin.mjs";

class MyPlugin extends Plugin {
  id = "plugin";
  states = new Map();

  workingCount() {
    return [...this.states.values()].filter((state) => state === "working").length;
  }

  chip() {
    const n = this.workingCount();
    return new RailChip("agents", `${n} working`, { tone: n > 0 ? Tone.ACCENT : Tone.NEUTRAL, command: "status" });
  }

  async init(ctx, init) {
    this.id = init.id;
    await ctx.info(`started ${init.id} in ${init.dir}`);
    return new InitReply({ events: ["agent_state", "pane_exited"], railChips: [this.chip()] });
  }

  async command(ctx, id, pane) {
    if (id === "status") {
      const message = `${this.id}: ${this.workingCount()} working, ${this.states.size} tracked`;
      await ctx.info(message);
      await ctx.toast(Tone.INFO, message);
    }
  }

  async event(ctx, event) {
    if (event.kind === "agent_state") this.states.set(event.pane, event.state);
    else if (event.kind === "pane_exited") this.states.delete(event.pane);
    else return;
    await ctx.railSet(this.chip());
  }
}

run(new MyPlugin());
