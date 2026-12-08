//! Every state of the switch between a Thread and the agent's own screen that a person reaches, agent by agent and state by state
//! (`pack_screen_thread_states_a`; his A623, «как то много у нас проблем с туи и тредами»).
//!
//! The owner found in ten minutes of the r200 trial what no gate had seen: an empty screen after the Thread of omp, a line about "the earlier
//! session" under a Thread that had none (A619), three panes of one tab that each wore a different agent's trouble. The matrices of the earlier
//! packs walk ONE question for the agents (where the agent filed the session). This table walks the states a person is in when he presses the icon:
//! 1 a fresh screen, 2 words typed and not sent, 3 one turn done, 4 a turn at work, 5 the program has exited, 6 the screen chosen from the Sessions
//! card, 7 a Thread begun from the card, to the screen and back, 8 two panes of one agent in one folder, 9 one pane of a tab of three, 10 the icon
//! pressed twice, 11 the folder changed, 12 a pane of a Computer. Each cell is run for each of the seven agents and gives a verdict: OK, WRONG (what the
//! person sees), CANNOT TELL (only a real agent can say; the exact steps are in the run's `real_owed.md`) or n/a (the agent has no such state or door).
//!
//! Every cell ends in ONE set of assertions (`after_set`): where the keyboard is, the tab's name, the pane's mark, the folder, the project that the head
//! reads, and no note row that nobody asked for. The agents are stand-ins: what each writes is written by the test as that agent writes it, into homes made
//! for the test (`sessions::homes_for_test`), never the homes of the person who runs it, and a pane is a closed session in which nothing is spawned. The
//! table is printed (`cargo test ... switch_states -- --nocapture`).

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{self, window};
use super::switch_unwritten_tests::{Scene, command_of, folder, goes_back_to, homes_in, let_card_in, note_of, screen_is_up, session_of, stand_in, stand_in_wrote, terminal_command, thread_ended, with};
use super::*;
use crate::chat::{self, Item};
use crate::chat_states::{self, State};
use crate::projects::Found;
use crate::sessions::Product;
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
use gpui_kit::TestAppContext;
use std::path::{Path, PathBuf};

/// The seven agents of the table. The first six have two forms everywhere; dsh has its screen only where the person made the `tui` profile (`Product::has_screen`),
/// so its row is walked with the profile made (`TestHome`), and the road without it (a Thread and no door) is pinned by `forms_dsh_tests`.
const AGENTS: [Product; 7] = [Product::Claude, Product::Codex, Product::Omp, Product::Pi, Product::Cursor, Product::OpenCode, Product::Dsh];

/// What a cell says.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Verdict {
    Ok,
    /// What the person sees that is wrong.
    Wrong(String),
    /// Only a real agent can tell: why a stand-in cannot.
    Cannot(&'static str),
    /// The agent has no such state or no door to it: why.
    NoDoor(&'static str),
}

impl Verdict {
    fn show(&self) -> String {
        match self {
            Verdict::Ok => "OK".to_string(),
            Verdict::Wrong(why) => format!("WRONG: {why}"),
            Verdict::Cannot(why) => format!("CANNOT TELL: {why}"),
            Verdict::NoDoor(why) => format!("n/a: {why}"),
        }
    }
}

fn verdict(wrong: Vec<String>) -> Verdict {
    if wrong.is_empty() { Verdict::Ok } else { Verdict::Wrong(wrong.join("; ")) }
}

/// Whether the agent keeps no file of its own that is read here and is asked what it has instead (`session/list`).
fn asked(product: Product) -> bool {
    product.spec().asked_sessions.is_some()
}

/// How far ahead of the time the stand-in is made it dates the sessions it lists. The lookup of a switch takes the sessions that were written since five seconds before
/// the screen began (`SWITCH_FOUND_SLACK`), and the walk runs in shards beside other work: a cell that took longer than that between making the stand-in and starting its
/// screen had sessions that were older than the screen, and the Thread said that it could not find the earlier messages. A cell only needs the sessions to be told apart
/// (`sessions` of `acp_script`), so they are dated well ahead of any wait, where no wait can reach them.
const LISTED_AHEAD: u64 = 3_600;

/// The stand-in of an agent that is asked what it has (`session/list`): a program that answers `initialize` and the list, and nothing else. `sessions` are the
/// sessions it says it has in the folder, each with the seconds after `LISTED_AHEAD` that it says it was written at, so that two of them are told apart by their times.
fn acp_script(sessions: &[(&str, u64)], root: &Path) -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|since| since.as_secs()).unwrap_or(0) + LISTED_AHEAD;
    let rows: Vec<serde_json::Value> = sessions
        .iter()
        .map(|(id, later)| {
            serde_json::json!({
                "sessionId": id,
                "cwd": root.to_string_lossy(),
                "title": "a turn",
                "updatedAt": crate::vendors::dsh::iso_of(now + later),
            })
        })
        .collect();
    let init = serde_json::json!({
        "jsonrpc": "2.0", "id": 1,
        "result": {"protocolVersion": 1, "agentCapabilities": {"loadSession": true, "sessionCapabilities": {"list": {}, "resume": {}}}},
    });
    let list = serde_json::json!({"jsonrpc": "2.0", "id": 2, "result": {"sessions": rows}});
    format!(
        "#!/bin/sh\nwhile IFS= read -r line; do\n  case \"$line\" in\n    *'\"method\":\"initialize\"'*) printf '%s\\n' '{init}' ;;\n    *'\"method\":\"session/list\"'*) printf '%s\\n' '{list}' ;;\n  esac\ndone\n"
    )
}

/// What a cell stands on: the agent, and what a pane of it is made from. It is `Clone` so that the closure that makes a pane takes its own.
#[derive(Clone)]
struct Spec {
    product: Product,
    root: PathBuf,
    session: String,
    line: String,
}

/// A cell's own folder, the homes of the agents made for it, and (for dsh) the home that has its screen.
struct Ground {
    spec: Spec,
    dir: PathBuf,
    _homes: Box<dyn std::any::Any>,
    _dsh: Option<crate::testkit::vendors::dsh::TestHome>,
}

impl Ground {
    /// A ground for `cell` of `product`. `listed` is what an agent that is asked what it has says of its folder: nothing, or the sessions it names with the seconds
    /// after now that it says each was written at.
    #[cfg(unix)]
    fn new(cell: &str, product: Product, listed: &[(&str, u64)]) -> Ground {
        // The folder as the system names it (`/private/tmp`, not `/tmp`): the window finds a project again by that name, and the head must read the same one.
        let dir = crate::os_fs::canonical(folder(&format!("states-{cell}-{}", product.key()))).expect("the cell's folder");
        let root = dir.join("project");
        // A project that the window finds again by itself (`projects::find` reads `.git/HEAD`), or its follow would take the head's project away.
        std::fs::create_dir_all(root.join(".git")).expect("the project's .git");
        std::fs::write(root.join(".git/HEAD"), "ref: refs/heads/main\n").expect("the project's HEAD");
        let session = session_of(product);
        let line = if asked(product) {
            let agent = crate::testkit::stage::executable(&dir.join("standin-acp.sh"), acp_script(listed, &root));
            format!("\"$CURSIO_BIN\" acp --name \"{}\" -- {}", product.name(), agent.display())
        } else {
            stand_in(product)
        };
        let dsh = (product == Product::Dsh).then(|| {
            let home = crate::testkit::vendors::dsh::TestHome::new(cell);
            home.make_the_screen();
            home
        });
        let homes: Box<dyn std::any::Any> = Box::new(crate::testkit::sessions::homes_for_test(homes_in(&dir)));
        Ground { spec: Spec { product, root, session, line }, dir, _homes: homes, _dsh: dsh }
    }

    fn spec(&self) -> Spec {
        self.spec.clone()
    }

    /// What the agent writes of a session it has been in for `messages` messages, as it writes it. Where it is asked what it has, it writes nothing here.
    fn wrote(&self, session: &str, messages: usize) {
        if self.spec.product.keeps_files() {
            stand_in_wrote(&homes_in(&self.dir), &self.spec.root, self.spec.product, session, messages);
        }
    }
}

impl Drop for Ground {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// A window with one tab, `work`, of the panes `ids` side by side, each in the project of `spec.root`; `set` makes each what it is.
fn open(cx: &mut TestAppContext, spec: &Spec, ids: &[PaneId], set: impl FnOnce(&mut Workspace, &mut Context<Workspace>) + 'static) -> Scene {
    let (product, line, root) = (spec.product, spec.line.clone(), spec.root.clone());
    let ids = ids.to_vec();
    window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.agents.push(crate::config::AgentConfig { name: product.name().to_string(), command: line });
        tab_of(&mut ws, &ids, "work", window, cx);
        ws.active = 0;
        for id in &ids {
            ws.panes.get_mut(id).expect("the pane").project = Some(Found::new(root.clone(), Some("main".to_string())));
        }
        set(&mut ws, cx);
        ws
    })
}

/// The pane `pane` is the Thread of the agent: at `session` (none where the agent has said none), with a message asked and answered in it when `said`,
/// and a turn at work when `working`.
fn thread_up(ws: &Workspace, pane: PaneId, spec: &Spec, session: Option<&str>, said: bool, working: bool, cx: &mut Context<Workspace>) {
    thread_up_in(ws, pane, spec, &spec.root, session, said, working, cx);
}

/// The same, for an agent that says it works in `works_in` while the pane's own folder is the spec's (an agent that moved itself, as omp and pi do).
#[allow(clippy::too_many_arguments)]
fn thread_up_in(ws: &Workspace, pane: PaneId, spec: &Spec, works_in: &Path, session: Option<&str>, said: bool, working: bool, cx: &mut Context<Workspace>) {
    let (product, root, line, works_in) = (spec.product, spec.root.clone(), spec.line.clone(), works_in.to_path_buf());
    let session = session.map(str::to_string);
    ws.panes[&pane].terminal.update(cx, |terminal, cx| {
        terminal.started_as(&line);
        terminal.cwd = Some(root.clone());
        let mut told = vec![
            chat::Event::Reset,
            chat::Event::Hello { who: product.name().into(), cwd: works_in.to_string_lossy().into_owned(), ready: true, session },
        ];
        if said {
            told.push(chat::Event::User { text: "what is in this folder".into(), queued: false, files: Vec::new() });
            told.push(chat::Event::Said { text: "a few files".into(), fresh: true });
        }
        if working {
            told.push(chat::Event::Started);
        }
        terminal.hears(&told, cx);
    });
}

/// The pane `pane` is the agent's own screen, up, in the folder of the spec.
fn screen_up(ws: &Workspace, pane: PaneId, spec: &Spec, cx: &mut Context<Workspace>) {
    screen_is_up(ws, pane, spec.product.key(), &spec.root, cx);
}

/// What a pane is before the press, for the one set of assertions that every cell ends in.
struct Before {
    pane: PaneId,
    tab_name: Option<String>,
    mark: crate::mark::Mark,
    folder: Option<PathBuf>,
    branch: Option<PathBuf>,
}

fn before_of(cx: &mut TestAppContext, scene: &Scene, pane: PaneId) -> Before {
    cx.update(|cx| {
        let ws = scene.2.read(cx);
        Before {
            pane,
            tab_name: ws.tabs[0].name.clone(),
            mark: ws.panes[&pane].mark,
            folder: ws.panes[&pane].terminal.read(cx).cwd.clone(),
            branch: ws.branch_folder_of(pane),
        }
    })
}

/// The one set of assertions after a switch, for every cell: the new pane is where the old one was and has the keyboard (the field of the Thread, the
/// screen), the tab is called what it was, the pane wears its mark, it works in the folder, the head reads the same project (what the chip over the field
/// of the Thread is made from), and the Thread has no row of a note that nobody asked for. What is wrong is said in words.
fn after_set(ws: &Workspace, window: &Window, before: &Before, new: PaneId, cx: &gpui_kit::App) -> Vec<String> {
    let mut wrong = Vec::new();
    let Some(pane) = ws.panes.get(&new) else { return vec![format!("pane {new} is not in the window")] };
    if ws.panes.contains_key(&before.pane) {
        wrong.push("the old pane was not let go of".to_string());
    }
    if ws.tabs[0].focused != new {
        wrong.push(format!("the tab's pane in front is {}, not the new one", ws.tabs[0].focused));
    }
    if !pane.focus_handle(cx).contains_focused(window, cx) {
        wrong.push(if pane.shows_chat() { "the keyboard is not in the field of the Thread" } else { "the keyboard is not on the screen" }.to_string());
    }
    if ws.tabs[0].name != before.tab_name {
        wrong.push(format!("the tab is called {:?}, not {:?}", ws.tabs[0].name, before.tab_name));
    }
    if pane.mark != before.mark {
        wrong.push(format!("the pane wears {:?}, not {:?}", pane.mark, before.mark));
    }
    let terminal = pane.terminal.read(cx);
    if terminal.cwd != before.folder {
        wrong.push(format!("the folder is {:?}, not {:?}", terminal.cwd, before.folder));
    }
    if ws.branch_folder_of(new) != before.branch {
        wrong.push(format!("the head reads the project {:?}, not {:?}", ws.branch_folder_of(new), before.branch));
    }
    if let Some(log) = terminal.chat() {
        let notes: Vec<&str> = log.items.iter().filter_map(|item| if let Item::Note { text, .. } = item { Some(text.as_str()) } else { None }).collect();
        if !notes.is_empty() {
            wrong.push(format!("the Thread has note rows that nobody asked for: {notes:?}"));
        }
    }
    wrong
}

/// Every line that a pane says to the person after a switch: its foot line, what its Thread is in (the line of a Thread that begins anew, the one of a
/// session that is only resumed, the card of one that did not open), the notes in its list, and what the card of the switch will say once the other form is up.
fn said_in(ws: &Workspace, pane: PaneId, cx: &gpui_kit::App) -> Vec<String> {
    let mut said = Vec::new();
    if let Some(note) = note_of(ws, pane) {
        said.push(note);
    }
    let terminal = ws.panes[&pane].terminal.read(cx);
    if let Some(log) = terminal.chat() {
        let state = chat_states::state_of(log, None, terminal.began_anew());
        if !matches!(state, State::Plain) {
            said.push(crate::testkit::thread_states::describe(&state, &log.who));
        }
        for item in &log.items {
            if let Item::Note { text, .. } = item {
                said.push(text.clone());
            }
        }
    }
    if let Some(held) = ws.panes[&pane].switching.as_ref().and_then(|held| held.then_says.clone()) {
        said.push(held);
    }
    said
}

/// What a press left, read once the other form is up: what was typed into the pane that took the place, what it says, whether it says that it began anew,
/// and what the one set of assertions found wrong.
struct Seen {
    typed: String,
    said: Vec<String>,
    anew: bool,
    wrong: Vec<String>,
}

impl Seen {
    /// Whether the pane says that it began anew, in whichever of its two voices.
    fn begins_anew(&self) -> bool {
        self.anew || self.said.iter().any(|line| is_a_beginning_line(line))
    }

    /// Whether the pane says that it began anew in more than one line: a loss is said once (`voice.md`), the bridge and the switch share one sentence (`join_says`).
    fn says_it_twice(&self) -> bool {
        self.said.iter().filter(|line| is_a_beginning_line(line)).count() > 1
    }
}

/// The rule of one voice (`voice.md`): a line that a switch says is in the words of the window, so it has none of the program's own (session, ACP, chat), and a
/// line that says something of the beginning of a Thread or of a screen names the agent it is about. What breaks it is said in words, one fault for a word.
fn voice_faults(lines: &[String], agent: Option<&str>) -> Vec<String> {
    let mut faults = Vec::new();
    for line in lines {
        let words: Vec<String> = line.split(|c: char| !c.is_alphanumeric()).map(str::to_ascii_lowercase).collect();
        for banned in ["session", "sessions", "acp", "chat"] {
            if words.iter().any(|word| word == banned) {
                faults.push(format!("voice: {line:?} says {banned:?}, which is the program's word and not the window's"));
            }
        }
        if is_a_beginning_line(line) && agent.is_some_and(|agent| !line.contains(agent)) {
            faults.push(format!("voice: {line:?} does not name {}", agent.unwrap_or_default()));
        }
    }
    faults
}

/// Reads what the pane `new` says and is, and then lets the card of the switch go, so that the next press is a press of its own.
fn read(cx: &mut TestAppContext, scene: &Scene, before: &Before, new: PaneId) -> Seen {
    with(cx, scene.1, &scene.2, |ws, window, cx| {
        let seen = {
            let said = said_in(ws, new, cx);
            let mut wrong = after_set(ws, window, before, new, cx);
            wrong.extend(voice_faults(&said, ws.switch_of(new, cx).map(|switch| switch.product.name())));
            let terminal = ws.panes[&new].terminal.read(cx);
            Seen { typed: command_of(ws, new, cx), said, anew: terminal.began_anew(), wrong }
        };
        if let Some(pane) = ws.panes.get_mut(&new) {
            pane.switching = None;
        }
        seen
    })
}

/// A press of the switch of `pane`, with nothing on its way: the pane that takes its place, and what was typed into it. `None` where the press did nothing.
fn press(cx: &mut TestAppContext, scene: &Scene, pane: PaneId) -> Option<(PaneId, String)> {
    let (new, typed) = with(cx, scene.1, &scene.2, |ws, window, cx| {
        let known: Vec<PaneId> = ws.panes.keys().copied().collect();
        // The person presses the icon of the pane he works in: it has the keyboard, and the pane that takes its place has it after.
        ws.tabs[0].focused = pane;
        ws.switch_form_with(pane, None, false, window, cx);
        let new = ws.panes.keys().copied().find(|id| !known.contains(id)).unwrap_or(pane);
        (new, command_of(ws, new, cx))
    });
    (new != pane).then_some((new, typed))
}

/// The id that a command asks the agent to go back to (`--resume ID`), or the one that an agent mints for a conversation that is new.
fn session_in(typed: &str, product: Product, new: PaneId) -> String {
    typed
        .split(" --resume ")
        .nth(1)
        .and_then(|rest| rest.split_whitespace().next())
        .map(str::to_string)
        .unwrap_or_else(|| format!("{}-minted-{new}", product.key()))
}

/// The Thread comes up in `new`, as its agent tells it: in the session it was asked to go back to, or in one it minted. The lookups that the agents that are
/// asked what they have run in the background are run out first (the pane is held until they answer, and what it is typed is known then). What was typed
/// into the pane at last is returned.
fn thread_comes_up(cx: &mut TestAppContext, scene: &Scene, spec: &Spec, new: PaneId) -> String {
    cx.run_until_parked();
    let typed = with(cx, scene.1, &scene.2, |ws, _, cx| command_of(ws, new, cx));
    let id = session_in(&typed, spec.product, new);
    with(cx, scene.1, &scene.2, |ws, _, cx| {
        ws.panes[&new].terminal.update(cx, |terminal, cx| {
            let hello = chat::Event::Hello { who: spec.product.name().into(), cwd: spec.root.to_string_lossy().into_owned(), ready: true, session: Some(id) };
            terminal.hears(&[chat::Event::Reset, hello], cx);
        });
    });
    cx.run_until_parked();
    typed
}

/// The agent's own screen comes up in `new`, and the card of the switch begins to go out: what the pane says once it is up is said then (`watch_switch`).
fn screen_comes_up(cx: &mut TestAppContext, scene: &Scene, spec: &Spec, new: PaneId) {
    with(cx, scene.1, &scene.2, |ws, _, cx| {
        screen_is_up(ws, new, spec.product.key(), &spec.root, cx);
        let_card_in(ws, new, Duration::from_millis(400));
        ws.watch_switch(new, cx);
    });
}

/// The words of the line that a pane says when it begins anew, in whichever form it is told (a Thread's own line, a screen's foot line).
fn is_a_beginning_line(line: &str) -> bool {
    line.contains("could not find") || line.contains("starts empty") || line.contains("starts a new one")
}

/// A press that went to a Thread, and what the Thread is: `wrong` gets what is wrong where it does not go back to `session` (or where it should begin plain),
/// begins anew where nothing was lost, or fails the one set of assertions. `how` says in which state the press was.
fn thread_is(wrong: &mut Vec<String>, how: &str, seen: &Seen, typed: &str, session: Option<&str>) {
    match session {
        Some(session) => {
            if !goes_back_to(typed, session) {
                wrong.push(format!("{how}: typed {typed:?}, not a Thread at {session}"));
            }
        }
        None => {
            if typed.contains("--resume") {
                wrong.push(format!("{how}: typed {typed:?}: it goes back to a session that was never there"));
            }
        }
    }
    if seen.begins_anew() {
        wrong.push(format!("{how}: the Thread says {:?} where nothing was lost", seen.said));
    }
    if seen.says_it_twice() {
        wrong.push(format!("{how}: the Thread says the same loss twice: {:?}", seen.said));
    }
    wrong.extend(seen.wrong.iter().map(|fault| format!("{how}: {fault}")));
}

/// A press that went to the screen, and what the screen is: it goes back to `session`, says nothing, and passes the one set of assertions.
fn screen_is(wrong: &mut Vec<String>, how: &str, seen: &Seen, product: Product, session: &str) {
    let back = terminal_command(product, Some(session));
    if seen.typed != back {
        wrong.push(format!("{how}: typed {:?}, not {back:?}", seen.typed));
    }
    if seen.begins_anew() {
        wrong.push(format!("{how}: the screen says {:?} where nothing was lost", seen.said));
    }
    if seen.says_it_twice() {
        wrong.push(format!("{how}: the screen says the same loss twice: {:?}", seen.said));
    }
    wrong.extend(seen.wrong.iter().map(|fault| format!("{how}: {fault}")));
}

/// Cell 1: A fresh screen, nothing typed, the Thread icon pressed: a plain new Thread that says nothing of an earlier session (A619, `fix231`).
#[cfg(unix)]
fn c1_fresh_screen(cx: &mut TestAppContext, product: Product, base: PaneId) -> Verdict {
    let ground = Ground::new("c1", product, &[]);
    let spec = ground.spec();
    let pane = base;
    let s = spec.clone();
    let scene = open(cx, &spec, &[pane], move |ws, cx| screen_up(ws, pane, &s, cx));
    let before = before_of(cx, &scene, pane);
    let Some((new, _)) = press(cx, &scene, pane) else { return Verdict::Wrong("the press did nothing".to_string()) };
    let typed = thread_comes_up(cx, &scene, &spec, new);
    let seen = read(cx, &scene, &before, new);
    let mut wrong = Vec::new();
    thread_is(&mut wrong, "a fresh screen", &seen, &typed, None);
    verdict(wrong)
}

/// What the box of Claude Code's and Codex's own screen holds, as recorded (`switch_words_tests`), and the words that the Thread has in its field after the press.
/// The agent draws `screen` as it was captured on the real agent (`vendors/real_screens`): the pane is as wide and as tall as the capture, the screen is cleared, the
/// rows are drawn from the top and the cursor is put where the agent's stood (omp's box is read by it).
fn draw_real(cx: &mut TestAppContext, scene: &Scene, pane: PaneId, screen: &crate::testkit::vendors::real_screens_tests::Screen) {
    let (columns, rows, text) = (screen.columns as u16, screen.rows as u16, screen.text);
    let place = screen.cursor().map(|cursor| format!("\x1b[{};{}H", cursor.row + 1, cursor.column + 1)).unwrap_or_default();
    with(cx, scene.1, &scene.2, move |ws, _, cx| {
        ws.panes[&pane].terminal.update(cx, |terminal, _| {
            terminal.copy_dimensions((columns, rows, 8.0, 16.0));
            let body = text.trim_end_matches('\n').replace('\n', "\r\n");
            let mut term = terminal.term.lock();
            Processor::<StdSyncHandler>::new().advance(&mut *term, format!("\x1b[2J\x1b[H{body}{place}").as_bytes());
        });
    });
}

/// The screen that the agent REALLY drew with half a message typed in its box and none sent, where one was captured (`real_screens/*_110x34_typed.txt`: Claude Code, Codex, omp,
/// OpenCode, Cursor Agent and, since 2026-12-04, pi and six more that this table does not walk; the table's key of Cursor Agent is `cursor`).
fn real_typed_screen(product: Product) -> Option<&'static crate::testkit::vendors::real_screens_tests::Screen> {
    let key = if product == Product::Cursor { "cursor" } else { product.key() };
    crate::testkit::vendors::real_screens_tests::screens_of(key).find(|screen| screen.state == "typed" && screen.columns == 110)
}

/// Cell 2: Words typed in the box of the agent's screen and not sent, the Thread icon pressed. The words go into the field where the card of the agent reads its box
/// (`VendorSpec::draft_frame`: every card but Cursor Agent's and dsh's), and no line says that earlier messages were lost, for there were none: nothing was sent, so the agent wrote no file
/// and lists no session. Where the card reads no box (Cursor Agent, dsh) the words are not carried and the Thread must still not claim a loss that was none.
#[cfg(unix)]
fn c2_typed_not_sent(cx: &mut TestAppContext, product: Product, base: PaneId) -> Verdict {
    let ground = Ground::new("c2", product, &[]);
    let spec = ground.spec();
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir(&format!("states-c2-{}", product.key()));
    let pane = base;
    let real = real_typed_screen(product);
    let s = spec.clone();
    let scene = open(cx, &spec, &[pane], move |ws, cx| screen_up(ws, pane, &s, cx));
    if let Some(screen) = real {
        draw_real(cx, &scene, pane, screen);
    }
    // Words are typed into the agent's box after it is in front, and no Return: nothing is sent, and the words stay in the box.
    with(cx, scene.1, &scene.2, |ws, _, cx| ws.panes[&pane].terminal.update(cx, |terminal, _| terminal.typed_for_test(Duration::ZERO)));
    let before = before_of(cx, &scene, pane);
    let Some((new, _)) = press(cx, &scene, pane) else { return Verdict::Wrong("the press did nothing".to_string()) };
    let typed = thread_comes_up(cx, &scene, &spec, new);
    let seen = read(cx, &scene, &before, new);
    let field = cx.update(|cx| {
        let chat = scene.2.read(cx).panes[&new].chat.clone();
        chat.map(|chat| chat.read(cx).draft(cx))
    });
    let mut wrong = Vec::new();
    thread_is(&mut wrong, "words typed and not sent", &seen, &typed, None);
    let carried = real.and_then(|screen| screen.words);
    if let Some(words) = carried
        && field.as_deref() != Some(words)
    {
        wrong.push(format!("the words of the box are not in the field: {field:?}, not {words:?}"));
    }
    if !wrong.is_empty() {
        return Verdict::Wrong(wrong.join("; "));
    }
    match carried {
        Some(_) => Verdict::Ok,
        None => Verdict::Cannot("the card of this agent reads no box, so the words typed are not carried and no line says that they go; whether that is what the owner wants is his to say"),
    }
}

/// Cell 3: One turn done, the icon pressed. On the screen: the Thread goes back to the session of that turn, whether the agent said its id by its hooks or said nothing and what it
/// wrote (the files, or what it says it has) tells which it is. In the Thread: the screen goes back to the session its Thread is in, which is the case of A549, omp's empty screen.
/// Nothing is said of a beginning in any of the three.
#[cfg(unix)]
fn c3_one_turn_done(cx: &mut TestAppContext, product: Product, base: PaneId) -> Verdict {
    let mut wrong = Vec::new();
    for (n, how) in ["one turn done on the screen, the hooks said the id", "one turn done on the screen, nothing said the id", "one turn done in the Thread"].into_iter().enumerate() {
        let (hooks, from_thread) = (n == 0, n == 2);
        let session = session_of(product);
        let listed: Vec<(&str, u64)> = if asked(product) && n == 1 { vec![(session.as_str(), 0)] } else { Vec::new() };
        let ground = Ground::new(&format!("c3{n}"), product, &listed);
        let spec = ground.spec();
        let pane = base + n as PaneId;
        let s = spec.clone();
        let scene = open(cx, &spec, &[pane], move |ws, cx| {
            if from_thread {
                thread_up(ws, pane, &s, Some(&s.session), true, false, cx);
                return;
            }
            screen_up(ws, pane, &s, cx);
            if hooks {
                ws.panes[&pane].terminal.update(cx, |terminal, _| terminal.agent_says_session(&s.session));
            }
        });
        // The agent writes its session after the pane began, as it does: what a switch finds by the files is what was written since.
        ground.wrote(&spec.session, 1);
        if !from_thread {
            with(cx, scene.1, &scene.2, |ws, _, cx| ws.panes[&pane].terminal.update(cx, |terminal, _| terminal.sent_for_test(Duration::ZERO)));
        }
        let before = before_of(cx, &scene, pane);
        let Some((new, _)) = press(cx, &scene, pane) else {
            wrong.push(format!("{how}: the press did nothing"));
            continue;
        };
        if from_thread {
            screen_comes_up(cx, &scene, &spec, new);
            let seen = read(cx, &scene, &before, new);
            screen_is(&mut wrong, how, &seen, product, &spec.session);
        } else {
            let typed = thread_comes_up(cx, &scene, &spec, new);
            let seen = read(cx, &scene, &before, new);
            thread_is(&mut wrong, how, &seen, &typed, Some(&spec.session));
        }
    }
    verdict(wrong)
}

/// Cell 4: A turn still at work when the icon is pressed, in the Thread and on the screen: the first press asks and breaks nothing, the second (after the question could
/// be read) switches and goes back to the session.
#[cfg(unix)]
fn c4_turn_at_work(cx: &mut TestAppContext, product: Product, base: PaneId) -> Verdict {
    let mut wrong = Vec::new();
    for (n, from_thread) in [true, false].into_iter().enumerate() {
        let ground = Ground::new(&format!("c4{n}"), product, &[]);
        let spec = ground.spec();
        let pane = base + n as PaneId;
        ground.wrote(&spec.session, 1);
        let s = spec.clone();
        let scene = open(cx, &spec, &[pane], move |ws, cx| {
            if from_thread {
                thread_up(ws, pane, &s, Some(&s.session), true, true, cx);
            } else {
                screen_up(ws, pane, &s, cx);
                ws.panes[&pane].terminal.update(cx, |terminal, _| {
                    terminal.resumes(s.session.clone());
                    super::switch_back_tests::at_work(terminal, s.product.name(), &s.session);
                });
            }
        });
        let before = before_of(cx, &scene, pane);
        let how = if from_thread { "the Thread at work" } else { "the screen at work" };
        let first = with(cx, scene.1, &scene.2, |ws, window, cx| {
            ws.switch_form_with(pane, None, false, window, cx);
            (ws.tabs[0].focused == pane, note_of(ws, pane))
        });
        if !first.0 {
            wrong.push(format!("{how}: the first press switched at once and broke the turn off unasked"));
            continue;
        }
        if !first.1.as_deref().is_some_and(|note| note.contains("is at work") && note.contains(product.name())) {
            wrong.push(format!("{how}: the first press said {:?}, and not who is at work", first.1));
        }
        let second = with(cx, scene.1, &scene.2, |ws, window, cx| {
            ws.switching.age_for_test(Duration::from_secs(1));
            ws.switch_form_with(pane, None, false, window, cx);
            let new = ws.tabs[0].focused;
            (new != pane).then_some(new)
        });
        let Some(new) = second else {
            wrong.push(format!("{how}: the second press, after the question could be read, did not switch"));
            continue;
        };
        if from_thread {
            screen_comes_up(cx, &scene, &spec, new);
            let seen = read(cx, &scene, &before, new);
            screen_is(&mut wrong, how, &seen, product, &spec.session);
        } else {
            let typed = thread_comes_up(cx, &scene, &spec, new);
            let seen = read(cx, &scene, &before, new);
            thread_is(&mut wrong, how, &seen, &typed, Some(&spec.session));
        }
    }
    verdict(wrong)
}

/// Cell 5: The program has exited. A Thread whose program is over has a band with two buttons, `Open in Terminal` and `Resume Thread`: each goes to the right form at the
/// session. A screen whose program has exited has no switch to offer; a press that comes all the same changes nothing and says in one line why (his A1133b: it used to say nothing).
#[cfg(unix)]
fn c5_program_exited(cx: &mut TestAppContext, product: Product, base: PaneId) -> Verdict {
    let mut wrong = Vec::new();
    for (n, button) in ["chat-ended-terminal", "chat-ended-resume"].into_iter().enumerate() {
        let ground = Ground::new(&format!("c5{n}"), product, &[]);
        let spec = ground.spec();
        let pane = base + n as PaneId;
        ground.wrote(&spec.session, 1);
        let s = spec.clone();
        let scene = open(cx, &spec, &[pane], move |ws, cx| {
            thread_up(ws, pane, &s, Some(&s.session), true, false, cx);
            thread_ended(ws, pane, &s.root, cx);
        });
        let before = before_of(cx, &scene, pane);
        popover_kit::click(cx, scene.1, "chat-ended", button);
        let new = cx.update(|cx| scene.2.read(cx).tabs[0].focused);
        let how = format!("the band of an ended Thread, {button}");
        if new == pane {
            wrong.push(format!("{how}: the press did nothing"));
            continue;
        }
        if button == "chat-ended-terminal" {
            screen_comes_up(cx, &scene, &spec, new);
            let seen = read(cx, &scene, &before, new);
            screen_is(&mut wrong, &how, &seen, product, &spec.session);
        } else {
            let typed = thread_comes_up(cx, &scene, &spec, new);
            let seen = read(cx, &scene, &before, new);
            thread_is(&mut wrong, &how, &seen, &typed, Some(&spec.session));
        }
    }
    // The screen whose program has exited offers nothing. Mended to the new fact (his A1133b: a press that cannot go says why): a press that comes all the same (the key, the palette) leaves the pane
    // as it is and says one line, in the words of the window; this cell held the old fact, that it said nothing.
    let ground = Ground::new("c5x", product, &[]);
    let spec = ground.spec();
    let pane = base + 2;
    let s = spec.clone();
    let scene = open(cx, &spec, &[pane], move |ws, cx| {
        screen_up(ws, pane, &s, cx);
        ws.panes[&pane].terminal.update(cx, |terminal, _| terminal.exited = Some(0));
    });
    let (offered, stays, said) = with(cx, scene.1, &scene.2, |ws, window, cx| {
        let offered = ws.form_to_switch_to(pane, cx);
        ws.switch_form_with(pane, None, false, window, cx);
        (offered, ws.tabs[0].focused == pane, note_of(ws, pane))
    });
    if offered.is_some() || !stays {
        wrong.push(format!("a screen whose program exited: offers {offered:?}, stays {stays}"));
    }
    match said {
        Some(line) => wrong.extend(voice_faults(&[line], None)),
        None => wrong.push("a screen whose program exited: a press that goes nowhere says nothing of why".to_string()),
    }
    verdict(wrong)
}

/// Cell 6: The screen was chosen from the Sessions card (the pane knows the session it was begun to go back to), the Thread icon pressed: the Thread goes back to it.
#[cfg(unix)]
fn c6_screen_from_the_card(cx: &mut TestAppContext, product: Product, base: PaneId) -> Verdict {
    let ground = Ground::new("c6", product, &[]);
    let spec = ground.spec();
    let pane = base;
    ground.wrote(&spec.session, 1);
    let s = spec.clone();
    let scene = open(cx, &spec, &[pane], move |ws, cx| {
        screen_up(ws, pane, &s, cx);
        ws.panes[&pane].terminal.update(cx, |terminal, _| terminal.resumes(s.session.clone()));
    });
    let before = before_of(cx, &scene, pane);
    let Some((new, _)) = press(cx, &scene, pane) else { return Verdict::Wrong("the press did nothing".to_string()) };
    let typed = thread_comes_up(cx, &scene, &spec, new);
    let seen = read(cx, &scene, &before, new);
    let mut wrong = Vec::new();
    thread_is(&mut wrong, "a screen chosen from the card", &seen, &typed, Some(&spec.session));
    verdict(wrong)
}

/// Cell 7: A Thread begun from the Sessions card, to the screen, back to the Thread and to the screen again: each goes back to the session, and nothing is said of a
/// beginning that was none.
#[cfg(unix)]
fn c7_card_thread_there_and_back(cx: &mut TestAppContext, product: Product, base: PaneId) -> Verdict {
    let ground = Ground::new("c7", product, &[]);
    let spec = ground.spec();
    let pane = base;
    ground.wrote(&spec.session, 1);
    let s = spec.clone();
    let scene = open(cx, &spec, &[pane], move |ws, cx| {
        thread_up(ws, pane, &s, Some(&s.session), true, false, cx);
        ws.panes[&pane].terminal.update(cx, |terminal, _| terminal.resumes(s.session.clone()));
    });
    let mut wrong = Vec::new();
    // The Thread goes to the screen.
    let before = before_of(cx, &scene, pane);
    let Some((screen, _)) = press(cx, &scene, pane) else { return Verdict::Wrong("the first press did nothing".to_string()) };
    screen_comes_up(cx, &scene, &spec, screen);
    let seen = read(cx, &scene, &before, screen);
    screen_is(&mut wrong, "the Thread from the card, to the screen", &seen, product, &spec.session);
    // The screen goes back to the Thread.
    let before = before_of(cx, &scene, screen);
    let Some((thread, _)) = press(cx, &scene, screen) else {
        wrong.push("the second press did nothing".to_string());
        return verdict(wrong);
    };
    let typed = thread_comes_up(cx, &scene, &spec, thread);
    let seen = read(cx, &scene, &before, thread);
    thread_is(&mut wrong, "the screen, back to the Thread", &seen, &typed, Some(&spec.session));
    // And to the screen once more.
    let before = before_of(cx, &scene, thread);
    let Some((again, _)) = press(cx, &scene, thread) else {
        wrong.push("the third press did nothing".to_string());
        return verdict(wrong);
    };
    screen_comes_up(cx, &scene, &spec, again);
    let seen = read(cx, &scene, &before, again);
    screen_is(&mut wrong, "the Thread, to the screen again", &seen, product, &spec.session);
    verdict(wrong)
}

/// Cell 8: Two screens of one agent in one folder, each in a conversation of its own, the Thread icon pressed on each (his picture of three panes in one tab). Where hooks
/// named each id, each Thread goes back to its own. Where nothing named them, nothing in the files tells whose is whose, and a guess gives a screen the conversation of the
/// other: the screen that is pressed first is not guessed for and says that it begins anew, and the one pressed second never takes the conversation of the first (in
/// either order of the two presses). A fourth way for the agents whose box is read: words are typed in the first screen's box as well. They go with its Thread, and the
/// line stays, for the box says nothing of a conversation that the screen had and that cannot be told from the other's.
#[cfg(unix)]
fn c8_two_screens_one_folder(cx: &mut TestAppContext, product: Product, base: PaneId) -> Verdict {
    let mut wrong = Vec::new();
    let (a, b) = (format!("{}-pane-a", product.key()), format!("{}-pane-b", product.key()));
    // Whether the hooks named each id, whether the second screen is pressed first, and whether words stand in the box of the first.
    for (n, (hooks, reversed, words)) in [(true, false, false), (false, false, false), (false, true, false), (false, false, true)].into_iter().enumerate() {
        let real = real_typed_screen(product).filter(|screen| words && screen.words.is_some());
        if words && real.is_none() {
            continue;
        }
        let _drafts = real.map(|_| crate::testkit::scrollsave::use_test_draft_dir(&format!("states-c8-{}", product.key())));
        let both = [(a.as_str(), 0u64), (b.as_str(), 2u64)];
        let listed: &[(&str, u64)] = if asked(product) { &both } else { &[] };
        let ground = Ground::new(&format!("c8{n}"), product, listed);
        let spec = ground.spec();
        let (pa, pb) = (base + 2 * n as PaneId, base + 2 * n as PaneId + 1);
        let (s, named) = (spec.clone(), (a.clone(), b.clone()));
        let scene = open(cx, &spec, &[pa, pb], move |ws, cx| {
            for pane in [pa, pb] {
                screen_up(ws, pane, &s, cx);
            }
            if hooks {
                ws.panes[&pa].terminal.update(cx, |terminal, _| terminal.agent_says_session(&named.0));
                ws.panes[&pb].terminal.update(cx, |terminal, _| terminal.agent_says_session(&named.1));
            }
        });
        // Each wrote a conversation of its own, the second a little later.
        ground.wrote(&a, 1);
        if product.keeps_files() {
            std::thread::sleep(Duration::from_millis(1100));
        }
        ground.wrote(&b, 1);
        with(cx, scene.1, &scene.2, |ws, _, cx| {
            for pane in [pa, pb] {
                ws.panes[&pane].terminal.update(cx, |terminal, _| terminal.sent_for_test(Duration::ZERO));
            }
        });
        if let Some(screen) = real {
            // The recorded screen is 110 columns wide: each of the two panes is given more than that BEFORE it is drawn, or the grid is laid out at half a window and the
            // rules of the box wrap onto a second row, which no card reads as a box.
            cx.update_window(scene.1, |_, window, cx| {
                use gpui_kit::test::TestWindowExt as _;
                window.resize(gpui_kit::size(gpui_kit::px(2400.0), gpui_kit::px(900.0)));
                window.bounds_changed(cx);
                window.render_frame(cx);
                window.render_frame(cx);
            })
            .expect("the window is open");
            draw_real(cx, &scene, pa, screen);
        }
        let how = match (hooks, reversed, words) {
            (true, _, _) => "two screens, each named by its hooks",
            (false, false, false) => "two screens, no id named",
            (false, true, _) => "two screens, no id named, the second pressed first",
            (false, false, true) => "two screens, no id named, words typed in the box of the first",
        };
        // The panes in the order of the presses, each with the conversation that is its own.
        let order = if reversed { [(pb, b.as_str(), a.as_str()), (pa, a.as_str(), b.as_str())] } else { [(pa, a.as_str(), b.as_str()), (pb, b.as_str(), a.as_str())] };
        for (i, (pane, own, other)) in order.into_iter().enumerate() {
            let which = if i == 0 { "the first pressed" } else { "the second pressed" };
            let label = format!("{how}, {which}");
            let before = before_of(cx, &scene, pane);
            let Some((new, _)) = press(cx, &scene, pane) else {
                wrong.push(format!("{label}: the press did nothing"));
                continue;
            };
            let typed = thread_comes_up(cx, &scene, &spec, new);
            let seen = read(cx, &scene, &before, new);
            if hooks {
                thread_is(&mut wrong, &label, &seen, &typed, Some(own));
            } else if i == 0 {
                if typed.contains("--resume") {
                    wrong.push(format!("{label}: typed {typed:?}: one of two conversations was guessed"));
                } else if !seen.begins_anew() {
                    wrong.push(format!("{label}: the Thread begins anew and says nothing of it"));
                } else if seen.says_it_twice() {
                    wrong.push(format!("{label}: the Thread says the same loss twice: {:?}", seen.said));
                }
                wrong.extend(seen.wrong.iter().map(|fault| format!("{label}: {fault}")));
                if let Some(carried) = real.and_then(|screen| screen.words) {
                    let field = cx.update(|cx| scene.2.read(cx).panes[&new].chat.clone().map(|chat| chat.read(cx).draft(cx)));
                    if field.as_deref() != Some(carried) {
                        wrong.push(format!("{label}: the words of the box are not in the field: {field:?}, not {carried:?}"));
                    }
                }
            } else {
                if goes_back_to(&typed, other) {
                    wrong.push(format!("{label}: it took the conversation of the screen that was pressed first"));
                }
                wrong.extend(seen.wrong.iter().map(|fault| format!("{label}: {fault}")));
            }
        }
    }
    verdict(wrong)
}

/// What a pane is, to say whether a press left it as it was: the terminal that holds its program (the same entity is the same program, not started again), the
/// session, what it was started with, how many rows its Thread has, whether it shows the Thread, what its foot line says, and how far its screen is scrolled.
#[derive(Debug, PartialEq, Eq)]
struct Snapshot {
    terminal: gpui_kit::EntityId,
    session: Option<String>,
    started: String,
    rows: Option<usize>,
    shows_chat: bool,
    note: Option<String>,
    scrolled: usize,
}

fn snapshot(cx: &mut TestAppContext, scene: &Scene, pane: PaneId) -> Snapshot {
    cx.update(|cx| {
        let ws = scene.2.read(cx);
        let held = &ws.panes[&pane];
        let terminal = held.terminal.read(cx);
        Snapshot {
            terminal: held.terminal.entity_id(),
            session: terminal.session().map(str::to_string),
            started: command_of(ws, pane, cx),
            rows: terminal.chat().map(|log| log.items.len()),
            shows_chat: held.shows_chat(),
            note: note_of(ws, pane),
            scrolled: terminal.term.lock().grid().display_offset(),
        }
    })
}

/// Cell 9: One pane of a tab of three (his picture: a Thread of Claude Code, the screen of pi, a Thread of OpenCode), switched in each direction: the other two are exactly as
/// they were, the same program with the same session, nothing new in their rows, the same scroll and no line, and the tab still has three panes.
#[cfg(unix)]
fn c9_one_of_three(cx: &mut TestAppContext, product: Product, base: PaneId) -> Verdict {
    let mut wrong = Vec::new();
    let thread_of = if product == Product::Claude { Product::Codex } else { Product::Claude };
    let screen_of = if product == Product::Pi { Product::Omp } else { Product::Pi };
    for (n, from_thread) in [true, false].into_iter().enumerate() {
        let ground = Ground::new(&format!("c9{n}"), product, &[]);
        let spec = ground.spec();
        let (pane, beside_thread, beside_screen) = (base + 3 * n as PaneId, base + 3 * n as PaneId + 1, base + 3 * n as PaneId + 2);
        let neighbour = |product: Product| Spec { product, root: spec.root.clone(), session: session_of(product), line: stand_in(product) };
        let (s, one, two) = (spec.clone(), neighbour(thread_of), neighbour(screen_of));
        ground.wrote(&spec.session, 1);
        let scene = open(cx, &spec, &[pane, beside_thread, beside_screen], move |ws, cx| {
            if from_thread {
                thread_up(ws, pane, &s, Some(&s.session), true, false, cx);
            } else {
                screen_up(ws, pane, &s, cx);
                ws.panes[&pane].terminal.update(cx, |terminal, _| terminal.agent_says_session(&s.session));
            }
            thread_up(ws, beside_thread, &one, Some(&one.session), true, false, cx);
            screen_up(ws, beside_screen, &two, cx);
        });
        let how = if from_thread { "the Thread of a tab of three, to the screen" } else { "the screen of a tab of three, to the Thread" };
        let (thread_before, screen_before) = (snapshot(cx, &scene, beside_thread), snapshot(cx, &scene, beside_screen));
        let before = before_of(cx, &scene, pane);
        let Some((new, _)) = press(cx, &scene, pane) else {
            wrong.push(format!("{how}: the press did nothing"));
            continue;
        };
        if from_thread {
            screen_comes_up(cx, &scene, &spec, new);
            let seen = read(cx, &scene, &before, new);
            screen_is(&mut wrong, how, &seen, product, &spec.session);
        } else {
            let typed = thread_comes_up(cx, &scene, &spec, new);
            let seen = read(cx, &scene, &before, new);
            thread_is(&mut wrong, how, &seen, &typed, Some(&spec.session));
        }
        let (thread_after, screen_after) = (snapshot(cx, &scene, beside_thread), snapshot(cx, &scene, beside_screen));
        if thread_after != thread_before {
            wrong.push(format!("{how}: the Thread beside it changed: {thread_before:?} became {thread_after:?}"));
        }
        if screen_after != screen_before {
            wrong.push(format!("{how}: the screen beside it changed: {screen_before:?} became {screen_after:?}"));
        }
        let panes = cx.update(|cx| scene.2.read(cx).panes.len());
        if panes != 3 {
            wrong.push(format!("{how}: the tab has {panes} panes, not three"));
        }
    }
    verdict(wrong)
}

/// Cell 10: The icon pressed twice at once, in each direction. The second press of a double click, and a press inside the time the card takes to come in, do nothing: one pane, one card.
/// A press after the card is in is the answer to it and goes back to the form the pane came from, at its session, with no card left over, no note and no loading state.
#[cfg(unix)]
fn c10_pressed_twice(cx: &mut TestAppContext, product: Product, base: PaneId) -> Verdict {
    let mut wrong = Vec::new();
    for (n, from_thread) in [true, false].into_iter().enumerate() {
        let ground = Ground::new(&format!("c10{n}"), product, &[]);
        let spec = ground.spec();
        let pane = base + 4 * n as PaneId;
        ground.wrote(&spec.session, 1);
        let s = spec.clone();
        let scene = open(cx, &spec, &[pane], move |ws, cx| {
            if from_thread {
                thread_up(ws, pane, &s, Some(&s.session), true, false, cx);
            } else {
                screen_up(ws, pane, &s, cx);
                ws.panes[&pane].terminal.update(cx, |terminal, _| terminal.agent_says_session(&s.session));
            }
        });
        let how = if from_thread { "the Thread's icon pressed twice" } else { "the screen's icon pressed twice" };
        let (from, to) = if from_thread { (crate::agents::Form::Chat, crate::agents::Form::Terminal) } else { (crate::agents::Form::Terminal, crate::agents::Form::Chat) };
        let before = before_of(cx, &scene, pane);
        // The press, the second click of the double click (on the icon that was there: its pane is gone), and a press of the pane that stands there now at once.
        let opened = with(cx, scene.1, &scene.2, |ws, window, cx| {
            ws.tabs[0].focused = pane;
            ws.switch_form_with(pane, None, false, window, cx);
            let new = ws.tabs[0].focused;
            ws.switch_form_with(pane, None, true, window, cx);
            ws.switch_form_with(new, None, false, window, cx);
            (new, ws.panes.len(), ws.tabs[0].focused, ws.panes.get(&new).and_then(|held| held.switching.as_ref().map(|card| card.to)))
        });
        let (new, panes, focused, card) = opened;
        if new == pane || panes != 1 || focused != new || card != Some(to) {
            wrong.push(format!("{how}: after the second press there are {panes} panes, the one in front is {focused} (was {pane}), and its card opens {card:?} (not {to:?})"));
            continue;
        }
        // The card is in; a press asks for the form the pane came from.
        let back = with(cx, scene.1, &scene.2, |ws, window, cx| {
            let known: Vec<PaneId> = ws.panes.keys().copied().collect();
            let_card_in(ws, new, Duration::from_millis(150));
            ws.switch_form_with(new, Some(from), false, window, cx);
            ws.panes.keys().copied().find(|id| !known.contains(id))
        });
        let Some(back) = back else {
            wrong.push(format!("{how}: the press after the card came in did not go back"));
            continue;
        };
        if from_thread {
            let typed = thread_comes_up(cx, &scene, &spec, back);
            let seen = read(cx, &scene, &before, back);
            thread_is(&mut wrong, how, &seen, &typed, Some(&spec.session));
        } else {
            screen_comes_up(cx, &scene, &spec, back);
            let seen = read(cx, &scene, &before, back);
            screen_is(&mut wrong, how, &seen, product, &spec.session);
        }
        let left = with(cx, scene.1, &scene.2, |ws, _, cx| (ws.panes.len(), ws.flight_of(back, cx).is_some(), ws.panes[&back].switching.is_some()));
        if left != (1, false, false) {
            wrong.push(format!("{how}: afterwards {} panes, a switch on its way {}, a card {}", left.0, left.1, left.2));
        }
    }
    verdict(wrong)
}

/// Cell 11: The agent keeps its conversation in another folder than the pane's own (omp and pi go from `~` to `/tmp`), in each direction. The screen that has been told its id by its
/// hooks goes to a Thread that goes back to that session; the Thread that says it works in the other folder goes to a screen that goes back to it, found by its id wherever the agent
/// filed it (`Filed::Another` of the matrix). Neither says anything of a beginning, and the pane keeps its own folder and the project its head reads.
#[cfg(unix)]
fn c11_the_folder_moved(cx: &mut TestAppContext, product: Product, base: PaneId) -> Verdict {
    let mut wrong = Vec::new();
    // The screen, to the Thread.
    {
        let ground = Ground::new("c11a", product, &[]);
        let spec = ground.spec();
        let pane = base;
        let moved = ground.dir.join("elsewhere");
        std::fs::create_dir_all(&moved).expect("the folder it moved to");
        let s = spec.clone();
        let scene = open(cx, &spec, &[pane], move |ws, cx| {
            screen_up(ws, pane, &s, cx);
            ws.panes[&pane].terminal.update(cx, |terminal, _| terminal.agent_says_session(&s.session));
        });
        if product.keeps_files() {
            stand_in_wrote(&homes_in(&ground.dir), &moved, product, &spec.session, 1);
        }
        with(cx, scene.1, &scene.2, |ws, _, cx| ws.panes[&pane].terminal.update(cx, |terminal, _| terminal.sent_for_test(Duration::ZERO)));
        let before = before_of(cx, &scene, pane);
        match press(cx, &scene, pane) {
            Some((new, _)) => {
                let typed = thread_comes_up(cx, &scene, &spec, new);
                let seen = read(cx, &scene, &before, new);
                thread_is(&mut wrong, "the agent filed its session in another folder (screen to Thread)", &seen, &typed, Some(&spec.session));
            }
            None => wrong.push("the agent filed its session in another folder (screen to Thread): the press did nothing".to_string()),
        }
    }
    // The Thread, to the screen.
    {
        let ground = Ground::new("c11b", product, &[]);
        let spec = ground.spec();
        let pane = base + 1;
        let moved = ground.dir.join("elsewhere");
        std::fs::create_dir_all(&moved).expect("the folder it moved to");
        if product.keeps_files() {
            stand_in_wrote(&homes_in(&ground.dir), &moved, product, &spec.session, 1);
        }
        let (s, to) = (spec.clone(), moved.clone());
        let scene = open(cx, &spec, &[pane], move |ws, cx| thread_up_in(ws, pane, &s, &to, Some(&s.session), true, false, cx));
        let before = before_of(cx, &scene, pane);
        match press(cx, &scene, pane) {
            Some((new, _)) => {
                screen_comes_up(cx, &scene, &spec, new);
                let seen = read(cx, &scene, &before, new);
                screen_is(&mut wrong, "the Thread works in another folder (Thread to screen)", &seen, product, &spec.session);
            }
            None => wrong.push("the Thread works in another folder (Thread to screen): the press did nothing".to_string()),
        }
    }
    verdict(wrong)
}

/// Cell 12: A pane of a Computer over ssh. What it does is pinned with its words: the Thread of an agent on another Computer goes to the agent's own screen there, at the session its Thread
/// is in, without looking at files that are on this Mac (the files are over there), and says nothing of a beginning; dsh has no screen there and no icon. The screen of an agent on
/// another Computer goes to a Thread with no lookup of this Mac's files, a plain new Thread where nothing was typed.
#[cfg(unix)]
fn c12_a_computer(cx: &mut TestAppContext, product: Product, base: PaneId) -> Verdict {
    let mut wrong = Vec::new();
    // The Thread, to the screen.
    {
        let ground = Ground::new("c12a", product, &[]);
        let spec = ground.spec();
        let pane = base;
        let s = spec.clone();
        let scene = open(cx, &spec, &[pane], move |ws, cx| thread_up(ws, pane, &s, Some(&s.session), true, false, cx));
        cx.update(|cx| scene.2.update(cx, |ws, cx| {
            ws.machine = Some("devbox".to_string());
            cx.notify();
        }));
        let before = before_of(cx, &scene, pane);
        match press(cx, &scene, pane) {
            Some((new, typed)) => {
                if product == Product::Dsh {
                    wrong.push(format!("the Thread on a Computer, to the screen: dsh has no screen there, and {typed:?} was typed"));
                } else {
                    screen_comes_up(cx, &scene, &spec, new);
                    let seen = read(cx, &scene, &before, new);
                    screen_is(&mut wrong, "the Thread on a Computer, to the screen", &seen, product, &spec.session);
                }
            }
            None if product != Product::Dsh => wrong.push("the Thread on a Computer, to the screen: the press did nothing".to_string()),
            None => {}
        }
    }
    // The screen, to the Thread.
    {
        let ground = Ground::new("c12b", product, &[]);
        let spec = ground.spec();
        let pane = base + 1;
        let s = spec.clone();
        let scene = open(cx, &spec, &[pane], move |ws, cx| screen_up(ws, pane, &s, cx));
        cx.update(|cx| scene.2.update(cx, |ws, cx| {
            ws.machine = Some("devbox".to_string());
            cx.notify();
        }));
        let before = before_of(cx, &scene, pane);
        match press(cx, &scene, pane) {
            Some((new, _)) => {
                let typed = thread_comes_up(cx, &scene, &spec, new);
                let seen = read(cx, &scene, &before, new);
                thread_is(&mut wrong, "the screen on a Computer, to the Thread", &seen, &typed, None);
            }
            None => wrong.push("the screen on a Computer, to the Thread: the press did nothing".to_string()),
        }
    }
    if wrong.is_empty() && product == Product::Dsh {
        return Verdict::NoDoor("the Thread of dsh has no screen on another Computer, so there is no icon to press there (the road is pinned by forms_dsh_tests)");
    }
    verdict(wrong)
}

/// Cell 13, the mirror of cell 1: a Thread that nothing was said in, the screen's icon pressed, and the screen's icon pressed to go back. For an agent that keeps files the screen is
/// started with no session to go back to (nothing was written, and a session that was never written is not asked for) and the Thread that comes back is a plain new one; an agent that is
/// only asked what it has is typed the Thread's own session, as its pins say (`an_agent_that_is_asked_what_it_has_goes_back_to_its_session_as_it_did`), and whether it keeps a session
/// that nothing was said in is the agent's own: CANNOT TELL WITH A STAND-IN (`real_owed.md`, O8). For all seven the screen says no loss, the Thread has no line, and the words that stood
/// in the field of the Thread before the trip stand in the field of the Thread after it (`fix36_draft_unspoken_switch`, which walks four agents, here for the seven).
#[cfg(unix)]
fn c13_a_new_thread_to_the_screen_and_back(cx: &mut TestAppContext, product: Product, base: PaneId) -> Verdict {
    const WORDS: &str = "look at this before you begin";
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir(&format!("states-c13-{}", product.key()));
    let ground = Ground::new("c13", product, &[]);
    let spec = ground.spec();
    let pane = base;
    let s = spec.clone();
    let minted = format!("{}-minted-{pane}", product.key());
    let m = minted.clone();
    let scene = open(cx, &spec, &[pane], move |ws, cx| thread_up(ws, pane, &s, Some(&m), false, false, cx));
    with(cx, scene.1, &scene.2, |ws, window, cx| {
        let chat = ws.panes[&pane].chat.clone().expect("the pane shows a Thread");
        chat.update(cx, |chat, cx| chat.type_text(WORDS, window, cx));
    });
    let mut wrong = Vec::new();
    // The agents that are asked what they have are typed the Thread's own session; the others have written none and begin anew.
    let by_ask = asked(product);
    // To the screen.
    let before = before_of(cx, &scene, pane);
    let Some((screen, _)) = press(cx, &scene, pane) else {
        return verdict(vec!["a new Thread's icon pressed: the press did nothing".to_string()]);
    };
    screen_comes_up(cx, &scene, &spec, screen);
    let seen = read(cx, &scene, &before, screen);
    let expect = if by_ask { terminal_command(product, Some(&minted)) } else { terminal_command(product, None) };
    if seen.typed != expect {
        wrong.push(format!("to the screen: typed {:?}, not {expect:?}", seen.typed));
    }
    if seen.said.iter().any(|line| line.contains("could not find")) || seen.says_it_twice() {
        wrong.push(format!("to the screen: it says a loss, or a thing twice, where nothing was written: {:?}", seen.said));
    }
    wrong.extend(seen.wrong.iter().map(|fault| format!("to the screen: {fault}")));
    // And back.
    let before = before_of(cx, &scene, screen);
    let Some((thread, _)) = press(cx, &scene, screen) else {
        wrong.push("the screen's icon pressed: the press did nothing".to_string());
        return verdict(wrong);
    };
    let typed = thread_comes_up(cx, &scene, &spec, thread);
    let seen = read(cx, &scene, &before, thread);
    thread_is(&mut wrong, "and back to the Thread", &seen, &typed, by_ask.then_some(minted.as_str()));
    let field = cx.update(|cx| scene.2.read(cx).panes[&thread].chat.clone().map(|chat| chat.read(cx).draft(cx)));
    if field.as_deref() != Some(WORDS) {
        wrong.push(format!("and back to the Thread: the words of its field are {field:?}, not {WORDS:?}"));
    }
    if wrong.is_empty() && by_ask {
        return Verdict::Cannot("the window types the Thread's own new session to this agent and the words of the field are kept; whether the agent keeps a session that nothing was said in is its own (real_owed.md, O8)");
    }
    verdict(wrong)
}

/// What a cell is for and how it is run: the table.
type Cell = fn(&mut TestAppContext, Product, PaneId) -> Verdict;

const CELLS: [(&str, Cell); 13] = [
    ("1_fresh_screen", c1_fresh_screen),
    ("2_typed_not_sent", c2_typed_not_sent),
    ("3_one_turn_done", c3_one_turn_done),
    ("4_turn_at_work", c4_turn_at_work),
    ("5_program_exited", c5_program_exited),
    ("6_screen_from_card", c6_screen_from_the_card),
    ("7_card_thread_round_trip", c7_card_thread_there_and_back),
    ("8_two_screens_one_folder", c8_two_screens_one_folder),
    ("9_one_of_three", c9_one_of_three),
    ("10_icon_pressed_twice", c10_pressed_twice),
    ("11_folder_moved", c11_the_folder_moved),
    ("12_a_computer", c12_a_computer),
    ("13_new_thread_to_screen_and_back", c13_a_new_thread_to_the_screen_and_back),
];

/// The first pane number of the cells of an agent: each cell has eight of its own, each agent a hundred and twenty.
const FIRST: PaneId = 6200;

/// The whole row of an agent: the verdict of each cell, printed as the line of the table.
fn walk(cx: &mut TestAppContext, product: Product, agent: PaneId) -> Vec<(&'static str, Verdict)> {
    let mut rows = Vec::new();
    for (n, (name, cell)) in CELLS.iter().enumerate() {
        let verdict = cell(cx, product, FIRST + 120 * agent + 8 * n as PaneId);
        eprintln!("| {:<8} | {:<28} | {} |", product.key(), name, verdict.show());
        rows.push((*name, verdict));
    }
    rows
}

fn the_row_of(cx: &mut TestAppContext, product: Product, agent: PaneId) {
    let rows = walk(cx, product, agent);
    let wrong: Vec<String> = rows
        .iter()
        .filter(|(_, verdict)| matches!(verdict, Verdict::Wrong(_)))
        .map(|(name, verdict)| format!("{} {name}: {}", product.key(), verdict.show()))
        .collect();
    assert!(wrong.is_empty(), "{} cells are wrong:\n{}", wrong.len(), wrong.join("\n"));
}

#[gpui_kit::test]
fn the_states_of_claude_code(cx: &mut TestAppContext) {
    the_row_of(cx, AGENTS[0], 0);
}

#[gpui_kit::test]
fn the_states_of_codex(cx: &mut TestAppContext) {
    the_row_of(cx, AGENTS[1], 1);
}

#[gpui_kit::test]
fn the_states_of_omp(cx: &mut TestAppContext) {
    the_row_of(cx, AGENTS[2], 2);
}

#[gpui_kit::test]
fn the_states_of_pi(cx: &mut TestAppContext) {
    the_row_of(cx, AGENTS[3], 3);
}

#[gpui_kit::test]
fn the_states_of_cursor_agent(cx: &mut TestAppContext) {
    the_row_of(cx, AGENTS[4], 4);
}

#[gpui_kit::test]
fn the_states_of_opencode(cx: &mut TestAppContext) {
    the_row_of(cx, AGENTS[5], 5);
}

#[gpui_kit::test]
fn the_states_of_dsh_with_its_screen(cx: &mut TestAppContext) {
    the_row_of(cx, AGENTS[6], 6);
}

/// The agents that tell `Event::Forkable { can: true }` as their own start says it (row 6 of the matrix of real checks: omp, Claude Code, Codex and OpenCode fork a session,
/// Cursor Agent and dsh cannot; pi has no mode in which it only reads, so it has no side whatever it says).
fn forks(product: Product) -> bool {
    matches!(product, Product::Claude | Product::Codex | Product::Omp | Product::OpenCode)
}

/// A Thread of `product` that has said one turn, goes to the agent's own screen and comes back, and what it may be asked on the side before and after: the same offer, for the same session,
/// in the same folder, with the line that the card of the agent makes (A549: `Ask on the side` was found broken on omp by a person, after the Thread had been to the screen). The agents that
/// cannot be asked are told so after the trip in the words they were told in before it, with the agent's name.
#[cfg(unix)]
fn the_side_after_the_trip(cx: &mut TestAppContext, product: Product, base: PaneId) -> Vec<String> {
    let mut wrong = Vec::new();
    let ground = Ground::new("side", product, &[]);
    let mut spec = ground.spec();
    let card = product.spec();
    // The line that the Thread of the card is started with, so that the line of a side can be made of it (`side::line::start_line`).
    spec.line = format!("\"$CURSIO_BIN\" acp --name \"{}\" -- {}", card.display_name, card.default_acp_command.unwrap_or(card.tui_binary));
    let pane = base;
    ground.wrote(&spec.session, 1);
    let (s, forkable) = (spec.clone(), forks(product));
    let scene = open(cx, &spec, &[pane], move |ws, cx| {
        thread_up(ws, pane, &s, Some(&s.session), true, false, cx);
        ws.panes[&pane].terminal.update(cx, |terminal, cx| terminal.hears(&[chat::Event::Forkable { can: forkable }], cx));
    });
    let offer = |cx: &mut TestAppContext, pane: PaneId| {
        cx.update(|cx| {
            let view = scene.2.read(cx).panes[&pane].chat.clone().expect("the Thread's view");
            let view = view.read(cx);
            (view.side_offer(cx), view.side_refusal(cx))
        })
    };
    let before_trip = offer(cx, pane);
    let before = before_of(cx, &scene, pane);
    let Some((screen, _)) = press(cx, &scene, pane) else { return vec![format!("{}: the press to the screen did nothing", product.key())] };
    screen_comes_up(cx, &scene, &spec, screen);
    let seen = read(cx, &scene, &before, screen);
    screen_is(&mut wrong, "the trip to the screen", &seen, product, &spec.session);
    let before = before_of(cx, &scene, screen);
    let Some((thread, _)) = press(cx, &scene, screen) else {
        wrong.push("the press back to the Thread did nothing".to_string());
        return wrong;
    };
    let typed = thread_comes_up(cx, &scene, &spec, thread);
    // What the agent tells when it goes back to a session: it can fork, and the session's rows come again.
    with(cx, scene.1, &scene.2, |ws, _, cx| {
        ws.panes[&thread].terminal.update(cx, |terminal, cx| {
            let told = [
                chat::Event::Forkable { can: forkable },
                chat::Event::User { text: "what is in this folder".into(), queued: false, files: Vec::new() },
                chat::Event::Said { text: "a few files".into(), fresh: true },
            ];
            terminal.hears(&told, cx);
        });
    });
    let seen = read(cx, &scene, &before, thread);
    thread_is(&mut wrong, "the trip back to the Thread", &seen, &typed, Some(&spec.session));
    let after_trip = offer(cx, thread);
    if before_trip != after_trip {
        wrong.push(format!("the side is offered {:?} before the trip and {:?} after it", before_trip.0, after_trip.0));
    }
    match (&after_trip.0, &after_trip.1) {
        // MENDED to the new fact (b2428): an agent whose card says that it answers a side question itself (omp's `btw`) is asked of the agent: no plan of a fork, no line, and no
        // need to fork or to have a session or a folder.
        (Ok(crate::chat_ui::side::Way::Own), None) if card.side.is_some_and(|way| way.answers_itself) => {}
        // MENDED to the new fact: an agent that cannot fork its session but whose card says that a side may be asked in a session of its own (Cursor Agent) is offered the side seeded, with no session of the
        // Thread's: the trip to the agent's screen changes nothing of it.
        (Ok(crate::chat_ui::side::Way::Fork(plan)), None) if !forkable && plan.seeded && card.side.is_some_and(|way| way.seeded) => {
            if !crate::projects::same_folder(&plan.folder, &spec.root) {
                wrong.push(format!("the seeded side after the trip is for {:?}", plan.folder));
            }
        }
        (Ok(crate::chat_ui::side::Way::Fork(plan)), None) if forkable => {
            if plan.session != spec.session || !crate::projects::same_folder(&plan.folder, &spec.root) || !plan.line.contains(&format!(" --fork {} --side ", spec.session)) {
                wrong.push(format!("the side's plan after the trip is for {} in {:?} by {:?}", plan.session, plan.folder, plan.line));
            }
            if let Some(way) = card.side {
                for flag in way.flags {
                    if !plan.line.contains(flag) {
                        wrong.push(format!("the line of the side lacks {flag}: {:?}", plan.line));
                    }
                }
            }
        }
        // Mended to the new fact: an agent that cannot fork its session and whose card says that its side may begin in a session of its own with a brief of the Thread
        // (`SideWay::seeded`, Cursor Agent) is offered a seeded plan: no session of the Thread's to fork and no `--fork` in its line, in the Thread's own folder, and no refusal.
        (Ok(crate::chat_ui::side::Way::Fork(plan)), None) if !forkable && card.side.is_some_and(|way| way.seeded) => {
            if !plan.seeded || !plan.session.is_empty() || plan.line.contains("--fork") || !crate::projects::same_folder(&plan.folder, &spec.root) {
                wrong.push(format!("the seeded side after the trip is for {:?} in {:?} by {:?}", plan.session, plan.folder, plan.line));
            }
        }
        (Err(why), Some(said)) if !forkable => {
            let who = product.name();
            if !said.contains(who) {
                wrong.push(format!("the refusal after the trip does not name the agent: {said:?} ({})", why.words(who)));
            }
        }
        (offered, refusal) => wrong.push(format!("the side after the trip is {offered:?} with the refusal {refusal:?}, and the agent {} fork", if forkable { "can" } else { "cannot" })),
    }
    wrong
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_thread_that_came_back_from_the_agents_screen_is_asked_on_the_side_as_before_for_every_agent(cx: &mut TestAppContext) {
    let mut wrong = Vec::new();
    for (n, product) in AGENTS.into_iter().enumerate() {
        let found = the_side_after_the_trip(cx, product, FIRST + 800 + 4 * n as PaneId);
        eprintln!("| {:<8} | {:<28} | {} |", product.key(), "6_side_after_the_trip", if found.is_empty() { "OK".to_string() } else { format!("WRONG: {}", found.join("; ")) });
        wrong.extend(found.into_iter().map(|fault| format!("{}: {fault}", product.key())));
    }
    assert!(wrong.is_empty(), "{} faults of the side after a trip:\n{}", wrong.len(), wrong.join("\n"));
}
