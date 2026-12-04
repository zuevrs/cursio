//! The colours of the marks of agents, as each card says them: every agent's card says what its provider draws its mark in
//! (`vendors::VendorMark`), sampled from an icon that is on the developer's Mac, and a name is read once, for the logo and the colours
//! both. How a mark is painted from them is `painter_tests`.

use super::*;
use crate::vendors::{self, MarkInk, VendorId};
use crate::widgets::{Face, Tint};

#[test]
fn every_agent_has_its_colours_and_where_they_came_from_in_its_card() {
    // Mended to the new fact (the cards of Droid, Hermes Agent and Antigravity): twelve cards (the card of Hermes Agent says why it has no colour, and Antigravity's says that its mark is one colour of its own), so a thirteenth agent needs its card to say its colours too.
    // Mended to the new fact (the card of Devin CLI): thirteen cards (no icon of Devin is on the Mac that sampled the others, and none is invented), so a fourteenth agent needs its card to say its colours too.
    assert_eq!(crate::testkit::vendors::all().len(), 13, "a fourteenth agent needs its card to say its colours too");
    for &id in crate::testkit::vendors::all() {
        let spec = id.spec();
        assert!(spec.mark.source.len() >= 40, "{}: the card says where its colours were sampled, or why it has none", spec.key);
        match spec.mark.ink {
            MarkInk::Solid(rgb) => assert!(rgb <= 0xFF_FFFF, "{}", spec.key),
            MarkInk::Gradient(stops) => {
                assert!(stops.len() >= 2 && stops.iter().all(|rgb| *rgb <= 0xFF_FFFF), "{}: a gradient has stops", spec.key)
            }
            MarkInk::Mono => {}
        }
        // A tile that is handed a logo finds the card of the agent it belongs to, so two cards do not share a logo.
        assert_eq!(vendors::by_logo(spec.logo), Some(id), "{}: its logo is its own", spec.key);
    }
}

#[test]
fn the_cards_hold_the_originals_that_were_sampled_and_say_mono_where_there_is_no_colour_or_none_was_found() {
    assert_eq!(vendors::claude::SPEC.mark.ink, MarkInk::Solid(0xD77757));
    assert_eq!(vendors::codex::SPEC.mark.ink, MarkInk::Gradient(&[0xB6B1FA, 0x7089F7, 0x3731F5]));
    // Old pin: MarkInk::Mono; new pin: MarkInk::Solid(0x4D6BFE) (DeepSeek's blue from DSH Desktop.app).
    assert_eq!(vendors::dsh::SPEC.mark.ink, MarkInk::Solid(0x4D6BFE));
    // m6 of A681 (mended to the NEW fact: Gemini stood in the list below, nothing invented for it): its own blue, the fill of the first path of its sparkle
    // in the set of agent marks of a third-party desktop app. Claude's stays as above and omp stays one ink.
    assert_eq!(vendors::gemini::SPEC.mark.ink, MarkInk::Solid(0x3186FF));
    assert_eq!(auto_rgb("gemini"), 0x3186FF, "the colour of a Gemini pane is its card's");
    // Droid is one ink too: no mark and no colour of Factory's is saved, so its card draws an original in one ink and invents none.
    // Hermes Agent's icon is on no Mac that was looked at, so no colour was sampled and none is written (its card says so).
    // Devin is one of them since its card: no icon of it is on the Mac that sampled the others, and none is invented.
    for spec in [vendors::cursor::SPEC, vendors::opencode::SPEC, vendors::pi::SPEC, vendors::omp::SPEC, vendors::grok::SPEC, vendors::droid::SPEC, vendors::hermes::SPEC, vendors::devin::SPEC] {
        assert_eq!(spec.mark.ink, MarkInk::Mono, "{}: nothing is invented for it", spec.key);
    }
    // And none of them is a colour of Cursio's own palette, which is what an agent was drawn in before the originals were read.
    for &id in crate::testkit::vendors::all() {
        let spec = id.spec();
        let numbers: Vec<u32> = match spec.mark.ink {
            MarkInk::Solid(rgb) => vec![rgb],
            MarkInk::Gradient(stops) => stops.to_vec(),
            MarkInk::Mono => Vec::new(),
        };
        for rgb in numbers {
            assert!(!TINTS.iter().any(|(_, tint)| *tint == rgb), "{}: {rgb:06X} is a colour of the palette", spec.key);
        }
    }
}

#[test]
fn the_colour_of_a_known_agent_is_its_cards_and_only_a_stranger_is_spread_over_the_palette() {
    for &id in crate::testkit::vendors::all() {
        let spec = id.spec();
        let number = auto_rgb(spec.key);
        match spec.mark.ink {
            MarkInk::Solid(rgb) => assert_eq!(number, rgb, "{}", spec.key),
            MarkInk::Gradient(stops) => assert_eq!(number, stops[stops.len() / 2], "{}: the middle of it", spec.key),
            MarkInk::Mono => assert_eq!(number, crate::workspace::SHELL_GREY, "{}: nobody's colour", spec.key),
        }
        // However a chat, a pane or the list of sessions spells it, it is the same agent with the same colour.
        for name in [spec.key, spec.display_name, spec.chip_label, spec.tui_binary] {
            assert_eq!(auto_rgb(name), number, "{name}");
            assert_eq!(agent_of(name), Some(id), "{name}");
            assert_eq!(auto_logo(name), Some(spec.logo), "{name}");
        }
    }
    // Cursor and Grok had no entry of their own and were spread by the hash of their names: they have their cards now.
    assert_ne!(agent_of("Cursor Agent"), None);
    assert_ne!(agent_of("Grok"), None);
    // A program that has no card is still one of the palette's colours.
    assert!(TINTS.iter().any(|(_, rgb)| *rgb == auto_rgb("some program nobody knows")));
}

#[test]
fn what_a_person_chose_is_inked_as_chosen_and_everything_else_that_is_not_a_card_is_the_colour_it_was_handed() {
    let claude = Face::Logo(vendors::claude::SPEC.logo);
    let cursor = Face::Logo(vendors::cursor::SPEC.logo);
    // The logo of an agent that nobody chose a colour for is inked as its card says, whatever number it was handed with.
    assert_eq!(ink_of(&claude, Tint::from(TINTS[3].1)), MarkInk::Solid(0xD77757));
    assert_eq!(ink_of(&cursor, Tint::from(0xABCDEF)), MarkInk::Mono);
    // A colour or a picture that was chosen is the person's: the disc is filled in the colour they gave.
    let chosen = Tint { rgb: TINTS[4].1, chosen: true };
    assert_eq!(ink_of(&claude, chosen), MarkInk::Solid(TINTS[4].1));
    assert_eq!(ink_of(&cursor, chosen), MarkInk::Solid(TINTS[4].1));
    assert_eq!(ink_of(&Face::Glyph(GLYPHS[6].1), Tint::from(auto_rgb("claude"))), MarkInk::Solid(auto_rgb("claude")));
    // What has no card is the colour it has: a logo that is only a logo, letters, a shell's prompt.
    let handed = Tint::from(auto_rgb("GitHub Copilot"));
    assert_eq!(ink_of(&Face::Logo("cursio/logo-copilot.svg"), handed), MarkInk::Solid(handed.rgb));
    assert_eq!(ink_of(&Face::Initials("AI".into()), handed), MarkInk::Solid(handed.rgb));
    let grey = Tint::from(crate::workspace::SHELL_GREY);
    assert_eq!(ink_of(&Face::Glyph(crate::assets::PROMPT), grey), MarkInk::Solid(grey.rgb));
}

#[test]
fn the_agent_that_a_name_is_resolves_by_the_same_reading_as_its_logo() {
    // The logo and the colours of a program are told by one reading of its name (`known`), so they cannot come from two different agents.
    for name in ["claude", "Claude Code", "claude-agent-acp", "codex", "Cursor Agent", "cursor-agent", "oh my pi", "pi", "omp", "composer", "Aider", ""] {
        let by_card = agent_of(name).map(|id| id.spec().logo);
        match auto_logo(name) {
            Some(logo) if vendors::by_logo(logo).is_some() => assert_eq!(by_card, Some(logo), "{name:?}"),
            _ => assert_eq!(by_card, None, "{name:?}"),
        }
    }
    assert_eq!(agent_of("claude-agent-acp"), Some(VendorId::Claude));
}
