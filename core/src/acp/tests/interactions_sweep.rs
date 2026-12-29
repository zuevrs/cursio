//! Every state of the engine against every event that can reach it, once (`night_thread_interactions`). A cell is built as a person meets it:
//! the Thread is brought to the state, the event happens, and what the engine said and did is written down (`--nocapture` prints one line a
//! cell, which is the matrix of the audit). What the window was told is put in a `ChatLog` as the window puts it, so that what the window
//! would DRAW can be read too. Then the Thread is asked to go on the way a person goes on from anywhere: Stop (unless one is on its way:
//! a second one ends the program), whatever the agent still owes is answered, time passes, and a message is sent. Asserted for every cell:
//! - the Thread is never stuck: the message goes to the agent (or the program has ended, which the window answers with its own band);
//! - nothing is said twice: no message goes to the agent more than once;
//! - nothing stale is drawn: no question that nothing holds, no countdown that nothing counts, no work or question in a Thread whose program
//!   is gone, and once the Thread has gone on, nothing waits, works or queues.
//!
//! No agent runs; `Talk` speaks for it, and the stand-in answers each request by its method.

use super::*;
use crate::accounts;
use crate::acp::engine::gate;
use crate::chat::{ChatLog, Item};
use crate::checkpoint::{self, Late, Limits};
use crate::sessions::Product;
use crate::testkit::scratch::Scratch;
use std::collections::HashSet;
use std::sync::atomic::{AtomicUsize, Ordering};

/// The states and the events that the commits since 2026-11-19 added (the third pass of the audit), against the whole matrix.
mod more;

const NOW: i64 = 1_760_000_000;
/// A program that `accounts::product_for_command` takes for Claude and that no vendor card knows (as `account_restart.rs` has it).
const PROGRAM: &str = "/opt/fake/fake_claude_acp";
const OVERLOADED: &str = "529 overloaded_error: Overloaded";

fn on() -> bool {
    true
}

/// Two accounts of Claude in a folder of this test's own, `alpha` in use.
struct Profiles {
    _scratch: Scratch,
    base: PathBuf,
}

impl Profiles {
    fn new() -> Profiles {
        static MADE: AtomicUsize = AtomicUsize::new(0);
        let scratch = Scratch::new(&format!("interactions-sweep-{}", MADE.fetch_add(1, Ordering::Relaxed)));
        let base = scratch.create().join("accounts");
        accounts::add_in(&base, Product::Claude, "alpha", NOW).unwrap();
        accounts::add_in(&base, Product::Claude, "work", NOW).unwrap();
        Profiles { _scratch: scratch, base }
    }

    fn dir(&self, name: &str) -> PathBuf {
        accounts::profile_dir_in(&self.base, Product::Claude, name)
    }
}

/// A Thread in a state, what the window has made of what it was told, and what must stay alive (the folder of the accounts).
struct Rig {
    talk: Talk,
    log: ChatLog,
    profiles: Option<Profiles>,
    /// The requests that the builder answered by hand: the stand-in does not answer them again when the Thread goes on.
    answered: HashSet<u64>,
    /// The request of the agent that its bridge takes back when the turn ends (`$/cancel_request`), as a question that it does not wait for is.
    withdraws: Option<u64>,
    /// The folder of a Thread whose snapshots wait at the gate (`engine::gate`) until a cell is done, and the gate; they must stay as long as the Thread.
    gate: Option<(gate::Hold, Project)>,
    /// The folder of the places that the Threads of a computer take (`acp/places.rs`) and the places that the OTHER Threads hold in it: a turn that waits for room waits for these, and
    /// they are let go of when the person goes on (`goes_on`), as the Threads that hold them finish what they were at.
    room: Option<(Scratch, Vec<crate::acp::places::Place>)>,
    /// How many of the sign-ins that the engine asked to have run at the terminal the person has gone through to the end (`serve`).
    signed: usize,
}

impl Rig {
    fn new(talk: Talk) -> Rig {
        Rig::with(talk, None)
    }

    fn with(talk: Talk, profiles: Option<Profiles>) -> Rig {
        let mut rig = Rig { talk, log: ChatLog::default(), profiles, answered: HashSet::new(), withdraws: None, gate: None, room: None, signed: 0 };
        rig.listen();
        rig
    }

    /// The other Threads of the computer finish what they were at: the places that they held are free.
    fn others_finish(&mut self) {
        if let Some((_, others)) = self.room.as_mut() {
            others.clear();
        }
    }

    /// What the window was told since it last looked, put in its log in the order it came: the names of the events.
    fn listen(&mut self) -> Vec<String> {
        let mut told = Vec::new();
        for event in self.talk.heard() {
            told.push(variant(&event));
            self.log.apply(event);
        }
        told
    }
}

fn claude() -> Options {
    Options { command: vec!["/opt/fake/claude".into(), "--acp".into()], ..chatty() }
}

fn say(talk: &mut Talk, text: &str) {
    talk.says(chat::Input::Say { text: text.into(), files: Vec::new() });
}

fn last_prompt(talk: &Talk) -> Option<u64> {
    talk.sent.iter().rev().find(|value| value["method"] == "session/prompt").and_then(|value| value["id"].as_u64())
}

fn session_result() -> Value {
    let mut session = json!({"sessionId": "s1"});
    for (key, value) in omps_options().as_object().expect("an object") {
        session[key] = value.clone();
    }
    session
}

fn begun(options: Options) -> Talk {
    let mut talk = Talk::new(options);
    talk.engine.tries_again_by(on, None);
    talk
}

/// A Thread that can be let go of, up, with the settings of a session, and no turn yet.
fn up(options: Options) -> Talk {
    let mut talk = begun(options);
    up_with(&mut talk, json!({"loadSession": true}));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": session_result()}));
    talk
}

fn at_work() -> Talk {
    let mut talk = up(claude());
    say(&mut talk, "work");
    talk
}

// ---- the states

fn starting() -> Rig {
    let mut talk = begun(claude());
    talk.ev(Ev::Start);
    Rig::new(talk)
}

fn opening() -> Rig {
    let mut talk = begun(claude());
    up_with(&mut talk, json!({"loadSession": true}));
    Rig::new(talk)
}

fn waiting() -> Rig {
    Rig::new(up(claude()))
}

fn working() -> Rig {
    Rig::new(at_work())
}

fn with_a_message_waiting() -> Rig {
    let mut talk = at_work();
    say(&mut talk, "second");
    Rig::new(talk)
}

fn stopping() -> Rig {
    let mut talk = at_work();
    talk.says(chat::Input::Cancel);
    Rig::new(talk)
}

fn asked_leave() -> Rig {
    let mut talk = at_work();
    talk.update(call("t1", "Run the tests", "execute", "in_progress"));
    talk.hears(permission_request(70, "t1", &ALLOW_OR_NOT));
    Rig::new(talk)
}

fn asked_questions() -> Rig {
    let mut talk = at_work();
    talk.hears(cursor_asks(71, two_questions()));
    Rig::new(talk)
}

fn waiting_to_send_again() -> Rig {
    let mut talk = at_work();
    let id = last_prompt(&talk).expect("a prompt");
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32603, "message": OVERLOADED}}));
    assert!(talk.engine.waits_to_retry(), "the turn waits to be sent again");
    Rig::new(talk)
}

fn asleep() -> Rig {
    let mut talk = up(claude());
    say(&mut talk, "hi");
    let id = last_prompt(&talk).expect("a prompt");
    talk.update(said("hello"));
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {"stopReason": "end_turn"}}));
    talk.says(chat::Input::Sleep);
    assert_eq!(talk.sleeps, 1, "it sleeps");
    Rig::new(talk)
}

fn waking() -> Rig {
    let mut it = asleep();
    it.talk.says(chat::Input::Wake);
    assert_eq!(it.talk.wakes.len(), 1, "it wakes");
    it.listen();
    it
}

fn restarting_for_an_account() -> Rig {
    let profiles = Profiles::new();
    let mut talk = Talk::new(Options { command: vec![PROGRAM.into()], ..chatty() });
    talk.engine.tries_again_by(on, None);
    talk.engine.watch_account(profiles.base.clone(), Product::Claude, Some(profiles.dir("alpha")));
    talk.up();
    accounts::use_profile_in(&profiles.base, Product::Claude, "work", NOW).unwrap();
    say(&mut talk, "go");
    assert_eq!(talk.restarts, 1, "the agent is asked to begin again");
    Rig::with(talk, Some(profiles))
}

/// How a state is brought about, and what happens to the Thread in a cell.
type Built = fn() -> Rig;
type Happens = fn(&mut Talk);

/// The session was refused for want of a sign-in and the ways to sign in are asked of the person (`What::SignIn`, in the engine's `asks`).
fn asked_how_to_sign_in() -> Rig {
    let mut talk = Talk::new(chatty());
    talk.engine.tries_again_by(on, None);
    talk.ev(Ev::Start);
    talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": {
        "protocolVersion": 1,
        "agentInfo": {"name": "gemini", "title": "Gemini CLI"},
        "authMethods": [{"id": "oauth", "name": "Log in with Google"}, {"id": "key", "name": "API key"}],
    }}));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "error": {"code": -32000, "message": "API key is missing"}}));
    assert!(!talk.asks_is_empty(), "the ways to sign in are asked");
    let mut rig = Rig::new(talk);
    rig.answered.extend([1, 2]);
    rig
}

// ---- more states: what came into the Thread later

/// What Codex's bridge sends for a question that it does not wait for (`acp/engine/air_later.rs`): a form with a field for each question, which is held as a capsule.
fn async_form(id: u64) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": "elicitation/create", "params": {
        "mode": "form", "sessionId": "s1", "message": "A couple of details would help.",
        "requestedSchema": {"type": "object", "properties": {
            "q0": {"type": "string", "title": "Which environment?", "oneOf": [{"const": "Staging", "title": "Staging"}, {"const": "Production", "title": "Production"}]},
            "q1": {"type": "string", "title": "Keep it reversible?", "oneOf": [{"const": "yes", "title": "Yes"}, {"const": "no", "title": "No"}]},
        }},
        "_meta": {"codex": {"delivery": "async"}},
    }})
}

/// A form of two fields that the agent waits for, which the window pages through (`form_pages.rs`).
fn paged_form(id: u64) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": "elicitation/create", "params": {
        "mode": "form", "sessionId": "s1", "message": "A few questions",
        "requestedSchema": {"type": "object", "properties": {
            "q0": {"type": "string", "title": "What to work on?", "oneOf": [{"const": "clean", "title": "Clean"}, {"const": "review", "title": "Review"}]},
            "q1": {"type": "array", "title": "Which parts?", "items": {"anyOf": [{"const": "docs", "title": "Docs"}, {"const": "tests", "title": "Tests"}]}},
        }},
    }})
}

/// A question that the agent asks and does not wait for, while its turn goes on (Codex's bridge). The bridge takes it back when the turn ends, as its note says (`withdrawn.rs`):
/// `Rig::withdraws` is that request, which the stand-in takes back with the turn.
fn a_question_that_is_not_waited_for() -> Rig {
    let mut talk = Talk::new(Options { command: vec!["codex-acp".into()], ..chatty() });
    talk.engine.tries_again_by(on, None);
    talk.ev(Ev::Start);
    talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": {"protocolVersion": 1, "agentInfo": {"name": "codex-acp", "version": "1"}, "agentCapabilities": {}, "authMethods": []}}));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    say(&mut talk, "go");
    talk.hears(async_form(70));
    assert_eq!(talk.engine.later.len(), 1, "the question is held as a capsule");
    let mut rig = Rig::new(talk);
    rig.answered.extend([1, 2]);
    rig.withdraws = Some(70);
    rig
}

/// A form of two fields that the person is paging through, with the first field drawn.
fn a_form_is_paged() -> Rig {
    let mut talk = at_work();
    talk.hears(paged_form(72));
    assert!(!talk.asks_is_empty(), "the form is asked");
    Rig::new(talk)
}

/// A change of the model that the agent has not answered: the window shows the model that was chosen, and the agent is held to it until it says so itself.
fn a_change_of_model_is_on_its_way() -> Rig {
    let mut talk = Talk::new(Options { command: vec!["omp".into(), "acp".into()], ..chatty() });
    talk.engine.tries_again_by(on, None);
    talk.up_saying(omps_options());
    talk.says(chat::Input::Set { id: "model".into(), value: "m2".into() });
    assert_eq!(talk.sent.last().expect("a request")["method"], "session/set_config_option", "the change is asked of the agent");
    let mut rig = Rig::new(talk);
    rig.answered.extend([1, 2]);
    rig
}

// ---- more states: what the snapshot of the folder makes of a turn (`acp/engine/keep.rs`)

/// The folder of a Thread whose snapshots are held at the gate: a real git project, or the stand-in for one (b2745). A snapshot is about ten starts of git, and a cell of these states
/// has three or four of them when it is done (the start and the end of the turn it was in and of the one that goes on after a Stop), besides the three starts that make the project:
/// a start of git is a quarter of a second at the best on a Windows PC and seconds under a scanner, so a real project in each of the sixty cells of a matrix was twenty-five minutes.
enum Project {
    Real(Repo),
    /// A folder that is not there. Everything up to the moment the snapshots come is as it is in a project: the Thread is in a folder, its snapshots are asked and wait at the gate,
    /// which is kept by the folder's name. When they come each ends at once, for `checkpoint` says before it starts git that it is not a folder, and the engine hears a snapshot that
    /// failed late as it hears one that came late (`lets_the_snapshots_come`). A folder that is not there is no store to warm either (`checkpoint::warm`).
    Stand(PathBuf),
}

impl Project {
    fn dir(&self) -> &Path {
        match self {
            Project::Real(repo) => &repo.dir,
            Project::Stand(dir) => dir,
        }
    }

    /// A folder of this test's own that is not there, and that no other Thread of the run holds the gate of.
    fn stand_in(name: &str) -> Project {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        Project::Stand(std::env::temp_dir().join(format!("cursio-acp-keep-{name}-{}-{n}-nothing", std::process::id())))
    }
}

thread_local! {
    /// Whether the cell that is being built keeps a real git project in the states that have one (`sweep` says it for each cell: see `about_other_things`). A Thread that is built
    /// anywhere else, `reports_lost` for one, has the real one.
    static REAL_PROJECT: std::cell::Cell<bool> = const { std::cell::Cell::new(true) };
}

/// What happens in a cell that cannot reach the snapshot that is held (b2745): what a person does with what waits in the queue, with a setting or a model, a note, the goal, what the
/// agent left running or what was attached, and what is said to a question that nobody asked (the states with a snapshot have none), or by the agent in words. The cell of such an event
/// is the same with a project that is a stand-in (`Project::Stand`), and costs no start of git. An event that is not named here begins, ends, cuts or gives up a turn, puts the agent to
/// sleep or begins it again, lets time pass, or is a question that the agent asks, which is held for the snapshot, and it is as slow as it was, with the project that git makes; so is
/// an event that is new, until it is said here that it is none of those.
const ABOUT_OTHER_THINGS: &[&str] = &[
    "Take back",
    "Choose a setting",
    "Answer",
    "The agent says something",
    "Pick",
    "Reply",
    "Step to the next field",
    "Open the capsule",
    "Keep a note",
    "Move in the queue",
    "End a program the agent left",
    "Read the models again",
    "Drop the goal",
    "Attach files",
    "Choose a model",
];

fn about_other_things(event: &str) -> bool {
    ABOUT_OTHER_THINGS.contains(&event)
}

#[test]
fn the_events_that_are_said_to_be_about_other_things_are_events_of_the_sweep() {
    let unknown: Vec<&str> = ABOUT_OTHER_THINGS.iter().copied().filter(|said| !EVENTS.iter().any(|(event, _)| event == said)).collect();
    assert!(unknown.is_empty(), "named for the stand-in, and no event of the sweep has the name (it was changed, or never was): {unknown:?}");
}

/// A Thread, in a folder that is a real git project (or the stand-in for one, `Project`) whose snapshots wait at the gate (`engine::gate`) until the cell is done, which keeps a snapshot
/// that is not made in the time the agent is held for it (`Late::Kept`, which a Windows PC asks of itself), up and ready. None where git is not here.
fn in_a_folder_held_at_the_gate(name: &str) -> Option<(Project, gate::Hold, Talk)> {
    let project = if REAL_PROJECT.get() {
        Project::Real(Repo::new(name)?)
    } else {
        // Where git is not here every cell of these states is the one that says so, as it was.
        crate::disk::git()?;
        Project::stand_in(name)
    };
    let held = gate::hold(project.dir());
    let mut talk = begun(Options { cwd: project.dir().to_path_buf(), checkpoints: keeps_late(), ..claude() });
    talk.settles = false;
    up_with(&mut talk, json!({"loadSession": true}));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": session_result()}));
    Some((project, held, talk))
}

/// Limits that keep a snapshot that comes late (what a Windows PC asks of itself).
fn keeps_late() -> Option<fn(&Path) -> Option<Limits>> {
    Some(|_| Some(Limits { late: Late::Kept, ..Limits::default() }))
}

/// A turn whose words are told and whose Stop is there, and whose first message the agent has at once while the snapshot of the folder is still being made
/// (`keeping.starting`): since b2160 the prompt is not held for the snapshot, only the first thing that the agent asks of the window is. Where git is not here the Thread is at work.
fn a_snapshot_is_being_made_at_the_start_of_a_turn() -> Rig {
    let Some((project, held, mut talk)) = in_a_folder_held_at_the_gate("sweep-held") else {
        println!("SKIPPED: git is not here");
        return working();
    };
    say(&mut talk, "work");
    held.reached(1);
    // MENDED to the new fact (b2160, 124d218b1): this state was written when the prompt waited for the snapshot and said that the agent had heard nothing; the agent has the first message at once now.
    assert_eq!(prompts_sent(&talk), ["work"], "the agent has the first message at once, and only what it asks of the window waits for the snapshot");
    let mut rig = Rig::new(talk);
    rig.answered.extend([1, 2]);
    rig.gate = Some((held, project));
    rig
}

/// A turn that goes on while the snapshot of its start, which the agent was held for as long as the first of a folder is (`FIRST_WAIT`), is still being made:
/// the engine keeps it as it comes (`keeping.overdue`) until the turn after this one lets go of it.
fn a_snapshot_goes_on_after_the_agent_did() -> Rig {
    let Some((project, held, mut talk)) = in_a_folder_held_at_the_gate("sweep-overdue") else {
        println!("SKIPPED: git is not here");
        return working();
    };
    say(&mut talk, "work");
    held.reached(1);
    talk.later(checkpoint::FIRST_WAIT);
    talk.ev(Ev::Tick);
    assert_eq!(prompts_sent(&talk), ["work"], "the agent was let go on without the snapshot");
    assert!(talk.engine.keep_probe().is_some(), "and the snapshot goes on");
    let mut rig = Rig::new(talk);
    rig.answered.extend([1, 2]);
    rig.gate = Some((held, project));
    rig
}

const STATES: &[(&str, Built)] = &[
    ("starting", starting),
    ("opening the session", opening),
    ("waiting for a message", waiting),
    ("a turn at work", working),
    ("a turn at work, a message waits", with_a_message_waiting),
    ("a turn being stopped", stopping),
    ("a command asks leave", asked_leave),
    ("questions ask the person", asked_questions),
    ("a failed turn waits to be sent again", waiting_to_send_again),
    ("asleep", asleep),
    ("waking", waking),
    ("the agent is begun again for another account", restarting_for_an_account),
    ("asked how to sign in", asked_how_to_sign_in),
    ("a question that is not waited for", a_question_that_is_not_waited_for),
    ("a form is paged", a_form_is_paged),
    ("a change of model is on its way", a_change_of_model_is_on_its_way),
    ("a snapshot is being made at the start of a turn", a_snapshot_is_being_made_at_the_start_of_a_turn),
    ("a snapshot goes on after the agent did", a_snapshot_goes_on_after_the_agent_did),
];

// ---- the events

fn stop(talk: &mut Talk) {
    talk.says(chat::Input::Cancel);
}

fn send(talk: &mut Talk) {
    say(talk, "new words");
}

fn send_now(talk: &mut Talk) {
    talk.says(chat::Input::SendNow { at: 0, text: "second".into() });
}

fn take_back(talk: &mut Talk) {
    talk.says(chat::Input::Unqueue { at: 0, text: "second".into() });
}

fn answer(talk: &mut Talk) {
    talk.says(chat::Input::Answer { ask: 1, choice: Some(0) });
}

fn choose_a_setting(talk: &mut Talk) {
    talk.says(chat::Input::Set { id: "mode".into(), value: "plan".into() });
}

fn sleep(talk: &mut Talk) {
    talk.says(chat::Input::Sleep);
}

fn wake(talk: &mut Talk) {
    talk.says(chat::Input::Wake);
}

fn rewind(talk: &mut Talk) {
    talk.says(chat::Input::Truncate { keep: 0 });
}

fn tell_again(talk: &mut Talk) {
    talk.says(chat::Input::Resend);
}

fn a_helper_reports(talk: &mut Talk) {
    talk.says(chat::Input::SubagentWake(crate::wire::SubagentWake {
        background: 0,
        parent_pane: 1,
        child_pane: 5,
        child_name: Some("helper-5".into()),
        state: AgentState::Done,
        message: Some("answer 5".into()),
        ask: None,
        report: Some("[cursio] pane 5 (helper-5) finished in 3s. Its last answer: \"answer 5\"".into()),
        waited: false,
    }));
}

fn the_agent_asks(talk: &mut Talk) {
    talk.update(call("t9", "Run the build", "execute", "in_progress"));
    talk.hears(permission_request(90, "t9", &ALLOW_OR_NOT));
}

fn the_agent_says(talk: &mut Talk) {
    talk.update(said("more words"));
}

fn the_turn_ends(talk: &mut Talk) {
    if let Some(id) = last_prompt(talk) {
        talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {"stopReason": "end_turn"}}));
    }
}

fn the_turn_fails(talk: &mut Talk) {
    if let Some(id) = last_prompt(talk) {
        talk.hears(json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32603, "message": OVERLOADED}}));
    }
}

fn the_agent_exits(talk: &mut Talk) {
    talk.ev(Ev::Gone(Some(1)));
}

fn the_keys_end(talk: &mut Talk) {
    talk.ev(Ev::InputEnd);
}

fn time_passes(talk: &mut Talk) {
    talk.later(Duration::from_secs(61));
    talk.ev(Ev::Tick);
}

/// The message that a person sends to go on from wherever the Thread is.
fn probe(talk: &mut Talk) {
    say(talk, "probe");
}

// ---- more events: what a window can ask of the program that the events above do not

fn pick(talk: &mut Talk) {
    talk.says(chat::Input::Pick { ask: 1, chosen: vec![0], text: None });
}

fn reply(talk: &mut Talk) {
    talk.says(chat::Input::Reply { ask: 1, text: "my own words".into() });
}

fn step_to_the_next_field(talk: &mut Talk) {
    talk.says(chat::Input::Step { ask: 1, to: 1, chosen: vec![0], text: None });
}

fn open_the_capsule(talk: &mut Talk) {
    talk.says(chat::Input::OpenLater { ask: 1 });
}

fn keep_a_note(talk: &mut Talk) {
    talk.says(chat::Input::Note { text: "Handed off to Codex".into() });
}

fn move_in_the_queue(talk: &mut Talk) {
    talk.says(chat::Input::QueueMove { from: 0, to: 1, text: None });
}

fn end_a_program_the_agent_left(talk: &mut Talk) {
    talk.says(chat::Input::StopRun { pid: 4242 });
}

fn read_the_models_again(talk: &mut Talk) {
    talk.says(chat::Input::ReadModels);
}

fn drop_the_goal(talk: &mut Talk) {
    talk.says(chat::Input::Goal { op: "drop".into(), objective: None });
}

fn open_another_session(talk: &mut Talk) {
    talk.says(chat::Input::OpenSession { session: "/nowhere/session.jsonl".into() });
}

fn attach_files(talk: &mut Talk) {
    talk.says(chat::Input::Attach { ask: 1, files: vec!["/nowhere/a.txt".into()] });
}

fn a_model_is_chosen(talk: &mut Talk) {
    talk.says(chat::Input::Set { id: "model".into(), value: "m2".into() });
}

const EVENTS: &[(&str, Happens)] = &[
    ("Stop", stop),
    ("Send", send),
    ("Send now", send_now),
    ("Take back", take_back),
    ("Answer", answer),
    ("Choose a setting", choose_a_setting),
    ("Sleep", sleep),
    ("Wake", wake),
    ("Go back to a message", rewind),
    ("Tell it all again", tell_again),
    ("A helper reports", a_helper_reports),
    ("The agent asks", the_agent_asks),
    ("The agent says something", the_agent_says),
    ("The turn ends", the_turn_ends),
    ("The turn fails", the_turn_fails),
    ("The agent exits", the_agent_exits),
    ("The keys end", the_keys_end),
    ("Time passes", time_passes),
    ("Pick", pick),
    ("Reply", reply),
    ("Step to the next field", step_to_the_next_field),
    ("Open the capsule", open_the_capsule),
    ("Keep a note", keep_a_note),
    ("Move in the queue", move_in_the_queue),
    ("End a program the agent left", end_a_program_the_agent_left),
    ("Read the models again", read_the_models_again),
    ("Drop the goal", drop_the_goal),
    ("Open another session", open_another_session),
    ("Attach files", attach_files),
    ("Choose a model", a_model_is_chosen),
];

// ---- what a cell says

/// The name of what an event of the window is: the word of its variant.
fn variant(event: &chat::Event) -> String {
    let text = format!("{event:?}");
    text.split(|ch: char| !ch.is_alphanumeric()).next().unwrap_or_default().to_string()
}

fn methods_since(talk: &Talk, from: usize) -> Vec<String> {
    let mut methods: Vec<String> = talk.sent[from..].iter().map(|value| value["method"].as_str().unwrap_or("(answer)").to_string()).collect();
    methods.dedup();
    methods
}

fn queued_rows(log: &ChatLog) -> usize {
    log.items.iter().filter(|item| matches!(item, Item::User { queued: true, .. })).count()
}

/// What the engine said and did because of the event, in a line.
fn outcome(rig: &mut Rig, sent: usize, (sleeps, wakes, restarts, logins): (usize, usize, usize, usize)) -> String {
    let mut told = rig.listen();
    told.retain(|word| word != "Beat");
    told.dedup();
    let talk = &rig.talk;
    let mut parts = Vec::new();
    let methods = methods_since(talk, sent);
    if !methods.is_empty() {
        parts.push(format!("agent<-[{}]", methods.join(",")));
    }
    if !told.is_empty() {
        parts.push(format!("window<-[{}]", told.join(",")));
    }
    for (what, now, before) in [("sleeps", talk.sleeps, sleeps), ("wakes", talk.wakes.len(), wakes), ("restarts", talk.restarts, restarts), ("signs in at the terminal", talk.logins.len(), logins)] {
        if now > before {
            parts.push(what.to_string());
        }
    }
    if let Some(code) = talk.exit {
        parts.push(format!("exit {code}"));
    }
    if rig.log.over && queued_rows(&rig.log) > 0 {
        parts.push("[a message stays drawn as waiting]".to_string());
    }
    if parts.is_empty() { "inert".to_string() } else { parts.join(" ") }
}

/// What is drawn that nothing stands behind, in words; nothing when the window would draw what is so.
fn stale(rig: &Rig) -> Vec<String> {
    let (log, talk) = (&rig.log, &rig.talk);
    let mut found = Vec::new();
    if log.over && log.asked().is_some() {
        found.push("a question waits in a Thread whose program is gone");
    }
    if log.over && log.working.is_some() {
        found.push("work is shown in a Thread whose program is gone");
    }
    if log.over && log.retrying.is_some() {
        found.push("a countdown to send again is shown in a Thread whose program is gone");
    }
    if !log.over && log.asked().is_some() && talk.asks_is_empty() {
        found.push("a question is drawn that the engine does not hold");
    }
    // `left: None` is the line of a try that has gone and is waited for, which is no countdown.
    if log.retrying.is_some_and(|retrying| retrying.left.is_some()) && !talk.engine.waits_to_retry() {
        found.push("a countdown to send again is drawn that nothing counts");
    }
    // The capsule of a question that the agent does not wait for is drawn in the working line only.
    if log.working.is_some() && !log.later.is_empty() && talk.engine.later.is_empty() {
        found.push("a capsule is drawn that the engine does not hold");
    }
    if !log.over && talk.exit.is_none() && log.later.is_empty() && !talk.engine.later.is_empty() && log.working.is_some() {
        found.push("a question is held that the window was not told of");
    }
    // The note over the Queue that says what a message waits for room for is drawn while the engine holds one back, and in no Thread whose program is gone.
    if log.work_wait.is_some() && log.over {
        found.push("a wait for room is drawn in a Thread whose program is gone");
    }
    if log.work_wait.is_some() && !log.over && !talk.engine.waits_for_room() {
        found.push("a wait for room is drawn that the engine does not hold");
    }
    // The sign-in by the agent is told while the engine is starting, and no longer when it is up or the program is gone.
    if log.agent_signing.is_some() && (log.over || !talk.engine.before_session()) {
        found.push("a sign-in by the agent is shown in a Thread that is not signing in");
    }
    found.into_iter().map(String::from).collect()
}

/// The Thread has ended for the window: the program has left, or `Over` was told. The band and the ways out of an ended Thread are the
/// window's (`chat_states`: Resume, or the card of a session that did not open, for which the program stays), a message is none of them,
/// and a program that has left hears nothing more.
fn ended(rig: &mut Rig) -> bool {
    rig.listen();
    rig.talk.exit.is_some() || rig.log.over
}

// ---- going on from anywhere

fn answer_to(method: &str) -> Value {
    match method {
        "initialize" => json!({"protocolVersion": 1, "agentInfo": {"name": "fake"}, "agentCapabilities": {"loadSession": true}, "authMethods": []}),
        "session/new" => json!({"sessionId": "s2"}),
        // A session that is gone back to says its options again, as the agent keeps them: the stand-in made its sessions with them (`session_result`), and the agent that wakes loads the session
        // it made and says what it holds (`asleep.rs` has it so). An answer with none is a session that holds no options: the Thread that was woken has no chips and no access to put against the
        // one it had, and what waits waits for the person to say so (`scope.rs`), which no person does in the cells that go on from a Stop.
        "session/load" | "session/resume" => omps_options(),
        "session/prompt" => json!({"stopReason": "end_turn"}),
        _ => json!({}),
    }
}

/// The stand-in answers every request that it has not answered, and the program is begun again where it was asked to be.
fn serve(rig: &mut Rig, answered: &mut HashSet<u64>, restarted: &mut usize) {
    for _ in 0..40 {
        if ended(rig) {
            return;
        }
        if rig.talk.restarts > *restarted {
            *restarted += 1;
            let dir = rig.profiles.as_ref().map(|profiles| profiles.dir("work"));
            rig.talk.ev(Ev::Restarted(Ok(dir)));
            continue;
        }
        // The sign-in that the engine asked to have run at the terminal is gone through by the person to its end, and the program ends well.
        if rig.talk.logins.len() > rig.signed {
            rig.signed += 1;
            rig.talk.ev(Ev::LoginDone(Ok(())));
            continue;
        }
        let pending: Vec<(u64, String)> = rig
            .talk
            .sent
            .iter()
            .filter_map(|value| Some((value["id"].as_u64()?, value["method"].as_str()?.to_string())))
            .filter(|(id, _)| !answered.contains(id))
            .collect();
        if pending.is_empty() {
            return;
        }
        for (id, method) in pending {
            answered.insert(id);
            // The bridge takes back what it asked and does not wait for when its turn ends.
            let withdrawn = if method == "session/prompt" { rig.withdraws.take() } else { None };
            if let Some(request) = withdrawn {
                rig.talk.hears(json!({"jsonrpc": "2.0", "method": "$/cancel_request", "params": {"requestId": request}}));
            }
            rig.talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": answer_to(&method)}));
        }
    }
}

/// A Stop is on its way to the agent: of its last two kinds of message, the cancel is the later (a second one ends the program, which the
/// window's button never allows).
fn stop_is_on_its_way(talk: &Talk) -> bool {
    let last = talk.sent.iter().rev().find(|value| matches!(value["method"].as_str(), Some("session/cancel" | "session/prompt")));
    last.is_some_and(|value| value["method"] == "session/cancel")
}

/// What a person does to go on from where the Thread is: Stop, the agent finishes what it owes, a while goes by, and a message is sent.
/// What went wrong with that, if anything.
fn goes_on(rig: &mut Rig, said: &str) -> Vec<String> {
    let mut answered = std::mem::take(&mut rig.answered);
    let mut restarted = 0;
    if ended(rig) {
        return stale(rig);
    }
    if !stop_is_on_its_way(&rig.talk) {
        stop(&mut rig.talk);
    }
    rig.others_finish();
    for step in [time_passes, probe, time_passes] {
        serve(rig, &mut answered, &mut restarted);
        if ended(rig) {
            return stale(rig);
        }
        step(&mut rig.talk);
    }
    serve(rig, &mut answered, &mut restarted);
    if ended(rig) {
        return stale(rig);
    }
    let mut found = stale(rig);
    let sent = prompts_sent(&rig.talk);
    let times = |words: &str| sent.iter().filter(|prompt| prompt.as_str() == words).count();
    if times("probe") == 0 {
        found.push(format!("STUCK: the message that was sent after Stop never reached the agent: {sent:?}"));
    }
    for words in ["probe", said] {
        if !words.is_empty() && times(words) > 1 {
            found.push(format!("TWICE: {words:?} went to the agent {} times: {sent:?}", times(words)));
        }
    }
    let log = &rig.log;
    if log.asked().is_some() {
        found.push("a question waits after the Thread has gone on".into());
    }
    if log.working.is_some() {
        found.push("work is shown after the Thread has gone on and its turn ended".into());
    }
    if log.retrying.is_some() {
        found.push("a countdown is shown after the Thread has gone on".into());
    }
    if !log.later.is_empty() || !rig.talk.engine.later.is_empty() {
        found.push(format!("a question that the agent does not wait for stays after the Thread has gone on: {} drawn, {} held", log.later.len(), rig.talk.engine.later.len()));
    }
    if queued_rows(log) > 0 {
        found.push(format!("{} message(s) are drawn as waiting after the Thread has gone on", queued_rows(log)));
    }
    found
}

/// The snapshots that were held at the gate come, and are heard as the loop of the program hears them: what the engine does with one that nobody waits for any
/// more, or that is the start of a turn that is over, leaves nothing stale either. What went wrong with that, if anything.
fn lets_the_snapshots_come(rig: &mut Rig) -> Vec<String> {
    let Some((held, _)) = rig.gate.as_ref() else { return Vec::new() };
    held.release();
    rig.talk.settle();
    rig.listen();
    stale(rig).into_iter().map(|what| format!("after the snapshots came: {what}")).collect()
}

/// Every one of `states` against every one of `events`: what went wrong in a cell, if anything, and a `CELL` line for each (the matrix of the audit).
fn sweep(states: &[(&str, Built)], events: &[(&str, Happens)]) -> Vec<String> {
    let mut problems = Vec::new();
    for (state, build) in states {
        for (event, happen) in events {
            // The states that have a snapshot at the gate have a git project for the events that can reach it, and the stand-in for one for the others (`about_other_things`).
            REAL_PROJECT.set(!about_other_things(event));
            let cell = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let mut rig = build();
                let (sent, counts) = (rig.talk.sent.len(), (rig.talk.sleeps, rig.talk.wakes.len(), rig.talk.restarts, rig.talk.logins.len()));
                happen(&mut rig.talk);
                let line = outcome(&mut rig, sent, counts);
                let mut found = stale(&rig).into_iter().map(|what| format!("right after: {what}")).collect::<Vec<_>>();
                let said = if *event == "Send" { "new words" } else { "" };
                found.extend(goes_on(&mut rig, said));
                found.extend(lets_the_snapshots_come(&mut rig));
                (line, found)
            }));
            REAL_PROJECT.set(true);
            match cell {
                Ok((line, found)) => {
                    println!("CELL | {state} | {event} | {line}");
                    problems.extend(found.into_iter().map(|why| format!("{state} / {event}: {why}")));
                }
                Err(_) => problems.push(format!("{state} / {event}: the engine panicked")),
            }
        }
    }
    problems
}

#[test]
fn every_state_against_every_event_leaves_a_thread_that_can_go_on_and_says_nothing_twice() {
    let problems = sweep(STATES, EVENTS);
    assert!(problems.is_empty(), "{} findings:\n{}", problems.len(), problems.join("\n"));
}

/// Whether the agent has been told of the report that `a_helper_reports` makes.
fn report_told(talk: &Talk) -> bool {
    talk.sent.iter().any(|value| value["method"] == "session/prompt" && value.to_string().contains("pane 5"))
}

/// What the report of a helper does in each state, once with the person going on as they would (answering what waits for them, a while
/// passing) and once with a Stop: whether the agent is told of it, by itself (`told`), when the first turn ends (`told after a message`: a
/// report that was held for a question that is gone waits for the end of a turn) or never (`NOT TOLD`). `REPORT` lines are the audit's list;
/// only the first way is asserted, for what a Stop gives up is the person's word (`Stop`: what waited for its turn is not wanted after it).
#[test]
fn the_report_of_a_helper_reaches_the_agent_from_every_state_when_the_thread_goes_on() {
    let lost = reports_lost(STATES);
    assert!(lost.is_empty(), "a report of a helper that nothing delivers, from: {lost:?}");
}

/// The states of `states` from which the report of a helper never reaches the agent when the person goes on (`REPORT` lines are printed for each).
fn reports_lost<'a>(states: &[(&'a str, Built)]) -> Vec<&'a str> {
    let mut lost = Vec::new();
    for (state, build) in states {
        let mut results = Vec::new();
        for stops in [false, true] {
            let mut rig = build();
            a_helper_reports(&mut rig.talk);
            let (mut answered, mut restarted) = (std::mem::take(&mut rig.answered), 0);
            if stops && !ended(&mut rig) && !stop_is_on_its_way(&rig.talk) {
                stop(&mut rig.talk);
            }
            if !stops {
                rig.others_finish();
            }
            let goes: &[fn(&mut Talk)] = if stops { &[time_passes, time_passes] } else { &[answer, answer, time_passes, time_passes] };
            for step in goes {
                serve(&mut rig, &mut answered, &mut restarted);
                if ended(&mut rig) {
                    break;
                }
                step(&mut rig.talk);
            }
            serve(&mut rig, &mut answered, &mut restarted);
            let mut how = if report_told(&rig.talk) { "told" } else if ended(&mut rig) { "ended" } else { "" };
            if how.is_empty() {
                // A message and the end of its turn: where a report is held, that is when it is let go.
                for step in [probe, time_passes, time_passes] {
                    step(&mut rig.talk);
                    serve(&mut rig, &mut answered, &mut restarted);
                }
                how = if report_told(&rig.talk) { "told after a message" } else if ended(&mut rig) { "ended" } else { "NOT TOLD" };
            }
            results.push(how);
        }
        println!("REPORT | {state} | goes on: {} | after Stop: {}", results[0], results[1]);
        if results[0] == "NOT TOLD" {
            lost.push(*state);
        }
    }
    lost
}
