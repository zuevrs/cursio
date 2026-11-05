//! How a mark is painted from the card: that a tile reads the card and nothing else for an agent that has one, that one function paints
//! every mark, and what the plate is where the original has no colour or does not read on the tinted tile.

use super::*;
use crate::theme::{Appearance, Theme, contrast, luminance, mix, schemes};
use crate::vendors::{self, MarkInk};
use crate::widgets::{Face, GLYPH_BANDS, READS, Tint, on_tint, original_bands, painted, painted_quiet, painted_tinted, quiet_tile};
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
                        assert!(
                            paint.plate == quiet || stops.iter().any(|stop| mix(quiet, *stop, 0.22) == paint.plate),
                            "{who}: the plate is the quiet tile, or the quiet tile with a touch of the card's colour and of nobody else's"
                        );
                    }
                    (AgentIcons::Colour, _) => {
                        assert!(stops.contains(&paint.plate) && paint.shaded, "{who}: the filled disc is the card's colour");
                        assert_eq!(paint.on, on_tint(paint.plate), "{who}");
                    }
                    // `LOOKS` holds the three looks that draw a plate. The raised tile (`build147`) has a card and not a plate: what it draws for every card of
                    // every vendor is `widgets::tile_look_tests`.
                    (AgentIcons::Tile, _) => unreachable!("{who}: the raised tile is not one of the looks of this table"),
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
    // On the dark theme Claude's orange stands out against the quiet tile (3.8 to 1), so it is drawn as it is, on the tile with a touch of it.
    let on_dark = painted(AgentIcons::Brand, claude, dark());
    assert_eq!(on_dark.on.to_rgb(), own.to_rgb());
    assert_eq!(on_dark.plate, mix(quiet_tile(dark()), own, 0.22));
    // On the light theme it does not (2.6 to 1): the plate stays the quiet tile, and the orange is moved towards the text in small steps
    // until it is seen on that, and is still orange in kind.
    let on_light = painted(AgentIcons::Brand, claude, light());
    assert_eq!(on_light.plate, quiet_tile(light()));
    assert!(luminance(on_light.on) < luminance(own));
    assert!(contrast(on_light.on, on_light.plate) >= READS);
    assert!(on_light.on.to_rgb().r > on_light.on.to_rgb().b, "still orange in kind");
    // The filled look is the original colour itself, with white or dark on it, whichever reads.
    let filled = painted(AgentIcons::Colour, claude, light());
    assert_eq!((filled.plate, filled.shaded, filled.on), (own, true, on_tint(own)));

    // DeepSeek's blue (`dsh`, #4D6BFE): check which plate `painted` gives it in Dark and Light by the 3 to 1 rule.
    let dsh = vendors::dsh::SPEC.mark.ink;
    let dsh_own: Hsla = gpui_kit::rgb(0x4D6BFE).into();
    let dsh_light = painted(AgentIcons::Brand, dsh, light());
    assert_eq!(dsh_light.on.to_rgb(), dsh_own.to_rgb(), "on the light theme #4D6BFE reads on the quiet tile as it is");
    assert_eq!(dsh_light.plate, mix(quiet_tile(light()), dsh_own, 0.22), "so it gets the tinted plate on the light theme");
    let dsh_dark = painted(AgentIcons::Brand, dsh, dark());
    assert!(contrast(dsh_dark.on, quiet_tile(dark())) >= READS, "reads on the dark quiet tile");
    if contrast(dsh_own, quiet_tile(dark())) >= READS {
        assert_eq!(dsh_dark.plate, mix(quiet_tile(dark()), dsh_own, 0.22));
    } else {
        assert_eq!(dsh_dark.plate, quiet_tile(dark()));
    }
}

#[test]
fn one_function_paints_every_mark_of_an_agent() {
    // An agent's colour is put on a plate by `widgets::read_on` and by nothing else: the call of `brand_ink` is there once, and the tab, the
    // rail, the Thread, the settings and the cards all draw their marks through `widgets::brand_tile`. Before this there were three
    // painters (the tile, the older disc and the rail's own), each with its own rule for the colour.
    let found: Vec<String> = crate::look_rules::programs()
        .into_iter()
        .flat_map(|(file, text)| text.lines().filter(|line| line.contains("brand_ink(")).map(|line| format!("{file}: {}", line.trim())).collect::<Vec<_>>())
        .collect();
    assert_eq!(found.len(), 2, "the definition of `brand_ink` and its one call in `read_on`: {found:#?}");
    assert!(found.iter().all(|line| line.starts_with("src/widgets.rs")), "{found:#?}");
    assert!(found.iter().any(|line| line.contains("fn brand_ink(")) && found.iter().any(|line| line.contains("brand_ink(colour, plate, theme.text)")), "{found:#?}");
}

/// Whether two colours are the same one, as far as going to a number and back can tell.
fn near(a: Hsla, b: Hsla) -> bool {
    let (a, b) = (a.to_rgb(), b.to_rgb());
    (a.r - b.r).abs() < 1e-3 && (a.g - b.g).abs() < 1e-3 && (a.b - b.b).abs() < 1e-3
}

#[test]
fn a_plate_is_tinted_only_where_every_colour_of_the_original_is_seen_on_the_quiet_tile_as_it_is() {
    let (mut tinted, mut quiet_ones, mut least) = (0, 0, f32::MAX);
    for (name, theme) in themes() {
        let quiet = quiet_tile(theme);
        let mut inks: Vec<(String, MarkInk)> = TINTS.iter().map(|(colour, rgb)| (colour.to_string(), MarkInk::Solid(*rgb))).collect();
        inks.extend(vendors::all().iter().map(|id| (id.spec().key.to_string(), id.spec().mark.ink)));
        for (who, ink) in inks {
            let paint = painted(AgentIcons::Brand, ink, theme);
            let who = format!("{name}: {who}");
            let drawn: Vec<Hsla> = paint.bands.map_or_else(|| vec![paint.on], |bands| bands.to_vec());
            // Whatever the plate is, the picture is seen on the quiet tile, which every look measures it against: the original colour is
            // moved towards the text only as far as that takes.
            for colour in &drawn {
                assert!(contrast(*colour, quiet) >= READS, "{who}: {colour:?} is not seen on the quiet tile ({})", contrast(*colour, quiet));
            }
            if paint.plate == quiet {
                quiet_ones += 1;
                continue;
            }
            // A plate with the colour in it is only for an original that needed no moving to be seen: it is drawn as it is, and is still
            // seen on the plate that has its colour in it.
            tinted += 1;
            for (colour, original) in drawn.iter().zip(original_bands(ink).map_or_else(|| vec![paint.on], |bands| bands.to_vec())) {
                assert!(near(*colour, original), "{who}: a colour that is on a tinted plate is the original's");
                least = least.min(contrast(*colour, paint.plate));
            }
        }
    }
    assert!(tinted > 0 && quiet_ones > 0, "the rule is used both ways in the themes there are: {tinted} tinted, {quiet_ones} quiet");
    assert!(least >= 2.0, "the touch of colour in a plate costs a picture some of its contrast, never most of it: {least} to 1 at the least");
}

#[test]
fn the_other_way_to_plate_a_mark_is_the_quiet_tile_with_the_original_on_it() {
    for (name, theme) in themes() {
        let quiet = quiet_tile(theme);
        for &id in vendors::all() {
            let spec = id.spec();
            let paint = painted_quiet(spec.mark.ink, theme);
            assert_eq!((paint.plate, paint.shaded), (quiet, false), "{name}: {}", spec.key);
            for colour in paint.bands.map_or_else(|| vec![paint.on], |bands| bands.to_vec()) {
                assert!(contrast(colour, quiet) >= READS, "{name}: {}: {colour:?} on the quiet tile", spec.key);
            }
        }
    }
}

#[test]
fn the_third_way_to_plate_a_mark_has_the_colour_of_the_original_in_the_plate_whether_or_not_it_is_seen_there() {
    for (name, theme) in themes() {
        let quiet = quiet_tile(theme);
        for &id in vendors::all() {
            let spec = id.spec();
            let (tinted, on_quiet) = (painted_tinted(spec.mark.ink, theme), painted_quiet(spec.mark.ink, theme));
            // The picture is the one the quiet tile has: moved only as far as the quiet tile needs, never for the plate.
            assert_eq!((tinted.on, tinted.bands), (on_quiet.on, on_quiet.bands), "{name}: {}", spec.key);
            // The plate has the colour the original is told by (the middle one of a gradient), and a mark with none has none to give.
            let stops = stops_of(spec.mark.ink);
            match stops.get(stops.len() / 2) {
                Some(colour) => assert!(near(tinted.plate, mix(quiet, *colour, 0.22)), "{name}: {} has its colour in the plate", spec.key),
                None => assert_eq!(tinted.plate, quiet, "{name}: {} has no colour to put in a plate", spec.key),
            }
        }
    }
}

#[test]
fn an_original_that_is_a_gradient_is_painted_in_bands_from_its_top_stop_to_its_bottom_one_in_the_brand_look_only() {
    let codex = vendors::codex::SPEC.mark.ink;
    let MarkInk::Gradient(stops) = codex else { panic!("Codex's original is a gradient: {codex:?}") };
    for (name, theme) in themes() {
        for look in [AgentIcons::Plain, AgentIcons::Colour] {
            assert_eq!(painted(look, codex, theme).bands, None, "{name}: {look:?} draws it in one colour");
        }
        for ink in [MarkInk::Mono, MarkInk::Solid(0xD77757)] {
            assert_eq!(painted(AgentIcons::Brand, ink, theme).bands, None, "{name}: {ink:?} is one colour");
        }
        assert_eq!(painted(AgentIcons::Brand, codex, theme).bands.map(|bands| bands.len()), Some(GLYPH_BANDS), "{name}");
    }
    // What the original has at each band: the stops spread evenly from the top, each band the colour at its middle.
    let rgb = |colour: Hsla| {
        let colour = colour.to_rgb();
        [colour.r, colour.g, colour.b]
    };
    let original = original_bands(codex).expect("bands");
    let (top, middle, bottom) = (rgb(gpui_kit::rgb(stops[0]).into()), rgb(gpui_kit::rgb(stops[1]).into()), rgb(gpui_kit::rgb(stops[2]).into()));
    let farther = |from: [f32; 3], colour: Hsla| rgb(colour).iter().zip(from).map(|(a, b)| (a - b).abs()).sum::<f32>();
    assert!(farther(top, original[0]) < farther(top, original[GLYPH_BANDS - 1]), "the first band is nearer the top stop than the last is");
    assert!(farther(bottom, original[GLYPH_BANDS - 1]) < farther(bottom, original[0]), "the last band is nearer the bottom stop than the first is");
    assert!(farther(middle, original[GLYPH_BANDS / 2]) < farther(middle, original[0]), "the middle of it is the middle stop's");
    // A solid original is one colour all the way, and an original with none has no bands to paint.
    let solid = original_bands(MarkInk::Solid(0xD77757)).expect("bands");
    assert!(solid.iter().all(|band| band.to_rgb() == solid[0].to_rgb()));
    assert_eq!(original_bands(MarkInk::Mono), None);
    // On the dark theme the picture goes from the light of the top stop to a deeper colour at the bottom, as the original does.
    let bands = painted(AgentIcons::Brand, codex, dark()).bands.expect("bands");
    assert!(luminance(bands[0]) > luminance(bands[GLYPH_BANDS - 1]), "light at the top, deeper at the bottom");
}
