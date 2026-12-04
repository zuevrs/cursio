//! The doors of the lenses over a command block's output (`terminal.lens_json`, `lens_stacktrace`, `lens_long`) in a window of GPUI's test platform:
//! a block that printed JSON or a stack trace offers its lens while the lens's switch is on and none while it is off, a lens that is at work on a block
//! keeps the line that undoes it whatever the switch says, and the door of a long output follows its fold. What a block offers is read from the
//! ticks as `mask_lenses` leaves them; what each lens makes of a block's text is pinned in `cmdblocks`.

use super::*;
use crate::blocks::OutputLens;
use crate::config::LensDoors;
use crate::osc::{self, Taps};
use crate::probe::WindowGuard;
use crate::session::Session;
use crate::theme::Appearance;
use crate::wire::PaneInfo;
use crate::testkit::wire::pane_info_for_test;
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

struct Scene {
    _guard: WindowGuard,
    handle: AnyWindowHandle,
    view: Entity<TerminalView>,
    started: u64,
}

impl Scene {
    /// A pane whose one command, which began at `started` (that number is the block's name), printed `output`, and is drawn.
    fn open(cx: &mut TestAppContext, started: u64, output: &str) -> Scene {
        let guard = crate::probe::lock_window();
        let session = Session::connect(false).expect("a server inside the test");
        session.close();
        let info = PaneInfo { cwd: Some("/Users/me/project".into()), ..pane_info_for_test(89) };
        let theme = Theme::new(Appearance::Dark);
        let terminal = cx.update(|cx| cx.new(|cx| Terminal::attach(&session, &info, theme.term, cx)));
        session.unregister(89);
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
        feed(cx, None, "\x1b]133;A\x07~/proj main\r\n$ \x1b]133;B\x07run\r\n");
        feed(cx, Some(started), "\x1b]133;C\x07");
        feed(cx, Some(started), output);
        feed(cx, Some(started + 50), "\x1b]133;D;0\x07\x1b]133;A\x07~/proj main\r\n$ \x1b]133;B\x07");
        let scene = Scene { _guard: guard, handle, view, started };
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

    /// The block as the text of its output reads, before any door is asked.
    fn read_lens(&self, cx: &mut TestAppContext) -> Option<OutputLens> {
        cx.update(|cx| {
            let (ticks, _, _) = self.view.read(cx).visible_ticks(cx);
            ticks.into_iter().find(|tick| tick.started == Some(self.started)).expect("the block is in view").lens
        })
    }

    fn doors(&self, cx: &mut TestAppContext, doors: LensDoors) {
        cx.update(|cx| self.view.update(cx, |view, cx| view.set_lenses(doors, cx)));
    }

    /// The lens is put to work on the block, as a press on its line does.
    fn work(&self, cx: &mut TestAppContext, lens: OutputLens) {
        cx.update(|cx| self.view.update(cx, |view, _| view.active_lenses.insert(self.started as i64, (lens, String::new())).is_none()));
    }

    fn rest(&self, cx: &mut TestAppContext) {
        cx.update(|cx| self.view.update(cx, |view, _| view.active_lenses.remove(&(self.started as i64))));
    }
}

const JSON: &str = "{\"name\":\"cursio\",\"tags\":[1,2,3]}\r\n";
const TRACE: &str = "Traceback (most recent call last):\r\n  File \"app.py\", line 3, in <module>\r\nValueError: no\r\n";

#[gpui_kit::test]
fn a_block_that_printed_json_has_its_lens_while_the_switch_is_on_and_none_while_it_is_off(cx: &mut TestAppContext) {
    let scene = Scene::open(cx, 9_800_001, JSON);
    assert_eq!(scene.read_lens(cx), Some(OutputLens::Json), "the text reads as JSON");
    assert_eq!(scene.block(cx).lens, Some(OutputLens::Json), "every door is open at the start");

    scene.doors(cx, LensDoors { json: false, ..LensDoors::default() });
    assert_eq!(scene.block(cx).lens, None, "with the switch off the block has no line for the lens");
    assert_eq!(scene.read_lens(cx), Some(OutputLens::Json), "and the text is still what it was: only the door is shut");

    scene.doors(cx, LensDoors { stacktrace: false, long: false, ..LensDoors::default() });
    assert_eq!(scene.block(cx).lens, Some(OutputLens::Json), "the switches of the others do not shut this one");

    scene.doors(cx, LensDoors::default());
    assert_eq!(scene.block(cx).lens, Some(OutputLens::Json), "turned on again, the door is back at the next frame");
}

#[gpui_kit::test]
fn a_block_that_printed_a_stack_trace_has_its_lens_by_the_same_rule(cx: &mut TestAppContext) {
    let scene = Scene::open(cx, 9_800_101, TRACE);
    assert_eq!(scene.read_lens(cx), Some(OutputLens::Stacktrace), "the text reads as a stack trace");
    assert_eq!(scene.block(cx).lens, Some(OutputLens::Stacktrace));
    scene.doors(cx, LensDoors { stacktrace: false, ..LensDoors::default() });
    assert_eq!(scene.block(cx).lens, None, "with its switch off the block has no line for the lens");
    scene.doors(cx, LensDoors { json: false, long: false, ..LensDoors::default() });
    assert_eq!(scene.block(cx).lens, Some(OutputLens::Stacktrace), "the switches of the others do not shut this one");
}

/// A lens that is at work keeps the line that undoes it while its switch is off, and the line goes when the lens does.
fn at_work_keeps_its_line(cx: &mut TestAppContext, started: u64, output: &str, lens: OutputLens) {
    let scene = Scene::open(cx, started, output);
    let off = LensDoors { json: false, stacktrace: false, long: false };
    scene.doors(cx, off);
    assert_eq!(scene.block(cx).lens, None, "{lens:?}: no door while it is shut and not at work");
    scene.work(cx, lens);
    assert_eq!(scene.block(cx).lens, Some(lens), "{lens:?}: it is at work, so the way back from it is there");
    scene.rest(cx);
    assert_eq!(scene.block(cx).lens, None, "{lens:?}: put back to the raw text, the door is shut again");
}

#[gpui_kit::test]
fn a_json_lens_that_is_at_work_keeps_the_line_that_undoes_it_with_its_switch_off(cx: &mut TestAppContext) {
    at_work_keeps_its_line(cx, 9_800_201, JSON, OutputLens::Json);
}

#[gpui_kit::test]
fn a_stacktrace_lens_that_is_at_work_keeps_the_line_that_undoes_it_with_its_switch_off(cx: &mut TestAppContext) {
    at_work_keeps_its_line(cx, 9_800_301, TRACE, OutputLens::Stacktrace);
}

#[gpui_kit::test]
fn the_door_of_a_long_output_follows_the_fold_of_that_block(cx: &mut TestAppContext) {
    let output: String = (1..=400).map(|n| format!("{n}\r\n")).collect();
    let scene = Scene::open(cx, 9_800_401, &output);
    let key = scene.started as i64;
    let shown = |cx: &mut TestAppContext, scene: &Scene| cx.update(|cx| scene.view.read(cx).lens_shown(OutputLens::Long, key, cx));
    assert!(shown(cx, &scene), "the switch is on at the start");
    scene.doors(cx, LensDoors { long: false, ..LensDoors::default() });
    assert!(!shown(cx, &scene), "with the switch off a long output that is whole has no door");
    // The fold is made as the palette's command makes it, and the block that is folded keeps the line that shows it whole.
    scene.doors(cx, LensDoors::default());
    assert!(cx.update(|cx| scene.view.update(cx, |view, cx| view.fold_long_output(cx))), "the block is long enough to fold");
    scene.doors(cx, LensDoors { long: false, ..LensDoors::default() });
    assert!(shown(cx, &scene), "the block is folded, so its way back stays with the switch off");
    cx.update(|cx| scene.view.update(cx, |view, cx| view.set_fold(key as u64, Some(false), cx)));
    assert!(!shown(cx, &scene), "shown whole again, the door is shut again");
}
