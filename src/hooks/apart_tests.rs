//! A hook of an agent that runs apart from its pane (`hook_apart_at`, `tell_by_screen`, `pane_for`), which is Hermes: its hooks run in one background gateway that every screen and
//! every Thread of a home share (SEEN, `FACTS_2.md` point 9), so a report is told a SESSION and never a pane, and the one link between the two is the banner of the screen
//! (`Session: ` and the first eight hex characters of the id). What is held here: the pane that shows the banner is the one told, a pane that is a shell, a Thread or ended never is,
//! two panes that show it are told nothing, a banner that scrolled off is found, later reports find the pane by the session that the server keeps, and no one is guessed at.
//! The server is a real one in this process on a real socket (as `server_hook_order_tests.rs` does it); no program is started and no pane has a terminal.

use super::*;
use crate::os_socket::Listener;
use crate::server::Server;
use crate::testkit::ports::through_the_pool;
use crate::testkit::scratch::Scratch;
use crate::vendors::hermes_hooks::HOOKS;
use crate::wire::{PaneInfo, PaneStatus, Reply, pane_info_for_test};
use serde_json::json;
use std::sync::Arc;

/// A session as Hermes names one: `local-` and 64 hexadecimal characters (SEEN). Its banner shows `226a7baa`.
const SESSION: &str = "local-226a7baa48acefb6d8e9dcae6fadecd201098dd85883c3da21a7130c7613dc02";
/// Another one that begins with other characters, and a third whose first eight are the same as the first's and that goes on differently.
const OTHER: &str = "local-09d64e5e1b2a3c4d5e6f708192a3b4c5d6e7f8091a2b3c4d5e6f708192a3b4c5";
const TWIN: &str = "local-226a7baa00000000000000000000000000000000000000000000000000000001";

/// The head of a screen of Hermes as it was seen: a box of the banner with the session in a row (`│  Session: 09d64e5e      research: … │`).
fn banner(session: &str) -> String {
    let eight = &session["local-".len()..][..8];
    format!("╭────────────── Hermes Agent v0.23.2 ──────────────╮\r\n│  Model: glm-5.3-flash   Session: {eight}      research │\r\n╰───────────────────────────────────────────────────╯\r\n")
}

/// What a hook of Hermes is told, as its program writes it: the recorded shape with the event, the platform (none for the tool events and the end of a turn) and the extra fields.
fn report(event: &str, platform: Option<&str>, session: &str, tool: Option<(&str, Value)>, more: Value) -> String {
    let mut extra = json!({ "telemetry_schema_version": "hermes.observer.v1", "kanban_task_id": "" });
    if let Some(platform) = platform {
        extra["platform"] = json!(platform);
    }
    for (key, value) in more.as_object().cloned().unwrap_or_default() {
        extra[key] = value;
    }
    let (name, input) = tool.map_or((Value::Null, Value::Null), |(name, input)| (json!(name), input));
    json!({ "hook_event_name": event, "tool_name": name, "tool_input": input, "session_id": session, "cwd": "/home/someone/.hermes/hermes-agent", "profile": "default", "extra": extra }).to_string()
}

fn begins(platform: Option<&str>, session: &str) -> String {
    report("pre_llm_call", platform, session, None, json!({ "user_message": "Read notes.txt and tell me its first word", "is_first_turn": true, "model": "glm-5.3-flash" }))
}

/// A server with no pane yet, on a socket of this test's own folder. None where the place does not let a program listen on a socket (said as `SKIPPED`).
struct Place {
    socket: PathBuf,
    server: Arc<Server>,
    _folder: Scratch,
}

fn serve(name: &str) -> Option<Place> {
    let folder = Scratch::for_socket_in(&std::env::temp_dir(), name, "cursio.sock");
    let socket = folder.create().join("cursio.sock");
    let listener = match Listener::bind(&socket) {
        Err(error) if error.kind() == std::io::ErrorKind::PermissionDenied => {
            let test = std::thread::current();
            println!("SKIPPED: {}: this place does not let a program listen on a socket ({error})", test.name().unwrap_or("a test"));
            return None;
        }
        other => other.unwrap(),
    };
    let server = Server::new_test_server();
    let serving = server.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let server = serving.clone();
            std::thread::spawn(move || server.serve(stream));
        }
    });
    Some(Place { socket, server, _folder: folder })
}

impl Place {
    /// A pane that runs `process`, whose screen shows `text`. The receiver of what is typed into it is kept so that a send is not an error.
    fn pane(&self, id: u32, process: &str, chat: Option<&str>, text: &str) {
        std::mem::forget(self.server.add_test_pane(id, None, process, chat));
        self.server.feed_test_pane(id, text);
    }

    /// The panes as a window is told them when it greets the server.
    fn panes(&self) -> Vec<PaneInfo> {
        use std::io::Write as _;
        let stream = through_the_pool(|| crate::os_socket::connect_within(&self.socket, std::time::Duration::from_secs(5))).expect("connects");
        stream.set_read_timeout(Some(std::time::Duration::from_secs(10))).unwrap();
        let mut reader = std::io::BufReader::new(stream.try_clone().unwrap());
        let mut writer = stream;
        writer.write_all(&crate::wire::control(&Request::Hello { version: crate::wire::VERSION, outside: false, native: false, tabs: false })).unwrap();
        loop {
            if let crate::wire::Outgoing::Reply(Reply::Welcome { panes, .. }) = crate::wire::read_raw(&mut reader).unwrap().into_outgoing().unwrap() {
                return panes;
            }
        }
    }

    fn status(&self, id: u32) -> Option<PaneStatus> {
        self.panes().into_iter().find(|pane| pane.id == id).and_then(|pane| pane.status)
    }

    /// What a hook of Hermes does with `report`, looking at this server only.
    fn hook(&self, report: &str) -> i32 {
        through_the_pool(|| Ok(hook_apart_at("hermes", &HOOKS, report, std::slice::from_ref(&self.socket)))).unwrap()
    }
}

#[test]
fn the_first_report_of_a_screen_finds_its_pane_by_the_banner_and_the_ones_after_it_by_the_session() {
    let Some(place) = serve("apart_finds") else { return };
    place.pane(1, "hermes", None, &banner(SESSION));
    place.pane(2, "zsh", None, "me@host % echo Session: 226a7baa\r\n");
    place.pane(3, "cursio", Some("a thread"), &banner(SESSION));
    place.pane(4, "hermes", None, &banner(OTHER));

    assert_eq!(place.hook(&begins(Some("cli"), SESSION)), 0);
    let told = place.status(1).expect("the pane that shows the banner is told");
    assert_eq!(told.state, AgentState::Working);
    assert_eq!(told.task.as_deref(), Some("Read notes.txt and tell me its first word"));
    assert_eq!(told.session.as_deref(), Some(SESSION), "the server keeps the session, which is how the next reports find the pane");
    assert_eq!(told.agent.as_deref(), Some("Hermes Agent"));
    for other in [2, 3, 4] {
        assert!(place.status(other).is_none(), "pane {other}: a shell, a Thread and another session's screen are not told");
    }

    // The tool events carry no platform and no banner is looked for: the pane that was told this session is the one.
    let tool = report("pre_tool_call", None, SESSION, Some(("read_file", json!({ "path": "notes.txt" }))), json!({ "tool_call_id": "call_1" }));
    place.hook(&tool);
    let told = place.status(1).unwrap();
    assert_eq!((told.state, told.activity.as_deref()), (AgentState::Working, Some("Read notes.txt")));

    let answered = report("post_llm_call", None, SESSION, None, json!({ "user_message": "x", "assistant_response": "The first word is orb." }));
    place.hook(&answered);
    let told = place.status(1).unwrap();
    assert_eq!((told.state, told.message.as_deref()), (AgentState::Done, Some("The first word is orb.")));

    // `on_session_end` comes right after the answer, after EVERY turn: the same end told twice keeps the answer.
    let ended = report("on_session_end", None, SESSION, None, json!({ "completed": true, "failed": false, "interrupted": false, "turn_exit_reason": "text_response(finish_reason=stop)" }));
    place.hook(&ended);
    let told = place.status(1).unwrap();
    assert_eq!((told.state, told.message.as_deref()), (AgentState::Done, Some("The first word is orb.")), "the end of the turn does not wipe the words of the answer");
    assert!(place.status(4).is_none(), "and the other screen was never told");
}

#[test]
fn a_report_of_a_thread_or_of_another_platform_is_told_to_no_pane() {
    let Some(place) = serve("apart_acp") else { return };
    place.pane(1, "hermes", None, &banner(SESSION));
    for platform in ["acp", "tui", "telegram"] {
        place.hook(&begins(Some(platform), SESSION));
        assert!(place.status(1).is_none(), "{platform}: only what the screen says about itself is told to a pane");
    }
    // Even once the session is kept for the pane, a report that says `acp` is a Thread's.
    place.hook(&begins(Some("cli"), SESSION));
    let serial = place.status(1).unwrap().serial;
    place.hook(&begins(Some("acp"), SESSION));
    assert_eq!(place.status(1).unwrap().serial, serial, "a Thread's report of the same session is not counted for the screen");
}

#[test]
fn a_report_that_holds_half_of_a_letter_is_told_like_any_other() {
    let Some(place) = serve("apart_halves") else { return };
    place.pane(1, "hermes", None, &banner(SESSION));
    // A text that a program cut through an emoji is written by `JSON.stringify` with half of the letter (`"\ud83d"`), which `serde_json` refuses; the report was dropped whole and the pane was never told.
    let cut = begins(Some("cli"), SESSION).replace("first word", "first word \\ud83d");
    assert!(cut.contains("\\ud83d"), "the report holds the lone half: {cut}");
    assert_eq!(place.hook(&cut), 0);
    let told = place.status(1).expect("the pane that shows the banner is told");
    assert_eq!(told.state, AgentState::Working);
    assert!(told.task.as_deref().is_some_and(|task| task.starts_with("Read notes.txt and tell me its first word")), "{:?}", told.task);
}

#[test]
fn a_report_that_no_screen_shows_says_nothing_and_never_makes_up_a_pane() {
    let Some(place) = serve("apart_none") else { return };
    place.pane(1, "hermes", None, &banner(OTHER));
    place.pane(2, "zsh", None, "me@host % ls\r\n");
    place.hook(&begins(Some("cli"), SESSION));
    assert!(place.status(1).is_none() && place.status(2).is_none());
    // A later report with no platform has nothing to find it by.
    let tool = report("pre_tool_call", None, SESSION, Some(("terminal", json!({ "command": "cargo test" }))), json!({}));
    place.hook(&tool);
    assert!(place.status(1).is_none() && place.status(2).is_none());
}

#[test]
fn two_screens_that_show_the_same_session_are_told_nothing_for_a_guess_could_be_the_wrong_one() {
    let Some(place) = serve("apart_twice") else { return };
    place.pane(1, "hermes", None, &banner(SESSION));
    place.pane(2, "python3", None, &banner(SESSION));
    place.hook(&begins(Some("cli"), SESSION));
    assert!(place.status(1).is_none() && place.status(2).is_none());
}

#[test]
fn a_session_whose_first_eight_characters_are_the_same_as_another_is_not_taken_for_it() {
    let Some(place) = serve("apart_twin") else { return };
    // The banner shows `226a7baa`, and the report is of a session that begins so: the banner is the mark of both. What the screen can say is the eight characters, so a banner
    // that is followed by more of them (a row that went on) is not the mark of a shorter one.
    place.pane(1, "hermes", None, "│  Session: 226a7baa00ff      x │\r\n");
    place.hook(&begins(Some("cli"), TWIN));
    assert!(place.status(1).is_none(), "`Session: 226a7baa00ff` is a longer word than the mark, which is not the same session as the mark's");
    place.pane(2, "hermes", None, &banner(TWIN));
    place.hook(&begins(Some("cli"), TWIN));
    assert!(place.status(1).is_none() && place.status(2).is_some());
}

#[test]
fn a_banner_that_has_scrolled_off_the_screen_is_found_in_the_rows_above_it() {
    let Some(place) = serve("apart_scrolled") else { return };
    let mut text = banner(SESSION);
    for row in 0..60 {
        text.push_str(&format!("row {row} of a long resumed conversation\r\n"));
    }
    place.pane(1, "hermes", None, &text);
    place.pane(2, "hermes", None, &banner(OTHER));
    place.hook(&begins(Some("cli"), SESSION));
    assert_eq!(place.status(1).map(|status| status.state), Some(AgentState::Working), "the pane whose rows above the screen have it is told");
    assert!(place.status(2).is_none());
}

#[test]
fn a_pane_whose_program_has_ended_is_not_told_and_one_that_is_a_shell_with_the_banner_in_it_is_not_either() {
    let Some(place) = serve("apart_ended") else { return };
    place.pane(1, "hermes", None, &banner(SESSION));
    place.pane(2, "-zsh", None, &banner(SESSION));
    let panes = place.panes();
    assert_eq!(panes.iter().filter(|pane| could_be_a_screen(pane)).map(|pane| pane.id).collect::<Vec<_>>(), [1]);
    let ended = PaneInfo { exited: Some(0), ..panes.into_iter().find(|pane| pane.id == 1).unwrap() };
    assert!(!could_be_a_screen(&ended), "a program that ended shows what it did and is not a screen that works");
}

#[test]
fn a_server_that_is_not_there_or_says_no_costs_the_agent_nothing() {
    let gone = std::env::temp_dir().join("cursio-apart-no-such-server-here").join("cursio.sock");
    let started = std::time::Instant::now();
    assert_eq!(hook_apart_at("hermes", &HOOKS, &begins(Some("cli"), SESSION), &[gone]), 0);
    assert!(started.elapsed() < crate::testkit::slack_for(std::time::Duration::from_millis(1500)), "it is as quick as the connect that failed");
    for garbage in ["", "not json", "[1, 2]", "{}", "{\"hook_event_name\": 1}"] {
        assert_eq!(hook_apart_at("hermes", &HOOKS, garbage, &[]), 0, "{garbage:?}");
    }
}

#[test]
fn what_says_nothing_is_not_even_looked_for_and_a_session_that_opens_tells_the_pane_nothing() {
    let Some(place) = serve("apart_quiet") else { return };
    place.pane(1, "hermes", None, &banner(SESSION));
    for event in ["on_session_open", "on_session_start", "on_session_finalize", "subagent_stop", "post_compaction"] {
        place.hook(&report(event, Some("cli"), SESSION, None, json!({ "reason": "create" })));
    }
    assert!(place.status(1).is_none(), "a session that opens is no state");
}

#[test]
fn servers_that_number_their_panes_alike_are_told_apart_by_the_screen_and_the_session_and_never_by_the_number() {
    // A window that is gone and the standard server may both run a Hermes in their pane 1 (each server numbers its panes from 1): the report goes to the server whose screen shows the
    // banner, the later ones (no banner) to the pane that THAT server keeps the session of, and the other server's pane 1, which is another session's, is told nothing.
    let (Some(first), Some(second)) = (serve("apart_alike_first"), serve("apart_alike_second")) else { return };
    first.pane(1, "hermes", None, &banner(OTHER));
    second.pane(1, "hermes", None, &banner(SESSION));
    let both = vec![first.socket.clone(), second.socket.clone()];
    let hook = |report: &str| through_the_pool(|| Ok(hook_apart_at("hermes", &HOOKS, report, &both))).unwrap();

    assert_eq!(hook(&begins(Some("cli"), SESSION)), 0);
    assert!(first.status(1).is_none(), "the server that is looked at first has a pane 1 that shows another session: it is not told for its number");
    let told = second.status(1).expect("the pane that shows the banner is told, whatever number it has on the server that was looked at first");
    assert_eq!((told.state, told.session.as_deref()), (AgentState::Working, Some(SESSION)));

    // A report with no banner to look for finds the pane by the session that the second server keeps, and the first server's pane 1 is still left alone.
    let tool = report("pre_tool_call", None, SESSION, Some(("read_file", json!({ "path": "notes.txt" }))), json!({ "tool_call_id": "call_1" }));
    hook(&tool);
    assert_eq!(second.status(1).and_then(|status| status.activity), Some("Read notes.txt".to_string()));
    assert!(first.status(1).is_none(), "the number is the same, the session is not");

    // And the session of the first server's pane is found there, with the second one's pane left as it was.
    hook(&begins(Some("cli"), OTHER));
    assert_eq!(first.status(1).and_then(|status| status.session), Some(OTHER.to_string()));
    assert_eq!(second.status(1).and_then(|status| status.session), Some(SESSION.to_string()), "told only to the pane of the session that was reported");
}

// ---- the choice of the pane, with no server -----------------------------------------------------------------------------------

fn pane(id: u32, process: &str) -> PaneInfo {
    PaneInfo { process: process.to_string(), ..pane_info_for_test(id) }
}

fn told(session: &str) -> Option<PaneStatus> {
    Some(PaneStatus { state: AgentState::Working, message: None, serial: 1, task: None, activity: None, agent: None, subagents: Vec::new(), session: Some(session.to_string()), doing: None })
}

fn mark() -> ScreenMark {
    ScreenMark { session: SESSION.to_string(), mark: Some("Session: 226a7baa".to_string()) }
}

#[test]
fn the_pane_that_was_told_the_session_is_the_one_and_no_screen_is_read_for_it() {
    let panes = [pane(1, "hermes"), PaneInfo { status: told(SESSION), ..pane(2, "python3.12") }, pane(3, "hermes")];
    let found = pane_for(&panes, &mark(), |id, _| panic!("a screen was read: {id}")).unwrap();
    assert_eq!(found.map(|pane| pane.id), Some(2));
    // A report with no mark finds its pane by the session alone, and by nothing else.
    let bare = ScreenMark { mark: None, session: SESSION.to_string() };
    assert_eq!(pane_for(&panes, &bare, |_, _| panic!("no mark, no screen")).unwrap().map(|pane| pane.id), Some(2));
    let none = [pane(1, "hermes")];
    assert_eq!(pane_for(&none, &bare, |_, _| panic!("no mark, no screen")).unwrap().map(|pane| pane.id), None);
}

#[test]
fn two_panes_told_the_same_session_are_a_doubt_that_a_screen_settles_and_two_screens_do_not() {
    let panes = [PaneInfo { status: told(SESSION), ..pane(1, "hermes") }, PaneInfo { status: told(SESSION), ..pane(2, "hermes") }];
    let text = |id: u32, _rows: usize| Ok(if id == 2 { "Session: 226a7baa".to_string() } else { "nothing".to_string() });
    assert_eq!(pane_for(&panes, &mark(), text).unwrap().map(|pane| pane.id), Some(2));
    assert_eq!(pane_for(&panes, &mark(), |_, _| Ok("Session: 226a7baa".to_string())).unwrap().map(|pane| pane.id), None);
}

#[test]
fn the_screen_is_read_first_and_the_rows_above_it_only_when_no_screen_shows_the_banner() {
    let panes = [pane(1, "hermes"), pane(2, "hermes")];
    let mut asked = Vec::new();
    let found = pane_for(&panes, &mark(), |id, rows| {
        asked.push((id, rows));
        Ok(if id == 1 && rows == 0 { "Session: 226a7baa".to_string() } else { String::new() })
    })
    .unwrap();
    assert_eq!(found.map(|pane| pane.id), Some(1));
    assert!(asked.iter().all(|(_, rows)| *rows == 0), "a banner on the screen is found with no read of the rows above: {asked:?}");

    let mut asked = Vec::new();
    let found = pane_for(&panes, &mark(), |id, rows| {
        asked.push((id, rows));
        Ok(if id == 2 && rows == SCREEN_ROWS { "Session: 226a7baa".to_string() } else { String::new() })
    })
    .unwrap();
    assert_eq!(found.map(|pane| pane.id), Some(2));
    assert_eq!(asked, [(1, 0), (2, 0), (1, SCREEN_ROWS), (2, SCREEN_ROWS)]);

    assert_eq!(pane_for(&panes, &mark(), |_, _| Ok(String::new())).unwrap().map(|pane| pane.id), None);
}

#[test]
fn a_screen_that_cannot_be_read_is_an_error_and_not_a_guess() {
    let panes = [pane(1, "hermes")];
    let failed = pane_for(&panes, &mark(), |_, _| Err(std::io::ErrorKind::TimedOut.into()));
    assert!(failed.is_err());
}

#[test]
fn no_more_than_the_most_screens_are_read_for_one_report() {
    let panes: Vec<PaneInfo> = (1..=40).map(|id| pane(id, "hermes")).collect();
    let mut read = 0;
    let found = pane_for(&panes, &mark(), |_, rows| {
        if rows == 0 {
            read += 1;
        }
        Ok(String::new())
    })
    .unwrap();
    assert!(found.is_none());
    assert_eq!(read, MOST_SCREENS, "the others are not looked at");
}

#[test]
fn a_banner_is_shown_when_the_eight_characters_are_not_followed_by_another_hex_digit() {
    assert!(shows("│ Session: 226a7baa      x", "Session: 226a7baa"));
    assert!(shows("Session: 226a7baa", "Session: 226a7baa"));
    assert!(shows("Session: 226a7baag", "Session: 226a7baa"), "a letter that is not a hex digit ends the word");
    assert!(shows("old Session: 226a7baa1 and Session: 226a7baa\n", "Session: 226a7baa"), "one place that is whole is enough");
    assert!(!shows("Session: 226a7baa1", "Session: 226a7baa"));
    assert!(!shows("Session: 226a7bab", "Session: 226a7baa"));
    assert!(!shows("Session:  226a7baa", "Session: 226a7baa"), "the words are the banner's, not a number somewhere");
    assert!(!shows("", "Session: 226a7baa"));
}
