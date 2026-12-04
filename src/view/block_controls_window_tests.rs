//! What stands on a command block, in a window of GPUI's test platform. The pointer on a block draws no buttons on it, whether the block ended
//! well or failed: the Copy, Rerun and More that stood at the right edge of its first row (`block-copy`, `block-rerun`, `block-more`) are gone, and
//! with them the lists that two of them opened. A block that failed keeps its one chip, "Ask agent" (`block-fix-agent`), where there is an agent to
//! take it to, with the pointer on the block and with it away; a block that ended well has no chip.

use super::*;
use crate::osc::{self, Taps};
use crate::probe::{WindowGuard, drawn_of};
use crate::session::Session;
use crate::theme::Appearance;
use crate::wire::PaneInfo;
use crate::testkit::wire::pane_info_for_test;
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Modifiers, PlatformInput, TestAppContext};

/// The three buttons that stood on a block that the pointer was on. Each was drawn under its own name and under one that ended with the
/// number of its block (`block-copy-0`).
const BUTTONS: [&str; 3] = ["block-copy", "block-rerun", "block-more"];

/// The window's one view: the pane.
struct Stage {
    view: Entity<TerminalView>,
}

impl Render for Stage {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().relative().child(self.view.clone())
    }
}

struct Scene {
    _guard: WindowGuard,
    handle: AnyWindowHandle,
    view: Entity<TerminalView>,
}

impl Scene {
    /// A pane that has run two commands, `ls`, which ended well, and `cargo build`, which failed, and shows the prompt after them. There is an agent
    /// in the window that the failure could be taken to.
    fn open(cx: &mut TestAppContext) -> Scene {
        let guard = crate::probe::lock_window();
        set_agent_around(true);
        let session = Session::connect(false).expect("a server inside the test");
        session.close();
        let info = PaneInfo { cwd: Some("/Users/me/project".into()), ..pane_info_for_test(85) };
        let theme = Theme::new(Appearance::Dark);
        let terminal = cx.update(|cx| cx.new(|cx| Terminal::attach(&session, &info, theme.term, cx)));
        session.unregister(85);
        let (handle, stage) = cx.update(|cx| {
            gpui_kit::init(cx);
            gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
                let view = cx.new(|cx| TerminalView::new(terminal.clone(), theme, px(13.0), window, cx));
                cx.new(|_| Stage { view })
            })
            .expect("a window")
        });
        let view = cx.update(|cx| stage.read(cx).view.clone());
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
        let prompt = "\x1b]133;A\x07~/proj main\r\n$ \x1b]133;B\x07";
        feed(cx, None, &format!("{prompt}ls\r\n"));
        feed(cx, Some(9_920_001), "\x1b]133;C\x07Cargo.toml\r\nsrc\r\n");
        feed(cx, Some(9_920_051), &format!("\x1b]133;D;0\x07{prompt}cargo build\r\n"));
        feed(cx, Some(9_920_101), "\x1b]133;C\x07error: could not compile `cursio`\r\n");
        feed(cx, Some(9_920_151), &format!("\x1b]133;D;101\x07{prompt}"));
        let scene = Scene { _guard: guard, handle, view };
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

    /// The pointer moves to this point of the window, through the real input path.
    fn move_to(&self, cx: &mut TestAppContext, (x, y): (f32, f32)) {
        cx.update_window(self.handle, |_, window, cx| {
            window.dispatch_event(
                PlatformInput::MouseMove(gpui_kit::MouseMoveEvent { position: point(px(x), px(y)), pressed_button: None, modifiers: Modifiers::none() }),
                cx,
            );
        })
        .expect("the window is open");
    }

    /// The row that the `at`th block in view began on.
    fn first_row(&self, cx: &mut TestAppContext, at: usize) -> i32 {
        cx.update(|cx| self.view.read(cx).block_spans.get(at).expect("the pane has the block in view").0)
    }

    /// The pointer moves to the first row of the `at`th block in view, a third of the way across the pane: clear of the right edge, where its chip
    /// stands.
    fn move_onto(&self, cx: &mut TestAppContext, at: usize) {
        let first = self.first_row(cx, at);
        let place = cx.update(|cx| {
            let geometry = self.view.read(cx).geometry;
            (
                f32::from(geometry.bounds.origin.x) + f32::from(geometry.bounds.size.width) / 3.0,
                f32::from(geometry.bounds.origin.y) + f32::from(geometry.cell.height) * (first as f32 + 0.5),
            )
        });
        self.move_to(cx, place);
        self.draw(cx);
    }

    /// The row of the block that is lit, none when no block is.
    fn lit(&self, cx: &mut TestAppContext) -> Option<i32> {
        cx.update(|cx| self.view.read(cx).hover_block)
    }
}

impl Drop for Scene {
    /// The agent that was said to be in the window goes, for the test that runs next on this thread.
    fn drop(&mut self) {
        set_agent_around(false);
    }
}

/// Which of the buttons that stood on a block are drawn now, under either of their names for the `at`th block.
fn buttons_drawn(at: usize) -> Vec<String> {
    BUTTONS
        .into_iter()
        .flat_map(|name| [name.to_string(), format!("{name}-{at}")])
        .filter(|name| drawn_of(name).is_some())
        .collect()
}

#[gpui_kit::test]
fn the_pointer_on_a_block_that_ended_well_or_failed_finds_no_copy_rerun_or_more_and_the_failed_block_keeps_ask_agent(cx: &mut TestAppContext) {
    let scene = Scene::open(cx);
    assert!(drawn_of("block-fix-agent").is_some() && drawn_of("block-fix-1").is_some(), "at rest the block that failed has its chip");
    assert!(drawn_of("block-fix-0").is_none(), "and the block that ended well has none");
    assert_eq!(scene.lit(cx), None, "no block is lit before the pointer comes");

    for (at, ended) in [(0, "ended well"), (1, "failed")] {
        scene.move_onto(cx, at);
        assert_eq!(scene.lit(cx), Some(scene.first_row(cx, at)), "the pointer is on the block that {ended}, which is where its buttons stood");
        assert_eq!(buttons_drawn(at), Vec::<String>::new(), "the block that {ended} has buttons on it with the pointer on it");
        assert!(drawn_of("block-fix-agent").is_some() && drawn_of("block-fix-1").is_some(), "the block that failed keeps its chip while the pointer is on the block that {ended}");
        assert!(drawn_of("block-fix-0").is_none(), "and the block that ended well has none");
    }
}
