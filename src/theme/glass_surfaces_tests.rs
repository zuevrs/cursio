//! The surfaces of the new Glass (`build119`, t2): Classic wears none of its fills; Glass gives the sidebar, the panels and the wells the alphas of
//! `glass_style.rs`; the pane, the strip and the ground keep the numbers the first Glass had; and the words and the lines of the controls read on
//! every one of those surfaces over the two worst desktops, a white one and a black one.

use super::*;
use crate::design::{self, Tone};
use crate::glass_style::{GLASS_DARK, GLASS_LIGHT, Strength};

fn rgb_of(colour: Hsla) -> (u32, u32, u32) {
    let rgb = colour.to_rgb();
    ((rgb.r * 255.0).round() as u32, (rgb.g * 255.0).round() as u32, (rgb.b * 255.0).round() as u32)
}

#[test]
fn classic_wears_no_glass_fill_and_the_solid_tones_it_always_had() {
    for scheme in schemes::all() {
        let theme = Theme::from_scheme(scheme);
        let name = scheme.name;
        assert!(!theme.glass, "{name}");
        assert_eq!(theme.glass_fills, GlassFills::none(), "{name}: Classic has no glass fill");
        assert_eq!(design::fill(&theme, Tone::Panel), theme.raised, "{name}: a panel is the pane's own colour, solid");
        assert_eq!(design::fill(&theme, Tone::Well), theme.sunken, "{name}: a well is the sunken tone, solid");
        assert_eq!(design::edge(&theme, Tone::Well), design::edge_on(&theme, theme.sunken), "{name}: a well's edge is the 7 per cent line");
        if theme.appearance == Appearance::Dark {
            assert_eq!(theme.off_track(), theme.sunken, "{name}: the dark off track is the well");
        }
    }
}

#[test]
fn the_glass_fills_are_the_schemes_own_tones_with_the_alpha_of_the_table_at_each_strength() {
    for scheme in schemes::all() {
        let plain = Theme::from_scheme(scheme);
        let dark = plain.appearance == Appearance::Dark;
        for strength in [Strength::Calm, Strength::Clear] {
            let glass = plain.glassy_with(strength);
            let alphas = strength.alphas(dark);
            let name = format!("{} ({strength:?})", scheme.name);
            assert!(glass.glass, "{name}");
            for (what, fill, tone, alpha) in [
                ("the sidebar", glass.glass_fills.side, plain.sidebar, alphas.side),
                ("a panel", glass.glass_fills.panel, plain.raised, alphas.panel),
                ("a well", glass.glass_fills.well, plain.sunken, alphas.well),
            ] {
                assert_eq!(rgb_of(fill), rgb_of(tone), "{name}: {what} is the scheme's own tone");
                assert!((fill.a - alpha).abs() < 1e-6, "{name}: {what} keeps {alpha} of itself, has {}", fill.a);
            }
            assert!((glass.card.a - alphas.pane).abs() < 1e-6 && glass.bar == glass.card && (glass.ground.a - alphas.pane).abs() < 1e-6, "{name}: the pane, the strip and the ground");
            // Every other token keeps its colour: the glass moves a word or a mark only to read on the surfaces.
            assert_eq!(glass.raised, plain.raised, "{name}: the raised tone itself stays solid (a terminal's ground is it)");
            assert_eq!(glass.sunken, plain.sunken, "{name}: the sunken tone itself stays solid");
            assert_eq!(glass.overlay, plain.overlay, "{name}: what floats is solid");
        }
    }
}

#[test]
fn the_calm_pane_the_strip_and_the_ground_are_what_the_first_glass_had() {
    for scheme in schemes::all() {
        let plain = Theme::from_scheme(scheme);
        let glass = plain.glassy_with(Strength::Calm);
        let wanted = if plain.appearance == Appearance::Dark { GLASS_DARK } else { GLASS_LIGHT };
        let name = scheme.name;
        assert_eq!(glass.card, Hsla { a: wanted, ..plain.card }, "{name}: the pane");
        assert_eq!(glass.bar, glass.card, "{name}: the strip is the pane's colour");
        assert_eq!(glass.ground, Hsla { a: wanted, ..plain.ground }, "{name}: the ground");
    }
}

#[test]
fn a_well_or_a_panel_is_see_through_where_design_fills_it_and_what_floats_is_not() {
    for scheme in schemes::all() {
        let glass = Theme::from_scheme(scheme).glassy_with(Strength::Calm);
        let name = scheme.name;
        assert_eq!(design::fill(&glass, Tone::Panel), glass.glass_fills.panel, "{name}");
        assert_eq!(design::fill(&glass, Tone::Well), glass.glass_fills.well, "{name}");
        assert_eq!(design::fill(&glass, Tone::Raised), glass.raised, "{name}: the raised tone stays solid, as it was");
        assert_eq!(design::fill(&glass, Tone::Sunken), glass.sunken, "{name}: the sunken tone stays solid, as it was");
        assert_eq!(design::fill(&glass, Tone::Floating), glass.overlay, "{name}");
        // Mended for his A1085c: this said a well's edge on the glass was its rim (3 : 1 over the worst desktop); the rim is gone and a well has the edge of the design on its own fill.
        assert_eq!(design::edge(&glass, Tone::Well), design::edge_on(&glass, design::fill(&glass, Tone::Well)), "{name}: a well's edge is the edge of the design on its own fill");
        // A hovered panel is still a panel the desktop shows through, and the state of the ground is a solid pill.
        assert!(design::hover(&glass, Tone::Panel).a < 1.0 && design::selected(&glass, Tone::Well).a < 1.0, "{name}");
        assert_eq!(design::hover(&glass, Tone::Ground).a, 1.0, "{name}");
    }
}

#[test]
fn the_words_read_on_every_surface_of_the_calm_glass_over_both_desktops() {
    for scheme in schemes::all() {
        let glass = Theme::from_scheme(scheme).glassy_with(Strength::Calm);
        let name = scheme.name;
        for (desktop_name, desktop) in [("white", white()), ("black", black())] {
            for (n, surface) in glass.glass_surfaces(desktop).into_iter().enumerate() {
                let reads = |colour: Hsla| contrast(over(colour, surface), surface);
                assert!(reads(glass.text) >= 4.5, "{name}: text on surface {n} over {desktop_name}: {:.2}", reads(glass.text));
                // Mended to the new fact (b2898, the owner's A1024, W1): over the worst two desktops the quiet words keep a mark's 3 to 1; their own floors are read over a typical desktop, below.
                assert!(reads(glass.text_dim) >= QUIET_WORST_LEAST - 0.01, "{name}: dim words on surface {n} over {desktop_name}: {:.2}", reads(glass.text_dim));
                assert!(reads(glass.text_faint) >= QUIET_WORST_LEAST - 0.01, "{name}: faint words on surface {n} over {desktop_name}: {:.2}", reads(glass.text_faint));
            }
        }
        for (n, surface) in glass.glass_surfaces(glass.held_desktop(typical_desktop())).into_iter().enumerate() {
            let reads = |colour: Hsla| contrast(over(colour, surface), surface);
            assert!(reads(glass.text_dim) >= 4.5, "{name}: dim words on surface {n} over a typical desktop: {:.2}", reads(glass.text_dim));
            assert!(reads(glass.text_faint) >= FAINT_LEAST - 0.01, "{name}: faint words on surface {n} over a typical desktop: {:.2}", reads(glass.text_faint));
        }
    }
}
