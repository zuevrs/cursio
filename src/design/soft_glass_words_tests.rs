//! What a surface that carries words over other programs' windows is filled with (`soft_glass_for_words`): on a light look one solid grey that is not louder than paper, with the tab's
//! hairline, and that every word of the look reads on, the words of a state among them; on a dark look the floating fill and ring as they were. These are facts about every look of the
//! catalogue as it is worn (Classic and Glass), not about how the grey looks: no number of its shade is held here.

use super::soft_glass::{SoftGlass, soft_glass_for_words_in, soft_glass_in};
use super::*;
use gpui_kit::Fill;

/// Every look of one family as a window wears it: Classic, and the Glass that the platform gives it.
fn worn(appearance: Appearance) -> Vec<(String, Theme)> {
    schemes::all()
        .iter()
        .map(|scheme| (scheme, Theme::from_scheme(scheme)))
        .filter(|(_, theme)| theme.appearance == appearance)
        .flat_map(|(scheme, theme)| [(scheme.name.to_string(), theme), (format!("{} (glass)", scheme.name), theme.glassy())])
        .collect()
}

#[test]
fn on_every_light_look_a_surface_of_words_is_never_louder_than_paper_and_has_the_hairline_of_the_tab() {
    let looks = worn(Appearance::Light);
    assert!(!looks.is_empty(), "the catalogue has light looks");
    for (name, theme) in looks {
        let paper = fill(&theme, Tone::Floating);
        let SoftGlass { fill: grey, line, halo } = soft_glass_for_words_in(&theme, false);
        assert_eq!(grey.a, 1.0, "{name}: nothing behind the window shows in a surface of words");
        assert!(luminance(grey) <= luminance(paper), "{name}: the surface is never whiter than the paper of a pill");
        assert_eq!(line, soft_glass_in(&theme, true, false).line, "{name}: it has the hairline of the tab, one glass");
        assert_eq!(halo, None, "{name}: nothing on it stands in a halo of its own");
    }
    // Where the words have the room, as the two looks that Cursio is made in do, it is a grey and not white.
    for theme in [Theme::new(Appearance::Light), Theme::new(Appearance::Light).glassy()] {
        let grey = soft_glass_for_words_in(&theme, false).fill;
        assert!(luminance(grey) < luminance(fill(&theme, Tone::Floating)) && !is_white(grey), "Cursio's own light look is given a grey, not white");
    }
}

#[test]
fn every_word_of_a_light_look_reads_on_its_surface_of_words() {
    for (name, theme) in worn(Appearance::Light) {
        for firm in [false, true] {
            let grey = soft_glass_for_words_in(&theme, firm).fill;
            assert!(theme.words_read_on(grey), "{name}: a word of the look is lost on the surface of words (firm {firm})");
            // The words that say a state are made to be read at 4.5 to 1 wherever they stand: the grey is no reason for them not to be.
            for (what, word) in [("danger", theme.danger), ("warn", theme.warn), ("ok", theme.ok)] {
                assert!(contrast(over(word, grey), grey) >= 4.5, "{name}: the {what} of a state is lost on the surface of words (firm {firm})");
            }
        }
    }
}

#[test]
fn where_the_person_asks_for_contrast_the_hairline_is_the_firm_one_of_the_tab() {
    for (name, theme) in worn(Appearance::Light) {
        let (soft, firm) = (soft_glass_for_words_in(&theme, false), soft_glass_for_words_in(&theme, true));
        assert_eq!(firm.line, soft_glass_in(&theme, true, true).line, "{name}: the firm hairline is the tab's");
        assert_ne!(firm.line, soft.line, "{name}: and it is firmer than the soft one");
        assert_eq!(firm.fill, soft.fill, "{name}: the grey is the same");
    }
}

#[test]
fn a_dark_look_keeps_its_floating_fill_and_its_ring_for_words() {
    let looks = worn(Appearance::Dark);
    assert!(!looks.is_empty(), "the catalogue has dark looks");
    for (name, theme) in looks {
        for firm in [false, true] {
            let glass = soft_glass_for_words_in(&theme, firm);
            assert_eq!(glass, SoftGlass { fill: fill(&theme, Tone::Floating), line: None, halo: None }, "{name}: a dark look's surface of words is its floating fill, as it was");
        }
        let glass = soft_glass_for_words_in(&theme, false);
        assert_eq!(glass.ring(&theme), edge(&theme, Tone::Floating), "{name}: and the box keeps the ring that what floats has always had");
    }
}

#[test]
fn the_frame_of_the_quick_entry_is_the_surface_of_words_on_a_light_look_and_elevated_on_a_dark_one() {
    for (name, theme) in worn(Appearance::Light) {
        let glass = soft_glass::soft_glass_for_words(&theme);
        let mut frame = div().elevated_over_apps(&theme, CARD);
        assert_eq!(frame.style().background, Some(Fill::from(glass.fill)), "{name}: the frame is filled with the surface of words");
        let ring = frame.style().box_shadow.as_ref().and_then(|shadows| shadows.last()).map(|shadow| shadow.color);
        assert_eq!(ring, glass.line, "{name}: and edged with the hairline of that glass");
    }
    for (name, theme) in worn(Appearance::Dark) {
        let (mut over_apps, mut elevated) = (div().elevated_over_apps(&theme, CARD), div().elevated(&theme, CARD));
        assert_eq!(over_apps.style().background, elevated.style().background, "{name}: a dark look's frame keeps its fill");
        assert_eq!(over_apps.style().box_shadow, elevated.style().box_shadow, "{name}: and its shadow and its ring");
    }
}

#[test]
fn the_bubble_of_a_tip_is_the_surface_of_words_on_a_light_look_and_floating_on_a_dark_one() {
    for (name, theme) in worn(Appearance::Light) {
        let glass = soft_glass::soft_glass_for_words(&theme);
        let mut bubble = div().floating_over_apps(&theme);
        assert_eq!(bubble.style().background, Some(Fill::from(glass.fill)), "{name}: the bubble is filled with the surface of words");
        let ring = bubble.style().box_shadow.as_ref().and_then(|shadows| shadows.last()).map(|shadow| shadow.color);
        assert_eq!(ring, glass.line, "{name}: and edged with the hairline of that glass");
    }
    for (name, theme) in worn(Appearance::Dark) {
        let (mut over_apps, mut floating) = (div().floating_over_apps(&theme), div().tone(&theme, Tone::Floating).edge(&theme, Tone::Floating));
        assert_eq!(over_apps.style().background, floating.style().background, "{name}: a dark look's bubble keeps its fill");
        assert_eq!(over_apps.style().box_shadow, floating.style().box_shadow, "{name}: and its shadow and its ring");
    }
}

fn is_white(color: Hsla) -> bool {
    let rgb = color.to_rgb();
    rgb.r >= 0.999 && rgb.g >= 0.999 && rgb.b >= 0.999
}
