//! "No control of the window is under 24 points" (S2-7 of the audit of 2026-10-19): in each panel state of the window (the panes, Sessions,
//! Files, Changes, the Board, a Thread) every control that the window names for the scripts is at least
//! `controls::HIT` points wide and high, in the box that the pointer finds it in, or stands on the list of what is not pressed with the
//! pointer (or is not this round's to mend), with the reason. A thumb or a trackpad finds 24 points, and no less; what is drawn may be
//! smaller than that. The Settings window has its own walk (`settings_ui::window_tests::agents`), and a Thread's own boxes are walked
//! by `chat_ui::hit_tests`.

use crate::chat::Event;
use crate::workspace::card::View;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::window;
use crate::workspace::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::TestAppContext;

/// The boxes of the window that are named for the scripts and are not a control to press, or are pressed by the box round them, or belong to
/// another round's mend: each with the reason. A name that ends in `*` stands for all that begin so.
const NOT_PRESSED: &[(&str, &str)] = &[
    // MENDED to the new fact (`fix303`, the overview has one form): the rows for the Grid card's close button (`overview-close-*`) and its title
    // (`overview-title-*`) are out, for the names are no longer drawn. Another task's: found by this walk, mended where the control is drawn
    // (`fix2_board_names` owns the Board and the Manager's rows).
    ("board-answer*", "fix2_board_names: the Answer button of a Board card is 51 x 18 (board.rs)"),
    ("session-family-toggle-*", "fix2_board_names: the fold line under a Manager in Sessions is 188 x 13 (card/family_rows.rs)"),
    // Words and pictures that are shown, not pressed.
    ("overview-word-*", "the heading of a column of the Board: words"),
    ("overview-count-*", "the count in a column's heading: a number to read"),
    // MENDED to the new fact (the lane that holds nothing is folded into its head, one line): the word it says and the room it no longer has.
    ("overview-nothing-*", "the word `nothing` after the name of a lane that holds no card: words, never pressed"),
    ("overview-col-*", "the room of a lane under its head, where its cards stand: a card takes the press (`overview-card-*`), and a lane with nothing is folded into its head and has no room (0 high)"),
    ("tab-more-*", "the `+N` after a tab's marks (`mark::stack::more_words` after a stack of cards, `build133`, `build147`; `tabs::more_words` after one tile went out with m2): words to read, and the tab (`tab-N`) takes the press"),
    ("side-more-*", "the number of panes that a stack holds, at the end of a list row's title line (`sidebar::count_words`): words to read, and the row (`side-tab-N`) takes the press"),
    ("overview-stack-*", "the stack of cards that is the mark of an overview card (A621; drawn in every look since m2 of A681): pictures, 24 high, and the card (`overview-card-*`) takes the press"),
    ("overview-more-*", "the `+N` after the stack of an overview card (`mark::stack::more_words`, b992): words to read, and the card (`overview-card-*`) takes the press"),
    ("side-far-more-*", "the `+N` at the end of the title line of a row of another computer (`mark::stack::more_words`, b1004): words to read, and the row (`side-far-tab-IX-N`) takes the press"),
    ("side-pile-*", "the column of a list row's marks, 22 high and as wide as its cards lie (at rest, or spread while the fan is open; `sidebar/fan.rs`): pictures, and the row (`side-tab-N`) takes the press"),
    ("side-fan-*", "the box that holds the cards of a list row's fan while the pointer is on them, 22 high: pictures, and the row (`side-tab-N`) takes the press"),
    ("tabs-title-*", "the name of a tab of the strip and the folder after it, on one line (`name_and_rest`, b42): words, and the tab (`tab-N`) takes the press"),
    ("side-title-*", "the title of a row of the sidebar and the place after it, on one line (`name_and_rest`, b42): words, and the row (`side-tab-N`) takes the press"),
    ("side-front-*", "the name of the tab in front and its folder where the bar names it (`name_and_rest`, b42): words, and a press on them drags the window"),
    ("peek-title-*", "the file and the folders before it in the head of a change (`name_and_rest`, b42): words"),
    ("preview-title-*", "the file and the folders before it in the head of a file (`name_and_rest`, b42): words"),
    ("change-name-*", "the name of a changed file in the Changes list, named so that the window test of the file icons can hold it whole (`file_icons_window_tests.rs`): words, and the row (`change-N`) takes the press"),
    ("state-*", "the title of an empty or loading block of a panel: words"),
    ("session-title-*", "the title of a session in the list of Sessions: words, which the row takes the press for"),
    ("session-back-*", "the quiet mark that stands for the time on a session that came back (a dot and a word): shown, not pressed; the row takes the press"),
    ("pane-head-tile-*", "the picture of the program in a pane's head, 20 x 20: a tooltip and no press (the head takes the press and gives the pane the keyboard)"),
    ("work-still-*", "a mark that tells work, as the sign of three dots that stands still (`work_motion::mark`: a tab's, a head's, the pill's), 10 or 12 across: a picture to look at, and the tab, the head or the pill it stands in takes the press"),
    ("work-turning-*", "a mark that tells work, as the sign of three dots that moves (`work_motion::mark`), the box of the one that stands still: a picture to look at"),
    ("pane-head-door-*", "the chevron inside the agent's name in a pane's head (pane-head-name-*, 24 high), which takes the press"),
    // MENDED to the new fact (`head_press`: a double press on the free part of a head does what the head's button does): the line of words after the name is named so that a script can press it, and it is one
    // line of text high, 20, inside a head that is 24 high; the head (`pane-drag-*`) takes the same press and the drag where the line leaves a margin.
    ("pane-head-line-*", "the words after the name in a pane's head, one line of text high: a double press on it does what the head does (`head_press`), and the head (`pane-drag-*`, 24 high) takes the press and the drag"),
    // The boxes of a Thread, as the walk of `chat_ui::hit_tests` has them.
    ("chat-footer-*", "the mark of a row's foot: it has no height, only a place"),
    ("chat-input", "the line of text inside the field, a box as wide as the room the controls leave it and one line high: the card round it (chat-field, 40 high as one row, 72 and more stacked) takes the press and gives the keyboard to it"),
    ("chat-model-name", "the words inside the chip of the model (chat-model-picker, 24 high), which takes the press"),
    ("chat-model-route", "the route after the name in the chip of a model that another has the name of (inside chat-model-name, in chat-model-picker, 24 high), which takes the press"),
    ("chat-said-*", "the words of an answer: text to read and to select, not a control"),
    ("chat-head-*", "the mark and name of the agent over its turn (20 high): words to read, named so that a script can tell who said a turn"),
    ("msg-row-*", "the keyboard stop of a message, the same box as `chat-said-*` and `msg-box-*`: the words to read and select, which the keys walk (Shift-F10 opens its menu)"),
    ("msg-time-*", "the time of a message, as words"),
    // Pressed, and left under 24 on purpose.
    ("files-edge", "the edge that is dragged to size the Files panel: 10 wide down the whole panel, found by a drag, and a wider one would take the panes' room"),
    ("side-mark-*", "a card of a list row's fan, 22 across (`sidebar/fan.rs`): a plain press on it brings that pane and the row (`side-tab-N`) takes every other press, so a press that misses a card of a small size still does the row's"),
    ("tab-disc-*", "the mark of a tab is 20 points high in its chip: the pane in front is a card 24 by 20 and, behind it, a strip of 5 points for each card (`mark::stack`, `build147`; every look's since m2 of A681): a bigger box would take the press from the chip round it, and a press next to a card selects the tab"),
];

/// A thread that has said something, in the pane `pane`: what a program that began a conversation would have told.
fn conversation(pane: PaneId) -> Vec<Event> {
    vec![
        Event::Reset,
        Event::Hello { who: "Claude".into(), cwd: format!("/w/rules-hit/{pane}"), ready: true, session: Some(format!("rules-hit-{pane}")) },
        Event::User { text: "show me the code".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::Said { text: "Here it is.".into(), fresh: true },
        Event::Done { how: crate::chat::How::Fine, words: "done".into(), secs: 1 },
    ]
}

/// Three changed files, as git would have said them, in the Changes view of the panel at the right.
fn changed_files(ws: &mut Workspace) {
    let root = std::path::PathBuf::from("/tmp/rules-hit-changes");
    let mut tree = crate::files::Tree::far(root.clone());
    let (mut changes, mut files) = (Vec::new(), Vec::new());
    for ix in 0..3 {
        let path = format!("src/mod_{ix}.rs");
        changes.push(crate::disk::Change { path: path.clone(), mark: crate::files::Mark::Modified, from: None });
        files.push(crate::gitops::File { path: path.clone(), from: None, index: None, worktree: Some(crate::gitops::Kind::Modified), conflict: None, untracked: false });
    }
    tree.set_changes(changes.clone());
    ws.files.tree = Some(tree);
    ws.files.open = true;
    ws.files.card.view = View::Changes;
    ws.files.card.ship.read = Some(crate::workspace::ship::Read {
        root,
        status: crate::gitops::Status {
            branch: crate::gitops::Branch { name: Some("main".to_string()), oid: Some("0123456789abcdef".to_string()), upstream: None, ahead: 0, behind: 0 },
            files,
            more: 0,
        },
        branch_changes: None,
        // A read is believed for six seconds of the wall clock and then git is asked again; this folder is no repository, so the answer puts the empty
        // state in place of the body of the panel and the controls of the Changes view with it. A test that is held up for longer than that (a loaded
        // machine) would find it so, hence the read is dated ahead and is fresh for as long as the test runs.
        at: std::time::Instant::now() + std::time::Duration::from_secs(3600),
        of: changes,
        settled: Vec::new(),
    });
    // No background git in a unit test.
    ws.files.card.ship.reading = None;
}

/// The window is drawn twice (what it knows is where things are now), and the controls under 24 points are written down under the name
/// of the state; `wanted` are names (or beginnings of names) that this state must have drawn, so that a state that was not reached is not
/// taken for one that passed.
fn look(window: &mut Window, cx: &mut gpui_kit::App, state: &str, wanted: &[&str], misses: &mut String) {
    // What arrives (a panel opening, the overview) is drawn once, left to arrive, and drawn twice more.
    window.render_frame(cx);
    crate::widgets::advance_clock(std::time::Duration::from_millis(600));
    window.render_frame(cx);
    crate::probe::forget();
    window.render_frame(cx);
    let all = crate::probe::all();
    for name in wanted {
        assert!(all.lines().any(|line| line.starts_with(name)), "{state}: {name} is not drawn in:\n{all}");
    }
    for line in crate::controls::under_hit(NOT_PRESSED) {
        misses.push_str(&format!("{state}: {line}\n"));
    }
}

#[gpui_kit::test]
fn no_control_of_the_window_is_under_24_points_in_any_panel_state(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1, 2], "one", window, cx);
        tab_of(&mut ws, &[3], "two", window, cx);
        ws.files.following = ws.current_directory(cx);
        ws
    });
    cx.update(|cx| {
        let terminal = view.read(cx).panes[&2].terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.hears(&conversation(2), cx));
    });
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1320.0), gpui_kit::px(836.0)));
        let mut misses = String::new();

        // The panes, with the bar, the tabs and a Thread beside a shell: nothing else open.
        look(window, cx, "the panes with a Thread", &["pane-term-2"], &mut misses);

        // Sessions, the card that the strip hangs from its clock (they have no panel: his A1089a).
        view.update(cx, |ws, cx| {
            ws.ask_for_the_sessions();
            cx.notify();
        });
        look(window, cx, "Sessions", &[], &mut misses);

        // Files and Changes, the panel at the right.
        view.update(cx, |ws, cx| {
            ws.files.open = true;
            ws.files.card.view = View::Files;
            cx.notify();
        });
        look(window, cx, "Files", &[], &mut misses);
        view.update(cx, |ws, cx| {
            changed_files(ws);
            cx.notify();
        });
        look(window, cx, "Changes", &["ship-stage-all"], &mut misses);

        // The Board, over the panes.
        view.update(cx, |ws, cx| {
            ws.open_overview(window, cx);
        });
        look(window, cx, "the Board", &[], &mut misses);
        view.update(cx, |ws, cx| ws.close_overview(window, cx));
        crate::widgets::advance_clock(std::time::Duration::from_millis(600));
        window.render_frame(cx);

        assert!(
            misses.is_empty(),
            "controls of the window that are under {} points a side, in the box that the pointer finds them in (`controls::hit_box` and `hit_tall` pad one without moving what is beside it, a row of a menu is `MENU_ROW` high):\n{misses}",
            crate::controls::HIT
        );
    })
    .unwrap();
}
