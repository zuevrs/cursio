//! What a surface is, said once. A call site says `Tone::Raised` and never writes a stroke or an alpha: surfaces are told
//! apart by one step of tone, and the vocabulary is this small on purpose.
//!
//! Four tones, all solid. `Ground` is the window (the one tone that lets the desktop through, and only when the window is
//! glass), `Raised` a pane or a panel on it, `Sunken` a well in either (an input, a track, a column) and `Floating` what
//! comes over the rest (a menu, a popover, the palette), which has a shadow and no outline. What sits in a pane has no
//! fill at rest: `hover`, `selected` and `pressed` give it the tone taken a few per cent towards the text. One fill besides
//! the ground is see-through: the pill of the picked tab on a dark scheme (`picked_look`), so that it takes the glass.
//!
//! The scale. Spacing is 4, 8, 12, 16 and 24 points (and the half-rung 6, `HALF`, for the room above and below the words of a tip, a pill or a
//! note) and nothing in the frame is spaced by another number; a corner is the one of the FORM of the frame (the family below, `shape`), never a number written where the frame is
//! built. Controls re-export the spacing (`controls::XS`).
//!
//! Strokes. Only four are allowed anywhere: the ring of the control that has the keyboard (`focus_ring`: the writing fields of a
//! Thread are the one place that has none, they say where the keyboard is by the caret and by ONE step of their own edge,
//! `keyed_edge`), a divider of one point between two groups of one surface when space cannot do it (`divider`), the line round the
//! focused pane (`Theme::pane_focus`), and, since the owner's word of 2026-10-18 (law 1, amended), the edge of one point round a card,
//! a field and a floating thing, and round no other box (`edge`). A shadow is the one colour that is see-through, being a shadow.
//!
//! THE FAMILY OF SHAPES (the owner's A900d and A1152a, «все в разнобой по формам элементов»; `shape.rs` is the code of this table, `look_rules.rs` the lint that reads the sources). A frame is of one FORM
//! and has the corner, the rim and the fill of its form wherever it stands, through one constructor (`.shaped(Form::Card)`): no call site writes a number, a rung or `rounded_full()`. A round frame is round
//! because of what it is (a dot, a bar, a state, a count, a switch, a disc that has an icon and no word, the chip of a tab, a plate of discs) and never for the sake of looking soft: a button, a chip or a choice
//! that holds words is a Chip or a Control by its height, in the Shell as in the work (his word of 2026-10-23, «много мест где пилюли такие еще прям круглые»).
//!
//! ```text
//! form      corner         height        rim                      fill (Surface tone)          what it holds, how it nests
//! Round     capsule        under 20      none                     what it says                 a dot, a bar, a ring, a track and its fill, a state or count pill
//! Press     capsule        28 (24 dense) none                     none, hover and pressed      what is pressed and is round by decision: the chip of a tab, the disc of an icon-only button, the
//!                                                                 steps, the lit one `picked`  rail's capsule; in a plate a disc (`within` the plate, which is a disc of its own height)
//! Switch    capsule        20            none                     Sunken, `ok` when on         a disc of the track's height less 4 for the knob
//! Plate     capsule        26 (PLATE)    `border_1` of the token  Floating                     discs of 24, side by side; as thick as the chips of a strip row (34, 32) where there are some; the one rim drawn as a border
//! Chip      6              up to 26      none, a field the token  hover, selected steps        a chip, a button of words, an option, a text field, an icon button, a small row or a tip, wherever it stands
//! Control   10             from 28       none, a field the token  hover, selected steps        the same from 28 tall (a text field is as round as the button beside it), a row of a list (32), a page of Settings
//!                                        (keyed: one step firmer)                              a menu's row (`within` a Popup)
//! Composer  20             40 and more   the token                Raised or Sunken             the writing field of a Thread, a capsule at its one row; its foot's chips are `within` it
//! Mark      6              up to 24      none                     the mark's own               an agent's tile in a row, a tab or a head, a key, a swatch; inside a capsule it is `within` it
//! Tile      10             over 24       none or the token        the tile's own               a thumbnail, a picture to choose by, the tile of an icon
//! Card      10             any           the token                Card (Raised)                a block that stands in a surface: a card of the Thread (in its rows and over its field: the changes, a question, a queue, a plan, a failed turn, the helpers) or the Board, a code block, a box of a message
//! Panel     14             any           the token                Panel or Floating            what holds rows or cards or comes over the window as a card: a group of rows of Settings, a sheet, the palette, a tray
//! Popup     16             any           the token, 12 per cent   Floating                     a menu or a list of ours, a popover, a banner; the rows in it are Controls `within` it (the library's own
//!                                                                                              menus are filled with it too: `controls::PopupCorner`)
//! ```
//!
//! THE CARDS THAT FLOAT OVER THE WINDOW (his zone rule of 2026-11-30: every card that floats has ONE corner for its kind). Two families and a tip, each a form of the table above and no
//! corner of its own; a new floating card names its kind here and takes the form, and no drawing function writes a number:
//!
//! ```text
//! kind                                                       form    step           why it is of that family
//! menu, list, popover (the model's, the usage card)          Popup   POP            comes up BESIDE what asked for it and is gone when it has been used; the library's menus (mode, pane,
//!                                                                                   agents, sidebar, the usage card) are filled with the same corner (`controls::PopupCorner`)
//! palette, search, sheet, dialog, the rail's card            Panel   SHEET, CARD    stands ALONE as a card of the window, over a scrim or at its edge
//! tip, the note in the corner of a pane (`pane_note`)        Chip    POP.small()    a label of one line, not a card
//! ```
//!
//! Two families because the two stand differently: what comes up beside its trigger is read against the trigger and wears the roundest corner of the table; what stands alone is read as a
//! page. (Two things are not in the table: the spell-check menu of the composer, `context_menu`, whose frame the library draws and cannot be told, and the banner of a tab that carries a Go
//! button (`workspace::pill`), which is a Popup too and is a capsule only because it is 28 points high, the corner being more than half of that.)
//!
//! A frame that stands inside another one is concentric with it (`Form::within`): where the room between them is under 4 points it takes the holder's corner less that room, which is what keeps the
//! line between them one width all the way round (a lit choice in the well of its track); from 4 up it takes the rung that `inner_radius` finds, and never below 6. A capsule in a capsule is a capsule.
//! What a corner reads is its radius, not its curve: a frame drawn as a path (`skin`: the pane, a float, a sheet, the focus line) bends continuously at its rung (`continuous`), every other box is a circle of
//! it, and at 16 points the two edges are 0.22 point apart at the same cut area. A row of a list, a Thread's row and a Sessions row are never paths.
//!
//! Where the numbers come from, by form (Rex Beta build 2077, function addresses; Cursor 3.31.11 Glass bundle, `tokens` and `components` tables by line; a picture is a number measured on the reference
//! window at true scale). Both are read, never copied. The Shell (bar, tabs, rail, Settings, sheets, menus) follows Rex, the work with agents (the Thread, Sessions, Files, Changes, Board) follows Cursor.
//! Where the two differ, the owner's own word decides: Rex rounds its buttons in Settings to a capsule, and his word of 2026-10-23 keeps ours rectangles.
//!
//! ```text
//! form      Rex Beta                                                      Cursor
//! Round     status dot 1.75 (0x100718830)                                 full 9999 (tokens 558), indicator dot 50% (components 298), progress bar 2 (271)
//! Press     capsule, h/2: toolbar (0x1000f7864), footer (0x1005e90a4),    pill 9999 (components 235), icon button 9999 (112)
//!           tab (0x1006f7f58)
//! Switch    capsule (picture)                                             thumb radius is half of the track less 1 (tokens 1507)
//! Plate     capsule, 26 tall (0x1000f7864)                                -
//! Chip      row 4 to 6 (0x100138a6c, 0x100440050)                         control 4 and 6 (components 92-93), chrome control 6 (tokens 948)
//! Control   lit row about 9 at 32 (picture), tab 11 (0x1006ecfec),        control 8 (components 94-95), row highlight 8 (components 412), menu row 4 or 8 (tokens 1421)
//!           a field about 4.5 (picture)
//! Composer  -                                                             prompt input 14 or 20 (tokens 1025), 16 over a dynamic island (1026)
//! Mark      about 5 (picture)                                             icon tile 6 (components 319)
//! Tile      -                                                             icon tile 8 and 12 (components 320-321)
//! Card      group about 11 (picture), pane about 10 as a circle (picture) card 8 (components 251), surface 12 (tokens 96, components 297)
//! Panel     side panel 16 to 18 (picture), palette 12 (0x100110d24)       window corner less the gutter (tokens 973), dialog 12 (components 348)
//! Popup     16 (0x10034d2b8, 0x10010aee8)                                 menu 14 (components 386), surface 12 (components 217-220), tooltip 8
//! ```

use crate::scale::px;
use crate::theme::{
    Appearance, Chrome, HOVER_STEP, PRESSED_STEP, Theme, contrast, luminance, mix, over, schemes, selected_step, wash_of,
};
use gpui_kit::{
    BoxShadow, Div, Hsla, InteractiveElement, ParentElement, StatefulInteractiveElement, Styled, black, div, hsla, linear_color_stop, linear_gradient,
    point, white,
};

pub mod gallery;
pub mod shape;
pub use shape::{Corner, Form, Shaped, in_plate};

// ---- the scale --------------------------------------------------------------------------------------------------------

/// The spacing, from the tightest to the widest. Gaps, paddings and margins of the frame are these.
pub const XS: f32 = 4.0;
pub const SM: f32 = 8.0;
pub const MD: f32 = 12.0;
pub const LG: f32 = 16.0;
pub const XL: f32 = 24.0;
/// The half-rung between `XS` and `SM`: the room above and below the words of a tip, a pill or a note, which is more than the 4 that a row keeps and less than the 8 that
/// the parts of a card stand apart. It spaces no parts: six surfaces already had a 6 with no name (`workspace::popover_kit::PAD`, the rail's `PILL_PAD`) and take this one
/// by name when they take their step (`POP`).
pub const HALF: f32 = 6.0;

// ---- the rungs --------------------------------------------------------------------------------------------------------
//
// The corners that a form can have (`shape::Form::corner`), and nothing else writes them: a call site says what the frame IS (`.shaped(Form::Card)`) and `look_rules` fails on a corner
// written at one. A rung says how big a corner is and not how it bends: the surfaces that are drawn as paths (`skin`: the card of a pane and what stands on the panes) bend continuously at
// their rung (`continuous`), the rest are circles of it, since GPUI's box has no other corner.

/// The corner of a chip, a mark, a key and what is lit up to 26 points tall.
const R_SMALL: f32 = 6.0;
/// The corner of a control, a tile and a card: what is pressed or lit from 28 points tall, and a block that stands in a surface.
const R_CONTROL: f32 = 10.0;
/// The corner of a panel: what holds rows or cards, the sheet that comes down over the window, a card that floats alone.
const R_PANEL: f32 = 14.0;
/// The corner of the writing field of a Thread: 20 points, half of the one row's 40 (`chat_ui::field::ONE_ROW`), so the field at its one row is a capsule, as Cursor's composer is (its input rounds at
/// `--prompt-input-border-radius`, 20px). The stacked card and the field that grows keep these 20: the corner is a size and not a share of the height.
const R_FIELD: f32 = 20.0;
/// The corner of what comes up beside what asked for it: a menu, a popover, a list, a toast. 16 points, Rex Beta's (his A1065a-b: its popups round at 16, read from its code).
const R_POPUP: f32 = 16.0;
/// The corner of a capsule: more than half of any height there is. A capsule says a state or a count, or is a disc that has an icon and no word; it holds no choice and no label that is a control.
const R_FULL: f32 = 999.0;

/// The ground that a window of a Mac leaves round every card, in one number (`design33_glass_like_rex`; measured on a Rex Beta window, 8 points): at the window's top,
/// right and foot, at the left where no list stands, and between two cards (two panes, a panel and the panes). Where a list stands its own column is the ground and the card
/// touches its edge. A card's corner is `R_CONTROL`, so the card is concentric with the window's own corner of about 18 (10 + 8). The geometry is the window's and not the style's
/// (`design34_classic_the_same_rounds`): the Classic lays its cards so too, and only what they are made of differs; a window of Windows keeps the rim of 12 and the gap of 8 it
/// always had (`one_surface::GROUND`).
pub const GLASS_GUTTER: f32 = SM;

// ---- one rounding ---------------------------------------------------------------------------------------------------------
//
// The rungs say which corners there are; these say which one a frame takes where it stands beside or inside another (the owner's A900d of 2026-11-15, from the window's lights:
// «рамки одного раунда»). Three rules, each a function or a lint and none a number written at a call site:
//   by form, not by place: the table above; what holds words or a control is a rectangle by its height (6 up to 26 points tall, 10 from 28), a PLATE, the frame that holds a group of round things
//   (the window's lights, two icon buttons), is a capsule as thick as the chips of its row (`Surface::plate`, `rhythm::PLATE`);
//   a frame inside a padded frame is concentric with it (`Form::within`, which takes `inner_radius` where the room is 4 points or more);
//   one rim: a neutral edge is the token (`edge`, `edge_on`, `Theme::outline_of`) in one point, never an alpha laid over the box (`Theme::card_border`), and never two lines where a box stands in a box.

/// The corner of a frame that stands inside another one, `pad` points from its edge: the outer corner less the padding, taken down to the rung of the ladder that is not more
/// than that, and never below `R_SMALL` (under it the shape is a pill). A card of 10 in a tray of 14 with 4 between them, a chip of 6 in a card of 10, a button of 14 in a
/// capsule of 32 (`capsule_corner`) with 2 between them: the corners run round in each other and the line between them is one width all the way.
pub fn inner_radius(outer: f32, pad: f32) -> f32 {
    let room = outer - pad;
    if room >= R_PANEL {
        R_PANEL
    } else if room >= R_CONTROL {
        R_CONTROL
    } else {
        R_SMALL
    }
}

/// The corner of a capsule `height` points tall: half of it, which is what `R_FULL` comes to on any height, said as a number so that what stands inside the capsule can work
/// its own corner out of it (`inner_radius`).
pub fn capsule_corner(height: f32) -> f32 {
    height / 2.0
}

/// The height of the line that stands in the gap between two tabs of the strip: 18 points, 1 wide (the reference window's is the same, on its chip of 30).
pub const TAB_DIVIDER: f32 = 18.0;

/// How much of the text's colour that line is: 13.5 per cent (the reference window's alpha between two tabs at rest). The reference window also draws a firmer line (18) beside the tab in front;
/// the bar does not: a line beside the pill of the front tab or the rim of a group is a second edge to the same thing, and only two chips at rest have one between them.
const TAB_DIVIDER_STEP: f32 = 0.135;

/// The colour of the line between two tabs at rest: the text's colour at that share, laid on what the strip lies on. The bar paints no ground of its own (`strip_ground`), and on the Glass what the
/// line lies on is the desktop's, which no solid mix of a tone could be told from; where the system asks for Increase contrast it is no fainter than a firm divider (`line_step`).
pub fn tab_divider(theme: &Theme) -> Hsla {
    theme.text.opacity(TAB_DIVIDER_STEP.max(line_step(crate::access::increase_contrast())))
}

/// How wide the line is that says where a pane that is carried would put its tab, in the strip (in the gap between two tabs, or at an end of the row) and in the list (in the gap that
/// the list holds open): two points, the one weight of the lines that mark a place (`workspace/tab_hook.rs`'s is the same).
pub const PLACE_LINE: f32 = 2.0;

/// How far the line of the strip stands in from the top and from the bottom of a chip, so that it is shorter than the chip and does not touch the bar's edge.
pub const PLACE_LINE_INSET: f32 = 4.0;

/// The colour of that line: the colour of every place that takes what is carried, whole (`drop_fill`).
pub fn place_line(theme: &Theme) -> Hsla {
    drop_fill(theme)
}

// ---- the rhythm of the frame -------------------------------------------------------------------------------------------

/// How tall everything that is pressed in the window's top bar stands, and the gaps between those things (`build133`, t3; the owner's «не ровно» of 2026-11-04:
/// a tab chip was 32 high beside icon buttons and chips of 24, and each part of the bar kept a gap of its own). Every number is a rung of the scale above or the
/// height that a control of a form has already (`controls::CONTROL`), and each says why; the bar (`workspace/bar.rs`) and the head of a pane (`pane_view.rs`)
/// read this table and no number of their own, and `workspace/bar_rhythm_tests.rs` and `workspace/head_rhythm_tests.rs` read the boxes that they drew.
pub mod rhythm {
    use super::{MD, SM, XS};

    /// The height of a tab chip, an icon button, the plus, the list of all tabs, the project's chip and the update mark: 28. It is a tile of 20 with `XS` of air round it,
    /// the least that keeps a tile from touching its chip; it is where the ladder of corners goes from 6 to 10 (`R_CONTROL`), the height that a control of a form has,
    /// and 64 per cent of the bar's 44 where Rex, Tern and MonoCode keep 65 (`beside.md`, row 12). The bar stays 44, so every one of them has 8 above and 8 below.
    pub const CONTROL: f32 = 28.0;
    /// Between two tab chips: the strip's own gap.
    pub const BETWEEN_TABS: f32 = XS;
    /// Between two buttons that belong to one group: the search and the new task, the files and the menu; in the head of a pane, one button and the next.
    pub const BETWEEN_BUTTONS: f32 = XS;
    /// Between two things at the left of the bar that are not tabs: a toggle, Sessions, the layout button, the list of all tabs, the plus.
    pub const BETWEEN_THINGS: f32 = SM;
    /// Between the two groups of the bar's right side: what is done at once, and then the panel and the menu.
    pub const BETWEEN_GROUPS: f32 = MD;
    /// Between two capsules of a row along the top or at the foot (the groups of the bar's buttons, the project's chip, the tabs'): 8, as far as Rex Beta's strip stands them apart (its gap after a
    /// capsule of the row, 0x1000c07ec, and in a picture of its bar the capsules are 8 apart).
    pub const BETWEEN_CAPSULES: f32 = SM;
    /// Between the two capsules of the row of the sidebar layout, the lights' and the buttons' beside it: 10, Rex Beta's gap after a capsule there (0x1000c07d8); in a picture of its window at two
    /// pixels to the point the capsules stand 20 pixels apart.
    pub const BETWEEN_PILL: f32 = 10.0;
    /// The disc of a button that stands in a plate (`Surface::plate`): 24 across, which is the box of an icon button (`controls::ICON_BUTTON`, so the hit is the disc and no room is added to
    /// it) and Rex Beta's toolbar button, whose pitch is the same 24 (0x1000f52d0, 0x1000f52f4). It is not `CONTROL`: that stays 28 for a field, for a button that stands bare on the bar and for a
    /// chip, and a disc that is smaller than a control has a name of its own.
    pub const PLATE_DISC: f32 = 24.0;
    /// The hairline of a plate: one point, drawn inside its box (`Surface::plate`), so a plate `thick` across has `thick - 2 * RIM` inside it.
    pub const RIM: f32 = 1.0;
    /// How thick a plate is where its row has no chips of its own (the title row of the window, the pill that comes over the panes, the arrows of a page's head): a disc and its two hairlines,
    /// 26. It is Rex Beta's capsule in the row of its sidebar layout (0x1000c0740, 0x1000c0894; its row at the foot has it too, which the foot of this window does not follow since his A1176b:
    /// the foot is the bar along the top turned over). The row of the strip, along the top and at the foot, has the thicker capsule that its row's capsules are (`TopRow::strip`, 34 or 32:
    /// 0x1000a218c), so a plate is as thick as the capsules of its row and never thicker.
    pub const PLATE: f32 = PLATE_DISC + 2.0 * RIM;

    /// The room between the end of a plate `thick` across and what stands in it, `inside` across (a disc, or a chip): half of what the plate has inside its hairline over it, so that it is
    /// the same at the end as above and below, and what lights in the plate is concentric with the plate's end (its corner is the plate's less this room). None where it fills the inside.
    pub const fn room_in(thick: f32, inside: f32) -> f32 {
        ((thick - 2.0 * RIM - inside) / 2.0).max(0.0)
    }

    /// How wide a plate `thick` across is that holds `discs` discs side by side. A disc stands at a pitch of its own width, as Rex Beta's buttons do (0x1000f52f4); the ends keep the room that
    /// `room_in` says, and the hairline.
    pub const fn plate_width(discs: usize, thick: f32) -> f32 {
        discs as f32 * PLATE_DISC + 2.0 * (room_in(thick, PLATE_DISC) + RIM)
    }
}

// ---- the tones --------------------------------------------------------------------------------------------------------

/// What a surface is. The four of them make the whole ladder: Sunken, Ground, Raised and Floating, darkest to lightest on
/// a dark scheme, and on a light one the same with Raised and Floating both paper and the shadow telling them apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    /// The window, and the strip with the tabs in it.
    Ground,
    /// A pane or a panel; a card on a board.
    Raised,
    /// A well: an input, the track of a switch or a row of choices, a column of a board.
    Sunken,
    /// What comes over everything: a menu, a popover, the palette.
    Floating,
    /// A group on a page (a card of Settings or of the Library, the boxes of a Thread): the pane's own tone taken one `HOVER_STEP`
    /// towards the text, so that it is a step the eye finds and no more (1.14 : 1 over its sheet on Cursio Dark, 1.13 on Cursio
    /// Light). It is no rung of the ladder, it stands on a Raised sheet; what stands in it takes its states from it as from any tone,
    /// and the edge (`edge`) tells it from its sheet as well.
    Card,
    /// A panel of a window that is Glass (a panel beside the panes, a button at rest; the chosen choice in a track is this tone a step lighter on a dark look, `chosen`): `Raised`, to the bit, while the
    /// window is solid, and on the Glass the panel's own fill, the raised tone with the alpha the glass gives it (`GlassFills::panel`), so the
    /// desktop shows through it. Added for the new Glass (build119): `Raised` itself stays solid there, as it was.
    Panel,
    /// A well of a window that is Glass (a field, the track of a row of choices, the off track of a switch): `Sunken`, to the bit, while the
    /// window is solid, and on the Glass the well's own translucent fill with a rim for its edge (`GlassFills::well`, `edge`).
    Well,
}

impl Tone {
    /// The four of the ladder, from the one that is lowest.
    #[cfg(test)]
    pub const LADDER: [Tone; 4] = [Tone::Sunken, Tone::Ground, Tone::Raised, Tone::Floating];

    /// Every tone there is: the ladder, and the card that stands on a sheet of it.
    #[cfg(test)]
    pub const ALL: [Tone; 5] = [Tone::Sunken, Tone::Ground, Tone::Raised, Tone::Floating, Tone::Card];

    /// The two tones that are see-through on the Glass and are the raised and the sunken tone everywhere else (build119).
    #[cfg(test)]
    pub const SEE_THROUGH: [Tone; 2] = [Tone::Panel, Tone::Well];
}

/// What a tone is filled with. Solid, except the ground of a glass window, which has the alpha the glass was given, and on a glass window the two
/// tones made for it, a panel and a well, which have the alpha the glass gave each (`Theme::glassy`, `GlassFills`). Without the glass those two are
/// the raised and the sunken tone to the bit; `Raised` and `Sunken` themselves are solid on the glass as everywhere.
pub fn fill(theme: &Theme, tone: Tone) -> Hsla {
    match tone {
        Tone::Ground => theme.ground,
        Tone::Raised => theme.raised,
        Tone::Sunken => theme.sunken,
        Tone::Floating => theme.overlay,
        Tone::Card => lit(theme, Tone::Raised, HOVER_STEP),
        Tone::Panel if theme.glass => theme.glass_fills.panel,
        Tone::Panel => theme.raised,
        Tone::Well if theme.glass => theme.glass_fills.well,
        Tone::Well => theme.sunken,
    }
}

/// A tone taken `step` of the way towards the text's colour: what a thing standing on the tone is filled with in a state.
/// Solid, even over a glass ground: a pill that is lit is not see-through. The one place where a lit fill is see-through is a panel and a well of a
/// glass window, which keep the alpha they have (a panel pointed at is still a panel the desktop shows through, a well pressed is still a well);
/// `Theme::glass_surfaces` lists what each of them comes to over the worst desktop.
fn lit(theme: &Theme, tone: Tone, step: f32) -> Hsla {
    let base = fill(theme, tone);
    let alpha = if theme.glass && matches!(tone, Tone::Panel | Tone::Well) { base.a } else { 1.0 };
    Hsla { a: alpha, ..mix(Hsla { a: 1.0, ..base }, theme.text, step) }
}

/// What a thing on this tone is filled with while the pointer is on it: the tone with `wash` over it, as one solid colour
/// (`hover_over(theme, fill(theme, tone))` is the same colour, and a test holds the two to it).
pub fn hover(theme: &Theme, tone: Tone) -> Hsla {
    lit(theme, tone, HOVER_STEP)
}

/// What a thing on this tone is filled with when it is the one that is picked: the tone taken `SELECTED_STEP` (10 per cent) towards the text on a dark look and `SELECTED_STEP_LIGHT` (7) on a light one,
/// where the same ten per cent was a grey that stood out from the cards beside it.
pub fn selected(theme: &Theme, tone: Tone) -> Hsla {
    lit(theme, tone, selected_step(theme.appearance))
}

/// How far the bar that marks a picked row (`pick_bar`) is taken from the row's own fill towards the text: half of the way, which is a grey that a person sees at a glance on the soft pick of a
/// light look and that is still quieter than the words of the row.
const PICK_BAR_STEP: f32 = 0.5;

/// The bar that says which row of a list is the picked one, on a look where the pick itself is as soft as Rex's is (a light look: `SELECTED_STEP_LIGHT`, seven per cent, which is one point over what the pointer
/// washes a row with, so that a row that is pointed at and the row that is picked were two nearly equal greys). A dark look has none: its pick is ten per cent and is told from the pointer's wash by itself.
/// It lies inside the row's own fill, near its leading edge, as tall as the row less a little at either end, and is laid over the fill by whoever draws the row that is picked (the plate of the tab list, a
/// picked row of the Sessions list), so that it glides with a plate that glides.
pub fn pick_bar(theme: &Theme) -> Option<Div> {
    let fill = Hsla { a: 1.0, ..selected(theme, Tone::Ground) };
    (theme.appearance == Appearance::Light).then(|| {
        div().absolute().left(px(4.0)).top(px(8.0)).bottom(px(8.0)).w(px(2.0)).shaped(Form::Round).bg(mix(fill, theme.text, PICK_BAR_STEP))
    })
}

/// How far the chosen choice of a DARK look is taken towards the text on the glass that macOS 26 tints itself (`Theme::glass` with `tint_counted`), where `PRESSED_STEP` no longer tells it from its
/// track. The pane under a row of choices there is the list's own tone (`Theme::card_on_ground` paints nothing), which is lighter than the pane that 15 per cent was found on, and a track and a choice
/// that are see-through read nearer to each other on a lighter ground: over a white desktop the same step left Cursio Dark at 1.123 : 1 and GitHub Dark at 1.129, under the floor of
/// `controls::chosen_tests` (1.15). This is the least step of one point at which that pin finds no row under its floor, in every dark look over a black, a grey and a white desktop (0.15 leaves those
/// four, and 0.16 was the least until the panels of this glass went from 80 to 60 per cent, b1598: a see-through choice stands nearer to its track as the panel lets more of the desktop through, and over a white
/// desktop 0.16 left Cursio Dark at 1.113 : 1 and GitHub Dark at 1.117, 0.17 left Cursio Dark at 1.136, and 0.18 leaves the worst cell at 1.161). The words on the choice still read what the pin asks of them, and
/// nothing else of the glass moves with it: the hold of its words reads this fill as one of its surfaces and finds them all readable as they are.
pub const CHOSEN_STEP_TINTED: f32 = 0.18;

/// What the choice that is chosen in a track is filled with (`controls::chosen_fill`, and the picture that is chosen in a row of pictures): the panel tone itself on a light look,
/// and that tone taken `PRESSED_STEP` of the way towards the text on a dark one. A choice is raised in a well, and on a light look the paper is the raised tone and the well a step
/// under it (1.22 : 1 in Classic), but on a dark look the raised tone is the pane's own colour and the well a third of it, which on Cursio Dark is 1.09 : 1 and on the Glass, where
/// both are see-through, 1.00 to 1.05 over a white desktop: the chosen choice was the colour of its track («на черной - вообще не понятно что выбрано», 2026-11-16).
/// `PRESSED_STEP` is the least step of the three the design has that tells them apart by the floor of `controls::chosen_tests` in every dark look, in Classic and on the Glass of a Mac
/// that has no tint of the system's, over a black, a grey and a white desktop (`SELECTED_STEP` leaves 1.07 on Cursio Dark over a white desktop), and it is the step of the open tab's pill
/// (`pill_active` is the text at 15 per cent), so a thing that is "the one" on a dark look is lit by the same amount. On the glass that macOS 26 tints itself it is `CHOSEN_STEP_TINTED`,
/// a little more. A light look keeps the tone: it cannot be lighter than the paper, and a step towards the text would bring it nearer to its track.
pub fn chosen(theme: &Theme) -> Hsla {
    match theme.appearance {
        Appearance::Dark if theme.glass && theme.tint_counted => lit(theme, Tone::Panel, CHOSEN_STEP_TINTED),
        Appearance::Dark => lit(theme, Tone::Panel, PRESSED_STEP),
        Appearance::Light => fill(theme, Tone::Panel),
    }
}

/// What a thing on this tone is filled with while the button is down on it: the tone with `press` over it, as one solid colour.
pub fn pressed(theme: &Theme, tone: Tone) -> Hsla {
    lit(theme, tone, PRESSED_STEP)
}

/// The wash of what is pointed at, for every thing that is bare at rest: the text's ink at `HOVER_STEP` (6 per cent) of an alpha, laid
/// over whatever it stands on. It is the ONE hover of the window: `controls::hover_fill` and `controls::fill_on` (the icon buttons, the
/// chips, the tabs), `Theme::pill_hover` (the buttons of the library and the many that read the field) and the library's menu and list are
/// this colour, and the fill of a thing that has a fill of its own (`hover`, `Surface::hover_tone`) is this laid over it. Over a tone it is
/// exactly `hover` of that tone; over a surface that is not the tone a place had guessed it was on, it is still the same step (a pane
/// head on a paper scheme had no wash at all, because its icons were given the tone of a pane). Cursor's is 6.7 per cent on a dark theme
/// and 7.8 on a light one (measured in Cursor 2.6.13) and Cursio's was 3 to 8 depending on the place: 6 is the step that `hover` of a
/// tone already was and is under Cursor's, so the one number is the smaller of the two.
pub fn wash(theme: &Theme) -> Hsla {
    wash_of(theme.text, HOVER_STEP)
}

/// The wash of what the button is down on: the text's ink at `PRESSED_STEP` (15 per cent) of an alpha. A press replaces the hover
/// (the fill of the thing while it is pressed is this and not the two laid together), a step further on, and well apart from what
/// is picked (`SELECTED_STEP`, 10). Cursor's is 22 per cent; the smaller is Cursio's own, and 10 would be the colour of a row that is picked.
pub fn press(theme: &Theme) -> Hsla {
    wash_of(theme.text, PRESSED_STEP)
}

/// What a thing that is filled with `fill`, which is no tone of the ladder (a chip of a status, the bars of a skeleton), shows
/// while it is pointed at: `wash` laid on it, as one solid colour, for the place that has to paint one.
pub fn hover_over(theme: &Theme, fill: Hsla) -> Hsla {
    over(wash(theme), fill)
}

/// The same while the button is down on it (`press`).
pub fn pressed_over(theme: &Theme, fill: Hsla) -> Hsla {
    over(press(theme), fill)
}

/// A shadow of black: the one colour that is see-through, being a shadow. `down` points below the thing, `blur` is how soft.
fn cast(down: f32, blur: f32, alpha: f32) -> BoxShadow {
    BoxShadow {
        color: hsla(0.0, 0.0, 0.0, alpha),
        offset: point(px(0.0), px(down)),
        blur_radius: px(blur),
        spread_radius: px(0.0),
        inset: false,
    }
}

/// What a tone casts. The window and the wells cast nothing; what is raised and small (a chip, a pill, a card of the Board) is lit on a dark scheme and so casts nothing there,
/// and on a paper one a point of blur of 4 per cent black lifts it off the grey (the cards of the panes and of the two panels beside them cast `card_cast` instead, one soft shadow in
/// either look); what floats casts the tight shadow of a step (`SHADOW_POP`, three close layers that
/// are gone about 12 points from the box, as the menus of Cursor cast), and only a sheet that comes down over a scrim keeps the far one
/// (`SHADOW_SHEET`, asked for by `Surface::sheet_tone`).
pub fn shadow(theme: &Theme, tone: Tone) -> Vec<BoxShadow> {
    shadow_in(theme.appearance == Appearance::Dark, tone)
}

/// Which edge of the window a row of pills stands at. A row along the top casts onto what lies below it; the row at the foot is the same row turned over, so what it casts falls UP onto what lies above
/// it. `cast` turns the fall of a shadow over at the foot and moves nothing else of it (the blur, the spread and the colour are the shadow's own at either edge), and `cast_all` keeps the order of the
/// layers. It is what tells the two places apart in what the row draws, so a capsule (`Surface::plate_at`), the plate of the open tab (`StripMoves::paint_plate`) and the pill of a chosen tab
/// (`Surface::picked_pill_at`) are each drawn by ONE function that is told the edge, and the foot has no drawing of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowEdge {
    Top,
    Foot,
}

impl RowEdge {
    /// The edge a bar stands at: the foot where it stands there (`Workspace::bar_at_foot`).
    pub fn of(at_foot: bool) -> RowEdge {
        if at_foot { RowEdge::Foot } else { RowEdge::Top }
    }

    /// One shadow as a row at this edge casts it.
    pub fn cast(self, shadow: BoxShadow) -> BoxShadow {
        match self {
            RowEdge::Top => shadow,
            RowEdge::Foot => BoxShadow { offset: point(shadow.offset.x, -shadow.offset.y), ..shadow },
        }
    }

    /// The layers of a shadow as a row at this edge casts them, in the order they were given.
    pub fn cast_all(self, shadows: Vec<BoxShadow>) -> Vec<BoxShadow> {
        shadows.into_iter().map(|shadow| self.cast(shadow)).collect()
    }
}

/// The same for a place that knows only whether the window is dark (the library's menus).
pub fn shadow_in(dark: bool, tone: Tone) -> Vec<BoxShadow> {
    match tone {
        Tone::Ground | Tone::Sunken | Tone::Card | Tone::Well => Vec::new(),
        Tone::Raised | Tone::Panel if dark => Vec::new(),
        Tone::Raised | Tone::Panel => vec![cast(1.0, 1.0, 0.04)],
        Tone::Floating => SHADOW_POP.cast_in(dark),
    }
}

/// What a CARD of the window casts, the panes' and the two panels' (`controls::card_lift`): in Classic one soft shadow, black, that falls a little below the card and is spread wide, stronger
/// over a dark ground than over a paper one, which needs it to be seen at all. It is Rex Beta's own shadow for a card that is no glass. The Glass casts none: a card of it is a fill one step off
/// the ground, and a shadow there would outline it. What is small and raised, a chip or a segmented pill (`shadow`), keeps its point of lift; only a card casts this.
pub fn card_cast(theme: &Theme) -> Vec<BoxShadow> {
    if theme.glass {
        return Vec::new();
    }
    vec![cast(2.0, 10.0, if theme.appearance == Appearance::Dark { 0.35 } else { 0.12 })]
}

/// What a call site says of a surface: its tone. It never writes a stroke and never an alpha.
pub trait Surface: Styled + Sized {
    /// Filled with the tone, and with what the tone casts.
    fn tone(self, theme: &Theme, tone: Tone) -> Self {
        let shadow = shadow(theme, tone);
        let this = self.bg(fill(theme, tone));
        if shadow.is_empty() { this } else { this.shadow(shadow) }
    }

    /// Filled with what floats and casting what a sheet casts (`SHADOW_SHEET`, the far shadow that keeps it apart from the window it comes down over): for the palette and
    /// the sheets that stand over a scrim. It is what `tone(theme, Tone::Floating)` was until the steps gave what floats the tight shadow, so a sheet does not move; the ring is
    /// said after it as for any tone (`edge`), and a shadow said later replaces both.
    fn sheet_tone(self, theme: &Theme) -> Self {
        self.bg(fill(theme, Tone::Floating)).shadow(SHADOW_SHEET.of(theme))
    }

    /// The edge of a box that is filled with this tone (`edge`): one point just inside its outline, in one solid colour. It is a shadow
    /// that lies inside the box (`edge_ring`) and takes no room, so nothing moves for it: the box keeps its size, what it holds stays
    /// where it was, and the box a script reads in `controls` is the box that is seen (a border would be a point of room taken from the
    /// padding, and the name of the box would mark only what is inside the border). Say it after `tone`: the tone's own shadow is kept
    /// and the edge is added to it, but a shadow said later replaces both (the ring of the keyboard does, on purpose).
    fn edge(self, theme: &Theme, on: Tone) -> Self {
        self.edged(edge(theme, on))
    }

    /// The edge in a colour that was worked out (`edge_on`, `edge_of`): for a box whose fill is no tone, or that is a tone taken a
    /// step (a field, the composer's card).
    fn edged(mut self, color: Hsla) -> Self {
        let mut shadows = self.style().box_shadow.take().unwrap_or_default();
        shadows.push(edge_ring(color));
        self.shadow(shadows)
    }

    /// The edge of a field while the keyboard is in it (his A1085c, after A1037a): `keyed_edge` of the tone the box is filled with, ONE point and one solid colour, never the ring of
    /// 3 : 1 that read 158 of 255 round the address field. It is the one way a text field says where the keyboard is, so a field built by hand (`files_view::search_well`, the
    /// box of a commit's message) says it the way `controls::field_well` does and cannot differ. Say it after `tone`, as `edge`.
    fn keyed(self, theme: &Theme, on: Tone) -> Self {
        self.edged(keyed_edge(theme, fill(theme, on)))
    }

    /// Filled and edged as every field of the app is: the one pocket of a form (`Theme::form_fill`, a dark pocket just above the window, and the edge `Theme::form_border`, or
    /// `Theme::form_border_lit` while `lit`), whatever the field is for. A field built by hand says it the way `controls::field_well` does and cannot differ. Say it after `shaped`.
    fn pocket(self, theme: &Theme, lit: bool) -> Self {
        self.bg(theme.form_fill()).edged(if lit { theme.form_border_lit() } else { theme.form_border() })
    }

    /// The edge of a pocket one step firmer while the pointer is on it, and nothing else changes: the pocket's fill stays, and so does everything in it. Say it after `pocket`.
    fn lit_on_hover(self, theme: &Theme) -> Self
    where
        Self: InteractiveElement,
    {
        let ring = vec![edge_ring(theme.form_border_lit())];
        self.hover(move |style| style.shadow(ring))
    }

    /// The same for a pocket whose edge is the border of a box of its own that lies over it and takes no room (the composer's and the edit box's), where `lit_on_hover` has no
    /// inset ring to change: the border goes to `lit` (`Theme::form_border_lit`) while the pointer is on the box. A form is the one thing whose border moves under the pointer.
    fn lit_border_on_hover(self, lit: Hsla) -> Self
    where
        Self: InteractiveElement,
    {
        self.hover(move |style| style.border_color(lit))
    }

    /// Filled with the tone it takes when the pointer is on it: `wash` laid over `tone`, which is the tone the thing is filled with or
    /// stands on (`hover`, one solid colour). A thing with a fill of its own needs the solid one, because the fill of a hover replaces
    /// its fill; a thing that is bare at rest takes the see-through wash itself (`controls::hover_fill`).
    fn hover_tone(self, theme: &Theme, tone: Tone) -> Self
    where
        Self: InteractiveElement,
    {
        let on = hover(theme, tone);
        self.hover(move |style| style.bg(on))
    }

    /// Filled with the tone it takes while the button is down on it: `press` laid over `tone` (`pressed`).
    fn pressed_tone(self, theme: &Theme, tone: Tone) -> Self
    where
        Self: StatefulInteractiveElement,
    {
        let on = pressed(theme, tone);
        self.active(move |style| style.bg(on))
    }

    /// `hover_tone` that comes and goes: the fill is eased in over the pointer's arrival and out over its leaving where motion is wanted, and ends on the very
    /// colour `hover_tone` gives (`controls::fade_hover`); where motion is not wanted it IS `hover_tone`. Say it after `rounded` and before the children are
    /// added: the fill is laid by a first child that takes the corners the thing has and lies under what it holds.
    fn eased_hover_tone(self, theme: &Theme, tone: Tone) -> Self
    where
        Self: StatefulInteractiveElement + ParentElement,
    {
        crate::controls::fade_hover(self, theme, tone, false)
    }

    /// `hover_tone` and `pressed_tone` in one: the first eased as `eased_hover_tone` says, the second the element's own style, at once, and drawn over the eased
    /// fill (which is not laid while the button is down on the thing).
    fn eased_hover_press_tone(self, theme: &Theme, tone: Tone) -> Self
    where
        Self: StatefulInteractiveElement + ParentElement,
    {
        crate::controls::fade_hover(self, theme, tone, true)
    }

    /// Filled with the tone of what is picked: call it when it is.
    fn selected_tone(self, theme: &Theme, tone: Tone) -> Self {
        self.bg(selected(theme, tone))
    }

    /// The whole frame of a floating thing at `step` (`POP`, `CARD` or `SHEET`): its corner, the fill of what floats, the shadow of the step and after it the one ring (the
    /// shadow is replaced by a shadow said later, so say none after this), and the room inside, across and above and below. It takes the place of `tone(.., Floating)` with
    /// `edge` and a corner and a padding said by hand. A list of rows asks for `step.list()` (4 round the rows) and a tip of one line for `step.small()`; a frame whose
    /// content brings its own room (the library's menu) says `.p_0()` after this. The scrim under a sheet is the caller's.
    fn elevated(self, theme: &Theme, step: Elevation) -> Self {
        let mut shadows = step.shadow.of(theme);
        shadows.push(edge_ring(step.edge(theme, crate::access::increase_contrast())));
        self.shaped(step.form).bg(fill(theme, Tone::Floating)).px(px(step.pad.across)).py(px(step.pad.down)).shadow(shadows)
    }

    /// The pill that marks the one picked among its neighbours on the bar or in the sidebar, painted as `picked_look` says: a fill
    /// lit from above and the shadow that lifts it off the bar, thin on a dark scheme so that it takes what is behind it. On a dark
    /// scheme a neighbour under the pointer is already lighter than the pane's own tone, so the pill goes further and stays the
    /// strongest thing in its row.
    fn picked_pill(self, theme: &Theme) -> Self {
        self.picked_pill_at(theme, RowEdge::Top)
    }

    /// The same for a pill that stands in a row at `edge`: what lifts it off the bar falls toward the panes, down from a row along the top and up from the row at the foot.
    fn picked_pill_at(self, theme: &Theme, edge: RowEdge) -> Self {
        let look = picked_look(theme);
        self.bg(linear_gradient(180.0, linear_color_stop(look.top, 0.0), linear_color_stop(look.bottom, 1.0))).shadow(vec![edge.cast(look.shadow)])
    }

    /// A pill that stands IN a plate (the open tab in the capsule of the tabs): the fill of `picked_look` at its middle, ONE flat colour, and nothing else. The capsule round it has its rim already; a pill
    /// that casts a shadow inside it puts a dark line beside the rim, and one that is lit from above has a bright edge of its own that reads as a second ring: two outlines where a box stands in a box
    /// (his A1144f and A1151b). What tells it from the capsule is its fill.
    fn picked_pill_in_plate(self, theme: &Theme) -> Self {
        self.bg(picked_fill(theme, true))
    }

    /// A PLATE: the frame that holds a group of round things (the window's three buttons, two icon buttons, a strip of marks). It is a capsule `rhythm::PLATE` tall (a row that has chips of its
    /// own makes it as thick as they are: `h` after this) on the fill of what floats, with the one rim of what floats and the soft shadow of a capsule that sits on the bar (`SHADOW_PLATE`), so that
    /// two plates side by side have one shape, one rim and one fill, and what stands in them is a disc of `rhythm::PLATE_DISC` (`IconButton::in_plate`) that touches the next. The rim is the one point
    /// of a border here and not the ring of `edge`: the plate's own room is what its buttons are laid out in, and a ring would give each of them a point back. Its width is the caller's (`rhythm::plate_width`), and so is where it stands.
    /// It used to cast what a menu casts (`SHADOW_POP`: three tight layers, the first a point below the box), and on the Glass that stood as a dark line outside the light rim: a double outline (his A1144f).
    fn plate(self, theme: &Theme) -> Self {
        self.plate_at(theme, RowEdge::Top)
    }

    /// A plate in a row at `edge`: the same capsule, its shadow cast toward the panes (`RowEdge::cast_all`), which is down from a row along the top and up from the row at the foot.
    fn plate_at(self, theme: &Theme, row: RowEdge) -> Self {
        self.h(px(rhythm::PLATE))
            .shaped(Form::Plate)
            .bg(Hsla { a: 1.0, ..fill(theme, Tone::Floating) })
            .border_1()
            .border_color(edge(theme, Tone::Floating))
            .shadow(row.cast_all(SHADOW_PLATE.of(theme)))
    }
}

impl<T: Styled + Sized> Surface for T {}

/// A colour that is `done` of the way in: the one place a colour is made less than whole, for the time a fill takes to
/// come or to go (`controls::lit`). Nothing rests like this.
pub fn fade(color: Hsla, done: f32) -> Hsla {
    Hsla { a: color.a * done.clamp(0.0, 1.0), ..color }
}

// ---- the buttons ------------------------------------------------------------------------------------------------------

/// What a button is filled with at rest, pointed at and pressed, and what is drawn on it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fills {
    pub fill: Hsla,
    pub hover: Hsla,
    pub pressed: Hsla,
    pub ink: Hsla,
}

/// Whether a theme is one of Cursio's own two, which have no colour to speak of: their primary is the text's own colour,
/// near black on the light one and near white on the dark one, and the accent is for the switch that is on.
fn neutral(theme: &Theme) -> bool {
    schemes::find(theme.scheme).is_some_and(|scheme| matches!(scheme.chrome, Chrome::Hand))
}

/// The primary button, the one thing to do here: the accent with what is written on the accent in a scheme that has a colour,
/// the text's colour with the pane's on it in one that has not.
pub fn primary(theme: &Theme) -> Fills {
    // accent: press — the fill of the primary button in a look that is not Cursio's own (design::primary)
    let (fill, ink) = if neutral(theme) { (theme.text, theme.raised) } else { (theme.accent, theme.on_fill) };
    let (hover, pressed) = pressable(fill, ink);
    Fills { fill, hover, pressed, ink }
}

/// The quiet button, something else that can be done: a tone with no stroke, a step lit more than a row that is picked, so
/// that one fill does for a pane and for what floats (a button has one colour, whatever it stands on).
pub fn quiet(theme: &Theme) -> Fills {
    // The panel tone: the raised one to the bit, and on the Glass the panel's own see-through fill (build119).
    Fills { fill: selected(theme, Tone::Panel), hover: pressed(theme, Tone::Panel), pressed: lit(theme, Tone::Panel, 0.20), ink: theme.text }
}

/// The quiet button on a thing that is picked, such as a card of the Board with the keys on it: that thing is lit to `selected` of its tone, which is the very fill that `quiet`
/// has, so a button on it would be the colour of what it stands on and read as a word. On it the button is a step further (the step that `pressed` of the tone is), and its
/// pointed and pressed states go on from there.
pub fn quiet_on_picked(theme: &Theme) -> Fills {
    Fills { fill: lit(theme, Tone::Raised, PRESSED_STEP), hover: lit(theme, Tone::Raised, 0.20), pressed: lit(theme, Tone::Raised, 0.25), ink: theme.text }
}

/// The fill of the one thing to do when it is pointed at and when it is pressed, from its fill at rest and the colour of what
/// is drawn on it. Where the words have a good deal to spare (a near-white fill with near-black words) the states go
/// towards them; where they have not (a deep fill with white words is the lightest that has 4.5 to 1) they go away from them,
/// so that a state that shows the pointer does not lose the words. The pressed one is twice as far as the hovered.
pub fn pressable(fill: Hsla, ink: Hsla) -> (Hsla, Hsla) {
    let towards = if contrast(fill, ink) >= 9.0 {
        ink
    } else if luminance(ink) > luminance(fill) {
        black()
    } else {
        white()
    };
    (mix(fill, towards, 0.10), mix(fill, towards, 0.20))
}

/// What a well is filled with when what is in it is refused: the well with a little of the red.
pub fn refused(theme: &Theme) -> Hsla {
    mix(theme.sunken, theme.danger, 0.16)
}

// ---- the strokes that are allowed -------------------------------------------------------------------------------------

/// The ring that says where the keyboard is: the text's own colour at the alpha that reads 3 : 1 (`Theme::focus`); the accent is for
/// what you can press (the calm rules of the design, rule 5). Two points wide just inside the control's edge, drawn only while it
/// has the keyboard and never for the mouse. It takes no room, and it is a ring and not a fill whether the control has a fill
/// of its own or none (a shadow that is outside is drawn under the whole of the control).
pub fn focus_ring(theme: &Theme) -> Vec<BoxShadow> {
    vec![BoxShadow {
        color: theme.focus,
        offset: point(px(0.0), px(0.0)),
        blur_radius: px(0.0),
        spread_radius: px(2.0),
        inset: true,
    }]
}

/// How much of the colour of danger the wash and the ring of a refusal's flash start from (b3414): the wash is the lighter, as the edge of a thing is firmer than the thing.
pub const REFUSAL_FILL: f32 = 0.24;
pub const REFUSAL_RING: f32 = 0.28;

/// The wash that goes over the well of a field the moment it is refused: the colour of danger at `strength` (1 at the start of the flash, 0 at its end) of `REFUSAL_FILL`.
pub fn refusal_wash(theme: &Theme, strength: f32) -> Hsla {
    fade(theme.danger, REFUSAL_FILL * strength)
}

/// The ring of that flash: one point just inside the edge, as the keyboard's ring is (`focus_ring`), in the colour of danger at `strength` of `REFUSAL_RING`. It is drawn only for
/// the time of the flash; what stays when it has gone is the well's own red (`refused`).
pub fn refusal_ring(theme: &Theme, strength: f32) -> Vec<BoxShadow> {
    vec![BoxShadow { color: fade(theme.danger, REFUSAL_RING * strength), offset: point(px(0.0), px(0.0)), blur_radius: px(0.0), spread_radius: px(1.0), inset: true }]
}

/// The colour of a divider on a tone: 6 per cent of the text's colour, the most a line may be, until the system asks for more contrast
/// (`LINE_STEP_FIRM`, read once at the start: `access::increase_contrast`).
pub fn line(theme: &Theme, on: Tone) -> Hsla {
    lit(theme, on, line_step(crate::access::increase_contrast()))
}

/// How much of the text's colour a divider is: 6 per cent.
pub const LINE_STEP: f32 = 0.06;

/// The same for a person whose system asks for Increase contrast: 20 per cent of the text, a divider that the eye finds on any scheme
/// where 6 per cent is the least a line may be (it stays one step under the firm edge below).
pub const LINE_STEP_FIRM: f32 = 0.20;

/// The step of a divider, plain or firm.
pub fn line_step(firm: bool) -> f32 {
    if firm { LINE_STEP_FIRM } else { LINE_STEP }
}

/// A divider between two groups of one surface when space cannot do it: one point of `line`.
pub fn divider(theme: &Theme, on: Tone) -> Div {
    div().flex_none().w_full().h(px(1.0)).bg(line(theme, on))
}

/// How much of the text's colour the edge of a box is: 7 per cent, one point more than a divider, on purpose. A divider stands
/// between two groups of ONE surface and is as quiet as a line can be; the edge tells a box from what it stands on, and the box is a
/// tone the eye can hardly find (a card is 1.14 : 1 over its sheet), so its line is the least that the eye does find without taking
/// it for a frame: about 1.13 to 1.18 : 1 over the box's own fill on the two schemes of Cursio, where Cursor's own line reads 1.17 to 1.19.
pub const EDGE_STEP: f32 = 0.07;

/// The step of an edge for a person whose system asks for Increase contrast: 30 per cent of the text, a line that stands out where
/// 7 per cent only tells a box from what it stands on. Still one solid colour mixed into the box's own fill, never an opacity.
pub const EDGE_STEP_FIRM: f32 = 0.30;

/// The step of an edge, plain or firm.
pub fn edge_step(firm: bool) -> f32 {
    if firm { EDGE_STEP_FIRM } else { EDGE_STEP }
}

/// How wide the edge is, in points: one.
pub const EDGE_WIDTH: f32 = 1.0;

/// The edge as a shadow that lies inside the box, a point wide, sharp, in the one solid colour, and takes no room. It is painted over the
/// box's own fill and under what is in the box, so what is in the box must leave the outer point of it alone (every card has padding).
pub fn edge_ring(color: Hsla) -> BoxShadow {
    BoxShadow { color, offset: point(px(0.0), px(0.0)), blur_radius: px(0.0), spread_radius: px(EDGE_WIDTH), inset: true }
}

/// The colour of an edge from the colours it is made of: 7 per cent of `text` mixed into `surface` taken SOLID, one opaque colour.
/// For a place that has no `Theme` but the colours of the component library's (a menu of `PopupMenu`); everything else calls
/// `edge` or `edge_on`.
pub fn edge_of(surface: Hsla, text: Hsla) -> Hsla {
    mix(Hsla { a: 1.0, ..surface }, Hsla { a: 1.0, ..text }, edge_step(crate::access::increase_contrast()))
}

/// The colour of the edge of a box that is filled with `fill`. Law 1 (no stroke on a surface) is amended by the owner of 2026-10-18:
/// a card, a field and a floating thing have ONE line of 7 per cent of the text, and it is mixed into the solid fill of the box and
/// never laid with `.opacity()` (law 3), so that what is behind a box never shines through its line. It is measured against the box's
/// own fill and not against what the box stands on: a card whose fill is one step from its sheet has a line that reads on its own side.
pub fn edge_on(theme: &Theme, fill: Hsla) -> Hsla {
    edge_of(fill, theme.text)
}

/// How much further towards the text the edge of a writing field of a Thread goes while the keyboard is in it: one step of a line (`LINE_STEP`, 6 per cent).
/// It is the way that is built, way A of his A1037a: the field keeps its one-point edge and the edge is firmer by that one step, about 62 of 255 on the glass of a Dark look
/// where the resting edge reads 50 and Cursor's own box reads 58, and a line darker than the pane by one step in a Light look; the caret says the rest. Way B (a quiet ring that
/// reads 3 : 1 on the field's own fill, about 112 of 255) is NOT wanted, and it would be a change of this number alone, with the pins of `chat_ui::window_tests::keyed_edge`.
pub const KEYED_EDGE_STEP: f32 = LINE_STEP;

/// The edge of a text field while the keyboard is in it: its resting edge (`Theme::outline_of` the field's own fill)
/// taken `KEYED_EDGE_STEP` further towards the text, ONE point wide and one solid colour (law 3), where `Theme::focus` laid in a ring of two points was the brightest line of the
/// window (164 of 255 against the 50 of every card). It began with the writing field of a Thread (the composer, the box that edits a message: his A1037a) and since his A1085c
/// it is every text field's (`controls::field_well`, `Surface::keyed`). The ring of 3 : 1 (`focus_ring`) stays for what is pressed and not typed in, a button, a row, a switch, a chip,
/// and only for a key; a person whose system asks for Increase contrast has the firm edge on the field (`keyed_edge_of`).
pub fn keyed_edge(theme: &Theme, fill: Hsla) -> Hsla {
    keyed_edge_of(theme, fill, crate::access::increase_contrast())
}

/// `keyed_edge` with what the system asked of contrast told by the caller (`firm`), so that a test reads both without touching what the system said. Plain: the resting edge one
/// `KEYED_EDGE_STEP` further. Firm: the firm edge (`EDGE_STEP_FIRM`) of the field's own fill, and as far on as it takes to read `FOCUS_LEAST` to 1 on that fill, which is the 3 : 1 that
/// WCAG 1.4.11 asks of what says where the keyboard is.
pub fn keyed_edge_of(theme: &Theme, fill: Hsla, firm: bool) -> Hsla {
    let text = Hsla { a: 1.0, ..theme.text };
    if firm {
        let fill = Hsla { a: 1.0, ..fill };
        let from = (EDGE_STEP_FIRM * 100.0).round() as u32;
        return (from..=100).map(|share| mix(fill, text, share as f32 / 100.0)).find(|edge| contrast(*edge, fill) >= crate::theme::FOCUS_LEAST).unwrap_or(text);
    }
    mix(theme.outline_of(fill), text, KEYED_EDGE_STEP)
}

/// The colour of the edge of a box filled with this tone: what `line` is to a divider. It is ONE function for every well, pill, dropdown and track, on the Glass as in every other look
/// (his A1085c, «как меня заебали везде эти белые полосы выделения»): 7 per cent of the text mixed into the well's own fill. The Glass had a rim for a well, the text's colour at the alpha that
/// reads 3 : 1 over the worst desktop (146 of 255 round the foot pill, 69 to 113 round a chip), and every field, pill and dropdown of the Settings was outlined brighter than any card; it is gone, and
/// the sunken tone tells where a well ends as it does in Classic. A person who asks the system for Increase contrast has the firm edge (`edge_step`).
pub fn edge(theme: &Theme, on: Tone) -> Hsla {
    // What floats has the one ring of the steps (`EDGE_POP`, 12 per cent), clearer than the 7 per cent of a card on a pane or a field.
    if on == Tone::Floating {
        return floating_edge(theme, EDGE_POP, crate::access::increase_contrast());
    }
    // A card of the settings has the one line of the field and of every card of a Thread (`Theme::outline_of`) in a Light look: 7 per cent of the text on a paper that is a
    // step from its sheet read 1.17 to 1.29 : 1 of the sheet, under what every other line of a Light look reads (`OUTLINE_LEAST`). The firm ring of Increase contrast
    // and every Dark look keep the ring they had.
    if on == Tone::Card && theme.appearance == Appearance::Light && !crate::access::increase_contrast() {
        return theme.outline_of(fill(theme, on));
    }
    edge_on(theme, fill(theme, on))
}

/// The ring round what floats: `share` of the text's colour mixed into the solid fill of `Floating`, one opaque colour (law 3), and `EDGE_STEP_FIRM` where the system asks for
/// Increase contrast (`firm`). `edge` of `Floating` and `Elevation::edge` are this.
fn floating_edge(theme: &Theme, share: f32, firm: bool) -> Hsla {
    ring_of(fill(theme, Tone::Floating), theme.text, share, firm)
}

/// The ring of what floats from the two colours it is made of: `share` of `text` mixed into `fill`, both taken solid (`EDGE_STEP_FIRM` where `firm`).
fn ring_of(fill: Hsla, text: Hsla, share: f32, firm: bool) -> Hsla {
    let share = if firm { EDGE_STEP_FIRM } else { share };
    mix(Hsla { a: 1.0, ..fill }, Hsla { a: 1.0, ..text }, share)
}

/// The ring round a menu of the component library, from the two colours that the library keeps for it: its popover fill and its popover ink, which
/// `theme::apply_component_theme` fills with our `Floating` fill and our text. A menu is drawn where no `Theme` of ours is at hand (`controls::PopupLayer`), and this is
/// `edge(theme, Tone::Floating)` for it: a test holds the two to the same colour.
pub fn popover_edge(popover: Hsla, popover_foreground: Hsla) -> Hsla {
    ring_of(popover, popover_foreground, EDGE_POP, crate::access::increase_contrast())
}

/// How much of the text's colour the line between two groups of a menu is: 8 per cent, one point of it, laid over the menu's own fill. A divider of a card or a list is 6 (`LINE_STEP`),
/// the most that a line between two parts of ONE surface may be; a menu has no other thing to tell its groups by (a group is not a card), and Cursor's own divider in its menu
/// reads 8 per cent of its text on its menu's fill (its `--ui-menu-divider-color`, a ninth of the card's own edge on the same fill), which is the line the eye finds there.
pub const MENU_RULE_STEP: f32 = 0.08;

/// The colour of the line between two groups of a menu of the component library, from the two colours that the library keeps for the menu (as `popover_edge`): one solid colour,
/// `MENU_RULE_STEP` of the text's, and `LINE_STEP_FIRM` where the system asks for Increase contrast.
pub fn menu_rule(popover: Hsla, popover_foreground: Hsla) -> Hsla {
    let share = if crate::access::increase_contrast() { LINE_STEP_FIRM } else { MENU_RULE_STEP };
    mix(Hsla { a: 1.0, ..popover }, Hsla { a: 1.0, ..popover_foreground }, share)
}

/// The colour of the hairline of a row of the Thread that is a divider with words on it (a compaction): the line of a menu's groups (`menu_rule`), `MENU_RULE_STEP` of the text over what
/// the row stands on, and `LINE_STEP_FIRM` where the system asks for Increase contrast. A divider of 6 per cent (`LINE_STEP`) is a line between two parts of one surface; this one
/// is the only mark of the row, and at 6 it was not found.
pub fn row_rule(theme: &Theme, on: Tone) -> Hsla {
    lit(theme, on, if crate::access::increase_contrast() { LINE_STEP_FIRM } else { MENU_RULE_STEP })
}

/// How much of the text's colour the one line round a card is in a Dark look: 3.5 per cent, which on a card that reads 33 of 255 is a line of 40, seven levels over it. Rex Beta's
/// card has its line at 28 on a card of 21, the same seven levels (his A692), and it was twelve here (`Theme::card_border` is 5.5 per cent of the text, a figure that the
/// rails, the code blocks and the cards of a Thread keep): the card's own line was the strongest hairline of the window.
pub const CARD_LINE_STEP: f32 = 0.035;

/// The colour of the one line round a card, and of the same line along the edge of the list when the pointer brings it out over the panes (`sidebar_hide::render_drawer`), so that a
/// list put away by hand and one that comes by the pointer end at the same line, and a sheet's lines are the card's (`design::sheet::line_colour`). A Dark look takes `CARD_LINE_STEP` of the
/// colour that `Theme::card_border` is made of; a Light look keeps the card's own alpha. A card that has no outline (`Workspace::card_has_outline`, a Light look of the Glass) has none.
pub fn card_line(theme: &Theme) -> Hsla {
    if theme.appearance == Appearance::Dark {
        Hsla { a: CARD_LINE_STEP, ..theme.card_border }
    } else {
        theme.card_border
    }
}

// ---- the steps of what floats -----------------------------------------------------------------------------------------

// What comes over the rest has three steps and a frame takes everything from one of them (`build165`, from the study of surfaces `research39`; the numbers and
// their reasons are in its `language.md`): Pop (`POP`: a menu, a list popover, a tip), Card (`CARD`: a card with a head and parts)
// and Sheet (`SHEET`: the palette and the sheets that come down over a scrim). Each says its corner, how much of the text's colour its ring is, what it casts, and the room
// inside it and between its parts, and `Surface::elevated` draws the whole frame from it. A step is the same on every scheme but for what its shadow is made of.

/// One layer of a shadow of black: how many points it falls, how soft it is and how dark. GPUI's blur is the deviation of the Gaussian that it paints (CSS's is twice that),
/// so a layer is seen out to about its fall plus twice its blur.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layer {
    pub down: f32,
    pub blur: f32,
    pub alpha: f32,
}

/// What a floating thing casts, from the close layer to the far one, on a dark scheme and on a light one: the layers are as dark on a light scheme as paper takes them, which is
/// less. It is data, so that a test can read how far it reaches without a window; `cast_in` and `of` make the boxes that GPUI paints.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shadow {
    dark: &'static [Layer],
    light: &'static [Layer],
}

impl Shadow {
    /// The layers for a dark scheme or a light one.
    pub fn layers(self, dark: bool) -> &'static [Layer] {
        if dark { self.dark } else { self.light }
    }

    /// The boxes that GPUI paints, for a place that knows only whether the window is dark (`shadow_in`, the library's menus).
    pub fn cast_in(self, dark: bool) -> Vec<BoxShadow> {
        self.layers(dark).iter().map(|layer| cast(layer.down, layer.blur, layer.alpha)).collect()
    }

    /// The same for a theme.
    pub fn of(self, theme: &Theme) -> Vec<BoxShadow> {
        self.cast_in(theme.appearance == Appearance::Dark)
    }
}

/// What a sheet casts, and what every floating thing cast until the steps: a point of fall and a far shadow of 33 to 45 points on a dark scheme (10 down and 28 soft), which
/// keeps a sheet apart from the window it comes down over. It is the sheet's alone since `halo_and_line`: the palette and the sheets over a scrim ask for it (`Surface::sheet_tone`,
/// `card::sheet_frame`), and what else floats casts `SHADOW_POP`.
pub const SHADOW_SHEET: Shadow = Shadow {
    dark: &[Layer { down: 1.0, blur: 3.0, alpha: 0.30 }, Layer { down: 10.0, blur: 28.0, alpha: 0.44 }],
    light: &[Layer { down: 1.0, blur: 3.0, alpha: 0.06 }, Layer { down: 8.0, blur: 24.0, alpha: 0.18 }],
};

/// What a menu, a popover, a tip or a card casts: three tight layers that are gone about 12 points from the box, where `SHADOW_SHEET` is seen 33 to 45. They are Cursor's
/// `popupDark` (`0 3px 8px`, `0 2px 5px`, `0 1px 1px`) and `popupLight` (`0 6px 18px`, `0 3px 9px`, `0 1px 1px` at 2, 4 and 4 per cent) with the blur halved, because CSS's
/// blur is twice the deviation and GPUI's is the deviation. Cursor's file has no alpha for the dark look: the study fitted 10 per cent a layer on a picture of Cursor's menu, and
/// `halo_and_line` mended it to 12 on the shader's own arithmetic (the `erf` of the deviation, `gpui-pre-wgpu` `shaders.wgsl`, in `halo_tests.rs`): 10 left the pane 21 per cent
/// darker at the box's own edge below it, the low end of the 25 (give or take 5) that Cursor's menu reads (27 on its picture); 12 leaves 25, 12 at the side and 4 above, and the pane
/// is under 10 per cent darker from 3 points below and 1 point at the side. The far layer of the light look is 2 per cent and cannot be seen; the other two reach 12.
pub const SHADOW_POP: Shadow = Shadow {
    dark: &[Layer { down: 1.0, blur: 0.5, alpha: 0.12 }, Layer { down: 2.0, blur: 2.5, alpha: 0.12 }, Layer { down: 3.0, blur: 4.0, alpha: 0.12 }],
    light: &[Layer { down: 1.0, blur: 0.5, alpha: 0.04 }, Layer { down: 3.0, blur: 4.5, alpha: 0.04 }, Layer { down: 6.0, blur: 9.0, alpha: 0.02 }],
};

/// What a capsule that SITS on the bar casts (`Surface::plate_at`: the chip of the project, the tabs, the buttons, the pill of the window's own buttons): one soft layer all round and a point of fall toward the panes
/// (`RowEdge::cast_all`: down from the bar along the top, up from the bar at the foot, the same layer turned over). It is Rex's own capsule (`ToolbarCapsuleView`: black, a radius of 4, no offset, in the build of
/// 2077) with the two things that its material gives it and our flat ground does not: Rex lays 12 per cent on a glass that is lighter than our ground, where on a dark scheme the ground is 18 to 20 of 255 and
/// 12 per cent of that is a level at the rim (a layer has half its strength there), so the dark layer is 70 per cent, which is five to seven levels at the rim and gone in six points (a light scheme takes
/// Rex's own 12 per cent: ten to sixteen levels of 241 at the rim, by the side), and a point of fall so that the layer has a side to fall to. Nothing here is tight, so no dark line stands outside the rim; `SHADOW_POP` is
/// what floats OVER content (a menu, a card) and keeps its three tight layers.
pub const SHADOW_PLATE: Shadow = Shadow { dark: &[Layer { down: 1.0, blur: 4.0, alpha: 0.70 }], light: &[Layer { down: 1.0, blur: 4.0, alpha: 0.12 }] };

/// How much of the text's colour the ring of a floating frame is, plain: 12 per cent. In the version of Cursor that he looks at (3.24.18) the line of a floating menu reads
/// 1.42 : 1 over its fill (`#3a3a3a` on `#212121`, three pictures; the token alone, 9.4 per cent, would give 1.27), where `EDGE_STEP`, 7 per cent, reads 1.20 : 1 on Cursio
/// Dark. 12 per cent reads 1.40 : 1 there (25.8 levels of 255 from the fill) and 1.27 : 1 on Cursio Light (27.1 levels the other way); the tests hold the ring to at least 22
/// levels on Cursio Dark and at most -24 on Cursio Light. The firm ring that Increase contrast asks for stays `EDGE_STEP_FIRM`. `edge` of `Floating` is this ring.
pub const EDGE_POP: f32 = 0.12;

/// The room inside a frame: across (at the left and the right) and above and below.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pad {
    pub across: f32,
    pub down: f32,
}

impl Pad {
    /// The same room on every side.
    pub const fn all(room: f32) -> Self {
        Self { across: room, down: room }
    }
}

/// A step of what floats: everything a frame is made of but what it holds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Elevation {
    /// What the frame is: the corner comes from its form (`Popup` for what comes up beside what asked, `Panel` for a card or a sheet that stands alone).
    pub form: Form,
    /// How much of the text's colour the ring is mixed into the fill (`EDGE_POP`); Increase contrast takes `EDGE_STEP_FIRM` in its place.
    pub edge_mix: f32,
    /// What the frame casts.
    pub shadow: Shadow,
    /// The room round what it holds, of a card of text: a list of rows has less (`list`).
    pub pad: Pad,
    /// The room between the parts of what it holds.
    pub gap: f32,
}

impl Elevation {
    /// The corner of a frame of this step: the one of its form.
    pub const fn corner(&self) -> Corner {
        self.form.corner()
    }

    /// A tip of one line, a pill or a note up to 26 points tall: the step as a `Chip` and nothing else changed.
    pub const fn small(self) -> Self {
        self.of(Form::Chip)
    }

    /// The step as another form: a ghost that is the copy of a row that is carried (a `Control`), a bar of one line, a card that stands alone. Nothing but the corner changes.
    pub const fn of(self, form: Form) -> Self {
        Self { form, edge_mix: self.edge_mix, shadow: self.shadow, pad: self.pad, gap: self.gap }
    }

    /// The colour of the ring round a frame of this step: its share of the text's colour mixed into the solid fill of what floats, one opaque colour (law 3), and
    /// `EDGE_STEP_FIRM` where the system asks for Increase contrast (`firm`).
    pub fn edge(self, theme: &Theme, firm: bool) -> Hsla {
        floating_edge(theme, self.edge_mix, firm)
    }
}

impl Elevation {
    /// A list of rows: the step with `XS` round the rows, which carry their own room across (a row stands 4 in from the side) and nothing else changed.
    pub const fn list(self) -> Self {
        Self { form: self.form, edge_mix: self.edge_mix, shadow: self.shadow, pad: Pad::all(XS), gap: self.gap }
    }
}

/// Step 1, what comes up beside the thing that asked for it: a menu, a list popover, a toast. The corner of a `Popup` (16); a tip of one line takes `small`, a ghost or a bar of one line `of(Form::Control)`.
/// A card of text has 12 across and `HALF` above and below, 4 between its parts; a list of rows takes `list`.
pub const POP: Elevation = Elevation { form: Form::Popup, edge_mix: EDGE_POP, shadow: SHADOW_POP, pad: Pad { across: MD, down: HALF }, gap: XS };

/// Step 2, a card with a head and parts: usage, update, branch, the side card, a preview, the ask card, the rail's agent card, the welcome. The anatomy of `card`: its corner and
/// padding, its parts `GAP` apart.
pub const CARD: Elevation =
    Elevation { form: Form::Panel, edge_mix: EDGE_POP, shadow: SHADOW_POP, pad: Pad::all(card::PAD), gap: card::GAP };

/// Step 3, what comes down over a scrim: the agent sheet, the questions of a task, the sheets of omp. A card with the room of a sheet and the shadow that keeps it apart from
/// the window. The palette has the shadow of this step but no scrim and a corner of its own (`palette::PANEL`).
pub const SHEET: Elevation =
    Elevation { form: Form::Panel, edge_mix: EDGE_POP, shadow: SHADOW_SHEET, pad: Pad::all(card::SHEET_PAD), gap: card::GAP };

// ---- the picked tab ---------------------------------------------------------------------------------------------------

/// What the pill of the picked tab is made of: a fill that is lit from above, going from `top` down to `bottom`, and the shadow
/// that lifts it off the bar. The strip's chips and the sidebar's rows have this one look (`Surface::picked_pill`).
#[derive(Clone, Debug, PartialEq)]
pub struct PickedLook {
    pub top: Hsla,
    pub bottom: Hsla,
    pub shadow: BoxShadow,
}

/// The least that the pill of the open tab is from the bar on a light scheme, as the web counts contrast (the dark schemes' pills are
/// 1.47 to 1.64 from it): a tab that is open is told from the bar, and from the one that is only pointed at, at a glance.
pub const OPEN_TAB_LEAST: f32 = 1.3;

/// The pill of the picked tab on this theme, said once: lit from above, lifted off the bar by a close shadow of black.
///
/// On a dark scheme it is thin, the text's colour over whatever lies behind it, so that it takes the tint of that and is not a
/// grey chip of its own. That is the glass of the window on a Mac, where nothing of ours is painted under the bar (`theme.bar`
/// is clear unless `glass` is asked for), and it is the ground anywhere else. A window that is not `glass` is therefore as
/// see-through here as one that is, and the pill is the one fill besides the ground that is: the exception to "a pill that is
/// lit is not see-through" (`lit`). Where nothing shows through, over the ground, it is as far from it as the tone that has
/// always marked a picked thing was at its foot, and lighter above: a thin pill is never the fainter for it. On the glass of the
/// cards (a bar that is mostly their colour) the desktop can only be lighter, so it is thinner, and its words are held to the
/// worst desktop there could be (`tests`). There the bar's own fill lies under the pill, and GPUI's blend adds the alphas of what
/// is drawn in one place (bar, shadow, pill): their sum is over 1, so the system's glass does not show through the pill. A bar
/// that left a hole under the picked tab would let it.
///
/// On paper it is solid and not the pane's own white: the bar is the ground, and white is only 1.06 to 1.15 from it, which the
/// pointed-at tab (1.11) nearly is as well, so on four light schemes the open tab was the weaker of the two. A white pill cannot
/// be lighter than the bar by more than that, so it is the ground taken towards the text until it is `OPEN_TAB_LEAST` from the bar,
/// a hair deeper at its foot, with a fainter shadow for the lifting. It is thin only on the glass, which is the one look left as it was.
pub fn picked_look(theme: &Theme) -> PickedLook {
    let paper = fill(theme, Tone::Raised);
    match (theme.appearance == Appearance::Dark, theme.glass) {
        (true, true) => PickedLook { top: theme.text.opacity(0.18), bottom: theme.text.opacity(0.10), shadow: cast(2.0, 7.0, 0.30) },
        (true, false) => {
            let ground = fill(theme, Tone::Ground);
            let as_far = contrast(selected(theme, Tone::Raised), ground);
            let foot = (1..=40).map(|n| n as f32 / 100.0).find(|alpha| contrast(over(theme.text.opacity(*alpha), ground), ground) >= as_far);
            let foot = foot.unwrap_or(0.40);
            PickedLook { top: theme.text.opacity(foot + 0.06), bottom: theme.text.opacity(foot), shadow: cast(2.0, 7.0, 0.30) }
        }
        (false, true) => PickedLook { top: paper.opacity(0.80), bottom: paper.opacity(0.55), shadow: cast(2.0, 7.0, 0.18) },
        (false, false) => picked_look_on_paper(theme),
    }
}

/// The pill of the picked tab on a light look whose bar is solid: the ground taken towards the text until it is `OPEN_TAB_LEAST` from the ground.
fn picked_look_on_paper(theme: &Theme) -> PickedLook {
    let ground = fill(theme, Tone::Ground);
    let ground_whole = Hsla { a: 1.0, ..ground };
    let step = (1..=40).map(|n| n as f32 / 100.0).find(|step| contrast(lit(theme, Tone::Ground, *step), ground_whole) >= OPEN_TAB_LEAST);
    let step = step.unwrap_or(0.40);
    PickedLook { top: lit(theme, Tone::Ground, step), bottom: lit(theme, Tone::Ground, step + 0.03), shadow: cast(2.0, 7.0, 0.12) }
}

/// How much further from what holds it the plate of the open tab is than the wash of a tab that is only pointed at, in contrast: a step that the eye finds at a glance (S15 of the audit of 2026-10-18: the
/// tab under the pointer must never be the stronger of the two, and a plate one hair over the pointer's is not a clear step).
pub const OPEN_OVER_HOVER: f32 = 0.10;

/// The fill of a pill that stands in a plate, or of the plate that glides under the tabs: one colour, no light from above in it (`Surface::picked_pill_in_plate`). The plate in a capsule (`in_capsule`: solid on
/// every look, the Glass too) and, on a dark look, the plate on the bar itself are the text's colour washed over what holds them by the LEAST step at which the open tab is `OPEN_OVER_HOVER` stronger, in contrast
/// with it, than the wash of a tab that is only pointed at (and on a light look at least `OPEN_TAB_LEAST`): one rule on every look, so that the plate is never the heavy grey that the middle of `picked_look`
/// stood (four points of luminance over the ground where the reference window's chip stands a third of one, his A1158a) and never so near the pointer's wash that the two cannot be told apart. A light look's plate
/// on the bar itself is the middle of `picked_look`, which keeps that contrast by its own construction.
pub fn picked_fill(theme: &Theme, in_capsule: bool) -> Hsla {
    let light = theme.appearance == Appearance::Light;
    if light && !in_capsule {
        let look = picked_look(theme);
        return Hsla { a: (look.top.a + look.bottom.a) / 2.0, ..look.bottom };
    }
    let tone = if in_capsule { Tone::Floating } else { Tone::Ground };
    let holder = Hsla { a: 1.0, ..fill(theme, tone) };
    let least = (contrast(hover(theme, tone), holder) + OPEN_OVER_HOVER).max(if light { OPEN_TAB_LEAST } else { 1.0 });
    let step = (1..=40).map(|n| n as f32 / 100.0).find(|step| contrast(lit(theme, tone, *step), holder) >= least);
    wash_of(theme.text, step.unwrap_or(0.40))
}

/// How much of the text's colour the quiet plate under a Manager and its helpers is washed with: under the 6 per cent of a chip that is pointed at, so that a chip inside it is still lit when the
/// pointer is on it, and far under the plate of the open tab (`picked_fill`).
pub const GROUP_STEP: f32 = 0.05;

/// The same for a person whose system asks for Increase contrast: the plate is the one mark of the group (it has no rim), and at 5 per cent it is not found.
pub const GROUP_STEP_FIRM: f32 = 0.08;

/// The fill of the quiet plate that holds a Manager's tab and its helpers as one thing (`workspace/strip_moves.rs`), over the capsule or the bar that holds it: a wash, so that it is the same step over
/// every surface it can stand on, and with no rim, no shadow and no line of its own.
pub fn group_fill(theme: &Theme) -> Hsla {
    wash_of(theme.text, if crate::access::increase_contrast() { GROUP_STEP_FIRM } else { GROUP_STEP })
}

// ---- the place that takes what is carried ------------------------------------------------------------------------------

/// How much of the colour the box over the panes is filled with while a pane is carried (`t2`, Tern's drop box: 16 per cent).
pub const DROP_BOX_WASH: f32 = 0.16;
/// How much of the colour a tab, a session row or the plus is washed with while what would be taken by it is carried over it (12 per cent).
pub const DROP_PLACE_WASH: f32 = 0.12;
/// How much of the colour the ring of such a place is (70 per cent), and how wide it is, in points: the one look of all three.
pub const DROP_PLACE_RING: f32 = 0.70;
pub const DROP_RING_WIDTH: f32 = 1.5;

/// The colour of a place that would take what is carried, for the moment it is carried over it and no longer.
pub fn drop_colour(theme: &Theme) -> Hsla {
    // accent: transient — lights a place that would take what is carried, only while it is carried over it
    theme.accent
}

/// The fill of the word on the box over the panes: the colour whole.
pub fn drop_fill(theme: &Theme) -> Hsla {
    drop_colour(theme)
}

/// The wash laid over a place that would take what is carried: the colour at `strength`.
pub fn drop_wash(theme: &Theme, strength: f32) -> Hsla {
    fade(drop_colour(theme), strength)
}

/// The ring of such a place: `DROP_RING_WIDTH` points just inside its edge, in the colour at `strength`. It takes no room, as the ring of
/// the keyboard (`focus_ring`) does not.
pub fn drop_ring(theme: &Theme, strength: f32) -> BoxShadow {
    BoxShadow {
        color: fade(drop_colour(theme), strength),
        offset: point(px(0.0), px(0.0)),
        blur_radius: px(0.0),
        spread_radius: px(DROP_RING_WIDTH),
        inset: true,
    }
}

/// The two things that light a tab, a session row or the plus while a pane or a tab that they would take is carried over them: the wash
/// and the ring, one look for the three.
pub fn drop_place(theme: &Theme) -> (Hsla, BoxShadow) {
    (drop_wash(theme, DROP_PLACE_WASH), drop_ring(theme, DROP_PLACE_RING))
}

// ---- motion tokens ----------------------------------------------------------------------------------------------------

/// The durations, cubic-Bezier curves and paired `(Duration, Curve)` tempos of the window. Every surface that moves
/// takes its numbers from here so nothing invents a duration or a curve inline.
pub mod motion {
    use std::time::Duration;

    pub const fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    /// Cursor's zero: no move reads it now, and the test of the table that pins every number of it does.
    #[cfg(test)]
    pub const AT_ONCE: Duration = ms(0);
    pub const INSTANT: Duration = ms(50);
    pub const FAST: Duration = ms(100);
    pub const NORMAL: Duration = ms(150);
    pub const SLOW: Duration = ms(200);
    pub const SLOWER: Duration = ms(300);
    pub const DRAWER: Duration = ms(250);
    /// What the strip of the tabs that hides takes to come and to go, each way, and the whole of what it waits before it goes: nothing (`STRIP_SLIDE` is how far it slides). It comes on `Curve::EASE_OUT`
    /// and goes on `Curve::EASE_IN`; a strip that is turned round half way goes on from what was drawn and takes its own time. It is also the time of the whole row of the bar that goes with the strip and of the
    /// window's top buttons that come under the pointer (`CHROME_IN`, `CHROME_OUT`): one time for all that hides at the top, which is Rex's.
    pub const STRIP: Duration = ms(120);
    pub const HOLD: Duration = ms(1200);
    pub const CONFIRM: Duration = ms(1600);
    pub const TIP_DELAY: Duration = ms(500);

    /// A cubic Bezier `cubic-bezier(x1, y1, x2, y2)` going from `(0, 0)` to `(1, 1)`.
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Curve(pub f32, pub f32, pub f32, pub f32);

    impl Curve {
        pub const LINEAR: Self = Self(0.0, 0.0, 1.0, 1.0);
        /// CSS `ease`, the default.
        #[cfg(test)]
        pub const EASE: Self = Self(0.25, 0.1, 0.25, 1.0);
        /// What goes away: slow at first and quickening to the end.
        pub const EASE_IN: Self = Self(0.42, 0.0, 1.0, 1.0);
        /// What comes: quick at first and settling at the end.
        pub const EASE_OUT: Self = Self(0.0, 0.0, 0.58, 1.0);
        /// What the shimmer and the to-do drawer run on: slow at both ends.
        pub const EASE_IN_OUT: Self = Self(0.42, 0.0, 0.58, 1.0);
        #[cfg(test)]
        pub const IN_STRONG: Self = Self(0.895, 0.03, 0.685, 0.22);
        /// What opens and shuts: quick, and settling for the rest of its time.
        pub const OUT_STRONG: Self = Self(0.165, 0.84, 0.44, 1.0);
        pub const OUT_CUBIC: Self = Self(0.215, 0.61, 0.355, 1.0);
        /// What arrives from a little below: the line at the end of a turn, a question.
        pub const OUT_QUINT: Self = Self(0.16, 1.0, 0.3, 1.0);
        #[cfg(test)]
        pub const IN_OUT_STRONG: Self = Self(0.77, 0.0, 0.175, 1.0);
        /// Cursor's `springSmooth`: quick at first and settling at once. No move reads it now, and the test of the curves of the table does.
        #[cfg(test)]
        pub const SPRING_SMOOTH: Self = Self(0.22, 1.0, 0.36, 1.0);
        #[cfg(test)]
        pub const SPRING_STANDARD: Self = Self(0.2, 0.0, 0.0, 1.0);
        #[cfg(test)]
        pub const MATERIAL_EMPHASIZED: Self = Self(0.4, 0.0, 0.2, 1.0);
        /// The curve of the panel of Rex Beta's palette: a quick start and a long, soft settle, `cubic-bezier(0.2, 0.9, 0.3, 1)`.
        pub const PANEL: Self = Self(0.2, 0.9, 0.3, 1.0);

        /// How far along its way something is when `time` of its time is gone: 0 at the start and exactly 1 at the end (a thing must come to
        /// rest in its place to the last bit), and what is asked from before or after is the start or the end.
        pub fn at(self, time: f32) -> f32 {
            if time <= 0.0 || time.is_nan() {
                return 0.0;
            }
            if time >= 1.0 {
                return 1.0;
            }
            if self == Self::LINEAR {
                return time;
            }
            let Self(x1, y1, x2, y2) = self;
            gpui_kit::base::animation::cubic_bezier(x1, y1, x2, y2)(time)
        }

        /// The curve as GPUI's `Animation::with_easing` takes one.
        #[cfg(test)]
        pub fn easing(self) -> impl Fn(f32) -> f32 + 'static {
            move |time| self.at(time)
        }

        /// How far along a thing is that goes the other way (a drawer that shuts, a line that leaves): the curve of its way back, which is
        /// the curve of the way there seen from its far end, so that opening and shutting are one move and not two.
        #[cfg(test)]
        pub fn back(self, time: f32) -> f32 {
            1.0 - self.at(time)
        }
    }

    /// What a move is: how long it takes and the curve that it takes it on. Each move of the chat is one of these, named here once, so that
    /// the table says what moves how and a call site names the move and not its numbers.
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Move {
        pub time: Duration,
        pub curve: Curve,
    }

    pub type Tempo = Move;

    pub const FOLLOW: Move = Move { time: FAST, curve: Curve::OUT_CUBIC };
    pub const FOLLOW_LONG: Move = Move { time: ms(120), curve: Curve::OUT_CUBIC };
    /// A chunk of streamed thought that has just arrived: clear to whole over 150 ms on the sharp curve (Cursor's `--ease-sharp`), the words that were already shown not at all.
    pub const CHUNK_IN: Move = Move { time: NORMAL, curve: Curve::OUT_STRONG };
    /// The words of the answer that is being written, from the moment the pace lets each step into view: 0 to 1 over 150 ms on the same curve as a chunk of thought (`CHUNK_IN`), the words
    /// that were already in view not at all, and only the tail block of the answer fades.
    pub const WORD_IN: Move = Move { time: NORMAL, curve: Curve::OUT_STRONG };
    pub const SHIMMER: Move = Move { time: ms(1000), curve: Curve::LINEAR };
    pub const MENU_IN: Move = Move { time: FAST, curve: Curve::OUT_QUINT };
    pub const TIP_IN: Move = Move { time: FAST, curve: Curve::LINEAR };
    #[cfg(test)]
    pub const DIALOG_IN: Move = Move { time: ms(28), curve: Curve(0.22, 0.9, 0.35, 1.0) };
    /// The tab list and everything that moves with its edge (the panes that give way to it, the drawer, the corner room of the first head, a panel that crosses or opens at the
    /// edge): ONE move, 300 ms, quick at first and settling for the rest of it. It is read from the way the list of Rex's own window settles: a spring with a mass of 1 and a
    /// stiffness of 1000 whose damping just keeps it from swinging, which is within a thousandth of its way after 0.29 s. Of the curves of the table this is the nearest one to that
    /// spring over those 300 ms (0.055 off it on average, 0.15 at the most and 0.085 after the first 50 ms; `outCubic` is 0.058 and 0.10), and it comes to rest exactly at 300 ms.
    pub const SIDEBAR: Move = Move { time: SLOWER, curve: Curve::OUT_STRONG };
    /// The window's top buttons coming under the pointer (`sidebar::reveal`) and, as the same move, the whole row of the bar that hides with its strip (`workspace/strip_hide.rs`): `STRIP`'s time, an ease-out,
    /// fading in and coming down eight points to its place. The two are one rule since his A1144d, so the time is written once.
    pub const CHROME_IN: Move = Move { time: STRIP, curve: Curve::EASE_OUT };
    /// The same going away: `STRIP`'s time, an ease-in, fading out and going up eight points.
    pub const CHROME_OUT: Move = Move { time: STRIP, curve: Curve::EASE_IN };
    pub const TOAST: Move = Move { time: SLOWER, curve: Curve::EASE_OUT };
    pub const SCROLLBAR_IN: Move = Move { time: FAST, curve: Curve::LINEAR };
    pub const SCROLLBAR_OUT: Move = Move { time: ms(800), curve: Curve::LINEAR };
    /// The bar along the changed lines of a file in the viewer coming in where it was not before: clear to whole over half a second, as the editor of Cursor fades the bar of its gutter in. Where
    /// motion is not wanted (`widgets::moves()`) it is whole at once.
    pub const BAR_IN: Move = Move { time: ms(500), curve: Curve::EASE_OUT };

    /// How a floating thing arrives: the move, and how many points below its place it starts (it comes from clear to whole on the way as well). Where motion is not wanted
    /// (`widgets::moves()`) it is there at once; a frame says its arrival and the arrival is the same for everything of its kind.
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Arrival {
        pub motion: Move,
        pub rise: f32,
    }

    impl Arrival {
        /// How whole it is and how far below its place, in points, when `done` of its time is gone: what `controls::mounting` and `controls::rising` work out today.
        pub fn at(self, done: f32) -> (f32, f32) {
            let way = self.motion.curve.at(done);
            (way, (1.0 - way) * self.rise)
        }
    }

    /// What comes up beside the thing that asked for it (step 1 and 2): `MENU_IN`, 100 ms outQuint, two points, as `controls::mount` has it. The lists that pop up at the
    /// composer's field (`@`, `/`, what is offered to add) take it: they are Cursor's typeahead, and a tray (`TRAY_IN`) is what docks over the field.
    pub const POP_IN: Arrival = Arrival { motion: MENU_IN, rise: 2.0 };
    /// A card docked above the field (a question, the offers list, the side card): 150 ms outStrong from eight points below, as the approval tray comes (`Move::ARRIVE`).
    pub const TRAY_IN: Arrival = Arrival { motion: Move::ARRIVE, rise: 8.0 };
    /// What comes down over a scrim (step 3, a sheet): 100 ms outStrong from four points below, as `controls::arrive` has it.
    #[cfg(test)]
    pub const SHEET_IN: Arrival = Arrival { motion: Move { time: FAST, curve: Curve::OUT_STRONG }, rise: 4.0 };
    /// The one search's panel changing size, as it does when what is typed leaves it fewer or more rows: 200 ms on `Curve::PANEL`, which is the curve that Rex's panel resizes on.
    pub const PANEL_RESIZE: Move = Move { time: SLOW, curve: Curve::PANEL };
    /// The one search, which is a panel of its own with no scrim under it: it comes clear over 200 ms on `Curve::PANEL` and stays where it is, with no rise. Where motion is not wanted it is there at once.
    pub const PANEL_IN: Arrival = Arrival { motion: PANEL_RESIZE, rise: 0.0 };

    impl Move {
        /// What opens and shuts (a tool's card, a thought, a line of work): its height and its clearness, 200 ms outStrong. The chevron that turns
        /// with it has a move of its own (`TURN`).
        pub const OPEN: Self = Self { time: SLOW, curve: Curve::OUT_STRONG };
        /// The chevron of what opens and shuts, 100 ms on the curve of `OPEN`: it has turned when half of the time of the card under it has gone.
        pub const TURN: Self = Self { time: FAST, curve: Self::OPEN.curve };
        /// The drawer of to-dos, 250 ms ease-in-out.
        pub const DRAWER: Self = Self { time: DRAWER, curve: Curve::EASE_IN_OUT };
        /// What comes up from a little below (the row of a person's message, a question that waits for an answer, the line of what the agent does now), 150 ms on the sharp
        /// curve (outStrong), clear to whole as it comes up the eight points of `RISE`.
        pub const ARRIVE: Self = Self { time: NORMAL, curve: Curve::OUT_STRONG };
        /// A line that gives way to the next, 300 ms on the sharp curve (outStrong).
        pub const ROLL: Self = Self { time: SLOWER, curve: Curve::OUT_STRONG };
        /// A row that comes into the conversation, and what answers a pointer: 100 ms outCubic.
        pub const COME: Self = Self { time: FAST, curve: Curve::OUT_CUBIC };
        /// What leaves, and what comes and goes over the conversation (a queued line that was sent, the pill that is the way to the latest):
        /// 200 ms outStrong.
        pub const LEAVE: Self = Self { time: SLOW, curve: Curve::OUT_STRONG };

        pub const FOLLOW: Self = FOLLOW;
        pub const FOLLOW_LONG: Self = FOLLOW_LONG;
        pub const CHUNK_IN: Self = CHUNK_IN;
        pub const WORD_IN: Self = WORD_IN;
    }
}

// ---- the cards --------------------------------------------------------------------------------------------------------

/// The anatomy of a card: its corner, padding, gaps, head, facts and foot as numbers, and the frame that draws its edge.
pub mod card;

/// How things move: the table of springs (`SPEED`, `SETTLE`, `SOFT`, `POP`, `FADE`) and the move that can be turned half way and goes on
/// from where it is (`Glide`). `motion` above holds the curves and times of the moves that are not springs yet.
pub mod springs;

/// The line of keys at the foot of a list that is chosen from: the one table of what an act is called, and the line that says it.
pub mod keys_line;

/// The continuous corner: the outline of a box whose corners ease in and out of their bend, and the ring inside it, as points on the pixels of the display.
pub mod continuous;

/// What a surface lays over its box to be drawn with continuous corners: its fill and its ring as paths, since a box of GPUI has circular corners only.
pub mod skin;

/// The measures of the palette, the one search's floating panel: its rows, heading, field and foot, the sizes of its words, and the frame it floats in.
pub mod palette;

/// The sheet look of the panes (b3440): one surface cut by thin lines, with no ground between the panes. Which pane has which corner, where a line lies and how far it goes,
/// the strip that takes hold of it and its colour; the look itself is one flag, as the style of a pane's head is.
pub mod sheet;

#[cfg(test)]
mod tests {
    use super::*;

    fn themes() -> Vec<(&'static str, Theme)> {
        schemes::all().iter().map(|scheme| (scheme.name, Theme::from_scheme(scheme))).collect()
    }

    /// What a colour reads as on a surface: the web's contrast of the two, the colour laid on the surface first.
    fn reads(color: Hsla, on: Hsla) -> f32 {
        contrast(over(color, on), on)
    }

    fn light(color: Hsla) -> f32 {
        luminance(color)
    }

    /// How far apart two tones that are next to each other are, at the least, and how far a well is from a pane it is in.
    const ADJACENT: f32 = 1.03;
    const WELL: f32 = 1.05;
    /// How much further from the bar the open tab is than the hovered one, in contrast: a step that the eye finds at a glance.
    const CLEAR_STEP: f32 = OPEN_OVER_HOVER;

    #[test]
    fn the_scales_are_what_the_design_says() {
        assert_eq!([XS, SM, MD, LG, XL], [4.0, 8.0, 12.0, 16.0, 24.0]);
        assert_eq!([R_SMALL, R_CONTROL, R_PANEL], [6.0, 10.0, 14.0]);
        const { assert!(R_PANEL < R_FULL) };
    }

    #[test]
    fn the_tones_climb_one_step_at_a_time_in_every_scheme() {
        for (name, theme) in themes() {
            let [sunken, ground, raised, floating] = Tone::LADDER.map(|tone| light(fill(&theme, tone)));
            assert!(sunken < ground && ground < raised, "{name}: sunken {sunken}, ground {ground}, raised {raised}");
            match theme.appearance {
                Appearance::Dark => assert!(raised < floating, "{name}: what floats is lighter than a pane on a dark scheme"),
                Appearance::Light => assert!(raised <= floating, "{name}: what floats is as light as a pane on a light one"),
            }
            // Each step is one the eye finds. Contrast is not even near black, where Cursio Dark lives (a pane of 131313 has 19
            // levels of dark to spare): 1.03 to 1 is the least two tones that are next to each other make, there.
            for pair in [(Tone::Sunken, Tone::Ground), (Tone::Ground, Tone::Raised)] {
                let got = contrast(fill(&theme, pair.0), fill(&theme, pair.1));
                assert!(got >= ADJACENT, "{name}: {:?} and {:?} are {got:.3} apart", pair.0, pair.1);
            }
        }
    }

    #[test]
    fn a_well_is_darker_than_whatever_it_is_sunk_in_on_light_and_on_dark() {
        for (name, theme) in themes() {
            for parent in [Tone::Ground, Tone::Raised, Tone::Floating] {
                let (well, held) = (fill(&theme, Tone::Sunken), fill(&theme, parent));
                assert!(light(well) < light(held), "{name}: a well in {parent:?}");
                let got = contrast(well, held);
                let least = if parent == Tone::Ground { ADJACENT } else { WELL };
                assert!(got >= least, "{name}: a well in {parent:?} is {got:.3} from it (least {least})");
            }
        }
    }

    /// The floors, as the web counts contrast (the colour laid on the tone, then the ratio of the two): words 7 to 1, the
    /// quieter words 4.5 and the faintest 4.5 too (the owner's `look_small` of 2026-10-18: every faint grey is read). What a
    /// thing is filled with in a state is the tone taken towards the text, so there the floors are the ones that stay
    /// when the fill has moved a few per cent towards the words: 4.5 for the text and the dim words, and for the faintest
    /// pointed at and picked; while it is being pressed a caption is held to 3 (no one reads one through a press).
    const TEXT: f32 = 7.0;
    const DIM: f32 = 4.5;
    const FAINT: f32 = crate::theme::FAINT_LEAST;
    const TEXT_IN_A_STATE: f32 = 4.5;
    const FAINT_IN_A_STATE: f32 = crate::theme::FAINT_LEAST;
    const FAINT_IN_A_PRESS: f32 = crate::theme::FAINT_PRESSED_LEAST;

    #[test]
    fn the_words_read_on_every_tone_and_in_every_state_of_it_in_every_scheme() {
        let mut misses = String::new();
        for (name, theme) in themes() {
            for tone in Tone::ALL {
                // A glass ground is held to the worst desktop by `glassy`: here the fill the alpha is of.
                let rest = Hsla { a: 1.0, ..fill(&theme, tone) };
                let mut check = |what: &str, on: Hsla, floors: [f32; 3]| {
                    for (words, colour, least) in
                        [("text", theme.text, floors[0]), ("dim", theme.text_dim, floors[1]), ("faint", theme.text_faint, floors[2])]
                    {
                        let got = reads(colour, on);
                        if got < least {
                            misses.push_str(&format!("{name:<18} {words:<5} on {tone:?} {what:<8} {got:5.2} (least {least})\n"));
                        }
                    }
                };
                check("at rest", rest, [TEXT, DIM, FAINT]);
                check("hovered", hover(&theme, tone), [TEXT_IN_A_STATE, DIM, FAINT_IN_A_STATE]);
                check("picked", selected(&theme, tone), [TEXT_IN_A_STATE, DIM, FAINT_IN_A_STATE]);
                check("pressed", pressed(&theme, tone), [TEXT_IN_A_STATE, DIM, FAINT_IN_A_PRESS]);
            }
        }
        assert!(misses.is_empty(), "words that cannot be read (scheme, words, tone, state, contrast):\n{misses}");
    }

    #[test]
    fn hover_and_selected_are_told_from_rest_and_from_each_other_in_every_scheme() {
        for (name, theme) in themes() {
            for tone in Tone::ALL {
                let rest = Hsla { a: 1.0, ..fill(&theme, tone) };
                let steps = [rest, hover(&theme, tone), selected(&theme, tone), pressed(&theme, tone)];
                for (at, pair) in steps.windows(2).enumerate() {
                    let got = contrast(pair[0], pair[1]);
                    // DELETED for the step from what is pointed at to what is picked on a light look (his word of 2026-12-09, rule 8: one softer pick for Light, `SELECTED_STEP_LIGHT`, a step that is
                    // one point over the pointer's): a pin of a colour that a deliberate change breaks. The order below still holds: the pick is further from rest than the pointer's wash is.
                    if at == 1 && theme.appearance == Appearance::Light {
                        continue;
                    }
                    assert!(got >= 1.04, "{name}: {tone:?} step {at} to {} is {got:.3}", at + 1);
                }
                // Further from rest each time: the order is the order of how much is meant.
                let away: Vec<f32> = steps.iter().map(|step| contrast(rest, *step)).collect();
                assert!(away.windows(2).all(|pair| pair[0] < pair[1]), "{name}: {tone:?} {away:?}");
            }
        }
    }

    #[test]
    fn only_the_ground_of_a_glass_window_lets_the_desktop_through() {
        for (name, theme) in themes() {
            for tone in Tone::ALL {
                assert_eq!(fill(&theme, tone).a, 1.0, "{name}: {tone:?} is solid without the glass");
            }
            let glass = theme.glassy();
            for tone in Tone::ALL {
                let alpha = fill(&glass, tone).a;
                match tone {
                    Tone::Ground => assert!(alpha < 1.0 && alpha == glass.card.a, "{name}: the ground has the alpha of the glass"),
                    _ => assert_eq!(alpha, 1.0, "{name}: {tone:?} is solid on the glass too"),
                }
                // A state of a thing on the ground is solid as well.
                assert_eq!(hover(&glass, tone).a, 1.0, "{name}: hover on {tone:?}");
                assert_eq!(selected(&glass, tone).a, 1.0, "{name}: selected on {tone:?}");
            }
        }
    }

    // build119, t2: the old pin above stands as it was (the raised and the sunken tone are solid on the glass too). The new Glass has two tones of
    // its own, a panel and a well: the raised and the sunken tone to the bit without the glass, and see-through on it with the alpha the glass gave
    // each; the state of either keeps that alpha, and the edge of a well is the glass's rim.
    #[test]
    fn a_panel_and_a_well_are_the_raised_and_the_sunken_tone_until_the_glass_makes_them_see_through() {
        for (name, theme) in themes() {
            assert_eq!(fill(&theme, Tone::Panel), fill(&theme, Tone::Raised), "{name}: a panel is the raised tone");
            assert_eq!(fill(&theme, Tone::Well), fill(&theme, Tone::Sunken), "{name}: a well is the sunken tone");
            for step in [hover as fn(&Theme, Tone) -> Hsla, selected, pressed] {
                assert_eq!(step(&theme, Tone::Panel), step(&theme, Tone::Raised), "{name}: a state of a panel is a state of the raised tone");
                assert_eq!(step(&theme, Tone::Well), step(&theme, Tone::Sunken), "{name}: a state of a well is a state of the sunken tone");
            }
            assert_eq!(edge(&theme, Tone::Well), edge(&theme, Tone::Sunken), "{name}: the edge of a well");
            assert_eq!(shadow(&theme, Tone::Panel), shadow(&theme, Tone::Raised), "{name}: a panel casts what the raised tone casts");
            assert_eq!(shadow(&theme, Tone::Well), shadow(&theme, Tone::Sunken), "{name}: a well casts nothing");
            let quiet_fills = quiet(&theme);
            assert_eq!(quiet_fills.fill, selected(&theme, Tone::Raised), "{name}: the quiet button is the raised tone lit");
            let glass = theme.glassy();
            assert_eq!(fill(&glass, Tone::Raised), glass.raised, "{name}: the raised tone is solid on the glass");
            assert_eq!(fill(&glass, Tone::Sunken), glass.sunken, "{name}: the sunken tone is solid on the glass");
            assert_eq!(fill(&glass, Tone::Panel), glass.glass_fills.panel, "{name}: a panel has the glass's panel fill");
            assert_eq!(fill(&glass, Tone::Well), glass.glass_fills.well, "{name}: a well has the glass's well fill");
            assert!(fill(&glass, Tone::Panel).a < 1.0 && fill(&glass, Tone::Well).a < 1.0, "{name}: both let the desktop through");
            for tone in Tone::SEE_THROUGH {
                let alpha = fill(&glass, tone).a;
                assert_eq!(hover(&glass, tone).a, alpha, "{name}: hover on {tone:?} keeps the alpha");
                assert_eq!(selected(&glass, tone).a, alpha, "{name}: selected on {tone:?} keeps the alpha");
                assert_eq!(pressed(&glass, tone).a, alpha, "{name}: pressed on {tone:?} keeps the alpha");
            }
            // Mended for his A1085c: this said the edge of a well on the glass was its rim (3 : 1 over the worst desktop, 146 of 255); the rim is gone and a well has the edge of the design on its own fill.
            assert_eq!(edge(&glass, Tone::Well), edge_on(&glass, fill(&glass, Tone::Well)), "{name}: the edge of a well on the glass is the edge of the design on the well's own fill");
            assert!(quiet(&glass).fill.a < 1.0, "{name}: the quiet button is see-through on the glass");
            assert_eq!(quiet(&glass).ink, glass.text, "{name}: and its words are the text");
        }
    }

    #[test]
    fn what_floats_has_a_shadow_a_pane_has_one_on_paper_only_and_a_well_and_the_ground_have_none() {
        for (name, theme) in themes() {
            assert!(shadow(&theme, Tone::Ground).is_empty() && shadow(&theme, Tone::Sunken).is_empty(), "{name}");
            assert!(!shadow(&theme, Tone::Floating).is_empty(), "{name}");
            assert_eq!(!shadow(&theme, Tone::Raised).is_empty(), theme.appearance == Appearance::Light, "{name}");
            // The far shadow is the sheet's since `halo_and_line` (what else floats casts the three tight layers of `SHADOW_POP`, none of them over 9 points of blur): it is soft,
            // 16 to 32 points of blur, and no darker than it takes. This line asked it of `Floating`, and is mended to ask it of the sheet's.
            let far = SHADOW_SHEET.of(&theme).pop().expect("a shadow");
            let blur = f32::from(far.blur_radius) / f32::from(px(1.0));
            assert!((16.0..=32.0).contains(&blur), "{name}: a blur of {blur}");
            assert!(far.color.a <= 0.5, "{name}: {}", far.color.a);
            let tight = shadow(&theme, Tone::Floating).pop().expect("a shadow");
            assert!(f32::from(tight.blur_radius) / f32::from(px(1.0)) <= 9.0, "{name}: what floats casts the tight layers");
        }
    }

    #[test]
    fn the_one_thing_to_do_keeps_its_words_at_rest_pointed_at_and_pressed_in_every_scheme() {
        for (name, theme) in themes() {
            let primary = primary(&theme);
            for (what, fill) in [("at rest", primary.fill), ("pointed at", primary.hover), ("pressed", primary.pressed)] {
                let got = contrast(primary.ink, fill);
                assert!(got >= 4.5, "{name}: the words of the primary {what} are {got:.2}");
            }
            let quiet = quiet(&theme);
            for (what, fill) in [("at rest", quiet.fill), ("pointed at", quiet.hover), ("pressed", quiet.pressed)] {
                let got = reads(quiet.ink, fill);
                assert!(got >= 4.5, "{name}: the words of a quiet button {what} are {got:.2}");
            }
            assert!(contrast(quiet.fill, quiet.hover) >= 1.04 && contrast(quiet.hover, quiet.pressed) >= 1.03, "{name}: quiet");
            // A quiet button is found on a pane and on what floats over it.
            for on in [Tone::Raised, Tone::Floating] {
                assert!(contrast(quiet.fill, fill(&theme, on)) >= 1.07, "{name}: a quiet button on {on:?}");
            }
            // The three are told apart.
            assert!(contrast(primary.fill, primary.hover) >= 1.05, "{name}: hover");
            assert!(contrast(primary.hover, primary.pressed) >= 1.05, "{name}: pressed");
            // And it stands out of the pane it is on.
            assert!(contrast(primary.fill, theme.raised) >= 3.0, "{name}: the primary on a pane");
        }
    }

    #[test]
    fn a_quiet_button_on_a_picked_thing_is_told_from_it_and_keeps_its_states_and_its_words_in_every_scheme() {
        for (name, theme) in themes() {
            let picked = selected(&theme, Tone::Raised);
            // The plain quiet button is the very colour of a picked thing: on a card of the Board with the keys on it it was a word with no box.
            assert_eq!(contrast(quiet(&theme).fill, picked), 1.0, "{name}: the plain quiet button on a picked thing");
            let on = quiet_on_picked(&theme);
            let apart = contrast(on.fill, picked);
            assert!(apart >= 1.04, "{name}: the button on a picked thing is {apart:.3} of it");
            assert!(contrast(on.fill, on.hover) >= 1.03 && contrast(on.hover, on.pressed) >= 1.03, "{name}: the states of the button on a picked thing");
            for (what, fill) in [("at rest", on.fill), ("pointed at", on.hover), ("pressed", on.pressed)] {
                let got = reads(on.ink, fill);
                assert!(got >= 4.5, "{name}: the words of the button on a picked thing {what} are {got:.2}");
            }
        }
    }

    #[test]
    fn the_two_neutral_schemes_have_a_primary_of_the_text_and_the_others_of_the_accent() {
        for (name, theme) in themes() {
            let primary = primary(&theme);
            let own = matches!(schemes::find(theme.scheme).map(|scheme| scheme.chrome), Some(Chrome::Hand));
            assert_eq!(primary.fill == theme.text, own, "{name}");
            assert_eq!(primary.fill == theme.accent, !own, "{name}");
        }
    }

    #[test]
    fn a_fade_goes_from_nothing_to_the_whole_colour_and_no_further() {
        let colour = hsla(0.5, 0.5, 0.5, 0.8);
        assert_eq!(fade(colour, 0.0).a, 0.0);
        assert!((fade(colour, 0.5).a - 0.4).abs() < 1e-6);
        assert_eq!(fade(colour, 1.0), colour);
        assert_eq!(fade(colour, 3.0), colour);
    }

    #[test]
    fn a_divider_is_six_per_cent_of_the_text_and_no_more() {
        for (name, theme) in themes() {
            for tone in [Tone::Raised, Tone::Floating, Tone::Sunken] {
                let line = line(&theme, tone);
                let got = contrast(line, Hsla { a: 1.0, ..fill(&theme, tone) });
                assert!((1.02..=1.25).contains(&got), "{name}: a divider on {tone:?} is {got:.3}");
            }
        }
    }

    /// The edge of a box, as a person sees it: how far from the box's own fill it is, the web's ratio, at the least and the most. Less than
    /// 1.10 is a line nobody finds on a good screen; more than 1.30 is a frame. Cursor's own reads 1.17 to 1.19.
    const EDGE_LEAST: f32 = 1.10;
    const EDGE_MOST: f32 = 1.30;

    /// What floats has the ring of the steps (`EDGE_POP`, 12 per cent) and not the 7 of a card: Cursor's own reads 1.42 : 1 over its fill, Cursio's 12 reads 1.40 on Dark and 1.27 on
    /// Light, so the most the eye should find in it is a little over what a card's may be. A bound for `Floating` only: the 1.30 of every other tone stands.
    const EDGE_MOST_FLOATING: f32 = 1.45;

    /// The table the report of the slice quotes: the edge on every tone of every scheme (`cargo test ... the_edge -- --nocapture`).
    #[test]
    fn the_edge_is_one_solid_colour_of_seven_per_cent_text_and_of_twelve_on_what_floats_and_reads_between_1_10_and_1_30_on_every_tone_of_every_scheme() {
        let mut misses = String::new();
        let mut table = String::new();
        for (name, theme) in themes() {
            table.push_str(&format!("{name:<18}"));
            for tone in Tone::ALL {
                let own = Hsla { a: 1.0, ..fill(&theme, tone) };
                let edge = edge(&theme, tone);
                assert_eq!(edge.a, 1.0, "{name}: the edge on {tone:?} is one solid colour, so that nothing shines through it");
                // Mended by `halo_and_line`: what floats has 12 per cent of the text (`EDGE_POP`), every other tone the 7 it had.
                let (share, most) = if tone == Tone::Floating { (EDGE_POP, EDGE_MOST_FLOATING) } else { (0.07, EDGE_MOST) };
                // Mended to the new fact: a card in a Light look has the line of the field and of the cards of a Thread (`Theme::outline_of`, the least step of the text that reads
                // `OUTLINE_LEAST` of the paper), not the 7 per cent that read 1.17 to 1.29 of the sheet. `theme::light_grounds_tests` holds the number; this holds that it is that line.
                let light_card = tone == Tone::Card && theme.appearance == Appearance::Light;
                if light_card {
                    assert_eq!(edge, theme.outline_of(fill(&theme, tone)), "{name}: the edge on a card of a Light look is the outline of the field and of every card");
                } else {
                    assert_eq!(edge, mix(own, Hsla { a: 1.0, ..theme.text }, share), "{name}: the edge on {tone:?} is {share} of the text in the fill");
                }
                if tone != Tone::Floating && !light_card {
                    assert_eq!(edge, edge_on(&theme, fill(&theme, tone)), "{name}: `edge` is `edge_on` the fill of the tone");
                }
                let got = contrast(edge, own);
                table.push_str(&format!(" {tone:?} {got:.3}"));
                if !(EDGE_LEAST..=most).contains(&got) {
                    misses.push_str(&format!("{name:<18} the edge on {tone:?} reads {got:.3} on its own fill (wanted {EDGE_LEAST} to {most})\n"));
                }
            }
            table.push('\n');
        }
        println!("{table}");
        assert!(misses.is_empty(), "edges that are not a line the eye finds and no frame:\n{misses}");
    }

    #[test]
    fn the_edge_of_a_glass_ground_is_solid_and_is_worked_out_from_the_fill_without_the_glass() {
        for (name, theme) in themes() {
            let glass = theme.glassy();
            let on_glass = edge(&glass, Tone::Ground);
            assert_eq!(on_glass.a, 1.0, "{name}: the edge on the glass ground is solid");
            let solid = Hsla { a: 1.0, ..fill(&glass, Tone::Ground) };
            let got = contrast(on_glass, solid);
            assert!((EDGE_LEAST..=EDGE_MOST).contains(&got), "{name}: the edge on the glass ground reads {got:.3}");
        }
    }

    #[test]
    fn an_edged_box_has_one_sharp_inset_point_in_the_edge_colour_and_no_border_and_no_opacity() {
        let theme = Theme::new(Appearance::Dark);
        let mut edged = div().edge(&theme, Tone::Raised);
        let style = edged.style().clone();
        let ring = edge_ring(edge(&theme, Tone::Raised));
        assert_eq!(style.box_shadow, Some(vec![ring.clone()]), "the edge is one shadow and nothing else");
        assert!(ring.inset, "it lies inside the box");
        assert_eq!((ring.blur_radius, ring.spread_radius, ring.offset), (px(0.0), px(EDGE_WIDTH), point(px(0.0), px(0.0))), "one sharp point, in no direction");
        assert_eq!(ring.color.a, 1.0, "law 3: a line that is not whole is not allowed, and the colour is solid");
        assert!(style.border_widths.top.is_none() && style.border_widths.left.is_none(), "no border: it would take room, and the name of the box would mark only what is inside it");
        assert!(style.opacity.is_none(), "no opacity");
    }

    #[test]
    fn what_floats_keeps_its_shadow_and_gets_the_edge_beside_it_and_the_ring_of_the_keyboard_takes_both() {
        let theme = Theme::new(Appearance::Dark);
        let mut floating = div().tone(&theme, Tone::Floating).edge(&theme, Tone::Floating);
        let mut wanted = shadow(&theme, Tone::Floating);
        wanted.push(edge_ring(edge(&theme, Tone::Floating)));
        assert_eq!(floating.style().box_shadow, Some(wanted), "the shadow of what floats, then the edge");

        // The ring of the keyboard takes the edge's place (a shadow said later replaces the list), so a field at rest and a field with the
        // keyboard are the same size and show one stroke each.
        let mut focused = div().tone(&theme, Tone::Sunken).edge(&theme, Tone::Sunken).shadow(focus_ring(&theme));
        assert_eq!(focused.style().box_shadow, Some(focus_ring(&theme)));
    }

    /// The pill of the picked tab, on every scheme and on each of its two looks (a window that is not `glass`, and the glass):
    /// painted as `picked_look` says, lit from above and with a shadow, see-through on a dark scheme (the glass of a Mac is
    /// behind the bar of both looks) and on the glass of a light one, and its title readable on it over the worst desktop there
    /// could be behind (white or black, as `Theme::glassy` holds its words) or over the ground where nothing is painted under it.
    #[test]
    fn the_picked_tab_is_lifted_on_every_look() {
        use gpui_kit::Fill;
        for scheme in schemes::all() {
            for theme in [Theme::from_scheme(scheme), Theme::from_scheme(scheme).glassy()] {
                let dark = theme.appearance == Appearance::Dark;
                let name = format!("{} {}", scheme.name, if theme.glass { "on the glass" } else { "not glass" });
                let look = picked_look(&theme);

                // What the window paints is this look and nothing else: a fill that goes from the top to the foot, and a shadow.
                let mut pill = div().picked_pill(&theme);
                let painted = pill.style().clone();
                let lit = linear_gradient(180.0, linear_color_stop(look.top, 0.0), linear_color_stop(look.bottom, 1.0));
                assert_eq!(painted.background, Some(Fill::from(lit)), "{name}: the pill is lit from above");
                assert_eq!(painted.box_shadow, Some(vec![look.shadow.clone()]), "{name}: the pill is lifted by its shadow");

                // See-through where a desktop can show behind it and the pill is not paper: on every dark scheme, glass or not (the
                // bar is clear over the system's glass), and on the glass of a light one. Paper that is not on the glass is solid.
                for edge in [look.top, look.bottom] {
                    assert_eq!(edge.a < 1.0, dark || theme.glass, "{name}: the pill's alpha is {}", edge.a);
                }

                // Every look has a shadow: black, soft, falling down, and not so dark that it is a line.
                let points = |length: gpui_kit::Pixels| f32::from(length) / f32::from(px(1.0));
                let (down, blur) = (points(look.shadow.offset.y), points(look.shadow.blur_radius));
                assert!(!look.shadow.inset && look.shadow.color.l == 0.0, "{name}: a shadow of black, outside");
                assert!((0.12..=0.55).contains(&look.shadow.color.a), "{name}: a shadow of alpha {}", look.shadow.color.a);
                assert!(down > 0.0 && (4.0..=12.0).contains(&blur), "{name}: a shadow {down} down and {blur} soft");

                // Where it is read: with nothing painted under the bar, over the ground (the least that is behind it: a Mac's glass is
                // behind it in the window); on the glass over the bar over a desktop, and the desktops tried are the worst for the
                // words (white, black). The shadow is painted under the whole pill (it is not cut out of it), so the pill is also read
                // over a bar that is as much darker as the shadow is.
                let desktops: Vec<(&str, Hsla)> = if theme.glass { vec![("white", white()), ("black", black())] } else { vec![("", white())] };
                for (behind, desktop) in desktops {
                    let bar = if theme.glass { over(theme.bar, desktop) } else { fill(&theme, Tone::Ground) };
                    let shaded = over(Hsla { a: look.shadow.color.a, ..black() }, bar);
                    for under in [bar, shaded] {
                        let (top, foot) = (over(look.top, under), over(look.bottom, under));
                        // Lit from above: the top is not the darker (a hair of paper over a lighter bar is let go), and no stripe.
                        assert!(light(top) >= light(foot) - 0.01, "{name} over {behind}: lit from above, the top is not the darker");
                        assert!(contrast(top, foot) <= 1.6, "{name} over {behind}: a lit top, not a stripe: {:.2}", contrast(top, foot));
                        for (edge, colour) in [("top", top), ("foot", foot)] {
                            let got = reads(theme.text, colour);
                            assert!(got >= TEXT_IN_A_STATE, "{name} over {behind}: the title at the {edge} of the pill is {got:.2}");
                        }
                    }
                    // The words that stand in the middle of the pill (the quiet ones of a sidebar's row) stand on what is painted there:
                    // the fill half way down, over the bar as the shadow has darkened it. The floors are those of a picked thing.
                    let middle = over(mix(look.top, look.bottom, 0.5), shaded);
                    // Mended to the new fact (b2898, the owner's A1024, W1): on the glass the quiet words keep a mark's 3 to 1 over the worst two desktops (their own floors are read over a typical one, below).
                    let (dim_least, faint_least) = if theme.glass { (crate::theme::QUIET_WORST_LEAST, crate::theme::QUIET_WORST_LEAST) } else { (DIM, FAINT_IN_A_STATE) };
                    for (words, colour, least) in
                        [("title", theme.text, TEXT_IN_A_STATE), ("dim words", theme.text_dim, dim_least), ("faint words", theme.text_faint, faint_least)]
                    {
                        let got = reads(colour, middle);
                        assert!(got >= least, "{name} over {behind}: the {words} in the middle of the pill are {got:.2} (least {least})");
                    }
                    // Told from the bar it stands on. A dark pill is never weaker against it than the picked tone was, at its top or
                    // at its foot; a thin one on a dark glass is found over either desktop; a pill on paper is `OPEN_TAB_LEAST` from
                    // the grey at its top and no less at its foot, and its shadow does the rest.
                    let against = |colour: Hsla| contrast(over(colour, bar), bar);
                    match (dark, theme.glass) {
                        (true, false) => {
                            let old = contrast(selected(&theme, Tone::Raised), bar);
                            assert!(against(look.top) >= old && against(look.bottom) >= old, "{name}: {:.3} and {:.3} from the bar, was {old:.3}", against(look.top), against(look.bottom));
                        }
                        (true, true) => assert!(against(look.top) >= 1.4 && against(look.bottom) >= 1.2, "{name} over {behind}: {:.3} and {:.3} from the bar", against(look.top), against(look.bottom)),
                        (false, false) => assert!(
                            against(look.top) >= OPEN_TAB_LEAST && against(look.bottom) >= against(look.top),
                            "{name}: the pill is {:.3} and {:.3} from the grey", against(look.top), against(look.bottom)
                        ),
                        (false, true) => {}
                    }
                }

                // The quiet words in the middle of the pill on the glass over a typical desktop read their own floors (b2898): the pill, and the bar it stands on as the pill's shadow darkens it.
                if theme.glass {
                    let middle = theme.picked_pill_over(crate::theme::typical_desktop());
                    for (words, colour, least) in [("dim words", theme.text_dim, DIM), ("faint words", theme.text_faint, FAINT_IN_A_STATE)] {
                        let got = reads(colour, middle);
                        assert!(got >= least - 0.01, "{name} over a typical desktop: the {words} in the middle of the pill are {got:.2} (least {least})");
                    }
                }

                // On paper the pill is solid and made of the bar's own tone, a hair deeper at its foot (not the pane's white, which is
                // too near the bar to tell the open tab from it: S15).
                if !dark && !theme.glass {
                    assert_ne!(look.top, fill(&theme, Tone::Raised), "{name}: not the pane's paper, that is the pill that was too weak");
                    assert!(contrast(look.bottom, look.top) <= 1.09, "{name}: a hair deeper, not a grey");
                }
            }
        }
    }

    /// S15 of the audit of 2026-10-18: on a light scheme the open tab was paper on a bar that is paper (1.06 to 1.15 from it) while the
    /// tab under the pointer, a step of grey, stood out more. Against the bar, on every scheme, the open tab is a clear step stronger
    /// than the hovered one, which is stronger than the bar's own rest; and on a light scheme the open tab is at least `OPEN_TAB_LEAST`
    /// from the bar. The bar is the ground here: the darkest bar there can be under a pill (the window's glass is lighter), so a pill that
    /// is told from it is told from a lighter one as well.
    #[test]
    fn the_open_tab_is_a_clear_step_stronger_than_the_hovered_tab_and_the_bar_on_every_scheme() {
        let mut misses = String::new();
        for scheme in schemes::all() {
            let theme = Theme::from_scheme(scheme);
            let bar = fill(&theme, Tone::Ground);
            let look = picked_look(&theme);
            let against = |colour: Hsla| contrast(over(colour, bar), bar);
            // The weaker end of a pill that is lit from above is the one that has to be told from the bar.
            let open = against(look.top).min(against(look.bottom));
            let hovered = contrast(hover(&theme, Tone::Ground), bar);
            let rest = contrast(bar, bar);
            let light = theme.appearance == Appearance::Light;
            if !(open >= hovered + CLEAR_STEP && hovered > rest) || (light && open < OPEN_TAB_LEAST) {
                misses.push_str(&format!("{:<18} open {open:.2}  hovered {hovered:.2}  rest {rest:.2}\n", scheme.name));
            }
        }
        assert!(
            misses.is_empty(),
            "the open tab must be {CLEAR_STEP} above the hovered one in contrast with the bar (and {OPEN_TAB_LEAST} on a light scheme):\n{misses}"
        );
    }

    /// The plate that lies under the open tab where the tabs stand in a capsule (`picked_fill`) keeps what S15 asked of the pill: against what holds it, a clear step stronger than the wash of a tab that is only
    /// pointed at, and on a light scheme at least `OPEN_TAB_LEAST`. The plate that glides on the bar itself (`picked_fill(.., false)`) keeps it on a dark scheme; a light one's is the middle of `picked_look`.
    #[test]
    fn the_plate_of_the_open_tab_is_a_clear_step_stronger_than_the_pointers_wash_on_every_scheme() {
        let mut misses = String::new();
        for scheme in schemes::all() {
            let theme = Theme::from_scheme(scheme);
            let light = theme.appearance == Appearance::Light;
            for (in_capsule, tone) in [(true, Tone::Floating), (false, Tone::Ground)] {
                if light && !in_capsule {
                    continue;
                }
                let holder = Hsla { a: 1.0, ..fill(&theme, tone) };
                let open = contrast(over(picked_fill(&theme, in_capsule), holder), holder);
                let pointed = contrast(hover(&theme, tone), holder);
                if open < pointed + CLEAR_STEP - 0.001 || (light && open < OPEN_TAB_LEAST - 0.001) {
                    misses.push_str(&format!("{:<18} in a capsule {in_capsule:<5} open {open:.3}  pointed at {pointed:.3}\n", scheme.name));
                }
            }
        }
        assert!(misses.is_empty(), "the plate of the open tab must be {CLEAR_STEP} above the pointer's wash in contrast with what holds it (and {OPEN_TAB_LEAST} on a light scheme):\n{misses}");
    }
}

// ---- the head of a pane -----------------------------------------------------------------------------------------------

use crate::config::PaneStyle;

/// The numbers of the head of a pane in each of its two styles (`pane_style`, build104 t7), in one table: nothing else in the frame spells them. The
/// words of the head (13 points) and of the panes are the same in both, and so are the pieces in it (the tile, the name's hit area and the buttons);
/// only the room round them changes. Each number of the compact head goes down by a step of the frame (`XS`, 4) or by half of one, never by a number
/// of its own.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PaneHead {
    /// How tall the head is: its tile, name and buttons stand in the middle of it.
    pub height: f32,
    /// What stands before the tile.
    pub left: f32,
    /// What stands after the last button.
    pub right: f32,
    /// The gap before each piece of the head.
    pub gap: f32,
}

impl PaneHead {
    /// The padding of both sides together: what the head's arithmetic of widths takes off a pane before it counts a piece.
    pub fn pad(self) -> f32 {
        self.left + self.right
    }
}

/// The head as it always was: 36 high (a button of 24 has 6 above and below it), 14 before the tile and 8 after the last button, and 8 between the
/// pieces (`SM`).
pub const PANE_HEAD_COMFORTABLE: PaneHead = PaneHead { height: 36.0, left: 14.0, right: 8.0, gap: 8.0 };

/// One step lower, as the rows of the lists go one step lower (`scale::ROWS`: 36 to 32): 32 high, so that a button of 24 keeps 4 above and below it
/// (`XS`, the least room a control keeps); 10 before the tile (a step less, as the height) and 6 after the last button and between the pieces (half a
/// step less: the buttons stand 4 apart since build133 t4 (`rhythm::BETWEEN_BUTTONS`; they stood 2 apart), so 6 still keeps the pieces of the head
/// further from each other than the buttons are).
pub const PANE_HEAD_COMPACT: PaneHead = PaneHead { height: 32.0, left: 10.0, right: 6.0, gap: 6.0 };

#[cfg(not(test))]
static PANE_COMPACT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

// In the test binary the style is the test's own, as the scale is (`scale.rs`): the tests are threads of one process.
#[cfg(test)]
thread_local! {
    static PANE_COMPACT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// What the head of every pane is drawn as from now on, in every window. The caller asks for a new frame.
pub fn set_pane_style(style: PaneStyle) {
    let compact = style == PaneStyle::Compact;
    #[cfg(not(test))]
    PANE_COMPACT.store(compact, std::sync::atomic::Ordering::Relaxed);
    #[cfg(test)]
    PANE_COMPACT.set(compact);
}

/// The style of the head of a pane now.
pub fn pane_style() -> PaneStyle {
    #[cfg(not(test))]
    let compact = PANE_COMPACT.load(std::sync::atomic::Ordering::Relaxed);
    #[cfg(test)]
    let compact = PANE_COMPACT.get();
    if compact { PaneStyle::Compact } else { PaneStyle::Comfortable }
}

/// The numbers of the head of a pane as it is drawn now.
pub fn pane_head() -> PaneHead {
    density_metrics(pane_style()).1
}

// ---- the top row of the window ----------------------------------------------------------------------------------------

/// A row of the window that holds the strip of tabs: how tall the row is and how thick the pills in it are. A pill is a capsule of buttons, the chip of the project and the chip of a tab where the strip
/// stands flat on the bar: Rex Beta's own row has ONE number for its chips and capsules (`0x1000c0894`, read by `0x1000a218c`), so the pills of this row have one thickness and one corner (a half of it), and
/// each stands in the middle of the row, with the same room above it and below it, half of what it leaves. The one number is ours (30, compact 28), not Rex's 34: the owner chose it over Rex's. Where the tabs stand IN a capsule (the strip that hides) the plate of the open tab is
/// derived from that thickness, a gap of a track inside the rim (`workspace::strip_capsules::plate_in`), and is not a size of its own.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChipRow {
    /// How tall the row is.
    pub row: f32,
    /// How thick a pill of the row is: a group of buttons, the chip of the project and a tab's chip.
    pub capsule: f32,
}

/// The numbers of the window's rows of tabs in each of the two looks (`pane_style`), in one table with a name for each PLACE a row can be in. Nothing else in the frame spells them
/// (`design22_one_row_chrome`; the places and their heights are Rex Beta's own, read from its build 2077): a layout asks the place, never a number.
/// With the tabs in a list the head of a pane may stand IN the title row (the bar's buttons at its right end: `workspace/head_row.rs`), so the row is also what a Thread gives up above its card.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TopRow {
    /// The row that holds the strip of tabs, along the top (`strip_at = "top"`) or at the foot (`"bottom"`): ONE row, the same at both edges, since the bar at the foot is the bar along the top
    /// turned over and not a second drawing. What differs at the foot is only where it stands and which way it casts (`RowEdge`).
    pub strip: ChipRow,
    /// The row that holds no strip: the bar of a window with the list of the vertical tabs or with the strip at the foot, and the first row of the list beside it, which is the same row so that
    /// the traffic lights and the head of the list line up. Its buttons (28, `rhythm::CONTROL`) are in the middle.
    pub title: f32,
    /// How much room the row at the foot keeps before its first piece (the top keeps the window's own buttons clear, the foot has none).
    pub foot_lead: f32,
}

/// The comfortable look: the row of the strip is 46 high with pills of 30 (8 above and below), a capsule of buttons and a tab's chip alike, at the top and at the foot, and 12 before the first piece
/// at the foot, and the title row 42, which is the list's first row too. The pills are 30 and not Rex Beta's own 34 (his word of 2026-12-09, the choice of the form): a tab's chip stays as it was before
/// the pills were made one thickness, and the capsules of buttons are four points thinner than the first build of the one thickness made them.
pub const TOP_ROW_COMFORTABLE: TopRow = TopRow { strip: ChipRow { row: 46.0, capsule: 30.0 }, title: 42.0, foot_lead: 12.0 };

/// The compact look: the row of the strip is 40 high with pills of 28 (6 above and below), at the foot the same 40 with only 6 before the first piece, and the title row stays 42. The compact bar
/// was 38 for every place before; the head that stands in the title row is still lower than the row (`PANE_HEAD_COMPACT`).
pub const TOP_ROW_COMPACT: TopRow = TopRow { strip: ChipRow { row: 40.0, capsule: 28.0 }, title: 42.0, foot_lead: 6.0 };

/// The numbers of the top row as they are drawn now.
pub fn top_row() -> TopRow {
    density_metrics(pane_style()).0
}

/// How far from the window's top edge the stack of the list begins while the window conceals the list's title row until the pointer reaches the top (`chrome` is `hover` or `hidden`, `top_room.rs`):
/// Rex Beta's own distance for its sidebar with the title row hidden, read from its build 2077 (8 points in the comfortable look, 10 in the compact one). The row that comes under the pointer lies
/// over the stack and moves nothing of it (a stack that went down with the row took the project's chip away from the pointer that came for it, his A1234c); this is also how high the strip is that
/// holds the window by its edge while the row is away.
pub fn list_rest() -> f32 {
    match pane_style() {
        PaneStyle::Comfortable => 8.0,
        PaneStyle::Compact => 10.0,
    }
}

/// How far past its own row, in points, a pointer still keeps a strip that hides (`tabs_hide = "auto"`): the strip is brought by the pointer in its row, and kept while it stays within this much beyond it.
/// It brings nothing, and a press in it is a press over the panes. It is the only room the pointer is given: the strip waits for nothing once the pointer is further.
pub const STRIP_MARGIN: f32 = 12.0;

/// How far the strip that hides slides while it fades, in points: it comes from this far toward its own edge (up from the foot's, down from the top's) and goes back the same way (`motion::STRIP`).
pub const STRIP_SLIDE: f32 = 8.0;

/// Both looks as data, the ONE table of the window's top: the look, its bar and its head. `top_row`, `pane_head` and the pins read their row from here, so no number of a
/// look is spelled anywhere else.
pub const DENSITY_METRICS: [(PaneStyle, TopRow, PaneHead); 2] = [
    (PaneStyle::Comfortable, TOP_ROW_COMFORTABLE, PANE_HEAD_COMFORTABLE),
    (PaneStyle::Compact, TOP_ROW_COMPACT, PANE_HEAD_COMPACT),
];

/// The bar and the head of one look: its row of `DENSITY_METRICS`.
pub fn density_metrics(style: PaneStyle) -> (TopRow, PaneHead) {
    DENSITY_METRICS
        .iter()
        .find(|(look, ..)| *look == style)
        .map_or((TOP_ROW_COMFORTABLE, PANE_HEAD_COMFORTABLE), |(_, bar, head)| (*bar, *head))
}

#[cfg(test)]
mod wash_tests;
#[cfg(test)]
mod springs_tests;
#[cfg(test)]
mod pane_head_tests;
#[cfg(test)]
mod elevation_tests;
#[cfg(test)]
mod row_edge_tests;
#[cfg(test)]
mod halo_tests;
#[cfg(test)]
mod shape_tests;
#[cfg(test)]
pub(crate) mod frame_check;
#[cfg(test)]
mod frame_sites_tests;
#[cfg(test)]
mod top_row_tests;
#[cfg(test)]
mod plate_tests;
#[cfg(test)]
mod keyed_edge_tests;
#[cfg(test)]
mod continuous_tests;
#[cfg(test)]
mod sheet_tests;
#[cfg(test)]
mod card_line_tests;
