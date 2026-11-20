//! The writing field while the agent works (his A964e, the board's b2306): Cursor's follow-up input steps back while its agent is at work. Its fill is a little deeper than at rest and the signs
//! in it are quieter than ours. `field::working` makes those colours from the theme's own tokens as SHARES, so this pins shares and floors and never a hex: each part of the chrome is its share of
//! the way from the fill to the full ink (lifted to the least that reads where the share would not), the fill is its share of the way back to the pane, and at rest nothing is other than it was.
//! It also MEASURES our field at rest in every scheme (`cargo test ... our_field_at_rest_is_measured -- --nocapture`): what the tokens give before the step. The words of the EMPTY field are
//! drawn by the library in its one placeholder ink and are only measured here, not set (`field::working`, head).

use super::*;
use crate::theme::{contrast, over, schemes, Appearance};
use field::working as work;

/// How far from the fill to the full ink the words of the EMPTY field are in Cursor. Nothing draws them from here (see the head of `field::working`); it is the number that the measure of ours is read against.
const WORDS: f32 = 0.70;

/// What the chevron of a button that has `foreground` looks like on `ground`: the foreground at `CARET_OPACITY`, laid on the ground, as the library draws it.
fn caret_seen(foreground: gpui_kit::Hsla, ground: gpui_kit::Hsla) -> gpui_kit::Hsla {
    over(foreground.opacity(work::CARET_OPACITY), ground)
}

/// The five parts that this item gives a share, with the floor that each is held to on the fill: a word is read at 4.5, a sign at 3.
const PARTS: [(&str, f32, f32); 5] = [
    ("plus", work::PLUS, work::SIGN_FLOOR),
    ("voice", work::VOICE, work::SIGN_FLOOR),
    ("name", work::NAME, work::WORDS_FLOOR),
    ("effort", work::EFFORT, work::WORDS_FLOOR),
    ("chevron", work::CHEVRON, work::SIGN_FLOOR),
];

/// The inks that the field draws those parts in while the agent works, in the order of `PARTS`: the chevron as it is SEEN (the library draws it at three quarters of the button's foreground).
fn inks_of(theme: Theme) -> [gpui_kit::Hsla; 5] {
    let (plus, voice) = work::signs(theme, true);
    let chip = work::chip_inks(theme, true);
    [plus, voice, chip.name, chip.effort, caret_seen(chip.caret, work::fill(theme))]
}

/// How far `at` is from `from` toward `to`, as a share of the way, read along the three channels at once.
fn way(from: gpui_kit::Hsla, to: gpui_kit::Hsla, at: gpui_kit::Hsla) -> Option<f32> {
    let (from, to, at) = (from.to_rgb(), to.to_rgb(), at.to_rgb());
    let parts = [(at.r - from.r, to.r - from.r), (at.g - from.g, to.g - from.g), (at.b - from.b, to.b - from.b)];
    let whole: f32 = parts.iter().map(|(_, whole)| whole * whole).sum();
    (whole > 1e-9).then(|| parts.iter().map(|(part, whole)| part * whole).sum::<f32>() / whole)
}

#[test]
fn the_shares_are_cursors_numbers_and_in_cursors_order() {
    assert_eq!([work::PLUS, work::VOICE, work::NAME, work::EFFORT, work::CHEVRON, WORDS], [0.70, 0.74, 0.80, 0.68, 0.61, 0.70], "the `+`, the voice, the name, how much it thinks, the chevron and the words, as read from Cursor");
    const { assert!(work::NAME > work::VOICE && work::VOICE > work::PLUS && work::PLUS > work::EFFORT && work::EFFORT > work::CHEVRON, "the name is the strongest ink of the chip, the chevron the quietest") };
    assert!((0.1..=0.4).contains(&work::STEP_BACK), "the fill steps back a little, not away: {}", work::STEP_BACK);
}

#[test]
fn while_it_works_each_part_is_its_share_of_the_way_from_the_fill_to_the_full_ink_or_lifted_to_what_reads_in_every_scheme() {
    let (mut faults, mut lifted) = (Vec::new(), Vec::new());
    for scheme in schemes::all() {
        let theme = Theme::from_scheme(scheme);
        let ground = work::fill(theme);
        for ((part, share, floor), ink) in PARTS.into_iter().zip(inks_of(theme)) {
            let got = work::share_of(theme, ground, ink);
            let plain = work::ink(theme, ground, share, 1.0);
            if (work::share_of(theme, ground, plain) - share).abs() > 0.005 {
                faults.push(format!("{} {part}: the share {share} does not read back from the ink made of it: {}", scheme.name, work::share_of(theme, ground, plain)));
            }
            if contrast(plain, ground) >= floor {
                // The share reads as it is: it is the share and nothing else.
                if (got - share).abs() > 0.005 {
                    faults.push(format!("{} {part}: it reads {floor} : 1 at its share {share} and is drawn at {got:.3}", scheme.name));
                }
            } else {
                // The share would not read: it is lifted, toward the full ink and never away from it, to the least that does.
                lifted.push(format!("{} {part}: {share} -> {got:.2}", scheme.name));
                if got <= share {
                    faults.push(format!("{} {part}: it does not read {floor} : 1 at {share} and is not lifted ({got:.3})", scheme.name));
                }
            }
            if contrast(over(ink, ground), ground) + 0.005 < floor {
                faults.push(format!("{} {part}: reads {:.2} : 1 on the fill and is held to {floor}", scheme.name, contrast(over(ink, ground), ground)));
            }
        }
        // In a look whose ink is strong enough nothing was lifted, and the chip's inks stand in Cursor's order.
        let shares: Vec<f32> = inks_of(theme).into_iter().map(|ink| work::share_of(theme, ground, ink)).collect();
        if PARTS.iter().zip(&shares).all(|((_, share, _), got)| (got - share).abs() < 0.005) && !(shares[2] > shares[1] && shares[1] > shares[0] && shares[0] > shares[3] && shares[3] > shares[4]) {
            faults.push(format!("{}: the inks are not in Cursor's order (name, voice, plus, effort, chevron): {shares:?}", scheme.name));
        }
    }
    println!("lifted to read ({}): {lifted:#?}", lifted.len());
    assert!(faults.is_empty(), "the inks of the field while the agent works are not their shares (scheme, part):\n{}", faults.join("\n"));
}

#[test]
fn the_fill_steps_back_by_its_share_toward_the_pane_and_is_a_tone_of_its_own_in_every_scheme() {
    for scheme in schemes::all() {
        let theme = Theme::from_scheme(scheme);
        let (rest, back, pane) = (field_ground(theme), work::fill(theme), gpui_kit::Hsla { a: 1.0, ..pane(theme) });
        assert_eq!(back.a, 1.0, "{}: the fill is solid", scheme.name);
        assert_eq!(work::fill_of(theme, false), rest, "{}: at rest the fill is the field's ground", scheme.name);
        assert_eq!(work::fill_of(theme, true), back, "{}: while it works it is the stepped one", scheme.name);
        let Some(share) = way(rest, pane, back) else {
            println!("{}: the field's ground is the pane's colour, so the step has nowhere to go", scheme.name);
            continue;
        };
        assert!((share - work::STEP_BACK).abs() < 0.01, "{}: the fill went {share} of the way to the pane and not {}", scheme.name, work::STEP_BACK);
        assert!(back != rest && back != pane, "{}: the fill is a tone of its own, not the field's and not the pane's", scheme.name);
        assert!(contrast(back, pane) > 1.0, "{}: the field is still told from the pane", scheme.name);
    }
}

// Holds the token of the ring that Tab puts round a control (`Theme::focus`) to its 3 : 1 on the stepped fill. The writing field itself does not draw that ring any more (his A1037a,
// 2026-11-20: its keyboard edge is the outline one step firmer, `design::keyed_edge`, drawn from the field's own ground and not from the stepped one).
#[test]
fn the_ring_of_the_keyboard_still_reads_on_the_fill_that_has_stepped_back() {
    let mut worst = (f32::MAX, "");
    for scheme in schemes::all() {
        let theme = Theme::from_scheme(scheme);
        let (at_rest, at_work) = (contrast(over(theme.focus, field_ground(theme)), field_ground(theme)), contrast(over(theme.focus, work::fill(theme)), work::fill(theme)));
        println!("{:<22} ring on the field {at_rest:.2} : 1, on the stepped fill {at_work:.2} : 1", scheme.name);
        if at_work < worst.0 {
            worst = (at_work, scheme.name);
        }
        assert!(at_work >= at_rest - 0.05, "{}: the ring reads {at_rest:.2} : 1 on the field and {at_work:.2} : 1 once the fill has stepped back", scheme.name);
    }
    assert!(worst.0 >= 3.0, "the ring reads {:.2} : 1 on the stepped fill of {}", worst.0, worst.1);
}

#[test]
fn at_rest_nothing_is_other_than_it_was() {
    for scheme in schemes::all() {
        let theme = Theme::from_scheme(scheme);
        assert_eq!(work::signs(theme, false), (theme.text_dim, theme.text_dim), "{}: the `+` and the voice are in the ink they always had", scheme.name);
        let chip = work::chip_inks(theme, false);
        assert_eq!((chip.name, chip.effort, chip.caret), (theme.text, theme.text_dim, dim(theme)), "{}: the chip has its own three inks", scheme.name);
        assert_eq!(work::fill_of(theme, false), field_ground(theme), "{}: and the field its own fill", scheme.name);
    }
}

#[test]
fn in_both_looks_of_cursio_every_part_is_at_its_exact_share_with_nothing_lifted() {
    for appearance in [Appearance::Dark, Appearance::Light] {
        let theme = Theme::from_scheme(schemes::default_for(appearance));
        assert_eq!(theme.appearance, appearance);
        let ground = work::fill(theme);
        for ((part, share, _), ink) in PARTS.into_iter().zip(inks_of(theme)) {
            let got = work::share_of(theme, ground, ink);
            assert!((got - share).abs() < 0.005, "{appearance:?} {part}: drawn at {got:.3} of the way and not at {share}");
        }
        // The name of the model is the full ink at rest and a share of it while the agent works: the step that Cursor takes.
        assert!(work::share_of(theme, field_ground(theme), work::chip_inks(theme, false).name) > 0.99, "{appearance:?}: at rest the name is the full ink");
        assert!(work::share_of(theme, ground, work::chip_inks(theme, true).name) < 0.85, "{appearance:?}: and quieter while it works");
    }
}

/// The measure: what each part of our field is at rest, as a share of the way from the fill to the full ink, and in 8 bits of the light (the channel mean), in every scheme, on the plain look and
/// on the Glass (`Theme::glassy`, which moves the words toward the worst desktop that could be behind the window). The words of the empty field are `text_faint` here, the ink that the library's
/// placeholder starts from; the library paints it as it is (`dim` of the kit only halves a disabled field's). What the Glass gives is printed and not pinned: it is what the owner's window reads like (Cursio Dark on the Glass reads 1.00 for the `+`, the voice, the name and how much it thinks, which is the 0.95 to 1.00 that his window showed).
#[test]
fn our_field_at_rest_is_measured_in_every_scheme() {
    println!("{:<30} {:<5} | share of the way from the fill to the full ink (8 bits of the light) | words(text_faint) plus voice name effort chevron | fill", "scheme", "look");
    let mut near_full = Vec::new();
    let mut glass_near_full = Vec::new();
    for scheme in schemes::all() {
        for (cover, theme) in [("", Theme::from_scheme(scheme)), (" (glass)", Theme::from_scheme(scheme).glassy())] {
            let ground = field_ground(theme);
            let light = |ink: gpui_kit::Hsla| {
                let rgb = over(ink, ground).to_rgb();
                (rgb.r + rgb.g + rgb.b) / 3.0 * 255.0
            };
            let parts = [("words", theme.text_faint), ("plus", theme.text_dim), ("voice", theme.text_dim), ("name", theme.text), ("effort", theme.text_dim), ("chevron", caret_seen(dim(theme), ground))];
            let shown: Vec<String> = parts.iter().map(|(name, ink)| format!("{name} {:.2} ({:.0})", work::share_of(theme, ground, *ink), light(*ink))).collect();
            println!("{:<30} {:<5} | {} | fill {:.0}", format!("{}{cover}", scheme.name), format!("{:?}", theme.appearance), shown.join("  "), light(ground));
            // The same parts while the agent works: what the tokens give with the shares of `field::working`.
            let back = work::fill(theme);
            let at_work = |ink: gpui_kit::Hsla| {
                let rgb = over(ink, back).to_rgb();
                (rgb.r + rgb.g + rgb.b) / 3.0 * 255.0
            };
            let (plus, voice) = work::signs(theme, true);
            let chip = work::chip_inks(theme, true);
            println!(
                "{:<30} {:<5} | while it works: fill {:.0} | plus {:.0}  voice {:.0}  name {:.0}  effort {:.0}  chevron {:.0}",
                "",
                "",
                at_work(back),
                at_work(plus),
                at_work(voice),
                at_work(chip.name),
                at_work(chip.effort),
                at_work(caret_seen(chip.caret, back))
            );
            let near = work::share_of(theme, ground, theme.text_dim) > 0.95;
            if cover.is_empty() {
                if near {
                    near_full.push(scheme.name);
                }
                for (name, ink) in parts {
                    let share = work::share_of(theme, ground, ink);
                    assert!(share.is_finite() && share > 0.0 && share <= 1.0 + 1e-4, "{} {name}: the share {share} is not a share of the way", scheme.name);
                }
            } else if near {
                glass_near_full.push(scheme.name);
            }
        }
    }
    println!("plain schemes whose `text_dim` is within 0.05 of the full ink (so the `+`, the voice and how much it thinks are drawn as strong as the name): {near_full:?}");
    println!("the same on the Glass: {glass_near_full:?}");
}
