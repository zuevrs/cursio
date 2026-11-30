//! The look on Windows (`build213`): the Glass on the blur of the system's acrylic, and the Classic look on Mica, read as the Glass of the Mac is (`glass_contrast_tests`).
//!
//! The acrylic is any desktop at all, so the Glass is read over the worst two, a white one and a black one, as on the Mac; Mica is a grey that the system makes and the look
//! does not choose, so the Classic look is read on both ends of it (`Theme::mica_surfaces`). In both, every word, mark and ring of every scheme of the catalogue is asked what it
//! is asked everywhere else: 4.5 to 1 for words (7 on the card of a pane), 3 to 1 for a dot and for the ring of the keyboard.

use super::*;
use crate::glass_style::{self, Platform, Strength};

/// A hair under the number, as the rounding of the sRGB bytes allows.
const SLACK: f32 = 0.01;

fn grey(level: u8) -> Hsla {
    to_hsla(Rgb { r: level, g: level, b: level })
}

#[test]
fn the_glass_of_windows_reads_on_every_surface_over_both_desktops_in_every_scheme() {
    // A window of Windows is laid as Rex's is since build324: the ground under its cards, and the pane of a dark look painted with nothing (`card_on_ground`). Both belong to a window that is one of Windows, so the
    // surfaces are read as it draws them. Mended to the new fact over the line: this test read the glass of Windows with the composition of a Mac's, under no guard.
    #[cfg(feature = "offscreen")]
    let _windows = crate::caption::pretend_windows();
    let mut pairs = 0;
    let mut under = Vec::new();
    for scheme in schemes::all() {
        let glass = Theme::from_scheme(scheme).glassy_on(Platform::Windows, Strength::Calm);
        assert!(glass.glass, "{}", scheme.name);
        let dark = scheme.family == Appearance::Dark;
        assert_eq!(glass.card.a, Strength::Calm.alphas_on(Platform::Windows, dark).pane, "{}: the pane is the Windows table's", scheme.name);
        // Mended to the new fact (the Light look pack, `theme::light_inks`): a light look's marks of a state keep a mark's 3 to 1 (words) and 2 to 1 (dots) over the worst desktops; their own numbers are read over a
        // typical desktop in `light_inks_tests` and in `glass_contrast_tests`. A dark look keeps what it had.
        let (words, dots) = if dark { (4.5, 3.0) } else { (light_inks::MARK_WORST_LEAST, light_inks::DOT_WORST_LEAST) };
        for (desktop_name, desktop) in [("white", white()), ("black", black())] {
            let end = if dark { white() } else { black() };
            for (n, surface) in glass.glass_surfaces(desktop).into_iter().enumerate() {
                let text_least = if n == 0 { 7.0_f32.min(contrast(end, surface)).max(4.5) } else { 4.5 };
                for (what, colour, least) in [
                    ("text", glass.text, text_least),
                    // Mended to the new fact (b2898, the owner's A1024, W1): over the worst two desktops the quiet words keep a mark's 3 to 1; their own floors are read over a typical one, below.
                    ("dim words", glass.text_dim, QUIET_WORST_LEAST),
                    ("faint words", glass.text_faint, QUIET_WORST_LEAST),
                    ("warn words", glass.warn, words),
                    ("ok words", glass.ok, words),
                    ("danger words", glass.danger, words),
                    ("waiting dot", glass.waiting, dots),
                    ("done dot", glass.done, dots),
                    ("keyboard ring", glass.focus, FOCUS_LEAST),
                ] {
                    let read = contrast(over(colour, surface), surface);
                    if read < least - SLACK {
                        under.push(format!("{}: {what} on surface {n} over {desktop_name} reads {read:.2} to 1, under the {least}", scheme.name));
                    }
                    pairs += 1;
                }
            }
        }
        // The quiet words at their own floors over a typical desktop, as the hold reads it there.
        for (n, surface) in glass.glass_surfaces(glass.held_desktop(typical_desktop())).into_iter().enumerate() {
            for (what, colour, least) in [("dim words", glass.text_dim, DIM_LEAST), ("faint words", glass.text_faint, FAINT_LEAST)] {
                let read = contrast(over(colour, surface), surface);
                if read < least - SLACK {
                    under.push(format!("{}: {what} on surface {n} over a typical desktop reads {read:.2} to 1, under the {least}", scheme.name));
                }
                pairs += 1;
            }
        }
    }
    assert!(under.is_empty(), "{} of {pairs} pairs of the Glass on Windows read under their number:\n{}", under.len(), under.iter().take(40).cloned().collect::<Vec<_>>().join("\n"));
    // Mended to the new fact (his A1085c): nine colours are asked of each surface, not ten; the rim of a control that was the tenth is gone.
    assert_eq!(pairs, schemes::all().len() * (2 * (7 + 2 * 2 * 4) * 9 + (7 + 2 * 2 * 4) * 2), "pairs read: {pairs}");
}

#[test]
fn a_classic_look_on_mica_reads_on_the_bare_window_and_on_a_card_over_both_ends_of_mica_in_every_scheme() {
    let mut pairs = 0;
    let mut under = Vec::new();
    for scheme in schemes::all() {
        let plain = Theme::from_scheme(scheme);
        let mica = plain.on(Backdrop::Mica);
        let dark = scheme.family == Appearance::Dark;
        assert_eq!(mica.backdrop, Backdrop::Mica, "{}", scheme.name);
        assert_eq!(mica.card, plain.card, "{}: the card where words are read is not made more see-through", scheme.name);
        assert!(!mica.glass, "{}: it is the Classic look, not the Glass", scheme.name);
        let cards: Vec<Hsla> = glass_style::mica_bounds(dark).map(|level| over(mica.card, grey(level))).into();
        let end = if dark { white() } else { black() };
        let surfaces = mica.mica_surfaces();
        assert_eq!(surfaces.len(), 2 * 6, "{}: the surfaces that are read", scheme.name);
        for (n, surface) in surfaces.into_iter().enumerate() {
            let on_card = cards.contains(&surface);
            // Where the design reads the marks of a state and the ring: the window's own ground and a card (the first two of each end of Mica).
            let a_place = n % 6 < 2;
            let text_least = if on_card { 7.0_f32.min(contrast(end, surface)).max(4.5) } else { 4.5 };
            let words = [
                ("text", mica.text, text_least),
                ("dim words", mica.text_dim, DIM_LEAST),
                ("faint words", mica.text_faint, FAINT_LEAST),
                ("picture of a button of the frame at rest", mica.chrome_rest, CHROME_REST_LEAST),
            ];
            let marks = [
                ("warn words", mica.warn, 4.5),
                ("ok words", mica.ok, 4.5),
                ("danger words", mica.danger, 4.5),
                ("waiting dot", mica.waiting, 3.0),
                ("done dot", mica.done, 3.0),
                ("keyboard ring", mica.focus, FOCUS_LEAST),
            ];
            for (what, colour, least) in words.into_iter().chain(marks.into_iter().filter(|_| a_place)) {
                let read = contrast(over(colour, surface), surface);
                if read < least - SLACK {
                    under.push(format!("{}: {what} on surface {n} reads {read:.2} to 1, under the {least}", scheme.name));
                }
                pairs += 1;
            }
        }
    }
    assert!(under.is_empty(), "{} of {pairs} pairs of the Classic look on Mica read under their number:\n{}", under.len(), under.iter().take(40).cloned().collect::<Vec<_>>().join("\n"));
    assert_eq!(pairs, schemes::all().len() * 2 * (2 * 10 + 4 * 4), "pairs read: {pairs}");
}

#[test]
fn the_two_looks_of_cursio_already_read_on_mica_and_are_not_moved_to() {
    for plain in [Theme::light(), Theme::dark()] {
        let mica = plain.on(Backdrop::Mica);
        assert_eq!(mica.text, plain.text, "{}: the text reads on Mica as it is", plain.scheme);
        assert_eq!((mica.danger, mica.warn, mica.ok), (plain.danger, plain.warn, plain.ok), "{}: and so do the marks of a state", plain.scheme);
        assert_eq!(mica.card, plain.card, "{}", plain.scheme);
        assert_eq!(mica.sidebar, plain.sidebar, "{}", plain.scheme);
        assert_eq!(mica.tint, plain.tint, "{}", plain.scheme);
    }
}

#[test]
fn a_look_is_put_on_mica_once_and_the_glass_is_only_told_where_it_is() {
    for scheme in schemes::all() {
        let plain = Theme::from_scheme(scheme);
        let once = plain.on(Backdrop::Mica);
        assert_eq!(once.on(Backdrop::Mica), once, "{}: on Mica twice is on Mica", scheme.name);
        let glass = plain.glassy_on(Platform::Windows, Strength::Calm);
        assert_eq!(glass.on(Backdrop::Mica), Theme { backdrop: Backdrop::Mica, ..glass }, "{}: a Glass look on Mica is the Glass look and nothing moves", scheme.name);
        assert_eq!(glass.on(Backdrop::Acrylic), Theme { backdrop: Backdrop::Acrylic, ..glass }, "{}", scheme.name);
        assert_eq!(plain.on(Backdrop::Acrylic), Theme { backdrop: Backdrop::Acrylic, ..plain }, "{}: Classic over acrylic is only told", scheme.name);
        assert_eq!(plain.on(Backdrop::Solid), plain, "{}: solid is what a look is", scheme.name);
    }
}
