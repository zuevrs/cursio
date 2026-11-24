//! What a selection looks like when its corners and colours were chosen (`selection_look`, `selection_round`, `selection_fg`, `selection_bg`), as a
//! window draws it: the selection is made by a drag of the mouse through GPUI's input, the element reads the cells and the verdict in its frame, and
//! the view keeps what it drew for the test (`selection_drawn`). The cells are never changed: what is read here is the fill and the text colour that
//! were laid over and under them.
use super::ground_window_tests::Pane;
use super::*;
use crate::selection_look::Keys;
use crate::theme::{Appearance, to_hsla};
use gpui_kit::{InputEvent as _, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PlatformInput, TestAppContext, point, px};

/// A cell of the screen as the pointer meets it: its middle, a little to the left or to the right (which half of the cell decides where a
/// selection begins or ends).
#[derive(Clone, Copy)]
enum Half {
    Left,
    Right,
}

impl Pane {
    /// Where the pointer is for a cell and a half of it, in the window's points.
    fn at(&self, cx: &mut TestAppContext, (col, row): (usize, usize), half: Half) -> gpui_kit::Point<gpui_kit::Pixels> {
        cx.update(|cx| {
            let geometry = self.view.read(cx).geometry;
            let (cell_w, cell_h) = (f32::from(geometry.cell.width), f32::from(geometry.cell.height));
            let inside = match half {
                Half::Left => 0.25,
                Half::Right => 0.75,
            };
            point(
                geometry.bounds.origin.x + px((col as f32 + inside) * cell_w),
                geometry.bounds.origin.y + px((row as f32 + 0.5) * cell_h),
            )
        })
    }

    /// A drag of the mouse from one cell to another, as a hand makes it: a press, the pointer moving with the button down, and a release.
    fn drag(&self, cx: &mut TestAppContext, from: (usize, usize), to: (usize, usize)) {
        let start = self.at(cx, from, Half::Left);
        let end = self.at(cx, to, Half::Right);
        cx.update_window(self.handle, |_, window, cx| {
            window.dispatch_event(
                MouseDownEvent { button: MouseButton::Left, position: start, modifiers: Modifiers::none(), click_count: 1, first_mouse: false }.to_platform_input(),
                cx,
            );
            window.dispatch_event(
                PlatformInput::MouseMove(MouseMoveEvent { position: end, pressed_button: Some(MouseButton::Left), modifiers: Modifiers::none() }),
                cx,
            );
            window.dispatch_event(MouseUpEvent { button: MouseButton::Left, position: end, modifiers: Modifiers::none(), click_count: 1 }.to_platform_input(), cx);
        })
        .expect("the window is open");
        self.draw(cx);
    }

    /// The keys the pane draws a selection by, as the window hands them over.
    fn look(&self, cx: &mut TestAppContext, keys: Keys) {
        cx.update(|cx| {
            self.view.update(cx, |view, cx| {
                view.selection_look = keys;
                cx.notify();
            })
        });
        self.draw(cx);
    }

    /// What the last frame drew of the selection: each run's box (left, top, width, height), its round corners and the colour of its fill.
    fn runs(&self, cx: &mut TestAppContext) -> Vec<([f32; 4], [bool; 4], gpui_kit::Hsla)> {
        cx.update(|cx| {
            self.view
                .read(cx)
                .selection_drawn
                .iter()
                .map(|(rect, corners, fill)| {
                    ([f32::from(rect.origin.x), f32::from(rect.origin.y), f32::from(rect.size.width), f32::from(rect.size.height)], *corners, *fill)
                })
                .collect()
        })
    }

    /// How many cells took the colour that was given to selected text.
    fn text_cells(&self, cx: &mut TestAppContext) -> usize {
        cx.update(|cx| self.view.read(cx).selection_text_cells)
    }

    /// The look's own selection in the pane's palette.
    fn own(&self, cx: &mut TestAppContext) -> gpui_kit::Hsla {
        cx.update(|cx| self.view.read(cx).theme.term.selection)
    }
}

fn text() -> &'static str {
    "alpha beta gamma\r\nbravo delta\r\ncharlie epsilon zeta\r\n"
}

#[gpui_kit::test]
fn with_nothing_said_a_selection_is_square_and_the_looks_own_and_the_cells_keep_their_text(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let pane = Pane::open(cx, 111, false);
    pane.print(cx, text());
    pane.draw(cx);
    assert!(pane.runs(cx).is_empty(), "nothing is selected");
    pane.drag(cx, (2, 0), (5, 2));
    let runs = pane.runs(cx);
    assert_eq!(runs.len(), 3, "a run for each of the three rows: {runs:?}");
    let own = pane.own(cx);
    assert!(runs.iter().all(|(_, corners, fill)| *corners == [false; 4] && *fill == own), "square, in the look's own colour: {runs:?}");
    assert_eq!(pane.text_cells(cx), 0, "no cell took a colour for its text");
}

#[gpui_kit::test]
fn with_round_corners_the_outline_of_the_whole_selection_is_round_and_the_lines_on_each_other_are_square(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let pane = Pane::open(cx, 112, false);
    pane.print(cx, text());
    pane.draw(cx);
    pane.look(cx, Keys { round: true, ..Keys::default() });
    pane.drag(cx, (2, 0), (5, 2));
    let runs = pane.runs(cx);
    assert_eq!(runs.len(), 3, "{runs:?}");
    // The first row from its third cell to the end, a whole row, and the last from the start to its sixth cell: the classic shape.
    assert_eq!(runs[0].1, [true, true, false, false], "the first row: round on top, its foot lies on the whole row below");
    assert_eq!(runs[1].1, [true, false, true, false], "the whole row: its top left and its bottom right are corners of the outline");
    assert_eq!(runs[2].1, [false, false, true, true], "the last row: its head lies on the whole row above");
    assert_eq!(pane.text_cells(cx), 0, "the colours are not said");
}

#[gpui_kit::test]
fn a_selection_of_one_line_and_one_of_one_cell_are_round_at_all_four_corners(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let pane = Pane::open(cx, 113, false);
    pane.print(cx, text());
    pane.draw(cx);
    pane.look(cx, Keys { round: true, ..Keys::default() });
    pane.drag(cx, (2, 1), (6, 1));
    let runs = pane.runs(cx);
    assert_eq!((runs.len(), runs[0].1), (1, [true; 4]), "{runs:?}");
    pane.drag(cx, (3, 1), (3, 1));
    let one = pane.runs(cx);
    assert_eq!(one.len(), 1, "{one:?}");
    assert_eq!(one[0].1, [true; 4], "a cell alone");
    assert!(one[0].0[2] > 0.0 && one[0].0[3] > 0.0, "and it has a box");
}

#[gpui_kit::test]
fn the_fill_and_the_text_the_person_gave_are_used_where_they_read_and_the_looks_own_are_back_when_the_keys_are_taken_away(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let pane = Pane::open(cx, 114, false);
    pane.print(cx, text());
    pane.draw(cx);
    let (blue, white) = (to_hsla(alacritty_terminal::vte::ansi::Rgb { r: 0x26, g: 0x4f, b: 0x78 }), to_hsla(alacritty_terminal::vte::ansi::Rgb { r: 255, g: 255, b: 255 }));
    pane.look(cx, Keys { fill: Some(blue), text: Some(white), ..Keys::default() });
    pane.drag(cx, (0, 0), (3, 0));
    let runs = pane.runs(cx);
    assert_eq!(runs.len(), 1, "{runs:?}");
    assert_eq!(runs[0].2, blue, "the person's fill");
    assert_eq!(pane.text_cells(cx), 4, "the four selected cells took the person's text colour");
    // The keys are taken away: the look's own at the next frame, and the selection is still there.
    pane.look(cx, Keys::default());
    let runs = pane.runs(cx);
    assert_eq!((runs.len(), runs[0].2), (1, pane.own(cx)));
    assert_eq!(pane.text_cells(cx), 0);
}

#[gpui_kit::test]
fn a_fill_that_cannot_be_told_from_the_pane_is_not_used_and_the_looks_own_is(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let pane = Pane::open(cx, 115, false);
    pane.print(cx, text());
    pane.draw(cx);
    let ground = cx.update(|cx| to_hsla(pane.view.read(cx).theme.term.bg));
    pane.look(cx, Keys { fill: Some(ground), ..Keys::default() });
    pane.drag(cx, (0, 0), (3, 0));
    let runs = pane.runs(cx);
    assert_eq!(runs[0].2, pane.own(cx), "the pane's own colour as a fill would show nothing, so the look's own is drawn");
}

#[gpui_kit::test]
fn a_wide_character_a_flag_and_a_letter_with_its_accent_are_selected_whole_and_take_the_text_colour_in_every_cell(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let pane = Pane::open(cx, 116, false);
    // A wide character (two cells), a letter and its combining accent (one cell), a flag of two regional letters, and a family joined by ZWJ.
    pane.print(cx, "\u{6f22}e\u{301}\u{1f1e9}\u{1f1ea}x\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}y\r\n");
    pane.draw(cx);
    let white = to_hsla(alacritty_terminal::vte::ansi::Rgb { r: 255, g: 255, b: 255 });
    pane.look(cx, Keys { round: true, text: Some(white), ..Keys::default() });
    let (cols, _) = pane.size(cx);
    pane.drag(cx, (1, 0), (cols - 1, 0));
    let runs = pane.runs(cx);
    assert_eq!(runs.len(), 1, "one row, one run: {runs:?}");
    // The run begins in the middle of the wide character: it is selected whole, so the run begins at its first cell, and is round at its ends.
    let cell_w = cx.update(|cx| f32::from(pane.view.read(cx).geometry.cell.width));
    let origin = cx.update(|cx| f32::from(pane.view.read(cx).geometry.bounds.origin.x));
    assert!((runs[0].0[0] - origin).abs() < 0.5, "from the first cell of the wide character: {:?} against {origin}", runs[0].0);
    assert_eq!(runs[0].1, [true; 4]);
    assert!(pane.text_cells(cx) >= 2, "at least the two cells of the wide character took the text colour, got {} of cells {cell_w}", pane.text_cells(cx));
}

#[gpui_kit::test]
fn a_selection_of_the_whole_screen_is_round_at_its_four_corners_only(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let pane = Pane::open(cx, 117, false);
    pane.print(cx, text());
    pane.draw(cx);
    pane.look(cx, Keys { round: true, ..Keys::default() });
    let (cols, rows) = pane.size(cx);
    pane.drag(cx, (0, 0), (cols - 1, rows - 1));
    let runs = pane.runs(cx);
    assert_eq!(runs.len(), rows, "a run for each row of the screen");
    assert_eq!(runs[0].1, [true, true, false, false]);
    assert_eq!(runs[rows - 1].1, [false, false, true, true]);
    assert!(runs[1..rows - 1].iter().all(|(_, corners, _)| *corners == [false; 4]), "the rows between are square: {runs:?}");
}

#[gpui_kit::test]
fn the_look_of_the_window_changing_does_not_change_what_the_person_chose(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let pane = Pane::open(cx, 118, false);
    pane.print(cx, text());
    pane.draw(cx);
    let blue = to_hsla(alacritty_terminal::vte::ansi::Rgb { r: 0x26, g: 0x4f, b: 0x78 });
    let keys = Keys { fill: Some(blue), ..Keys::default() };
    pane.look(cx, keys);
    pane.drag(cx, (0, 0), (3, 0));
    assert_eq!(pane.runs(cx)[0].2, blue, "in the dark look");
    // In the light look the pane's own text is dark and would be lost on this dark blue: the fill is left out, the look's own is drawn, and the
    // Settings page says why beside the field. What the pane holds is still what the person wrote.
    let light = Theme::new(Appearance::Light);
    cx.update(|cx| pane.view.update(cx, |view, cx| view.set_theme(light, cx)));
    pane.draw(cx);
    assert_eq!(pane.runs(cx)[0].2, light.term.selection, "in the light look");
    assert_eq!(cx.update(|cx| pane.view.read(cx).selection_look), keys, "the colour is still the one that was written");
    // And back in the dark look it is the person's again: nothing was lost on the way.
    let dark = Theme::new(Appearance::Dark);
    cx.update(|cx| pane.view.update(cx, |view, cx| view.set_theme(dark, cx)));
    pane.draw(cx);
    assert_eq!(pane.runs(cx)[0].2, blue, "back in the dark look");
}

#[gpui_kit::test]
fn a_reversed_selection_is_filled_in_the_colour_of_each_cells_text_and_is_cut_where_the_colour_changes(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let pane = Pane::open(cx, 119, false);
    // Plain text, then a yellow word, then plain text again: `plain ` is columns 0 to 5, `yellow` 6 to 11, and the plain text after it begins at 12.
    pane.print(cx, "plain \x1b[38;2;240;200;60myellow\x1b[0m plain\r\n");
    pane.draw(cx);
    let plain = cx.update(|cx| to_hsla(pane.view.read(cx).theme.term.fg));
    let yellow = to_hsla(alacritty_terminal::vte::ansi::Rgb { r: 240, g: 200, b: 60 });
    pane.look(cx, Keys { reverse: true, round: true, ..Keys::default() });
    pane.drag(cx, (2, 0), (14, 0));
    let runs = pane.runs(cx);
    assert_eq!(runs.len(), 3, "the plain text, the yellow word and the plain text after it: {runs:?}");
    assert_eq!(runs.iter().map(|run| run.2).collect::<Vec<_>>(), [plain, yellow, plain], "each is filled in the colour of its own text");
    // The outline of the whole selection is round at its two ends; the edges where the colour changes are square.
    assert_eq!(runs.iter().map(|run| run.1).collect::<Vec<_>>(), [[true, false, false, true], [false; 4], [false, true, true, false]]);
    assert!(runs[0].0[0] + runs[0].0[2] <= runs[1].0[0] + 0.5 && runs[1].0[0] + runs[1].0[2] <= runs[2].0[0] + 0.5, "side by side, none over another: {runs:?}");
    assert_eq!(pane.text_cells(cx), 13, "every selected cell took the colour it stands on for its text");
    // The person's own fill is kept for its part: one fill for the whole row, whatever the words are coloured.
    let blue = to_hsla(alacritty_terminal::vte::ansi::Rgb { r: 0x26, g: 0x4f, b: 0x78 });
    pane.look(cx, Keys { reverse: true, fill: Some(blue), ..Keys::default() });
    let runs = pane.runs(cx);
    assert_eq!(runs.iter().map(|run| run.2).collect::<Vec<_>>(), [blue], "{runs:?}");
    // And with the key off it is the look's own, in one run, as it was.
    pane.look(cx, Keys::default());
    let runs = pane.runs(cx);
    assert_eq!((runs.len(), runs[0].2, pane.text_cells(cx)), (1, pane.own(cx), 0), "{runs:?}");
}
