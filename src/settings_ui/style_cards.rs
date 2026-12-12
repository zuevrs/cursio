//! The two cards of the row `Interface style` (`build119`, t3): a live miniature of the window in Glass and one in Classic. Each is drawn from the
//! tokens of the scheme that is in use, the same `Theme` the window is made of (once as it is, once with the glass on it), so that the picture cannot
//! say what the window does not look like; the Glass one stands over a backdrop of two colours so that what shows through is seen, and the Classic one
//! stands over the same, solid, so that what does not is seen too.
//!
//! What a miniature is made of is plain numbers (`Block`: a part, and where it is as a fraction of the window), so that a test can read them; the divs
//! are drawn from those numbers. Nothing here moves or asks for a frame: the pictures are drawn when the page is, and follow the scheme and the mode.

use super::mac_only::windows_here;
use super::*;
use crate::backdrop::Backdrop;
use crate::config::InterfaceStyle;
use crate::theme::{Theme, glass_supported};
use gpui_kit::{Hsla, linear_color_stop, linear_gradient, relative};
use crate::design::skin::Skin;
use crate::design::{Form, Shaped};

#[cfg(test)]
mod classic_ground_tests;

/// How big the picture of a card is, in design points: a window a little wider than it is tall.
pub(crate) const CARD_PICTURE: (f32, f32) = (170.0, 104.0);

/// How wide the ring of the style in use is, and how much room the track leaves between its two cards: the numbers of the cards of Rex Beta's
/// settings (2.5 points of ring, 6 between the cards). The ring is drawn by a `Skin`, which takes a width that is not a whole number of points.
const RING: f32 = 2.5;
const CARD_GAP: f32 = 6.0;

/// The two colours of the backdrop that the miniatures stand over: a blue that goes into a rose, so that a window that lets them through is seen to,
/// whatever the look.
const DESKTOP: [u32; 2] = [0x3f7fc4, 0xd4668f];

/// The words under the cards: what each style is, and why the Glass card cannot be what it says. A Mac's say what its System Settings call the switch; Windows' name the three switches of Windows that make a window solid.
pub(super) const NOTE: &str = tr_const!("Glass lets the desktop show faintly through the window. Classic is solid.");
pub(super) const NOTE_REDUCED: &str = tr_const!("Reduce transparency is on in System Settings: Classic is used");
pub(super) const NOTE_UNSUPPORTED: &str = tr_const!("This computer cannot show the desktop through a window: Classic is used");
pub(super) const NOTE_WINDOWS: &str = tr_const!("Glass lets the desktop show faintly through the window. Classic does not.");
pub(super) const NOTE_REDUCED_WINDOWS: &str = tr_const!("Windows is set to show no transparency (Transparency effects, Battery saver or high contrast): Classic is used");
pub(super) const NOTE_UNSUPPORTED_WINDOWS: &str = tr_const!("This version of Windows cannot show the desktop through a window: Classic is used");

/// What a part of a miniature window is, which says what it is filled with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Piece {
    /// The sidebar: the `sidebar` tone with the alpha of the glass, and bare (the ground) in Classic.
    Side,
    /// The row of the sidebar that is picked: the pill of `design::picked_look`.
    Picked,
    /// A bar that stands for a line of words: a title, and a quieter line.
    Title,
    Line,
    /// The pane, a card on the window.
    Pane,
    /// A field, which is a well with its edge.
    Field,
    /// A button, the quiet one, with the lighter top edge on the Glass.
    Button,
}

/// A part of a miniature, and where it is in the window: the left and top edge, the width and the height, each as a fraction of the window's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Block {
    pub(super) piece: Piece,
    pub(super) x: f32,
    pub(super) y: f32,
    pub(super) w: f32,
    pub(super) h: f32,
}

const fn at(piece: Piece, x: f32, y: f32, w: f32, h: f32) -> Block {
    Block { piece, x, y, w, h }
}

/// Where the window stands in the picture, as fractions of it: a margin of backdrop all round.
pub(super) const WINDOW: (f32, f32, f32, f32) = (0.05, 0.08, 0.90, 0.84);

/// The parts of the window: a sidebar of three rows, one of them picked, and a pane with two lines of words, a field and a button.
pub(super) fn blocks() -> Vec<Block> {
    use Piece::*;
    vec![
        at(Side, 0.0, 0.0, 0.30, 1.0),
        at(Picked, 0.04, 0.10, 0.22, 0.17),
        at(Title, 0.08, 0.16, 0.13, 0.05),
        at(Line, 0.08, 0.37, 0.15, 0.05),
        at(Line, 0.08, 0.57, 0.11, 0.05),
        at(Pane, 0.33, 0.07, 0.63, 0.86),
        at(Title, 0.38, 0.17, 0.46, 0.06),
        at(Line, 0.38, 0.29, 0.33, 0.06),
        at(Field, 0.38, 0.47, 0.52, 0.16),
        at(Button, 0.38, 0.72, 0.24, 0.15),
    ]
}

/// How round a part is, in design points: what is small is rounder than what is big. The window's own corner is the small one of the ladder.
fn radius(piece: Piece) -> f32 {
    match piece {
        Piece::Side => 0.0,
        Piece::Pane => 4.0,
        Piece::Picked | Piece::Field | Piece::Button => 3.0,
        Piece::Title | Piece::Line => 1.5,
    }
}

/// The glass of the window, as the picture lays it over the backdrop: the tint that the system's glass has (`Theme::tint`, the one number of
/// `glass_style.rs`), a part of the look's own colour.
fn tint_of(theme: &Theme) -> Hsla {
    let [r, g, b, a] = theme.tint;
    gpui_kit::Rgba { r, g, b, a }.into()
}

/// What the sidebar is filled with: the glass's own fill, and nothing in Classic, where it is the window's ground.
fn side_fill(theme: &Theme) -> Hsla {
    if theme.glass { theme.glass_fills.side } else { gpui_kit::transparent_black() }
}

/// Where a part is drawn. A window of a Mac lays its cards as Rex Beta's window does, in either style (`workspace/one_surface.rs`): the pane touches the edge of the list (the list's
/// column is the ground) and keeps the one gutter at its top, right edge and foot, so the miniature of Glass and the miniature of Classic do the same and show no rim beside the list;
/// a window of Windows (`windows`) keeps its cards on the ground all round.
fn drawn(block: &Block, windows: bool) -> Block {
    if !windows && block.piece == Piece::Pane {
        let edge = blocks().iter().find(|side| side.piece == Piece::Side).map_or(block.x, |side| side.x + side.w);
        Block { x: edge, w: block.x + block.w - edge, ..*block }
    } else {
        *block
    }
}

/// One part of a miniature, drawn in the colours of a theme.
fn piece(block: &Block, theme: &Theme) -> Div {
    let block = drawn(block, windows_here());
    let corner = px(radius(block.piece));
    // Every corner of the pane is round, in both styles: the gutter is ground on three sides and the edge of the list on the fourth.
    let part = div().absolute().left(relative(block.x)).top(relative(block.y)).w(relative(block.w)).h(relative(block.h)).rounded(corner);
    match block.piece {
        Piece::Side => part.bg(side_fill(theme)),
        Piece::Picked => part.picked_pill(theme),
        Piece::Title => part.bg(theme.text_dim),
        Piece::Line => part.bg(theme.text_faint),
        Piece::Pane => part.bg(theme.card),
        Piece::Field => part.tone(theme, Tone::Well).edged(design::edge(theme, Tone::Well)),
        Piece::Button => part.bg(design::quiet(theme).fill).children(controls::top_edge(theme, crate::design::Corner::following(radius(Piece::Button)))),
    }
}

/// What the window of a miniature is filled with. The Glass window is the system's glass tinted with the look, which the desktop shows through; the Classic one is the look's ground, solid
/// (the grey of Mica only where the window really shows it, which is a material that the environment forces: `classic_look`).
fn ground_of(theme: &Theme) -> Hsla {
    if theme.glass {
        tint_of(theme)
    } else if theme.backdrop == Backdrop::Mica {
        let level = f32::from(crate::glass_style::mica_typical(theme.appearance == crate::theme::Appearance::Dark)) / 255.0;
        gpui_kit::Rgba { r: level, g: level, b: level, a: 1.0 }.into()
    } else {
        Hsla { a: 1.0, ..design::fill(theme, Tone::Ground) }
    }
}

/// The picture of one card: the backdrop, the window over it in the style's own tokens, and the ring of the style that is in use. `dim` says that
/// the style cannot be what it shows (Reduce transparency is on).
fn picture(theme: &Theme, ring: Option<Hsla>, dim: bool) -> Div {
    let (width, height) = CARD_PICTURE;
    let (x, y, w, h) = WINDOW;
    let [from, to] = DESKTOP.map(|hex| Hsla::from(gpui_kit::rgb(hex)));
    // The backdrop has the corner of the ring over it: a clip is a rectangle, so a gradient left square would show its corners outside the ring's curve.
    let backdrop = div()
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .shaped(Form::Mark)
        .bg(linear_gradient(135.0, linear_color_stop(from, 0.0), linear_color_stop(to, 1.0)));
    let ground = ground_of(theme);
    let window = div()
        .absolute()
        .left(relative(x))
        .top(relative(y))
        .w(relative(w))
        .h(relative(h))
        .shaped(Form::Mark)
        .overflow_hidden()
        .bg(ground)
        .children(blocks().iter().map(|block| piece(block, theme)));
    div()
        .relative()
        .flex_none()
        .w(px(width))
        .h(px(height))
        .overflow_hidden()
        .child(backdrop)
        .child(window)
        .when_some(ring, |picture, colour| picture.child(Skin::new(px(Form::Mark.corner().points())).ring(colour, px(RING)).element()))
        .when(dim, |picture| picture.opacity(0.45))
}

/// What the row shows on this computer and with this setting of the system.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Plan {
    /// Whether the Glass card is there at all: not where the computer cannot show the desktop through a window.
    pub(super) glass_card: bool,
    /// Whether it is dimmed: Reduce transparency is on, so Classic is used whatever is chosen.
    pub(super) dimmed: bool,
    /// The one line under the cards.
    pub(super) note: &'static str,
}

/// What the row shows, from whether the build can show the desktop through a window, whether the system asks for less transparency, and whether the system is Windows (which says it in its own words).
pub(super) fn plan(supported: bool, reduce_transparency: bool, windows: bool) -> Plan {
    let (note, reduced, unsupported) = if windows { (tr!(NOTE_WINDOWS), tr!(NOTE_REDUCED_WINDOWS), tr!(NOTE_UNSUPPORTED_WINDOWS)) } else { (tr!(NOTE), tr!(NOTE_REDUCED), tr!(NOTE_UNSUPPORTED)) };
    match (supported, reduce_transparency) {
        (false, _) => Plan { glass_card: false, dimmed: false, note: unsupported },
        (true, true) => Plan { glass_card: true, dimmed: true, note: reduced },
        (true, false) => Plan { glass_card: true, dimmed: false, note },
    }
}

/// How wide the track of the two cards is, side by side, in design points: the cards, the room round each and between them, and the track's own.
pub(crate) fn track_width() -> f32 {
    2.0 * (CARD_PICTURE.0 + 2.0 * controls::SM) + CARD_GAP + 2.0 * controls::XS
}

/// The two looks the miniatures are drawn in, from the theme the window wears: its scheme (its mode's own, where it wears one that is not in
/// the catalogue) as it is, and with the glass. Nothing is kept between frames, so a change of scheme or of mode is in the next frame drawn.
pub(super) fn miniatures(worn: &Theme) -> (Theme, Theme) {
    let scheme = schemes::find(worn.scheme).unwrap_or_else(|| schemes::default_for(worn.appearance));
    let plain = Theme::from_scheme(scheme);
    // On Windows the cards are drawn on what the window really has behind it: the blur of acrylic under Glass (`backdrop::chosen`), and under Classic what the plan asks for, which
    // the window covers (`classic_look`). Nowhere else is there a material, and a test has none.
    let behind = |style: InterfaceStyle| crate::backdrop::chosen(style).backdrop();
    (classic_look(plain, behind(InterfaceStyle::Classic)), plain.glassy().on(behind(InterfaceStyle::Glass)))
}

/// The Classic look as the card shows it over `behind`: as the window wears it, by the one rule of whether a window sees through (`glass::dressed`). The window lays its own solid ground over
/// whatever the system draws behind it, Mica included, so the card has the scheme's solid ground and its own words there; only a material that the environment forces, which the window then
/// shows through, is drawn behind the card.
fn classic_look(plain: Theme, behind: Backdrop) -> Theme {
    crate::glass::dressed(plain.on(behind), behind)
}

impl SettingsView {
    /// What the row says of itself, for tests and scripts: the style that is chosen, which cards it shows, and the one line under them.
    pub(super) fn describe_interface_style(&self) -> String {
        let plan = plan(glass_supported(), crate::access::reduce_transparency(), windows_here());
        let chosen = match self.config.interface_style {
            InterfaceStyle::Glass => "glass",
            InterfaceStyle::Classic => "classic",
        };
        let cards = match (plan.glass_card, plan.dimmed) {
            (false, _) => "classic only",
            (true, true) => "glass (dimmed), classic",
            (true, false) => "glass, classic",
        };
        format!("  interface style: {chosen}; cards: {cards}; miniatures of: {}; note: {}\n", miniatures(&self.theme).0.scheme, plan.note)
    }

    /// The row's control: the two cards, Glass and Classic, with the note under them. Where the computer cannot show the desktop through a window
    /// there are no cards, only the note. The cards go onto a second line where the room ends (`RowFit::Tall`, as the pictures of a look do): side
    /// by side where the window has room for both, one over the other where it has not (a window of 410 points or less is one of those).
    pub(super) fn style_cards(&self, cx: &mut Context<Self>) -> Div {
        let column = div().flex().flex_col().items_start().gap(px(controls::SM)).min_w_0();
        let plan = plan(glass_supported(), crate::access::reduce_transparency(), windows_here());
        let note = named(
            div().max_w(px(track_width())).text_size(px(12.0)).line_height(px(17.0)).text_color(self.theme.text_dim).child(plan.note),
            || "style-note".to_string(),
        );
        if !plan.glass_card {
            return column.child(note);
        }
        let (plain, glass) = miniatures(&self.theme);
        let chosen = self.config.interface_style;
        let group = [(tr!("Glass"), Pick::InterfaceStyle(InterfaceStyle::Glass)), (tr!("Classic"), Pick::InterfaceStyle(InterfaceStyle::Classic))];
        // accent: own-colour — the ring of the style that is in use is the look's accent, as the picture of a look in the list of looks is
        let ring = |style: InterfaceStyle| (chosen == style).then_some(self.theme.accent);
        let cards = [
            self.preset("style-card", &group, 0, chosen == InterfaceStyle::Glass, picture(&glass, ring(InterfaceStyle::Glass), plan.dimmed), cx),
            self.preset("style-card", &group, 1, chosen == InterfaceStyle::Classic, picture(&plain, ring(InterfaceStyle::Classic), false), cx),
        ];
        // The track of `controls::picture_track`, that wraps: it is as wide as its two cards and no wider, and never wider than the room it is given.
        let track = div()
            .flex()
            .flex_wrap()
            .items_start()
            .gap(px(CARD_GAP))
            .p(px(controls::XS))
            .shaped(Form::Panel)
            .tone(&self.theme, Tone::Well)
            .when(self.theme.glass, |track| track.edge(&self.theme, Tone::Well))
            .max_w(px(track_width()))
            .min_w_0()
            .children(cards);
        column.child(track).child(note)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_part_of_a_miniature_is_inside_the_window_and_the_window_is_inside_the_picture() {
        let (x, y, w, h) = WINDOW;
        assert!(x >= 0.0 && y >= 0.0 && x + w <= 1.0 && y + h <= 1.0, "the window is inside the picture: {WINDOW:?}");
        assert!(x > 0.0 && y > 0.0, "the backdrop shows round the window");
        for block in blocks() {
            assert!(block.x >= 0.0 && block.y >= 0.0 && block.w > 0.0 && block.h > 0.0, "{block:?}");
            assert!(block.x + block.w <= 1.0 + 1e-6 && block.y + block.h <= 1.0 + 1e-6, "{block:?} is inside the window");
        }
        let in_the_side = |piece: Piece| blocks().iter().filter(|block| block.piece == piece && block.x + block.w <= 0.30).count();
        assert_eq!(in_the_side(Piece::Picked), 1, "one row of the sidebar is picked");
        assert_eq!(in_the_side(Piece::Title), 1, "and it has its title in the pill");
        assert_eq!(in_the_side(Piece::Line), 2, "the two rows that are not picked are two lines of words");
    }

    #[test]
    fn on_a_mac_the_miniatures_pane_touches_the_list_and_keeps_one_gutter_in_either_style_and_only_windows_keeps_the_ground() {
        // design34: Classic's miniature kept the ground all round ("Classic keeps the ground all round") until Classic took the Glass's gutter; `drawn` has no style in it any more, so
        // both cards of the row draw the pane as the window lays it.
        let pane = blocks().into_iter().find(|block| block.piece == Piece::Pane).expect("the miniature has a pane");
        let side = blocks().into_iter().find(|block| block.piece == Piece::Side).expect("the miniature has a list");
        let mac = drawn(&pane, false);
        assert!((mac.x - (side.x + side.w)).abs() < 1e-6, "the pane touches the edge of the list: {mac:?}");
        assert!((mac.x + mac.w - (pane.x + pane.w)).abs() < 1e-6, "and its right edge stays where it was: {mac:?}");
        assert_eq!((mac.y, mac.h), (pane.y, pane.h), "and so do its top and its foot");
        // The same ground at the top, the right edge and the foot, in the points of the window that the picture draws (one gutter, as small as the picture is).
        let (width, height) = (WINDOW.2 * CARD_PICTURE.0, WINDOW.3 * CARD_PICTURE.1);
        let (top, right, foot) = (mac.y * height, (1.0 - mac.x - mac.w) * width, (1.0 - mac.y - mac.h) * height);
        assert!((top - right).abs() < 0.5 && (top - foot).abs() < 0.5, "one gutter at the top, the right edge and the foot: {top} {right} {foot}");
        assert_eq!(drawn(&pane, true), pane, "a window of Windows keeps the ground all round");
        for block in blocks().iter().filter(|block| block.piece != Piece::Pane) {
            assert_eq!(drawn(block, false), *block, "nothing but the pane moves: {block:?}");
        }
    }

    #[test]
    fn the_row_shows_the_two_cards_where_the_desktop_can_show_through_and_a_note_alone_where_it_cannot() {
        assert_eq!(plan(true, false, false), Plan { glass_card: true, dimmed: false, note: NOTE });
        assert_eq!(plan(true, true, false), Plan { glass_card: true, dimmed: true, note: NOTE_REDUCED });
        for reduced in [false, true] {
            let plan = plan(false, reduced, false);
            assert!(!plan.glass_card && !plan.dimmed, "nothing to dim where there is no Glass card");
            assert_eq!(plan.note, NOTE_UNSUPPORTED);
        }
        // The one line says what Reduce transparency does, in the words of System Settings.
        assert!(NOTE_REDUCED.starts_with("Reduce transparency is on in System Settings"), "{NOTE_REDUCED}");
        assert!(NOTE.contains("Glass") && NOTE.contains("Classic"), "{NOTE}");
    }

    #[test]
    fn on_windows_the_row_is_the_same_two_cards_and_the_notes_name_the_switches_of_windows() {
        // Windows shows the desktop through a window from the version that blurs it (`backdrop::glass_here`), so the row has its cards there too.
        assert_eq!(plan(true, false, true), Plan { glass_card: true, dimmed: false, note: NOTE_WINDOWS });
        assert_eq!(plan(true, true, true), Plan { glass_card: true, dimmed: true, note: NOTE_REDUCED_WINDOWS });
        for reduced in [false, true] {
            let plan = plan(false, reduced, true);
            assert!(!plan.glass_card && !plan.dimmed, "nothing to dim where there is no Glass card");
            assert_eq!(plan.note, NOTE_UNSUPPORTED_WINDOWS);
        }
        // The words are Windows' own: the three switches that make a window solid are named, and no word is a Mac's.
        for switch in ["Transparency effects", "Battery saver", "high contrast"] {
            assert!(NOTE_REDUCED_WINDOWS.contains(switch), "{NOTE_REDUCED_WINDOWS}");
        }
        for note in [NOTE_WINDOWS, NOTE_REDUCED_WINDOWS, NOTE_UNSUPPORTED_WINDOWS] {
            assert!(!note.contains("System Settings") && !note.contains("Mac") && !note.contains("Reduce transparency"), "{note}");
            assert!(!note.contains("machine") && !note.contains("copy"), "the window's vocabulary: {note}");
        }
    }

    #[test]
    fn the_miniatures_are_the_scheme_that_is_worn_as_it_is_and_with_the_glass_whatever_the_window_wears() {
        for scheme in schemes::all() {
            let worn = Theme::from_scheme(scheme);
            for wears in [worn, worn.glassy()] {
                let (plain, glass) = miniatures(&wears);
                assert_eq!(plain, worn, "{}: the Classic card is the scheme as it is", scheme.name);
                assert!(!plain.glass && glass.glass, "{}: only the Glass card has the glass", scheme.name);
                assert_eq!(glass.scheme, scheme.id, "{}", scheme.name);
                // What the preview lays under the panes is the tint of the one table (`glass_style`), at the strength of the look's mode.
                let dark = scheme.family == crate::theme::Appearance::Dark;
                assert_eq!(tint_of(&glass).a, crate::glass_style::tint_alpha(dark), "{}: the tint of the preview", scheme.name);
                assert_eq!(side_fill(&glass), glass.glass_fills.side, "{}: the Glass sidebar", scheme.name);
                assert_eq!(side_fill(&plain).a, 0.0, "{}: the Classic sidebar is the window's ground", scheme.name);
            }
        }
        // A look the catalogue does not have is drawn in its mode's own.
        let mut stray = Theme::new(crate::theme::Appearance::Light);
        stray.scheme = "no-such-look";
        assert_eq!(miniatures(&stray).0.scheme, schemes::default_for(crate::theme::Appearance::Light).id);
    }

    #[test]
    fn the_track_is_wider_than_two_pictures_and_than_the_page_of_a_narrow_window() {
        // The exact sum is not pinned (a gap is a look); that the track holds two pictures and the room round them is.
        assert!(track_width() > 2.0 * CARD_PICTURE.0, "the track holds two pictures");
        assert!(track_width() > 340.0, "wider than the page of a window of 410 points has, so that the cards are one over the other there");
    }
}
