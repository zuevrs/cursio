//! `cursio ADDRESS` (b2578): the link of a page, a tracker or a notification handed to the window of this computer, by a shell or by the launcher of a PC. The window and the start of the app are
//! made up here, as in `tests`. What is pinned is who may ask (a person's link goes to the window; an agent's never does, and what an agent may ask of a link is a folder and a Thread that the person
//! already has, as a tab behind the front one), that the window is given the address whole and as ONE question, what comes back, and what the command takes for a link.

use super::*;
#[cfg(feature = "gui")]
use crate::wire::{PaneStatus, pane_info_for_test};
use std::collections::VecDeque;
use crate::testkit::small::{strings as words};

const LINK: &str = "cursio://prompt?text=fix%20the%20build&x=%26";

/// The window and the app as this test says them: the answers that the door gives in turn (none left: no window), the questions it was given, and how often the app was started.
struct FakeWindow {
    answers: VecDeque<Door>,
    asked: Vec<Asked>,
    started: usize,
    paused: Duration,
}

impl FakeWindow {
    fn new(answers: Vec<Door>) -> FakeWindow {
        FakeWindow { answers: answers.into(), asked: Vec::new(), started: 0, paused: Duration::ZERO }
    }

    fn says(text: &str) -> Door {
        Door::Answered(text.to_string())
    }
}

impl Doors for FakeWindow {
    fn ask(&mut self, asked: &Asked) -> Door {
        self.asked.push(asked.clone());
        self.answers.pop_front().unwrap_or(Door::Nobody)
    }

    fn start_app(&mut self) -> Result<(), String> {
        self.started += 1;
        Ok(())
    }

    fn pause(&mut self, how_long: Duration) {
        self.paused += how_long;
    }
}

#[test]
fn a_word_is_a_link_when_it_begins_with_the_scheme_in_any_case_and_nothing_else_is() {
    for word in [LINK, "cursio://", "CURSIO://open?folder=%2Ftmp", "Cursio://x", "cursio://\u{e9}"] {
        assert!(is_link_word(word), "{word}");
    }
    for word in [
        "", "cursio:", "cursio:/x", "cursio:x", "cursio//x", "curs", " cursio://x", "xcursio://x", "-cursio://x", "http://cursio://x", "file:///tmp", "\u{e7}ursio://x", "cursio:\u{e9}x",
        "cursio:/\u{e9}", "cursio.//x", "/tmp/cursio://x", "./cursio://x",
    ] {
        assert!(!is_link_word(word), "{word:?}");
    }
}

#[test]
fn a_link_goes_to_the_window_of_a_person_as_one_question_and_what_the_window_says_is_the_commands_end() {
    let mut window = FakeWindow::new(vec![FakeWindow::says("opened\n")]);
    assert_eq!(open_link(LINK, &mut window), Ok(0));
    assert_eq!(window.asked, [Asked::Link(LINK.to_string())], "the address goes whole, and once");
    assert_eq!(window.started, 0, "a window that answers is not started again");
    // What the window refuses is its own sentence, said as the command's.
    let mut window = FakeWindow::new(vec![FakeWindow::says("cursio: That link is not whole, so nothing was opened.\n")]);
    assert_eq!(open_link(LINK, &mut window), Err("That link is not whole, so nothing was opened.".to_string()));
    // A window that does not know the address yet is a failure of this try, and the person tries again.
    let mut window = FakeWindow::new(vec![FakeWindow::says("not yet\n")]);
    assert!(open_link(LINK, &mut window).is_err());
    // A window that cannot be asked says why.
    let mut window = FakeWindow::new(vec![Door::Failed("the window did not answer in time".to_string())]);
    assert_eq!(open_link(LINK, &mut window), Err("the window did not answer in time".to_string()));
}

// MENDED (the one door, row 4 of `pack_agents_one_briefing`): this test said that an agent's link is refused whole. What stands is the part that matters, that an agent NEVER takes the window: `open_link_behind`
// has no door to the window in its arguments, so nothing is asked of it and the app is never started. What changed is that a folder and a Thread that the person already has are an agent's to open, as a tab
// BEHIND the front one (`an_agent_opens_a_folder_behind_the_front_one_and_never_one_that_is_not_there`, `an_agent_goes_back_to_a_thread_the_person_has_as_a_tab_behind_the_front_one_and_only_when_it_is_not_open`), and only the other links are refused (`an_agent_is_refused_every_link_that_is_a_persons_and_nothing_is_opened_for_it`).
#[test]
fn a_link_too_long_for_the_door_is_not_asked() {
    let mut window = FakeWindow::new(vec![FakeWindow::says("opened\n")]);
    let long = format!("cursio://prompt?text={}", "a".repeat(open_door::MOST_QUESTION));
    let refused = open_link(&long, &mut window).expect_err("a link that the door cannot read is refused");
    assert!(refused.contains("too long"), "{refused}");
    assert!(window.asked.is_empty() && window.started == 0, "and it is not asked either");
}

#[test]
fn with_no_window_open_the_app_is_started_once_and_the_link_is_asked_again_until_a_window_answers() {
    let mut window = FakeWindow::new(vec![Door::Nobody, Door::Nobody, FakeWindow::says("opened\n")]);
    assert_eq!(open_link(LINK, &mut window), Ok(0));
    assert_eq!(window.asked.len(), 3, "once before the start and twice after it");
    assert!(window.asked.iter().all(|asked| *asked == Asked::Link(LINK.to_string())), "the same address each time");
    assert_eq!(window.started, 1);
    assert_eq!(window.paused, LOOK * 2);
}

#[test]
fn a_link_is_the_one_word_of_the_command_and_a_word_after_it_is_refused_before_anything_is_asked() {
    // A link that a program hands over with another word after it (a quote in an address that ends the word early) is not opened: the command takes one word, and this is decided before any door.
    for extra in ["extra", "..", "/etc", "cursio://other"] {
        let said = open(&words(&[LINK, extra])).expect_err("two words are not one link");
        assert!(said.contains("one folder or file at a time"), "{extra}: {said}");
    }
    for extra in ["--machine=other", "-x"] {
        assert!(open(&words(&[LINK, extra])).is_err(), "{extra}: an option after the link is no option of the command");
    }
}

// ---- the door of an agent: a folder and a Thread, behind the front one -----------------------------------------------------------------------------

/// The server and the sessions as this test says them: the panes it has, the sessions that the agents keep, and what it was asked to do.
#[cfg(feature = "gui")]
#[derive(Default)]
struct FakeBehind {
    panes: Vec<PaneInfo>,
    sessions: Vec<crate::sessions::Past>,
    panes_asked: usize,
    opened: Vec<(Launch, Option<u32>, bool)>,
    went: Vec<u32>,
}

#[cfg(feature = "gui")]
impl Behind for FakeBehind {
    fn panes(&mut self) -> Result<Vec<PaneInfo>, String> {
        self.panes_asked += 1;
        Ok(self.panes.clone())
    }

    fn past(&mut self, product: crate::sessions::Product, session: &str) -> Option<crate::sessions::Past> {
        self.sessions.iter().find(|past| past.product == product && past.id == session).cloned()
    }

    fn tab(&mut self, launch: Launch, caller: Option<u32>, focus: bool) -> Done {
        self.opened.push((launch, caller, focus));
        Ok(0)
    }

    fn go(&mut self, tab: u32) -> Done {
        self.went.push(tab);
        Ok(0)
    }
}

/// A word as an address writes it: every byte that is not a plain letter, digit, `-`, `_` or `.` as `%` and two digits.
#[cfg(all(feature = "gui", unix))]
fn encoded(text: &str) -> String {
    text.bytes().map(|byte| if byte.is_ascii_alphanumeric() || b"-_.".contains(&byte) { (byte as char).to_string() } else { format!("%{byte:02X}") }).collect()
}

#[cfg(feature = "gui")]
fn a_session(folder: &Path) -> crate::sessions::Past {
    crate::sessions::Past {
        product: crate::sessions::Product::Claude,
        id: "abc-123".to_string(),
        title: "an earlier Thread".to_string(),
        cwd: folder.to_path_buf(),
        at: std::time::SystemTime::now(),
        file: None,
        archived: false,
        named: false,
    }
}

#[cfg(feature = "gui")]
fn thread_link_of_the_session() -> String {
    crate::deeplink::thread_link(crate::sessions::Product::Claude.key(), "abc-123").expect("a link of a Thread of an agent that keeps sessions")
}

#[cfg(feature = "gui")]
fn a_pane_in_the_session(pane: u32, tab: Option<u32>) -> PaneInfo {
    let status = PaneStatus {
        state: crate::wire::AgentState::Working,
        message: None,
        serial: 1,
        task: None,
        activity: None,
        agent: None,
        subagents: Vec::new(),
        session: Some("abc-123".to_string()),
        doing: None,
    };
    PaneInfo { status: Some(status), tab, ..pane_info_for_test(pane) }
}

#[cfg(feature = "gui")]
#[test]
fn an_agent_is_refused_every_link_that_is_a_persons_and_nothing_is_opened_for_it() {
    // The kinds that put words on a line, add a server, open the settings or review a pull request are the window's and a person's. The door has no way to the window in its arguments, so none of them can reach it.
    for link in [
        LINK,
        "cursio://prompt?agent=claude&text=hello",
        "cursio://mcp?name=files&command=npx+files",
        "cursio://settings/terminal/line-height",
        "cursio://review?url=https%3A%2F%2Fgithub.com%2Fa%2Fb%2Fpull%2F7",
        "cursio://",
        "cursio://nothing-we-know",
    ] {
        let mut behind = FakeBehind::default();
        let refused = open_link_behind(link, &mut behind, Some(3), true).expect_err(link);
        assert!(!refused.is_empty(), "{link}");
        assert!(behind.opened.is_empty() && behind.went.is_empty() && behind.panes_asked == 0, "{link}: nothing was done for an agent");
    }
    for link in [LINK, "cursio://prompt?agent=claude&text=hello"] {
        let refused = open_link_behind(link, &mut FakeBehind::default(), Some(3), false).expect_err(link);
        assert!(refused.contains("agent") && refused.contains("person"), "the sentence says whose it is: {refused}");
    }
    let long = format!("cursio://prompt?text={}", "a".repeat(open_door::MOST_QUESTION));
    let refused = open_link_behind(&long, &mut FakeBehind::default(), Some(3), false).expect_err("a link too long is refused");
    assert!(refused.contains("too long"), "{refused}");
}

#[cfg(all(feature = "gui", unix))]
#[test]
fn an_agent_opens_a_folder_behind_the_front_one_and_never_one_that_is_not_there() {
    let folder = std::env::temp_dir();
    let there = folder.display().to_string();
    let mut behind = FakeBehind::default();
    open_link_behind(&format!("cursio://open?folder={}", encoded(&there)), &mut behind, Some(7), false).expect("a folder that is there is opened");
    let [(launch, caller, focus)] = behind.opened.as_slice() else { panic!("one tab: {:?}", behind.opened.len()) };
    assert_eq!(launch.cwd.as_deref(), Some(there.as_str()));
    assert_eq!(launch.input, None, "a Terminal in the folder, and nothing typed in it");
    assert_eq!((launch.parent_pane, *caller, *focus), (Some(7), Some(7), false), "a tab of the pane that asked, left behind");
    assert_eq!(behind.panes_asked, 0, "a folder asks for no pane");
    // --focus is carried to the server, which decides it by agents_may_focus; it is never taken here.
    let mut behind = FakeBehind::default();
    open_link_behind(&format!("cursio://open?folder={}", encoded(&there)), &mut behind, None, true).expect("opened");
    assert_eq!((behind.opened[0].1, behind.opened[0].2), (None, true));
    // A folder that is not there is said, and no tab is made for it.
    let mut behind = FakeBehind::default();
    let gone = open_link_behind("cursio://open?folder=%2Fno%2Fsuch%2Ffolder%2Fhere", &mut behind, Some(7), false).expect_err("no such folder");
    assert!(gone.contains("not there any more"), "{gone}");
    assert!(behind.opened.is_empty());
}

#[cfg(feature = "gui")]
#[test]
fn an_agent_goes_back_to_a_thread_the_person_has_as_a_tab_behind_the_front_one_and_only_when_it_is_not_open() {
    use crate::sessions::Product;
    let folder = std::env::temp_dir();
    let link = thread_link_of_the_session();
    // Not open anywhere: a tab in the folder the session was in, with the line that carries on from it typed in its shell, as the window types it for the same link.
    let mut behind = FakeBehind { sessions: vec![a_session(&folder)], ..FakeBehind::default() };
    open_link_behind(&link, &mut behind, Some(7), true).expect("the Thread is gone back to");
    let [(launch, caller, focus)] = behind.opened.as_slice() else { panic!("one tab: {}", behind.opened.len()) };
    let line = Product::Claude.resume_as_chat("abc-123").expect("Claude Code has a Thread to go back to");
    assert_eq!(launch.input, Some(format!("{line}\r")));
    assert!(line.contains("--resume abc-123"), "{line}");
    assert_eq!(launch.cwd, Some(folder.display().to_string()));
    assert_eq!((launch.parent_pane, *caller, *focus), (Some(7), Some(7), true), "a helper of the pane that asked, so the server judges its power and the caps; --focus is the window's to allow");
    assert_eq!(behind.panes_asked, 1, "the panes were looked at first, to see whether one holds the Thread");
    // A Thread that a pane holds is not opened twice. With --focus the tab of that pane is asked for; without it nothing moves.
    for (focus, tab, went) in [(false, Some(2), vec![]), (true, Some(2), vec![2]), (true, None, vec![])] {
        let mut behind = FakeBehind { sessions: vec![a_session(&folder)], panes: vec![a_pane_in_the_session(5, tab)], ..FakeBehind::default() };
        open_link_behind(&link, &mut behind, Some(7), focus).expect("said, not opened");
        assert!(behind.opened.is_empty(), "no second pane for one session ({focus}, {tab:?})");
        assert_eq!(behind.went, went, "({focus}, {tab:?})");
    }
    // A session that this computer does not have, and one whose folder is gone: said, and nothing is opened.
    let mut behind = FakeBehind::default();
    let none = open_link_behind(&link, &mut behind, Some(7), false).expect_err("no such session");
    assert!(none.contains("no session with that number"), "{none}");
    let mut behind = FakeBehind { sessions: vec![a_session(Path::new("/no/such/folder/here"))], ..FakeBehind::default() };
    let gone = open_link_behind(&link, &mut behind, Some(7), false).expect_err("the folder is gone");
    assert!(gone.contains("not there any more"), "{gone}");
    assert!(behind.opened.is_empty());
    // An agent that keeps no sessions, and a session that no command line takes, are no Thread link at all.
    for bad in ["cursio://thread?agent=nosuchagent&session=abc-123", "cursio://thread?agent=claude&session=-x", "cursio://thread?agent=claude"] {
        let mut behind = FakeBehind::default();
        assert!(open_link_behind(bad, &mut behind, Some(7), false).is_err(), "{bad}");
        assert!(behind.opened.is_empty() && behind.panes_asked == 0, "{bad}");
    }
}

#[cfg(feature = "gui")]
#[test]
fn the_pane_that_holds_a_session_is_the_one_whose_agent_said_it() {
    let other = PaneInfo { status: None, ..pane_info_for_test(1) };
    let panes = [other, a_pane_in_the_session(5, Some(2))];
    assert_eq!(pane_that_holds(&panes, "abc-123"), Some((5, Some(2))));
    assert_eq!(pane_that_holds(&panes, "abc-124"), None, "another session is another Thread");
    assert_eq!(pane_that_holds(&[], "abc-123"), None);
}

// The build that serves the window of another computer has none of its own to read a link, so an agent's link is answered with that and nothing is asked or opened.
#[cfg(not(feature = "gui"))]
#[test]
fn a_build_with_no_window_of_its_own_says_so_for_every_link_that_an_agent_opens() {
    for focus in [false, true] {
        let said = agent_link("cursio://thread?agent=claude&session=abc-123", focus).expect_err("no window to read the link");
        assert!(said.contains("no window of its own") && said.contains("no link was opened"), "{said}");
    }
}
