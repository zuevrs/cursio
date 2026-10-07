// cursio-extension: 1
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
  // of the user says how the agent is.
  const children = new Map();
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
      writeFileSync("/dev/tty", "\x1b]777;notify;warp://cli-agent;" + JSON.stringify(report) + "\x07");
    } catch {
      // No terminal to tell: nothing is lost by it.
    }
  };

  const belongsToAnother = async (session) => {
    if (!session) return false;
    if (!children.has(session)) {
      let child = false;
      try {
        const found = await client.session.get({ path: { id: session } });
        child = Boolean(found?.data?.parentID);
      } catch {
        // Not knowing, it is taken for the user's own.
      }
      children.set(session, child);
    }
    return children.get(session);
  };

  const tell = async (event, session, more) => {
    if (!(await belongsToAnother(session))) say(event, session, more);
  };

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
      asked.set(input.sessionID, short(text));
      failed.delete(input.sessionID);
      await tell("prompt_submit", input.sessionID, { query: short(text) });
    },

    // OpenCode's own tool for asking the user something.
    "tool.execute.before": async (input) => {
      if (input.tool === "question") await tell("question_asked", input.sessionID, { tool_name: "question" });
    },

    "tool.execute.after": async (input) => {
      await tell("tool_complete", input.sessionID, { tool_name: String(input.tool ?? "") });
    },

    event: async ({ event }) => {
      const properties = event.properties ?? {};
      const session = properties.sessionID;
      switch (event.type) {
        // A permission is asked: under one name or the other, by version.
        case "permission.asked":
        case "permission.updated": {
          const { what, summary } = wants(properties);
          return tell("permission_request", session, { summary, tool_name: what });
        }
        case "permission.replied":
          if ((properties.response ?? properties.reply) === "reject") return;
          return tell("permission_replied", session);
        case "question.asked":
          return tell("question_asked", session, { tool_name: "question" });
        case "question.replied":
        case "question.rejected":
          return tell("permission_replied", session);
        case "session.error": {
          // The user pressing Escape is an error to OpenCode, and not a failure.
          const error = properties.error ?? {};
          if (error.name === "MessageAbortedError") return;
          if (session) failed.add(session);
          return tell("stop_failure", session, {
            response: short(error.data?.message ?? error.message ?? error.name ?? "", 160),
            error_type: "error",
          });
        }
        case "session.idle": {
          if (failed.delete(session)) return;
          if (await belongsToAnother(session)) return;
          const response = session ? await lastAnswer(session) : "";
          return say("stop", session, { query: asked.get(session) ?? "", response: short(response) });
        }
      }
    },
  };
};
