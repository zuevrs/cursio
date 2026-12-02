//! How far the boxes of a Light look stand from the ground they lie on, said in numbers: the ring of a card of the settings, the pill of the open tab, a block of the Thread (the ONE surface of
//! the body of code, the table, the command, the lines of a tool and a diff, with the one hairline round it), the writing field of a Thread and the card of the Thread. Each is worked out from the
//! recipe of the file that draws it (named in the row; the grounds of `chat_ui` are private to it, so a test of this folder writes them again from the same lines), and each is held to the least
//! that its kind of box is held to: a line that is drawn is `OUTLINE_LEAST` from the pane it stands on (the one line of the field and of every card and block), and the pill of the open tab is
//! `design::OPEN_TAB_LEAST` from its bar. The well of what a tool printed had a floor of its own (`WELL_LEAST`, 1.2, for a well with no line round it) until it took the block's surface and its line.
//!
//! The flat window only: the glass moves the tab's pill and the wells of its own accord and has its own tests (`glass_contrast_tests`). Run it with `-- --nocapture` for the table.

use super::*;
use crate::design::{self, Tone};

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
    // `chat_ui::user_box::ground`: the paper itself in a Light look.
    let card_of_the_thread = sheet;
    // `chat_ui::code_blocks::block_ground` and `well_ground`: the ONE surface of every block, which in a Light look is the paper itself (`thread_card::Seat::Turn`), as the card of the Thread is.
    // A block was a twentieth of the text over the pane and the well of a tool the pane taken 9 per cent towards black, two greys beside each other.
    let block = card_of_the_thread;
    vec![
        Row { what: "the ring of a card of the settings", from: "controls::settings_card, on the sheet", got: contrast(design::edge(theme, Tone::Card), sheet), floor: OUTLINE_LEAST },
        Row { what: "the pill of the open tab, at its top", from: "design::picked_look, on the bar", got: contrast(over(pill.top, ground), ground), floor: design::OPEN_TAB_LEAST },
        Row { what: "the pill of the open tab, at its foot", from: "design::picked_look, on the bar", got: contrast(over(pill.bottom, ground), ground), floor: design::OPEN_TAB_LEAST },
        Row { what: "the ring of a block (code, table, a tool's lines)", from: "chat_ui::code_blocks, on the pane", got: contrast(theme.outline_of(block), pane), floor: OUTLINE_LEAST },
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
