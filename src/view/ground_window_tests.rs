//! What a pane wears while a program paints its whole screen in one colour (`match_program_background`, `ground`) as a window does it: a stand-in
//! for an editor that enters the alternate screen and paints, one that paints a gradient, one that paints only the edge, a program that leaves,
//! a new look of the window, a screen that is torn for a moment, and two panes with two programs. The cells are the real screen's, read by the
//! element in the frame, and the clock is the window's motion clock, which a test moves by hand.
use super::*;
use crate::ground::{self, Keys};
use crate::session::Session;
use crate::theme::{Appearance, to_hsla};
use crate::testkit::wire::pane_info_for_test;
use alacritty_terminal::vte::ansi::{Processor, Rgb, StdSyncHandler};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext, px};

/// One window with one pane in it, and the program that runs there played by hand (the selection's tests use it too).
pub(super) struct Pane {
    pub(super) handle: AnyWindowHandle,
    pub(super) terminal: Entity<Terminal>,
    pub(super) view: Entity<TerminalView>,
    _session: Session,
}

impl Pane {
    pub(super) fn open(cx: &mut TestAppContext, id: u32, follow: bool) -> Pane {
        Pane::open_with(cx, id, Keys { follow, ..Keys::default() })
    }

    pub(super) fn open_with(cx: &mut TestAppContext, id: u32, keys: Keys) -> Pane {
        let session = Session::connect(false).expect("a server inside the test");
        session.close();
        let theme = Theme::new(Appearance::Dark);
        let terminal = cx.update(|cx| cx.new(|cx| Terminal::attach(&session, &pane_info_for_test(id), theme.term, cx)));
        session.unregister(id);
        let (handle, view) = cx.update(|cx| {
            gpui_kit::init(cx);
            gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
                cx.new(|cx| TerminalView::new(terminal.clone(), theme, px(13.0), window, cx))
            })
            .expect("a window")
        });
        cx.update(|cx| view.update(cx, |view, _| view.ground.keys = keys));
        let pane = Pane { handle, terminal, view, _session: session };
        pane.draw(cx);
        pane
    }

    /// What the program prints.
    pub(super) fn print(&self, cx: &mut TestAppContext, text: &str) {
        cx.update(|cx| {
            self.terminal.update(cx, |terminal, _| {
                Processor::<StdSyncHandler>::new().advance(&mut *terminal.term.lock(), text.as_bytes());
            });
        });
    }

    /// Two frames, so that what the first one found is drawn by the second.
    pub(super) fn draw(&self, cx: &mut TestAppContext) {
        cx.update_window(self.handle, |_, window, cx| {
            window.render_frame(cx);
            window.render_frame(cx);
        })
        .expect("the window is open");
    }

    /// The size of the screen as the frame made it.
    pub(super) fn size(&self, cx: &mut TestAppContext) -> (usize, usize) {
        cx.update(|cx| {
            let terminal = self.terminal.read(cx);
            let term = terminal.term.lock();
            (term.columns(), term.screen_lines())
        })
    }

    /// What the band round the cells was painted with in the last frame.
    fn band(&self, cx: &mut TestAppContext) -> Vec<(gpui_kit::Bounds<gpui_kit::Pixels>, gpui_kit::Hsla)> {
        cx.update(|cx| self.view.read(cx).ground.painted.clone())
    }

    /// What the pane wears now, in the colours of the window's look.
    fn worn(&self, cx: &mut TestAppContext) -> Option<gpui_kit::Hsla> {
        cx.update(|cx| {
            let view = self.view.read(cx);
            view.ground.worn(&view.theme.term)
        })
    }
}

fn ink(r: u8, g: u8, b: u8) -> gpui_kit::Hsla {
    to_hsla(Rgb { r, g, b })
}

/// An editor's start: the alternate screen, every cell cleared with the colour of the editor's theme (what a screen erased with a colour set
/// has: the erased cells wear it), and a line of text.
fn editor(r: u8, g: u8, b: u8) -> String {
    format!("\x1b[?1049h\x1b[48;2;{r};{g};{b}m\x1b[2J\x1b[H\x1b[38;2;200;200;200mfn main() {{}}\x1b[0m")
}

#[gpui_kit::test]
fn an_editor_that_paints_its_whole_screen_gives_the_pane_its_colour_and_leaving_takes_it_back(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let pane = Pane::open(cx, 91, true);
    assert_eq!(pane.worn(cx), None, "a shell's screen is the pane's own");
    pane.print(cx, &editor(30, 30, 46));
    pane.draw(cx);
    assert_eq!(pane.worn(cx), Some(ink(30, 30, 46)), "the editor's colour, at the first frame that has all of the edge in it");
    // The program leaves its screen: the pane's own colour is back at the next frame, with no wait for anything.
    pane.print(cx, "\x1b[?1049l");
    pane.draw(cx);
    assert_eq!(pane.worn(cx), None);
}

#[gpui_kit::test]
fn nothing_is_worn_while_the_key_is_off_whatever_the_program_paints(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let pane = Pane::open(cx, 92, false);
    pane.print(cx, &editor(30, 30, 46));
    pane.draw(cx);
    assert_eq!(pane.worn(cx), None, "off is what a pane has always done");
}

#[gpui_kit::test]
fn a_program_that_paints_a_gradient_or_only_some_of_its_edge_gives_the_pane_nothing(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let pane = Pane::open(cx, 93, true);
    let (cols, rows) = pane.size(cx);
    // A gradient down the rows: every row has its own colour, so the first and the last are not one.
    let mut text = String::from("\x1b[?1049h");
    for row in 1..=rows {
        text.push_str(&format!("\x1b[{row};1H\x1b[48;2;{};20;20m\x1b[2K", 20 + row * 3));
    }
    pane.print(cx, &text);
    pane.draw(cx);
    assert_eq!(pane.worn(cx), None, "a gradient has no colour");
    // The colour of the first and last row alone, the rest of the screen the pane's own.
    pane.print(cx, "\x1b[?1049l\x1b[?1049h\x1b[0m\x1b[2J");
    pane.print(cx, "\x1b[1;1H\x1b[48;2;30;30;46m\x1b[2K");
    pane.print(cx, &format!("\x1b[{rows};1H\x1b[48;2;30;30;46m\x1b[2K\x1b[0m"));
    pane.draw(cx);
    assert_eq!(pane.worn(cx), None, "the sides of the screen are the pane's own, and the edge is not all of one colour");
    assert!(cols > 10 && rows > 5, "the window has room for a screen: {cols} by {rows}");
}

#[gpui_kit::test]
fn a_program_that_paints_its_edge_and_not_its_middle_has_the_colour_of_what_the_padding_touches(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let pane = Pane::open(cx, 94, true);
    let (cols, rows) = pane.size(cx);
    let mut text = String::from("\x1b[?1049h\x1b[0m\x1b[2J\x1b[48;2;40;44;52m");
    for row in 1..=rows {
        text.push_str(&format!("\x1b[{row};1H "));
        text.push_str(&format!("\x1b[{row};{cols}H "));
    }
    text.push_str(&format!("\x1b[1;1H{}", " ".repeat(cols - 1)));
    text.push_str(&format!("\x1b[{rows};1H{}", " ".repeat(cols - 1)));
    text.push_str("\x1b[0m");
    pane.print(cx, &text);
    pane.draw(cx);
    assert_eq!(pane.worn(cx), Some(ink(40, 44, 52)), "what the padding touches is all one colour, and that is the colour it takes");
    // One cell of the edge that is another colour is enough to take it back, once the change has stood.
    pane.print(cx, "\x1b[1;5H\x1b[48;2;1;2;3m \x1b[0m");
    crate::widgets::advance_clock(ground::RESCAN * 2);
    pane.draw(cx);
    assert_eq!(pane.worn(cx), Some(ink(40, 44, 52)), "a change waits for the settle before the pane follows it");
    crate::widgets::advance_clock(ground::SETTLE + Duration::from_millis(1));
    pane.draw(cx);
    assert_eq!(pane.worn(cx), None, "and then the edge is not one colour any more");
}

#[gpui_kit::test]
fn a_screen_that_is_torn_for_a_moment_does_not_flicker_the_pane_and_one_that_stays_torn_does_let_it_go(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let pane = Pane::open(cx, 95, true);
    pane.print(cx, &editor(30, 30, 46));
    pane.draw(cx);
    assert_eq!(pane.worn(cx), Some(ink(30, 30, 46)));
    // The program clears with the pane's own colour, as a repaint that begins with a plain clear does, and paints it again at once.
    pane.print(cx, "\x1b[0m\x1b[2J");
    crate::widgets::advance_clock(ground::RESCAN * 2);
    pane.draw(cx);
    assert_eq!(pane.worn(cx), Some(ink(30, 30, 46)), "the torn frame is not followed");
    pane.print(cx, "\x1b[48;2;30;30;46m\x1b[2J");
    crate::widgets::advance_clock(ground::RESCAN * 2);
    pane.draw(cx);
    assert_eq!(pane.worn(cx), Some(ink(30, 30, 46)), "and the repaint ended where it began");
    // A screen that stays unpainted is the program's own: after the settle the pane has its colour back.
    pane.print(cx, "\x1b[0m\x1b[2J");
    crate::widgets::advance_clock(ground::RESCAN * 2);
    pane.draw(cx);
    crate::widgets::advance_clock(ground::SETTLE + Duration::from_millis(1));
    pane.draw(cx);
    assert_eq!(pane.worn(cx), None);
}

#[gpui_kit::test]
fn a_new_look_of_the_window_lets_go_of_the_old_colour_at_once_and_takes_the_programs_colour_in_the_new_palette(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let pane = Pane::open(cx, 96, true);
    // A colour of the palette (blue, 4) and not of the program: it is another colour in another look.
    pane.print(cx, "\x1b[?1049h\x1b[44m\x1b[2J\x1b[H\x1b[0m");
    pane.draw(cx);
    let dark = Theme::new(Appearance::Dark);
    let light = Theme::new(Appearance::Light);
    assert_eq!(pane.worn(cx), Some(to_hsla(dark.term.ansi[4])));
    assert_ne!(dark.term.ansi[4], light.term.ansi[4], "the two looks have two blues");
    cx.update(|cx| pane.view.update(cx, |view, cx| view.set_theme(light, cx)));
    // The test's window draws the frame that the new look asks for inside the update above, as a window does a moment later; what is pinned
    // is that the dark look's blue is not worn in the light look at any time, and `ground::tests` pins that the let-go comes before the new read.
    assert_ne!(pane.worn(cx), Some(to_hsla(dark.term.ansi[4])), "the colour of the old look is not worn in the new");
    pane.draw(cx);
    assert_eq!(pane.worn(cx), Some(to_hsla(light.term.ansi[4])), "and the program's blue is the one of the new look");
}

#[gpui_kit::test]
fn two_panes_with_two_programs_wear_a_colour_each_and_one_leaving_does_not_touch_the_other(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let first = Pane::open(cx, 97, true);
    let second = Pane::open(cx, 98, true);
    first.print(cx, &editor(30, 30, 46));
    second.print(cx, &editor(253, 246, 227));
    first.draw(cx);
    second.draw(cx);
    assert_eq!((first.worn(cx), second.worn(cx)), (Some(ink(30, 30, 46)), Some(ink(253, 246, 227))));
    first.print(cx, "\x1b[?1049l");
    first.draw(cx);
    second.draw(cx);
    assert_eq!((first.worn(cx), second.worn(cx)), (None, Some(ink(253, 246, 227))));
}

#[gpui_kit::test]
fn a_pane_that_is_told_to_stop_following_has_its_own_colour_back_in_the_same_turn(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let pane = Pane::open(cx, 99, true);
    pane.print(cx, &editor(30, 30, 46));
    pane.draw(cx);
    assert!(pane.worn(cx).is_some());
    let changed = cx.update(|cx| pane.view.update(cx, |view, _| view.ground.set_keys(Keys { follow: false, ..Keys::default() })));
    assert!(changed, "it was wearing something");
    assert_eq!(pane.worn(cx), None);
    pane.draw(cx);
    assert_eq!(pane.worn(cx), None, "and the next frame does not take it again");
    // Turned on again, the next frame reads the screen that is there.
    cx.update(|cx| pane.view.update(cx, |view, _| view.ground.set_keys(Keys { follow: true, ..Keys::default() })));
    pane.draw(cx);
    assert_eq!(pane.worn(cx), Some(ink(30, 30, 46)));
}

/// A rectangle as its four numbers: left, top, width, height.
fn numbers(rect: &gpui_kit::Bounds<gpui_kit::Pixels>) -> [f32; 4] {
    [f32::from(rect.origin.x), f32::from(rect.origin.y), f32::from(rect.size.width), f32::from(rect.size.height)]
}

fn extend() -> Keys {
    // Mended to the NEW fact (b3174): `extend` is one of two words that carry (`extend` and `extend-always`), so the key is not a yes or a no.
    Keys { extend: ground::Extend::Checked, ..Keys::default() }
}

fn extend_always() -> Keys {
    Keys { extend: ground::Extend::Always, ..Keys::default() }
}

#[gpui_kit::test]
fn a_lone_cell_at_the_edge_is_left_out_by_extend_and_carried_by_extend_always(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    // The program paints one cell of the first column and nothing else: a mark, not a panel.
    let paint = "\x1b[?1049h\x1b[5;1H\x1b[48;2;60;20;20m \x1b[0m";
    let checked = Pane::open_with(cx, 106, extend());
    checked.print(cx, paint);
    checked.draw(cx);
    assert!(checked.band(cx).is_empty(), "extend carries nothing out of a cell that no neighbour shares its colour with: {:?}", checked.band(cx));
    let always = Pane::open_with(cx, 107, extend_always());
    always.print(cx, paint);
    always.draw(cx);
    let band = always.band(cx);
    assert_eq!(band.len(), 1, "extend-always carries it, as the band always carried a cell: {band:?}");
    assert_eq!(band[0].1, ink(60, 20, 20));
    assert_eq!(numbers(&band[0].0)[2], crate::config::PADDING_USUAL, "a band as wide as the room at the side");
    // The same cell with its neighbour of the colour is a panel to both words.
    let pair = Pane::open_with(cx, 108, extend());
    pair.print(cx, "\x1b[?1049h\x1b[5;1H\x1b[48;2;60;20;20m  \x1b[0m");
    pair.draw(cx);
    assert_eq!(pair.band(cx).len(), 1, "two cells in a row are a panel: {:?}", pair.band(cx));
}

#[gpui_kit::test]
fn an_editor_that_paints_all_its_cells_has_its_colour_carried_into_the_band_all_round_and_the_shell_has_none(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let pane = Pane::open_with(cx, 101, extend());
    assert!(pane.band(cx).is_empty(), "a shell's cells have the pane's own colour and carry nothing out");
    pane.print(cx, &editor(30, 30, 46));
    pane.draw(cx);
    let band = pane.band(cx);
    assert_eq!(band.len(), 3, "one colour all round is a strip at each side and one under: {band:?}");
    assert!(band.iter().all(|(_, colour)| *colour == ink(30, 30, 46)), "the colour of the edge cells: {band:?}");
    let [left, right, bottom] = [numbers(&band[0].0), numbers(&band[1].0), numbers(&band[2].0)];
    assert_eq!(left[2], crate::config::PADDING_USUAL, "the left strip is the band at the side: {left:?}");
    assert!(right[2] >= crate::config::PADDING_USUAL && right[2] < crate::config::PADDING_USUAL + 40.0, "the right strip is the band and what the cells do not fill of the width: {right:?}");
    assert!(bottom[3] >= crate::config::PADDING_Y_USUAL && bottom[3] < crate::config::PADDING_Y_USUAL + 40.0, "the bottom strip is the band and what the cells do not fill of the height: {bottom:?}");
    assert!((left[1] + left[3] - bottom[1]).abs() < 0.01, "the sides end where the bottom begins: {left:?} {bottom:?}");
    assert!((bottom[0] + bottom[2] - (right[0] + right[2] - crate::config::PADDING_USUAL)).abs() < 0.01, "and the bottom stops short of the corners: {right:?} {bottom:?}");
    // The program leaves: the band is the pane's own colour again at the next frame.
    pane.print(cx, "\x1b[?1049l");
    pane.draw(cx);
    assert!(pane.band(cx).is_empty(), "{:?}", pane.band(cx));
}

#[gpui_kit::test]
fn with_background_chosen_nothing_is_carried_whatever_the_program_paints(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let pane = Pane::open_with(cx, 102, Keys::default());
    pane.print(cx, &editor(30, 30, 46));
    pane.draw(cx);
    assert!(pane.band(cx).is_empty(), "background is what a pane has always done");
    // And a pane that is told to extend carries at its next frame, and one told to stop lets go at once.
    cx.update(|cx| pane.view.update(cx, |view, _| view.ground.set_keys(extend())));
    pane.draw(cx);
    assert_eq!(pane.band(cx).len(), 3);
    cx.update(|cx| pane.view.update(cx, |view, _| view.ground.set_keys(Keys::default())));
    assert!(pane.band(cx).is_empty(), "a pane that is told to stop has its own colour back in the same turn");
}

#[gpui_kit::test]
fn a_status_line_of_its_own_colour_is_carried_to_the_edge_by_the_rows_and_the_columns_it_stands_on(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let pane = Pane::open_with(cx, 103, extend());
    let (_, rows) = pane.size(cx);
    // The program leaves the cells of the first rows as they are (the pane's own colour) and paints the last row in a colour of its own.
    pane.print(cx, &format!("\x1b[?1049h\x1b[{rows};1H\x1b[48;2;60;20;20m\x1b[2K\x1b[0m"));
    pane.draw(cx);
    let band = pane.band(cx);
    assert_eq!(band.len(), 3, "the row's two ends and the columns under it: {band:?}");
    assert!(band.iter().all(|(_, colour)| *colour == ink(60, 20, 20)), "{band:?}");
    let [left, right, bottom] = [numbers(&band[0].0), numbers(&band[1].0), numbers(&band[2].0)];
    assert!((left[3] - right[3]).abs() < 0.01 && left[3] > 4.0, "the sides are the height of the one row, no more: {left:?} {right:?}");
    assert!((left[1] + left[3] - bottom[1]).abs() < 0.01, "and they end where the strip under the columns begins: {left:?} {bottom:?}");
}

#[gpui_kit::test]
fn a_screen_with_a_gradient_down_its_edge_carries_a_strip_for_each_row_and_never_a_colour_that_is_not_in_a_cell(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let pane = Pane::open_with(cx, 104, extend());
    let (_, rows) = pane.size(cx);
    let mut text = String::from("\x1b[?1049h");
    for row in 1..=rows {
        text.push_str(&format!("\x1b[{row};1H\x1b[48;2;{};20;20m\x1b[2K", 20 + row * 3));
    }
    pane.print(cx, &text);
    pane.draw(cx);
    let band = pane.band(cx);
    // A strip for each row at each side and one for the last row under the columns: the colours are the cells' own.
    assert_eq!(band.len(), 2 * rows + 1, "{} strips for {rows} rows", band.len());
    for (_, colour) in &band {
        assert!((1..=rows).any(|row| *colour == ink((20 + row * 3) as u8, 20, 20)), "a colour that no cell has: {colour:?}");
    }
}

#[gpui_kit::test]
fn a_screen_that_is_torn_for_a_moment_with_a_cell_missing_at_the_edge_carries_what_is_there(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let pane = Pane::open_with(cx, 105, extend());
    pane.print(cx, &format!("{}\x1b[1;1H\x1b[0m ", editor(30, 30, 46)));
    pane.draw(cx);
    let band = pane.band(cx);
    // The first cell of the first row has its own colour back, so the left strip starts one row down; nothing is a hole in the other sides.
    assert_eq!(band.len(), 3, "{band:?}");
    assert!(numbers(&band[0].0)[3] > 0.0);
}

/// The window made this many points wider and taller (narrower and shorter when negative) and the pane drawn: its grid is another size.
fn resize_pane(cx: &mut TestAppContext, pane: &Pane, wide: f32, high: f32) {
    cx.update_window(pane.handle, |_, window, cx| {
        let now = window.viewport_size();
        window.resize(gpui_kit::size(now.width + px(wide), now.height + px(high)));
        window.bounds_changed(cx);
    })
    .expect("the window is open");
    pane.draw(cx);
}

#[gpui_kit::test]
fn a_pane_made_another_size_keeps_the_programs_colour_while_the_program_draws_again_and_lets_go_when_it_does_not(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let pane = Pane::open_with(cx, 7771, Keys { follow: true, extend: ground::Extend::Always, ..Keys::default() });
    pane.print(cx, &editor(30, 30, 46));
    pane.draw(cx);
    let (worn, band) = (pane.worn(cx), pane.band(cx));
    assert!(worn.is_some() && !band.is_empty(), "the editor's colour is worn and carried into the band");
    let grid = pane.size(cx);
    // The pane is made bigger; the editor has not drawn its screen again, so the cells that are new have no colour, and the edge is not one.
    resize_pane(cx, &pane, 120.0, 60.0);
    assert_ne!(pane.size(cx), grid, "the grid is another size");
    // Frames for longer than the settle takes, and the pane still wears what it wore: without the hold the settle would have let it go by the second.
    for _ in 0..3 {
        crate::widgets::advance_clock(ground::SETTLE);
        pane.draw(cx);
        assert_eq!(pane.worn(cx), worn, "held while the hold is on");
    }
    // The editor draws its screen again: the colour stands as it stood, with no frame between that had another.
    pane.print(cx, "\x1b[48;2;30;30;46m\x1b[2J\x1b[H\x1b[0m");
    crate::widgets::advance_clock(ground::RESCAN * 2);
    pane.draw(cx);
    assert_eq!(pane.worn(cx), worn);
    // Made another size once more, and this time the program clears its screen and does not draw: not one cell of the edge has a colour, and the
    // strips of the band are the ones from before, laid on the grid as it is, while the hold is on.
    resize_pane(cx, &pane, -120.0, -60.0);
    pane.print(cx, "\x1b[0m\x1b[2J");
    crate::widgets::advance_clock(ground::RESCAN * 2);
    pane.draw(cx);
    assert_eq!(pane.worn(cx), worn, "held at the first frame of a screen that is blank");
    assert!(!pane.band(cx).is_empty(), "the band is held with it");
    // After the hold and the settle the pane is its own colour again.
    crate::widgets::advance_clock(ground::RESIZE_SETTLE);
    pane.draw(cx);
    crate::widgets::advance_clock(ground::SETTLE + Duration::from_millis(1));
    pane.draw(cx);
    assert_eq!(pane.worn(cx), None, "a screen that stays blank is the program's own");
    assert!(pane.band(cx).is_empty(), "and the band is the pane's own colour with it");
}
