//! The tree lens and the listing lens in a window of GPUI's test platform: a block of `cargo tree` or `ls -l` has its lens whatever the switches of the
//! other lenses say; asked for, the tree is drawn a row for each line of it where the rows of the grid are, a press on a line that has lines under it
//! closes and opens it, a table is laid over the block, and a block whose text is none of the shapes the lens knows says so, in the pane's corner, and
//! shows nothing. What each text reads as is pinned in `cmdblocks`.

use super::*;
use crate::blocks::OutputLens;
use crate::config::LensDoors;
use crate::osc::{self, Taps};
use crate::probe::{WindowGuard, centre, drawn_of};
use crate::session::Session;
use crate::theme::Appearance;
use crate::wire::PaneInfo;
use crate::testkit::wire::pane_info_for_test;
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Modifiers, PlatformInput, TestAppContext};
use std::cell::RefCell;
use std::rc::Rc;

struct Scene {
    _guard: WindowGuard,
    handle: AnyWindowHandle,
    terminal: Entity<Terminal>,
    view: Entity<TerminalView>,
    started: u64,
    /// What the pane said in its corner (`TerminalViewEvent::Said`).
    said: Rc<RefCell<Vec<String>>>,
    _watch: Subscription,
}

impl Scene {
    /// A pane whose one command, which began at `started` (that number is the block's name), was `command` and printed `output`, and is drawn.
    fn open(cx: &mut TestAppContext, started: u64, command: &str, output: &str) -> Scene {
        let guard = crate::probe::lock_window();
        let session = Session::connect(false).expect("a server inside the test");
        session.close();
        let info = PaneInfo { cwd: Some("/Users/me/project".into()), scrollback: 20_000, ..pane_info_for_test(88) };
        let theme = Theme::new(Appearance::Dark);
        let terminal = cx.update(|cx| cx.new(|cx| Terminal::attach(&session, &info, theme.term, cx)));
        session.unregister(88);
        let (handle, view) = cx.update(|cx| {
            gpui_kit::init(cx);
            gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
                cx.new(|cx| TerminalView::new(terminal.clone(), theme, px(13.0), window, cx))
            })
            .expect("a window")
        });
        // The pane's own history of the test is 100 rows, which would let the marks of a long block go before it is asked for.
        cx.update(|cx| terminal.update(cx, |terminal, _| terminal.term.lock().grid_mut().update_history(20_000)));
        let (mut parser, mut taps) = (Processor::<StdSyncHandler>::new(), Taps::default());
        // `now` is what the clock of the marks says when the text comes: a block is named by the time its output began.
        let mut feed = |cx: &mut TestAppContext, now: Option<u64>, text: &str| {
            cx.update(|cx| {
                terminal.update(cx, |terminal, _| {
                    taps.now = now;
                    osc::advance(&mut parser, &mut *terminal.term.lock(), &mut taps, None, text.as_bytes());
                    terminal.grid_changed();
                });
            });
        };
        feed(cx, None, &format!("\x1b]133;A\x07~/proj main\r\n$ \x1b]133;B\x07{command}\r\n"));
        feed(cx, Some(started), "\x1b]133;C\x07");
        feed(cx, Some(started), &output.replace('\n', "\r\n"));
        feed(cx, Some(started + 50), "\x1b]133;D;0\x07\x1b]133;A\x07~/proj main\r\n$ \x1b]133;B\x07");
        let said = Rc::new(RefCell::new(Vec::new()));
        let watch = cx.update(|cx| {
            let said = said.clone();
            cx.subscribe(&view, move |_, event: &TerminalViewEvent, _| {
                if let TerminalViewEvent::Said(words) = event {
                    said.borrow_mut().push(words.clone());
                }
            })
        });
        let scene = Scene { _guard: guard, handle, terminal, view, started, said, _watch: watch };
        scene.draw(cx);
        scene
    }

    /// Two frames are drawn, so that what the first one laid out is where the second finds it.
    fn draw(&self, cx: &mut TestAppContext) {
        cx.update_window(self.handle, |_, window, cx| {
            window.render_frame(cx);
            window.render_frame(cx);
        })
        .expect("the window is open");
    }

    /// The block as the pane offers it, with the doors that it has now.
    fn block(&self, cx: &mut TestAppContext) -> Tick {
        cx.update(|cx| {
            let view = self.view.read(cx);
            let (mut ticks, _, _) = view.visible_ticks(cx);
            view.mask_lenses(&mut ticks, cx);
            ticks.into_iter().find(|tick| tick.started == Some(self.started)).expect("the block is in view")
        })
    }

    fn key(&self) -> i64 {
        self.started as i64
    }

    /// The lens asked for on the block, as the palette's command asks for it, and the frame after it.
    fn ask(&self, cx: &mut TestAppContext, lens: OutputLens) {
        let tick = self.block(cx);
        cx.update(|cx| self.view.update(cx, |view, cx| view.toggle_block_lens(TerminalView::block_key(&tick), tick.line, lens, cx)));
        self.draw(cx);
    }

    /// The tree at work on the block, as text, as it stands.
    fn tree(&self, cx: &mut TestAppContext) -> Option<String> {
        cx.update(|cx| self.view.read(cx).trees.get(&self.key()).map(|open| open.tree.text(&open.closed)))
    }

    /// The table at work on the block, as text.
    fn table(&self, cx: &mut TestAppContext) -> Option<String> {
        cx.update(|cx| self.view.read(cx).active_lenses.get(&self.key()).map(|(_, text)| text.clone()))
    }

    fn said(&self) -> Vec<String> {
        self.said.borrow().clone()
    }

    /// The left button, pressed and let go in the middle of what the probe `name` drew.
    fn press(&self, cx: &mut TestAppContext, name: &str) {
        let (x, y) = centre(name).unwrap_or_else(|| panic!("{name} is not drawn"));
        cx.update_window(self.handle, |_, window, cx| {
            let position = point(px(x), px(y));
            window.dispatch_event(
                PlatformInput::MouseMove(gpui_kit::MouseMoveEvent { position, pressed_button: None, modifiers: Modifiers::none() }),
                cx,
            );
            window.dispatch_event(
                PlatformInput::MouseDown(MouseDownEvent { button: MouseButton::Left, position, modifiers: Modifiers::none(), click_count: 1, first_mouse: false }),
                cx,
            );
            window.dispatch_event(
                PlatformInput::MouseUp(MouseUpEvent { button: MouseButton::Left, position, modifiers: Modifiers::none(), click_count: 1 }),
                cx,
            );
        })
        .expect("the window is open");
        self.draw(cx);
    }

    /// How many rows of the tree are drawn: the probes `block-tree-row-0-N` that the last frame made.
    fn drawn_rows(&self, count_up_to: usize) -> usize {
        (0..count_up_to).take_while(|n| drawn_of(&format!("block-tree-row-0-{n}")).is_some()).count()
    }
}

const TREE: &str = "cursio v0.1.0\n├── anyhow v1.0.80\n└── serde v1.0.200\n    └── serde_derive v1.0.200\n";
const LISTING: &str = "total 16\ndrwxr-xr-x   5 me  staff   160 Oct 30 12:01 src\n-rw-r--r--@  1 me  staff  1234 Oct  3  2025 Cargo.toml\n";

/// The lines of `wide(count)`: a root, and `count` lines under it that have three under each.
fn wide(count: usize) -> String {
    let mut text = String::from("root v1.0.0\n");
    for dep in 0..count {
        let last = dep + 1 == count;
        text.push_str(&format!("{}── dep{dep} v1.0.0\n", if last { "└" } else { "├" }));
        for sub in 0..3 {
            text.push_str(&format!("{}   {}── sub{dep}-{sub} v1.0.0\n", if last { " " } else { "│" }, if sub == 2 { "└" } else { "├" }));
        }
    }
    text
}

#[gpui_kit::test]
fn a_tree_that_was_asked_for_is_a_row_for_each_line_and_a_press_closes_and_opens_a_branch(cx: &mut TestAppContext) {
    let scene = Scene::open(cx, 9_910_001, "cargo tree", TREE);
    assert_eq!(scene.block(cx).lens, Some(OutputLens::Tree), "the command line says it may be a tree");
    assert_eq!(scene.drawn_rows(8), 0, "nothing is drawn until the lens is asked for");
    assert_eq!(scene.tree(cx), None);

    scene.ask(cx, OutputLens::Tree);
    let whole = "\u{25be} cursio v0.1.0\n    anyhow v1.0.80\n  \u{25be} serde v1.0.200\n      serde_derive v1.0.200";
    assert_eq!(scene.tree(cx).as_deref(), Some(whole));
    assert_eq!(scene.drawn_rows(8), 4, "a row for each of the four lines");
    assert_eq!(scene.said(), Vec::<String>::new());
    // The rows are one cell high, one under the other, where the rows of the grid are.
    let cell_h = cx.update(|cx| f32::from(scene.view.read(cx).geometry.cell.height));
    let (first, second) = (drawn_of("block-tree-row-0-0").expect("row 0"), drawn_of("block-tree-row-0-1").expect("row 1"));
    assert!((second.1 - first.1 - cell_h).abs() < 1.0, "{first:?} {second:?} in rows of {cell_h}");
    assert!((first.3 - cell_h).abs() < 1.0, "a row is as high as a cell: {first:?}");

    // A press on serde, which has a line under it, closes it: the line under it goes, and the triangle points to the right.
    scene.press(cx, "block-tree-row-0-2");
    assert_eq!(scene.tree(cx).as_deref(), Some("\u{25be} cursio v0.1.0\n    anyhow v1.0.80\n  \u{25b8} serde v1.0.200"));
    assert_eq!(scene.drawn_rows(8), 3);
    // A press on a line that has none under it does nothing.
    scene.press(cx, "block-tree-row-0-1");
    assert_eq!(scene.drawn_rows(8), 3);
    assert_eq!(scene.tree(cx).as_deref(), Some("\u{25be} cursio v0.1.0\n    anyhow v1.0.80\n  \u{25b8} serde v1.0.200"));
    // The same press opens it again.
    scene.press(cx, "block-tree-row-0-2");
    assert_eq!(scene.tree(cx).as_deref(), Some(whole));
    assert_eq!(scene.drawn_rows(8), 4);
    // The root closes everything under it.
    scene.press(cx, "block-tree-row-0-0");
    assert_eq!(scene.tree(cx).as_deref(), Some("\u{25b8} cursio v0.1.0"));
    assert_eq!(scene.drawn_rows(8), 1);

    // Asked for again, the lens goes, and its rows with it.
    scene.ask(cx, OutputLens::Tree);
    assert_eq!(scene.tree(cx), None);
    assert_eq!(scene.drawn_rows(8), 0);
}

/// The lens of a program has no switch: the block has it with every door that has one shut, and the way back from it stays while it is at work.
fn keeps_its_line(cx: &mut TestAppContext, started: u64, command: &str, output: &str, lens: OutputLens) {
    let off = LensDoors { json: false, stacktrace: false, long: false };
    let scene = Scene::open(cx, started, command, output);
    cx.update(|cx| scene.view.update(cx, |view, cx| view.set_lenses(off, cx)));
    assert_eq!(scene.block(cx).lens, Some(lens), "{command}: these lenses have no switch");
    scene.ask(cx, lens);
    assert!(cx.update(|cx| scene.view.read(cx).lens_at_work(scene.key())), "{command}");
    assert_eq!(scene.block(cx).lens, Some(lens), "{command}: and it keeps the line that takes it away");
    scene.ask(cx, lens);
    assert!(!cx.update(|cx| scene.view.read(cx).lens_at_work(scene.key())), "{command}");
}

#[gpui_kit::test]
fn the_tree_lens_of_cargo_tree_is_on_the_block_with_every_other_door_shut(cx: &mut TestAppContext) {
    keeps_its_line(cx, 9_911_001, "cargo tree", TREE, OutputLens::Tree);
}

#[gpui_kit::test]
fn the_table_lens_of_ls_l_is_on_the_block_with_every_other_door_shut(cx: &mut TestAppContext) {
    keeps_its_line(cx, 9_911_101, "ls -l", LISTING, OutputLens::Listing);
}

#[gpui_kit::test]
fn the_tree_lens_of_npm_why_is_on_the_block_with_every_other_door_shut(cx: &mut TestAppContext) {
    keeps_its_line(cx, 9_911_201, "npm why serde", TREE, OutputLens::Tree);
}

#[gpui_kit::test]
fn a_listing_that_was_asked_for_is_a_table_over_the_block_and_goes_when_it_is_asked_for_again(cx: &mut TestAppContext) {
    let scene = Scene::open(cx, 9_912_001, "ls -l", LISTING);
    assert_eq!(scene.block(cx).lens, Some(OutputLens::Listing));
    assert_eq!(scene.table(cx), None);
    scene.ask(cx, OutputLens::Listing);
    let table = scene.table(cx).expect("the table is at work");
    let line = |name: &str, size: &str, date: &str| format!("{name:<10}  {size:>4}  {date}");
    assert_eq!(
        table,
        [line("NAME", "SIZE", "MODIFIED"), line("src/", "160", "Oct 30 12:01"), line("Cargo.toml", "1234", "Oct 3 2025")].join("\n")
    );
    assert_eq!(scene.said(), Vec::<String>::new());
    scene.ask(cx, OutputLens::Listing);
    assert_eq!(scene.table(cx), None, "the same line puts the text back");
}

#[gpui_kit::test]
fn a_block_of_cargo_tree_whose_text_is_no_tree_says_so_in_the_corner_and_shows_nothing(cx: &mut TestAppContext) {
    let scene = Scene::open(cx, 9_913_001, "cargo tree", "error: could not find `Cargo.toml` in `/tmp` or any parent directory\n");
    assert_eq!(scene.block(cx).lens, Some(OutputLens::Tree), "the line of the menu is told by the command");
    scene.ask(cx, OutputLens::Tree);
    assert_eq!(scene.said(), vec!["not a tree I know".to_string()]);
    assert_eq!(scene.tree(cx), None);
    assert_eq!(scene.drawn_rows(8), 0, "and no row is drawn");
    assert!(!cx.update(|cx| scene.view.read(cx).lens_at_work(scene.key())));
    scene.ask(cx, OutputLens::Tree);
    assert_eq!(scene.said().len(), 2, "asked again, it says so again: nothing was put to work that a second press would take away");
}

#[gpui_kit::test]
fn a_block_of_ls_l_whose_text_is_no_listing_says_so_in_the_corner_and_shows_nothing(cx: &mut TestAppContext) {
    let scene = Scene::open(cx, 9_913_101, "ls -l", "ls: nope: No such file or directory\n");
    assert_eq!(scene.block(cx).lens, Some(OutputLens::Listing));
    scene.ask(cx, OutputLens::Listing);
    assert_eq!(scene.said(), vec!["not a listing I know".to_string()]);
    assert_eq!(scene.table(cx), None);
    assert!(!cx.update(|cx| scene.view.read(cx).lens_at_work(scene.key())));
}

#[gpui_kit::test]
fn a_tree_of_hundreds_of_lines_is_made_only_as_far_as_the_pane_shows_and_starts_with_two_levels_open(cx: &mut TestAppContext) {
    let scene = Scene::open(cx, 9_914_001, "cargo tree", &wide(100));
    // The block's first row is far above the foot of the pane: it is in view when the pane is scrolled back to the top.
    cx.update(|cx| scene.terminal.update(cx, |terminal, _| terminal.term.lock().scroll_display(Scroll::Top)));
    scene.draw(cx);
    assert_eq!(scene.block(cx).lens, Some(OutputLens::Tree));
    scene.ask(cx, OutputLens::Tree);
    let (rows, pane_h, cell_h) = cx.update(|cx| {
        let view = scene.view.read(cx);
        (view.trees.get(&(scene.started as i64)).map(|open| open.tree.visible(&open.closed).len()), f32::from(view.geometry.bounds.size.height), f32::from(view.geometry.cell.height))
    });
    assert_eq!(rows, Some(101), "the root and the hundred lines under it: the lines under those start closed");
    let drawn = scene.drawn_rows(500);
    assert!(drawn >= 1 && (drawn as f32) <= pane_h / cell_h + 1.0, "{drawn} rows for a pane {pane_h} high of rows {cell_h} high");
    assert!(drawn < 101, "the lines below the pane are not made");
    // A line that is under the pane's foot is not there to press, and one that is there still closes.
    assert!(drawn_of("block-tree-row-0-100").is_none());
    scene.press(cx, "block-tree-row-0-1");
    assert_eq!(scene.tree(cx).map(|text| text.lines().count()), Some(104), "the first of the hundred lines was opened: three more lines");
}

/// What `ls -m` prints for `count` names: `per_row` of them on a line, a line that is full ending in the comma.
fn comma_names(count: usize, per_row: usize) -> String {
    let mut text = String::new();
    for n in 1..=count {
        text.push_str(&format!("file_{n:02}.txt"));
        if n < count {
            text.push_str(", ");
        }
        if n % per_row == 0 {
            text.push('\n');
        }
    }
    text.push('\n');
    text
}

#[gpui_kit::test]
fn the_table_of_ls_m_is_cut_at_its_blocks_five_rows_and_the_pane_s_side_and_covers_nothing_under_the_block(cx: &mut TestAppContext) {
    // His A994 on b1707 (b569: `view.rs`, the table of `ls -m` is not cut): the 40 names are a line each in the table, over the block's five rows.
    let scene = Scene::open(cx, 9_915_001, "ls -m", &comma_names(40, 9));
    assert_eq!(scene.block(cx).lens, Some(OutputLens::Listing), "`ls -m` is a listing");
    scene.ask(cx, OutputLens::Listing);
    let table = scene.table(cx).expect("the table is at work");
    assert!(table.lines().count() > 20, "the table has a line for each name, far more than the block's rows: {}", table.lines().count());
    let (cell_h, pane) = cx.update(|cx| {
        let view = scene.view.read(cx);
        (f32::from(view.geometry.cell.height), view.geometry.bounds)
    });
    let card = (0..8).find_map(|at| drawn_of(&format!("block-lens-view-{at}"))).expect("the card of the table is drawn");
    let rows = 5.0;
    assert!((card.3 - rows * cell_h).abs() <= 0.5, "the card is the block's {rows} rows of {cell_h}, not {} high: it covers what is under the block otherwise", card.3);
    assert!(card.0 + card.2 <= f32::from(pane.origin.x) + f32::from(pane.size.width) + 0.5, "the card does not go past the pane's side: {card:?} {pane:?}");
}
