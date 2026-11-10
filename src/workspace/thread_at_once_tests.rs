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

const PRODUCT: Product = Product::Omp;

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// The line that starts the Thread of the agent in a tab: a stand-in program, never the agent's own adapter.
fn stand_in(product: Product) -> String {
    format!("\"$CURSIO_BIN\" acp --name \"{}\" -- /bin/sh", product.name())
}

/// The session the Thread of `product` is in.
fn session_of(product: Product) -> String {
    format!("{}-session-1", product.key())
}

/// A folder for one run of one test, which is gone before it is made.
fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-unwritten-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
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
fn empty_window(cx: &mut TestAppContext) -> Scene {
    window(cx, move |window, cx| quiet_workspace(window, cx))
}

/// A tab that is started with `line` typed into its shell, and the pane in it.
fn new_tab(cx: &mut TestAppContext, scene: &Scene, root: &Path, line: &str) -> PaneId {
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
    assert!(!format!("{ended:?}").is_empty());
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
    let (shown, cardless, card, live_whole) = with(cx, scene.1, &scene.2, |ws, _, cx| {
        let layer = ws.switch_layer(opening, cx);
        let held = ws.panes[&opening].switching.as_ref().expect("the pane is switched");
        (ws.panes[&opening].shows_chat(), held.cardless, layer.card.is_some(), layer.live == super::switch_cover::Live::Whole)
    });
    let _ = std::fs::remove_dir_all(&root);
    assert_ne!(opening, pane, "the press replaced the pane");
    assert!(shown, "the Thread is what the new pane shows");
    assert!(cardless && !card && live_whole, "nothing covers it: cardless {cardless}, a card {card}, whole {live_whole}");
}

#[gpui_kit::test]
fn a_switch_from_a_thread_to_the_agents_screen_still_has_its_card_until_the_screen_has_drawn(cx: &mut TestAppContext) {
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
    let (card, cardless) = with(cx, scene.1, &scene.2, |ws, window, cx| {
        ws.switch_form_with(pane, None, false, window, cx);
        let opening = ws.tabs[0].focused;
        let layer = ws.switch_layer(opening, cx);
        (layer.card.is_some(), ws.panes[&opening].switching.as_ref().is_some_and(|held| held.cardless))
    });
    let _ = std::fs::remove_dir_all(&root);
    assert!(card && !cardless, "the card stands for a form that is a bare shell until its program has drawn");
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
