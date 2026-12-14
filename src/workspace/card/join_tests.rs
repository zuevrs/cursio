//! `Join a session...` in the window (`build273_one_server_many_screens`, t3): the six cases of what a person finds when they ask to join a session that runs, each one a window of its
//! own: nothing runs, one session, several, a session that ended between the list and the press, an agent with no door, and a door that needs a password that was not given.
//! The stand-ins are a reader that says what runs and a door that says what asking the agent comes to (`running_group::stand`, `join::stand`), each after a time of the test's own
//! clock, so no real agent, no tmux, no server and no file of whoever runs the test is asked. What every case pins is what a press must never do: it never starts a second agent on
//! the session (a pane opens only when the door said the screen is there, and it is typed the line of the agent's own screen), it never says nothing (a press that cannot work is
//! one line, in the pane that has the keyboard), and it never hangs (a reader or a door that does not answer is given up on, and the line says so).

use super::running_group::stand as readers;
use super::stand as doors;
use super::*;
use crate::config::{NewTabOpens, TabsLayout};
use crate::palette::Command;
use crate::sessions::join::{Asked, Served, held_answer, server_answer};
use crate::sessions::{self, Doing, Product, Reading, Running, Way};
use crate::testkit::sessions::Known;
use crate::workspace::float_window_tests::{open, run, settle};
use crate::workspace::plus_door_tests::{right_press, two_tabs};
use crate::workspace::popover_kit::click;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

/// A session of `product` that runs in a folder that is there (so that the pane which opens for it starts in it), began `began` seconds ago, and is `doing` what its agent says.
fn running(product: Product, id: &str, title: &str, began: u64, doing: Option<Doing>) -> Running {
    let now = sessions::wall_now();
    Running {
        product,
        id: id.into(),
        folder: std::env::temp_dir(),
        title: title.into(),
        since: Some(now - Duration::from_secs(began)),
        at: now,
        known: Known::Pid,
        file: None,
        doing,
    }
}

/// The readers of `products` each say what is their own of `list`, at once: the readers there are in a window of the test are these and no others.
fn readers_say(products: &[Product], list: &[Running]) -> readers::Installed {
    readers::install(
        products
            .iter()
            .map(|&product| {
                let theirs = list.iter().filter(|one| one.product == product).cloned().collect();
                (product, Way::Files, readers::Stand::new(Duration::ZERO, Reading::Said(theirs)))
            })
            .collect(),
    )
}

/// `Join a session...` as the window runs it, and the frames after it.
fn ask_to_join(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>) {
    run(cx, handle, view, |ws, window, cx| ws.run_command(Command::JoinSession, window, cx));
}

/// What the palette tells of itself (`Palette::describe`): nothing where none is open.
fn palette_says(cx: &mut TestAppContext, view: &Entity<Workspace>) -> String {
    cx.update(|cx| view.read(cx).palette.as_ref().map(|palette| palette.read(cx).describe(cx)).unwrap_or_default())
}

/// What the pane that has the keyboard says in its note, and whether it says a trouble.
fn said_here(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Option<(String, bool)> {
    cx.update(|cx| {
        let ws = view.read(cx);
        let pane = ws.tabs.get(ws.active)?.focused;
        ws.panes.get(&pane)?.note.as_ref().map(|note| (note.text.clone(), note.bad))
    })
}

/// How many tabs the window has.
fn tabs_open(cx: &mut TestAppContext, view: &Entity<Workspace>) -> usize {
    cx.update(|cx| view.read(cx).tabs.len())
}

/// What the pane that has the keyboard was started with: the line typed into it.
fn typed(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Option<String> {
    cx.update(|cx| {
        let ws = view.read(cx);
        let pane = ws.tabs.get(ws.active)?.focused;
        ws.panes.get(&pane)?.terminal.read(cx).initial_command().map(str::to_string)
    })
}

/// The palette of the commands, as the key of this system opens it (the key is `cmd-shift-p` on a Mac and `ctrl-shift-p` elsewhere, and the window is asked for the palette itself).
fn open_palette(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>) {
    run(cx, handle, view, |ws, window, cx| ws.toggle_palette(window, cx));
}

fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) {
    cx.simulate_keystrokes(handle, keys);
    settle(cx, handle);
}

/// What a list with no session in it says, before an agent that could not be read is named.
const NOTHING: &str = "palette: projects, query \"\", 0 results\n  nothing: No other session is running on this computer\n";

/// What a stand-in door was asked, in order: the card's door and the id of the session.
type Questions = Arc<Mutex<Vec<(Door, String)>>>;

/// A door that answers the line `<word> <id>` for any session, and what it was asked.
fn door_saying(word: &'static str) -> (doors::Stand, Questions) {
    let asked: Questions = Arc::default();
    let record = asked.clone();
    let stand = doors::Stand::new(Duration::ZERO, move |door, row| {
        record.lock().unwrap().push((door, row.id.clone()));
        Asked::Screen(format!("{word} {}", row.id))
    });
    (stand, asked)
}

// ---- the six cases ---------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn case_nothing_runs_the_list_says_so_and_nothing_is_asked_or_opened(cx: &mut TestAppContext) {
    let _readers = readers_say(&[Product::Claude, Product::Codex], &[]);
    let (door, asked) = door_saying("never");
    let _door = doors::install(door.clone());
    let (_guard, handle, view) = open(cx, &[&[1]]);
    ask_to_join(cx, handle, &view);
    assert_eq!(palette_says(cx, &view), NOTHING);
    assert_eq!(said_here(cx, &view), None, "a list with nothing in it is no trouble, and the palette says it, not the pane");
    // A press on a list with no row is not a press on anything.
    press(cx, handle, "enter");
    assert_eq!(tabs_open(cx, &view), 1, "no pane was opened");
    assert_eq!((door.questions(), asked.lock().unwrap().len()), (0, 0), "no door was asked");
}

#[gpui_kit::test]
fn case_one_session_is_one_row_and_its_press_opens_the_agents_screen_on_it_in_a_pane_of_its_own(cx: &mut TestAppContext) {
    // The minutes in a row are counted from this instant, however long the window takes to ask: a test that waits a minute for the others' readers must still read the minutes it made.
    let _noon = crate::testkit::sessions::pin_wall_in_test(crate::testkit::sessions::test_noon());
    let codex = running(Product::Codex, "thread-one", "Fix the loader", 12 * 60, None);
    let _readers = readers_say(&[Product::Claude, Product::Codex], std::slice::from_ref(&codex));
    let (door, asked) = door_saying("codex resume");
    let _door = doors::install(door.clone());
    let (_guard, handle, view) = open(cx, &[&[1]]);
    ask_to_join(cx, handle, &view);
    let name = Product::Codex.name();
    assert_eq!(palette_says(cx, &view), format!("palette: projects, query \"\", 1 result\n  > Fix the loader  [{name} \u{b7} running \u{b7} since 12m]\n"));
    assert_eq!(door.questions(), 0, "a list is made from what the readers say, and no door is asked for it");
    press(cx, handle, "enter");
    assert_eq!(tabs_open(cx, &view), 2, "a pane of its own opened");
    assert_eq!(typed(cx, &view).as_deref(), Some("codex resume thread-one\r"), "the line that the door gave is typed into it, and nothing else");
    assert_eq!(*asked.lock().unwrap(), [(Product::Codex.spec().join, "thread-one".to_string())], "the card's own door was asked, once, about this session");
    assert_eq!(said_here(cx, &view), None, "a screen that opened has nothing to explain");
    // The pane holds the session now, and the list does not offer it again: a second press would be a second screen of the same pane.
    ask_to_join(cx, handle, &view);
    assert_eq!(palette_says(cx, &view), NOTHING);
}

#[gpui_kit::test]
fn case_several_sessions_are_rows_newest_first_and_each_press_is_the_door_of_that_row(cx: &mut TestAppContext) {
    // The minutes in a row are counted from this instant, however long the window takes to ask.
    let _noon = crate::testkit::sessions::pin_wall_in_test(crate::testkit::sessions::test_noon());
    let list = [
        running(Product::Codex, "codex-one", "Fix the loader", 90, None),
        running(Product::Cursor, "cursor-one", "Port the cache", 12 * 60, Some(Doing::Open)),
        running(Product::Claude, "claude-one", "Refactor the parser", 20 * 60, Some(Doing::Waiting)),
        running(Product::Omp, "omp-one", "Tidy the docs", 3 * 3600, None),
    ];
    let _readers = readers_say(&[Product::Claude, Product::Codex, Product::Cursor, Product::Omp], &list);
    let (door, asked) = door_saying("screen of");
    let _door = doors::install(door.clone());
    let (_guard, handle, view) = open(cx, &[&[1]]);
    ask_to_join(cx, handle, &view);
    let (codex, cursor, claude, omp) = (Product::Codex.name(), Product::Cursor.name(), Product::Claude.name(), Product::Omp.name());
    assert_eq!(
        palette_says(cx, &view),
        format!(
            "palette: projects, query \"\", 4 results\n  > Refactor the parser  [{claude} \u{b7} waiting \u{b7} since 20m]\n    Fix the loader  [{codex} \u{b7} running \u{b7} since 1m]\n    Port the cache  [{cursor} \u{b7} running \u{b7} since 12m]\n    Tidy the docs  [{omp} \u{b7} running \u{b7} since 3h]\n"
        ),
        "the session that asks something of the person first and says waiting, then the one that began last first, whichever agent it is"
    );
    // The third row is the one that opens: not the first, and no other.
    press(cx, handle, "down down enter");
    assert_eq!(tabs_open(cx, &view), 2);
    assert_eq!(typed(cx, &view).as_deref(), Some("screen of cursor-one\r"));
    assert_eq!(*asked.lock().unwrap(), [(Product::Cursor.spec().join, "cursor-one".to_string())], "only the door of the row that was pressed was asked");
    // The list is read again at each ask: the session that a pane holds is gone from it, and the rest are there. The row that has no door says why and asks nothing.
    ask_to_join(cx, handle, &view);
    let said = palette_says(cx, &view);
    assert!(said.contains("3 results") && !said.contains("Port the cache"), "{said}");
    press(cx, handle, "enter");
    let Door::Nothing { why } = Product::Claude.spec().join else { panic!("Claude Code has no door") };
    assert_eq!(said_here(cx, &view), Some((format!("{claude} has no second screen: {why}"), true)));
    assert_eq!((tabs_open(cx, &view), door.questions()), (2, 1), "no pane opened, and the door of a card that has none was not asked");
}

#[gpui_kit::test]
fn case_a_session_that_ended_between_the_list_and_the_press_is_said_to_have_ended_and_nothing_opens(cx: &mut TestAppContext) {
    let codex = running(Product::Codex, "thread-gone", "Fix the loader", 600, None);
    let readers = readers_say(&[Product::Claude, Product::Codex], std::slice::from_ref(&codex));
    // What Codex's shared server says of a thread that it no longer holds.
    let door = doors::Stand::new(Duration::ZERO, |_, row| held_answer(row.product, &row.id, Ok(false)));
    let _door = doors::install(door.clone());
    let (_guard, handle, view) = open(cx, &[&[1]]);
    ask_to_join(cx, handle, &view);
    assert!(palette_says(cx, &view).contains("Fix the loader"), "the list was made before it ended");
    press(cx, handle, "enter");
    assert_eq!(said_here(cx, &view), Some(("Fix the loader is not running any more, so there is nothing to join".to_string(), true)));
    assert_eq!((tabs_open(cx, &view), door.questions()), (1, 1), "the door was asked at the press, and no pane opened for a session that is not there: a screen on it would have started another agent");
    // The next ask reads the list again, and it is not there.
    drop(readers);
    let _readers = readers_say(&[Product::Claude, Product::Codex], &[]);
    ask_to_join(cx, handle, &view);
    assert_eq!(palette_says(cx, &view), NOTHING);
}

#[gpui_kit::test]
fn case_an_agent_with_no_door_says_why_in_one_line_and_its_door_is_never_asked(cx: &mut TestAppContext) {
    let omp = running(Product::Omp, "omp-one", "Tidy the docs", 3 * 3600, None);
    let _readers = readers_say(&[Product::Omp], std::slice::from_ref(&omp));
    let (door, asked) = door_saying("never");
    let _door = doors::install(door.clone());
    let (_guard, handle, view) = open(cx, &[&[1]]);
    ask_to_join(cx, handle, &view);
    assert!(palette_says(cx, &view).contains("Tidy the docs"), "an agent that has a reader is listed, whatever its door");
    press(cx, handle, "enter");
    let Door::Nothing { why } = Product::Omp.spec().join else { panic!("omp has no door") };
    let line = format!("{} has no second screen: {why}", Product::Omp.name());
    assert_eq!(said_here(cx, &view), Some((line.clone(), true)));
    assert!(!line.contains('\n'), "one line: {line}");
    assert_eq!((tabs_open(cx, &view), door.questions(), asked.lock().unwrap().len()), (1, 0, 0), "nothing opened, and nothing was asked: the only way to open it is to start another omp on it");
}

#[gpui_kit::test]
fn case_a_door_that_needs_a_password_that_was_not_given_names_the_agent_and_the_variable_and_no_password(cx: &mut TestAppContext) {
    let opencode = running(Product::OpenCode, "ses_open", "Add the cache", 300, None);
    let _readers = readers_say(&[Product::OpenCode], std::slice::from_ref(&opencode));
    // The server was begun with an address and a password; the person has not given the password to Cursio's own environment.
    let given = Arc::new(AtomicBool::new(false));
    let known = given.clone();
    let door = doors::Stand::new(Duration::ZERO, move |door, row| match door {
        Door::Server { attach, password } => {
            let served = Served { address: "http://127.0.0.1:4096".to_string(), password: true };
            server_answer(row.product, &row.id, attach, password, Some(&served), |_| known.load(Ordering::SeqCst))
        }
        other => panic!("OpenCode's own door is a server: {other:?}"),
    });
    let _door = doors::install(door.clone());
    let (_guard, handle, view) = open(cx, &[&[1]]);
    ask_to_join(cx, handle, &view);
    press(cx, handle, "enter");
    let line = format!("{} asks for a password to join: set OPENCODE_SERVER_PASSWORD before Cursio starts, then join again", Product::OpenCode.name());
    assert_eq!(said_here(cx, &view), Some((line.clone(), true)));
    assert!(!line.contains('\n'), "one line: {line}");
    assert_eq!((tabs_open(cx, &view), door.questions()), (1, 1), "no pane opened: a screen without the password would be one that asks for it in a pane of its own");
    // The password is given, and the same press is the screen of the server, for the session that was picked and with no word of the password in it.
    given.store(true, Ordering::SeqCst);
    ask_to_join(cx, handle, &view);
    press(cx, handle, "enter");
    assert_eq!(tabs_open(cx, &view), 2);
    assert_eq!(typed(cx, &view).as_deref(), Some("opencode attach http://127.0.0.1:4096 --session ses_open\r"));
}

// ---- nothing hangs ---------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn a_door_that_does_not_answer_is_given_up_on_and_the_line_says_so(cx: &mut TestAppContext) {
    let codex = running(Product::Codex, "thread-slow", "Fix the loader", 600, None);
    let _readers = readers_say(&[Product::Codex], std::slice::from_ref(&codex));
    let door = doors::Stand::new(Duration::from_secs(3600), |_, row| Asked::Screen(format!("codex resume {}", row.id)));
    let _door = doors::install(door.clone());
    let (_guard, handle, view) = open(cx, &[&[1]]);
    ask_to_join(cx, handle, &view);
    press(cx, handle, "enter");
    let name = Product::Codex.name();
    assert_eq!(said_here(cx, &view), Some((format!("Asking {name} about Fix the loader\u{2026}"), false)), "a door that is slow is waited for, and the line says what is waited for");
    cx.executor().advance_clock(ASK_WITHIN);
    settle(cx, handle);
    assert_eq!(
        said_here(cx, &view),
        Some((format!("{name} did not say whether Fix the loader still runs: it did not answer in time"), true)),
        "after the time that a door is given it is given up on, and the line says that it did not answer"
    );
    assert_eq!(tabs_open(cx, &view), 1, "no pane opened");
    assert!(view.read_with(cx, |ws, _| ws.files.card.join.pressing.is_none()), "nothing is still waiting");
}

#[gpui_kit::test]
fn a_reader_that_does_not_answer_is_left_out_and_the_list_says_which(cx: &mut TestAppContext) {
    let claude = running(Product::Claude, "claude-one", "Refactor the parser", 20 * 60, Some(Doing::Waiting));
    let _readers = readers::install(vec![
        (Product::Claude, Way::Files, readers::Stand::new(Duration::ZERO, Reading::Said(vec![claude]))),
        (Product::Codex, Way::Files, readers::Stand::new(Duration::from_secs(3600), Reading::Said(Vec::new()))),
    ]);
    let (_guard, handle, view) = open(cx, &[&[1]]);
    ask_to_join(cx, handle, &view);
    // The list is not held back for ever by the agent that is slow: it is told that the readers are asked, and the list waits for them for a time.
    settle(cx, handle);
    assert_eq!(said_here(cx, &view), Some(("Reading what runs\u{2026}".to_string(), false)));
    assert_eq!(palette_says(cx, &view), "", "no list yet");
    cx.executor().advance_clock(READ_WITHIN);
    settle(cx, handle);
    let said = palette_says(cx, &view);
    assert!(said.contains("1 result") && said.contains("Refactor the parser"), "the agent that answered is listed: {said}");
    assert_eq!(said_here(cx, &view), Some(("What runs in Codex could not be read.".to_string(), true)), "a list that left an agent out says so: it is not the whole of what runs");
    assert!(view.read_with(cx, |ws, _| ws.files.card.join.reading.is_none()), "nothing is still reading");
}

#[gpui_kit::test]
fn a_list_with_nothing_in_it_and_an_agent_that_could_not_be_read_does_not_look_like_a_list_with_nothing_to_leave_out(cx: &mut TestAppContext) {
    let _readers = readers::install(vec![
        (Product::Claude, Way::Files, readers::Stand::new(Duration::ZERO, Reading::Said(Vec::new()))),
        (Product::Codex, Way::Files, readers::Stand::new(Duration::ZERO, Reading::Unreadable("permission denied".to_string()))),
    ]);
    let (_guard, handle, view) = open(cx, &[&[1]]);
    ask_to_join(cx, handle, &view);
    assert_eq!(
        palette_says(cx, &view),
        "palette: projects, query \"\", 0 results\n  nothing: No other session is running on this computer. What runs in Codex could not be read.\n"
    );
}

#[gpui_kit::test]
fn a_second_ask_while_the_readers_are_asked_is_not_a_second_question(cx: &mut TestAppContext) {
    let claude = readers::Stand::new(Duration::from_secs(2), Reading::Said(Vec::new()));
    let _readers = readers::install(vec![(Product::Claude, Way::Files, claude.clone())]);
    let (_guard, handle, view) = open(cx, &[&[1]]);
    ask_to_join(cx, handle, &view);
    ask_to_join(cx, handle, &view);
    assert_eq!(palette_says(cx, &view), "", "no list while the readers are out");
    cx.executor().advance_clock(Duration::from_secs(3));
    settle(cx, handle);
    assert_eq!(palette_says(cx, &view), NOTHING);
    assert_eq!(claude.questions(), 1, "the readers were asked once: a second ask while they are out has the first one's list");
}

#[gpui_kit::test]
fn a_session_that_a_pane_took_up_since_the_list_was_made_is_brought_forward_and_no_door_is_asked(cx: &mut TestAppContext) {
    let codex = running(Product::Codex, "thread-held", "Fix the loader", 600, None);
    let _readers = readers_say(&[Product::Codex], std::slice::from_ref(&codex));
    let (door, _asked) = door_saying("never");
    let _door = doors::install(door.clone());
    let (_guard, handle, view) = open(cx, &[&[1], &[2]]);
    ask_to_join(cx, handle, &view);
    assert!(palette_says(cx, &view).contains("Fix the loader"));
    // While the list is open, the pane of the second tab goes to the session: its agent said which one it is in.
    run(cx, handle, &view, |ws, _, cx| ws.pane_resumes(2, "thread-held", cx));
    assert!(palette_says(cx, &view).contains("Fix the loader"), "the list is still there");
    assert_eq!(view.read_with(cx, |ws, _| ws.active), 0, "the first tab is in front");
    press(cx, handle, "enter");
    assert_eq!(door.questions(), 0, "a session that a pane holds is not asked about: two programs in one session make each other wait");
    assert_eq!(tabs_open(cx, &view), 2, "no pane was opened for it");
    assert_eq!(view.read_with(cx, |ws, _| (ws.active, ws.tabs[ws.active].focused)), (1, 2), "the pane that holds it is brought to the front");
}

// ---- where it stands -------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn the_line_is_in_the_palette_and_a_press_on_it_opens_the_list(cx: &mut TestAppContext) {
    let codex = running(Product::Codex, "thread-one", "Fix the loader", 600, None);
    let _readers = readers_say(&[Product::Codex], std::slice::from_ref(&codex));
    let (_guard, handle, view) = open(cx, &[&[1]]);
    open_palette(cx, handle, &view);
    press(cx, handle, "j o i n space a space s e s s i o n");
    let said = palette_says(cx, &view);
    assert!(said.contains("  > Join a session\u{2026}"), "the line is the first the words find: {said}");
    press(cx, handle, "enter");
    let said = palette_says(cx, &view);
    assert!(said.contains(&format!("> Fix the loader  [{} \u{b7} running \u{b7} since 10m]", Product::Codex.name())), "the list of sessions is what opened: {said}");
}

#[gpui_kit::test]
fn the_line_is_in_the_menu_of_the_plus_and_a_press_on_it_opens_the_list(cx: &mut TestAppContext) {
    let codex = running(Product::Codex, "thread-one", "Fix the loader", 600, None);
    let _readers = readers_say(&[Product::Codex], std::slice::from_ref(&codex));
    let (_guard, handle, view) = two_tabs(cx, TabsLayout::Horizontal, NewTabOpens::Thread);
    right_press(cx, handle, "new-tab");
    click(cx, handle, "closed-menu", "closed-menu-join");
    settle(cx, handle);
    assert!(view.read_with(cx, |ws, _| ws.sidebar.menu.is_none()), "the menu is gone");
    let said = palette_says(cx, &view);
    assert!(said.contains("> Fix the loader"), "the list of sessions is what opened: {said}");
    assert_eq!(tabs_open(cx, &view), 2, "the press opened no tab: a tab opens for a row that is pressed");
}

#[gpui_kit::test]
fn a_window_on_another_computer_lists_the_line_quiet_and_says_where_the_sessions_are_joined(cx: &mut TestAppContext) {
    let _readers = readers_say(&[Product::Codex], &[]);
    let (_guard, handle, view) = open(cx, &[&[1]]);
    view.update(cx, |ws, _| ws.machine = Some("devbox".to_string()));
    open_palette(cx, handle, &view);
    press(cx, handle, "j o i n space a space s e s s i o n");
    let said = palette_says(cx, &view);
    assert!(said.starts_with("palette: everything"), "the palette of the commands is open: {said}");
    // MENDED to the new fact: the command was left out where the sessions are another computer's, so the words that name it found nothing; its row stays, quiet (`Command::this_macs_own`).
    let row = cx.update(|cx| view.read(cx).palette_entries(cx)).into_iter().find(|entry| entry.choice == crate::palette::Choice::Command(Command::JoinSession));
    assert!(row.is_some_and(|row| row.show == crate::palette::Show::Off), "the command is listed, quiet, where the sessions are another computer's");
    press(cx, handle, "escape");
    // The press of that row is the command run: it says where they are joined, in its own words, and reads nothing.
    run(cx, handle, &view, |ws, window, cx| ws.run_command(Command::JoinSession, window, cx));
    assert_eq!(
        said_here(cx, &view),
        Some(("This window is on devbox: the sessions that run there are joined from the Cursio on it".to_string(), true)),
        "pressed, it says where they are joined, and nothing is read"
    );
    assert_eq!(palette_says(cx, &view), "");
}
