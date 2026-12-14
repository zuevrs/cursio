//! The inks of a light look (`light_inks.rs`, `diff_colours::diff_tint`; the Light look pack of 2026-11-30), read as relations and never as the numbers of a picture: a colour that says a state is still a colour on the
//! Glass, the rows of a patch have a hue and are told apart, the picture of a button of the frame at rest reads at least what a dark look's weakest one does, a mark of an unlit tab reads, and what a dark look makes of any of it is what it
//! was. The setting `diff_colours` is read again here: the marks it chooses are used as they are.

use super::*;
use crate::config::DiffColours;
use crate::design::{self, Tone};
use crate::glass_style::{Platform, Strength};

/// A hair for the rounding of the sRGB bytes.
const SLACK: f32 = 0.01;

/// How much of the colour of a change a diff's row has over the block's surface (`chat_ui::code_blocks::DIFF_TINT`, written again: a test of this folder cannot reach the Thread's private names).
const DIFF_TINT: f32 = 0.12;

/// The ONE surface that every block of the Thread stands on, and so what a diff's rows are laid over (`chat_ui::code_blocks::block_ground`, written again from the same lines: a fiftieth of the
/// text over the pane in a dark look, the paper in a light one). It was the `Sunken` tone, which the rows of a patch were tried on before the Thread's surfaces were made one.
fn block_surface(theme: &Theme) -> Hsla {
    if theme.appearance == Appearance::Dark { mix(to_hsla(theme.term.bg), theme.text, 0.02) } else { design::fill(theme, Tone::Raised) }
}

/// Every light scheme of the catalogue.
fn lights() -> Vec<&'static Scheme> {
    schemes::all().iter().filter(|scheme| scheme.family == Appearance::Light).collect()
}

/// Every dark scheme of the catalogue.
fn darks() -> Vec<&'static Scheme> {
    schemes::all().iter().filter(|scheme| scheme.family == Appearance::Dark).collect()
}

/// The surfaces of a glass over a typical desktop, as the hold reads them (`glassy_held`'s `calm`): the surfaces of the glass and the pill of the picked tab.
fn typical_surfaces(glass: &Theme) -> Vec<Hsla> {
    glass.glass_surfaces(glass.held_desktop(typical_desktop())).into_iter().chain([glass.picked_pill_over(typical_desktop())]).collect()
}

/// The surfaces of a glass over the two worst desktops.
fn worst_surfaces(glass: &Theme) -> Vec<Hsla> {
    [white(), black()].into_iter().flat_map(|desktop| glass.glass_surfaces(glass.held_desktop(desktop))).collect()
}

/// How little an ink reads on the surfaces it is drawn on.
fn reads_least(ink: Hsla, on: &[Hsla]) -> f32 {
    on.iter().map(|surface| contrast(over(ink, *surface), *surface)).fold(f32::MAX, f32::min)
}

/// The a and b of a colour in CIELAB: where it lies on the plane of hue, apart from how light it is.
fn ab(colour: Hsla) -> (f32, f32) {
    let (_, chroma, hue) = diff_colours::lch_of(colour);
    (chroma * hue.to_radians().cos(), chroma * hue.to_radians().sin())
}

/// The distance of two colours in CIELAB (the 1976 one: the plain distance of the three numbers).
fn distance(a: Hsla, b: Hsla) -> f32 {
    let (l1, l2) = (diff_colours::lch_of(a).0, diff_colours::lch_of(b).0);
    let ((a1, b1), (a2, b2)) = (ab(a), ab(b));
    ((l1 - l2).powi(2) + (a1 - a2).powi(2) + (b1 - b2).powi(2)).sqrt()
}

/// The angle between two hues, in degrees (0 to 180).
fn between(one: f32, other: f32) -> f32 {
    let apart = (one - other).abs() % 360.0;
    apart.min(360.0 - apart)
}

#[test]
fn a_light_glass_reads_its_marks_of_a_state_on_a_typical_desktop_at_their_numbers_and_over_the_worst_ones_at_the_floors() {
    let mut under = Vec::new();
    let mut pairs = 0;
    for scheme in lights() {
        for platform in [Platform::Mac, Platform::MacTinted] {
            let glass = Theme::from_scheme(scheme).glassy_on(platform, Strength::Calm);
            let (typical, worst) = (typical_surfaces(&glass), worst_surfaces(&glass));
            for (what, ink, least, worst_least) in [
                ("danger words", glass.danger, 4.5, light_inks::MARK_WORST_LEAST),
                ("warn words", glass.warn, 4.5, light_inks::MARK_WORST_LEAST),
                ("ok words", glass.ok, 4.5, light_inks::MARK_WORST_LEAST),
                ("waiting dot", glass.waiting, 3.0, light_inks::DOT_WORST_LEAST),
                ("done dot", glass.done, 3.0, light_inks::DOT_WORST_LEAST),
            ] {
                for (over_what, on, floor) in [("a typical desktop", &typical, least), ("the worst desktops", &worst, worst_least)] {
                    let read = reads_least(ink, on);
                    if read < floor - SLACK {
                        under.push(format!("{} ({platform:?}): {what} read {read:.2} to 1 over {over_what}, under the {floor}", scheme.name));
                    }
                    pairs += 1;
                }
            }
        }
    }
    assert!(under.is_empty(), "{} of {pairs} marks read under their number:\n{}", under.len(), under.join("\n"));
    assert_eq!(pairs, lights().len() * 2 * 5 * 2, "pairs read: {pairs}");
}

#[test]
fn a_dark_glass_holds_its_marks_of_a_state_to_the_worst_desktop_as_it_always_did() {
    // The hold of a dark look is untouched: held to the worst desktop each mark reads its own number there (4.5 and 3), and so reads more over a typical one.
    for scheme in darks() {
        let glass = Theme::from_scheme(scheme).glassy_on(Platform::Mac, Strength::Calm);
        let (typical, worst) = (typical_surfaces(&glass), worst_surfaces(&glass));
        for (what, ink, least) in [("danger", glass.danger, 4.5), ("warn", glass.warn, 4.5), ("ok", glass.ok, 4.5), ("waiting", glass.waiting, 3.0), ("done", glass.done, 3.0)] {
            assert!(reads_least(ink, &worst) >= least - SLACK, "{}: {what} reads {:.2} to 1 over the worst desktops", scheme.name, reads_least(ink, &worst));
            assert!(reads_least(ink, &typical) >= least - SLACK, "{}: {what} reads {:.2} to 1 over a typical desktop", scheme.name, reads_least(ink, &typical));
        }
    }
}

#[test]
fn the_marks_of_a_state_on_a_light_glass_stay_colours_and_do_not_go_a_long_way_down_the_scale_from_the_look_they_are_made_from() {
    // Held to a black desktop the green of Cursio Light lost 17 of its lightness and a third of its chroma (#0c371e, a grey that read as body text); on a typical one it keeps most of both.
    let mut wrong = Vec::new();
    for scheme in lights() {
        let plain = Theme::from_scheme(scheme);
        let glass = plain.glassy_on(Platform::Mac, Strength::Calm);
        for (what, was, now, darker_most) in [
            ("danger", plain.danger, glass.danger, 12.0),
            ("warn", plain.warn, glass.warn, 12.0),
            ("ok", plain.ok, glass.ok, 12.0),
            ("waiting", plain.waiting, glass.waiting, 18.0),
            ("done", plain.done, glass.done, 18.0),
        ] {
            let ((l_was, c_was, _), (l_now, c_now, _)) = (diff_colours::lch_of(was), diff_colours::lch_of(now));
            if l_was - l_now > darker_most {
                wrong.push(format!("{}: {what} is {:.1} darker on the glass ({l_was:.1} to {l_now:.1}), where {darker_most} is the most", scheme.name, l_was - l_now));
            }
            if c_now < c_was * 0.7 {
                wrong.push(format!("{}: {what} keeps only {:.0} per cent of its chroma on the glass ({c_was:.1} to {c_now:.1})", scheme.name, 100.0 * c_now / c_was));
            }
        }
    }
    assert!(wrong.is_empty(), "a state that was a colour is nearly a grey on the glass of a light look:\n{}", wrong.join("\n"));
}

#[test]
fn a_mark_that_was_walked_to_read_keeps_the_chroma_it_started_with_and_reads_the_same() {
    for scheme in lights() {
        let plain = Theme::from_scheme(scheme);
        for (what, original) in [("danger", plain.danger), ("warn", plain.warn), ("ok", plain.ok), ("waiting", plain.waiting), ("done", plain.done)] {
            for way in [0.1, 0.3, 0.5] {
                let walked = mix(original, black(), way);
                let kept = light_inks::keep_chroma(original, walked);
                let ((l_walked, c_walked, _), (l_kept, c_kept, _)) = (diff_colours::lch_of(walked), diff_colours::lch_of(kept));
                assert!(c_kept >= c_walked - 0.5, "{} {what} walked {way}: chroma {c_walked:.1} became {c_kept:.1}", scheme.name);
                assert!((l_kept - l_walked).abs() < 0.3, "{} {what} walked {way}: lightness {l_walked:.1} became {l_kept:.1}", scheme.name);
                assert!((contrast(kept, walked) - 1.0).abs() < 0.02, "{} {what} walked {way}: it reads {:.3} apart from the colour it was made from", scheme.name, contrast(kept, walked));
            }
        }
    }
}

#[test]
fn the_rows_of_a_patch_have_a_hue_and_are_told_apart_in_every_light_look_and_are_what_they_were_in_every_dark_one() {
    let mut wrong = Vec::new();
    for scheme in schemes::all() {
        let theme = Theme::from_scheme(scheme);
        let well = block_surface(&theme);
        let (added, removed) = (theme.diff_fill(well, true, DIFF_TINT), theme.diff_fill(well, false, DIFF_TINT));
        if scheme.family == Appearance::Dark {
            if (theme.diff_tint(true), theme.diff_tint(false)) != (theme.diff_add(), theme.diff_del()) {
                wrong.push(format!("{}: the fill of a dark look is made of the mark's own colour, as it was", scheme.name));
            }
            if (added, removed) != (mix(well, theme.diff_add(), DIFF_TINT), mix(well, theme.diff_del(), DIFF_TINT)) {
                wrong.push(format!("{}: the rows of a dark look are what they were", scheme.name));
            }
            continue;
        }
        // A row has a hue when it moves the colour of its ground (a and b, not only how light it is) and moves it towards the hue of its mark. On a paper that has a colour of its own (Lagoon's teal) a row of the
        // opposite hue keeps little chroma in itself and is still a clear step of colour from its ground, which is what is read here. Cursor's own rows move theirs by 10 and 13.
        let mut leans = Vec::new();
        for (what, row, mark) in [("added", added, theme.diff_add()), ("removed", removed, theme.diff_del())] {
            let ((a_row, b_row), (a_well, b_well)) = (ab(row), ab(well));
            let (da, db) = (a_row - a_well, b_row - b_well);
            let moved = da.hypot(db);
            if moved < 6.0 {
                wrong.push(format!("{}: the {what} row moves the colour of its ground by only {moved:.1} (a and b of CIELAB): it has no hue", scheme.name));
            }
            let lean = db.atan2(da).to_degrees().rem_euclid(360.0);
            let mark_hue = diff_colours::lch_of(mark).2;
            if between(lean, mark_hue) > 40.0 {
                wrong.push(format!("{}: the {what} row leans to hue {lean:.0} and its mark has hue {mark_hue:.0}", scheme.name));
            }
            leans.push(lean);
        }
        let apart = between(leans[0], leans[1]);
        if apart < 40.0 {
            wrong.push(format!("{}: the added and the removed row lean {apart:.0} degrees of hue apart", scheme.name));
        }
        if distance(added, removed) < 12.0 {
            wrong.push(format!("{}: the added and the removed row are {:.1} apart (CIELAB), where Cursor's pair is 10.7", scheme.name, distance(added, removed)));
        }
        // And the row is still a row and not a slab: it stays near the ground it is laid on.
        for (what, row) in [("added", added), ("removed", removed)] {
            let (l_ground, l_row) = (diff_colours::lch_of(well).0, diff_colours::lch_of(row).0);
            if (l_ground - l_row).abs() > 9.0 {
                wrong.push(format!("{}: the {what} row is {:.1} of lightness from its ground", scheme.name, (l_ground - l_row).abs()));
            }
        }
    }
    assert!(wrong.is_empty(), "the rows of a patch:\n{}", wrong.join("\n"));
}

#[test]
fn the_setting_diff_colours_still_uses_the_marks_that_it_chose_for_the_fill_of_a_line() {
    for scheme in schemes::all() {
        let plain = Theme::from_scheme(scheme);
        let well = block_surface(&plain);
        for choice in [DiffColours::ColourBlind, DiffColours::HighContrast] {
            let chosen = plain.with_diff_colours(choice);
            assert_eq!((chosen.diff_tint(true), chosen.diff_tint(false)), (chosen.diff_add(), chosen.diff_del()), "{} {choice:?}: the fill is made of the mark that the setting chose", scheme.name);
            assert_eq!(chosen.diff_fill(well, true, DIFF_TINT), mix(well, chosen.diff_add(), chosen.diff_wash(DIFF_TINT)), "{} {choice:?}: an added row is what it always was", scheme.name);
            assert_eq!(chosen.diff_fill(well, false, DIFF_TINT), mix(well, chosen.diff_del(), chosen.diff_wash(DIFF_TINT)), "{} {choice:?}: a removed row too", scheme.name);
        }
        // `standard` hands the look back its own tint.
        assert_eq!(plain.with_diff_colours(DiffColours::ColourBlind).with_diff_colours(DiffColours::Standard).diff_tint(true), plain.diff_tint(true), "{}", scheme.name);
    }
}

#[test]
fn the_lab_of_a_tint_is_what_it_is_asked_up_to_what_the_screen_can_show() {
    for hue in (0..360).step_by(15) {
        let colour = diff_colours::from_lch(66.0, 70.0, hue as f32);
        let (l, c, h) = diff_colours::lch_of(colour);
        assert!((l - 66.0).abs() < 1.0, "hue {hue}: lightness {l:.1}");
        assert!(c <= 70.5 && c > 20.0, "hue {hue}: chroma {c:.1}");
        // Where the screen can show less chroma than asked the hue is still the hue's (off by a few degrees at most).
        let off = (h - hue as f32).abs().min(360.0 - (h - hue as f32).abs());
        assert!(off < 4.0, "hue {hue}: comes back as {h:.1}");
    }
    // A colour that is shown goes there and back.
    let (l, c, h) = diff_colours::lch_of(rgb(0x156235).into());
    let back = diff_colours::from_lch(l, c, h);
    assert!((contrast(back, rgb(0x156235).into()) - 1.0).abs() < 0.01, "the green of Cursio Light comes back as {back:?}");
}

#[test]
fn the_picture_of_a_button_at_rest_in_a_light_look_reads_what_the_quiet_words_are_asked_and_is_a_step_under_the_quiet_ink() {
    let mut wrong = Vec::new();
    for scheme in lights() {
        let plain = Theme::from_scheme(scheme);
        for (name, theme) in [(scheme.name.to_string(), plain), (format!("{} (glass)", scheme.name), plain.glassy_on(Platform::Mac, Strength::Calm))] {
            let (rest, full) = (theme.chrome_rest, theme.text_dim);
            let grounds = if theme.glass { theme.glass_grounds_over(&[typical_desktop()]) } else { theme.chrome_grounds() };
            // The colour is the quiet ink's, never stronger than it, never fainter than 70 per cent of it.
            if (rest.h, rest.s, rest.l) != (full.h, full.s, full.l) || rest.a > full.a + 1e-6 || rest.a < full.a * CHROME_REST_SHARE - 1e-5 {
                wrong.push(format!("{name}: the picture at rest ({:.2}) is not the quiet ink ({:.2}) at 70 per cent or more", rest.a, full.a));
            }
            let read = reads_least(rest, &grounds);
            let whole = reads_least(full, &grounds);
            // It reads what the quiet words are asked on the grounds a typical desktop leaves, or is the whole of the quiet ink, which reads what it can.
            if read < light_inks::REST_LEAST_LIGHT - SLACK && rest.a < full.a - 1e-6 {
                wrong.push(format!("{name}: the picture at rest reads {read:.2} to 1 with room left in the quiet ink ({whole:.2})"));
            }
            // And no more than it takes: one step less would be under the floor, unless it is the 70 per cent that is already there.
            let one_less = Hsla { a: rest.a - 0.02, ..rest };
            if rest.a - 0.02 >= full.a * CHROME_REST_SHARE && reads_least(one_less, &grounds) >= light_inks::REST_LEAST_LIGHT && rest.a > full.a * CHROME_REST_SHARE + 0.01 {
                wrong.push(format!("{name}: {:.2} of the ink is more than the floor takes", rest.a));
            }
            // The floors that it always had: 3 to 1 on every ground of the frame, over the worst desktops too.
            let worst = if theme.glass { theme.chrome_grounds() } else { grounds.clone() };
            if reads_least(rest, &worst) < CHROME_REST_LEAST - SLACK {
                wrong.push(format!("{name}: the picture at rest reads {:.2} to 1 on a ground of the frame", reads_least(rest, &worst)));
            }
        }
    }
    assert!(wrong.is_empty(), "the picture of a button of the frame at rest in a light look:\n{}", wrong.join("\n"));
}

#[test]
fn the_picture_of_a_button_at_rest_in_a_light_look_reads_at_least_what_a_dark_look_is_asked_and_a_dark_look_is_what_it_was() {
    let (dark, light) = (Theme::from_scheme(schemes::default_for(Appearance::Dark)), Theme::from_scheme(schemes::default_for(Appearance::Light)));
    for (name, dark, light) in [
        ("Classic", dark, light),
        ("the Glass of a Mac", dark.glassy_on(Platform::Mac, Strength::Calm), light.glassy_on(Platform::Mac, Strength::Calm)),
        ("the Glass of macOS 26", dark.glassy_on(Platform::MacTinted, Strength::Calm), light.glassy_on(Platform::MacTinted, Strength::Calm)),
    ] {
        // A dark look's picture is the one that `chrome_rest_of` made: the quiet ink at 70 per cent, lifted to 3 to 1.
        assert_eq!(dark.chrome_rest, chrome_rest_of(dark.text_dim, &dark.chrome_grounds()), "{name}: a dark look is what it was");
        let typical = |theme: &Theme| if theme.glass { theme.glass_grounds_over(&[typical_desktop()]) } else { theme.chrome_grounds() };
        let (dark_reads, light_reads) = (reads_least(dark.chrome_rest, &typical(&dark)), reads_least(light.chrome_rest, &typical(&light)));
        // A light look's glyph is the quiet ink itself at most, so it cannot read what a dark look's reads on a ground where that is 5 to 1 and more; it reads at least what a dark look's weakest glyph does (4.5).
        assert!(light_reads >= dark_reads.min(light_inks::REST_LEAST_LIGHT) - 0.05, "{name}: a glyph at rest reads {light_reads:.2} to 1 in Cursio Light and {dark_reads:.2} in Cursio Dark");
    }
}

/// The middle of the pill of the picked tab in a look that is not the Glass, where the faintest words of a picked row stand: over the terminal's ground, as the table of the pairs reads it (`theme::tests::picked_pairs`).
fn pill_middle(theme: &Theme) -> Hsla {
    theme.picked_pill_over(to_hsla(theme.term.bg))
}

#[test]
fn the_faintest_words_of_every_light_look_read_the_floor_on_the_pill_of_the_picked_tab() {
    let mut wrong = Vec::new();
    for scheme in lights() {
        let theme = Theme::from_scheme(scheme);
        let read = reads_least(theme.text_faint, &[pill_middle(&theme)]);
        if read < FAINT_LEAST {
            wrong.push(format!("{}: the faintest words read {read:.2} to 1 on the pill of the picked tab (least {FAINT_LEAST})", scheme.name));
        }
    }
    assert!(wrong.is_empty(), "the faintest words of a light look on the pill of the picked tab:\n{}", wrong.join("\n"));
}

#[test]
fn the_faintest_words_are_held_on_the_pill_by_their_alpha_only_and_by_no_more_than_it_takes_and_a_dark_look_is_not_touched() {
    let mut wrong = Vec::new();
    for scheme in lights() {
        let theme = Theme::from_scheme(scheme);
        let pill = [pill_middle(&theme)];
        // The ink rule starts the faintest at 44 per cent of the ink, which no light look reads on its pill.
        let weak = Hsla { a: 0.44, ..theme.text_faint };
        let held = theme.faint_on_the_pill(weak);
        if (held.h, held.s, held.l) != (weak.h, weak.s, weak.l) {
            wrong.push(format!("{}: the colour of the ink was moved, and not only how much of it there is", scheme.name));
        }
        let read = reads_least(held, &pill);
        if read < FAINT_LEAST {
            wrong.push(format!("{}: {:.2} of the ink still reads {read:.2} to 1 on the pill", scheme.name, held.a));
        }
        // It stops at the first step that reads: the step before it is under the floor.
        if held.a > weak.a && reads_least(Hsla { a: held.a - 0.02, ..held }, &pill) >= FAINT_LEAST {
            wrong.push(format!("{}: {:.2} of the ink is more than the floor takes", scheme.name, held.a));
        }
        // An ink that reads there already is left as it is.
        if theme.faint_on_the_pill(theme.text_faint) != theme.text_faint {
            wrong.push(format!("{}: an ink that reads on the pill was moved", scheme.name));
        }
    }
    for scheme in darks() {
        let theme = Theme::from_scheme(scheme);
        let weak = Hsla { a: 0.44, ..theme.text_faint };
        if theme.faint_on_the_pill(weak) != weak {
            wrong.push(format!("{}: a dark look takes none of it, and its faintest words were moved", scheme.name));
        }
    }
    assert!(wrong.is_empty(), "the rule that holds the faintest words on the pill of the picked tab:\n{}", wrong.join("\n"));
}

#[test]
fn a_light_look_that_is_not_in_the_catalogue_is_held_to_the_same_floor_on_the_pill() {
    let base = lights().into_iter().find(|scheme| matches!(scheme.chrome, Chrome::Derived { .. })).expect("a light look that is worked out from its colours");
    // Four papers and inks that no look of the catalogue has: a warm one, a cool one, a grey one and a near-white one.
    for (bg, fg) in [(0xf4efe6, 0x2b2a26), (0xe6edf4, 0x1d2733), (0xdadde2, 0x15181d), (0xfbfbfb, 0x3b3b3b)] {
        let made = Scheme { id: "made-up", name: "Made up", term: TermPalette { bg: c(bg), fg: c(fg), ..base.term }, ..*base };
        let theme = Theme::from_scheme(&made);
        assert_eq!(theme.appearance, Appearance::Light, "{bg:06x}: a light look");
        let read = reads_least(theme.text_faint, &[pill_middle(&theme)]);
        assert!(read >= FAINT_LEAST, "{bg:06x}: the faintest words read {read:.2} to 1 on the pill of the picked tab (least {FAINT_LEAST})");
    }
}

#[test]
fn the_mark_of_a_tab_that_is_not_picked_reads_in_both_looks_of_cursio_and_a_light_look_keeps_more_of_it() {
    let (dark, light) = (Theme::from_scheme(schemes::default_for(Appearance::Dark)), Theme::from_scheme(schemes::default_for(Appearance::Light)));
    assert!(light.unlit_opacity() > dark.unlit_opacity() && dark.unlit_opacity() < 1.0 && light.unlit_opacity() < 1.0, "a light look keeps more of the mark of a tab, and neither is the picked one");
    for theme in [dark, light] {
        // A mark in the ink of the words, which is the strongest a tab's mark can be, at what an unlit tab keeps of it, on the grounds that the strip of tabs stands on.
        for (what, ground) in [("the sidebar", theme.sidebar), ("the pane", to_hsla(theme.term.bg)), ("a card", over(theme.card, to_hsla(theme.term.bg)))] {
            let read = contrast(over(Hsla { a: theme.unlit_opacity(), ..theme.text }, ground), ground);
            assert!(read >= 4.5, "{}: the unlit mark of a tab in the ink of the words reads {read:.2} to 1 on {what}", theme.scheme);
        }
    }
}
