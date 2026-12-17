// cursio-extension: omp-context 1
//
// Hands Cursio the parts that omp's context is made of (what `/context` prints), so that a Thread of Cursio can draw
// them without anyone typing `/context`. It is no part of Cursio's own setup: `cursio hooks install omp --context`
// shows what it would write (`--dry-run`) and puts this file in omp's folder of extensions only when it is asked for
// by name, and `cursio hooks uninstall omp --context` takes it out again.
//
// What it does: when a turn has ended, a compaction was made, or the session changed, it asks omp for the breakdown
// of the context (`ctx.getContextBreakdown`, which omp 19.7.1 gives an extension and omp 19.0.0 does not) and says
// ONE status line under its own key, `cursio.context.v1` (`ctx.ui.setStatus`, which omp's RPC mode sends on as a
// frame). The line is JSON: the session and the model it is of, a generation that goes up at every compaction and
// every change of session, and whole numbers (the window, the total, the reserve, the free room and the tokens of
// each of omp's six categories). Cursio reads that key and no other; every other status of omp is left as it is.
//
// What it never does: it says nothing in omp's own screen (only in the RPC mode that a Thread of Cursio runs), in an
// omp that has no breakdown for an extension, or where the numbers are not whole numbers; it sends no text of the
// conversation, runs no command, opens no connection, reads and writes no file, and changes no setting of omp's.
// Where a start of omp says `--no-extensions` it is not loaded at all.
const KEY = "cursio.context.v1";
const CHANGES = ["session_start", "session_switch", "session_branch", "session_clear", "session_tree", "session_compact"];
const CATEGORIES = ["systemPrompt", "systemContext", "systemTools", "instructionFiles", "skills", "messages"];
// The limits that Cursio reads a line within (a line outside them is no reading there): a window of a thousand tokens or more, and counts of a hundred million at most.
const LEAST_WINDOW = 1000;
const MOST_TOKENS = 100000000;
const MOST_BYTES = 16 * 1024;

// A count as a whole number, or null where it is none: a word, a negative, a number that is not finite or one no window has.
function whole(value) {
  if (typeof value !== "number" || !Number.isFinite(value) || value < 0) return null;
  const count = Math.round(value);
  return count <= MOST_TOKENS ? count : null;
}

// What `get_state` calls the model of a session: `provider/id`, or the id alone where it holds a slash already or the model names no provider.
function modelName(model) {
  if (!model || typeof model.id !== "string" || model.id === "") return null;
  const provider = typeof model.provider === "string" ? model.provider : "";
  return provider === "" || model.id.includes("/") ? model.id : `${provider}/${model.id}`;
}

// A name that Cursio takes: not empty, not longer than it reads, and not padded.
function named(text) {
  return typeof text === "string" && text !== "" && text.length <= 256 && text.trim() === text ? text : null;
}

// The id of the session that a context is of, as `get_state` says it.
function sessionOf(ctx) {
  const manager = ctx && ctx.sessionManager;
  return named(manager && typeof manager.getSessionId === "function" ? manager.getSessionId() : null);
}

// The text of the line for a breakdown, or null where the breakdown is not one this line can say whole.
function lineOf(breakdown, session, model, generation) {
  const size = whole(breakdown.contextWindow);
  if (size === null || size < LEAST_WINDOW) return null;
  const categories = [];
  const seen = new Set();
  for (const category of Array.isArray(breakdown.categories) ? breakdown.categories : []) {
    // A category that a later omp adds is no category here: its tokens stay in the total.
    if (!category || !CATEGORIES.includes(category.id) || seen.has(category.id)) continue;
    const tokens = whole(category.tokens);
    // One count that is no count makes the whole line no line.
    if (tokens === null) return null;
    seen.add(category.id);
    categories.push({ id: category.id, tokens });
  }
  if (categories.length === 0) return null;
  const line = { v: 1, session, model, generation, contextWindow: size };
  for (const field of ["usedTokens", "freeTokens", "autoCompactBufferTokens"]) {
    const count = whole(breakdown[field]);
    if (count !== null) line[field] = count;
  }
  line.categories = categories;
  const text = JSON.stringify(line);
  return text.length <= MOST_BYTES ? text : null;
}

export default function (omp) {
  if (!omp || typeof omp.on !== "function") return;
  // A generation is a number that only goes up. It starts at the time the extension was made, so that an extension that omp makes again for a session that
  // was seen before is never below the numbers it said for that session; a compaction and a change of session raise it, and a reading that was asked
  // for before such a change is never said after it.
  let generation = Date.now();
  let said = "";
  // The context of the newest event that asked for a reading, until a reading is begun for it: events that come close together are one reading.
  let latest = null;
  let running = false;

  async function measure(ctx) {
    // Only omp's RPC mode, which a Thread of Cursio runs: in omp's own screen a status is drawn in its footer.
    if (!ctx || ctx.mode !== "rpc") return;
    if (typeof ctx.getContextBreakdown !== "function" || !ctx.ui || typeof ctx.ui.setStatus !== "function") return;
    const asked = generation;
    const session = sessionOf(ctx);
    const model = named(modelName(ctx.model));
    // A session with no model yet has no breakdown to say.
    if (!session || !model) return;
    const breakdown = await ctx.getContextBreakdown();
    if (!breakdown) return;
    // A compaction or a change of session came while omp counted, or the model was changed: this reading is of what is over.
    if (asked !== generation || session !== sessionOf(ctx) || model !== named(modelName(ctx.model))) return;
    // The model that the breakdown says it was made for is the one the session is in.
    if (breakdown.model && named(modelName(breakdown.model)) !== model) return;
    const text = lineOf(breakdown, session, model, asked);
    if (text === null || text === said) return;
    said = text;
    ctx.ui.setStatus(KEY, text);
  }

  // One reading at a time. Nothing here is awaited by omp and nothing here throws into it.
  async function drain() {
    running = true;
    try {
      while (latest) {
        const ctx = latest;
        latest = null;
        try {
          await measure(ctx);
        } catch {
          // A reading that cannot be made is no reading; the next event asks again.
        }
      }
    } finally {
      running = false;
    }
  }

  function ask(ctx) {
    latest = ctx;
    if (!running) void drain().catch(() => {});
  }

  for (const name of CHANGES) {
    omp.on(name, (_event, ctx) => {
      generation += 1;
      ask(ctx);
    });
  }
  omp.on("agent_end", (event, ctx) => {
    // A run that omp goes on with by itself is not the end of the turn; one that waits for a background job is.
    if (event && event.willContinue && !event.awaitingAsyncWork) return;
    ask(ctx);
  });
}
