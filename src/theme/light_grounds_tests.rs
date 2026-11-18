//! How far the boxes of a Light look stand from the ground they lie on, said in numbers: the ring of a card of the settings, the pill of the open tab, the well of what a tool printed, a
//! block of code, the writing field of a Thread and the card of the Thread. Each is worked out from the recipe of the file that draws it (named in the row; the grounds of `chat_ui` are
//! private to it, so a test of this folder writes them again from the same lines), and each is held to the least that its kind of box is held to: a line that is drawn is
//! `OUTLINE_LEAST` from the pane it stands on (the one line of the field and of every card), the pill of the open tab is `design::OPEN_TAB_LEAST` from its bar, and a well that has no
//! line of its own is `WELL_LEAST` from its pane.
//!
//! The flat window only: the glass moves the tab's pill and the wells of its own accord and has its own tests (`glass_contrast_tests`). Run it with `-- --nocapture` for the table.

use super::*;
use crate::design::{self, Tone};

/// The least that the well of what a tool printed stands from the pane in a Light look, where it has no line round it (`chat_ui::rows::details_ink`: "the sunken tone, no frame"). Every
/// Light look reads 1.22 to 1.23 today (`tones`: the pane taken 9 per cent towards black), so 1.2 holds them where they are and fails a look whose well would be fainter.
const WELL_LEAST: f32 = 1.2;

/// Every Light look, flat.
fn lights() -> Vec<(String, Theme)> {
    schemes::all().iter().filter(|scheme| scheme.family == Appearance::Light).map(|scheme| (scheme.name.to_string(), Theme::from_scheme(scheme))).collect()
}

/// One box and how far it stands from its ground.
struct Row {
    what: &'static str,
    /// The file that draws it, and the ground it is read against.
    from: &'static str,
    got: f32,
    floor: f32,
}

fn solid(colour: Hsla) -> Hsla {
    Hsla { a: 1.0, ..colour }
}

fn rows(theme: &Theme) -> Vec<Row> {
    let pane = solid(to_hsla(theme.term.bg));
    let sheet = solid(design::fill(theme, Tone::Raised));
    let ground = solid(design::fill(theme, Tone::Ground));
    let pill = design::picked_look(theme);
    // `chat_ui::code_blocks::block_ground`: a twentieth of the text over the pane.
    let block = mix(pane, solid(theme.text), 0.05);
    // `chat_ui::user_box::ground`: the paper itself in a Light look.
    let card_of_the_thread = sheet;
    vec![
        Row { what: "the ring of a card of the settings", from: "controls::settings_card, on the sheet", got: contrast(design::edge(theme, Tone::Card), sheet), floor: OUTLINE_LEAST },
        Row { what: "the pill of the open tab, at its top", from: "design::picked_look, on the bar", got: contrast(over(pill.top, ground), ground), floor: design::OPEN_TAB_LEAST },
        Row { what: "the pill of the open tab, at its foot", from: "design::picked_look, on the bar", got: contrast(over(pill.bottom, ground), ground), floor: design::OPEN_TAB_LEAST },
        Row { what: "the well of what a tool printed", from: "chat_ui::rows::details_ink, on the pane", got: contrast(design::fill(theme, Tone::Sunken), pane), floor: WELL_LEAST },
        Row { what: "the ring of a block of code", from: "chat_ui::code_blocks, on the pane", got: contrast(theme.outline_of(block), pane), floor: OUTLINE_LEAST },
        Row { what: "the ring of the writing field", from: "chat_ui::cards::field_ring, on the pane", got: contrast(theme.outline_of(theme.field_ground()), pane), floor: OUTLINE_LEAST },
        Row { what: "the ring of a card of the Thread", from: "chat_ui::user_box::edge, on the pane", got: contrast(theme.outline_of(card_of_the_thread), pane), floor: OUTLINE_LEAST },
    ]
}

#[test]
fn every_box_of_a_light_look_stands_from_its_ground_by_at_least_what_its_kind_is_held_to() {
    let (mut misses, mut looks) = (Vec::new(), 0);
    for (name, theme) in lights() {
        looks += 1;
        for row in rows(&theme) {
            println!("{name:<18} {:<40} {:>5.3} (floor {:.2})  {}", row.what, row.got, row.floor, row.from);
            if row.got < row.floor {
                misses.push(format!("{name}: {} reads {:.3} to 1 of its ground, under {:.2} ({})", row.what, row.got, row.floor, row.from));
            }
        }
    }
    assert!(looks >= 3, "the Light looks were not walked ({looks})");
    assert!(misses.is_empty(), "boxes that are too near their ground:\n{}", misses.join("\n"));
}

#[test]
fn the_ring_of_a_card_of_the_settings_is_the_line_of_the_field_and_of_every_card_of_the_thread_in_a_light_look() {
    for (name, theme) in lights() {
        let card = design::fill(&theme, Tone::Card);
        assert_eq!(design::edge(&theme, Tone::Card), theme.outline_of(card), "{name}: one line for every card, worked out from the paper");
    }
}

#[test]
fn a_dark_look_keeps_the_ring_of_a_card_as_the_design_has_it() {
    let mut walked = 0;
    for scheme in schemes::all().iter().filter(|scheme| scheme.family == Appearance::Dark) {
        let theme = Theme::from_scheme(scheme);
        walked += 1;
        assert_eq!(design::edge(&theme, Tone::Card), design::edge_on(&theme, design::fill(&theme, Tone::Card)), "{}: the ring of a card moved in a Dark look", scheme.name);
    }
    assert!(walked >= 3, "the Dark looks were not walked ({walked})");
}
