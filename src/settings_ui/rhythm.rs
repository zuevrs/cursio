//! The rhythm of a settings page, as ONE table: how big the words are that are not a row's, and how much room lies between the parts of a page, each
//! number with its reason (`design51`, his A835: "everything neatly divided and described, like Cursor's"). Every reason is a measure: the Appearance
//! page as it was, set against the page of the Parallax scenes in his picture (`z07`), both read in points at the size of OUR row title (13), so that
//! what is left to compare is the room and not the type. A number moved to his where it was nothing yet (a lead, the size of a label) or was within
//! `BAND` of ours; the rest stand as they were, and `KEPT` lists each with how far it is from his, so that a later word of his finds where it stands
//! and what it would cost (a bigger row needs a bigger control, a wider inset needs a card laid out again).
//!
//! The head of a page is the title row, the lead under it where there is one, and the room round them. The label over a card is small and grey and
//! stands outside it, with room over it that tells one section from the next (`controls::settings_section_header`, `room_over` in `settings_ui.rs`).

use crate::controls;
use crate::scale::px;
use crate::theme::Theme;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{Div, ParentElement, SharedString, Styled, div};

/// How far from his a number may be and still be moved to his: 15 per cent of ours.
#[cfg(test)]
pub(crate) const BAND: f32 = 0.15;

// ---- the head of a page ------------------------------------------------------------------------------------------------

/// The row the title stands on: the arrows, the title and the close sign are centred on it. The head is this row and the room over and under it
/// (14 each, 6 in the compact shape), which is the 56 (40) that it always was where the page has no lead.
pub(crate) const TITLE_ROW: f32 = 28.0;

/// The lead under the title: 13 points on a pitch of 24. His is 13.0 on 23.6 at our scale (`z07`: tall letters 13 px, a pitch of 29 px, the row's
/// title 16 px = our 13); the pitch is taken to the 4-point grid.
pub(crate) const LEAD_SIZE: f32 = 13.0;
pub(crate) const LEAD_LINE: f32 = 24.0;

/// The room between the title row and the lead's line. His title's baseline stands 28.5 above the lead's first; the title is centred in its row of
/// 28 and the lead's line has its own room over its words, so 4 of air between the boxes is what makes it 28.
pub(crate) const LEAD_GAP: f32 = controls::XS;

/// The room under the lead, before the head's own 14 under it. With the 8 that the body keeps over its first thing (`BODY_TOP`), the lead's last baseline
/// stands 37 above the tall letters of the first label (his: 48.0) and 33 above a card that has no label over it, which is what most pages begin with. It was 12 and 12, 49 and 45: a
/// hand's width of empty room between the lead and the first card, which is not his number either where the first thing has no label.
pub(crate) const LEAD_FOOT: f32 = controls::XS;

/// How many lines a lead may take: one. A lead is at most ten words (`page_leads`, `calm::PURPOSE_WORDS_MOST`) and the head holds about 75 letters on a line.
pub(crate) const LEAD_LINES: u32 = super::calm::PURPOSE_LINES;

// ---- the label over a card ---------------------------------------------------------------------------------------------

/// The word over a card: 11 points on a line of 16, regular and in the grey of the words under a row. His is 10.9 (10.7 over the fit of the scale to
/// 10.9 at our type) and ours was 15 semibold in the white of a title, which read as a second title and not as a name.
pub(crate) const LABEL_SIZE: f32 = 11.0;
pub(crate) const LABEL_LINE: f32 = 16.0;

/// The room over a label, from the foot of the card above. The line's own room over its tall letters is 4, so the letters stand 40 below the card
/// (his: 40.7; it was 29 here).
pub(crate) const ROOM_OVER_LABEL: f32 = controls::XL + controls::MD;

/// The room between a label's line and its card, one step of the scale. The line's own room under its baseline is 4, so the baseline stands 12 above
/// the card (his: 13.8, which is 13 per cent more; it was 10). It is also the gap that a block keeps between its own label and its list.
pub(crate) const LABEL_TO_CARD: f32 = controls::SM;

/// What stands over a group of a page: its name as a small label in the grey of the words under a row, outside the card and `MD` in from its edge (where
/// the words of a row stand), and under it, when `about` is not empty, one line of what the group is for: the size of the name and a fainter ink, so that it reads as the name's own
/// and not as the line of a row. It is the one drawing of a section's name on every page of the settings: a page that holds more than one theme in a card gives each theme a
/// `Heading`, and `lay_out` draws it here. Its boxes are known to the scripts as `settings-header-NAME` and `settings-about-NAME`, as the head of a form's is
/// (`controls::settings_section_header`, which keeps the title of a form or of a kit, where a label would be too quiet).
pub(crate) fn group_label(title: impl Into<SharedString>, about: impl Into<SharedString>, theme: &Theme) -> Div {
    let (title, about) = (title.into(), about.into());
    // The names are made of the English of the title, as the probe names of the rows are (`i18n::source`).
    let slug = crate::probe::slug(crate::i18n::source(&title), || "section".to_string());
    let (name, about_name) = (format!("settings-header-{slug}"), format!("settings-about-{slug}"));
    div()
        .w_full()
        .flex_none()
        .flex()
        .flex_col()
        .gap(px(controls::XS))
        .px(px(controls::MD))
        .child(crate::probe::named(
            div().text_size(px(LABEL_SIZE)).line_height(px(LABEL_LINE)).text_color(theme.text_dim).child(title),
            move || name,
        ))
        .when(!about.is_empty(), |label| {
            label.child(crate::probe::named(
                div().text_size(px(LABEL_SIZE)).line_height(px(LABEL_LINE)).text_color(theme.text_faint).child(about),
                move || about_name,
            ))
        })
}

// ---- how much of a window the head may take ----------------------------------------------------------------------------

/// The room the body keeps over its first thing and under its last (`settings-body`, which takes both from here).
pub(crate) const BODY_TOP: f32 = controls::SM;
pub(crate) const BODY_FOOT: f32 = controls::XL;

/// How high the strip of pages over the page is at its tallest in a window under 760 points wide that is not compact: the search row and the chips
/// in five lines at 560 points wide, and the way to the file under them (read from the picture of the narrow General page, 144 at 700 points, and
/// from the window at 560: `window_tests/page_leads.rs` says it is no more than this). It was 180, the chips in four lines, until the page of macOS permissions (b2608)
/// made sixteen chips of fifteen: the window at 560 measures 204.4 now, and three rows still stand under the head in the lowest window that has a strip (`LOWEST`).
pub(crate) const NARROW_STRIP: f32 = 205.0;

/// A row that has words under its title: 9 + 22 + 2 + 17 + 9 (`scale::PADS`, `row_line`).
pub(crate) const TOLD_ROW: f32 = 59.0;

/// Three of them and the card's own room over the first and under the last: what a page must still show under its head in the lowest window.
pub(crate) const THREE_ROWS: f32 = 3.0 * TOLD_ROW + 2.0 * controls::XS;

/// The lowest a window may be for the page to keep the lead: below it the three rows win.
#[cfg(test)]
pub(crate) const LOWEST: f32 = 560.0;

/// The head with a lead of `lines` lines: the head it has without one, and the lead with the room round it.
pub(crate) fn head_with_lead(head: f32, lines: u32) -> f32 {
    head + LEAD_GAP + lines as f32 * LEAD_LINE + LEAD_FOOT
}

/// What the page has under its head: the card less the strip of pages over it (none beside a list), the head, and the body's room at both ends.
pub(crate) fn page_room(card: f32, strip: f32, head: f32) -> f32 {
    card - strip - head - BODY_TOP - BODY_FOOT
}

/// Whether the head may give its lead the lines it may take and the page still show three rows under it.
pub(crate) fn lead_fits(card: f32, narrow: bool, head: f32) -> bool {
    page_room(card, if narrow { NARROW_STRIP } else { 0.0 }, head_with_lead(head, LEAD_LINES)) >= THREE_ROWS
}

// ---- what was measured and left alone ----------------------------------------------------------------------------------

/// One thing of the measure: his number at our type, ours, and why it stands.
#[cfg(test)]
pub(crate) struct Measured {
    pub(crate) what: &'static str,
    pub(crate) his: f32,
    pub(crate) ours: f32,
    pub(crate) why: &'static str,
}

/// What lies outside the band and was NOT moved: each would need a layout of its own (a bigger control, a wider inset), and no row may be laid out
/// again by this look. His to ask for; the distance says what it would cost.
#[cfg(test)]
pub(crate) const KEPT: [Measured; 7] = [
    Measured { what: "page title, size", his: 21.6, ours: 18.0, why: "the head's title row, and the arrows and the close sign are centred on it" },
    Measured { what: "card inset: the card's side to the words", his: 20.3, ours: 1.0 + controls::MD, why: "a lit row has MD of room round its words" },
    Measured { what: "row with a line, height", his: 71.6, ours: TOLD_ROW, why: "every row of every page is laid out by `scale::PADS`, and a script presses them" },
    Measured { what: "row top to its title's tall letters", his: 20.3, ours: 15.0, why: "the same pad as the row's height" },
    Measured { what: "row line's baseline to the row's foot", his: 19.5, ours: 14.0, why: "the same pad as the row's height" },
    Measured { what: "switch, height", his: 27.7, ours: 20.0, why: "a control of the kit, drawn the same on every page" },
    Measured { what: "select or choice, height", his: 37.4, ours: controls::CONTROL, why: "a control of the kit, drawn the same on every page" },
];

/// What lies inside the band and stands as it is: the difference is less than the step between two sizes of the window's own ladder.
#[cfg(test)]
pub(crate) const SAME: [Measured; 4] = [
    Measured { what: "card radius", his: 13.6, ours: crate::design::Form::Panel.corner().points(), why: "14 is the panel's corner in the family of forms" },
    Measured { what: "row title, size", his: 13.0, ours: controls::SETTING_TITLE, why: "the same size" },
    Measured { what: "row line, size", his: 11.9, ours: 12.0, why: "the same size" },
    Measured { what: "row title's baseline to its line's", his: 22.0, ours: 21.0, why: "the same gap, within a point" },
];
