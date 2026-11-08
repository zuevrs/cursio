//! The words and the files in the field of a Thread that has said nothing yet, over a trip to the agent's own screen and back
//! (`fix36_draft_unspoken_switch`).
//!
//! A Thread whose agent has written no session file (nothing was said in it) is gone to the agent's own screen as a NEW session, and the pane that
//! comes back from that screen is a new Thread, in a pane of its own, in a session of its own (the agent mints an id at once). The draft of the
//! field is kept under the keys of the session and of the pane (`ChatView::current_draft_keys`), and the Thread that came back had neither: the
//! words and the files that the owner had put there were gone. A Thread whose session was written goes back to it, and finds its draft by it.
//!
//! A window of GPUI's test platform holds a workspace whose pane is a stand-in (a closed session, nothing is spawned). The agent is a stand-in
//! too: what it writes is written by the test, as that agent writes it, into homes made for the test (`sessions::homes_for_test`), and the drafts
//! go to a folder made for the test (`scrollsave::use_test_draft_dir`), never those of the person who runs it.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use crate::chat;
use crate::sessions::{self, Homes, Product};
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::path::{Path, PathBuf};

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// The four agents that keep a file for each session (`Product::keeps_files`).
const FILE_KEEPERS: [Product; 4] = [Product::Omp, Product::Claude, Product::Codex, Product::Pi];

/// What the owner writes in the field.
const WORDS: &str = "look at this before you begin";

/// A folder for one run of one test, which is gone before it is made. It holds a `project` to work in and the file that goes along.
fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-draft-trip-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("project")).unwrap();
    std::fs::write(dir.join("project").join("notes.md"), "a file that goes along\n").unwrap();
    dir
}

fn homes_in(dir: &Path) -> Homes {
    Homes { claude: dir.join("claude"), codex: dir.join("codex"), omp: dir.join("omp"), pi: dir.join("pi") }
}

/// What the Thread of `product` is configured to be in these tests: a stand-in, never the agent's own adapter. It is a program that is there
/// (`/bin/sh` on a Unix and `cmd` on Windows, which has no `/bin/sh`: nothing is run in a stand-in pane), because the band of a Thread whose
/// program is not there has no way to the screen.
fn stand_in(product: Product) -> String {
    let program = if cfg!(windows) { "cmd" } else { "/bin/sh" };
    format!("\"$CURSIO_BIN\" acp --name \"{}\" -- {program}", product.name())
}

/// The session that the `n`-th Thread of `product` is in: an agent mints an id for each of its conversations.
fn session_of(product: Product, n: u32) -> String {
    format!("{}-session-{n}", product.key())
}

/// The full path of the file that goes along, as the Thread names it.
fn notes(root: &Path) -> String {
    root.join("notes.md").to_string_lossy().into_owned()
}

/// The file that Claude Code has written for `session` once a message was said in it (it writes one with the first message).
fn claude_wrote(homes: &Homes, root: &Path, session: &str) {
    let cwd = super::switch_unwritten_tests::json_in(root.to_str().unwrap());
    let lines = [
        format!(r#"{{"type":"user","cwd":"{cwd}","message":{{"role":"user","content":"question"}}}}"#),
        format!(r#"{{"type":"assistant","cwd":"{cwd}","message":{{"role":"assistant","content":"answer"}}}}"#),
    ];
    let file = homes.claude.join("projects").join(sessions::claude_folder(root)).join(format!("{session}.jsonl"));
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, lines.join("\n") + "\n").unwrap();
}

/// A window with one tab in it, of the panes `threads` side by side: each is the Thread of `product` in `root`, at its session, which the
/// stand-in has said. The first is the one in front. The panes were started with the command of their Thread, as a Thread's is.
fn scene(cx: &mut TestAppContext, product: Product, root: &Path, threads: &[(PaneId, String)]) -> Scene {
    let (root, threads) = (root.to_path_buf(), threads.to_vec());
    window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.agents.push(crate::config::AgentConfig { name: product.name().to_string(), command: stand_in(product) });
        let ids: Vec<PaneId> = threads.iter().map(|(pane, _)| *pane).collect();
        tab_of(&mut ws, &ids, "work", window, cx);
        ws.active = 0;
        for (pane, session) in &threads {
            ws.panes[pane].terminal.update(cx, |terminal, cx| {
                terminal.started_as(&stand_in(product));
                terminal.cwd = Some(root.clone());
                let told = [
                    chat::Event::Reset,
                    chat::Event::Hello { who: product.name().into(), cwd: root.to_string_lossy().into_owned(), ready: true, session: Some(session.clone()) },
                ];
                terminal.hears(&told, cx);
            });
        }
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

/// The card of the pane `pane` has been up for `by`: the press that began its switch moves into the past.
fn let_card_in(ws: &mut Workspace, pane: PaneId, by: Duration) {
    let held = ws.panes.get_mut(&pane).and_then(|pane| pane.switching.as_mut()).expect("the pane is switched");
    held.since = Instant::now().checked_sub(by).expect("the clock is older than that");
}

/// The program `program` is in front in the pane and has taken the whole screen (what an agent's own screen does), in the folder it was in.
fn screen_is_up(ws: &Workspace, pane: PaneId, program: &str, root: &Path, cx: &mut Context<Workspace>) {
    ws.panes[&pane].terminal.update(cx, |terminal, cx| {
        terminal.process_is(program, cx);
        terminal.cwd = Some(root.to_path_buf());
        let mut term = terminal.term.lock();
        Processor::<StdSyncHandler>::new().advance(&mut *term, b"\x1b[?1049h\x1b[2J\x1b[H");
    });
}

/// What the owner puts in the field of the Thread in `pane`: the file `file` goes along, and the words are written.
fn writes(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, pane: PaneId, words: &str, file: Option<&Path>) {
    with(cx, handle, workspace, |ws, window, cx| {
        let chat = ws.panes[&pane].chat.clone().expect("the pane shows a Thread");
        chat.update(cx, |chat, cx| {
            if let Some(file) = file {
                chat.attach(&[file.to_path_buf()], cx);
            }
            chat.type_text(words, window, cx);
        });
    });
    cx.update(|cx| {
        let files: Vec<String> = file.map(|file| file.to_string_lossy().into_owned()).into_iter().collect();
        assert_eq!(field_of(workspace, pane, cx), (words.to_string(), files), "what was written is in the field");
    });
}

/// What is in the field of the Thread in `pane`, and which files go along with it.
fn field_of(workspace: &Entity<Workspace>, pane: PaneId, cx: &gpui_kit::App) -> (String, Vec<String>) {
    let chat = workspace.read(cx).panes[&pane].chat.clone().unwrap_or_else(|| panic!("pane {pane} shows no Thread"));
    (chat.read(cx).draft(cx), chat.read(cx).attached())
}

/// A press of `Show Terminal` on the Thread in `pane`, and the agent's screen comes up, and the card of the switch is gone. The pane that wears
/// the screen is returned: a switch gives a pane of its own.
fn to_the_screen(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, pane: PaneId, product: Product, root: &Path) -> PaneId {
    with(cx, handle, workspace, |ws, window, cx| {
        ws.switch_form_with(pane, None, false, window, cx);
        let screen = ws.tabs[0].focused;
        assert_ne!(screen, pane, "{product:?}: the pane is replaced by the one that opens the screen");
        screen_is_up(ws, screen, product.key(), root, cx);
        let_card_in(ws, screen, Duration::from_millis(400));
        ws.watch_switch(screen, cx);
        ws.panes.get_mut(&screen).expect("the pane").switching = None;
        screen
    })
}

/// A press of `Show Thread` on the agent's screen in `screen`. The Thread that takes its place is told by its agent, which gives it
/// `session`. The pane that wears the Thread is returned.
fn to_the_thread(
    cx: &mut TestAppContext,
    handle: AnyWindowHandle,
    workspace: &Entity<Workspace>,
    screen: PaneId,
    product: Product,
    root: &Path,
    session: &str,
) -> PaneId {
    let thread = with(cx, handle, workspace, |ws, window, cx| {
        ws.switch_form_with(screen, None, false, window, cx);
        ws.tabs[0].focused
    });
    assert_ne!(thread, screen, "{product:?}: the Thread takes the place of the screen");
    agent_tells(cx, handle, workspace, thread, product, root, session);
    // The Thread is up, and the card of the switch is gone, as it is when the owner has seen the Thread.
    with(cx, handle, workspace, |ws, _, cx| {
        if ws.panes[&thread].switching.is_some() {
            let_card_in(ws, thread, Duration::from_millis(400));
            ws.watch_switch(thread, cx);
        }
        ws.panes.get_mut(&thread).expect("the pane").switching = None;
    });
    thread
}

/// The program in `pane` tells a conversation of `product`, at `session`: the window shows the Thread.
fn agent_tells(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, pane: PaneId, product: Product, root: &Path, session: &str) {
    with(cx, handle, workspace, |ws, _, cx| {
        ws.panes[&pane].terminal.update(cx, |terminal, cx| {
            let told = [
                chat::Event::Reset,
                chat::Event::Hello { who: product.name().into(), cwd: root.to_string_lossy().into_owned(), ready: true, session: Some(session.to_string()) },
            ];
            terminal.hears(&told, cx);
        });
    });
    cx.run_until_parked();
}

#[gpui_kit::test]
fn the_words_and_the_file_of_a_thread_that_said_nothing_are_in_the_field_of_the_thread_that_comes_back_from_the_agents_screen(cx: &mut TestAppContext) {
    let _drafts = crate::scrollsave::use_test_draft_dir("unspoken-trip");
    for (n, product) in FILE_KEEPERS.into_iter().enumerate() {
        let dir = folder(&format!("unspoken-{}", product.key()));
        let root = dir.join("project");
        // The agent has written nothing: nothing was said in the Thread.
        let _homes = sessions::homes_for_test(homes_in(&dir));
        let pane = 100 + 10 * n as PaneId;
        let (_guard, handle, workspace) = scene(cx, product, &root, &[(pane, session_of(product, 1))]);
        writes(cx, handle, &workspace, pane, WORDS, Some(&root.join("notes.md")));

        let screen = to_the_screen(cx, handle, &workspace, pane, product, &root);
        // The screen begins a new session, since there was none to go back to, and has no Thread in it.
        cx.update(|cx| {
            let ws = workspace.read(cx);
            assert!(ws.panes[&screen].chat.is_none(), "{product:?}: the agent's screen shows no Thread");
            assert_eq!(ws.panes[&screen].terminal.read(cx).session(), None, "{product:?}: and goes back to no session");
        });
        let thread = to_the_thread(cx, handle, &workspace, screen, product, &root, &session_of(product, 2));

        // The Thread that came back is in another session and another pane, and has what was in the field.
        cx.update(|cx| {
            let ws = workspace.read(cx);
            assert_eq!(ws.panes[&thread].terminal.read(cx).session(), Some(session_of(product, 2).as_str()));
            assert_eq!(
                field_of(&workspace, thread, cx),
                (WORDS.to_string(), vec![notes(&root)]),
                "{product:?}: the words and the file are in the field of the Thread that came back"
            );
        });
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[gpui_kit::test]
fn a_file_alone_and_words_alone_are_carried_as_the_two_of_them_are(cx: &mut TestAppContext) {
    let product = Product::Claude;
    for (n, (words, file)) in [(WORDS, false), ("", true)].into_iter().enumerate() {
        // Each shape has drafts of its own: the sessions of the stand-in are numbered from 1 for each of them.
        let _drafts = crate::scrollsave::use_test_draft_dir(&format!("unspoken-shapes-{n}"));
        let dir = folder(&format!("shapes-{n}"));
        let root = dir.join("project");
        let _homes = sessions::homes_for_test(homes_in(&dir));
        let pane = 150 + 10 * n as PaneId;
        let (_guard, handle, workspace) = scene(cx, product, &root, &[(pane, session_of(product, 1))]);
        let notes_file = root.join("notes.md");
        writes(cx, handle, &workspace, pane, words, file.then_some(notes_file.as_path()));
        let screen = to_the_screen(cx, handle, &workspace, pane, product, &root);
        let thread = to_the_thread(cx, handle, &workspace, screen, product, &root, &session_of(product, 2));
        cx.update(|cx| {
            let files = if file { vec![notes(&root)] } else { Vec::new() };
            assert_eq!(field_of(&workspace, thread, cx), (words.to_string(), files), "words {words:?}, file {file}");
        });
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[gpui_kit::test]
fn a_thread_whose_session_was_written_has_its_words_and_its_file_back_by_the_session_as_it_had(cx: &mut TestAppContext) {
    let _drafts = crate::scrollsave::use_test_draft_dir("written-trip");
    let product = Product::Claude;
    let dir = folder("written");
    let root = dir.join("project");
    let session = session_of(product, 1);
    claude_wrote(&homes_in(&dir), &root, &session);
    let _homes = sessions::homes_for_test(homes_in(&dir));
    let (_guard, handle, workspace) = scene(cx, product, &root, &[(200, session.clone())]);
    writes(cx, handle, &workspace, 200, WORDS, Some(&root.join("notes.md")));

    let screen = to_the_screen(cx, handle, &workspace, 200, product, &root);
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&screen].terminal.read(cx);
        assert_eq!(terminal.session(), Some(session.as_str()), "the screen goes back to the session that the agent wrote");
        assert!(terminal.initial_command().unwrap_or_default().contains(&format!("--resume {session}")), "and is typed to go back to it");
    });
    // The Thread goes back to the same session, and finds the words and the file by it: once, not twice.
    let thread = to_the_thread(cx, handle, &workspace, screen, product, &root, &session);
    cx.update(|cx| {
        assert_eq!(field_of(&workspace, thread, cx), (WORDS.to_string(), vec![notes(&root)]));
    });
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn what_came_back_goes_on_with_the_next_trip_once_and_is_not_there_twice(cx: &mut TestAppContext) {
    let _drafts = crate::scrollsave::use_test_draft_dir("unspoken-twice");
    let product = Product::Omp;
    let dir = folder("twice");
    let root = dir.join("project");
    let _homes = sessions::homes_for_test(homes_in(&dir));
    let (_guard, handle, workspace) = scene(cx, product, &root, &[(250, session_of(product, 1))]);
    writes(cx, handle, &workspace, 250, WORDS, Some(&root.join("notes.md")));

    let mut pane = 250;
    for trip in 2..=4 {
        let screen = to_the_screen(cx, handle, &workspace, pane, product, &root);
        pane = to_the_thread(cx, handle, &workspace, screen, product, &root, &session_of(product, trip));
        // What the Thread listens to changes again (its agent says more): the window looks at the field again, and puts nothing into it twice.
        with(cx, handle, &workspace, |ws, _, cx| ws.panes[&pane].terminal.update(cx, |_, cx| cx.notify()));
        cx.run_until_parked();
        cx.update(|cx| {
            assert_eq!(field_of(&workspace, pane, cx), (WORDS.to_string(), vec![notes(&root)]), "trip {}", trip - 1);
        });
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn a_press_that_goes_back_while_the_screen_is_still_opening_brings_the_words_and_the_file_back_too(cx: &mut TestAppContext) {
    let _drafts = crate::scrollsave::use_test_draft_dir("unspoken-back");
    let product = Product::Claude;
    let dir = folder("back");
    let root = dir.join("project");
    let _homes = sessions::homes_for_test(homes_in(&dir));
    let (_guard, handle, workspace) = scene(cx, product, &root, &[(300, session_of(product, 1))]);
    writes(cx, handle, &workspace, 300, WORDS, Some(&root.join("notes.md")));

    // The screen is on its way, and the card is up: the press that is made then goes back to the form that the pane came from.
    let opening = with(cx, handle, &workspace, |ws, window, cx| {
        ws.switch_form_with(300, None, false, window, cx);
        let opening = ws.tabs[0].focused;
        assert_ne!(opening, 300);
        let_card_in(ws, opening, Duration::from_millis(400));
        opening
    });
    let back = with(cx, handle, &workspace, |ws, window, cx| {
        ws.switch_form_with(opening, Some(Form::Chat), false, window, cx);
        ws.tabs[0].focused
    });
    assert_ne!(back, opening, "the pane that was opening is replaced by the Thread that goes back");
    agent_tells(cx, handle, &workspace, back, product, &root, &session_of(product, 2));
    cx.update(|cx| {
        assert_eq!(field_of(&workspace, back, cx), (WORDS.to_string(), vec![notes(&root)]), "the way back brings them");
    });
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn a_thread_beside_it_keeps_its_own_words_and_one_that_is_opened_after_the_trip_has_none_of_them(cx: &mut TestAppContext) {
    let _drafts = crate::scrollsave::use_test_draft_dir("unspoken-beside");
    let product = Product::Claude;
    let dir = folder("beside");
    let root = dir.join("project");
    let _homes = sessions::homes_for_test(homes_in(&dir));
    // Two Threads of the same agent in the same folder, side by side; the second has words of its own, and no file.
    let (_guard, handle, workspace) = scene(cx, product, &root, &[(350, session_of(product, 1)), (351, session_of(product, 9))]);
    writes(cx, handle, &workspace, 351, "words of the Thread beside it", None);
    writes(cx, handle, &workspace, 350, WORDS, Some(&root.join("notes.md")));

    let screen = to_the_screen(cx, handle, &workspace, 350, product, &root);
    let thread = to_the_thread(cx, handle, &workspace, screen, product, &root, &session_of(product, 2));
    // A Thread of the same agent in the same folder that is opened now, in a pane of its own and a session of its own.
    let opened = with(cx, handle, &workspace, |ws, window, cx| ws.spawn_pane(Some(root.clone()), None, window, cx));
    agent_tells(cx, handle, &workspace, opened, product, &root, &session_of(product, 3));

    cx.update(|cx| {
        assert_eq!(field_of(&workspace, thread, cx), (WORDS.to_string(), vec![notes(&root)]), "the Thread that came back has its words");
        assert_eq!(field_of(&workspace, 351, cx), ("words of the Thread beside it".to_string(), Vec::new()), "the one beside it has its own");
        assert_eq!(field_of(&workspace, opened, cx), (String::new(), Vec::new()), "the one that was opened after has nothing of them");
    });
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn words_that_were_taken_out_of_the_field_before_the_trip_do_not_come_back(cx: &mut TestAppContext) {
    use gpui_kit::test::TestWindowExt as _;
    let _drafts = crate::scrollsave::use_test_draft_dir("unspoken-emptied");
    let product = Product::Claude;
    let dir = folder("emptied");
    let root = dir.join("project");
    let _homes = sessions::homes_for_test(homes_in(&dir));
    let (_guard, handle, workspace) = scene(cx, product, &root, &[(400, session_of(product, 1))]);
    writes(cx, handle, &workspace, 400, WORDS, None);

    // The owner takes the words out as a hand does (all selected, then deleted), and presses `Show Terminal` before the draft is saved again.
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.simulate_keystrokes(handle, "secondary-a backspace");
    cx.update(|cx| assert_eq!(field_of(&workspace, 400, cx), (String::new(), Vec::new()), "the words are out of the field"));

    let screen = to_the_screen(cx, handle, &workspace, 400, product, &root);
    let thread = to_the_thread(cx, handle, &workspace, screen, product, &root, &session_of(product, 2));
    cx.update(|cx| assert_eq!(field_of(&workspace, thread, cx), (String::new(), Vec::new()), "what was taken out does not come back"));
    let _ = std::fs::remove_dir_all(&dir);
}
