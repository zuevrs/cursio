// A stand-in of omp's extension host, for the extension that makes the status line `cursio.context.v1` (`extensions/omp_context.ts`). No omp runs and nothing is installed: this gives the
// extension the events and the context that omp 19.7.1's extension types describe (`ctx.mode`, `ctx.ui.setStatus`, `ctx.sessionManager.getSessionId()`, `ctx.model` and
// `ctx.getContextBreakdown()`) and checks what it says and what it leaves unsaid.
//
// `src/acp/tests/omp_context_producer.rs` runs it as `node stand_in_host.mjs EXTENSION.mjs` (the extension's text as a .mjs file; node is the one the person of the test names with
// CURSIO_TEST_NODE). It prints the lines the extension said in one life of a Thread (those are `LINES` of that file), then `ok NAME` for each scenario, and exits 1 at the first that is not as it must be.
import assert from "node:assert/strict";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";

const KEY = "cursio.context.v1";
const realNow = Date.now;
// The generation of the extension starts at the time it is made: a fixed time makes the lines the same on every run.
Date.now = () => 1000;
const { default: factory } = await import(pathToFileURL(resolve(process.argv[2])).href);
Date.now = realNow;
const settle = () => new Promise((done) => setTimeout(done, 5));

const MODEL = { provider: "anthropic", id: "claude-sonnet-4-5" };
const PARTS = [["systemPrompt", 3000], ["systemContext", 200], ["systemTools", 9000], ["instructionFiles", 1500], ["skills", 800]];

/** What omp's `getContextBreakdown` gives for a context whose messages are `messages` tokens, in a window of 200000 with a reserve of 20000. */
function breakdown(messages, over = {}) {
  const categories = [...PARTS, ["messages", messages]].map(([id, tokens]) => ({ id, label: id, tokens }));
  const used = categories.reduce((sum, category) => sum + category.tokens, 0);
  return { model: MODEL, contextWindow: 200000, usedTokens: used, autoCompactBufferTokens: 20000, freeTokens: 200000 - 20000 - used, thresholdTokens: 180000, categories, ...over };
}

// Everything the extension reads of the host, so that a scenario can say that it read nothing else.
const touched = new Set();
function watch(target, allowed, name) {
  return new Proxy(target, {
    get(object, property, receiver) {
      if (typeof property === "string" && !allowed.includes(property)) touched.add(`${name}.${property}`);
      return Reflect.get(object, property, receiver);
    },
  });
}

const hosts = [];

/** An extension host with one session of the model `MODEL`. `held`: omp's count waits for `release()`, so that a scenario decides what comes before it ends. */
function host(options = {}) {
  const frames = [];
  const handlers = new Map();
  const waiting = [];
  const state = { session: "s1", model: MODEL, breakdown: breakdown(16700), asked: 0, fails: false, ...options.state };
  const ui = watch({ setStatus: (key, text) => frames.push({ key, text }) }, ["setStatus"], "ctx.ui");
  const sessionManager = watch({ getSessionId: () => state.session }, ["getSessionId"], "ctx.sessionManager");
  const ctx = {
    mode: options.mode ?? "rpc",
    ui: options.noUi ? undefined : ui,
    sessionManager,
    get model() {
      return state.model;
    },
  };
  if (!options.noBreakdown) {
    ctx.getContextBreakdown = () => {
      state.asked += 1;
      if (state.fails === "throw") throw new Error("omp could not count");
      if (state.fails === "reject") return Promise.reject(new Error("omp could not count"));
      const counted = state.breakdown; // as it is when omp is asked, whatever comes before it answers
      return options.held ? new Promise((done) => waiting.push(() => done(counted))) : Promise.resolve(counted);
    };
  }
  const watched = watch(ctx, ["mode", "ui", "sessionManager", "model", "getContextBreakdown"], "ctx");
  Date.now = () => 1000;
  factory(watch({ on: (name, handler) => handlers.set(name, handler) }, ["on"], "omp"));
  Date.now = realNow;
  const made = {
    frames,
    state,
    emit: (name, event = { type: name }) => handlers.get(name)(event, watched),
    release: () => waiting.shift()(),
    said: () => frames.map((frame) => JSON.parse(frame.text)),
    messages: () => made.said().map((line) => line.categories.find((category) => category.id === "messages")?.tokens),
  };
  hosts.push(made);
  return made;
}

const scenarios = [];
const scenario = (name, run) => scenarios.push([name, run]);
const ended = { type: "agent_end", messages: [] };

scenario("one life of a thread", async () => {
  const h = host();
  h.emit("session_start");
  await settle();
  h.state.breakdown = breakdown(26700);
  h.emit("agent_end", ended);
  await settle();
  h.state.breakdown = breakdown(6000);
  h.emit("session_compact");
  await settle();
  h.state.session = "s2";
  h.state.breakdown = breakdown(9500);
  h.emit("session_switch", { type: "session_switch", reason: "resume", previousSessionFile: "/x/s1.jsonl" });
  await settle();
  assert.deepEqual(h.frames.map((frame) => frame.key), [KEY, KEY, KEY, KEY]);
  for (const frame of h.frames) console.log(frame.text);
  const said = h.said();
  assert.deepEqual(said.map((line) => [line.session, line.generation]), [["s1", 1001], ["s1", 1001], ["s1", 1002], ["s2", 1003]]);
  assert.deepEqual(h.messages(), [16700, 26700, 6000, 9500]);
  assert.deepEqual(said.map((line) => line.usedTokens), [31200, 41200, 20500, 24000]);
  assert.ok(said.every((line) => line.v === 1 && line.model === "anthropic/claude-sonnet-4-5" && line.contextWindow === 200000 && line.categories.length === 6));
});

scenario("omp's own screen and the modes that print say nothing", async () => {
  for (const mode of ["tui", "print", "json", undefined]) {
    const h = host({ mode: mode ?? "acp" });
    h.emit("session_start");
    h.emit("agent_end", ended);
    await settle();
    assert.equal(h.frames.length, 0, `mode ${mode}`);
    assert.equal(h.state.asked, 0, `mode ${mode} asks nothing of omp either`);
  }
});

scenario("an omp that gives no breakdown, and a context with no ui, say nothing and throw nothing", async () => {
  const old = host({ noBreakdown: true });
  old.emit("session_start");
  old.emit("agent_end", ended);
  const silent = host({ noUi: true });
  silent.emit("agent_end", ended);
  await settle();
  assert.equal(old.frames.length + silent.frames.length, 0);
});

scenario("a breakdown that is nothing, a session with no model yet and a model of another breakdown say nothing", async () => {
  for (const nothing of [undefined, null]) {
    const h = host({ state: { breakdown: nothing } });
    h.emit("agent_end", ended);
    await settle();
    assert.equal(h.frames.length, 0);
  }
  const noModel = host({ state: { model: null } });
  noModel.emit("session_start");
  await settle();
  assert.equal(noModel.frames.length + noModel.state.asked, 0, "a session with no model is not asked about");
  const other = host({ state: { breakdown: breakdown(16700, { model: { provider: "openai", id: "gpt-5" } }) } });
  other.emit("agent_end", ended);
  await settle();
  assert.equal(other.frames.length, 0, "the breakdown of another model is not this one's");
});

scenario("a run that omp goes on with is not the end of the turn, and one that waits for a job is", async () => {
  const h = host();
  h.emit("agent_end", { type: "agent_end", willContinue: true });
  await settle();
  assert.equal(h.frames.length, 0);
  h.emit("agent_end", { type: "agent_end", willContinue: true, awaitingAsyncWork: true });
  await settle();
  assert.equal(h.frames.length, 1);
});

scenario("a count that was asked for before a compaction is dropped, and the one after it is said", async () => {
  const h = host({ held: true });
  h.emit("agent_end", ended);
  h.state.breakdown = breakdown(6000);
  h.emit("session_compact");
  h.release();
  await settle();
  assert.equal(h.frames.length, 0, "the count of before the compaction is of what is over");
  h.release();
  await settle();
  assert.deepEqual(h.messages(), [6000]);
  assert.equal(h.said()[0].generation, 1001);
  assert.equal(h.state.asked, 2);
});

scenario("a model that was changed while omp counted drops the count", async () => {
  const h = host({ held: true });
  h.emit("agent_end", ended);
  h.state.model = { provider: "openai", id: "gpt-5" };
  h.release();
  await settle();
  assert.equal(h.frames.length, 0);
});

scenario("a session that was changed while omp counted says the new one only", async () => {
  const h = host({ held: true });
  h.emit("agent_end", ended);
  h.state.session = "s2";
  h.state.breakdown = breakdown(9500);
  h.emit("session_switch", { type: "session_switch", reason: "resume" });
  h.release();
  await settle();
  h.release();
  await settle();
  assert.deepEqual(h.said().map((line) => line.session), ["s2"]);
  assert.deepEqual(h.messages(), [9500]);
});

scenario("events that come close together are one reading", async () => {
  const h = host({ held: true });
  for (const name of ["session_start", "session_switch", "agent_end", "session_compact", "session_tree"]) h.emit(name, name === "agent_end" ? ended : { type: name });
  h.release();
  await settle();
  h.release();
  await settle();
  assert.equal(h.state.asked, 2, "the first count, and one for all that came while it was made");
  assert.equal(h.frames.length, 1);
});

scenario("the same reading is not said twice", async () => {
  const h = host();
  h.emit("agent_end", ended);
  await settle();
  h.emit("agent_end", ended);
  await settle();
  assert.equal(h.frames.length, 1);
});

scenario("counts that are no counts say nothing", async () => {
  const bad = {
    string: { categories: [{ id: "messages", tokens: "16700" }] },
    negative: { categories: [{ id: "messages", tokens: -3 }] },
    nan: { categories: [{ id: "messages", tokens: NaN }] },
    infinite: { contextWindow: Infinity },
    tiny: { contextWindow: 500 },
    huge: { categories: [{ id: "messages", tokens: 1e12 }] },
    none: { categories: [] },
    unnamed: { categories: [{ id: "somethingNew", tokens: 5 }] },
  };
  for (const [name, over] of Object.entries(bad)) {
    const h = host({ state: { breakdown: breakdown(16700, over) } });
    h.emit("agent_end", ended);
    await settle();
    assert.equal(h.frames.length, 0, name);
  }
});

scenario("fractions are rounded, and a category that is unknown or repeated is left out", async () => {
  const categories = [{ id: "messages", tokens: 16700.6 }, { id: "messages", tokens: 5 }, { id: "somethingNew", tokens: 7 }, { id: "skills", tokens: 800 }];
  const h = host({ state: { breakdown: breakdown(0, { usedTokens: 31200.4, categories }) } });
  h.emit("agent_end", ended);
  await settle();
  const line = h.said()[0];
  assert.equal(line.usedTokens, 31200);
  assert.deepEqual(line.categories, [{ id: "messages", tokens: 16701 }, { id: "skills", tokens: 800 }]);
});

scenario("a model id that holds a slash is named by its id", async () => {
  const model = { provider: "openrouter", id: "anthropic/claude-sonnet-4-5" };
  const h = host({ state: { model, breakdown: breakdown(16700, { model }) } });
  h.emit("agent_end", ended);
  await settle();
  assert.equal(h.said()[0].model, "anthropic/claude-sonnet-4-5");
});

scenario("a host that fails throws nowhere, and the next reading is made", async () => {
  for (const fails of ["throw", "reject"]) {
    const h = host({ state: { fails } });
    h.emit("agent_end", ended);
    await settle();
    assert.equal(h.frames.length, 0, fails);
    h.state.fails = false;
    h.emit("agent_end", ended);
    await settle();
    assert.equal(h.frames.length, 1, `${fails}, and then it is counted`);
  }
  factory(undefined);
  factory({});
});

let failed = null;
for (const [name, run] of scenarios) {
  try {
    await run();
    console.log(`ok ${name}`);
  } catch (error) {
    console.error(`FAILED ${name}: ${error && error.message}`);
    failed = name;
    break;
  }
}
if (!failed) {
  try {
    assert.deepEqual([...touched], [], "the extension read nothing of the host but what it needs");
    assert.ok(hosts.flatMap((h) => h.frames).every((frame) => frame.key === KEY && typeof frame.text === "string"), "it said nothing under another key");
    console.log("ok it read nothing else of the host and said nothing under another key");
  } catch (error) {
    console.error(`FAILED ${error && error.message}`);
    failed = "touched";
  }
}
process.exit(failed ? 1 : 0);
