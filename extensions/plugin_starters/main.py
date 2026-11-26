"""Counts the agents that are working and shows the count as a chip in the rail.

Cursio starts this program beside its session server and talks to it over stdin and stdout; `cursio_plugin.py`, beside this
file, does the talking. There is nothing to build: edit the program, then `cursio plugin reload <id>`.
"""

from cursio_plugin import InitReply, Plugin, RailChip, Tone, run


class MyPlugin(Plugin):
    def __init__(self):
        self.id = "plugin"
        self.states = {}

    def working_count(self):
        return sum(1 for state in self.states.values() if state == "working")

    def chip(self):
        n = self.working_count()
        return RailChip("agents", "%d working" % n, Tone.ACCENT if n > 0 else Tone.NEUTRAL, "status")

    def init(self, ctx, init):
        self.id = init.id
        ctx.info("started %s in %s" % (init.id, init.dir))
        return InitReply(events=["agent_state", "pane_exited"], rail_chips=[self.chip()])

    def command(self, ctx, id, pane):
        if id == "status":
            message = "%s: %d working, %d tracked" % (self.id, self.working_count(), len(self.states))
            ctx.info(message)
            ctx.toast(Tone.INFO, message)

    def event(self, ctx, event):
        if event.kind == "agent_state":
            self.states[event.pane] = event.state
        elif event.kind == "pane_exited":
            self.states.pop(event.pane, None)
        else:
            return
        ctx.rail_set(self.chip())


if __name__ == "__main__":
    run(MyPlugin())
