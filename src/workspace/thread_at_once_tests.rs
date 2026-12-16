//! A pane that is started with the line of a Thread is a Thread at its first frame (`thread_at_once`), and a switch to a Thread has no card.
//!
//! A window of GPUI's test platform holds a workspace whose session is a closed stand-in: nothing is spawned, and what the program says is said by
//! the test. The state that is looked at is the one the first frame is drawn from: the code that made the pane has run and the executor has not.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use crate::chat;
use crate::sessions::Product;
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
use gpui_kit::{AnyWindowHandle, TestAppContext};
pub(super) use crate::testkit::steps::with;

const PRODUCT: Product = Product::Omp;

/// This Mac, as the words that a Thread leaves name a computer (`Workspace::machine` is none for it).
pub(super) const HERE: &str = "";

pub(super) type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// The line that starts the Thread of the agent in a tab: a stand-in program, never the agent's own adapter.
fn stand_in(product: Product) -> String {
    format!("\"$CURSIO_BIN\" acp --name \"{}\" -- /bin/sh", product.name())
}

/// The session the Thread of `product` is in.
fn session_of(product: Product) -> String {
    format!("{}-session-1", product.key())
}

/// A folder for one run of one test, which is gone before it is made.
pub(super) fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-unwritten-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// The program `program` is in front in the pane and has taken the whole screen, as an agent's own screen does, in the folder it was in.
fn screen_is_up(ws: &Workspace, pane: PaneId, program: &str, root: &Path, cx: &mut Context<Workspace>) {
    ws.panes[&pane].terminal.update(cx, |terminal, cx| {
        terminal.process_is(program, cx);
        terminal.cwd = Some(root.to_path_buf());
        let mut term = terminal.term.lock();
        Processor::<StdSyncHandler>::new().advance(&mut *term, b"\x1b[?1049h\x1b[2J\x1b[H");
    });
}

/// A window with no tab yet.
pub(super) fn empty_window(cx: &mut TestAppContext) -> Scene {
    window(cx, quiet_workspace)
}

/// A tab that is started with `line` typed into its shell, and the pane in it.
pub(super) fn new_tab(cx: &mut TestAppContext, scene: &Scene, root: &Path, line: &str) -> PaneId {
    let (root, line) = (root.to_path_buf(), line.to_string());
    with(cx, scene.1, &scene.2, move |ws, window, cx| {
        ws.open_tab(Some(root), Some(line), window, cx);
        ws.tabs.last().expect("the tab that was opened").focused
    })
}

/// What the pane is made of at the first frame: whether a Thread is shown, who it is with, whether it is ready, where it works and what a person
/// who writes in its field is told.
#[derive(Debug, PartialEq, Eq)]
struct First {
    shows_thread: bool,
    who: String,
    ready: bool,
    waits_for_the_agent: bool,
    folder: String,
}

fn first_frame(cx: &mut TestAppContext, scene: &Scene, pane: PaneId) -> First {
    with(cx, scene.1, &scene.2, move |ws, _, cx| {
        let pane = &ws.panes[&pane];
        let terminal = pane.terminal.read(cx);
        let log = terminal.chat();
        First {
            shows_thread: pane.shows_chat(),
            who: log.map(|log| log.who.clone()).unwrap_or_default(),
            ready: log.is_some_and(|log| log.ready),
            waits_for_the_agent: log.is_some_and(crate::chat_states::takes_words_while_starting),
            folder: log.map(|log| log.cwd.clone()).unwrap_or_default(),
        }
    })
}

#[gpui_kit::test]
fn a_tab_that_starts_a_thread_is_a_thread_at_its_first_frame_with_the_agent_not_ready(cx: &mut TestAppContext) {
    let root = folder("at-once-new");
    let scene = empty_window(cx);
    let pane = new_tab(cx, &scene, &root, &format!("{}\r", stand_in(PRODUCT)));
    let first = first_frame(cx, &scene, pane);
    let _ = std::fs::remove_dir_all(&root);
    assert!(first.shows_thread, "the pane is a Thread, not a bare shell with the line echoed across it: {first:?}");
    assert_eq!((first.who.as_str(), first.ready), (PRODUCT.name(), false), "{first:?}");
    assert!(first.waits_for_the_agent, "what is written in its field waits for the agent and is not lost: {first:?}");
    assert!(first.folder.contains("cursio-unwritten-at-once-new"), "it says where it works: {first:?}");
}

#[gpui_kit::test]
fn a_line_that_is_no_thread_is_a_shell_as_it_was(cx: &mut TestAppContext) {
    let root = folder("at-once-shell");
    let scene = empty_window(cx);
    let pane = new_tab(cx, &scene, &root, "ls -la\r");
    let first = first_frame(cx, &scene, pane);
    let _ = std::fs::remove_dir_all(&root);
    assert!(!first.shows_thread && first.who.is_empty(), "a program in a shell is no Thread: {first:?}");
}

#[gpui_kit::test]
fn what_the_program_says_after_goes_into_the_thread_that_was_there_and_none_of_it_is_made_twice(cx: &mut TestAppContext) {
    let root = folder("at-once-hears");
    let scene = empty_window(cx);
    let pane = new_tab(cx, &scene, &root, &format!("{}\r", stand_in(PRODUCT)));
    let told = [
        chat::Event::Reset,
        chat::Event::Hello { who: PRODUCT.name().into(), cwd: "~".into(), ready: false, session: None },
        chat::Event::Hello { who: PRODUCT.name().into(), cwd: "~".into(), ready: true, session: Some("s-1".into()) },
        chat::Event::User { text: "hello".into(), queued: false, files: Vec::new() },
        chat::Event::Said { text: "hi".into(), fresh: true },
    ];
    let (rows, ready, shows_thread) = with(cx, scene.1, &scene.2, |ws, _, cx| {
        ws.panes[&pane].terminal.update(cx, |terminal, cx| terminal.hears(&told, cx));
        let pane = &ws.panes[&pane];
        let log = pane.terminal.read(cx).chat().expect("the Thread is there");
        (log.items.len(), log.ready, pane.shows_chat())
    });
    let _ = std::fs::remove_dir_all(&root);
    assert!(shows_thread && ready, "the agent came up in the Thread that was there");
    assert_eq!(rows, 2, "the rows are the ones that were said, and no row was made for the beginning");
}

#[gpui_kit::test]
fn a_program_that_never_starts_is_told_as_a_thread_that_did_not_open(cx: &mut TestAppContext) {
    let root = folder("at-once-fails");
    let scene = empty_window(cx);
    let pane = new_tab(cx, &scene, &root, &format!("{}\r", stand_in(PRODUCT)));
    let ended = with(cx, scene.1, &scene.2, |ws, _, cx| {
        ws.panes[&pane].terminal.update(cx, |terminal, cx| {
            // The shell says that the command that was typed is over, and nothing of a conversation was ever told.
            terminal.process_is("cursio", cx);
            terminal.process_is("zsh", cx);
        });
        ws.panes[&pane].terminal.read(cx).ended()
    });
    let _ = std::fs::remove_dir_all(&root);
    let ended = ended.expect("the Thread says that it ended");
    // Nothing of a conversation was told and the shell gave no code, so there is none to show; and nobody waited for a start that took too long.
    assert_eq!(ended.code, None, "the shell said no code and the program said nothing");
    assert_ne!(ended.why, crate::chat_states::Why::TimedOut, "nobody waited for a start that took too long");
}

/// A window with one tab and one pane, `pane`, that is the agent's own screen: the program is in front and has taken the screen.
fn screen_window(cx: &mut TestAppContext, pane: PaneId, root: &Path) -> Scene {
    let root = root.to_path_buf();
    window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.agents.push(crate::config::AgentConfig { name: PRODUCT.name().to_string(), command: stand_in(PRODUCT) });
        tab_of(&mut ws, &[pane], "work", window, cx);
        ws.active = 0;
        screen_is_up(&ws, pane, PRODUCT.key(), &root, cx);
        ws.panes[&pane].terminal.update(cx, |terminal, _| terminal.resumes(session_of(PRODUCT)));
        ws
    })
}

#[gpui_kit::test]
fn a_switch_from_the_agents_screen_to_a_thread_shows_the_thread_at_once_and_draws_no_card(cx: &mut TestAppContext) {
    let root = folder("at-once-switch");
    let pane = 61;
    let scene = screen_window(cx, pane, &root);
    let opening = with(cx, scene.1, &scene.2, |ws, window, cx| {
        ws.switch_form_with(pane, None, false, window, cx);
        ws.tabs[0].focused
    });
    // The Thread is made one turn of the window's effects after the pane is: the press is over by then, and the next frame has it.
    let (shown, cardless, card, live_whole, report) = with(cx, scene.1, &scene.2, |ws, _, cx| {
        let layer = ws.switch_layer(opening, cx);
        let held = ws.panes[&opening].switching.as_ref().expect("the pane is switched");
        (ws.panes[&opening].shows_chat(), held.cardless, layer.card.is_some(), layer.live == super::switch_cover::Live::Whole, ws.switching_report(opening, cx))
    });
    let _ = std::fs::remove_dir_all(&root);
    assert_ne!(opening, pane, "the press replaced the pane");
    assert!(shown, "the Thread is what the new pane shows");
    assert!(cardless && !card && live_whole, "nothing covers it: cardless {cardless}, a card {card}, whole {live_whole}");
    let report = report.expect("a switched pane has a report");
    assert!(report.contains("switching to chat") && report.ends_with(", no card"), "what a script reads says that no card is drawn: {report}");
}

#[gpui_kit::test]
fn a_switch_from_a_thread_to_the_agents_screen_says_its_wait_in_the_head_until_the_screen_has_drawn(cx: &mut TestAppContext) {
    let root = folder("at-once-to-screen");
    let pane = 62;
    let scene = window(cx, {
        let root = root.clone();
        move |window, cx| {
            let mut ws = quiet_workspace(window, cx);
            ws.config.agents.push(crate::config::AgentConfig { name: PRODUCT.name().to_string(), command: stand_in(PRODUCT) });
            tab_of(&mut ws, &[pane], "work", window, cx);
            ws.active = 0;
            ws.panes[&pane].terminal.update(cx, |terminal, cx| {
                terminal.started_as(&stand_in(PRODUCT));
                terminal.cwd = Some(root.clone());
                let told = [
                    chat::Event::Reset,
                    chat::Event::Hello { who: PRODUCT.name().into(), cwd: root.to_string_lossy().into_owned(), ready: true, session: Some(session_of(PRODUCT)) },
                ];
                terminal.hears(&told, cx);
            });
            ws
        }
    });
    // The wait of this form is said, and was a card laid over the pane until design45: it is the words in the head of the pane now (`switch_wait_tests`), and still nothing that a Thread that opens at once has.
    let (card, cardless, said) = with(cx, scene.1, &scene.2, |ws, window, cx| {
        ws.switch_form_with(pane, None, false, window, cx);
        let opening = ws.tabs[0].focused;
        let layer = ws.switch_layer(opening, cx);
        (layer.card.is_some(), ws.panes[&opening].switching.as_ref().is_some_and(|held| held.cardless), ws.switch_wait(opening, cx).is_some())
    });
    let _ = std::fs::remove_dir_all(&root);
    assert!(!card && !cardless && said, "the head says the wait for a form that is a bare shell until its program has drawn, and nothing is laid over the pane (card {card}, cardless {cardless}, said {said})");
}
#[gpui_kit::test]
fn a_switch_that_drew_no_card_stays_on_its_way_for_the_time_of_a_double_click(cx: &mut TestAppContext) {
    let root = folder("at-once-hold");
    let pane = 63;
    let scene = screen_window(cx, pane, &root);
    let opening = with(cx, scene.1, &scene.2, |ws, window, cx| {
        ws.switch_form_with(pane, None, false, window, cx);
        ws.tabs[0].focused
    });
    // Only the time is asked: the pane has let go of the name and the tile it wore, and the press was this long ago.
    let looked_at = |cx: &mut TestAppContext, ago: Duration| {
        with(cx, scene.1, &scene.2, |ws, _, cx| {
            let held = ws.panes.get_mut(&opening).and_then(|pane| pane.switching.as_mut()).expect("the pane is switched");
            held.wearing = false;
            held.since = Instant::now() - ago;
            let watching = ws.watch_switch(opening, cx);
            (watching, ws.flight_of(opening, cx).is_some())
        })
    };
    let at_300 = looked_at(cx, Duration::from_millis(300));
    let at_900 = looked_at(cx, Duration::from_millis(900));
    let _ = std::fs::remove_dir_all(&root);
    assert_eq!(at_300, (true, true), "the second click of a double click still finds a switch on its way, and is not an answer");
    assert_eq!(at_900, (false, false), "a press after that is a press of its own");
}

#[gpui_kit::test]
fn the_switch_of_the_head_stays_while_a_thread_that_drew_no_card_is_on_its_way_where_there_is_no_way_back(cx: &mut TestAppContext) {
    let root = folder("at-once-icon");
    let pane = 65;
    let scene = screen_window(cx, pane, &root);
    let opening = with(cx, scene.1, &scene.2, |ws, window, cx| {
        ws.switch_form_with(pane, None, false, window, cx);
        ws.tabs[0].focused
    });
    // The pane has let go of the name and the tile it wore (a Thread says whose it is from its first frame) and has no form to go back to.
    let (on_its_way, dimmed) = with(cx, scene.1, &scene.2, |ws, _, cx| {
        let held = ws.panes.get_mut(&opening).and_then(|pane| pane.switching.as_mut()).expect("the pane is switched");
        held.wearing = false;
        held.back = None;
        held.since = Instant::now() - Duration::from_millis(300);
        let flight = ws.flight_of(opening, cx);
        (flight.is_some(), flight.is_some_and(|flight| flight.dims_the_switch()))
    });
    cx.run_until_parked();
    let spots = super::popover_kit::spots(cx, scene.1, "pane-");
    let _ = std::fs::remove_dir_all(&root);
    assert!(on_its_way && dimmed, "the switch is on its way and nothing can be gone back to: {on_its_way} {dimmed}");
    assert!(
        spots.contains_key(&format!("pane-term-{opening}")),
        "the control that goes to the Terminal does not leave the head for the time the Thread is on its way: {:?}",
        spots.keys().collect::<Vec<_>>()
    );
}

#[gpui_kit::test]
fn a_thread_that_goes_back_to_a_session_and_ends_before_its_first_word_is_one_that_stopped(cx: &mut TestAppContext) {
    let root = folder("at-once-resume-fails");
    let scene = empty_window(cx);
    let line = format!("\"$CURSIO_BIN\" acp --name \"{}\" --resume s-1 -- /bin/sh\r", PRODUCT.name());
    let pane = new_tab(cx, &scene, &root, &line);
    let (session, did_not_open, ended) = with(cx, scene.1, &scene.2, |ws, _, cx| {
        ws.panes[&pane].terminal.update(cx, |terminal, cx| {
            terminal.process_is("cursio", cx);
            terminal.process_is("zsh", cx);
        });
        let terminal = ws.panes[&pane].terminal.read(cx);
        let log = terminal.chat().expect("the Thread is there");
        (log.session.clone(), crate::chat_states::did_not_open(log), terminal.ended().is_some())
    });
    let _ = std::fs::remove_dir_all(&root);
    assert_eq!(session, None, "the session is the program's to say: nothing it did not say is known of it");
    assert!(ended && !did_not_open, "a Thread that never spoke is told as it always was, as one that stopped");
}

#[gpui_kit::test]
fn the_note_of_a_switch_that_a_new_thread_was_given_is_known_to_a_switch_that_comes_at_once(cx: &mut TestAppContext) {
    let root = folder("at-once-seam");
    let scene = empty_window(cx);
    let note = "Continued with Claude Code \u{b7} Summary";
    let line = format!("{}\r", stand_in(PRODUCT));
    let pane = with(cx, scene.1, &scene.2, |ws, window, cx| {
        ws.open_tab(Some(root.clone()), Some(line), window, cx);
        let pane = ws.tabs.last().expect("the tab that was opened").focused;
        // As every door that gives it does: in the update that makes the pane, before the Thread is made.
        ws.panes[&pane].terminal.update(cx, |terminal, _| terminal.pending_seam = Some(note.to_string()));
        pane
    });
    let known = with(cx, scene.1, &scene.2, |ws, _, cx| {
        let terminal = ws.panes[&pane].terminal.read(cx);
        (terminal.pending_seam.is_none(), terminal.chat().is_some(), carry_on::seam_of_terminal(terminal))
    });
    let _ = std::fs::remove_dir_all(&root);
    assert_eq!((known.0, known.1), (true, true), "the Thread has taken the note into its own log");
    assert_eq!(known.2.as_deref(), Some(note), "and a switch that comes before the pointer is told finds it there");
}

#[gpui_kit::test]
fn the_wait_of_a_thread_whose_last_rows_are_being_read_is_held_back_until_they_are_there_or_the_hold_is_over(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let root = folder("at-once-hold-wait");
    let pane = 64;
    let scene = screen_window(cx, pane, &root);
    let opening = with(cx, scene.1, &scene.2, |ws, window, cx| {
        ws.switch_form_with(pane, None, false, window, cx);
        ws.tabs[0].focused
    });
    let pending = |cx: &mut TestAppContext| with(cx, scene.1, &scene.2, |ws, _, cx| ws.panes[&opening].terminal.read(cx).preview_pending());
    let at_once = pending(cx);
    crate::widgets::advance_clock(crate::terminal::PREVIEW_HOLD - Duration::from_millis(1));
    let just_before = pending(cx);
    crate::widgets::advance_clock(Duration::from_millis(1));
    let when_over = pending(cx);
    // The rows come (or the file has none) inside the hold: nothing is held back after that.
    with(cx, scene.1, &scene.2, |ws, _, cx| ws.panes[&opening].terminal.update(cx, |terminal, _| terminal.expect_preview()));
    let asked_again = pending(cx);
    with(cx, scene.1, &scene.2, |ws, _, cx| ws.panes[&opening].terminal.update(cx, |terminal, cx| terminal.show_preview(Vec::new(), cx)));
    let found_none = pending(cx);
    let _ = std::fs::remove_dir_all(&root);
    assert!(at_once, "the rows of the session are being read, and the card of the wait is not drawn for it");
    assert!(just_before, "it is held back for the whole of the hold");
    assert!(!when_over, "and no longer: a read that is slow shows the wait as it always did");
    assert!(asked_again && !found_none, "an answer, with rows or with none, ends the hold at once");
}

fn user(text: &str) -> chat::Item {
    chat::Item::User { text: text.into(), queued: false, files: Vec::new() }
}

#[test]
fn the_words_of_a_thread_are_what_the_person_asked_and_the_agent_said_and_nothing_else_the_last_eight_exchanges_of_them() {
    let mut items = Vec::new();
    for ix in 0..10 {
        items.push(user(&format!("question {ix}")));
        items.push(chat::Item::Thought(format!("thinking {ix}")));
        items.push(chat::Item::Said(format!("answer {ix}")));
        items.push(chat::Item::Footer { how: chat::How::Fine, words: "done".into(), secs: 1 });
    }
    items.push(user("   "));
    items.push(chat::Item::User { text: "asked while it worked".into(), queued: true, files: Vec::new() });
    let rows = super::thread_at_once::words_of(&items);
    assert_eq!(rows.len(), 16, "eight exchanges of a question and an answer each, no thought, no footer, no empty message, none that waits for the turn");
    assert_eq!((rows[0].user, rows[0].text.as_str()), (true, "question 2"), "the oldest of the last eight begins with the person's words");
    assert_eq!((rows[15].user, rows[15].text.as_str()), (false, "answer 9"));
    assert!(rows.iter().all(|row| row.at.is_none()), "no time is made up for them");
    assert!(super::thread_at_once::words_of(&[chat::Item::Said("an answer with no question".into())]).is_empty(), "nothing is shown that begins with an answer");
}

#[test]
fn the_words_that_a_thread_left_are_taken_once_and_the_last_few_are_kept() {
    use super::thread_at_once::{keep_words, take_words};
    let rows = |text: &str| vec![chat::PreviewRow { user: true, text: text.into(), at: None }];
    // Mended to the new key (a computer, a session and the pane that the Thread is in): each Thread below is one pane, and every claim of the test is as it was.
    keep_words(HERE, "left-a", 1, rows("first"));
    keep_words(HERE, "left-a", 1, rows("second"));
    assert_eq!(take_words(HERE, "left-a", 1).map(|rows| rows[0].text.clone()).as_deref(), Some("second"), "a Thread that comes back to the session takes the latest");
    assert!(take_words(HERE, "left-a", 1).is_none(), "and it is gone once taken");
    keep_words(HERE, "left-b", 2, rows("kept"));
    keep_words(HERE, "left-b", 2, Vec::new());
    assert!(take_words(HERE, "left-b", 2).is_none(), "a Thread that left nothing lets go of what an earlier trip kept");
    for ix in 0..10 {
        keep_words(HERE, &format!("left-many-{ix}"), 100 + ix, rows("x"));
    }
    assert!(take_words(HERE, "left-many-0", 100).is_none() && take_words(HERE, "left-many-1", 101).is_none(), "only the last eight are kept");
    assert!(take_words(HERE, "left-many-2", 102).is_some() && take_words(HERE, "left-many-9", 109).is_some());
    for ix in 3..9 {
        let _ = take_words(HERE, &format!("left-many-{ix}"), 100 + ix);
    }
}

#[gpui_kit::test]
fn a_thread_of_an_agent_whose_files_are_not_read_shows_what_was_said_in_the_thread_that_left_and_one_whose_files_are_read_leaves_it_to_the_file(cx: &mut TestAppContext) {
    use super::thread_at_once::keep_words;
    let root = folder("at-once-left");
    let scene = empty_window(cx);
    let rows = vec![
        chat::PreviewRow { user: true, text: "What changed?".into(), at: None },
        chat::PreviewRow { user: false, text: "Two files.".into(), at: None },
    ];
    // MENDED to the new fact (fix471, his A986b): OpenCode's card reads its database now, where there is one and a `sqlite3`, so on such a computer it is no longer the agent "whose files
    // are not read" and its Thread is held back for the read (`thread_at_once_tail_tests`); Cursor Agent, whose record Cursio does not read, is that agent on every one. The point of the test stands.
    let kept = Product::Cursor;
    // Left by Threads that no pane of this window is (the numbers are none that it hands out): the Threads that go back to their sessions take them as what the session was left with.
    let (cursor_left, omp_left) = (PaneId::MAX, PaneId::MAX - 1);
    keep_words(HERE, "cur-session-9", cursor_left, rows.clone());
    keep_words(HERE, "omp-session-9", omp_left, rows);
    let line = |name: &str, session: &str| format!("\"$CURSIO_BIN\" acp --name \"{name}\" --resume {session} -- /bin/sh\r");
    let cursor = new_tab(cx, &scene, &root, &line(kept.name(), "cur-session-9"));
    let omp = new_tab(cx, &scene, &root, &line("omp", "omp-session-9"));
    let (said, from_file, left) = with(cx, scene.1, &scene.2, |ws, _, cx| {
        let says = |pane: PaneId| {
            let log = ws.panes[&pane].terminal.read(cx).chat().expect("the Thread is there");
            (log.previewing(), log.items.len(), log.preview_is_old())
        };
        (says(cursor), says(omp), (super::thread_at_once::take_words(HERE, "cur-session-9", cursor_left), super::thread_at_once::take_words(HERE, "omp-session-9", omp_left)))
    });
    let _ = std::fs::remove_dir_all(&root);
    assert_eq!(said, (true, 2, true), "the Thread of an agent whose files are not read has the rows that were left, as the rows of its preview, and they are old words");
    assert!(!from_file.0, "an agent whose files are read has its file's rows, which are read while the shell starts, and not these");
    assert_eq!(left, (None, None), "each Thread took what was kept for its session, so none is left for another");
}

#[gpui_kit::test]
fn a_switch_from_a_thread_to_the_agents_screen_keeps_what_was_said_in_it_for_the_thread_that_comes_back(cx: &mut TestAppContext) {
    let root = folder("at-once-keeps");
    let pane = 65;
    let session = session_of(PRODUCT);
    let scene = window(cx, {
        let (root, session) = (root.clone(), session.clone());
        move |window, cx| {
            let mut ws = quiet_workspace(window, cx);
            ws.config.agents.push(crate::config::AgentConfig { name: PRODUCT.name().to_string(), command: stand_in(PRODUCT) });
            tab_of(&mut ws, &[pane], "work", window, cx);
            ws.active = 0;
            ws.panes[&pane].terminal.update(cx, |terminal, cx| {
                terminal.started_as(&stand_in(PRODUCT));
                terminal.cwd = Some(root.clone());
                let told = [
                    chat::Event::Reset,
                    chat::Event::Hello { who: PRODUCT.name().into(), cwd: root.to_string_lossy().into_owned(), ready: true, session: Some(session) },
                    chat::Event::User { text: "How do I list the files?".into(), queued: false, files: Vec::new() },
                    chat::Event::Said { text: "Use ls -la.".into(), fresh: true },
                ];
                terminal.hears(&told, cx);
            });
            ws
        }
    });
    let screen = with(cx, scene.1, &scene.2, |ws, window, cx| {
        ws.switch_form_with(pane, None, false, window, cx);
        ws.tabs[0].focused
    });
    let kept = super::thread_at_once::take_words(HERE, &session, screen);
    let _ = std::fs::remove_dir_all(&root);
    let kept = kept.expect("what was said in the Thread is kept with its session");
    let said: Vec<(bool, &str)> = kept.iter().map(|row| (row.user, row.text.as_str())).collect();
    assert_eq!(said, [(true, "How do I list the files?"), (false, "Use ls -la.")]);
}

#[gpui_kit::test]
fn a_thread_whose_line_says_resume_waits_for_its_session_from_the_first_frame_and_a_new_one_does_not(cx: &mut TestAppContext) {
    // The Thread that is shown at once has said nothing yet, so its log has no session: the room is the wait for the session all the same where
    // the line goes back to one, so that the field stands at the foot from the first frame and does not go there from the middle when the
    // program's own first word comes. A Thread with no session to go back to is the empty room, which keeps its field in the middle.
    let root = folder("at-once-line-resumes");
    let scene = empty_window(cx);
    let back = new_tab(cx, &scene, &root, &format!("\"$CURSIO_BIN\" acp --name \"{}\" --resume s-1 -- /bin/sh\r", PRODUCT.name()));
    let fresh = new_tab(cx, &scene, &root, &format!("{}\r", stand_in(PRODUCT)));
    let states = with(cx, scene.1, &scene.2, move |ws, _, cx| {
        [back, fresh].map(|pane| ws.panes[&pane].chat.as_ref().map(|view| view.read(cx).state_line(cx)).unwrap_or_default())
    });
    let _ = std::fs::remove_dir_all(&root);
    assert!(states[0].starts_with("loading"), "the Thread that goes back to a session waits for it at its first frame: {states:?}");
    assert!(!states[1].starts_with("loading"), "a Thread with no session to go back to is not in that wait: {states:?}");
}
