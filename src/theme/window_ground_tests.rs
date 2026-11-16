//! The ground of the window (`Theme::window_ground`, `fix314`): ONE colour under everything the window draws, the sidebar's tone, in both looks. The Glass lets the desktop through
//! it and Classic is solid, so the two differ in the alpha and never in the colour: a person who changes the style does not see the window change its tone, and the rim round a card
//! is the colour of the list in the one as in the other.

use super::*;

#[test]
fn the_window_is_laid_on_the_sidebars_tone_in_both_looks_solid_in_classic_and_see_through_in_the_glass() {
    for scheme in schemes::all() {
        let plain = Theme::from_scheme(scheme);
        let glass = plain.glassy();
        let (classic, glassy) = (plain.window_ground(), glass.window_ground());
        assert_eq!(classic, Hsla { a: 1.0, ..plain.sidebar }, "{}: Classic is the sidebar's tone, solid", scheme.name);
        assert_eq!(glassy, glass.glass_fills.side, "{}: the Glass is the sidebar's fill", scheme.name);
        assert_eq!((classic.h, classic.s, classic.l), (glassy.h, glassy.s, glassy.l), "{}: the two looks lay the same tone", scheme.name);
        assert!(glassy.a > 0.0 && glassy.a < 1.0, "{}: the desktop shows through the Glass's ground, which is {glassy:?}", scheme.name);
    }
}

#[test]
fn the_two_hand_made_looks_lay_the_same_ground_as_the_ones_made_from_a_scheme() {
    for appearance in [Appearance::Dark, Appearance::Light] {
        let theme = Theme::new(appearance);
        assert_eq!(theme.window_ground(), Hsla { a: 1.0, ..theme.sidebar }, "{appearance:?}: Classic is the sidebar's tone, solid");
        assert_eq!(theme.glassy().window_ground(), theme.glassy().glass_fills.side, "{appearance:?}: the Glass is the sidebar's fill");
    }
}

/// What a pane's card is painted with on the Glass (`Theme::card_on_ground`, `fix412`; his words of 2026-11-14: «у нас вроде хуже просвечивает чет у него и рекса»). The card lies on the window's ground,
/// so the ground and the card together hide what the table of the Glass says a pane hides (`Alphas::pane`), and not the two alphas multiplied (94.2 per cent in a dark look and 89.4 in a light one, where
/// the table says 82 and 72; with the numbers of fix412's day, 84 and 74 for a dark look, it was 95.8). The painted colour is the card's own, `card` keeps the table's number (the words are read against it), and the first surface of `glass_surfaces` is the pane as the screen
/// has it. In every scheme, at the Calm glass and at the Clear one.
#[test]
fn a_card_painted_on_the_ground_of_the_glass_hides_what_the_table_says_in_every_scheme_at_both_strengths() {
    use crate::glass_style::Strength;
    for scheme in schemes::all() {
        for strength in [Strength::Calm, Strength::Clear] {
            let glass = Theme::from_scheme(scheme).glassy_with(strength);
            let table = glass.card.a;
            let (ground, card) = (glass.window_ground(), glass.card_on_ground());
            let hidden = 1.0 - (1.0 - ground.a) * (1.0 - card.a);
            assert!((hidden - table).abs() < 1e-5, "{} at {strength:?}: a ground of {} and a card of {} hide {hidden} of the glass, the table says {table}", scheme.name, ground.a, card.a);
            assert!(card.a < table, "{} at {strength:?}: laid on the ground the card keeps less than the table's {table}, and has {}", scheme.name, card.a);
            assert_eq!((card.h, card.s, card.l), (glass.card.h, glass.card.s, glass.card.l), "{} at {strength:?}: the painted card is the card's own colour", scheme.name);
            for desktop in [white(), black()] {
                assert_eq!(glass.pane_over(desktop), over(card, over(ground, desktop)), "{} at {strength:?}: the pane is its card on the ground on the desktop", scheme.name);
                assert_eq!(glass.glass_surfaces(desktop)[0], glass.pane_over(desktop), "{} at {strength:?}: the first surface of the glass is the pane the screen draws", scheme.name);
            }
        }
    }
}

/// A card that lies on no see-through ground is painted as it is: Classic's ground is solid.
#[test]
fn a_card_that_lies_on_no_see_through_ground_is_painted_as_it_is_in_classic() {
    for scheme in schemes::all() {
        let classic = Theme::from_scheme(scheme);
        assert_eq!(classic.card_on_ground(), classic.card, "{}: Classic's card is the card", scheme.name);
    }
}

/// A dark look on the glass of macOS 26 is ONE tone from the list to the pane (build323, his A937a, «у нас стекло хуже чем у рекс», the fifth time after A707, A836, A865 and A912c). In his two pictures Rex's list is 48 50 52 and its
/// front pane 49 51 54, and ours was a list of 40 and a pane of 35: a card sunk into the window. A pane's tone over a desktop is its card laid on the ground, and the ground is the list's own tone over that desktop, so a card
/// that keeps more of itself than the list does is darker than the list wherever its colour is darker than the list is there (Cursio Dark's card, 19 of 255, is darker than its list over every desktop but a nearly black one). So what is asked
/// is that the card adds nothing to the ground: over a mid grey and over white (each under the tint that the system lays, which is what the hold reads, `held_desktop`) the pane is the list's tone, within 0 to 3 levels of it and
/// never darker, in every dark look. Pure arithmetic: no window and no picture (the offscreen build never wears the glass of macOS 26, `Platform::here`).
#[test]
fn a_dark_pane_on_the_glass_of_macos_26_is_one_tone_with_the_list_over_a_mid_grey_and_over_white_and_never_darker() {
    let (apart, read) = dark_panes_apart_from_their_list(crate::glass_style::Platform::MacTinted);
    assert!(apart.is_empty(), "{} of {read} panes are not one tone with their list:\n{}", apart.len(), apart.join("\n"));
    assert!(read >= 2 * 10, "the dark looks of the catalogue were read: {read}");
}

/// A colour as the three bytes that a screen shows of it.
fn levels(colour: Hsla) -> [i32; 3] {
    let rgb = colour.to_rgb();
    [rgb.r, rgb.g, rgb.b].map(|part| (part * 255.0).round() as i32)
}

/// The dark looks of the catalogue on one platform's glass, each over a mid grey and over white: the panes that are NOT within 0 to 3 levels of their list's tone and never darker than it, as
/// lines that say how, and how many panes were read. What the window's own layers lie on is the desktop under the system's tint (`held_desktop`; on Windows nothing is laid over it).
fn dark_panes_apart_from_their_list(platform: crate::glass_style::Platform) -> (Vec<String>, usize) {
    use crate::glass_style::Strength;
    let mid_grey = to_hsla(Rgb { r: 0x80, g: 0x80, b: 0x80 });
    let (mut apart, mut read) = (Vec::new(), 0);
    for scheme in schemes::all().iter().filter(|scheme| scheme.family == Appearance::Dark) {
        let glass = Theme::from_scheme(scheme).glassy_on(platform, Strength::Calm);
        for (name, desktop) in [("a mid grey", mid_grey), ("white", white())] {
            let behind = glass.held_desktop(desktop);
            let (list, pane) = (levels(over(glass.glass_fills.side, behind)), levels(glass.pane_over(behind)));
            let step = [0, 1, 2].map(|part| pane[part] - list[part]);
            if step.iter().any(|step| !(0..=3).contains(step)) {
                apart.push(format!("{} over {name}: the list is {list:?} and the pane {pane:?}, {step:?} from it", scheme.name));
            }
            read += 1;
        }
    }
    (apart, read)
}

/// A dark look on the glass of WINDOWS is ONE tone from the list to the pane as well (build324, his A937a, «и на виндоус наверное тоже»: the window of Windows is laid as Rex's is, on the same rule as build323's). The pane's
/// card adds nothing to the ground (it is painted with no colour), so over a mid grey and over white the pane is the list's tone, within 0 to 3 levels of it and never darker, in every dark look; the ground is laid once
/// at the window's root (it is the list's own fill) and the number the table keeps for the pane, `WIN_PANE_DARK`, is what `card` holds, which the words and the pills are read against (`Theme::card_on_ground`).
#[cfg(feature = "offscreen")]
#[test]
fn a_dark_pane_on_the_glass_of_windows_is_one_tone_with_the_list_over_a_mid_grey_and_over_white_and_never_darker() {
    use crate::glass_style::{Platform, Strength, WIN_PANE_DARK};
    let _windows = crate::caption::pretend_windows();
    let (apart, read) = dark_panes_apart_from_their_list(Platform::Windows);
    assert!(apart.is_empty(), "{} of {read} panes are not one tone with their list:\n{}", apart.len(), apart.join("\n"));
    assert!(read >= 2 * 10, "the dark looks of the catalogue were read: {read}");
    for scheme in schemes::all().iter().filter(|scheme| scheme.family == Appearance::Dark) {
        let glass = Theme::from_scheme(scheme).glassy_on(Platform::Windows, Strength::Calm);
        assert_eq!(glass.card_on_ground().a, 0.0, "{}: the card of a dark pane is painted with nothing: the ground is the pane", scheme.name);
        assert!((glass.card.a - WIN_PANE_DARK).abs() < 1e-5, "{}: `card` keeps the table's number, the words are read against it: {}", scheme.name, glass.card.a);
    }
}

/// What build323 does not touch: a light look on the glass of macOS 26 and a dark look on the older Mac's glass keep the card that the table says (`card_on_ground`, fix412), laid on the ground so that the two hide what the table of
/// the Glass says a pane hides. Only the pane of a dark look on the glass that the system tints is painted as the ground itself.
#[test]
fn a_light_look_and_the_older_macs_glass_keep_the_card_that_the_table_says() {
    use crate::glass_style::{Platform, Strength};
    for scheme in schemes::all() {
        let dark = scheme.family == Appearance::Dark;
        for platform in [Platform::Mac, Platform::MacTinted] {
            let glass = Theme::from_scheme(scheme).glassy_on(platform, Strength::Calm);
            if dark && platform == Platform::MacTinted {
                continue;
            }
            let (ground, card) = (glass.window_ground(), glass.card_on_ground());
            let hidden = 1.0 - (1.0 - ground.a) * (1.0 - card.a);
            assert!((hidden - glass.card.a).abs() < 1e-5 && card.a > 0.0, "{} on {platform:?}: a ground of {} and a card of {} hide {hidden}, the table says {}", scheme.name, ground.a, card.a, glass.card.a);
        }
    }
}

/// The light over the window's top edge (`Theme::window_rim`, fix414) is the Glass of a Mac's in the look it is in, and nothing else has it: Classic is solid and has no glass edge to catch light.
#[test]
fn the_rim_of_light_is_worn_by_the_glass_of_a_mac_in_the_look_it_is_in_and_by_classic_not_at_all() {
    use crate::glass_style::Rim;
    for scheme in schemes::all() {
        let plain = Theme::from_scheme(scheme);
        let dark = scheme.family == Appearance::Dark;
        assert_eq!(plain.window_rim(), None, "{}: Classic has no rim", scheme.name);
        assert_eq!(plain.glassy().window_rim(), Some(Rim::of(dark)), "{}: the Glass of a Mac has the rim of its look", scheme.name);
    }
    for appearance in [Appearance::Dark, Appearance::Light] {
        let theme = Theme::new(appearance);
        assert_eq!(theme.window_rim(), None, "{appearance:?}: Classic has no rim");
        assert_eq!(theme.glassy().window_rim(), Some(Rim::of(appearance == Appearance::Dark)), "{appearance:?}: the Glass has the rim of its look");
    }
}

/// A window of Windows has the system's own edge, so even its Glass has no rim of ours.
#[cfg(feature = "offscreen")]
#[test]
fn a_window_of_windows_has_no_rim_in_the_glass_because_the_system_has_its_own_edge() {
    use crate::glass_style::{Platform, Strength};
    let _windows = crate::caption::pretend_windows();
    for scheme in schemes::all() {
        let glass = Theme::from_scheme(scheme).glassy_on(Platform::Windows, Strength::Calm);
        assert!(glass.glass, "{}: the window wears the glass", scheme.name);
        assert_eq!(glass.window_rim(), None, "{}: on Windows the system draws the edge", scheme.name);
    }
}

/// A window of Windows lays the ground under its cards as a Mac's does (build324, his A937a, «и на виндоус наверное тоже»; before it the window laid none and each card was painted as the Windows table had it). The ground is the
/// list's tone, laid once at the window's root over the acrylic; the card of a light look is painted on it so that the two hide what the table of the Windows glass says a pane hides, and the card of a dark look is painted
/// with nothing, so its pane is the ground itself (the rule of the test below).
/// Mended to the new fact over the line (rule 8): this test asked for a card painted as it is and a pane that was its card on the desktop.
#[cfg(feature = "offscreen")]
#[test]
fn a_window_of_windows_lays_the_ground_under_its_cards_and_keeps_the_card_that_the_table_says_in_a_light_look() {
    use crate::glass_style::{Platform, Strength};
    let _windows = crate::caption::pretend_windows();
    for scheme in schemes::all() {
        let glass = Theme::from_scheme(scheme).glassy_on(Platform::Windows, Strength::Calm);
        assert!(glass.glass, "{}: the window wears the glass", scheme.name);
        let (ground, card) = (glass.window_ground(), glass.card_on_ground());
        assert_eq!(ground, glass.glass_fills.side, "{}: the ground is the list's fill", scheme.name);
        if scheme.family == Appearance::Dark {
            for desktop in [white(), black()] {
                assert_eq!(levels(glass.pane_over(desktop)), levels(over(ground, desktop)), "{}: the pane of a dark look is the ground on the desktop", scheme.name);
            }
        } else {
            let hidden = 1.0 - (1.0 - ground.a) * (1.0 - card.a);
            assert!((hidden - glass.card.a).abs() < 1e-5 && card.a > 0.0, "{}: a ground of {} and a card of {} hide {hidden}, the table says {}", scheme.name, ground.a, card.a, glass.card.a);
        }
    }
}

/// Run it with `-- --nocapture`: one row for each look at the Calm glass, on the glass of a Mac before macOS 26 and on the one the system tints itself (build298; the words and the rest are read on the desktops
/// that each of them has, `Theme::held_desktop`). What the table says a pane keeps, the alpha its card is painted with on the ground, how much of the desktop shows through the pane (`shows`) and how much of it reaches
/// the eye through the system's tint as well (`desk`: Rex's window shows 24.5 per cent in a pane), how the words read on the window's ground (the sidebar's fill, `ground`), and how the words, the track of an off switch and the
/// ink of a button of the frame at rest read on the pane the screen draws (the card on the ground) and on the old reading of it (the card over the bare desktop), each on the worse of the two desktops. The track and the
/// ink at rest are still held to the old reading, so a number under 3 in the new column is what that costs.
#[test]
fn the_table_of_the_pane_for_the_report() {
    use crate::glass_style::{Platform, Strength};
    println!(
        "{:<30} {:<10} {:>5} {:>6} {:>6} {:>6}   {:>8} {:>8} {:>8}   {:>9} {:>9}   {:>8} {:>8}",
        "look", "glass", "table", "paint", "shows", "desk", "text new", "ground", "text old", "track new", "track old", "rest new", "rest old"
    );
    for (platform, scheme) in [Platform::Mac, Platform::MacTinted].into_iter().flat_map(|platform| schemes::all().iter().map(move |scheme| (platform, scheme))) {
        let glass = Theme::from_scheme(scheme).glassy_on(platform, Strength::Calm);
        let (mut text, mut track, mut rest) = ([f32::MAX; 2], [f32::MAX; 2], [f32::MAX; 2]);
        // The words on the window's ground (the sidebar's fill over the desktop), on the worse of the two desktops (fix414: the one floor that stopped the sidebar of a dark look at 68).
        let mut ground = f32::MAX;
        for desktop in [white(), black()] {
            let desktop = glass.held_desktop(desktop);
            ground = ground.min(contrast(glass.text, over(glass.window_ground(), desktop)));
            for (at, pane) in [glass.pane_over(desktop), over(glass.card, desktop)].into_iter().enumerate() {
                text[at] = text[at].min(contrast(glass.text, pane));
                track[at] = track[at].min(contrast(glass.off_track(), pane));
                rest[at] = rest[at].min(contrast(over(glass.chrome_rest, pane), pane));
            }
        }
        let paint = glass.card_on_ground().a;
        let hidden = 1.0 - (1.0 - glass.window_ground().a) * (1.0 - paint);
        let through = if glass.tint_counted && glass.appearance == Appearance::Dark { 1.0 - glass.tint[3] } else { 1.0 };
        println!(
            "{:<30} {:<10} {:>5.2} {:>6.3} {:>5.1}% {:>5.1}%   {:>8.2} {:>8.2} {:>8.2}   {:>9.2} {:>9.2}   {:>8.2} {:>8.2}",
            scheme.name,
            format!("{platform:?}"),
            glass.card.a,
            paint,
            (1.0 - hidden) * 100.0,
            (1.0 - hidden) * through * 100.0,
            text[0],
            ground,
            text[1],
            track[0],
            track[1],
            rest[0],
            rest[1]
        );
    }
}
