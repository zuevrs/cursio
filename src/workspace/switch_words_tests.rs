//! The words half typed in the box of Claude Code's or Codex's own screen are in the field of the Thread that takes the pane's place on `Show
//! Thread` (`build140_switch_text_and_agent_faults` t1, research31b i02).
//!
//! The screens are the recorded files of `src/vendors/fixtures/` (`draft_*.txt`), drawn on a stand-in pane: a window of GPUI's test platform holds a
//! workspace whose pane is a stand-in (a closed session, nothing is spawned), and no real agent is ever run. What the reader makes of a screen is
//! the business of `vendors::draft_frame_tests`; here is where the press of the switch meets it: the words arrive in the field once, after what
//! the field had, the files stay, an agent with no frame and a screen that is not at its box fill nothing, and nothing is typed into the agent.
//! The drafts go to a folder made for the test, never those of the person who runs it.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::switch_unwritten_tests::{Scene, command_of, folder, homes_in, let_card_in, screen_is_up, session_of, stand_in, with};
use super::*;
use crate::chat;
use crate::sessions::Product;
use alacritty_terminal::grid::Scroll;
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::path::Path;

pub(super) const CLAUDE_WORDS: &str = include_str!("../../core/src/vendors/fixtures/draft_claude_words.txt");
const CLAUDE_WRAPPED: &str = include_str!("../../core/src/vendors/fixtures/draft_claude_wrapped.txt");
const CLAUDE_MENU: &str = include_str!("../../core/src/vendors/fixtures/draft_claude_menu.txt");
const CLAUDE_PERMISSION: &str = include_str!("../../core/src/vendors/fixtures/draft_claude_permission.txt");
const CLAUDE_WORKING: &str = include_str!("../../core/src/vendors/fixtures/draft_claude_working.txt");
const CLAUDE_PLACEHOLDER: &str = include_str!("../../core/src/vendors/fixtures/draft_claude_placeholder.txt");
const CLAUDE_PASTED: &str = include_str!("../../core/src/vendors/fixtures/draft_claude_pasted.txt");
const CODEX_WORDS: &str = include_str!("../../core/src/vendors/fixtures/draft_codex_words.txt");
const CODEX_WRAPPED: &str = include_str!("../../core/src/vendors/fixtures/draft_codex_wrapped.txt");
const CODEX_MENU: &str = include_str!("../../core/src/vendors/fixtures/draft_codex_menu.txt");
const CODEX_WORKING: &str = include_str!("../../core/src/vendors/fixtures/draft_codex_working.txt");
const CODEX_APPROVAL: &str = include_str!("../../core/src/vendors/fixtures/draft_codex_approval.txt");
const CODEX_PLACEHOLDER: &str = include_str!("../../core/src/vendors/fixtures/draft_codex_placeholder.txt");

/// What the box of `CLAUDE_WORDS` and `CODEX_WORDS` holds.
pub(super) const SHORT: &str = "now fix the tokenizer so an empty input gives an empty list";
/// What the box of `CLAUDE_WRAPPED` and `CODEX_WRAPPED` holds, which the agent wrapped over three rows.
const LONG: &str = "now fix the tokenizer so an empty input gives an empty list and add a test for it, then run the whole parser suite again and tell me what is left";
/// What the owner wrote in the field of the Thread before it went to the agent's screen.
const BEFORE: &str = "look at this before you begin";

/// What the program draws on the screen of `terminal`: the screen cleared, then the rows of `screen` from the top, as an agent that does not take
/// the alternate screen draws its own (blank rows are left under them).
fn draw(terminal: &Terminal, screen: &str) {
    let rows = screen.trim_end_matches('\n').replace('\n', "\r\n");
    let mut term = terminal.term.lock();
    Processor::<StdSyncHandler>::new().advance(&mut *term, format!("\x1b[2J\x1b[H{rows}").as_bytes());
}

/// How wide the screens of the fixtures were recorded, and so how wide the pane is that shows them: the reader tells a row that the agent wrapped
/// from one that a person ended by the width of the pane.
const COLUMNS: u16 = 76;

/// A window with one tab and one pane in it, `pane`: the own screen of `product` in `root`, drawn as `screen` says. `session` is the one that the
/// screen was started to go back to, where it has one. Nothing of it is run.
pub(super) fn screen_scene(cx: &mut TestAppContext, pane: PaneId, product: Product, root: &Path, session: Option<&str>, screen: &str) -> Scene {
    let (root, session, screen) = (root.to_path_buf(), session.map(str::to_string), screen.to_string());
    window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.agents.push(crate::config::AgentConfig { name: product.name().to_string(), command: stand_in(product) });
        tab_of(&mut ws, &[pane], "work", window, cx);
        ws.active = 0;
        ws.panes[&pane].terminal.update(cx, |terminal, cx| {
            terminal.process_is(product.key(), cx);
            terminal.cwd = Some(root.clone());
            if let Some(session) = session {
                terminal.resumes(session);
            }
            draw(terminal, &screen);
        });
        ws
    })
}

/// The pane `pane` is as wide as the screens of the fixtures were recorded. The window gives each pane the size of its own place when it first
/// draws, so this is said after the window is open.
pub(super) fn fit(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, pane: PaneId) {
    with(cx, handle, workspace, |ws, _, cx| ws.panes[&pane].terminal.update(cx, |terminal, _| terminal.copy_dimensions((COLUMNS, 24, 8.0, 16.0))));
}

/// A window with one tab and one pane in it, `pane`: the Thread of `product` in `root`, at `session`, which the stand-in has said.
fn thread_scene(cx: &mut TestAppContext, pane: PaneId, product: Product, root: &Path, session: &str) -> Scene {
    let (root, session) = (root.to_path_buf(), session.to_string());
    window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.agents.push(crate::config::AgentConfig { name: product.name().to_string(), command: stand_in(product) });
        tab_of(&mut ws, &[pane], "work", window, cx);
        ws.active = 0;
        ws.panes[&pane].terminal.update(cx, |terminal, cx| {
            terminal.started_as(&stand_in(product));
            terminal.cwd = Some(root.clone());
            let told = [
                chat::Event::Reset,
                chat::Event::Hello { who: product.name().into(), cwd: root.to_string_lossy().into_owned(), ready: true, session: Some(session) },
            ];
            terminal.hears(&told, cx);
        });
        ws
    })
}

/// What is in the field of the Thread in `pane`, and which files go along with it.
fn field_of(workspace: &Entity<Workspace>, pane: PaneId, cx: &gpui_kit::App) -> (String, Vec<String>) {
    let chat = workspace.read(cx).panes[&pane].chat.clone().unwrap_or_else(|| panic!("pane {pane} shows no Thread"));
    (chat.read(cx).draft(cx), chat.read(cx).attached())
}

/// A press of `Show Thread` on the screen in `pane`. The Thread that takes its place is told by its agent, which gives it `session`. The pane that
/// wears the Thread is returned.
fn show_thread(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, pane: PaneId, product: Product, root: &Path, session: &str) -> PaneId {
    let thread = with(cx, handle, workspace, |ws, window, cx| {
        ws.switch_form_with(pane, None, false, window, cx);
        ws.tabs[0].focused
    });
    assert_ne!(thread, pane, "{product:?}: the Thread takes the place of the screen");
    with(cx, handle, workspace, |ws, _, cx| {
        ws.panes[&thread].terminal.update(cx, |terminal, cx| {
            let told = [
                chat::Event::Reset,
                chat::Event::Hello { who: product.name().into(), cwd: root.to_string_lossy().into_owned(), ready: true, session: Some(session.to_string()) },
            ];
            terminal.hears(&told, cx);
        });
    });
    cx.run_until_parked();
    thread
}

/// A press of `Show Terminal` on the Thread in `pane`, and the agent's screen comes up, and the card of the switch is gone. The pane that wears the
/// screen is returned: a switch gives a pane of its own.
fn show_screen(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, pane: PaneId, product: Product, root: &Path) -> PaneId {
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

/// The agent draws `screen` in the pane `pane`.
fn draws(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, pane: PaneId, screen: &str) {
    with(cx, handle, workspace, |ws, _, cx| ws.panes[&pane].terminal.update(cx, |terminal, _| draw(terminal, screen)));
}

/// The field that the Thread has after one press of `Show Thread` on `screen` of `product`, which is in a folder of its own and goes back to no session.
fn field_after_press(cx: &mut TestAppContext, label: &str, pane: PaneId, product: Product, screen: &str) -> (String, Vec<String>) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir(label);
    let dir = folder(label);
    let root = dir.join("project");
    let _homes = crate::testkit::sessions::homes_for_test(homes_in(&dir));
    let (_guard, handle, workspace) = screen_scene(cx, pane, product, &root, None, screen);
    fit(cx, handle, &workspace, pane);
    let thread = show_thread(cx, handle, &workspace, pane, product, &root, &session_of(product));
    let field = cx.update(|cx| field_of(&workspace, thread, cx));
    let _ = std::fs::remove_dir_all(&dir);
    field
}

#[gpui_kit::test]
fn the_words_half_typed_in_claude_codes_box_are_in_the_field_of_the_thread_that_takes_the_pane_over_and_nothing_is_typed_into_the_agent(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("words-claude");
    let product = Product::Claude;
    let dir = folder("words-claude");
    let root = dir.join("project");
    let _homes = crate::testkit::sessions::homes_for_test(homes_in(&dir));
    let (_guard, handle, workspace) = screen_scene(cx, 500, product, &root, None, CLAUDE_WORDS);
    let thread = show_thread(cx, handle, &workspace, 500, product, &root, &session_of(product));
    cx.update(|cx| {
        assert_eq!(field_of(&workspace, thread, cx), (SHORT.to_string(), Vec::new()), "the words are in the field");
        // The only thing typed into the pane that takes the place is the line that starts the Thread: the words go by the field, never by a key.
        let typed = command_of(workspace.read(cx), thread, cx);
        assert!(typed.contains("acp") && !typed.contains("tokenizer"), "the line that starts the Thread has no word of the box: {typed:?}");
    });
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn the_words_half_typed_in_codexs_box_are_in_the_field_of_the_thread_that_takes_the_pane_over(cx: &mut TestAppContext) {
    let field = field_after_press(cx, "words-codex", 510, Product::Codex, CODEX_WORDS);
    assert_eq!(field, (SHORT.to_string(), Vec::new()));
}

#[gpui_kit::test]
fn a_line_that_the_agent_wrapped_comes_as_one_line_in_the_field(cx: &mut TestAppContext) {
    let field = field_after_press(cx, "wrapped-claude", 520, Product::Claude, CLAUDE_WRAPPED);
    assert_eq!(field, (LONG.to_string(), Vec::new()), "Claude Code");
    let field = field_after_press(cx, "wrapped-codex", 530, Product::Codex, CODEX_WRAPPED);
    assert_eq!(field, (LONG.to_string(), Vec::new()), "Codex");
}

#[gpui_kit::test]
fn a_screen_that_is_not_at_its_box_fills_nothing(cx: &mut TestAppContext) {
    // A menu over the box, a card that asks for leave, a turn that runs, the placeholder of an empty box, a paste that the screen does not hold whole.
    let screens = [
        (Product::Claude, "a menu", CLAUDE_MENU),
        (Product::Claude, "a permission card", CLAUDE_PERMISSION),
        (Product::Claude, "a turn that runs", CLAUDE_WORKING),
        (Product::Claude, "an empty box", CLAUDE_PLACEHOLDER),
        (Product::Claude, "a paste", CLAUDE_PASTED),
        (Product::Codex, "a menu", CODEX_MENU),
        (Product::Codex, "a card that asks", CODEX_APPROVAL),
        (Product::Codex, "a turn that runs", CODEX_WORKING),
        (Product::Codex, "an empty box", CODEX_PLACEHOLDER),
    ];
    for (n, (product, what, screen)) in screens.into_iter().enumerate() {
        let field = field_after_press(cx, &format!("elsewhere-{n}"), 540 + n as PaneId, product, screen);
        assert_eq!(field, (String::new(), Vec::new()), "{product:?}, {what}: nothing is filled");
    }
}

/// Mended in `fix203` t8c and t8d to the new fact: omp has a frame since t8c (the next test), so the agents with none that are tried here are Pi and
/// Cursor Agent (which was looked at on its real screens and refused with a reason, `real_screens_tests::CURSOR_WHY`: the reader of the real screens,
/// `draft_frame_real_tests`, says `None` for it on every capture). Mended again to the new fact of b4734: OpenCode has a frame now (a box of bars), so it is
/// no longer one of the two. Mended again to the new fact of 2026-12-04: pi has a frame now (`draft_frame_newer_tests`), so Cursor Agent is the one that is tried here (dsh has
/// none either and is not tried: a scene takes about 20 seconds).
#[gpui_kit::test]
fn an_agent_whose_card_has_no_frame_is_never_read_though_its_screen_looks_like_a_box(cx: &mut TestAppContext) {
    for (n, product) in [Product::Cursor].into_iter().enumerate() {
        assert!(product.spec().draft_frame.is_none(), "{product:?} has no frame");
        let field = field_after_press(cx, &format!("no-frame-{n}"), 570 + n as PaneId, product, CLAUDE_WORDS);
        assert_eq!(field, (String::new(), Vec::new()), "{product:?}: nothing is filled");
    }
}

#[gpui_kit::test]
fn an_agent_that_completes_the_words_is_not_read_where_its_cursor_is_not_in_the_box(cx: &mut TestAppContext) {
    // omp has a frame since `fix203` t8c, and it is a `ghost` one: the text of its screen cannot tell the words that a person typed from the rest of a word
    // that omp completes, so the words are taken only where the cursor stands in the box. The screen of this scene leaves the cursor under the foot.
    let product = Product::Omp;
    assert!(product.spec().draft_frame.is_some_and(|frame| frame.ghost), "omp has a frame that is read with the cursor");
    let field = field_after_press(cx, "ghost-0", 575, product, CLAUDE_WORDS);
    assert_eq!(field, (String::new(), Vec::new()), "{product:?}: nothing is filled");
}

#[gpui_kit::test]
fn a_pane_that_is_scrolled_back_is_not_read(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("scrolled");
    let product = Product::Claude;
    let dir = folder("scrolled");
    let root = dir.join("project");
    let _homes = crate::testkit::sessions::homes_for_test(homes_in(&dir));
    // Sixty rows of the agent's work go up into the history first, then the box is drawn; the person scrolls back to look at the work.
    let history: String = (1..=60).map(|n| format!("row {n} of what the agent did\n")).collect();
    let (_guard, handle, workspace) = screen_scene(cx, 580, product, &root, None, &history);
    draws(cx, handle, &workspace, 580, CLAUDE_WORDS);
    with(cx, handle, &workspace, |ws, _, cx| {
        let terminal = ws.panes[&580].terminal.read(cx);
        assert_eq!(terminal.screen_and_cursor_at_rest().map(|(screen, _)| screen.contains("tokenizer")), Some(true), "at rest the screen is read");
        terminal.term.lock().scroll_display(Scroll::Delta(5));
        assert!(terminal.screen_and_cursor_at_rest().is_none(), "scrolled back the screen on the pane is not the program's");
    });
    let thread = show_thread(cx, handle, &workspace, 580, product, &root, &session_of(product));
    cx.update(|cx| assert_eq!(field_of(&workspace, thread, cx), (String::new(), Vec::new()), "nothing is filled from a screen that was scrolled back"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn a_field_that_has_words_and_a_file_keeps_them_and_has_the_words_of_the_screen_after_them_on_a_new_line(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("words-after");
    for (n, product) in [Product::Claude, Product::Codex].into_iter().enumerate() {
        let dir = folder(&format!("words-after-{n}"));
        let root = dir.join("project");
        let notes = root.join("notes.md");
        std::fs::write(&notes, "a file that goes along\n").unwrap();
        let _homes = crate::testkit::sessions::homes_for_test(homes_in(&dir));
        let pane = 600 + 10 * n as PaneId;
        let (_guard, handle, workspace) = thread_scene(cx, pane, product, &root, &session_of(product));
        with(cx, handle, &workspace, |ws, window, cx| {
            let chat = ws.panes[&pane].chat.clone().expect("the pane shows a Thread");
            chat.update(cx, |chat, cx| {
                chat.attach(std::slice::from_ref(&notes), cx);
                chat.type_text(BEFORE, window, cx);
            });
        });
        // To the agent's screen, which begins a new session (nothing was said in the Thread to go back to), and back: the person writes in the box of
        // the agent on the way, and the agent mints an id of its own for the Thread that comes back.
        let screen = show_screen(cx, handle, &workspace, pane, product, &root);
        fit(cx, handle, &workspace, screen);
        draws(cx, handle, &workspace, screen, if product == Product::Claude { CLAUDE_WORDS } else { CODEX_WORDS });
        let thread = show_thread(cx, handle, &workspace, screen, product, &root, &format!("{}-session-2", product.key()));
        let wanted = (format!("{BEFORE}\n{SHORT}"), vec![notes.to_string_lossy().into_owned()]);
        cx.update(|cx| assert_eq!(field_of(&workspace, thread, cx), wanted, "{product:?}: their words, then the box's on a new line, and the file stays"));
        // The Thread looks at its draft again (its agent says more) and puts nothing in twice.
        with(cx, handle, &workspace, |ws, _, cx| ws.panes[&thread].terminal.update(cx, |_, cx| cx.notify()));
        cx.run_until_parked();
        cx.update(|cx| assert_eq!(field_of(&workspace, thread, cx), wanted, "{product:?}: once"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[gpui_kit::test]
fn a_thread_that_goes_back_to_its_session_has_the_words_of_the_screen_after_the_words_that_the_session_kept(cx: &mut TestAppContext) {
    // The draft of a Thread is kept under its session too, and a Thread that goes back to the session reads that one first: the words of the screen
    // are put there as well, or the older words of the session would stand in front of them and the box's would be lost.
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("words-session");
    let product = Product::Claude;
    let dir = folder("words-session");
    let root = dir.join("project");
    let _homes = crate::testkit::sessions::homes_for_test(homes_in(&dir));
    let session = session_of(product);
    let (_guard, handle, workspace) = thread_scene(cx, 650, product, &root, &session);
    with(cx, handle, &workspace, |ws, window, cx| {
        let chat = ws.panes[&650].chat.clone().expect("the pane shows a Thread");
        chat.update(cx, |chat, cx| chat.type_text(BEFORE, window, cx));
    });
    let screen = show_screen(cx, handle, &workspace, 650, product, &root);
    with(cx, handle, &workspace, |ws, _, cx| ws.panes[&screen].terminal.update(cx, |terminal, _| terminal.resumes(session.clone())));
    draws(cx, handle, &workspace, screen, CLAUDE_WORDS);
    let thread = show_thread(cx, handle, &workspace, screen, product, &root, &session);
    cx.update(|cx| {
        assert_eq!(field_of(&workspace, thread, cx), (format!("{BEFORE}\n{SHORT}"), Vec::new()), "their words, then the box's");
    });
    let _ = std::fs::remove_dir_all(&dir);
}
