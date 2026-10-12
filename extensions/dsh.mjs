// cursio-extension: dsh 1
// Cursio's plugin for dsh (the DeepSeek Harness). It says how dsh is (working, waiting for you, done, failed) to the
// Cursio that owns the pane dsh runs in, by running `$CURSIO_BIN hook dsh` with a small JSON report on its standard input.
// dsh has no hooks that run a command by themselves, so this listens where the agent loop says what it does:
// `agent/status` (running or idle), `agent/pre-step` (what the user asked), `tools/result` (a step), `approval/request`
// and `user-questions/request` (it waits for the user), `agent/error`, `agent/session-start`, `session/event` (what it answered).
//
// `cursio hooks install dsh` puts this file in dsh's home and names it in `cordis.patch.yml` there (a block that begins with
// `# cursio-dsh begin`); `cursio hooks uninstall dsh` takes both out. It does nothing, and says nothing, where there is no
// CURSIO_BIN (anywhere but a pane of Cursio), in a worker thread, and under the profiles that are a transport for another
// program (`--profile acp`: Cursio's own chat speaks ACP to dsh, and knows how it is by that).
import { spawn } from 'node:child_process'
import { isMainThread } from 'node:worker_threads'

export const name = 'cursio-status'

const TRANSPORTS = new Set(['acp', 'sdk', 'sdk-minimal'])
/** How long one run of `cursio hook dsh` has: it tells a socket and is done. */
const TELL_FOR_MS = 3000
/** How long the reports that are still to be told have, when dsh ends. */
const DRAIN_FOR_MS = 2000

/** The profile dsh was started with (`--profile NAME`), as the launcher parses it. */
function profileOf(argv) {
  for (let at = 0; at < argv.length; at++) {
    if (argv[at] === '--profile') return argv[at + 1]
    if (argv[at].startsWith('--profile=')) return argv[at].slice('--profile='.length)
  }
  return undefined
}

/** Words as one line of at most `most` characters. */
function clip(words, most) {
  const line = String(words ?? '').replace(/\s+/g, ' ').trim()
  return line.length > most ? `${line.slice(0, most - 1)}\u2026` : line
}

/** The text of the blocks of a message (an image or a tool call has none). */
function textOf(content) {
  if (typeof content === 'string') return content
  if (!Array.isArray(content)) return ''
  return content
    .filter((block) => block && block.type === 'text' && typeof block.text === 'string')
    .map((block) => block.text)
    .join('')
}

/** What a tool is given, as far as a line of the rail says it: the fields that name a command, a file, a pattern or a page. */
function inputOf(args) {
  const input = {}
  if (args && typeof args === 'object') {
    for (const key of ['command', 'file_path', 'path', 'pattern', 'url', 'subagent_type']) {
      if (typeof args[key] === 'string') input[key] = clip(args[key], 300)
    }
  }
  return input
}

/** What went wrong, in words: a failure of the model's service has them in `failure`. */
function failureOf(error) {
  return clip(error?.failure?.message ?? error?.message ?? error, 300) || 'Stopped by an error'
}

/** The agent is a helper of another one (a subagent): what it does is not how dsh is. */
function isHelper(agent) {
  const header = agent?.session?.header
  return header?.origin === 'subagent' || header?.delegationDepth > 0
}

/** Nothing that is done here may break the agent: a plugin that says how it is is never worth a failed turn. */
function guarded(work) {
  try {
    return work()
  } catch {
    return undefined
  }
}

export function apply(ctx) {
  const bin = process.env.CURSIO_BIN
  if (!bin || !isMainThread || TRANSPORTS.has(profileOf(process.argv))) return

  // ---- telling: one run of `cursio hook dsh` after the other, so that what was said first is heard first ----
  const waiting = []
  let telling = null

  function run(report) {
    return new Promise((done) => {
      let child
      try {
        child = spawn(bin, ['hook', 'dsh'], { stdio: ['pipe', 'ignore', 'ignore'] })
      } catch {
        done()
        return
      }
      const limit = setTimeout(() => guarded(() => child.kill()), TELL_FOR_MS)
      const finish = () => {
        clearTimeout(limit)
        done()
      }
      child.on('error', finish)
      child.on('close', finish)
      child.stdin.on('error', () => {})
      child.stdin.end(JSON.stringify(report))
    })
  }

  async function pump() {
    while (waiting.length > 0) await run(waiting.shift().report)
    telling = null
  }

  /** `replaceable`: a step, which a newer step takes the place of when it is still waiting its turn. */
  function tell(report, replaceable = false) {
    if (replaceable && waiting.length > 0 && waiting[waiting.length - 1].replaceable) waiting.pop()
    waiting.push({ report, replaceable })
    telling ??= pump()
  }

  ctx.effect(
    () => () => (telling === null ? undefined : Promise.race([telling, new Promise((over) => setTimeout(over, DRAIN_FOR_MS))])),
    'cursio-status: tell what is left',
  )

  // ---- what is known of how it stands ----
  const running = new Map() // top-level agents that are at work, by session id
  const last = new Map() // the last status of a top-level agent, by session id
  const failed = new Map() // why a turn of an agent failed, until it is idle
  const lastWords = new Map() // what an agent last said, by session id
  let asks = 0 // questions to the user that are not answered yet

  const say = (agent, event, more) => {
    const header = agent?.session?.header
    return {
      event,
      ...(header && !isHelper(agent) ? { session_id: String(header.id), cwd: header.cwd } : {}),
      ...more,
    }
  }
  const idOf = (agent) => String(agent?.session?.header?.id)

  ctx.on('agent/session-start', (payload) =>
    guarded(() => {
      if (!isHelper(payload.agent)) tell(say(payload.agent, 'session-start', { source: payload.source }))
    }),
  )

  ctx.on('agent/status', (payload) =>
    guarded(() => {
      const { agent, status } = payload
      if (isHelper(agent)) return
      const id = idOf(agent)
      last.set(id, status)
      if (status === 'running') {
        running.set(id, agent)
        failed.delete(id)
        lastWords.delete(id)
        tell(say(agent, 'running'))
        return
      }
      running.delete(id)
      const why = failed.get(id)
      failed.delete(id)
      const said = lastWords.get(id)
      lastWords.delete(id)
      if (why !== undefined) tell(say(agent, 'error', { message: why }))
      else tell(say(agent, 'done', said ? { message: clip(said, 500) } : {}))
    }),
  )

  ctx.on('agent/error', (payload) =>
    guarded(() => {
      const { agent, error } = payload
      if (isHelper(agent)) return
      const id = idOf(agent)
      // The turn is over already: say it at once. Otherwise it is said when the agent is idle.
      if (last.get(id) === 'idle') tell(say(agent, 'error', { message: failureOf(error) }))
      else failed.set(id, failureOf(error))
    }),
  )

  // What the user asked: the messages that enter a step, of the user's own (a hook or a goal puts messages of its own).
  ctx.on('agent/pre-step', (payload, next) => {
    guarded(() => {
      if (isHelper(payload.agent)) return
      const asked = (payload.messages ?? []).filter((message) => message?.source?.kind === 'user').map((message) => textOf(message.content).trim())
      const prompt = asked.filter(Boolean).pop()
      if (prompt) tell(say(payload.agent, 'prompt', { prompt: clip(prompt, 500) }))
    })
    return next()
  })

  ctx.on('tools/result', (exec) =>
    guarded(() => {
      if (!exec?.agent || isHelper(exec.agent)) return
      tell(say(exec.agent, 'tool', { tool_name: String(exec.name), tool_input: inputOf(exec.arguments) }), true)
    }),
  )

  ctx.on('session/event', (session, event) =>
    guarded(() => {
      if (event.type !== 'assistant/message' || session.header.origin === 'subagent') return
      const said = textOf(event.data?.message?.content).trim()
      if (said) lastWords.set(String(session.header.id), said)
    }),
  )

  // ---- waiting for the user: the answerers are asked first, so that how long it takes is seen from here ----
  function startWaiting(agent, kind, tool, message) {
    guarded(() => {
      asks += 1
      tell(say(agent, 'waiting', { kind, ...(tool ? { tool_name: String(tool) } : {}), ...(message ? { message: clip(message, 300) } : {}) }))
    })
  }

  function stopWaiting() {
    guarded(() => {
      asks = Math.max(0, asks - 1)
      // Back at work, when it still is: a turn that was ended meanwhile (the user stopped it) says its own end.
      const [at] = running.values()
      if (asks === 0 && at) tell(say(at, 'resumed'))
    })
  }

  ctx.on(
    'approval/request',
    async (request, next) => {
      startWaiting(request?.agent, 'approval', request?.toolName, request?.reason)
      try {
        return await next()
      } finally {
        stopWaiting()
      }
    },
    { prepend: true },
  )

  ctx.on(
    'user-questions/request',
    async (request, next) => {
      startWaiting(request?.agent, 'question', undefined, request?.questions?.[0]?.question)
      try {
        return await next()
      } finally {
        stopWaiting()
      }
    },
    { prepend: true },
  )
}
