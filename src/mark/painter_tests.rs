//! How a mark is painted from the card: that a tile reads the card and nothing else for an agent that has one, that one function paints
//! every mark, and what the plate is where the original has no colour or does not read on the tinted tile.

use super::*;
use crate::theme::{Appearance, Theme, contrast, luminance, mix, schemes};
use crate::vendors::{self, MarkInk};
use crate::widgets::{Face, Tint, on_tint, painted, quiet_tile};
use gpui_kit::Hsla;

const LOOKS: [AgentIcons; 3] = [AgentIcons::Plain, AgentIcons::Brand, AgentIcons::Colour];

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

fn dark() -> Theme {
    Theme::from_scheme(schemes::default_for(Appearance::Dark))
}

fn light() -> Theme {
    Theme::from_scheme(schemes::default_for(Appearance::Light))
}

/// The colours a card's ink is made of: one for a solid, each stop for a gradient, none where it has no colour.
fn stops_of(ink: MarkInk) -> Vec<Hsla> {
    match ink {
        MarkInk::Solid(rgb) => vec![gpui_kit::rgb(rgb).into()],
        MarkInk::Gradient(stops) => stops.iter().map(|rgb| gpui_kit::rgb(*rgb).into()).collect(),
        MarkInk::Mono => Vec::new(),
    }
}

fn opaque(colour: Hsla) -> Hsla {
    Hsla { a: 1.0, ..colour }
}

#[test]
fn a_mark_of_an_agent_that_has_a_card_is_never_drawn_in_a_colour_that_is_not_its_cards() {
    for (name, theme) in themes() {
        let (quiet, text) = (quiet_tile(theme), opaque(theme.text));
        for &id in vendors::all() {
            let spec = id.spec();
            let ink = ink_of(&Face::Logo(spec.logo), Tint::from(auto_rgb(spec.key)));
            assert_eq!(ink, spec.mark.ink, "{name}: {}: the tile reads the card", spec.key);
            let stops = stops_of(ink);
            // What is drawn is a colour of the card, or one on the short way from it to the text's colour (`brand_ink`, where the
            // colour does not stand out against the tile).
            let of_the_card = |drawn: Hsla| stops.iter().any(|stop| (0..=10).any(|step| mix(*stop, text, step as f32 * 0.1) == drawn));
            for look in LOOKS {
                let paint = painted(look, ink, theme);
                let who = format!("{name}: {} in {look:?}", spec.key);
                match (look, ink) {
                    (AgentIcons::Plain, _) | (_, MarkInk::Mono) => {
                        assert_eq!((paint.plate, paint.shaded, paint.on), (quiet, false, theme.text), "{who}: the quiet tile and the text");
                    }
                    (AgentIcons::Brand, _) => {
                        assert!(of_the_card(paint.on), "{who}: {:?} is not the card's colour", paint.on);
                        assert!(stops.iter().any(|stop| mix(quiet, *stop, 0.22) == paint.plate), "{who}: the plate is the quiet tile with a touch of the card's colour");
                    }
                    (AgentIcons::Colour, _) => {
                        assert!(stops.contains(&paint.plate) && paint.shaded, "{who}: the filled disc is the card's colour");
                        assert_eq!(paint.on, on_tint(paint.plate), "{who}");
                    }
                }
            }
        }
    }
}

#[test]
fn a_mark_with_no_colour_of_its_own_is_the_quiet_tile_with_the_text_on_it_in_every_look_and_theme() {
    for (name, theme) in themes() {
        let quiet = quiet_tile(theme);
        for look in LOOKS {
            let paint = painted(look, MarkInk::Mono, theme);
            assert_eq!((paint.plate, paint.shaded, paint.on), (quiet, false, theme.text), "{name} {look:?}");
        }
        assert!(contrast(theme.text, quiet) >= 4.5, "{name}: it reads on the tile ({})", contrast(theme.text, quiet));
    }
    // White on the dark theme and black on the light one: the one version of a black and white original that reads on both, with no
    // colour invented for it.
    let (dark, light) = (dark(), light());
    assert!(luminance(painted(AgentIcons::Brand, MarkInk::Mono, dark).on) > luminance(quiet_tile(dark)));
    assert!(luminance(painted(AgentIcons::Brand, MarkInk::Mono, light).on) < luminance(quiet_tile(light)));
}

#[test]
fn an_original_colour_is_drawn_as_it_is_where_it_reads_and_is_moved_towards_the_text_only_where_it_does_not() {
    let claude = MarkInk::Solid(0xD77757);
    let own: Hsla = gpui_kit::rgb(0xD77757).into();
    // On the dark theme Claude's orange stands out against the quiet tile (3.6 to 1), so it is drawn as it is, on the tile with a touch of it.
    let on_dark = painted(AgentIcons::Brand, claude, dark());
    assert_eq!(on_dark.on.to_rgb(), own.to_rgb());
    assert_eq!(on_dark.plate, mix(quiet_tile(dark()), own, 0.22));
    // On the light theme it does not (2.6 to 1): it is moved towards the text in small steps until it does, and is still orange in kind.
    let on_light = painted(AgentIcons::Brand, claude, light());
    assert!(luminance(on_light.on) < luminance(own));
    assert!(contrast(on_light.on, quiet_tile(light())) >= 3.0);
    assert!(on_light.on.to_rgb().r > on_light.on.to_rgb().b, "still orange in kind");
    // The filled look is the original colour itself, with white or dark on it, whichever reads.
    let filled = painted(AgentIcons::Colour, claude, light());
    assert_eq!((filled.plate, filled.shaded, filled.on), (own, true, on_tint(own)));
}

#[test]
fn one_function_paints_every_mark_of_an_agent() {
    // An agent's colour is put on a plate by `widgets::ink_on` and by nothing else: the call of `brand_ink` is there once, and the tab, the
    // rail, the Thread, the settings and the cards all draw their marks through `widgets::brand_tile`. Before this there were three
    // painters (the tile, the older disc and the rail's own), each with its own rule for the colour.
    let found: Vec<String> = crate::look_rules::programs()
        .into_iter()
        .flat_map(|(file, text)| text.lines().filter(|line| line.contains("brand_ink(")).map(|line| format!("{file}: {}", line.trim())).collect::<Vec<_>>())
        .collect();
    assert_eq!(found.len(), 2, "the definition of `brand_ink` and its one call in `ink_on`: {found:#?}");
    assert!(found.iter().all(|line| line.starts_with("src/widgets.rs")), "{found:#?}");
    assert!(found.iter().any(|line| line.contains("fn brand_ink(")) && found.iter().any(|line| line.contains("Some(colour) => brand_ink(")), "{found:#?}");
}
