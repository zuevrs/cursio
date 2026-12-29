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
//!
//! Since the card of Grok says the result of a call of a tool of a server where Grok keeps it (`rawOutput.output.OkayOutput`; `result_without_marks`) and the row no longer ends with nothing under it, the
//! end of the call of `pane_list` in `grok_tools.expected` (`ToolEnded id="call_e0766d7c249b46ecab8edd4d"`) says `details=[out:"[]"]` where it said `details=[]`. The file was mended to that
//! new fact, by that line only.
//!
//! Since the card of Hermes Agent leaves out of a result what its adapter writes into the words for its model (the first line `NAME result`, where NAME is the name that the model knows the tool by, and the
//! bullet `- **result:** `), two lines of `hermes_tools.expected` were mended to that new fact: the end of `pane_list` (`ToolEnded id="call_5c762abe8ca748da9f32ad90"`) says `details=[out:"[]"]`
//! where it said the two lines `mcp__editor_cursio_86ff2559__pane_list result` and `- **result:** []`, and the end of `tool_describe` (`ToolEnded id="call_b94ed637a91e43738e7cbe57"`) says `details=[]`
//! where it said the whole schema of the tool in nested bullets (the title says the call).
//!
//! Since the card of Gemini CLI says the one line that the error of a call of a tool of a server holds and not the wrapper that the agent sent its model (`MCP tool 'pane_list' reported tool error for function call:
//! {...} with response: [...]`; `result_without_marks`), the end of the failed `pane_list` in `gemini_tools.expected` (`ToolEnded id="mcp_cursio_pane_list__mcp_cursio_pane_list_1796399407535_0"`)
//! says `details=[out:"Invalid input: expected record, received array"]` where it said the first words of the wrapper. The file was mended to that new fact, by that line only.
//!
//! Since the replay of `antigravity_tools`, `gemini_tools` and `grok_tools` HOLDS the request of the agent to be let call the tool and answers it with the first offer that allows once (`TRACES_THAT_ASK`), each of
//! the three `.expected` files has lines that are NEW, the cards that the window is told, and none of its lines changed: `Ask what=permission title=... offers=[...]` once in `antigravity_tools` (line 12) and
//! in `gemini_tools` (line 12) and twice in `grok_tools` (lines 13 and 19). Every other `.expected` file is as it was: those replays allow every request at once.
//!
//! `grok_loop.expected` is NEW (the real wire of Grok Build 1.0.89 running `/loop 1m say ok`, cut to its first fire) and is replayed with the Thread left open when the first turn ends
//! (`TRACES_THAT_GO_ON`). Replayed by the engine as it was before the card of Grok said which helper is a fire's turn (`is_scheduled_turn`), it had two lines that the file now lacks:
//! `Subagents items=[grok-sess-2:general-purpose:running:desc="loop: Say ok. Report exactly one line: ok. Do no checks, run no co... (every 1 minute)":...]` when the fire began and the same row
//! `completed` when it ended, the helper row that every fire of the loop made. No other `.expected` file changed.
//!
//! Since the card of Grok says a read whose title has the file in code marks without them (`read_without_marks`), the end of the read in `grok_read.expected` (line 45, `ToolEnded
//! id="call_d6365be56d734beea1e986ae"`) says `title="Read notes.txt"`, as the row began, where it said ``title="Read `notes.txt`"``. The file was mended to that new fact, by that line only.
//!
//! Since the card of Grok says the message of a call of `use_tool` that failed without the line that Grok puts before it (``Tool `pane_list` failed via `use_tool`: ``; `failure_words`), the end of the refused call in
//! `grok_tools.expected` (line 14, `ToolEnded id="call_f61c470aed5144399ee5f30f"`) says `details=[out:"'pane_list' is not a valid MCP tool name. ..."]` where it said `details=[out:"Tool `pane_list` failed via `use_tool`:
//! 'pane_list' is not ..."]`. The file was mended to that new fact, by that line only.
//!
//! Since the cards of Droid, Gemini CLI, Grok and Antigravity say that their agent comes back to a session (`Wake::Load`: every recorded `initialize` of the four says `loadSession: true`, and the engine
//! tells a window so with `Event::Wakeable`), the 18 `.expected` files of those four agents say `Wakeable can=true` where they said `can=false`. No other line of any of them changed.
//!
//! Since the cards of Hermes Agent and Devin say the same (a real go-back of each by `session/load`, 2026-12-11, `traces/hermes/hermes_resume.jsonl` and `traces/devin/devin_resume.jsonl`, read by `vendors::wake_traces_tests`),
//! the 9 `.expected` files of those two agents (seven of Hermes Agent, two of Devin) say `Wakeable can=true` where they said `can=false`. No other line of any of them changed.
//!
//! Each offer of those `Ask` lines (lines 12, 12, 13 and 19) is said by its kind and then its own words as the card shows them (`allow_once "Allow"`): by the kinds only, two offers of the same kind (Gemini's
//! two that allow always) would read as one offer said twice.
//!
//! Since the card of Hermes Agent says the title of its call that looks a tool up as the words after the name of the tool (`reword_call`), the three lines of that call in `hermes_tools.expected` (lines 11 to 13, `ToolBegan`,
//! `Working` and `ToolEnded` of `call_b94ed637a91e43738e7cbe57`) say `Reading tool details · 1 tool` where they said `tool_describe: Reading tool details · 1 tool`. The file was mended to that new fact, by those lines only.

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
    crate::testkit::tree::root().join("core/src/vendors/traces")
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
        handoff_touched: &["core/src/vendors/omp.rs"],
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

pub(super) struct AcpWireTraceCase {
    pub(super) vendor: VendorId,
    pub(super) trace_file: &'static str,
    expected_file: &'static str,
    pub(super) prompt: &'static str,
}

pub(super) const ACP_WIRE_TRACES: &[AcpWireTraceCase] = &[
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
    // The first fire of a `/loop` of Grok Build 1.0.89, cut from its real wire: the fire, the helper that it spawns and the turn that Grok begins by itself when the helper ends.
    AcpWireTraceCase {
        vendor: VendorId::Grok,
        trace_file: "grok/grok_loop.jsonl",
        expected_file: "grok/grok_loop.expected",
        prompt: "/loop 1m say ok",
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
        // A card that the agent asked the person to answer (only the traces in `TRACES_THAT_ASK` hold one): what it asks, the title as the window gets it, and what each offer does, in order.
        chat::Event::Ask { what, title, .. } => {
            let what = match what {
                chat::AskKind::Permission => "permission",
                chat::AskKind::Question => "question",
                chat::AskKind::Plan => "plan",
            };
            format!("Ask what={what} title={title:?} offers=[{}]", card_offers(event))
        }
        chat::Event::Over => "Over".to_string(),
        other => serde_json::to_string(other).unwrap_or_default(),
    }
}

/// The recordings in which the agent asked the person to let it call a tool (`session/request_permission`). Their replay HOLDS each request as the card that the window is told, writes it in the
/// `.expected` file (`Ask what=... title=... offers=[...]`), and then answers it with the first offer that allows once, so that the trace goes on. A replay of any other trace allows every request at once
/// (`--approve all`) and so shows no card.
pub(super) const TRACES_THAT_ASK: [&str; 3] = ["antigravity/antigravity_tools.jsonl", "gemini/gemini_tools.jsonl", "grok/grok_tools.jsonl"];

/// The recordings in which the agent goes on by itself after the result of the prompt (the turn that Grok begins when a helper ends, the fire of its schedule): the Thread is not ended with the first
/// turn, as it is for every other trace (`once`), so that what comes after the result is replayed as it is in a Thread that stays open.
const TRACES_THAT_GO_ON: [&str; 1] = ["grok/grok_loop.jsonl"];

/// What a replay does with a request of the agent to be let call a tool.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Asks {
    /// It is allowed at once and no card is drawn (`--approve all`): how every trace is replayed but the ones in `TRACES_THAT_ASK`.
    Allowed,
    /// It is held as a card that a person is there to answer, and answered with the first offer that allows once.
    Held,
}

/// What a replay gave.
struct Replayed {
    /// The events, one line each, as the `.expected` file has them.
    events: Vec<String>,
    /// The `optionId` that each held request was answered with, in the order they were asked.
    answers: Vec<String>,
}

/// Writes down what the engine told, a line for each event, and gives back the cards that it asked now: a card that is told again (`N pending` behind it) is no new card.
fn note_told(outs: Vec<Out>, replayed: &mut Replayed, asked: &mut Vec<u64>) -> Vec<chat::Event> {
    let mut cards = Vec::new();
    for out in outs {
        let Out::Chat(ev) = out else { continue };
        if let chat::Event::Ask { id, .. } = &ev {
            if asked.contains(id) {
                continue;
            }
            asked.push(*id);
            cards.push(ev.clone());
        }
        replayed.events.push(format_chat_event(&ev));
    }
    cards
}

/// Answers a held card with its first offer that allows once (each offer says what it does in `shape.ways`, as the protocol has it) and gives back the cards that the answer made the engine ask next, if the agent had
/// asked more than one. A card with no such offer is not answered, and the replay says so: no other offer is a guess that is safe to make for the person.
fn answer_card(engine: &mut Engine, card: &chat::Event, label: &str, at_line: usize, replayed: &mut Replayed, asked: &mut Vec<u64>) -> Result<Vec<chat::Event>, String> {
    let chat::Event::Ask { id, title, shape, .. } = card else { return Ok(Vec::new()) };
    let Some(at) = shape.ways.iter().position(|way| way == "allow_once") else {
        return Err(format!(
            "{label} line {at_line}: the request {title:?} has no allow_once offer (its offers: [{}]), so the replay did not answer it",
            card_offers(card)
        ));
    };
    let json = serde_json::to_string(&chat::Input::Answer { ask: *id, choice: Some(at) }).expect("an answer is JSON");
    let mut next = Vec::new();
    for out in engine.on(Ev::Key(Key::Chat(json)), Duration::ZERO) {
        match out {
            // The answer that went to the agent: which offer it is.
            Out::Agent(line) => {
                let reply: Value = serde_json::from_str(&line).unwrap_or(Value::Null);
                if let Some(option) = reply.pointer("/result/outcome/optionId").and_then(Value::as_str) {
                    replayed.answers.push(option.to_string());
                }
            }
            // The card's own echo of that answer is the replay's doing and no part of what the agent said.
            Out::Chat(chat::Event::Answered { .. }) => {}
            other => next.extend(note_told(vec![other], replayed, asked)),
        }
    }
    Ok(next)
}

/// What each offer of a card does, in order, as the protocol says it (`allow_once`, `reject_once`, ...), and the words of the offer as the person reads them on the card: a kind and then its words, or only the
/// words where the card has no kind for the offer.
fn card_offers(card: &chat::Event) -> String {
    let chat::Event::Ask { offers, shape, .. } = card else { return String::new() };
    let said: Vec<String> = offers
        .iter()
        .enumerate()
        .map(|(at, offer)| match shape.ways.get(at) {
            Some(kind) => format!("{kind} {offer:?}"),
            None => format!("{offer:?}"),
        })
        .collect();
    said.join(", ")
}

/// Replays the wire `raw` (the agent's side of a conversation) through the engine of the agent `vendor` and gives what the engine told, or why it could not go on. The Thread ends with its first turn
/// where `once` is true.
fn replay_wire(vendor: VendorId, label: &str, raw: &str, prompt: &str, asks: Asks, once: bool) -> Result<Replayed, String> {
    let spec = vendor.spec();
    let mut opts = parse_args(&[spec.tui_binary.to_string()], false, false, 80).map_err(|e| format!("{label} parse_args failed: {e}"))?;
    opts.cwd = PathBuf::from("/work/project");
    opts.chat = true;
    match asks {
        Asks::Allowed => opts.approve = Approve::All,
        // A person is there, and nothing is allowed for them beforehand: every request is a card.
        Asks::Held => {
            opts.approve = Approve::Ask;
            opts.interactive = true;
        }
    }
    opts.prompt = Some(prompt.to_string());
    opts.once = once;

    let mut engine = Engine::new(opts);
    let mut replayed = Replayed { events: Vec::new(), answers: Vec::new() };
    let mut asked = Vec::new();
    let started = engine.on(Ev::Start, Duration::ZERO);
    note_told(started, &mut replayed, &mut asked);
    for (idx, line) in raw.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let message = wire::parse(trimmed).ok_or_else(|| format!("{label} line {} is not valid JSON-RPC: {trimmed}", idx + 1))?;
        let told = engine.on(Ev::Agent(message), Duration::ZERO);
        let mut waiting: std::collections::VecDeque<chat::Event> = note_told(told, &mut replayed, &mut asked).into();
        while let Some(card) = waiting.pop_front() {
            waiting.extend(answer_card(&mut engine, &card, label, idx + 1, &mut replayed, &mut asked)?);
        }
    }
    Ok(replayed)
}

fn replay_acp_wire_trace(case: &AcpWireTraceCase) -> String {
    let spec = case.vendor.spec();
    let label = format!("[{}: {}]", spec.key, case.trace_file);
    let trace_path = traces_dir().join(case.trace_file);
    let raw = std::fs::read_to_string(&trace_path)
        .unwrap_or_else(|e| panic!("{label} failed to read {}: {e}", trace_path.display()));
    let asks = if TRACES_THAT_ASK.contains(&case.trace_file) { Asks::Held } else { Asks::Allowed };
    let once = !TRACES_THAT_GO_ON.contains(&case.trace_file);
    let replayed = replay_wire(case.vendor, &label, &raw, case.prompt, asks, once).unwrap_or_else(|e| panic!("{e}"));
    let mut rendered = replayed.events.join("\n");
    rendered.push('\n');
    rendered
}

/// What a file of expected events says for the computer that replays it. The recordings were made on a Mac, where `/x/NOTES.md` is a whole path of a file that is not there, so a call that writes it makes it and the
/// Thread tells the page `made`. Windows reads a path with no drive as not whole (`transcript::is_not_there`) and asks no disk about it, so it tells no file as made under such a path: the lines that tell one are not
/// in what it replays, and are left out of what is expected there. Anywhere else the text is as it is.
fn as_told_here(expected: String) -> String {
    if !cfg!(windows) {
        return expected;
    }
    let made_where_no_path_is_whole = |line: &str| {
        serde_json::from_str::<serde_json::Value>(line)
            .is_ok_and(|event| event["t"] == "made" && event["path"].as_str().is_some_and(|path| !std::path::Path::new(path).is_absolute()))
    };
    expected.split_inclusive('\n').filter(|line| !made_where_no_path_is_whole(line.trim_end())).collect()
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
        actual,
        as_told_here(expected),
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

/// The recording `file` of the traces, as its lines.
fn trace_lines(file: &str) -> String {
    std::fs::read_to_string(traces_dir().join(file)).unwrap_or_else(|e| panic!("{file}: {e}"))
}

/// A recording with the offers that allow once taken out of every request of the agent to be let call a tool: each card is left with nothing that the replay would answer it with.
fn without_allow_once(raw: &str) -> String {
    let lines: Vec<String> = raw
        .lines()
        .map(|line| {
            let mut message: Value = serde_json::from_str(line).expect("a line of JSON-RPC");
            if message["method"] == "session/request_permission"
                && let Some(options) = message.pointer_mut("/params/options").and_then(Value::as_array_mut)
            {
                options.retain(|option| option["kind"] != "allow_once");
            }
            message.to_string()
        })
        .collect();
    lines.join("\n")
}

/// The cards that a replay asked, one line each, as the `.expected` files of the recordings in `TRACES_THAT_ASK` have them (a card is no part of any other trace: its agent allowed the call, or asked nothing).
#[test]
fn the_cards_of_the_replays_that_ask_are_one_line_each_and_no_other_trace_has_one() {
    for case in ACP_WIRE_TRACES {
        let cards = trace_lines(case.expected_file).lines().filter(|line| line.starts_with("Ask ")).count();
        let held = TRACES_THAT_ASK.contains(&case.trace_file);
        let asked = trace_lines(case.trace_file).lines().filter(|line| line.contains("\"session/request_permission\"")).count();
        assert_eq!(cards, if held { asked } else { 0 }, "{}: a card for each request that the agent made, and none where the replay allows every call at once", case.trace_file);
        assert_eq!(asked > 0, held, "{}: the traces that hold their requests are the ones whose agent asked", case.trace_file);
    }
    // Grok asked twice in its recording (the name of the tool that it was refused first, and the right one), the other two once.
    let asked = |file: &str| trace_lines(file).lines().filter(|line| line.starts_with("Ask ")).count();
    assert_eq!(
        (asked("grok/grok_tools.expected"), asked("gemini/gemini_tools.expected"), asked("antigravity/antigravity_tools.expected")),
        (2, 1, 1)
    );
}

#[test]
fn a_held_request_is_answered_with_the_first_offer_that_allows_once_so_the_trace_goes_on() {
    // Not always the first offer: Grok and Gemini put offers that allow always before the one that allows once.
    for (vendor, file, answers) in [
        (VendorId::Grok, "grok/grok_tools.jsonl", vec!["allow-once", "allow-once"]),
        (VendorId::Gemini, "gemini/gemini_tools.jsonl", vec!["proceed_once"]),
        (VendorId::Antigravity, "antigravity/antigravity_tools.jsonl", vec!["allow"]),
    ] {
        let replayed = replay_wire(vendor, file, &trace_lines(file), "list the panes", Asks::Held, true).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(replayed.answers, answers, "{file}");
        let ended = replayed.events.iter().filter(|line| line.starts_with("ToolEnded ")).count();
        let done = replayed.events.iter().any(|line| line.starts_with("Done how=fine "));
        assert!(ended >= 1 && done, "{file}: the trace goes on to the end of the turn:\n{}", replayed.events.join("\n"));
    }
}

#[test]
fn a_request_with_no_offer_that_allows_once_is_said_in_the_failure_and_not_answered() {
    let raw = without_allow_once(&trace_lines("grok/grok_tools.jsonl"));
    assert!(!raw.contains("\"allow_once\""), "the offers that allow once are gone");
    let failure = match replay_wire(VendorId::Grok, "[grok: no allow_once]", &raw, "list the panes", Asks::Held, true) {
        Err(failure) => failure,
        Ok(replayed) => panic!("the replay answered a card that has nothing to answer it with:\n{}", replayed.events.join("\n")),
    };
    // It names the request, the line of the wire, and what the card offered, and it stops at the first card: nothing was answered.
    assert!(failure.contains("\"pane_list\""), "{failure}");
    assert!(failure.contains("line 5"), "{failure}");
    assert!(failure.contains("no allow_once offer"), "{failure}");
    // The offers that the card did have, each by its kind and then its own words; the one that allows once is not among them.
    assert!(failure.contains("allow_always \"") && failure.contains("reject_once \""), "{failure}");
    assert!(!failure.contains("allow_once \""), "{failure}");
    assert!(failure.contains("did not answer it"), "{failure}");
    // The same recording with its offers that allow once is answered, and the same card is the one that the failure names.
    let held = replay_wire(VendorId::Grok, "[grok]", &trace_lines("grok/grok_tools.jsonl"), "list the panes", Asks::Held, true).expect("a replay with an offer to answer with");
    assert!(held.events.iter().any(|line| line.starts_with("Ask what=permission title=\"pane_list\"")), "{}", held.events.join("\n"));
}

#[test]
fn a_request_with_no_offers_at_all_is_no_card_and_the_replay_goes_on() {
    // The engine answers a request that offers nothing `cancelled` and draws no card (there is nothing to choose from), so there is nothing to hold.
    let mut raw = String::new();
    for line in trace_lines("grok/grok_tools.jsonl").lines() {
        let mut message: Value = serde_json::from_str(line).expect("a line of JSON-RPC");
        if message["method"] == "session/request_permission" {
            message["params"]["options"] = json!([]);
        }
        raw.push_str(&message.to_string());
        raw.push('\n');
    }
    let replayed = replay_wire(VendorId::Grok, "[grok: no offers]", &raw, "list the panes", Asks::Held, true).expect("nothing to answer, nothing failed");
    assert!(replayed.answers.is_empty(), "{:?}", replayed.answers);
    assert!(replayed.events.iter().all(|line| !line.starts_with("Ask ")), "{}", replayed.events.join("\n"));
}

/// The lines of a replay that tell the window its helpers (`Subagents`).
fn helper_rows(events: &[String]) -> Vec<&String> {
    events.iter().filter(|line| line.starts_with("Subagents ")).collect()
}

#[test]
fn the_helper_of_the_loops_fire_has_no_row_in_the_replay_and_the_same_wire_without_the_fire_has_two() {
    let raw = trace_lines("grok/grok_loop.jsonl");
    let replayed = replay_wire(VendorId::Grok, "[grok: loop]", &raw, "/loop 1m say ok", Asks::Allowed, false).unwrap_or_else(|e| panic!("{e}"));
    assert!(helper_rows(&replayed.events).is_empty(), "the helper of a fire is the loop's turn and no helper's row:\n{}", replayed.events.join("\n"));
    // The same wire with the notice of the fire taken out: the helper has the loop's words and no fire before it, so it is an ordinary helper, running and then over.
    let without_fire: Vec<&str> = raw.lines().filter(|line| !line.contains("\"_x.ai/scheduled_task_fired\"")).collect();
    assert_eq!(without_fire.len() + 1, raw.lines().count(), "the fire is one line of the wire");
    let replayed = replay_wire(VendorId::Grok, "[grok: loop, no fire]", &without_fire.join("\n"), "/loop 1m say ok", Asks::Allowed, false).unwrap_or_else(|e| panic!("{e}"));
    let rows = helper_rows(&replayed.events);
    assert_eq!(rows.len(), 2, "a row when it began and one when it ended:\n{}", replayed.events.join("\n"));
    assert!(rows[0].contains(":running:") && rows[0].contains("desc=\"loop: "), "{}", rows[0]);
    assert!(rows[1].contains(":completed:"), "{}", rows[1]);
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

#[test]
fn wire_trace_grok_loop() {
    run_acp_wire_trace_case(&ACP_WIRE_TRACES[17]);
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
