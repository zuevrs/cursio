//! The door between a Thread and the agent's own screen, for the agents that keep their sessions where only they can read them and say what they have when they are asked: Droid, and the other
//! agents that are rows of `DOORS` as each one's door was built. The Thread draws the switch to its Terminal, a press types the line that goes back to the session by its id (`droid --resume <id>`),
//! the record that is kept for the pane names the agent, a press while the screen is on its way goes back to the Thread, and the screen of the agent goes to its Thread. The Sessions panel lists what the
//! agent said it had, from the file that the test writes of that answer (`asked/<agent>-<hash>.json` in the folder that the tests keep for what Cursio keeps), with sessions that are made up here.
//!
//! One window of GPUI's test platform at a time, with stand-in panes (a closed session: nothing is spawned, no agent is started, and no folder of a person who runs the test is read): the Thread's line
//! is a stand-in program of the test's own, never the agent's.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{click, drawn, spots, window};
use super::*;
use crate::chat;
use crate::config::{AgentConfig, SavedAgent, TabsLayout};
use crate::sessions::Product;
use gpui_kit::{AnyWindowHandle, TestAppContext};

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// What the program in a pane is: the Thread of the agent (what its program told when it began), or the agent's own screen.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Is {
    Thread,
    Screen,
}

/// One agent whose Thread and own screen are gone between by the id of a session.
struct Door {
    /// The agent.
    product: Product,
    /// What its screen is run as, which is what the card calls its program (`tui_binary`).
    program: &'static str,
    /// What is typed before the id of a session to go back to it in its screen (the card's `session.resume_words`).
    resume: &'static str,
    /// What the record of a pane that is kept for a restart calls it (the card's `session.wire`).
    wire: &'static str,
    /// The session that its Thread is in: made up, in the shape that the agent writes.
    session: &'static str,
    /// Two sessions that it said it had when it was asked (id and title): made up.
    said: [(&'static str, &'static str); 2],
}

impl Door {
    /// What its Thread says it is called, which is what its chat line names it by.
    fn who(&self) -> &'static str {
        self.product.name()
    }

    /// What the Thread is configured to be in these tests: a stand-in, never the agent's own adapter.
    fn stand_in(&self) -> String {
        format!("\"$CURSIO_BIN\" acp --name \"{}\" -- /tmp/standin-{}-acp", self.who(), self.program)
    }

    /// What the agent's screen is typed into a shell as, at the session of its Thread.
    fn screen_line(&self) -> String {
        format!("{} {}\r", self.resume, self.session)
    }
}

/// The agents of the table. A row is a card whose own screen goes back to a session by its id and whose sessions are asked for.
const DOORS: &[Door] = &[
    Door {
        product: Product::Droid,
        program: "droid",
        resume: "droid --resume",
        wire: "droid",
        session: "f2a81c34-5d6e-4f70-9a8b-1c2d3e4f5a6b",
        said: [("a91b7c2d-3e4f-4506-8a7b-9c0d1e2f3a4b", "Fix the build"), ("b02c8d3e-4f50-4617-9b8c-0d1e2f3a4b5c", "Add a retry to the upload")],
    },
    Door {
        product: Product::Devin,
        program: "devin",
        resume: "devin --resume",
        wire: "devin",
        session: "c4b1e7a2-8d39-4f56-a0c8-6e1d2f3b4a59",
        said: [("d5c2f8b3-9e4a-4067-b1d9-7f2e3a4c5b6a", "Fix the build"), ("e6d3a9c4-af5b-4178-82ea-803f4b5d6c7b", "Add a retry to the upload")],
    },
    Door {
        product: Product::Grok,
        program: "grok",
        resume: "grok --resume",
        wire: "grok",
        session: "f7e4bad5-b06c-4289-93fb-914a5c6e7d8c",
        said: [("08f5cbe6-c17d-439a-a40c-a25b6d7f8e9d", "Fix the build"), ("19a6dcf7-d28e-44ab-b51d-b36c7e809fae", "Add a retry to the upload")],
    },
    // Its program is `agy`, its card's key (and so the word of its record) is `antigravity`, and its screen goes back to a conversation by `--conversation`.
    Door {
        product: Product::Antigravity,
        program: "agy",
        resume: "agy --conversation",
        wire: "antigravity",
        session: "2ab7ed08-e39f-45bc-c62e-c47d8f90a1bf",
        said: [("3bc8fe19-f4a0-46cd-d73f-d58e9fa1b2c0", "Fix the build"), ("4cd90f2a-05b1-47de-e84a-e69fa0b2c3d1", "Add a retry to the upload")],
    },
    // Its card is `Hermes Agent` (two words, so its file of answers is `hermes-agent-<hash>.json`), its program is `hermes`, and the id of a session that its Thread began is `local-` and 64 hex
    // characters (SEEN in `session/new`, where `acpSessionId` and `currentHermesSessionId` are the same word); these three are made up in that shape.
    Door {
        product: Product::Hermes,
        program: "hermes",
        resume: "hermes --resume",
        wire: "hermes",
        session: "local-59f99d3b01076989fe29f3ee2d72067a9d34df742cbc5bf33dbaacf3810a4107",
        said: [("local-8ed932341a6264580e8cc1c854f01be69eaae3c7f7d912f420cf739bb6c1e70e", "Fix the build"), ("local-52c798f6cd4a21c69df09e9497d7c07f8aa556251c3f6bf0852c4be918c96781", "Add a retry to the upload")],
    },
];

/// A window with one tab and one pane in it, `pane`, that is `is`, at the session of the door. Nothing of it is started.
fn scene(cx: &mut TestAppContext, pane: PaneId, door: &'static Door, is: Is) -> Scene {
    window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.agents.push(AgentConfig { name: door.who().to_string(), command: door.stand_in() });
        tab_of(&mut ws, &[pane], "doors", window, cx);
        ws.active = 0;
        ws.panes[&pane].terminal.update(cx, |terminal, cx| match is {
            Is::Thread => {
                let told = [
                    chat::Event::Reset,
                    chat::Event::Hello { who: door.who().into(), cwd: "/tmp/project".into(), ready: true, session: Some(door.session.to_string()) },
                ];
                terminal.hears(&told, cx);
            }
            Is::Screen => {
                terminal.process = Some(door.program.to_string());
                terminal.resumes(door.session.to_string());
            }
        });
        ws
    })
}

/// Runs `run` on the workspace of the scene, in its window.
fn with<R>(
    cx: &mut TestAppContext,
    handle: AnyWindowHandle,
    workspace: &Entity<Workspace>,
    run: impl FnOnce(&mut Workspace, &mut Window, &mut Context<Workspace>) -> R,
) -> R {
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| run(ws, window, cx))).expect("the window is open")
}

/// The form that the switch of the pane goes to, as the head, the pane's menu and the palette are told.
fn door_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> Option<Form> {
    cx.update(|cx| workspace.read(cx).form_to_switch_to(pane, cx))
}

/// What was typed into the shell of the pane when it began.
fn command_of(ws: &Workspace, pane: PaneId, cx: &gpui_kit::App) -> String {
    ws.panes[&pane].terminal.read(cx).initial_command().unwrap_or_default().to_string()
}

/// The card of the pane has been up for `by`: the press that began its switch moves into the past (the clock of the window is the wall's, and a test does not wait for it).
fn let_card_in(ws: &mut Workspace, pane: PaneId, by: Duration) {
    let held = ws.panes.get_mut(&pane).and_then(|pane| pane.switching.as_mut()).expect("the pane is switched");
    held.since = Instant::now().checked_sub(by).expect("the clock is older than that");
}

/// How many panes of the window are in `session`: it is never in two agents at once.
fn panes_in(ws: &Workspace, session: &str, cx: &gpui_kit::App) -> usize {
    ws.panes.values().filter(|pane| pane.terminal.read(cx).session() == Some(session)).count()
}

/// What is kept of the pane for a restart, and the word of it as the file says it.
fn kept_of(ws: &Workspace, pane: PaneId, cx: &gpui_kit::App) -> (SavedAgent, serde_json::Value) {
    let saved = ws.saved_agent_for(pane, cx).expect("a pane that is up is kept");
    let json = serde_json::to_value(&saved).expect("a record is written");
    (saved, json)
}

/// The Thread of the agent goes to its screen at its session, and back: the head draws the switch, the press types the line, the record names the agent.
fn the_thread_goes_to_its_screen_and_back(cx: &mut TestAppContext, door: &'static Door, pane: PaneId) {
    let who = door.who();
    let (guard, handle, workspace) = scene(cx, pane, door, Is::Thread);
    // The Thread draws the switch to the Terminal: the one button that the head draws goes there, and says `Show Terminal`.
    assert_eq!(door_of(cx, &workspace, pane), Some(Form::Terminal), "{who}: its Thread has a door to its screen");
    let names = drawn(cx, handle, "pane-");
    assert!(names.contains(&format!("pane-term-{pane}")) && !names.contains(&format!("pane-chat-{pane}")), "{who}: the head draws the switch to the Terminal: {names:?}");
    assert_eq!(super::forms::switch_button(true).tip, "Show Terminal", "{who}");
    cx.update(|cx| {
        let ws = workspace.read(cx);
        // What is kept of the Thread names the agent, and the word of it is the one the card says.
        let (saved, json) = kept_of(ws, pane, cx);
        assert_eq!((saved.product, saved.agent.as_str(), saved.chat, saved.session.as_deref()), (Some(door.product), who, true, Some(door.session)), "{who}");
        assert_eq!(json["product"], door.wire, "{who}: the record says {json}");
    });
    with(cx, handle, &workspace, |ws, window, cx| {
        // A press: the screen takes the place of the Thread and is typed to go back to the session by its id.
        ws.switch_form_with(pane, None, false, window, cx);
        let opening = ws.tabs[0].focused;
        assert_ne!(opening, pane, "{who}: the screen took the place of the Thread");
        assert_eq!(command_of(ws, opening, cx), door.screen_line(), "{who}: the line that goes back to the session");
        assert_eq!(ws.panes[&opening].terminal.read(cx).session(), Some(door.session), "{who}");
        let flight = ws.flight_of(opening, cx).expect("the screen is on its way");
        assert!(flight.way_back && !flight.ended && flight.opening == Form::Terminal, "{who}: {flight:?}");
        // What is kept of the pane while its screen opens is the screen, of the same agent, at the same session.
        let (saved, json) = kept_of(ws, opening, cx);
        assert_eq!((saved.product, saved.chat, saved.session.as_deref()), (Some(door.product), false, Some(door.session)), "{who}");
        assert_eq!(saved.command.as_deref(), Some(door.screen_line().trim_end()), "{who}");
        assert_eq!(json["product"], door.wire, "{who}: the record says {json}");

        // The card is in and a press goes back: the Thread, at its session, in the place of the pane that was opening.
        let_card_in(ws, opening, Duration::from_millis(400));
        ws.switch_form_with(opening, Some(Form::Chat), false, window, cx);
        let back = ws.tabs[0].focused;
        assert_ne!(back, opening, "{who}: the pane is replaced");
        assert!(!ws.panes.contains_key(&opening), "{who}: the screen that was opening is let go of");
        let line = command_of(ws, back, cx);
        assert!(line.starts_with(&format!("\"$CURSIO_BIN\" acp --name \"{who}\" --resume {} ", door.session)), "{who}: the Thread is asked to go back to its session: {line}");
        assert!(line.ends_with(&format!(" -- /tmp/standin-{}-acp\r", door.program)), "{who}: by the line it is configured with: {line}");
        assert_eq!(ws.panes[&back].terminal.read(cx).session(), Some(door.session), "{who}");
        assert_eq!(panes_in(ws, door.session, cx), 1, "{who}: the session is in one agent, never two");
    });
    drop(guard);
}

/// The agent's own screen draws the switch to its Thread, and what is kept of it names the agent.
fn the_screen_goes_to_its_thread(cx: &mut TestAppContext, door: &'static Door, pane: PaneId) {
    let who = door.who();
    let (guard, handle, workspace) = scene(cx, pane, door, Is::Screen);
    assert_eq!(door_of(cx, &workspace, pane), Some(Form::Chat), "{who}: its screen has a door to its Thread");
    let names = drawn(cx, handle, "pane-");
    assert!(names.contains(&format!("pane-chat-{pane}")) && !names.contains(&format!("pane-term-{pane}")), "{who}: the head draws the switch to the Thread: {names:?}");
    assert_eq!(super::forms::switch_button(false).tip, "Show Thread", "{who}");
    cx.update(|cx| {
        let (saved, json) = kept_of(workspace.read(cx), pane, cx);
        assert_eq!((saved.product, saved.agent.as_str(), saved.chat, saved.session.as_deref()), (Some(door.product), who, false, Some(door.session)), "{who}");
        assert_eq!(json["product"], door.wire, "{who}: the record says {json}");
    });
    with(cx, handle, &workspace, |ws, window, cx| {
        ws.switch_form_with(pane, None, false, window, cx);
        let opening = ws.tabs[0].focused;
        assert_ne!(opening, pane, "{who}: the Thread took the place of the screen");
        let line = command_of(ws, opening, cx);
        assert!(line.starts_with(&format!("\"$CURSIO_BIN\" acp --name \"{who}\" --resume {} ", door.session)), "{who}: the Thread goes back to the session of the screen: {line}");
        assert_eq!(panes_in(ws, door.session, cx), 1, "{who}");
    });
    drop(guard);
}

/// A folder that the Sessions panel is of. It is not made, and nothing is read in it. It is a whole path where the test runs: an agent's file names must be, and `/tmp/...` has no drive on Windows.
#[cfg(not(windows))]
const ROOT: &str = "/tmp/switch-agents-door-sessions";
#[cfg(windows)]
const ROOT: &str = r"C:\tmp\switch-agents-door-sessions";

/// A panel that has opened and has the width it was given: what arrives is drawn once, left to arrive, and drawn twice more, as the hit lint does it.
fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    spots(cx, handle, "session-");
    crate::widgets::advance_clock(Duration::from_millis(600));
    for _ in 0..2 {
        spots(cx, handle, "session-");
    }
}

/// What the Sessions panel says of its list, as the harness reads it.
fn panel_says(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> String {
    cx.update(|cx| {
        let mut out = String::new();
        workspace.read(cx).sessions_describe(&mut out, cx);
        out
    })
}

/// What the agents of the table said of the folder `ROOT` is not there: the panel lists what every agent said of a folder, so each door begins with the answers of none and leaves none.
fn forget_what_was_said(dir: &std::path::Path) {
    for each in DOORS {
        let _ = std::fs::remove_file(crate::asked::cache_file(dir, None, each.who(), std::path::Path::new(ROOT)));
    }
}

/// The agent said it had two sessions in a folder, when it was asked, and the answer is kept as a file of its own: the group `Earlier` counts them with no panel open and asks nobody, and the panel lists them as sessions of the agent.
fn the_sessions_panel_lists_what_the_agent_said(cx: &mut TestAppContext, door: &'static Door) {
    let who = door.who();
    let dir = crate::config::data_dir();
    forget_what_was_said(&dir);
    let now = crate::asked::unix_now();
    let said = |(id, title): (&str, &str), ago: u64| crate::asked::Said { agent: String::new(), id: id.to_string(), cwd: ROOT.to_string(), title: Some(title.to_string()), at: Some(now - ago) };
    let kept = crate::asked::Cache { agent: who.to_string(), root: ROOT.to_string(), machine: None, when: now, sessions: vec![said(door.said[0], 120), said(door.said[1], 600)] };
    crate::asked::save(&dir, &kept).expect("the answer is kept");
    let file = crate::asked::cache_file(&dir, None, who, std::path::Path::new(ROOT));
    let name = file.file_name().unwrap().to_string_lossy().into_owned();
    // It is named by the agent in letters (`Antigravity` is `antigravity-`, `Hermes Agent` is `hermes-agent-`, whatever its program is called).
    assert!(file.is_file() && name.starts_with(&format!("{}-", who.to_lowercase().replace(' ', "-"))) && name.ends_with(".json"), "{who}: {file:?}");

    let (guard, handle, workspace) = window(cx, move |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "shell 1", window, cx);
        ws.config.tabs = TabsLayout::Vertical;
        ws.sidebar.width = Some(240.0);
        ws.files.sessions.open = false;
        ws.files.following = ws.current_directory(cx);
        let root = std::path::PathBuf::from(ROOT);
        ws.files.tree = Some(files::Tree::far(root.clone()));
        // The sessions that files tell of are none, and nobody reads the folders of the person who runs the test.
        ws.files.card.set_test_earlier(root, Vec::new());
        // The agent is one of the chat list and its program is on this computer: that is whom the answers are read of.
        ws.candidates = vec![crate::agents::Agent { name: who.to_string(), command: door.product.chat(None).expect("a Thread"), listed: true, twin: None }];
        ws.found = [door.program.to_string()].into_iter().collect();
        ws
    });
    // The first frame starts the read of what was kept, in the background, and what it finds is drawn in the frames after it.
    settle(cx, handle);
    cx.run_until_parked();
    settle(cx, handle);
    let closed = cx.update(|cx| workspace.read(cx).describe_earlier(cx));
    assert!(closed.contains("earlier: closed | 2 sessions |"), "{who}: the two it said, counted with the panel shut: {closed}");
    // Open, the panel lists them as sessions of the agent, by the words that it first said.
    click(cx, handle, "side-earlier-", "side-earlier-head");
    settle(cx, handle);
    let panel = panel_says(cx, &workspace);
    for (_, title) in door.said {
        let row = panel.lines().find(|line| line.starts_with("session ") && line.contains(title));
        assert!(row.is_some_and(|row| row.contains(&format!("({who},"))), "{who}: a row for {title:?} that is of the agent: {panel}");
    }
    drop(guard);
    forget_what_was_said(&dir);
}

#[gpui_kit::test]
fn the_agents_that_are_asked_go_between_their_thread_and_their_own_screen_by_the_id_of_a_session_and_their_sessions_are_listed(cx: &mut TestAppContext) {
    for (at, door) in DOORS.iter().enumerate() {
        let first: PaneId = 60 + 2 * at as PaneId;
        the_thread_goes_to_its_screen_and_back(cx, door, first);
        the_screen_goes_to_its_thread(cx, door, first + 1);
        the_sessions_panel_lists_what_the_agent_said(cx, door);
    }
}
