//! The cursor as a pane's window paints it. The test platform draws no picture, so what is read is what the window was given to draw
//! (`Window::painted_quads`): the quads that lie in the cell of the cursor, with their size, their fill, their outline and their corner.
use super::*;
use crate::session::Session;
use crate::terminal::Terminal;
use crate::theme::{Appearance, Theme, to_hsla};
use crate::view::TerminalView;
use crate::wire::pane_info_for_test;
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, TestAppContext, px};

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

    fn accent(&self) -> Hsla {
        to_hsla(self.theme.term.cursor)
    }

    fn quiet(&self) -> Hsla {
        self.theme.term.hollow_cursor()
    }
}

/// Steady block, underline and bar, as a program asks for them (DECSCUSR), and the cursor hidden.
const ASKS_BLOCK: &str = "\x1b[2 q";
const ASKS_UNDERLINE: &str = "\x1b[4 q";
const ASKS_BAR: &str = "\x1b[6 q";
const HIDES: &str = "\x1b[?25l";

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
    pane.keys(cx, Keys { shape: CursorShapeSetting::Block });
    let block = filled(&pane.cursor_quads(cx), "block over a bar");
    assert!(near(block.w, cw) && near(block.h, ch) && block.fill == Some(pane.accent()) && near(block.radius, 0.0), "{block:?}");
    // The soft block is the cell with soft corners.
    pane.keys(cx, Keys { shape: CursorShapeSetting::Rounded });
    let soft = filled(&pane.cursor_quads(cx), "rounded over a bar");
    assert!(near(soft.w, cw) && near(soft.h, ch) && soft.fill == Some(pane.accent()), "{soft:?}");
    assert!(near(soft.radius, soft_radius(cw, ch)) && soft.radius > 1.0, "the corner is {}, the cell {cw} by {ch}: {soft:?}", soft_radius(cw, ch));
    // The program asks for a block, and the bar and the underline are what is drawn.
    pane.feed(cx, ASKS_BLOCK);
    pane.keys(cx, Keys { shape: CursorShapeSetting::Bar });
    let bar = filled(&pane.cursor_quads(cx), "bar over a block");
    assert!(near(bar.w, 2.0) && near(bar.h, ch) && bar.fill == Some(pane.accent()), "{bar:?}");
    pane.keys(cx, Keys { shape: CursorShapeSetting::Underline });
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
        pane.keys(cx, Keys { shape });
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
    pane.keys(cx, Keys { shape: CursorShapeSetting::Rounded });
    let soft = filled(&pane.cursor_quads(cx), "rounded, the keyboard is back");
    assert!(soft.fill == Some(pane.accent()) && near(soft.radius, soft_radius(cw, ch)), "{soft:?}");
}

#[gpui_kit::test]
fn a_program_that_hides_the_cursor_is_believed_whatever_shape_is_set(cx: &mut TestAppContext) {
    let pane = Pane::open(cx);
    pane.feed(cx, HIDES);
    for shape in [CursorShapeSetting::Auto, CursorShapeSetting::Block, CursorShapeSetting::Rounded, CursorShapeSetting::Bar, CursorShapeSetting::Underline] {
        pane.keys(cx, Keys { shape });
        let seen = pane.cursor_quads(cx);
        assert!(seen.is_empty(), "{shape:?}: the program hid the cursor: {seen:?}");
    }
}
