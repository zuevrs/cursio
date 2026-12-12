//! What the tab the rail rests as is filled with (`soft_glass`): on a light look a grey that is not white and that the window behind can show through, on a dark look the floating fill as it
//! was. These are facts about every look of the catalogue, not about how the grey looks: no number of its shade is held here.

use super::soft_glass::{SoftGlass, soft_glass_in};
use super::*;

fn looks_of(appearance: Appearance) -> Vec<(&'static str, Theme)> {
    schemes::all().iter().map(|scheme| (scheme.name, Theme::from_scheme(scheme))).filter(|(_, theme)| theme.appearance == appearance).collect()
}

fn is_white(color: Hsla) -> bool {
    let rgb = color.to_rgb();
    rgb.r >= 0.999 && rgb.g >= 0.999 && rgb.b >= 0.999
}

#[test]
fn on_every_light_look_the_tab_is_not_white_and_sees_through() {
    let looks = looks_of(Appearance::Light);
    assert!(!looks.is_empty(), "the catalogue has light looks");
    for (name, theme) in looks {
        let paper = fill(&theme, Tone::Floating);
        let SoftGlass { fill: seen, line, halo } = soft_glass_in(&theme, true, false);
        assert!(!is_white(seen), "{name}: the tab of a light look is not pure white");
        assert!(seen.a < 1.0, "{name}: the tab lets the window behind it show through");
        assert!(luminance(seen) < luminance(paper), "{name}: the tab is softer than the paper of a pill");
        assert!(line.is_some(), "{name}: a light look's tab has its hairline, or it is lost on a white page");
        assert_eq!(halo, Some(Hsla { a: 1.0, ..paper }), "{name}: a mark stands on the pill's own fill, solid");
    }
}

#[test]
fn where_the_window_cannot_see_through_or_the_person_asks_for_contrast_the_tab_is_one_solid_grey() {
    for (name, theme) in looks_of(Appearance::Light) {
        let paper = fill(&theme, Tone::Floating);
        // No window to see through (Windows, Reduce transparency), Increase contrast on a window that can, and both.
        for (see_through, firm) in [(false, false), (true, true), (false, true)] {
            let solid = soft_glass_in(&theme, see_through, firm).fill;
            assert_eq!(solid.a, 1.0, "{name}: nothing behind the window shows in a solid tab ({see_through}, {firm})");
            assert!(!is_white(solid) && luminance(solid) < luminance(paper), "{name}: and it is not white either ({see_through}, {firm})");
        }
    }
}

#[test]
fn a_dark_look_keeps_the_fill_it_had_and_gains_no_line_and_no_halo() {
    let looks = looks_of(Appearance::Dark);
    assert!(!looks.is_empty(), "the catalogue has dark looks");
    for (name, theme) in looks {
        for (see_through, firm) in [(true, false), (false, false), (true, true)] {
            let glass = soft_glass_in(&theme, see_through, firm);
            assert_eq!(glass, SoftGlass { fill: fill(&theme, Tone::Floating), line: None, halo: None }, "{name}: the tab of a dark look is its floating fill, as it was");
        }
    }
}

/// What a mark must read at over what it stands on: 3 to 1 (WCAG 1.4.11), the floor that `theme::contrast_tests` holds every status dot to over the pill.
const MARK: f32 = 3.0;

#[test]
fn the_dot_on_a_soft_tab_is_seen_at_the_floor_of_a_mark() {
    for (name, theme) in looks_of(Appearance::Light) {
        let halo = soft_glass_in(&theme, true, false).halo.expect("a light look has a halo");
        for (what, ink) in [("asks", theme.waiting), ("is done", theme.done), ("failed", theme.failed_mark())] {
            let read = contrast(over(ink, halo), halo);
            assert!(read >= MARK, "{name}: the dot of an agent that {what} reads {read:.2} to 1 on the tab's halo, under {MARK}");
        }
    }
}
