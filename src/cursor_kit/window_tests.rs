//! The cursor as a pane's window paints it. The test platform draws no picture, so what is read is what the window was given to draw
//! (`Window::painted_quads`): the quads that lie in the cell of the cursor, with their size, their fill, their outline and their corner.
use super::*;
use crate::session::Session;
use crate::terminal::Terminal;
use crate::theme::{Appearance, Theme, to_hsla};
use crate::view::TerminalView;
use crate::widgets;
use crate::testkit::wire::pane_info_for_test;
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, TestAppContext, px};
use std::time::Duration;
use crate::testkit::small::ms;

/// One quad that the window was given inside the cell of the cursor, in points.
#[derive(Clone, Debug, PartialEq)]
struct Seen {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    fill: Option<Hsla>,
    border: f32,
    border_color: Hsla,
    radius: f32,
}

/// A window of one pane that has the keyboard, with a cursor after the three letters that were printed in it.
struct Pane {
    handle: AnyWindowHandle,
    terminal: Entity<Terminal>,
    view: Entity<TerminalView>,
    theme: Theme,
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.01
}

impl Pane {
    fn open(cx: &mut TestAppContext) -> Pane {
        let session = Session::connect(false).expect("a server inside the test");
        session.close();
        let info = pane_info_for_test(82);
        let theme = Theme::new(Appearance::Dark);
        let terminal = cx.update(|cx| cx.new(|cx| Terminal::attach(&session, &info, theme.term, cx)));
        session.unregister(82);
        let (handle, view) = cx.update(|cx| {
            gpui_kit::init(cx);
            gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
                cx.new(|cx| TerminalView::new(terminal.clone(), theme, px(13.0), window, cx))
            })
            .expect("a window")
        });
        let pane = Pane { handle, terminal, view, theme };
        pane.feed(cx, "abc");
        pane.give_the_keyboard(cx, true);
        pane
    }

    /// What the program prints, as the screen takes it.
    fn feed(&self, cx: &mut TestAppContext, text: &str) {
        cx.update(|cx| {
            self.terminal.update(cx, |terminal, _| {
                Processor::<StdSyncHandler>::new().advance(&mut *terminal.term.lock(), text.as_bytes());
            });
        });
    }

    /// The pane has the keyboard, or has lost it to something else in the window.
    fn give_the_keyboard(&self, cx: &mut TestAppContext, on: bool) {
        let focus = cx.update(|cx| self.view.read(cx).focus.clone());
        cx.update_window(self.handle, |_, window, cx| if on { window.focus(&focus, cx) } else { window.blur(cx) }).expect("the window is open");
    }

    /// What the window says of the cursor now (the keys of `[terminal]` as they are given to a pane).
    fn keys(&self, cx: &mut TestAppContext, keys: Keys) {
        cx.update(|cx| {
            self.view.update(cx, |view, cx| {
                view.cursor.keys = keys;
                cx.notify();
            })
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

    /// The cell that the cursor is on, as (x, y, width, height) in points.
    fn cell(&self, cx: &mut TestAppContext) -> (f32, f32, f32, f32) {
        cx.update(|cx| {
            let geometry = self.view.read(cx).geometry;
            let at = self.terminal.read(cx).term.lock().grid().cursor.point;
            let (w, h) = (f32::from(geometry.cell.width), f32::from(geometry.cell.height));
            (f32::from(geometry.bounds.origin.x) + at.column.0 as f32 * w, f32::from(geometry.bounds.origin.y) + at.line.0 as f32 * h, w, h)
        })
    }

    /// The quads of the last frame that lie inside the cursor's cell and are in the ink of the cursor, the accent or the quiet outline. The
    /// window cuts an outline whose inside is clear into four strips (top, bottom, left, right: each is a quad of the whole outline's bounds,
    /// clipped to its strip), so what is the same quad over again is told once.
    fn cursor_quads(&self, cx: &mut TestAppContext) -> Vec<Seen> {
        self.draw(cx);
        let (cx0, cy0, cw, ch) = self.cell(cx);
        let ink = [to_hsla(self.theme.term.cursor), self.theme.term.hollow_cursor()];
        cx.update_window(self.handle, |_, window, _| {
            let scale = window.scale_factor();
            window
                .painted_quads()
                .iter()
                .map(|quad| Seen {
                    x: quad.bounds.origin.x.0 / scale,
                    y: quad.bounds.origin.y.0 / scale,
                    w: quad.bounds.size.width.0 / scale,
                    h: quad.bounds.size.height.0 / scale,
                    fill: quad.background.as_solid(),
                    border: quad.border_widths.left.0 / scale,
                    border_color: quad.border_color,
                    radius: quad.corner_radii.top_left.0 / scale,
                })
                .filter(|seen| seen.x >= cx0 - 0.5 && seen.y >= cy0 - 0.5 && seen.x + seen.w <= cx0 + cw + 0.5 && seen.y + seen.h <= cy0 + ch + 0.5)
                .filter(|seen| seen.fill.is_some_and(|fill| ink.contains(&fill)) || (seen.border > 0.0 && ink.contains(&seen.border_color)))
                .fold(Vec::new(), |mut told: Vec<Seen>, seen| {
                    if !told.contains(&seen) {
                        told.push(seen);
                    }
                    told
                })
        })
        .expect("the window is open")
    }

    /// How much of the cursor the last frame drew: the opacity of the fill of its block, and nothing when the window was given no block (a cursor
    /// that is dark is not drawn at all).
    fn cursor_alpha(&self, cx: &mut TestAppContext) -> f32 {
        self.draw(cx);
        let (cx0, cy0, cw, ch) = self.cell(cx);
        let accent = self.accent();
        cx.update_window(self.handle, |_, window, _| {
            let scale = window.scale_factor();
            window
                .painted_quads()
                .iter()
                .filter_map(|quad| {
                    let fill = quad.background.as_solid()?;
                    let (x, y) = (quad.bounds.origin.x.0 / scale, quad.bounds.origin.y.0 / scale);
                    let (w, h) = (quad.bounds.size.width.0 / scale, quad.bounds.size.height.0 / scale);
                    let inside = x >= cx0 - 0.5 && y >= cy0 - 0.5 && x + w <= cx0 + cw + 0.5 && y + h <= cy0 + ch + 0.5;
                    (inside && (fill.h, fill.s, fill.l) == (accent.h, accent.s, accent.l)).then_some(fill.a)
                })
                .fold(0.0, f32::max)
        })
        .expect("the window is open")
    }

    /// The window is in front, as a script's `active yes` pretends it is (a window of the test platform is not in front by itself), or away. The
    /// pretence is the thread's and is taken back when the pane is dropped.
    fn window_in_front(&self, on: bool) {
        crate::notify::pretend_active(Some(on));
    }

    /// A key of the keyboard, as the window dispatches it: the frames before and after it are drawn.
    fn press(&self, cx: &mut TestAppContext, key: &str) {
        cx.update_window(self.handle, |_, window, cx| window.press(key, cx)).expect("the window is open");
    }

    /// What a menu or a drop gives the pane to paste.
    fn paste(&self, cx: &mut TestAppContext, text: &str) {
        cx.update(|cx| self.view.update(cx, |view, cx| view.paste_string(text, cx)));
    }

    /// Whether a task is asleep for the cursor: the proof that a cursor that must not blink has made no timer.
    fn asleep(&self, cx: &mut TestAppContext) -> bool {
        cx.update(|cx| self.view.read(cx).cursor.is_asleep())
    }

    /// How many frames the blink has asked for. (The pane is told to draw for other reasons too: a scrollbar that fades, the terminal's own
    /// events. A test that says what the blink asks for counts the blink's own.)
    fn wakes(&self, cx: &mut TestAppContext) -> u32 {
        cx.update(|cx| self.view.read(cx).cursor.wakes())
    }

    fn accent(&self) -> Hsla {
        to_hsla(self.theme.term.cursor)
    }

    fn quiet(&self) -> Hsla {
        self.theme.term.hollow_cursor()
    }
}

impl Drop for Pane {
    fn drop(&mut self) {
        crate::notify::pretend_active(None);
    }
}

/// Steady block, underline and bar, as a program asks for them (DECSCUSR), and the cursor hidden.
const ASKS_BLOCK: &str = "\x1b[2 q";
const ASKS_UNDERLINE: &str = "\x1b[4 q";
const ASKS_BAR: &str = "\x1b[6 q";
const HIDES: &str = "\x1b[?25l";
/// A blinking block, and a steady one again.
const ASKS_BLINKING_BLOCK: &str = "\x1b[1 q";

/// The one quad that a cursor of that form is, the cell being at `cell`: the fill, whole or in part.
fn filled(seen: &[Seen], what: &str) -> Seen {
    assert_eq!(seen.len(), 1, "{what}: one quad of the cursor is drawn: {seen:?}");
    seen[0].clone()
}

#[gpui_kit::test]
fn auto_draws_the_shape_that_the_program_asks_for(cx: &mut TestAppContext) {
    let pane = Pane::open(cx);
    let (_, _, cw, ch) = pane.cell(cx);
    pane.feed(cx, ASKS_BLOCK);
    let block = filled(&pane.cursor_quads(cx), "a block is asked");
    assert!(near(block.w, cw) && near(block.h, ch) && block.fill == Some(pane.accent()) && near(block.radius, 0.0), "the whole cell in the accent: {block:?}");
    pane.feed(cx, ASKS_BAR);
    let bar = filled(&pane.cursor_quads(cx), "a bar is asked");
    assert!(near(bar.w, 2.0) && near(bar.h, ch) && bar.fill == Some(pane.accent()), "a bar of two points in the accent: {bar:?}");
    pane.feed(cx, ASKS_UNDERLINE);
    let line = filled(&pane.cursor_quads(cx), "an underline is asked");
    let (_, y, _, _) = pane.cell(cx);
    assert!(near(line.w, cw) && near(line.h, 2.0) && near(line.y, y + ch - 2.0) && line.fill == Some(pane.accent()), "two points at the foot: {line:?}");
}

#[gpui_kit::test]
fn a_shape_that_is_set_wins_over_what_the_program_asks(cx: &mut TestAppContext) {
    let pane = Pane::open(cx);
    let (_, y, cw, ch) = pane.cell(cx);
    // The program asks for a bar, and the block is what is drawn.
    pane.feed(cx, ASKS_BAR);
    pane.keys(cx, Keys { shape: CursorShapeSetting::Block, ..Keys::default() });
    let block = filled(&pane.cursor_quads(cx), "block over a bar");
    assert!(near(block.w, cw) && near(block.h, ch) && block.fill == Some(pane.accent()) && near(block.radius, 0.0), "{block:?}");
    // The soft block is the cell with soft corners.
    pane.keys(cx, Keys { shape: CursorShapeSetting::Rounded, ..Keys::default() });
    let soft = filled(&pane.cursor_quads(cx), "rounded over a bar");
    assert!(near(soft.w, cw) && near(soft.h, ch) && soft.fill == Some(pane.accent()), "{soft:?}");
    assert!(near(soft.radius, soft_radius(cw, ch)) && soft.radius > 1.0, "the corner is {}, the cell {cw} by {ch}: {soft:?}", soft_radius(cw, ch));
    // The program asks for a block, and the bar and the underline are what is drawn.
    pane.feed(cx, ASKS_BLOCK);
    pane.keys(cx, Keys { shape: CursorShapeSetting::Bar, ..Keys::default() });
    let bar = filled(&pane.cursor_quads(cx), "bar over a block");
    assert!(near(bar.w, 2.0) && near(bar.h, ch) && bar.fill == Some(pane.accent()), "{bar:?}");
    pane.keys(cx, Keys { shape: CursorShapeSetting::Underline, ..Keys::default() });
    let line = filled(&pane.cursor_quads(cx), "underline over a block");
    assert!(near(line.w, cw) && near(line.h, 2.0) && near(line.y, y + ch - 2.0) && line.fill == Some(pane.accent()), "{line:?}");
    // And back to what the program asks.
    pane.keys(cx, Keys::default());
    let block = filled(&pane.cursor_quads(cx), "auto again");
    assert!(near(block.w, cw) && near(block.h, ch), "{block:?}");
}

#[gpui_kit::test]
fn a_pane_without_the_keyboard_keeps_an_outline_of_the_shape(cx: &mut TestAppContext) {
    let pane = Pane::open(cx);
    let (_, y, cw, ch) = pane.cell(cx);
    pane.give_the_keyboard(cx, false);
    // Today's rule: the block is an outline in the quiet colour, a bar or an underline that the program asked for stays as it is.
    pane.feed(cx, ASKS_BLOCK);
    let hollow = filled(&pane.cursor_quads(cx), "auto, a block, no keyboard");
    assert!(near(hollow.w, cw) && near(hollow.h, ch) && hollow.fill.is_none_or(|fill| fill.a == 0.0), "{hollow:?}");
    assert!(near(hollow.border, 1.0) && hollow.border_color == pane.quiet(), "one point in the quiet colour: {hollow:?}");
    pane.feed(cx, ASKS_BAR);
    let bar = filled(&pane.cursor_quads(cx), "auto, a bar, no keyboard");
    assert!(near(bar.w, 2.0) && bar.fill == Some(pane.accent()), "a bar that the program asked for is as it was: {bar:?}");
    // A shape that is set is an outline of that shape, whichever it is.
    let expected = [
        (CursorShapeSetting::Block, cw, ch, 0.0),
        (CursorShapeSetting::Rounded, cw, ch, soft_radius(cw, ch)),
        (CursorShapeSetting::Bar, 2.0, ch, 0.0),
        (CursorShapeSetting::Underline, cw, 2.0, 0.0),
    ];
    for (shape, w, h, radius) in expected {
        pane.keys(cx, Keys { shape, ..Keys::default() });
        let outline = filled(&pane.cursor_quads(cx), &format!("{shape:?}, no keyboard"));
        assert!(near(outline.w, w) && near(outline.h, h), "{shape:?}: {w} by {h} wanted: {outline:?}");
        assert!(near(outline.border, 1.0) && outline.border_color == pane.quiet(), "{shape:?}: one point in the quiet colour: {outline:?}");
        assert!(outline.fill.is_none_or(|fill| fill.a == 0.0), "{shape:?}: nothing is filled: {outline:?}");
        assert!(near(outline.radius, radius), "{shape:?}: the corner is {radius}: {outline:?}");
        if shape == CursorShapeSetting::Underline {
            assert!(near(outline.y, y + ch - 2.0), "{shape:?}: at the foot: {outline:?}");
        }
    }
    // The keyboard comes back, and the fill with it.
    pane.give_the_keyboard(cx, true);
    pane.keys(cx, Keys { shape: CursorShapeSetting::Rounded, ..Keys::default() });
    let soft = filled(&pane.cursor_quads(cx), "rounded, the keyboard is back");
    assert!(soft.fill == Some(pane.accent()) && near(soft.radius, soft_radius(cw, ch)), "{soft:?}");
}

#[gpui_kit::test]
fn a_program_that_hides_the_cursor_is_believed_whatever_shape_is_set(cx: &mut TestAppContext) {
    let pane = Pane::open(cx);
    pane.feed(cx, HIDES);
    for shape in [CursorShapeSetting::Auto, CursorShapeSetting::Block, CursorShapeSetting::Rounded, CursorShapeSetting::Bar, CursorShapeSetting::Underline] {
        pane.keys(cx, Keys { shape, ..Keys::default() });
        let seen = pane.cursor_quads(cx);
        assert!(seen.is_empty(), "{shape:?}: the program hid the cursor: {seen:?}");
    }
}

/// Time goes by: the executor's clock (the blink's own) and the motion clock, and what was due is run.
fn pass(cx: &mut TestAppContext, by: Duration) {
    cx.executor().advance_clock(by);
    widgets::advance_clock(by);
    cx.run_until_parked();
}

/// Motion is off for `body` (the system asked for less) and on again after it, also when it fails. The flag is the process's, so a test takes its
/// window first (the lock that the window tests share) and only then turns motion off: another test that is running would lose its motion.
fn without_motion(cx: &mut TestAppContext, body: impl FnOnce(&mut TestAppContext)) {
    cx.update(|cx| {
        cx.set_reduce_motion(true);
        widgets::follow_the_system(cx);
    });
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| body(cx)));
    cx.update(|cx| {
        cx.set_reduce_motion(false);
        widgets::follow_the_system(cx);
    });
    if let Err(panic) = outcome {
        std::panic::resume_unwind(panic);
    }
}

/// Keys of a cursor that blinks by switching: the blink of `c2`, whose schedule these tests pin without the fade between.
fn blinking(blink: CursorBlink) -> Keys {
    Keys { blink, fade: false, ..Keys::default() }
}

/// Keys of a cursor that blinks and fades.
fn fading(blink: CursorBlink) -> Keys {
    Keys { blink, fade: true, ..Keys::default() }
}

/// A pane whose cursor blinks: the blink is on, the window is in front and the pane has the keyboard.
fn blinking_pane(cx: &mut TestAppContext) -> Pane {
    let pane = Pane::open(cx);
    pane.window_in_front(true);
    pane.keys(cx, blinking(CursorBlink::On));
    pane
}

/// A pane whose cursor blinks and fades.
fn fading_pane(cx: &mut TestAppContext) -> Pane {
    let pane = Pane::open(cx);
    pane.window_in_front(true);
    pane.keys(cx, fading(CursorBlink::On));
    pane
}

/// Time goes by in steps of a millisecond for `span`, from `at`. Each step in which the blink asked for a frame draws one, and what comes back is,
/// for each, the time and how much of the cursor it drew. (A step of a millisecond is what lets a frame be drawn at the very time that it was
/// asked for, so that what the window did is the schedule and not a rounding of it.)
fn walk_alpha(cx: &mut TestAppContext, pane: &Pane, at: &mut Duration, span: Duration) -> Vec<(Duration, f32)> {
    let end = *at + span;
    let mut frames = Vec::new();
    while *at < end {
        let before = pane.wakes(cx);
        pass(cx, ms(1));
        *at += ms(1);
        if pane.wakes(cx) != before {
            frames.push((*at, pane.cursor_alpha(cx)));
        }
    }
    frames
}

/// Time goes by in steps of 10 ms for `span`, from `at` (the time since the blink began, which moves on). Each step in which the blink asked for a
/// frame draws one, as a window does for a view that was told to, and no other step draws: what comes back is, for each, the time and whether the
/// cursor was drawn in it.
fn walk(cx: &mut TestAppContext, pane: &Pane, at: &mut Duration, span: Duration) -> Vec<(Duration, bool)> {
    let end = *at + span;
    let mut frames = Vec::new();
    while *at < end {
        let before = pane.wakes(cx);
        pass(cx, ms(10));
        *at += ms(10);
        if pane.wakes(cx) != before {
            frames.push((*at, !pane.cursor_quads(cx).is_empty()));
        }
    }
    frames
}

#[gpui_kit::test]
fn a_blinking_cursor_is_lit_for_a_period_and_then_goes_dark_and_lit_by_halves_with_one_frame_asked_for_each_change(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let pane = blinking_pane(cx);
    assert_eq!(pane.cursor_quads(cx).len(), 1, "the cursor is solid when the blink begins");
    let before = pane.wakes(cx);
    let mut at = Duration::ZERO;
    let told = walk(cx, &pane, &mut at, ms(4_000));
    let edges = [(1060, false), (1590, true), (2120, false), (2650, true), (3180, false), (3710, true)];
    assert_eq!(told, edges.map(|(at, lit)| (ms(at), lit)).to_vec(), "a frame at each edge, and what it draws");
    assert_eq!(pane.wakes(cx) - before, 6, "and the blink asked for no other frame in four seconds");
    assert!(pane.asleep(cx), "the task that asks for the next edge is asleep");
}

#[gpui_kit::test]
fn a_key_a_paste_or_a_move_of_the_cursor_makes_a_dark_cursor_solid_for_another_period(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    type Make<'a> = (&'a str, &'a dyn Fn(&Pane, &mut TestAppContext));
    let things: [Make; 3] = [
        ("a key", &|pane, cx| pane.press(cx, "a")),
        ("a paste", &|pane, cx| pane.paste(cx, "pasted")),
        ("a move of the cursor", &|pane, cx| pane.feed(cx, "d")),
    ];
    for (what, make) in things {
        let pane = blinking_pane(cx);
        pane.cursor_quads(cx);
        let mut at = Duration::ZERO;
        walk(cx, &pane, &mut at, ms(1_200));
        assert!(pane.cursor_quads(cx).is_empty(), "{what}: the cursor is dark at 1.2 s");

        make(&pane, cx);
        assert_eq!(pane.cursor_quads(cx).len(), 1, "{what}: and is solid in the frame that follows it");
        let marked = at;
        let told = walk(cx, &pane, &mut at, ms(1_100));
        let dark: Vec<Duration> = told.iter().filter(|(_, lit)| !lit).map(|(when, _)| *when - marked).collect();
        assert_eq!(dark, vec![ms(1_060)], "{what}: it stays lit for a whole period after it, and goes dark then and not before: {told:?}");
    }
}

#[gpui_kit::test]
fn a_cursor_that_may_not_blink_stays_whole_and_asks_for_nothing_and_no_task_sleeps(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    // What is different from a pane that blinks: the keys, what the program printed, whether the pane has the keyboard, whether the window is in front.
    let cases = [
        ("the setting is off and the program asks for a blinking cursor", Keys::default(), ASKS_BLINKING_BLOCK, true, true),
        ("the pane has not the keyboard, and shows an outline", blinking(CursorBlink::On), "", false, true),
        ("the window is not in front", blinking(CursorBlink::On), "", true, false),
        ("auto, and the program asks for a steady cursor", blinking(CursorBlink::Auto), ASKS_BLOCK, true, true),
        ("the program hid the cursor", blinking(CursorBlink::On), HIDES, true, true),
    ];
    for (what, keys, printed, keyboard, front) in cases {
        let pane = Pane::open(cx);
        pane.feed(cx, printed);
        pane.give_the_keyboard(cx, keyboard);
        pane.window_in_front(front);
        pane.keys(cx, keys);
        let whole = pane.cursor_quads(cx);
        let before = pane.wakes(cx);
        for _ in 0..300 {
            pass(cx, ms(10));
        }
        assert_eq!(pane.wakes(cx), before, "{what}: the blink asked for no frame in three seconds");
        assert!(!pane.asleep(cx), "{what}: no task sleeps");
        assert_eq!(pane.cursor_quads(cx), whole, "{what}: and the cursor is as whole as it was");
    }
}

#[gpui_kit::test]
fn with_the_system_asked_for_less_motion_the_cursor_is_solid_and_nothing_asks_for_a_frame(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    without_motion(cx, |cx| {
        let pane = blinking_pane(cx);
        let whole = pane.cursor_quads(cx);
        assert_eq!(whole.len(), 1, "the cursor is drawn");
        let before = pane.wakes(cx);
        for _ in 0..600 {
            pass(cx, ms(10));
        }
        assert_eq!(pane.wakes(cx), before, "the blink asked for no frame in six seconds");
        assert!(!pane.asleep(cx), "no task sleeps");
        assert_eq!(pane.cursor_quads(cx), whole, "and the cursor is as solid as it was");
    });
}

#[gpui_kit::test]
fn auto_blinks_while_the_program_asks_for_a_blinking_cursor_and_stops_when_it_asks_for_a_steady_one(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let pane = Pane::open(cx);
    pane.window_in_front(true);
    pane.keys(cx, blinking(CursorBlink::Auto));
    pane.feed(cx, ASKS_BLINKING_BLOCK);
    assert_eq!(pane.cursor_quads(cx).len(), 1);
    assert!(pane.asleep(cx), "a blinking cursor was asked for: a task is asleep");
    let mut at = Duration::ZERO;
    let told = walk(cx, &pane, &mut at, ms(1_100));
    assert_eq!(told, vec![(ms(1_060), false)], "it goes dark at the end of the first period");

    pane.feed(cx, ASKS_BLOCK);
    assert_eq!(pane.cursor_quads(cx).len(), 1, "a steady cursor is whole at once");
    assert!(!pane.asleep(cx), "and no task sleeps for it");
    let before = pane.wakes(cx);
    for _ in 0..300 {
        pass(cx, ms(10));
    }
    assert_eq!(pane.wakes(cx), before, "the blink asks for no frame in three seconds");
}

#[gpui_kit::test]
fn a_blink_that_is_turned_off_leaves_nothing_asking_and_a_solid_cursor(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let pane = blinking_pane(cx);
    pane.cursor_quads(cx);
    let mut at = Duration::ZERO;
    walk(cx, &pane, &mut at, ms(1_200));
    assert!(pane.cursor_quads(cx).is_empty(), "dark at 1.2 s");
    assert!(pane.asleep(cx));

    pane.keys(cx, blinking(CursorBlink::Off));
    assert_eq!(pane.cursor_quads(cx).len(), 1, "the cursor is solid in the first frame after the setting changed");
    assert!(!pane.asleep(cx), "the task was called off");
    let before = pane.wakes(cx);
    for _ in 0..300 {
        pass(cx, ms(10));
    }
    assert_eq!(pane.wakes(cx), before, "the blink asks for no frame in three seconds");
}

#[gpui_kit::test]
fn a_fading_cursor_eases_out_over_250_ms_and_in_over_100_ms_and_asks_for_a_frame_at_each_step_of_the_two_eases_only(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let pane = fading_pane(cx);
    assert_eq!(pane.cursor_alpha(cx), 1.0, "the cursor is solid when the blink begins");
    let mut at = Duration::ZERO;
    let told = walk_alpha(cx, &pane, &mut at, ms(3_200));

    let asked = super::tests::frames_asked(next_frame, ms(3_200));
    assert_eq!(told.iter().map(|(when, _)| *when).collect::<Vec<_>>(), asked, "a frame when the schedule says, and none between the eases");
    for (when, alpha) in &told {
        assert!((alpha - alpha_at(*when)).abs() < 1e-3, "{when:?}: the window was given {alpha} of the cursor, the schedule says {}", alpha_at(*when));
    }
    let first_out: Vec<f32> = told.iter().filter(|(when, _)| *when > ms(1_060) && *when <= ms(1_310)).map(|(_, alpha)| *alpha).collect();
    assert_eq!(first_out.len(), 16, "sixteen frames in the ease out: {first_out:?}");
    assert!(first_out.windows(2).all(|pair| pair[1] < pair[0]), "each is less than the one before: {first_out:?}");
    assert_eq!(first_out.last(), Some(&0.0), "and the last is nothing at all");
    let first_in: Vec<f32> = told.iter().filter(|(when, _)| *when > ms(1_590) && *when <= ms(1_690)).map(|(_, alpha)| *alpha).collect();
    assert_eq!(first_in.len(), 7, "seven frames in the ease in: {first_in:?}");
    assert!(first_in.windows(2).all(|pair| pair[1] > pair[0]), "each is more than the one before: {first_in:?}");
    assert_eq!(first_in.last(), Some(&1.0), "and the last is the whole cursor");
    assert!(pane.asleep(cx), "the task that asks for the next frame is asleep");
}

#[gpui_kit::test]
fn a_blinking_second_asks_for_twenty_two_frames_with_the_fade_and_two_without_it(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    // Ten whole blinks (10.6 s) from the first edge on, counted by the pane's own task.
    let (with, without) = (fading(CursorBlink::On), blinking(CursorBlink::On));
    let mut counted = Vec::new();
    for keys in [with, without] {
        let pane = Pane::open(cx);
        pane.window_in_front(true);
        pane.keys(cx, keys);
        pane.cursor_quads(cx);
        let mut at = Duration::ZERO;
        walk_alpha(cx, &pane, &mut at, ms(1_060));
        let before = pane.wakes(cx);
        let told = walk_alpha(cx, &pane, &mut at, ms(10_600));
        counted.push(pane.wakes(cx) - before);
        let times: Vec<Duration> = told.iter().map(|(when, _)| *when).collect();
        let next: fn(Duration) -> Duration = if keys.fade { next_frame } else { next_edge };
        let expected: Vec<Duration> = super::tests::frames_asked(next, ms(11_660)).into_iter().filter(|when| *when > ms(1_060)).collect();
        assert_eq!(times, expected, "fade {}: the frames that the blink asked for are the schedule's, whatever else drew the pane", keys.fade);
    }
    eprintln!("frames asked in 10.6 s of a blinking cursor: {} with the fade, {} without it", counted[0], counted[1]);
    assert_eq!(counted, vec![230, 20], "twenty-three frames in a blink that fades (about 22 in a second), two in one that switches (about 2)");
}

#[gpui_kit::test]
fn a_fade_does_nothing_where_the_cursor_does_not_blink(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let cases = [
        ("the blink is off", fading(CursorBlink::Off), ASKS_BLINKING_BLOCK, true, true),
        ("auto, and the program asks for a steady cursor", fading(CursorBlink::Auto), ASKS_BLOCK, true, true),
        ("the pane has not the keyboard", fading(CursorBlink::On), "", false, true),
        ("the window is not in front", fading(CursorBlink::On), "", true, false),
    ];
    for (what, keys, printed, keyboard, front) in cases {
        let pane = Pane::open(cx);
        pane.feed(cx, printed);
        pane.give_the_keyboard(cx, keyboard);
        pane.window_in_front(front);
        pane.keys(cx, keys);
        let whole = pane.cursor_quads(cx);
        let before = pane.wakes(cx);
        for _ in 0..300 {
            pass(cx, ms(10));
        }
        assert_eq!(pane.wakes(cx), before, "{what}: no frame is asked for in three seconds");
        assert!(!pane.asleep(cx), "{what}: no task sleeps");
        assert_eq!(pane.cursor_quads(cx), whole, "{what}: and the cursor is as it was");
    }
}

#[gpui_kit::test]
fn with_the_system_asked_for_less_motion_a_fading_cursor_is_solid_and_nothing_asks_for_a_frame(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    without_motion(cx, |cx| {
        let pane = fading_pane(cx);
        assert_eq!(pane.cursor_alpha(cx), 1.0, "the cursor is drawn whole");
        let before = pane.wakes(cx);
        for _ in 0..600 {
            pass(cx, ms(10));
        }
        assert_eq!(pane.wakes(cx), before, "the blink asked for no frame in six seconds");
        assert!(!pane.asleep(cx), "no task sleeps");
        assert_eq!(pane.cursor_alpha(cx), 1.0, "and the cursor is as whole as it was");
    });
}

#[gpui_kit::test]
fn a_key_in_the_middle_of_an_ease_makes_the_cursor_whole_and_begins_the_blink_again(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let pane = fading_pane(cx);
    pane.cursor_alpha(cx);
    let mut at = Duration::ZERO;
    let told = walk_alpha(cx, &pane, &mut at, ms(1_060 + 100));
    let eased = told.last().expect("a frame of the ease out").1;
    assert!(eased > 0.0 && eased < 1.0, "the cursor is part way out: {eased}");

    pane.press(cx, "a");
    assert_eq!(pane.cursor_alpha(cx), 1.0, "a key makes it whole at once");
    let marked = at;
    let told = walk_alpha(cx, &pane, &mut at, ms(1_200));
    let first = told.first().expect("the next frame").0 - marked;
    assert_eq!(first, ms(1_076), "the first frame after it is a period and a frame away: the blink is counted from the key");
    assert!(told.iter().all(|(when, alpha)| *when - marked < ms(1_076) || *alpha < 1.0), "and the ease begins there: {told:?}");
}

#[gpui_kit::test]
fn the_fade_key_set_while_the_cursor_blinks_changes_how_it_goes_at_the_next_frame(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let pane = fading_pane(cx);
    pane.cursor_alpha(cx);
    let mut at = Duration::ZERO;
    let told = walk_alpha(cx, &pane, &mut at, ms(1_060 + 100));
    let eased = told.last().expect("a frame of the ease out").1;
    assert!(eased > 0.0 && eased < 1.0, "the cursor fades to begin with: {eased}");
    pane.keys(cx, blinking(CursorBlink::On));
    pane.cursor_alpha(cx);
    let told = walk_alpha(cx, &pane, &mut at, ms(1_000));
    assert!(told.iter().all(|(_, alpha)| *alpha == 0.0 || *alpha == 1.0), "with the fade turned off the cursor switches: {told:?}");
    assert!(!told.is_empty(), "and goes on blinking");
}

// What the window paints for a cursor that jumped, and the frames it asks for (build186, l3).
mod trail_walk;
mod glow_walk;
// What the window paints for a cursor that glides, and the frames it asks for (`cursor_glide`).
mod glide_walk;
// How a pane sets and ends the flight of its cursor.
mod glide_state;
// What the window paints for a jump in one of the named looks (`cursor_trail_style`, b3458).
mod effect_walk;

// Where the rows of a pane are painted for each anchor (b3505).
mod anchor_walk;
// No trail for the rows that a pane gains while its size is dragged (b4011).
mod trail_drag;
// The block in the colour that a program set for the cursor.
mod program_colour;
