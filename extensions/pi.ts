// cursio-extension: 1
//
// Tells Cursio how pi is: at work, waiting for you, done. `cursio hooks install pi`
// put this file here, and `cursio hooks uninstall pi` takes it out again.
//
// It says nothing anywhere but in a pane of Cursio, which says it can hear it
// (WARP_CLI_AGENT_PROTOCOL_VERSION in the environment). What is said is what
// Warp made up for agents to tell a terminal: one escape sequence to the
// terminal, with a line of JSON in it.
import { writeFileSync } from "node:fs";
import { basename } from "node:path";

export default function (pi: any) {
  if (!process.env.WARP_CLI_AGENT_PROTOCOL_VERSION) return;

  let session = "";
  let asked = "";
  let ended: any[] = [];

  const short = (text: unknown, most = 200): string => {
    const flat = String(text ?? "").replace(/\s+/g, " ").trim();
    return flat.length > most ? flat.slice(0, most - 3) + "..." : flat;
  };

  const say = (event: string, more: Record<string, unknown> = {}) => {
    try {
      const cwd = process.cwd();
      const report = { v: 1, agent: "pi", event, session_id: session, cwd, project: basename(cwd), ...more };
      writeFileSync("/dev/tty", "\x1b]777;notify;warp://cli-agent;" + JSON.stringify(report) + "\x07");
    } catch {
      // No terminal to tell: nothing is lost by it.
    }
  };

  // What the agent answered last, and whether that was a failure.
  const lastAnswer = () => {
    for (let at = ended.length - 1; at >= 0; at--) {
      const message = ended[at];
      if (message?.role !== "assistant") continue;
      const text = (Array.isArray(message.content) ? message.content : [])
        .filter((part: any) => part?.type === "text")
        .map((part: any) => part.text)
        .join("");
      return { text: text || message.errorMessage || "", failed: message.stopReason === "error" };
    }
    return { text: "", failed: false };
  };

  pi.on("session_start", (_event: any, ctx: any) => {
    try {
      session = String(ctx.sessionManager.getSessionId());
    } catch {
      // The id is only there to tell sessions apart.
    }
    say("session_start");
  });

  // The user has sent a prompt: the work begins.
  pi.on("before_agent_start", (event: any) => {
    asked = short(event.prompt);
    say("prompt_submit", { query: asked });
  });

  pi.on("tool_execution_end", (event: any) => {
    say("tool_complete", { tool_name: String(event.toolName ?? "") });
  });

  // pi waits for the user while an extension's dialog is open.
  pi.on("ui_prompt_start", (event: any) => {
    const summary = short(event.title || "Waiting for you", 120);
    say(event.kind === "confirm" ? "permission_request" : "question_asked", { summary });
  });
  pi.on("ui_prompt_end", () => say("permission_replied"));

  // A run that has ended may go on (a retry, a compaction, work that was queued):
  // it is done when pi says it will not.
  pi.on("agent_end", (event: any) => {
    ended = Array.isArray(event.messages) ? event.messages : [];
  });
  pi.on("agent_settled", () => {
    const answer = lastAnswer();
    say(answer.failed ? "stop_failure" : "stop", { query: asked, response: short(answer.text) });
  });
}
