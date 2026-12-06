//! Table-driven trace replay suite (`src/vendors/traces/`) for `VendorSessionStore` and `acp::Engine`.
//!
//! Two replay tables:
//! 1. `SESSION_TRACES` — replays each agent's on-disk JSONL session file through `VendorSessionStore`
//!    (`sessions`, `session_exists`, `sessions::digest`, and `handoff::read_file`) and asserts the
//!    extracted `Past` row, token/model `Digest`, recap, and `handoff::Brief`.
//! 2. `ACP_WIRE_TRACES` — replays each agent's JSON-RPC 2.0 stdout transcript through `acp::Engine`
//!    and `acp::dialect`, formats the emitted `chat::Event` stream as compact one-line entries, and
//!    compares it against the `.expected` file beside the trace (`CURSIO_BLESS=1` updates `.expected`).
//!
//! Since `fix176_thread_across_agents` (t6) the `Hello` that follows the handshake says the CARD's name (`Claude Code`, `Codex`, `omp`) where a card knows the
//! agent by its command, and no longer the adapter's own name and version (`Codex 0.121.0`): the six `.expected` files were mended to that new fact, on
//! their `Hello who=` line only.
//!
//! Since `build227` (L5) the replay of `claude_rows` has one line more, `Ink id="r2" ...`: the output of its `cargo build` had colours in it (a yellow `warning:`, a green
//! `Finished`), and the engine now tells which of the lines that the card shows had them (`Draw::Ink`). `claude_rows.expected` was mended to that new fact, by that line only.
//!
//! Since b1798 the replay of every trace has one line more, right after the first `Hello`: `Early text="..."`, the first message that the Thread was started with, told to the
//! window before the agent is up so that it stands there as the row of a message that waits. The six `.expected` files were mended to that new fact, by that line only.
//!
//! Since the cards of Droid and Devin read where their real handshakes say that a second prompt is taken into the turn that runs (`promptWhileRunning`, `cognition.ai/midTurnPrompts`: both
//! recordings say true), the replay of `droid_read`, `droid_tools` and `devin_read` has one line more, `{"t":"takes_in_turn","can":true}`, right after `Forkable`. The three `.expected` files were
//! mended to that new fact, by that line only.
//!
//! Since the ring of Grok is drawn from the token count beside each of its updates (`acp::engine::total_tokens`), the replays of `grok_read` and `grok_tools` have a `Usage used=... size=256000` line
//! where an update carries a count that is new, and no longer the `Usage used=24137 size=0` and `Usage used=39095 size=0` that stood at the end of each: those are the sums of the turn's tokens that the
//! prompt's result carries and not what the context holds, and that result is read only where nothing was told of the usage before. `grok_read.expected` and `grok_tools.expected` were mended to that new
//! fact, by those lines only.

use super::*;
use crate::handoff::{self, Origin};
use crate::sessions::{self, ByModel, Past, Product, Reach, Usage};
use crate::vendors::VendorId;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Fixed reference timestamp (`2026-10-19T00:00:00Z`) used for deterministic `Past::at` assertions.
const FIXED_NOW_SECS: u64 = 1_792_368_000;
/// Session file `mtime` (`FIXED_NOW_SECS - 120`), older than `sessions::LIVE` (30s) so `is_live` is false.
const FIXED_MTIME_SECS: u64 = FIXED_NOW_SECS - 120;

fn traces_dir() -> PathBuf {
    crate::testkit::tree::root().join("src/vendors/traces")
}

fn bless_enabled() -> bool {
    std::env::var_os("CURSIO_BLESS").is_some_and(|v| v == "1" || v == "true")
}

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("cursio-trace-{tag}-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("create temp trace dir");
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

// ---- 1. Session file replay table (`VendorSessionStore` + `Digest` + `handoff::Brief`) ----------------

struct SessionTraceCase {
    vendor: VendorId,
    trace_file: &'static str,
    store_rel_path: &'static str,
    product: Product,
    id: &'static str,
    unknown_id: &'static str,
    cwd: &'static str,
    title: &'static str,
    named: bool,
    archived: bool,
    usage: Usage,
    models: &'static [(&'static str, Usage)],
    recap: Option<&'static str>,
    handoff_goal: &'static str,
    handoff_asked: &'static [&'static str],
    handoff_touched: &'static [&'static str],
    handoff_plan: &'static [(StepStatus, &'static str)],
    handoff_last: &'static str,
}

const SESSION_TRACES: &[SessionTraceCase] = &[
    SessionTraceCase {
        vendor: VendorId::Pi,
        trace_file: "pi/session.jsonl",
        store_rel_path: "sessions/--private-tmp-pi-probe-work--/2026-09-28T13-33-16-183Z_01a14ffa-3e4a-75ce-9d6b-8ee87c471914.jsonl",
        product: Product::Pi,
        id: "01a14ffa-3e4a-75ce-9d6b-8ee87c471914",
        unknown_id: "00000000-0000-0000-0000-000000000000",
        cwd: "/private/tmp/pi-probe-work",
        title: "say hello in two sentences",
        named: false,
        archived: false,
        usage: Usage { fresh: 24, out: 18, cached: 0, wrote_5m: 0, wrote_1h: 0 },
        models: &[("fake", Usage { fresh: 24, out: 18, cached: 0, wrote_5m: 0, wrote_1h: 0 })],
        recap: Some("Hello from the stand-in model."),
        handoff_goal: "say hello in two sentences",
        handoff_asked: &["say hello in two sentences"],
        handoff_touched: &[],
        handoff_plan: &[],
        handoff_last: "Hello from the stand-in model. This is a second sentence.",
    },
    SessionTraceCase {
        vendor: VendorId::Claude,
        trace_file: "claude/session.jsonl",
        store_rel_path: "projects/-work-project/c1a0de00-1111-4222-8333-444455556666.jsonl",
        product: Product::Claude,
        id: "c1a0de00-1111-4222-8333-444455556666",
        unknown_id: "00000000-0000-0000-0000-000000000000",
        cwd: "/work/project",
        title: "Fix the off-by-one in src/parser.rs and update tests",
        named: false,
        archived: false,
        usage: Usage { fresh: 440, out: 125, cached: 1300, wrote_5m: 0, wrote_1h: 0 },
        models: &[
            ("claude-haiku-4-5-20251001", Usage { fresh: 80, out: 20, cached: 200, wrote_5m: 0, wrote_1h: 0 }),
            ("claude-opus-4-7", Usage { fresh: 210, out: 60, cached: 600, wrote_5m: 0, wrote_1h: 0 }),
            ("claude-sonnet-4-6", Usage { fresh: 150, out: 45, cached: 500, wrote_5m: 0, wrote_1h: 0 }),
        ],
        recap: Some("All parser tests pass after guarding the EOF branch."),
        handoff_goal: "Fix the off-by-one in src/parser.rs and update tests",
        handoff_asked: &[
            "Fix the off-by-one in src/parser.rs and update tests",
            "Now run the parser test suite and confirm",
        ],
        handoff_touched: &["src/parser.rs"],
        handoff_plan: &[
            (StepStatus::Done, "Patch parser bounds"),
            (StepStatus::Done, "Run parser tests"),
        ],
        handoff_last: "All parser tests pass after guarding the EOF branch.",
    },
    SessionTraceCase {
        vendor: VendorId::Codex,
        trace_file: "codex/session.jsonl",
        store_rel_path: "sessions/2026/09/28/rollout-2026-09-28T10-00-00-0199a000-2222-7333-8444-555566667777.jsonl",
        product: Product::Codex,
        id: "0199a000-2222-7333-8444-555566667777",
        unknown_id: "00000000-0000-0000-0000-000000000000",
        cwd: "/work/project",
        title: "Update the retry backoff in src/client.rs",
        named: false,
        archived: false,
        usage: Usage { fresh: 800, out: 250, cached: 700, wrote_5m: 0, wrote_1h: 0 },
        models: &[
            ("gpt-5.4", Usage { fresh: 600, out: 150, cached: 400, wrote_5m: 0, wrote_1h: 0 }),
            ("o3", Usage { fresh: 200, out: 100, cached: 300, wrote_5m: 0, wrote_1h: 0 }),
        ],
        recap: Some("The backoff now starts at 2s and caps at 30s."),
        handoff_goal: "Update the retry backoff in src/client.rs",
        handoff_asked: &[
            "Update the retry backoff in src/client.rs",
            "Cap the retry delay at 30 seconds",
        ],
        handoff_touched: &["src/client.rs"],
        handoff_plan: &[
            (StepStatus::Done, "Increase initial backoff"),
            (StepStatus::Doing, "Cap maximum delay"),
        ],
        handoff_last: "The backoff now starts at 2s and caps at 30s.",
    },
    SessionTraceCase {
        vendor: VendorId::Omp,
        trace_file: "omp/session.jsonl",
        store_rel_path: "sessions/--work-project--/2026-09-28T10-00-00-000Z_omp00001-3333-4444-8555-666677778888.jsonl",
        product: Product::Omp,
        id: "omp00001-3333-4444-8555-666677778888",
        unknown_id: "00000000-0000-0000-0000-000000000000",
        cwd: "/work/project",
        title: "Refactor vendor session traits",
        named: false,
        archived: false,
        // b1446: omp says ONE count of tokens it wrote to the cache and no time, so the 40 of the first answer (`cacheWrite`) are priced as a write of five
        // minutes (`wrote_5m`) as well as counted in `fresh`; the second answer wrote none.
        usage: Usage { fresh: 520, out: 145, cached: 180, wrote_5m: 40, wrote_1h: 0 },
        models: &[
            ("claude-sonnet-4-6", Usage { fresh: 340, out: 90, cached: 120, wrote_5m: 40, wrote_1h: 0 }),
            ("gpt-5.4", Usage { fresh: 180, out: 55, cached: 60, wrote_5m: 0, wrote_1h: 0 }),
        ],
        recap: Some("The omp session digest and title padding are verified."),
        handoff_goal: "Extract VendorSessionStore for omp and add tests",
        handoff_asked: &[
            "Extract VendorSessionStore for omp and add tests",
            "Verify the padded title header and finish",
        ],
        handoff_touched: &["src/vendors/omp.rs"],
        handoff_plan: &[],
        handoff_last: "The omp session digest and title padding are verified.",
    },
];

/// The folder of a case as a store lists it. The file of a Codex session says its folder itself, and on a system whose whole paths have a drive a session in a
/// folder written with none is not listed: there the copy of the file is made to say a whole one (the same folder, on the drive of the system), wherever the file
/// says it. It is written with slashes, which a string of JSON takes as they are at any depth (a backslash would be an escape). Everywhere else the folder is as
/// the table wrote it, and the file is as it was.
fn folder_as_listed(case: &SessionTraceCase, copy: &Path) -> PathBuf {
    if cfg!(windows) && matches!(case.vendor, VendorId::Codex) {
        let whole = crate::testkit::whole(case.cwd).replace('\\', "/");
        let text = std::fs::read_to_string(copy).expect("read the copy of the trace");
        std::fs::write(copy, text.replace(case.cwd, &whole)).expect("write the copy of the trace with a whole folder");
        return PathBuf::from(whole);
    }
    PathBuf::from(case.cwd)
}

fn run_session_trace_case(case: &SessionTraceCase) {
    let spec = case.vendor.spec();
    let label = format!("[{}: {}]", spec.key, case.trace_file);
    let store = spec.sessions.unwrap_or_else(|| panic!("{label} vendor has no VendorSessionStore"));

    let src_path = traces_dir().join(case.trace_file);
    assert!(src_path.is_file(), "{label} missing trace file at {}", src_path.display());

    let tmp = TempDir::new(spec.key);
    let dest_path = tmp.path().join(case.store_rel_path);
    if let Some(parent) = dest_path.parent() {
        std::fs::create_dir_all(parent).expect("create vendor session parent dir");
    }
    std::fs::copy(&src_path, &dest_path).expect("copy session trace into temp store");
    let root = folder_as_listed(case, &dest_path);

    let mtime = UNIX_EPOCH + Duration::from_secs(FIXED_MTIME_SECS);
    if let Ok(file) = std::fs::File::options().write(true).open(&dest_path) {
        let _ = file.set_modified(mtime);
    }

    assert!(
        store.session_exists(tmp.path(), case.id),
        "{label} expected session_exists({:?}) to be true",
        case.id
    );
    assert!(
        !store.session_exists(tmp.path(), case.unknown_id),
        "{label} expected session_exists({:?}) to be false",
        case.unknown_id
    );

    let now: SystemTime = UNIX_EPOCH + Duration::from_secs(FIXED_NOW_SECS);
    let rows = store.sessions(std::slice::from_ref(&root), tmp.path(), now, false, Reach::ALL);
    assert_eq!(rows.len(), 1, "{label} expected 1 Past row from store.sessions");
    let past: &Past = &rows[0];
    assert_eq!(past.product, case.product, "{label} Past.product mismatch");
    assert_eq!(past.id, case.id, "{label} Past.id mismatch");
    assert_eq!(past.cwd, root, "{label} Past.cwd mismatch");
    assert_eq!(past.at, mtime, "{label} Past.at mismatch");
    assert_eq!(past.title, case.title, "{label} Past.title mismatch");
    assert_eq!(past.named, case.named, "{label} Past.named mismatch");
    assert_eq!(past.archived, case.archived, "{label} Past.archived mismatch");
    assert_eq!(past.file.as_deref(), Some(dest_path.as_path()), "{label} Past.file mismatch");

    let digest = sessions::digest(past).unwrap_or_else(|| panic!("{label} sessions::digest returned None"));
    assert_eq!(digest.usage, Some(case.usage), "{label} Digest.usage mismatch");
    let expected_models: Vec<ByModel> = case
        .models
        .iter()
        .map(|(model, usage)| ByModel { model: Some((*model).to_string()), usage: *usage })
        .collect();
    assert_eq!(digest.models, expected_models, "{label} Digest.models mismatch");
    assert_eq!(digest.recap.as_deref(), case.recap, "{label} Digest.recap mismatch");

    let origin = Origin {
        product: spec.display_name.to_string(),
        session: Some(case.id.to_string()),
        folder: root.to_string_lossy().into_owned(),
        branch: None,
    };
    let brief = handoff::read_file(case.product, &dest_path, origin, &[])
        .unwrap_or_else(|| panic!("{label} handoff::read_file returned None"));
    assert_eq!(brief.goal, case.handoff_goal, "{label} handoff Brief.goal mismatch");
    let expected_asked: Vec<String> = case.handoff_asked.iter().map(|s| (*s).to_string()).collect();
    assert_eq!(brief.asked, expected_asked, "{label} handoff Brief.asked mismatch");
    let expected_touched: Vec<String> = case.handoff_touched.iter().map(|s| (*s).to_string()).collect();
    assert_eq!(brief.touched, expected_touched, "{label} handoff Brief.touched mismatch");
    let expected_plan: Vec<Step> = case
        .handoff_plan
        .iter()
        .map(|(status, what)| Step { what: (*what).to_string(), status: *status })
        .collect();
    assert_eq!(brief.plan, expected_plan, "{label} handoff Brief.plan mismatch");
    assert_eq!(brief.last, case.handoff_last, "{label} handoff Brief.last mismatch");
}

// ---- 2. ACP wire transcript replay table (`acp::Engine` + `acp::dialect`) -----------------------------

struct AcpWireTraceCase {
    vendor: VendorId,
    trace_file: &'static str,
    expected_file: &'static str,
    prompt: &'static str,
}

const ACP_WIRE_TRACES: &[AcpWireTraceCase] = &[
    AcpWireTraceCase {
        vendor: VendorId::Cursor,
        trace_file: "cursor/cursor_read.jsonl",
        expected_file: "cursor/cursor_read.expected",
        prompt: "trace",
    },
    AcpWireTraceCase {
        vendor: VendorId::Codex,
        trace_file: "codex/codex_patch.jsonl",
        expected_file: "codex/codex_patch.expected",
        prompt: "trace",
    },
    AcpWireTraceCase {
        vendor: VendorId::OpenCode,
        trace_file: "opencode/opencode_bash.jsonl",
        expected_file: "opencode/opencode_bash.expected",
        prompt: "trace",
    },
    AcpWireTraceCase {
        vendor: VendorId::Pi,
        trace_file: "pi/pi_todo.jsonl",
        expected_file: "pi/pi_todo.expected",
        prompt: "trace",
    },
    AcpWireTraceCase {
        vendor: VendorId::Omp,
        trace_file: "omp/omp_subagent.jsonl",
        expected_file: "omp/omp_subagent.expected",
        prompt: "subagent",
    },
    AcpWireTraceCase {
        vendor: VendorId::Claude,
        trace_file: "claude/claude_rows.jsonl",
        expected_file: "claude/claude_rows.expected",
        prompt: "rows",
    },
    // The real calls of Cursio's `pane_list` by five of the newer agents (b5380), cut to the frames of the call: each is ONE title that the window reads as a tool of a server.
    AcpWireTraceCase {
        vendor: VendorId::Droid,
        trace_file: "droid/droid_tools.jsonl",
        expected_file: "droid/droid_tools.expected",
        prompt: "list the panes",
    },
    AcpWireTraceCase {
        vendor: VendorId::Hermes,
        trace_file: "hermes/hermes_tools.jsonl",
        expected_file: "hermes/hermes_tools.expected",
        prompt: "list the panes",
    },
    AcpWireTraceCase {
        vendor: VendorId::Antigravity,
        trace_file: "antigravity/antigravity_tools.jsonl",
        expected_file: "antigravity/antigravity_tools.expected",
        prompt: "list the panes",
    },
    AcpWireTraceCase {
        vendor: VendorId::Gemini,
        trace_file: "gemini/gemini_tools.jsonl",
        expected_file: "gemini/gemini_tools.expected",
        prompt: "list the panes",
    },
    AcpWireTraceCase {
        vendor: VendorId::Grok,
        trace_file: "grok/grok_tools.jsonl",
        expected_file: "grok/grok_tools.expected",
        prompt: "list the panes",
    },
    // The real reads of `notes.txt` by four of the newer agents (b5377), cut to the frames of the handshake, the call and the answer: what each card makes of the title of the read.
    AcpWireTraceCase {
        vendor: VendorId::Droid,
        trace_file: "droid/droid_read.jsonl",
        expected_file: "droid/droid_read.expected",
        prompt: "read notes.txt",
    },
    AcpWireTraceCase {
        vendor: VendorId::Devin,
        trace_file: "devin/devin_read.jsonl",
        expected_file: "devin/devin_read.expected",
        prompt: "read notes.txt",
    },
    AcpWireTraceCase {
        vendor: VendorId::Antigravity,
        trace_file: "antigravity/antigravity_read.jsonl",
        expected_file: "antigravity/antigravity_read.expected",
        prompt: "read notes.txt",
    },
    AcpWireTraceCase {
        vendor: VendorId::Gemini,
        trace_file: "gemini/gemini_read.jsonl",
        expected_file: "gemini/gemini_read.expected",
        prompt: "read notes.txt",
    },
    AcpWireTraceCase {
        vendor: VendorId::Hermes,
        trace_file: "hermes/hermes_read.jsonl",
        expected_file: "hermes/hermes_read.expected",
        prompt: "read notes.txt",
    },
    AcpWireTraceCase {
        vendor: VendorId::Grok,
        trace_file: "grok/grok_read.jsonl",
        expected_file: "grok/grok_read.expected",
        prompt: "read notes.txt",
    },
];

fn format_detail(detail: &Detail) -> String {
    match detail {
        Detail::Output(text) => format!("out:{text:?}"),
        Detail::File(path) => format!("file:{path:?}"),
        Detail::Added(line) => format!("add:{line:?}"),
        Detail::Removed(line) => format!("del:{line:?}"),
        Detail::Same(line) => format!("same:{line:?}"),
        Detail::Skip(n) => format!("skip:{n}"),
        Detail::More(n) => format!("more:{n}"),
        Detail::Left(n) => format!("left:{n}"),
        Detail::Exit(code) => format!("exit:{code}"),
        Detail::Cut { added, removed, files } => format!("cut:{added}:{removed}:{files}"),
        Detail::At(line) => format!("at:{line}"),
    }
}

fn format_opt_str(value: Option<&str>) -> String {
    match value {
        Some(text) => format!("{text:?}"),
        None => "-".to_string(),
    }
}

fn format_chat_event(event: &chat::Event) -> String {
    match event {
        chat::Event::Hello { who, cwd, ready, session } => {
            format!("Hello who={who:?} cwd={cwd:?} ready={ready} session={}", format_opt_str(session.as_deref()))
        }
        chat::Event::Early { text } => format!("Early text={text:?}"),
        chat::Event::Forkable { can } => format!("Forkable can={can}"),
        chat::Event::Takes { image } => format!("Takes image={image}"),
        chat::Event::Wakeable { can } => format!("Wakeable can={can}"),
        chat::Event::Asleep { on } => format!("Asleep on={on}"),
        chat::Event::User { text, queued, files } => {
            if files.is_empty() {
                format!("User queued={queued} text={text:?}")
            } else {
                format!("User queued={queued} text={text:?} files={files:?}")
            }
        }
        chat::Event::Started => "Started".to_string(),
        chat::Event::Working { doing, secs } => {
            format!("Working doing={} secs={secs}", format_opt_str(doing.as_deref()))
        }
        chat::Event::Thought { text } => format!("Thought text={text:?}"),
        chat::Event::Said { text, fresh } => format!("Said fresh={fresh} text={text:?}"),
        chat::Event::ToolBegan { id, title, kind, parent, agent, args } => {
            let mut line = format!("ToolBegan id={id:?} kind={kind:?} title={title:?}");
            if let Some(parent) = parent {
                line.push_str(&format!(" parent={parent:?}"));
            }
            if let Some(agent) = agent {
                line.push_str(&format!(" agent={agent:?}"));
            }
            if let Some(args) = args {
                line.push_str(&format!(" args={args:?}"));
            }
            line
        }
        // What a call that started a child was sent to do (`t2` of `build97_p3_threads_browser_computers`): the card on the row says it whole,
        // so the replay pins the words and not only that there were some.
        chat::Event::Assigned { id, text } => format!("Assigned id={id:?} text={text:?}"),
        // The words of each coloured line and how many runs of colour it has: the colours themselves are the reader's, pinned where it is.
        chat::Event::Ink { id, lines } => format!("Ink id={id:?} lines={:?}", lines.iter().map(|line| (line.text.as_str(), line.runs.len())).collect::<Vec<_>>()),
        chat::Event::ToolEnded { id, title, ok, details, stopped } => {
            let det: Vec<String> = details.iter().map(format_detail).collect();
            let mut line = format!("ToolEnded id={id:?} ok={ok} title={title:?}");
            if *stopped {
                line.push_str(" stopped=true");
            }
            line.push_str(&format!(" details=[{}]", det.join(", ")));
            line
        }
        chat::Event::Output { id, lines } => {
            let det: Vec<String> = lines.iter().map(format_detail).collect();
            format!("Output id={id:?} count={} lines=[{}]", lines.len(), det.join(", "))
        }
        chat::Event::Plan { steps } => {
            let items: Vec<String> = steps
                .iter()
                .map(|s| {
                    let st = match s.status {
                        StepStatus::Pending => "pending",
                        StepStatus::Doing => "doing",
                        StepStatus::Done => "done",
                    };
                    format!("{st}:{:?}", s.what)
                })
                .collect();
            format!("Plan steps=[{}]", items.join(", "))
        }
        chat::Event::Todos { phases } => {
            let items: Vec<String> = phases
                .iter()
                .map(|p| {
                    let tasks: Vec<String> = p
                        .tasks
                        .iter()
                        .map(|t| {
                            let st = match t.status {
                                plan::TodoStatus::Pending => "pending",
                                plan::TodoStatus::InProgress => "in_progress",
                                plan::TodoStatus::Completed => "completed",
                                plan::TodoStatus::Abandoned => "abandoned",
                                plan::TodoStatus::Blocked => "blocked",
                            };
                            format!("{st}:{:?}", t.content)
                        })
                        .collect();
                    format!("{:?}[{}]", p.name, tasks.join(", "))
                })
                .collect();
            format!("Todos phases=[{}]", items.join("; "))
        }
        chat::Event::Subagents { items } => {
            let subs: Vec<String> = items
                .iter()
                .map(|s| {
                    let st = match s.status {
                        plan::AgentStatus::Pending => "pending",
                        plan::AgentStatus::Running => "running",
                        plan::AgentStatus::Completed => "completed",
                        plan::AgentStatus::Failed => "failed",
                        plan::AgentStatus::Aborted => "aborted",
                    };
                    let tool = s.glance.as_ref().and_then(|g| g.tool.as_deref()).unwrap_or("-");
                    let count = s.glance.as_ref().map_or(0, |g| g.tool_count);
                    let tokens = s.glance.as_ref().map_or(0, |g| g.tokens);
                    format!(
                        "{}:{}:{st}:desc={:?}:tool={tool}:calls={count}:tokens={tokens}",
                        s.id, s.agent, s.description
                    )
                })
                .collect();
            format!("Subagents items=[{}]", subs.join(", "))
        }
        chat::Event::Usage { used, size, cost } => match cost {
            Some(c) => format!("Usage used={used} size={size} cost={:.4}:{}", c.amount, c.currency),
            None => format!("Usage used={used} size={size}"),
        },
        chat::Event::Done { how, words, secs } => {
            let how = match how {
                chat::How::Fine => "fine",
                chat::How::Stopped => "stopped",
                chat::How::Failed => "failed",
            };
            format!("Done how={how} words={words:?} secs={secs}")
        }
        chat::Event::Over => "Over".to_string(),
        other => serde_json::to_string(other).unwrap_or_default(),
    }
}

fn replay_acp_wire_trace(case: &AcpWireTraceCase) -> String {
    let spec = case.vendor.spec();
    let label = format!("[{}: {}]", spec.key, case.trace_file);
    let trace_path = traces_dir().join(case.trace_file);
    let raw = std::fs::read_to_string(&trace_path)
        .unwrap_or_else(|e| panic!("{label} failed to read {}: {e}", trace_path.display()));

    let mut opts = parse_args(&[spec.tui_binary.to_string()], false, false, 80)
        .unwrap_or_else(|e| panic!("{label} parse_args failed: {e}"));
    opts.cwd = PathBuf::from("/work/project");
    opts.chat = true;
    opts.approve = Approve::All;
    opts.prompt = Some(case.prompt.to_string());
    opts.once = true;

    let mut engine = Engine::new(opts);
    let mut events = Vec::new();
    for out in engine.on(Ev::Start, Duration::ZERO) {
        if let Out::Chat(ev) = out {
            events.push(format_chat_event(&ev));
        }
    }
    for (idx, line) in raw.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let message = wire::parse(trimmed)
            .unwrap_or_else(|| panic!("{label} line {} is not valid JSON-RPC: {trimmed}", idx + 1));
        for out in engine.on(Ev::Agent(message), Duration::ZERO) {
            if let Out::Chat(ev) = out {
                events.push(format_chat_event(&ev));
            }
        }
    }
    let mut rendered = events.join("\n");
    rendered.push('\n');
    rendered
}

fn run_acp_wire_trace_case(case: &AcpWireTraceCase) {
    let spec = case.vendor.spec();
    let label = format!("[{}: {}]", spec.key, case.trace_file);
    let actual = replay_acp_wire_trace(case);
    let expected_path = traces_dir().join(case.expected_file);

    if bless_enabled() {
        std::fs::write(&expected_path, &actual)
            .unwrap_or_else(|e| panic!("{label} failed to write {}: {e}", expected_path.display()));
        return;
    }

    let expected = std::fs::read_to_string(&expected_path).unwrap_or_else(|e| {
        panic!(
            "{label} missing expected file {} ({e}); run with CURSIO_BLESS=1 to generate",
            expected_path.display()
        )
    });
    assert_eq!(
        actual, expected,
        "{label} ACP wire replay output differed from {} (run with CURSIO_BLESS=1 to update)",
        case.expected_file
    );
}

// ---- Table tests and per-agent entry points -----------------------------------------------------------

#[test]
fn session_traces_replay_past_digest_and_handoff() {
    for case in SESSION_TRACES {
        run_session_trace_case(case);
    }
}

#[test]
fn session_trace_pi() {
    run_session_trace_case(&SESSION_TRACES[0]);
}

#[test]
fn session_trace_claude() {
    run_session_trace_case(&SESSION_TRACES[1]);
}

#[test]
fn session_trace_codex() {
    run_session_trace_case(&SESSION_TRACES[2]);
}

#[test]
fn session_trace_omp() {
    run_session_trace_case(&SESSION_TRACES[3]);
}

#[test]
fn acp_wire_traces_replay_expected_events() {
    for case in ACP_WIRE_TRACES {
        run_acp_wire_trace_case(case);
    }
}

#[test]
fn wire_trace_cursor_read() {
    run_acp_wire_trace_case(&ACP_WIRE_TRACES[0]);
}

#[test]
fn wire_trace_codex_patch() {
    run_acp_wire_trace_case(&ACP_WIRE_TRACES[1]);
}

#[test]
fn wire_trace_opencode_bash() {
    run_acp_wire_trace_case(&ACP_WIRE_TRACES[2]);
}

#[test]
fn wire_trace_pi_todo() {
    run_acp_wire_trace_case(&ACP_WIRE_TRACES[3]);
}

#[test]
fn wire_trace_omp_subagent() {
    run_acp_wire_trace_case(&ACP_WIRE_TRACES[4]);
}

#[test]
fn wire_trace_claude_rows() {
    run_acp_wire_trace_case(&ACP_WIRE_TRACES[5]);
}

#[test]
fn wire_trace_droid_tools() {
    run_acp_wire_trace_case(&ACP_WIRE_TRACES[6]);
}

#[test]
fn wire_trace_hermes_tools() {
    run_acp_wire_trace_case(&ACP_WIRE_TRACES[7]);
}

#[test]
fn wire_trace_antigravity_tools() {
    run_acp_wire_trace_case(&ACP_WIRE_TRACES[8]);
}

#[test]
fn wire_trace_gemini_tools() {
    run_acp_wire_trace_case(&ACP_WIRE_TRACES[9]);
}

#[test]
fn wire_trace_grok_tools() {
    run_acp_wire_trace_case(&ACP_WIRE_TRACES[10]);
}

/// The title of a `ToolBegan` or a `ToolEnded` line of a replay: what stands between `title="` and the quote that ends it (a title has no quote in it, a `Debug` string escapes one).
fn title_of(line: &str) -> Option<&str> {
    let rest = &line[line.find("title=\"")? + "title=\"".len()..];
    Some(&rest[..rest.find('"')?])
}

/// The five real calls of `pane_list` come out of the engine as the one title that the window reads as a tool of a server (`Ran pane_list in cursio`), and none of the agent's own words for it is
/// the title of a row that began or ended (b5380). The calls that the agents made to look the tool up (Droid and Hermes ask their own tools first, Grok's first name was refused) are the agent's own
/// rows, said as they came; a result that quotes the agent's own name for the tool is the agent's own text.
#[test]
fn the_real_calls_of_cursios_pane_list_are_one_title_for_every_agent() {
    let own_words = ["cursio: Pane list", "editor_cursio_", "Run mcp_cursio_", "(cursio MCP Server)"];
    for case in &ACP_WIRE_TRACES[6..11] {
        let label = case.trace_file;
        let replay = replay_acp_wire_trace(case);
        let titles: Vec<&str> = replay.lines().filter(|line| line.starts_with("ToolBegan ") || line.starts_with("ToolEnded ")).filter_map(title_of).collect();
        let said = titles.iter().filter(|title| **title == "mcp__cursio__pane_list").count();
        assert!(said >= 2, "{label}: the call is said as `mcp__cursio__pane_list` on the row that began and on the one that ended, not {said} times:\n{replay}");
        for title in &titles {
            assert!(own_words.iter().all(|word| !title.contains(word)), "{label}: {title}");
        }
    }
}

#[test]
fn wire_trace_droid_read() {
    run_acp_wire_trace_case(&ACP_WIRE_TRACES[11]);
}

#[test]
fn wire_trace_devin_read() {
    run_acp_wire_trace_case(&ACP_WIRE_TRACES[12]);
}

#[test]
fn wire_trace_antigravity_read() {
    run_acp_wire_trace_case(&ACP_WIRE_TRACES[13]);
}

#[test]
fn wire_trace_gemini_read() {
    run_acp_wire_trace_case(&ACP_WIRE_TRACES[14]);
}

#[test]
fn wire_trace_hermes_read() {
    run_acp_wire_trace_case(&ACP_WIRE_TRACES[15]);
}

#[test]
fn wire_trace_grok_read() {
    run_acp_wire_trace_case(&ACP_WIRE_TRACES[16]);
}

/// The real reads of `notes.txt` begin and end as ONE row that names the file, for every agent (b5377): Droid titled its read `Read notes.txt` and it stays so; Devin titled it `Read file`, Antigravity
/// `File notes.txt` and Gemini CLI `notes.txt`, none of which sets a row that names the file and opens it, and each card says `Read` and the path that the call named.
#[test]
fn the_real_reads_of_notes_txt_are_one_row_that_names_the_file_for_every_agent() {
    let named = ["Read notes.txt", "Read /work/project/notes.txt", "Read /work/project/notes.txt", "Read /work/project/notes.txt"];
    for (case, want) in ACP_WIRE_TRACES[11..15].iter().zip(named) {
        let label = case.trace_file;
        let replay = replay_acp_wire_trace(case);
        let titles_of = |lead: &str| -> Vec<&str> { replay.lines().filter(|line| line.starts_with(lead)).filter_map(title_of).collect() };
        assert_eq!(titles_of("ToolBegan "), [want], "{label}: the row begins as one read that names the file:\n{replay}");
        assert_eq!(titles_of("ToolEnded "), [want], "{label}: and ends as the same row:\n{replay}");
    }
}
