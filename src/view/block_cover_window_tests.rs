//! The buttons of a command block belong to the pointer that is ON the block: while something that blocks the pointer (a float's frame is
//! `occlude`d, as a menu and the palette are) lies over the pane where the pointer is, the block is not lit. They used to go out only with the
//! next move over the pane, which a pointer that goes INTO a float is not making, and which a float that lands over a pointer at rest never
//! makes: the copy and more buttons of the block under it stayed lit.
//! A window of GPUI's test platform holds one pane that has a block and, over part of it, a frame that blocks the pointer as a float does.

use super::*;
use crate::osc::{self, Taps};
use crate::session::Session;
use crate::theme::Appearance;
use crate::wire::{PaneInfo, pane_info_for_test};
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Modifiers, PlatformInput, TestAppContext};

/// The window's one view: the pane, and over `cover` a frame that blocks the pointer.
struct Stage {
    view: Entity<TerminalView>,
    cover: Option<Bounds<Pixels>>,
}

impl Render for Stage {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().relative().child(self.view.clone()).when_some(self.cover, |root, at| {
            root.child(div().absolute().left(at.origin.x).top(at.origin.y).w(at.size.width).h(at.size.height).occlude())
        })
    }
}

struct Scene {
    handle: AnyWindowHandle,
    stage: Entity<Stage>,
    terminal: Entity<Terminal>,
    view: Entity<TerminalView>,
    parser: Processor<StdSyncHandler>,
    taps: Taps,
}

impl Scene {
    /// A pane that has run one command that printed five lines, and is drawn.
    fn open(cx: &mut TestAppContext) -> Scene {
        let session = Session::connect(false).expect("a server inside the test");
        session.close();
        let info = PaneInfo { cwd: Some("/Users/me/project".into()), ..pane_info_for_test(87) };
        let theme = Theme::new(Appearance::Dark);
        let terminal = cx.update(|cx| cx.new(|cx| Terminal::attach(&session, &info, theme.term, cx)));
        session.unregister(87);
        let (handle, stage) = cx.update(|cx| {
            gpui_kit::init(cx);
            gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
                let view = cx.new(|cx| TerminalView::new(terminal.clone(), theme, px(13.0), window, cx));
                cx.new(|_| Stage { view, cover: None })
            })
            .expect("a window")
        });
        let view = cx.update(|cx| stage.read(cx).view.clone());
        let mut scene = Scene { handle, stage, terminal, view, parser: Processor::new(), taps: Taps::default() };
        scene.feed(cx, "\x1b]133;A\x07~/proj main\r\n$ \x1b]133;B\x07seq 1 5\r\n");
        scene.taps.now = Some(9_700_001);
        scene.feed(cx, "\x1b]133;C\x071\r\n2\r\n3\r\n4\r\n5\r\n");
        scene.taps.now = Some(9_700_051);
        scene.feed(cx, "\x1b]133;D;0\x07\x1b]133;A\x07~/proj main\r\n$ \x1b]133;B\x07");
        scene.draw(cx);
        scene
    }

    /// What the shell prints, as the screen takes it, with its marks.
    fn feed(&mut self, cx: &mut TestAppContext, text: &str) {
        let (parser, taps) = (&mut self.parser, &mut self.taps);
        cx.update(|cx| {
            self.terminal.update(cx, |terminal, _| {
                osc::advance(parser, &mut *terminal.term.lock(), taps, None, text.as_bytes());
                terminal.grid_changed();
            });
        });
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

    /// A point on the first row of the block, `share` of the way across the pane.
    fn on_the_block(&self, cx: &mut TestAppContext, share: f32) -> (f32, f32) {
        cx.update(|cx| {
            let view = self.view.read(cx);
            let (first, _) = *view.block_spans.first().expect("the pane has a block in view");
            let at = view.geometry;
            (
                f32::from(at.bounds.origin.x) + f32::from(at.bounds.size.width) * share,
                f32::from(at.bounds.origin.y) + f32::from(at.cell.height) * (first as f32 + 0.5),
            )
        })
    }

    /// The row of the block that is lit, none when no block is.
    fn lit(&self, cx: &mut TestAppContext) -> Option<i32> {
        cx.update(|cx| self.view.read(cx).hover_block)
    }

    /// A frame that blocks the pointer lands over the right half of the pane, or goes.
    fn cover(&self, cx: &mut TestAppContext, over: bool) {
        let viewport = cx.update_window(self.handle, |_, window, _| window.viewport_size()).expect("the window is open");
        let middle = self.on_the_block(cx, 0.5).0;
        let at = over.then(|| Bounds::new(point(px(middle), px(0.0)), size(viewport.width - px(middle), viewport.height)));
        cx.update(|cx| {
            self.stage.update(cx, |stage, cx| {
                stage.cover = at;
                cx.notify();
            })
        });
        self.draw(cx);
    }

    /// The pointer moves to the first row of the block, `share` of the way across the pane.
    fn move_over(&self, cx: &mut TestAppContext, share: f32) {
        let at = self.on_the_block(cx, share);
        self.move_to(cx, at);
    }
}

#[gpui_kit::test]
fn the_buttons_of_a_block_light_while_the_pointer_is_on_it_and_a_frame_that_does_not_take_the_pointer_leaves_them(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let scene = Scene::open(cx);
    assert_eq!(scene.lit(cx), None, "nothing is lit before the pointer comes");
    scene.move_over(cx, 0.2);
    let first = scene.lit(cx).expect("the pointer on the block lights it");
    // A frame over the other half of the pane does not touch the pointer, which is on the left.
    scene.cover(cx, true);
    assert_eq!(scene.lit(cx), Some(first), "a frame that is not over the pointer does not put the block out");
    scene.move_over(cx, 0.3);
    assert_eq!(scene.lit(cx), Some(first), "and the pointer on the part that is not covered keeps lighting it");
}

#[gpui_kit::test]
fn a_pointer_that_goes_into_a_float_over_the_pane_puts_the_block_under_it_out(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let scene = Scene::open(cx);
    scene.cover(cx, true);
    scene.move_over(cx, 0.2);
    let first = scene.lit(cx).expect("the pointer on the part of the block that is not covered lights it");
    // The pointer crosses to the right, into the frame: it is still over the pane's own rows, and no longer on the pane.
    scene.move_over(cx, 0.75);
    assert_eq!(scene.lit(cx), None, "the pointer is on the float, so the block under the float is not lit");
    // And back out of it, the block lights again.
    scene.move_over(cx, 0.25);
    assert_eq!(scene.lit(cx), Some(first));
}

#[gpui_kit::test]
fn a_float_that_lands_over_the_pointer_at_rest_puts_the_block_under_it_out_with_no_move(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let scene = Scene::open(cx);
    scene.move_over(cx, 0.75);
    let first = scene.lit(cx).expect("the pointer on the block lights it");
    // The float lands where the pointer rests. The pointer does not move.
    scene.cover(cx, true);
    assert_eq!(scene.lit(cx), None, "the frame that lands over the pointer puts the block out");
    // The float goes: the block waits for the pointer to move, and then lights as it did.
    scene.cover(cx, false);
    scene.move_over(cx, 0.74);
    assert_eq!(scene.lit(cx), Some(first));
}
