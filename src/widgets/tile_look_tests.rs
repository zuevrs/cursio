//! The raised tile (`build147`, t1): what every vendor card draws in both themes and how well its picture reads on it (the table that the report keeps is
//! what `--nocapture` prints), the neutral card against every scheme the window can have, the shell's dark card, a card behind another, and what the rule of
//! `tab_icon_colour` leaves.

use super::tile_look::{self, DEEPER};
use super::{Face, READS, Tint, painted};
use crate::config::AgentIcons;
use crate::theme::{Appearance, Theme, contrast, mix, schemes};
use crate::vendors::{self, MarkInk};
use gpui_kit::Hsla;

fn dark() -> Theme {
    Theme::from_scheme(schemes::default_for(Appearance::Dark))
}

fn light() -> Theme {
    Theme::from_scheme(schemes::default_for(Appearance::Light))
}

/// Every theme the window can have: each scheme, and each with its glass.
fn themes() -> Vec<(String, Theme)> {
    let mut all = Vec::new();
    for scheme in schemes::all() {
        let name = scheme.name.to_string();
        all.push((name.clone(), Theme::from_scheme(scheme)));
        all.push((format!("{name} (glass)"), Theme::from_scheme(scheme).glassy()));
    }
    all
}

fn hex(colour: Hsla) -> String {
    let rgb = colour.to_rgb();
    let part = |value: f32| (value * 255.0).round() as u8;
    format!("#{:02X}{:02X}{:02X}", part(rgb.r), part(rgb.g), part(rgb.b))
}

fn card_of(paint: super::Painted) -> tile_look::Card {
    paint.card.expect("a card of the tile look")
}

#[test]
fn every_vendor_card_has_a_tile_whose_picture_reads_at_three_to_one_in_both_themes() {
    println!("| agent | theme | the card is | ground, top to bottom | ink | least ratio, ink to ground |");
    println!("|---|---|---|---|---|---|");
    for (theme_name, theme) in [("dark", dark()), ("light", light())] {
        for &id in vendors::all() {
            let spec = id.spec();
            let ink = crate::mark::ink_of(&Face::Logo(spec.logo), Tint::from(crate::mark::auto_rgb(spec.key)));
            let paint = painted(AgentIcons::Tile, ink, theme);
            let card = card_of(paint);
            let ratio = card.reads(paint.on);
            let kind = match (tile_look::ground_of(ink), ink) {
                (Some(_), _) => "its colour",
                (None, MarkInk::Mono) => "neutral (no colour of its own)",
                (None, _) => "neutral (no ink reads on its colour)",
            };
            println!("| {} | {theme_name} | {kind} | {} to {} | {} | {ratio:.2} : 1 |", spec.key, hex(card.top), hex(card.bottom), hex(paint.on));
            assert!(ratio >= READS, "{} on {theme_name}: the picture reads {ratio:.2} : 1 on its card, under {READS}: {card:?}", spec.key);
            // Nothing is invented: a card with a colour of its own is that card's colour, and one without is neutral.
            if let (Some(_), MarkInk::Solid(number)) = (tile_look::ground_of(ink), ink) {
                assert_eq!(hex(card.top), hex(gpui_kit::rgb(number).into()), "{}: the ground begins at the card's own colour", spec.key);
            }
        }
    }
}

#[test]
fn a_tile_with_a_solid_colour_always_has_an_ink_that_reads_and_a_gradient_never_gets_a_colour_of_ours() {
    // A colour that a person chose for a pane (`mark::TINTS`) is a card of that colour in the tile look, never turned neutral: the best of white and the
    // dark ink reads 4 : 1 on any single colour, and 3 is all that a picture asks.
    for (name, rgb) in crate::mark::TINTS {
        let (top, bottom, on) = tile_look::ground_of(MarkInk::Solid(rgb)).unwrap_or_else(|| panic!("{name} has a card"));
        let card = tile_look::Card { top, bottom, sheen: 0.16, rim: top, lift: top };
        assert!(card.reads(on) >= READS, "{name}: {:.2}", card.reads(on));
    }
    // Codex's three stops (lavender, blue, deep blue): white does not read from the first to the last, and does from the second to the third, which are the
    // card's own; the ground is narrowed from the light end and nothing else is looked for (the dark ink would read 3.2 : 1 on the whole, and white is
    // what Codex's own icon has on its blue).
    let codex = MarkInk::Gradient(&[0xB6B1FA, 0x7089F7, 0x3731F5]);
    let (top, bottom, _) = tile_look::ground_of(codex).expect("codex has a ground");
    assert_eq!((hex(top), hex(bottom)), ("#7089F7".to_string(), "#3731F5".to_string()), "narrowed to the card's own deeper stops");
    // A gradient from nearly white to nearly black has no pair that reads: the mark is neutral, and no colour is made up for it.
    assert_eq!(tile_look::ground_of(MarkInk::Gradient(&[0xF0F0F0, 0x101010])), None);
    let paint = painted(AgentIcons::Tile, MarkInk::Gradient(&[0xF0F0F0, 0x101010]), dark());
    assert_eq!(paint.card, tile_look::neutral(dark(), dark().text, 0).card, "and it is the neutral card");
    assert_eq!(tile_look::ground_of(MarkInk::Mono), None);
}

#[test]
fn the_neutral_card_reads_its_ink_and_its_muted_ink_in_every_scheme_and_with_glass() {
    let mut least: (f32, String) = (f32::MAX, String::new());
    let mut least_dim: (f32, String) = (f32::MAX, String::new());
    for (name, theme) in themes() {
        for depth in 0..3 {
            let (text, dim) = (tile_look::neutral(theme, theme.text, depth), tile_look::neutral(theme, theme.text_dim, depth));
            let (a, b) = (card_of(text).reads(text.on), card_of(dim).reads(dim.on));
            if a < least.0 {
                least = (a, format!("{name} depth {depth}"));
            }
            if b < least_dim.0 {
                least_dim = (b, format!("{name} depth {depth}"));
            }
            assert!(a >= READS, "{name} depth {depth}: the text on its neutral card reads {a:.2} : 1");
            assert!(b >= READS, "{name} depth {depth}: the muted ink on its neutral card reads {b:.2} : 1");
        }
    }
    println!("the neutral card, the least ratio over every scheme: text {:.2} : 1 ({}), muted {:.2} : 1 ({})", least.0, least.1, least_dim.0, least_dim.1);
}

#[test]
fn a_shell_is_a_dark_card_with_a_bright_prompt_the_same_in_both_themes_and_the_prompt_reads() {
    let (a, b) = (painted(AgentIcons::Tile, MarkInk::Solid(crate::workspace::SHELL_GREY), dark()), painted(AgentIcons::Tile, MarkInk::Solid(crate::workspace::SHELL_GREY), light()));
    // The grey of a shell is nobody's colour, so a mark handed it is a NEUTRAL card; the shell's own card is asked for by the prompt.
    assert_ne!(card_of(a).top, card_of(super::tile_look::shell(dark(), 0)).top, "a grey handed to a mark is not the shell's card");
    assert_eq!(card_of(a).top, card_of(tile_look::neutral(dark(), dark().text, 0)).top);
    assert_eq!(card_of(b).top, card_of(tile_look::neutral(light(), light().text, 0)).top);
    let (dark_shell, light_shell) = (tile_look::shell(dark(), 0), tile_look::shell(light(), 0));
    assert_eq!((card_of(dark_shell).top, card_of(dark_shell).bottom), (card_of(light_shell).top, card_of(light_shell).bottom), "the same dark card in both themes");
    for (name, shell) in [("dark", dark_shell), ("light", light_shell)] {
        let ratio = card_of(shell).reads(shell.on);
        println!("the shell's prompt {} on {} to {} ({name}): {ratio:.2} : 1", hex(shell.on), hex(card_of(shell).top), hex(card_of(shell).bottom));
        assert!(ratio >= READS, "{name}: the prompt reads {ratio:.2} : 1");
    }
}

#[test]
fn a_card_behind_is_a_shade_deeper_for_each_card_in_front_of_it() {
    for theme in [dark(), light()] {
        let front = tile_look::neutral(theme, theme.text, 0);
        let mut last = card_of(front).top.l;
        for depth in 1..=2 {
            let behind = card_of(tile_look::neutral(theme, theme.text, depth));
            assert!((last - behind.top.l - DEEPER).abs() < 1e-3, "{:?}: depth {depth} is {DEEPER} deeper: {last} then {}", theme.appearance, behind.top.l);
            assert!(behind.bottom.l < card_of(front).bottom.l, "the bottom goes deeper too");
            last = behind.top.l;
        }
    }
    // A card of a colour is deeper behind too, and keeps the picture that reads on it.
    let claude = MarkInk::Solid(0xD77757);
    let (front, behind) = (card_of(tile_look::painted(claude, false, light(), true, 0)), card_of(tile_look::painted(claude, false, light(), true, 2)));
    assert!(behind.top.l < front.top.l && behind.bottom.l < front.bottom.l);
}

#[test]
fn the_rim_is_a_line_that_is_told_from_its_card_in_every_kind_of_card_and_theme() {
    let mut worst = (f32::MAX, String::new());
    for (name, theme) in [("dark", dark()), ("light", light())] {
        let kinds: Vec<(&str, super::Painted)> = vec![
            ("neutral", tile_look::neutral(theme, theme.text, 0)),
            ("neutral, muted", tile_look::neutral(theme, theme.text_dim, 0)),
            ("shell", tile_look::shell(theme, 0)),
            ("claude", tile_look::painted(MarkInk::Solid(0xD77757), false, theme, true, 0)),
            ("amber, chosen", tile_look::painted(MarkInk::Solid(0xE0A030), false, theme, true, 0)),
            ("codex", tile_look::painted(MarkInk::Gradient(&[0xB6B1FA, 0x7089F7, 0x3731F5]), false, theme, true, 0)),
        ];
        for (kind, paint) in kinds {
            let card = card_of(paint);
            let ratio = contrast(card.rim, mix(card.top, card.bottom, 0.5));
            if ratio < worst.0 {
                worst = (ratio, format!("{kind} on the {name} theme"));
            }
            assert!(ratio >= 1.2, "{kind} on the {name} theme: the rim is {ratio:.2} : 1 against its card, and a line under 1.2 is not seen");
            assert_eq!(card.rim.a, 1.0, "the rim is a solid colour, so that the ratio is one number");
            assert_eq!(card.top.a, 1.0, "a card is never see-through, so that cards can lie over one another");
        }
    }
    println!("the rim against its card, the least: {:.2} : 1 ({})", worst.0, worst.1);
}

#[test]
fn where_the_colour_does_not_show_every_mark_is_one_neutral_card_with_one_muted_ink() {
    for (name, theme) in themes() {
        let neutral = tile_look::neutral(theme, theme.text_dim, 0);
        for ink in [MarkInk::Solid(0xD77757), MarkInk::Gradient(&[0xB6B1FA, 0x7089F7, 0x3731F5]), MarkInk::Mono] {
            assert_eq!(painted(AgentIcons::Tile, ink, theme), tile_look::painted(ink, false, theme, true, 0), "{name}: shown, it is what it is");
            assert_eq!(tile_look::painted(ink, false, theme, false, 0), neutral, "{name}: {ink:?} with no colour is the neutral card");
        }
        // The shell is no exception: a dark card is a colour of the look, and with none it is neutral as the rest.
        assert_eq!(tile_look::painted(MarkInk::Mono, true, theme, false, 0), neutral, "{name}");
        assert_eq!(neutral.on, theme.text_dim);
    }
}

#[test]
fn the_other_three_looks_have_no_card_and_draw_what_they_always_drew() {
    for (name, theme) in themes() {
        for look in [AgentIcons::Plain, AgentIcons::Brand, AgentIcons::Colour] {
            for ink in [MarkInk::Solid(0xD77757), MarkInk::Gradient(&[0xB6B1FA, 0x7089F7, 0x3731F5]), MarkInk::Mono] {
                assert_eq!(painted(look, ink, theme).card, None, "{name}: {look:?} {ink:?}");
                assert_eq!(super::painted_in(look, ink, theme, false).card, None, "{name}: {look:?} {ink:?} with no colour");
            }
        }
    }
}

#[test]
fn a_card_of_the_tile_look_casts_a_lift_that_is_lighter_on_the_light_theme() {
    let (a, b) = (card_of(tile_look::neutral(dark(), dark().text, 0)), card_of(tile_look::neutral(light(), light().text, 0)));
    assert!((a.lift.a - 0.30).abs() < 1e-6 && (b.lift.a - 0.10).abs() < 1e-6, "{} and {}", a.lift.a, b.lift.a);
    assert_eq!((a.lift.l, b.lift.l), (0.0, 0.0), "black");
}

#[test]
fn a_neutral_card_stands_off_the_chip_it_lies_on_by_its_rim_in_every_scheme() {
    // My choice (t6): the tab's marks lie on the selected chip (`design::selected` of the ground) for the tab in front and on the bare strip (`design::fill` of the
    // ground) for the rest, and on the light schemes the ground of a neutral card is nearly the chip's own, so it is the RIM that is seen. The rim of a neutral card,
    // in front and behind, is told from either at 1.2 : 1 or better in every scheme (a line under 1.1 is lost on a screen of a person who has the brightness down).
    use crate::design::{Tone, fill, selected};
    println!("| scheme | chip | ground vs chip, front | rim vs chip, front | least rim vs chip, three cards |");
    println!("|---|---|---|---|---|");
    let mut worst = (f32::MAX, String::new());
    for scheme in schemes::all() {
        let theme = Theme::from_scheme(scheme);
        for (chip_name, chip) in [("selected", selected(&theme, Tone::Ground)), ("bare", fill(&theme, Tone::Ground))] {
            let chip = Hsla { a: 1.0, ..chip };
            let front = card_of(tile_look::neutral(theme, theme.text_dim, 0));
            let least_rim = (0..3).map(|depth| contrast(card_of(tile_look::neutral(theme, theme.text_dim, depth)).rim, chip)).fold(f32::MAX, f32::min);
            println!("| {} | {chip_name} | {:.2} : 1 | {:.2} : 1 | {least_rim:.2} : 1 |", scheme.name, contrast(mix(front.top, front.bottom, 0.5), chip), contrast(front.rim, chip));
            if least_rim < worst.0 {
                worst = (least_rim, format!("{} on the {chip_name} chip", scheme.name));
            }
        }
    }
    println!("the rim of a neutral card against its chip, the least over every scheme: {:.2} : 1 ({})", worst.0, worst.1);
    assert!(worst.0 >= 1.2, "the rim of a neutral card is lost on its chip: {:.2} : 1 ({})", worst.0, worst.1);
}
