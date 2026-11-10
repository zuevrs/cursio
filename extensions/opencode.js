// cursio-extension: 2
//
// Tells Cursio how OpenCode is: at work, waiting for you, done. `cursio hooks
// install opencode` put this file here, and `cursio hooks uninstall opencode`
// takes it out again.
//
// It says nothing anywhere but in a pane of Cursio, which says it can hear it
// (WARP_CLI_AGENT_PROTOCOL_VERSION in the environment). What is said is what
// Warp made up for agents to tell a terminal: one escape sequence to the
// terminal, with a line of JSON in it.
//
// (Only one function is exported: OpenCode takes every export of a plugin
// for a plugin.)
import { writeFileSync } from "node:fs";
import { basename } from "node:path";

export const CursioPlugin = async ({ client, directory }) => {
  if (!process.env.WARP_CLI_AGENT_PROTOCOL_VERSION) return {};

  const cwd = directory || process.cwd();
  // Whether a session belongs to another one (a subagent's): only the session
  // of the user says how the agent is. What a subagent does is told of as that.
  const children = new Map();
  // What a subagent is called and is to do, by its session; and the ones that
  // were told of as begun.
  const helpers = new Map();
  const begun = new Set();
  // What the user asked in each session, last.
  const asked = new Map();
  // Sessions that have failed: the idle that follows is not "done".
  const failed = new Set();

  const short = (text, most = 200) => {
    const flat = String(text ?? "").replace(/\s+/g, " ").trim();
    return flat.length > most ? flat.slice(0, most - 3) + "..." : flat;
  };

  const say = (event, session, more = {}) => {
    try {
      const report = { v: 1, agent: "opencode", event, session_id: session ?? "", cwd, project: basename(cwd), ...more };
      const sequence = "\x1b]777;notify;warp://cli-agent;" + JSON.stringify(report) + "\x07";
      // Windows has no /dev/tty: there the pane's pseudo-console reads what goes out through standard output.
      if (process.platform === "win32") process.stdout.write(sequence);
      else writeFileSync("/dev/tty", sequence);
    } catch {
      // No terminal to tell: nothing is lost by it.
    }
  };

  // OpenCode names the session of a subagent "<what it is to do> (@<agent> subagent)".
  const helperOf = (info) => {
    const title = String(info?.title ?? "");
    const found = title.match(/^(.*?)\s*\(@([^\s)]+) subagent\)\s*$/);
    return found ? { name: found[2], query: short(found[1], 120) } : { name: "subagent", query: short(title, 120) };
  };

  const belongsToAnother = async (session) => {
    if (!session) return false;
    if (!children.has(session)) {
      let child = false;
      try {
        const found = await client.session.get({ path: { id: session } });
        child = Boolean(found?.data?.parentID);
        if (child) helpers.set(session, helperOf(found.data));
      } catch {
        // Not knowing, it is taken for the user's own.
      }
      children.set(session, child);
    }
    return children.get(session);
  };

  // A subagent was started (or is first heard of): once.
  const begin = (session, query) => {
    if (!session || begun.has(session)) return;
    begun.add(session);
    const known = helpers.get(session) ?? { name: "subagent", query: "" };
    say("subagent_start", session, { name: known.name, query: known.query || query || "" });
  };

  // What is wanted of the user, by the agent or by a subagent of it, is wanted
  // all the same.
  const wantsYou = (event, session, more) => say(event, session, more);

  // What the agent answered last in a session.
  const lastAnswer = async (session) => {
    try {
      const found = await Promise.race([
        client.session.messages({ path: { id: session } }),
        new Promise((resolve) => setTimeout(resolve, 1500)),
      ]);
      const messages = Array.isArray(found?.data) ? found.data : [];
      for (let at = messages.length - 1; at >= 0; at--) {
        if (messages[at]?.info?.role !== "assistant") continue;
        return (messages[at].parts ?? [])
          .filter((part) => part?.type === "text")
          .map((part) => part.text)
          .join("");
      }
    } catch {
      // A turn is done whether or not it can be said what it answered.
    }
    return "";
  };

  const wants = (properties) => {
    const what = properties.permission ?? properties.type ?? "a tool";
    const meta = properties.metadata ?? {};
    let detail = meta.command ?? meta.filePath ?? meta.file_path ?? properties.patterns ?? properties.pattern ?? "";
    if (Array.isArray(detail)) detail = detail[0] ?? "";
    return { what: String(what), summary: short("Wants to run " + what + (detail ? ": " + detail : ""), 120) };
  };

  return {
    // The user has sent a prompt: the work begins.
    "chat.message": async (input, output) => {
      const text = (output.parts ?? [])
        .filter((part) => part?.type === "text" && !part.synthetic)
        .map((part) => part.text)
        .join(" ");
      if (!text) return;
      // What a subagent is sent to do is its start.
      if (await belongsToAnother(input.sessionID)) return begin(input.sessionID, short(text, 120));
      asked.set(input.sessionID, short(text));
      failed.delete(input.sessionID);
      say("prompt_submit", input.sessionID, { query: short(text) });
    },

    // OpenCode's own tool for asking the user something.
    "tool.execute.before": async (input) => {
      if (input.tool === "question") wantsYou("question_asked", input.sessionID, { tool_name: "question" });
    },

    "tool.execute.after": async (input) => {
      const tool = String(input.tool ?? "");
      if (await belongsToAnother(input.sessionID)) {
        begin(input.sessionID);
        return say("subagent_step", input.sessionID, { tool_name: tool });
      }
      say("tool_complete", input.sessionID, { tool_name: tool });
    },

    event: async ({ event }) => {
      const properties = event.properties ?? {};
      const session = properties.sessionID;
      switch (event.type) {
        // A session begins: one with a parent is a subagent, which the
        // agent has started.
        case "session.created": {
          const info = properties.info ?? {};
          if (!info.id || !info.parentID) return;
          children.set(info.id, true);
          helpers.set(info.id, helperOf(info));
          return begin(info.id);
        }
        // A permission is asked: under one name or the other, by version.
        case "permission.asked":
        case "permission.updated": {
          const { what, summary } = wants(properties);
          return wantsYou("permission_request", session, { summary, tool_name: what });
        }
        case "permission.replied":
          if ((properties.response ?? properties.reply) === "reject") return;
          return wantsYou("permission_replied", session);
        case "question.asked":
          return wantsYou("question_asked", session, { tool_name: "question" });
        case "question.replied":
        case "question.rejected":
          return wantsYou("permission_replied", session);
        case "session.error": {
          // A subagent that fails or is stopped is done, whatever the agent
          // goes on to do.
          if (await belongsToAnother(session)) {
            const error = properties.error ?? {};
            begin(session);
            return say("subagent_stop", session, {
              response:
                error.name === "MessageAbortedError"
                  ? "Stopped"
                  : short(error.data?.message ?? error.message ?? error.name ?? "Stopped", 120),
            });
          }
          // The user pressing Escape is an error to OpenCode, and not a failure.
          const error = properties.error ?? {};
          if (error.name === "MessageAbortedError") return;
          if (session) failed.add(session);
          return say("stop_failure", session, {
            response: short(error.data?.message ?? error.message ?? error.name ?? "", 160),
            error_type: "error",
          });
        }
        case "session.idle": {
          if (await belongsToAnother(session)) {
            begin(session);
            const response = await lastAnswer(session);
            return say("subagent_stop", session, { response: short(response, 120) });
          }
          if (failed.delete(session)) return;
          const response = session ? await lastAnswer(session) : "";
          return say("stop", session, { query: asked.get(session) ?? "", response: short(response) });
        }
      }
    },
  };
};
