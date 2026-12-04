//! The room round the text of a pane (`terminal.padding_x`) and the strip of a command block, which is drawn in what there is of that room left of
//! the text: all of its twelve points where the padding is twelve or more, what the padding is where that is less, and none under six points.
//! A window of GPUI's test platform holds one pane that has a block, in a frame that leaves room at its left.

use super::*;
use crate::osc::{self, Taps};
use crate::probe::WindowGuard;
use crate::session::Session;
use crate::theme::Appearance;
use crate::wire::PaneInfo;
use crate::testkit::wire::pane_info_for_test;
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// The window's one view, with thirty points of room before it, so that a strip left of the text is inside the window.
struct Stage {
    view: Entity<TerminalView>,
}

impl Render for Stage {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().relative().pl(px(30.0)).child(self.view.clone())
    }
}

struct Scene {
    _guard: WindowGuard,
    handle: AnyWindowHandle,
    view: Entity<TerminalView>,
}

impl Scene {
    /// A pane that has run one command that printed five lines, with this padding, and is drawn.
    fn open(cx: &mut TestAppContext, padding: f32) -> Scene {
        let guard = crate::probe::lock_window();
        let session = Session::connect(false).expect("a server inside the test");
        session.close();
        let info = PaneInfo { cwd: Some("/Users/me/project".into()), ..pane_info_for_test(88) };
        let theme = Theme::new(Appearance::Dark);
        let terminal = cx.update(|cx| cx.new(|cx| Terminal::attach(&session, &info, theme.term, cx)));
        session.unregister(88);
        let (handle, stage) = cx.update(|cx| {
            gpui_kit::init(cx);
            gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
                let view = cx.new(|cx| TerminalView::new(terminal.clone(), theme, px(13.0), window, cx));
                cx.new(|_| Stage { view })
            })
            .expect("a window")
        });
        let view = cx.update(|cx| stage.read(cx).view.clone());
        cx.update(|cx| view.update(cx, |view, cx| view.set_padding(padding, cx)));
        let (mut parser, mut taps) = (Processor::<StdSyncHandler>::new(), Taps::default());
        let mut feed = |cx: &mut TestAppContext, text: &str| {
            cx.update(|cx| {
                terminal.update(cx, |terminal, _| {
                    osc::advance(&mut parser, &mut *terminal.term.lock(), &mut taps, None, text.as_bytes());
                    terminal.grid_changed();
                });
            });
        };
        feed(cx, "\x1b]133;A\x07~/proj main\r\n$ \x1b]133;B\x07seq 1 5\r\n");
        feed(cx, "\x1b]133;C\x071\r\n2\r\n3\r\n4\r\n5\r\n");
        feed(cx, "\x1b]133;D;0\x07\x1b]133;A\x07~/proj main\r\n$ \x1b]133;B\x07");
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

    /// The box of the strip of the first block, if one is drawn: `(x, width)`.
    fn strip(&self) -> Option<(f32, f32)> {
        let all = crate::probe::all();
        let (_, spot) = all.lines().find_map(|line| {
            let (name, rest) = line.split_once(": ")?;
            name.starts_with("block-gutter-").then(|| (name.to_string(), rest.to_string()))
        })?;
        let mut numbers = spot.split_whitespace().filter_map(|number| number.parse::<f32>().ok());
        let x = numbers.next()?;
        numbers.next()?;
        Some((x, numbers.next()?))
    }

    /// Where the text of a row begins.
    fn text_left(&self, cx: &mut TestAppContext) -> f32 {
        cx.update(|cx| f32::from(self.view.read(cx).geometry.bounds.origin.x))
    }
}

#[gpui_kit::test]
fn the_strip_has_all_twelve_points_at_twelve_or_more_and_what_the_padding_is_where_it_is_less(cx: &mut TestAppContext) {
    let scene = Scene::open(cx, 12.0);
    for (padding, room) in [(12.0, 12.0), (24.0, 12.0), (16.0, 12.0), (8.0, 8.0), (6.0, 6.0)] {
        cx.update(|cx| scene.view.update(cx, |view, cx| view.set_padding(padding, cx)));
        scene.draw(cx);
        let (x, width) = scene.strip().unwrap_or_else(|| panic!("a pane with a padding of {padding} has the strip of its block"));
        assert!((width - room).abs() < 0.6, "padding {padding}: the strip is {room} points wide, and is {width}");
        let left = scene.text_left(cx);
        assert!((x + width - left).abs() < 1.1, "padding {padding}: the strip ends where the text begins ({left}): {x} + {width}");
    }
}

#[gpui_kit::test]
fn under_six_points_of_room_there_is_no_strip_and_the_pane_still_draws(cx: &mut TestAppContext) {
    let scene = Scene::open(cx, 5.0);
    for padding in [5.0, 2.0, 0.0] {
        cx.update(|cx| scene.view.update(cx, |view, cx| view.set_padding(padding, cx)));
        scene.draw(cx);
        assert!(scene.strip().is_none(), "padding {padding}: there is no room for a strip");
        assert!(cx.update(|cx| scene.view.read(cx).geometry.bounds.size.width) > px(100.0), "padding {padding}: the pane has its text");
    }
}

#[gpui_kit::test]
fn a_padding_that_changes_while_the_pane_is_open_is_taken_up_by_the_next_frame(cx: &mut TestAppContext) {
    let scene = Scene::open(cx, 12.0);
    assert!(scene.strip().is_some());
    cx.update(|cx| scene.view.update(cx, |view, cx| view.set_padding(0.0, cx)));
    scene.draw(cx);
    assert!(scene.strip().is_none(), "no room, no strip");
    cx.update(|cx| scene.view.update(cx, |view, cx| view.set_padding(12.0, cx)));
    scene.draw(cx);
    let (_, width) = scene.strip().expect("the room is back, and so is the strip");
    assert!((width - 12.0).abs() < 0.6, "{width}");
}

#[gpui_kit::test]
fn the_box_that_asks_the_pointer_is_the_pane_and_the_room_its_strip_has(cx: &mut TestAppContext) {
    let scene = Scene::open(cx, 12.0);
    let bounds = cx.update(|cx| scene.view.read(cx).geometry.bounds);
    for (padding, room) in [(0.0, 0.0), (5.0, 5.0), (12.0, 12.0), (24.0, 12.0)] {
        cx.update(|cx| scene.view.update(cx, |view, cx| view.set_padding(padding, cx)));
        let got = cx.update(|cx| scene.view.read(cx).strip_room());
        assert_eq!(got, room, "padding {padding}");
        let box_of = strip_bounds(bounds, got);
        assert_eq!(f32::from(box_of.origin.x), f32::from(bounds.origin.x) - room, "padding {padding}");
        assert_eq!(f32::from(box_of.size.width), f32::from(bounds.size.width) + room, "padding {padding}");
        assert_eq!(box_of.size.height, bounds.size.height);
    }
}
