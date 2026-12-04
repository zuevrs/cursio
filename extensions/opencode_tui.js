// cursio-extension: 4
//
// The part of Cursio's plugin for OpenCode 2 that runs in OpenCode's own screen.
// `cursio hooks install opencode` puts it in the folder `plugins/cursio`, beside
// `index.js` (the part for OpenCode's server), and `cursio hooks uninstall
// opencode` takes both out again.
//
// OpenCode 2 runs a plugin's server part in a service of its own, which has no
// terminal, so what that part says to the pane never arrives. The screen that a
// person sees is another program, started in the pane and holding its terminal,
// and the part below runs there: it hears every event that the server sends and
// says to the pane, in the same words as the server part, how the agent is.
//
// It says nothing anywhere but in a pane of Cursio, which says it can hear it
// (WARP_CLI_AGENT_PROTOCOL_VERSION in the environment), and nothing at all where
// the program that the pane names (CURSIO_BIN) is not there any more. What is
// said is what Warp made up for agents to tell a terminal: one escape sequence
// to the terminal, with a line of JSON in it.
import { existsSync, writeFileSync } from "node:fs";
import { basename, isAbsolute } from "node:path";

// Whether the program that a pane of Cursio names in CURSIO_BIN, by its whole path, is gone. A name that is no whole path is not judged.
const cursioIsGone = () => {
  const program = process.env.CURSIO_BIN;
  return Boolean(program) && isAbsolute(program) && !existsSync(program);
};

const short = (text, most = 200) => {
  const flat = String(text ?? "").replace(/\s+/g, " ").trim();
  return flat.length > most ? flat.slice(0, most - 3) + "..." : flat;
};

// The event that the screen is told of, whichever way the host wraps it: `{ details: { type, data } }` or the event itself.
const detailsOf = (event) => event?.details ?? event ?? {};

// A question that the agent asks of the person is a form that 2.4.4 raises as `form.created`, with `metadata.kind` `question` and its session inside the form, and the answer is
// `form.replied` (both seen in a real run). The other ends of a question or a form (rejected, cancelled, answered) were not seen, and are taken by their shape.
const ANSWERED = /^(session\.)?(question|form)\.(replied|rejected|cancelled|answered)$/;

const setup = (context) => {
  if (!process.env.WARP_CLI_AGENT_PROTOCOL_VERSION || cursioIsGone()) return;

  const cwd = context?.location?.directory || process.cwd();
  // Sessions that belong to another one (a subagent's), what a subagent is called, the ones told of as begun, what the agent answered last, in each.
  const children = new Map();
  const helpers = new Map();
  const begun = new Set();
  const answered = new Map();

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

  const helperOf = (info) => {
    const title = String(info?.title ?? "");
    const found = title.match(/^(.*?)\s*\(@([^\s)]+) subagent\)\s*$/);
    return found ? { name: found[2], query: short(found[1], 120) } : { name: "subagent", query: short(title, 120) };
  };

  // A subagent was started (or is first heard of): once.
  const begin = (session) => {
    if (!session || begun.has(session)) return;
    begun.add(session);
    const known = helpers.get(session) ?? { name: "subagent", query: "" };
    say("subagent_start", session, { name: known.name, query: known.query });
  };

  const child = (session) => session != null && children.get(session) === true;

  const wants = (data) => {
    const what = data?.action ?? "a tool";
    const resources = Array.isArray(data?.resources) ? data.resources[0] ?? "" : "";
    const detail = data?.metadata?.command ?? data?.metadata?.filePath ?? resources;
    return { what: String(what), summary: short("Wants to run " + what + (detail ? ": " + detail : ""), 120) };
  };

  const heard = (event) => {
    const details = detailsOf(event);
    const type = details.type;
    if (typeof type !== "string") return;
    const data = details.data ?? details.properties ?? {};
    const session = data.sessionID;
    switch (type) {
      // A session begins: one with a parent is a subagent, which the agent has started.
      case "session.created":
        if (!session || !data.parentID) return;
        children.set(session, true);
        helpers.set(session, helperOf(data));
        return begin(session);
      // What the agent answered, as its text is ended: the newest one is what the stop that follows says.
      case "session.text.ended":
        if (typeof data.text === "string") answered.set(session, data.text);
        return;
      // The turn begins: the work. The words of the prompt are said to the server part's hook and not to a screen, so there are none here.
      case "session.execution.started":
        if (child(session)) return begin(session);
        answered.delete(session);
        return say("prompt_submit", session);
      case "permission.asked": {
        const { what, summary } = wants(data);
        return say("permission_request", session, { summary, tool_name: what });
      }
      case "permission.replied":
        if (data.reply !== "reject") say("permission_replied", session);
        return;
      // A turn that failed: told once, and nothing follows it for that turn.
      case "session.execution.failed": {
        const error = data.error ?? {};
        const response = short(error.message ?? error.type ?? "", 160);
        if (child(session)) {
          begin(session);
          return say("subagent_stop", session, { response });
        }
        return say("stop_failure", session, { response, error_type: "error" });
      }
      // A turn that a hand ended: the person's double Escape (`user`) or their No to a command (`shutdown`, as 2.4.4 words it). The agent did not fail, so the turn is done, of
      // whatever reason it says.
      case "session.execution.interrupted":
        if (child(session)) {
          begin(session);
          return say("subagent_stop", session, { response: "" });
        }
        return say("stop", session, { query: "", response: "" });
      // The turn is done: what the agent answered.
      case "session.execution.succeeded":
        if (child(session)) {
          begin(session);
          return say("subagent_stop", session, { response: short(answered.get(session) ?? "", 120) });
        }
        return say("stop", session, { query: "", response: short(answered.get(session) ?? "") });
      // A question: the form is the agent's, and its session is in it. A form of another kind was not seen, and is left alone.
      case "form.created": {
        const form = data.form ?? {};
        if (form.metadata?.kind !== "question") return;
        return say("question_asked", form.sessionID ?? session, { tool_name: "question" });
      }
      default:
        if (ANSWERED.test(type)) return say("permission_replied", session);
    }
  };

  let stop = () => {};
  try {
    stop = context.data.listen(heard);
  } catch {
    // A screen that cannot be listened to says nothing: the server part is all that there is.
  }
  return () => {
    try {
      stop();
    } catch {
      // Already gone.
    }
  };
};

export default { id: "cursio.tui", setup };
