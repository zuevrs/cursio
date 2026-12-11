// cursio-extension: 6
//
// Tells Cursio how pi is: at work, waiting for you, done, and registers Cursio's
// own tools for the active chat_tools level, and, in a Thread that Cursio drives
// through `pi --mode rpc`, the tool that asks the person. In a pane of Cursio it also adds the
// words that Cursio tells an agent about where it is to what pi says of itself,
// so that a pi started by hand there is told as well as one that Cursio started.
// `cursio hooks install pi` put this file here, and `cursio hooks uninstall pi`
// takes it out again.
//
// It says nothing anywhere but in a pane or Thread of Cursio, and nothing at all
// where the program that the pane names (CURSIO_BIN) is not there any more: a pi
// that was started in a shell, a tmux or a terminal that kept the environment of
// a pane of a Cursio that was taken away runs as if this file were not in its
// folder. What is said for status is what Warp made up for agents to tell a
// terminal: one escape sequence to the terminal, with a line of JSON in it.
import { spawn, spawnSync } from "node:child_process";
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { request as httpRequest } from "node:http";
import { basename, isAbsolute, join } from "node:path";

// Whether the program that a pane of Cursio names in CURSIO_BIN, by its whole path, is gone. A name that is no whole path is not judged: the shell may find it
// where this file cannot say, and what cannot be told is not taken for gone.
function cursioIsGone(): boolean {
  const program = process.env.CURSIO_BIN;
  return Boolean(program) && isAbsolute(program as string) && !existsSync(program as string);
}

function parseConfigLevel(text: string): string | null {
  let chatTools: string | null = null;
  let toolsSet: string | null = null;
  let inToolsSection = false;
  for (const rawLine of text.split(/\r?\n/)) {
    const line = rawLine.replace(/#.*$/, "").trim();
    if (!line) continue;
    if (line.startsWith("[") && line.endsWith("]")) {
      inToolsSection = line.slice(1, -1).trim() === "tools";
      continue;
    }
    const match = line.match(/^([A-Za-z0-9_]+)\s*=\s*"([^"]*)"/);
    if (!match) continue;
    if (!inToolsSection && match[1] === "chat_tools") {
      chatTools = match[2].trim().toLowerCase();
    } else if (inToolsSection && match[1] === "set") {
      toolsSet = match[2].trim().toLowerCase();
    }
  }
  if (chatTools) return chatTools;
  if (toolsSet === "look") return "read";
  if (toolsSet === "screen") return "all";
  if (toolsSet === "panes") return "panes";
  return null;
}

function argsForLevel(level: string): string[] | null {
  switch (level.trim().toLowerCase()) {
    case "none":
    case "off":
    case "":
      return null;
    case "read":
    case "look":
      return ["mcp", "--read-only"];
    case "all":
    case "screen":
      return ["mcp", "--all"];
    case "panes":
    default:
      return ["mcp"];
  }
}

// Where Cursio keeps its config, as Cursio itself says it: %APPDATA% on Windows, XDG_CONFIG_HOME or ~/.config anywhere else. Nothing else in this file
// names that folder.
function configFolder(): string {
  if (process.platform === "win32") {
    return process.env.APPDATA || join(homedir(), "AppData", "Roaming");
  }
  return process.env.XDG_CONFIG_HOME || join(homedir(), ".config");
}

function resolveCursioMcp(): { command: string; args: string[] } | null {
  const command = process.env.CURSIO_BIN || "cursio";
  if (process.env.CURSIO_TOOLS !== undefined) {
    const baseArgs = argsForLevel(process.env.CURSIO_TOOLS);
    if (!baseArgs) return null;
    const rawArgs = (process.env.CURSIO_MCP_ARGS || "").trim();
    const args = rawArgs ? rawArgs.split(/\s+/) : baseArgs;
    return { command, args };
  }
  const configPath = process.env.CURSIO_CONFIG || join(configFolder(), "cursio", "config.toml");
  let level: string | null = null;
  try {
    if (existsSync(configPath)) {
      level = parseConfigLevel(readFileSync(configPath, "utf8"));
    }
  } catch {
    // Unreadable config falls back to the default level.
  }
  if (level === "none" || level === "off") return null;

  const piDir = process.env.PI_CODING_AGENT_DIR || join(homedir(), ".pi", "agent");
  const mcpPath = join(piDir, "mcp.json");
  try {
    if (existsSync(mcpPath)) {
      const parsed = JSON.parse(readFileSync(mcpPath, "utf8"));
      const entry = parsed?.mcpServers?.cursio;
      if (entry && typeof entry === "object") {
        if (entry.enabled === false) return null;
        if (!level && Array.isArray(entry.args) && entry.args.length > 0) {
          return {
            command: typeof entry.command === "string" && entry.command ? entry.command : command,
            args: entry.args.map((arg: unknown) => String(arg)),
          };
        }
      }
    }
  } catch {
    // Ignore malformed mcp.json and use the active chat_tools level.
  }

  const args = argsForLevel(level || "panes");
  return args ? { command, args } : null;
}

function listCursioTools(command: string, args: string[]): any[] {
  try {
    const req = JSON.stringify({ jsonrpc: "2.0", id: 1, method: "tools/list" }) + "\n";
    const res = spawnSync(command, args, {
      input: req,
      encoding: "utf8",
      timeout: 5000,
      stdio: ["pipe", "pipe", "ignore"],
    });
    if (!res.stdout) return [];
    for (const line of res.stdout.split(/\r?\n/)) {
      const trimmed = line.trim();
      if (!trimmed) continue;
      const msg = JSON.parse(trimmed);
      if (msg?.id === 1 && Array.isArray(msg?.result?.tools)) {
        return msg.result.tools;
      }
    }
  } catch {
    // If cursio mcp cannot be reached, register nothing rather than breaking pi startup.
  }
  return [];
}

function callCursioTool(
  command: string,
  args: string[],
  name: string,
  toolArgs: Record<string, unknown>,
  signal?: AbortSignal,
): Promise<{ content: any[]; details?: any; isError?: boolean }> {
  return new Promise((resolve) => {
    let settled = false;
    const finish = (result: { content: any[]; details?: any; isError?: boolean }) => {
      if (settled) return;
      settled = true;
      resolve(result);
    };

    let child: ReturnType<typeof spawn>;
    try {
      child = spawn(command, args, { stdio: ["pipe", "pipe", "ignore"] });
    } catch (err: any) {
      finish({
        content: [{ type: "text", text: `cursio mcp failed to start: ${err?.message || err}` }],
        details: { isError: true },
        isError: true,
      });
      return;
    }

    const onAbort = () => {
      try {
        child.stdin?.write(
          JSON.stringify({ jsonrpc: "2.0", method: "notifications/cancelled", params: { requestId: 1 } }) + "\n",
        );
        child.stdin?.end();
        child.kill();
      } catch {}
      finish({
        content: [{ type: "text", text: "Tool call cancelled." }],
        details: { isError: true },
        isError: true,
      });
    };

    if (signal?.aborted) {
      onAbort();
      return;
    }
    signal?.addEventListener("abort", onAbort, { once: true });

    let buf = "";
    child.stdout?.setEncoding("utf8");
    child.stdout?.on("data", (chunk: string) => {
      buf += chunk;
      let nl = buf.indexOf("\n");
      while (nl !== -1) {
        const line = buf.slice(0, nl).trim();
        buf = buf.slice(nl + 1);
        nl = buf.indexOf("\n");
        if (!line) continue;
        try {
          const msg = JSON.parse(line);
          if (msg?.id === 1) {
            signal?.removeEventListener("abort", onAbort);
            try {
              child.stdin?.end();
            } catch {}
            if (msg.error) {
              const text = String(msg.error.message || "MCP error");
              finish({ content: [{ type: "text", text }], details: { isError: true }, isError: true });
            } else {
              const res = msg.result ?? {};
              const content =
                Array.isArray(res.content) && res.content.length > 0
                  ? res.content
                  : [{ type: "text", text: "" }];
              const isError = Boolean(res.isError);
              finish({
                content,
                details: isError ? { isError: true } : undefined,
                ...(isError ? { isError: true } : {}),
              });
            }
            return;
          }
        } catch {
          // Ignore non-JSON lines.
        }
      }
    });

    child.on("error", (err: any) => {
      signal?.removeEventListener("abort", onAbort);
      finish({
        content: [{ type: "text", text: `cursio mcp error: ${err?.message || err}` }],
        details: { isError: true },
        isError: true,
      });
    });

    child.on("close", () => {
      signal?.removeEventListener("abort", onAbort);
      finish({
        content: [{ type: "text", text: "cursio mcp exited before answering." }],
        details: { isError: true },
        isError: true,
      });
    });

    try {
      const req =
        JSON.stringify({
          jsonrpc: "2.0",
          id: 1,
          method: "tools/call",
          params: { name, arguments: toolArgs ?? {} },
        }) + "\n";
      child.stdin?.write(req);
    } catch (err: any) {
      finish({
        content: [{ type: "text", text: `Failed to write to cursio mcp: ${err?.message || err}` }],
        details: { isError: true },
        isError: true,
      });
    }
  });
}

// The tool that asks the person. pi has none of its own (its question and questionnaire are examples that it does not ship), and `cursio mcp` runs away from the Thread with no one to ask, so it never
// lists this one. A Thread that Cursio drives through `pi --mode rpc` has an address of its own for the tools that lead back to it, and says so in CURSIO_PI_ASKS. Where the address is, and its
// key, Cursio tells with the answer to one dialog of pi's interface for extensions that it never shows: nothing is written to a file and nothing is put in pi's own environment. The tool is
// registered whole as this file is read, for pi reads the list of its tools as it starts, and the address is asked for with the first question. What it says is what the address lists
// for it, word for word (a test of Cursio holds the two together).
const THREAD_ASKS = process.env.CURSIO_PI_ASKS === "1";
const ADDRESS_DIALOG = "cursio:door";
// cursio-ask-tool:begin
const ASK_TOOL = {
  "name": "ask_user_question",
  "title": "Ask the person",
  "description": "Ask the person you are working with one or more questions and wait for their answers. If you have a question tool of your own that asks the person (for example AskUserQuestion or request_user_input), use that one: this tool is only for when you have none. Use it when a decision or a fact is theirs to give and you cannot find it out yourself: which of several ways to take, what they prefer, what a name or a value should be. Give each question a short id, the question as a full sentence, and 2 to 4 answers to choose from, each with a short label and a line on what it means. The person may also write an answer of their own. The call returns after they have answered; do not call it for what you can read in the project.",
  "inputSchema": {
    "type": "object",
    "properties": {
      "questions": {
        "type": "array",
        "description": "The questions, up to 8; the person sees them one after the other.",
        "minItems": 1,
        "maxItems": 8,
        "items": {
          "type": "object",
          "properties": {
            "id": {
              "type": "string",
              "description": "A short name of the question; the answer carries it."
            },
            "question": {
              "type": "string",
              "description": "The question, as a full sentence."
            },
            "header": {
              "type": "string",
              "description": "One or two words shown over the question."
            },
            "options": {
              "type": "array",
              "description": "The answers to choose from, up to 12.",
              "minItems": 1,
              "maxItems": 12,
              "items": {
                "type": "object",
                "properties": {
                  "label": {
                    "type": "string",
                    "description": "The answer, in a few words."
                  },
                  "description": {
                    "type": "string",
                    "description": "A line on what choosing it means."
                  }
                },
                "required": [
                  "label"
                ]
              }
            },
            "multiSelect": {
              "type": "boolean",
              "description": "True when the person may choose more than one answer."
            }
          },
          "required": [
            "id",
            "question",
            "options"
          ]
        }
      }
    },
    "required": [
      "questions"
    ]
  }
};
// cursio-ask-tool:end

type Address = { url: string; authorization: string };
let address: Address | null = null;
// The context that pi gave the last event, which holds the dialogs: the call of a tool is given its own where this pi does.
let lastContext: any = null;

// The address that Cursio told, if it is the loopback one of a Thread and carries a key: nothing else is ever sent a key.
function addressFrom(said: unknown): Address | null {
  try {
    const parsed = JSON.parse(String(said));
    const url = new URL(String(parsed?.url));
    const authorization = String(parsed?.authorization ?? "");
    if (url.protocol !== "http:" || url.hostname !== "127.0.0.1" || !url.port || !/^Bearer \S+$/.test(authorization)) return null;
    return { url: url.toString(), authorization };
  } catch {
    return null;
  }
}

async function findAddress(context: any): Promise<Address | null> {
  if (address) return address;
  try {
    address = addressFrom(await context?.ui?.input?.(ADDRESS_DIALOG, ""));
  } catch {
    address = null;
  }
  return address;
}

function postToAddress(at: Address, message: unknown, signal?: AbortSignal): Promise<{ status: number; body: string }> {
  return new Promise((resolve, reject) => {
    const url = new URL(at.url);
    const data = JSON.stringify(message);
    const request = httpRequest(
      {
        host: url.hostname,
        port: Number(url.port),
        path: url.pathname,
        method: "POST",
        agent: false,
        signal,
        headers: {
          "content-type": "application/json",
          "content-length": Buffer.byteLength(data),
          accept: "application/json",
          authorization: at.authorization,
          connection: "close",
        },
      },
      (response) => {
        let body = "";
        response.setEncoding("utf8");
        response.on("data", (chunk: string) => {
          body += chunk;
        });
        response.on("end", () => resolve({ status: response.statusCode ?? 0, body }));
        response.on("error", reject);
      },
    );
    request.on("error", reject);
    request.end(data);
  });
}

function toldToPi(text: string, isError = false): { content: any[]; details?: any; isError?: boolean } {
  return { content: [{ type: "text", text }], ...(isError ? { details: { isError: true }, isError: true } : {}) };
}

// Whether the call ended because the person had not answered yet (the address holds a call for under a minute and says so): the same question is put again, which the card in the Thread keeps as it is.
function stillWaiting(content: any[]): boolean {
  try {
    return JSON.parse(String(content?.[0]?.text))?.pending === true;
  } catch {
    return false;
  }
}

async function askThread(questions: Record<string, unknown>, signal: AbortSignal | undefined, context: any) {
  let failed = 0;
  for (;;) {
    const at = await findAddress(context);
    if (!at) return toldToPi("There is no one to put a question to here: ask it in your answer instead.", true);
    let reply: { status: number; body: string };
    try {
      reply = await postToAddress(
        at,
        { jsonrpc: "2.0", id: 1, method: "tools/call", params: { name: ASK_TOOL.name, arguments: questions } },
        signal,
      );
    } catch (err: any) {
      if (signal?.aborted) return toldToPi("Tool call cancelled.", true);
      address = null;
      if (++failed > 1) return toldToPi(`The question could not be put: ${err?.message || err}`, true);
      continue;
    }
    if (reply.status !== 200) {
      address = null;
      if (++failed > 1) return toldToPi(`The question could not be put (${reply.status}).`, true);
      continue;
    }
    let message: any;
    try {
      message = JSON.parse(reply.body);
    } catch {
      return toldToPi("The answer to the question could not be read.", true);
    }
    if (message?.error) return toldToPi(String(message.error.message || "The question could not be put."), true);
    const result = message?.result ?? {};
    const content = Array.isArray(result.content) && result.content.length > 0 ? result.content : [{ type: "text", text: "" }];
    if (!result.isError && stillWaiting(content)) {
      await new Promise((later) => setTimeout(later, 200));
      continue;
    }
    return { content, ...(result.isError ? { details: { isError: true }, isError: true } : {}) };
  }
}

export default function (pi: any) {
  const inPane = Boolean(process.env.WARP_CLI_AGENT_PROTOCOL_VERSION);
  const inThread = process.env.CURSIO_TOOLS !== undefined || Boolean(process.env.CURSIO_CHAT);
  if (!inPane && !inThread) return;
  // No one is there to tell and nothing to ask: no tool is registered, no hook is taken and nothing is written to the terminal.
  if (cursioIsGone()) return;

  if (typeof pi?.registerTool === "function") {
    const mcp = resolveCursioMcp();
    if (mcp) {
      for (const tool of listCursioTools(mcp.command, mcp.args)) {
        if (!tool?.name) continue;
        pi.registerTool({
          name: String(tool.name),
          label: String(tool.name),
          description: String(tool.description ?? ""),
          parameters: tool.inputSchema ?? { type: "object", properties: {} },
          mcpServerName: "cursio",
          mcpToolName: String(tool.name),
          async execute(_toolCallId: string, params: Record<string, unknown>, signal?: AbortSignal) {
            return await callCursioTool(mcp.command, mcp.args, String(tool.name), params ?? {}, signal);
          },
        });
      }
    }
  }

  if (THREAD_ASKS && typeof pi?.registerTool === "function") {
    for (const event of ["session_start", "before_agent_start"]) {
      pi.on?.(event, (_event: any, context: any) => {
        lastContext = context;
      });
    }
    pi.registerTool({
      name: ASK_TOOL.name,
      label: ASK_TOOL.title,
      description: ASK_TOOL.description,
      parameters: ASK_TOOL.inputSchema,
      mcpServerName: "cursio",
      mcpToolName: ASK_TOOL.name,
      async execute(_toolCallId: string, params: Record<string, unknown>, signal?: AbortSignal, _onUpdate?: unknown, context?: any) {
        return await askThread(params ?? {}, signal, context ?? lastContext);
      },
    });
  }

  if (!inPane) return;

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
      const sequence = "\x1b]777;notify;warp://cli-agent;" + JSON.stringify(report) + "\x07";
      // Windows has no /dev/tty: there the pane's pseudo-console reads what goes out through standard output.
      if (process.platform === "win32") process.stdout.write(sequence);
      else writeFileSync("/dev/tty", sequence);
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

  // What Cursio tells a session that starts in this pane, asked once of the one command that prints it (`cursio hint --start`: the words of the start hook of other agents and of the
  // file that Cursio's own start line names). It prints nothing until the person lets agents be told, and then pi is told nothing more.
  let told: string | null = null;
  const briefing = (): string => {
    if (told !== null) return told;
    told = "";
    try {
      const res = spawnSync(process.env.CURSIO_BIN || "cursio", ["hint", "--start"], {
        encoding: "utf8",
        timeout: 3000,
        stdio: ["ignore", "pipe", "ignore"],
        windowsHide: true,
      });
      if (res.status === 0 && typeof res.stdout === "string") told = res.stdout.trim();
    } catch {
      // No cursio to ask: pi starts as it always did.
    }
    return told;
  };

  // The user has sent a prompt: the work begins. The words are added to what pi says of itself for this run, unless it holds them already: a start that Cursio made carries them from
  // a file on its line (`--append-system-prompt`).
  pi.on("before_agent_start", (event: any) => {
    asked = short(event.prompt);
    say("prompt_submit", { query: asked });
    const words = briefing();
    const prompt = typeof event.systemPrompt === "string" ? event.systemPrompt : "";
    if (!words || !prompt || prompt.includes(words)) return undefined;
    return { systemPrompt: prompt + "\n\n" + words };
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
