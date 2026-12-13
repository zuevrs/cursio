//! What fades and when, as data (`pane_fade.rs`, item t2 of `build107_rex_p1a_panes_focus_and_fade`): no window, the clock is a number.

use super::pane_fade::{AWAY_LINE, FADE_TIME, Facts, Fade, Looks, Rule, amount_in, driven, wanted};
use crate::config::FadeInactive;
use std::time::{Instant};
use crate::testkit::small::after;

const AMOUNT: f32 = 0.4;

fn rule(mode: FadeInactive, window: bool) -> Rule {
    Rule { mode, amount: AMOUNT, window }
}

const FRONT: Facts = Facts { in_front: true, asks: false };
const BEHIND: Facts = Facts { in_front: false, asks: false };
const ASKING: Facts = Facts { in_front: false, asks: true };

const ALL: [FadeInactive; 4] = [FadeInactive::None, FadeInactive::Surface, FadeInactive::Content, FadeInactive::Both];

#[test]
fn with_the_mode_none_and_the_window_fade_off_nothing_fades_in_any_state() {
    let off = rule(FadeInactive::None, false);
    assert!(off.is_off());
    for facts in [FRONT, BEHIND, ASKING] {
        for window_in_front in [true, false] {
            assert_eq!(wanted(off, facts, window_in_front), Fade::NONE, "{facts:?} {window_in_front}");
        }
    }
}

#[test]
fn with_the_settings_as_they_come_a_pane_that_is_not_in_front_fades_in_both_parts_by_the_default_and_the_pane_in_front_stays_whole() {
    let config = crate::config::Config::default();
    let rule = Rule { mode: config.fade_inactive, amount: crate::config::fade_amount_of(config.fade_amount), window: config.fade_window_inactive };
    assert!(!rule.is_off());
    let by = crate::config::FADE_DEFAULT;
    assert_eq!(wanted(rule, BEHIND, true), Fade { surface: by, content: by });
    assert_eq!(wanted(rule, FRONT, true), Fade::NONE);
    assert_eq!(wanted(rule, ASKING, true), Fade::NONE, "a pane that asks you for something is never faded");
    assert_eq!(wanted(rule, FRONT, false), Fade::NONE, "the window's own fade is off, so a window that is away fades nothing more");
}

#[test]
fn a_pane_that_is_not_in_front_fades_the_part_that_the_mode_names() {
    let at = |surface, content| Fade { surface, content };
    assert_eq!(wanted(rule(FadeInactive::Surface, false), BEHIND, true), at(AMOUNT, 0.0));
    assert_eq!(wanted(rule(FadeInactive::Content, false), BEHIND, true), at(0.0, AMOUNT));
    assert_eq!(wanted(rule(FadeInactive::Both, false), BEHIND, true), at(AMOUNT, AMOUNT));
}

#[test]
fn the_pane_in_front_never_fades_while_the_window_is_in_front() {
    for mode in ALL {
        for window in [false, true] {
            assert_eq!(wanted(rule(mode, window), FRONT, true), Fade::NONE, "{mode:?} {window}");
        }
    }
}

#[test]
fn a_pane_that_asks_the_person_for_something_never_fades_whatever_is_set() {
    for mode in ALL {
        for window in [false, true] {
            for window_in_front in [true, false] {
                for in_front in [true, false] {
                    let facts = Facts { in_front, asks: true };
                    assert_eq!(wanted(rule(mode, window), facts, window_in_front), Fade::NONE, "{mode:?} window {window} front {window_in_front} {facts:?}");
                }
            }
        }
    }
    assert_eq!(wanted(rule(FadeInactive::Both, true), ASKING, false), Fade::NONE);
}

#[test]
fn a_window_that_is_away_fades_every_pane_when_the_switch_is_on_and_none_when_it_is_off() {
    let content = Fade { surface: 0.0, content: AMOUNT };
    // The panes are set to fade nothing: the window's own fade is the content's, for the pane in front too.
    assert_eq!(wanted(rule(FadeInactive::None, true), FRONT, false), content);
    assert_eq!(wanted(rule(FadeInactive::None, true), BEHIND, false), content);
    // The panes are set to fade both: every pane, the one in front too, by what is set.
    let both = Fade { surface: AMOUNT, content: AMOUNT };
    assert_eq!(wanted(rule(FadeInactive::Both, true), FRONT, false), both);
    assert_eq!(wanted(rule(FadeInactive::Surface, true), FRONT, false), Fade { surface: AMOUNT, content: 0.0 });
    // The switch is off: an away window is a window like the other, the pane in front stays clear and the others fade as they do.
    assert_eq!(wanted(rule(FadeInactive::Both, false), FRONT, false), Fade::NONE);
    assert_eq!(wanted(rule(FadeInactive::Both, false), BEHIND, false), both);
    assert_eq!(wanted(rule(FadeInactive::None, false), FRONT, false), Fade::NONE);
    // A window in front with the switch on fades nothing that the panes' own setting does not.
    assert_eq!(wanted(rule(FadeInactive::None, true), BEHIND, true), Fade::NONE);
}

fn t0() -> Instant {
    Instant::now()
}

#[test]
fn a_pane_the_memory_has_not_seen_begins_where_it_is_to_be_and_is_not_faded_in() {
    let (start, faded) = (t0(), Fade { surface: 0.0, content: AMOUNT });
    let mut looks = Looks::default();
    looks.look(&[(1, faded), (2, Fade::NONE)], start, true);
    assert_eq!(looks.of(1, start), faded);
    assert_eq!(looks.of(2, start), Fade::NONE);
    assert!(!looks.moving(), "nothing is on its way at the first look");
    assert_eq!(looks.of(99, start), Fade::NONE, "a pane that is not known is not faded");
}

#[test]
fn a_pane_that_is_to_fade_goes_there_in_the_time_and_asks_for_frames_only_on_the_way() {
    let (start, faded) = (t0(), Fade { surface: 0.0, content: AMOUNT });
    let mut looks = Looks::default();
    looks.look(&[(1, Fade::NONE)], start, true);
    looks.look(&[(1, faded)], start, true);
    assert!(looks.moving(), "the way has begun");
    assert_eq!(looks.of(1, start), Fade::NONE, "it begins where it was");
    let half = looks.of(1, after(start, FADE_TIME.as_millis() as u64 / 2));
    assert!(half.content > 0.0 && half.content < AMOUNT, "half way it is part of the way: {half:?}");
    assert_eq!(half.surface, 0.0);
    // A frame in the middle of the way asks for the next one, and the frame at the end draws the end and asks for none.
    looks.look(&[(1, faded)], after(start, 90), true);
    assert!(looks.moving());
    looks.look(&[(1, faded)], after(start, 400), true);
    assert!(!looks.moving(), "at rest the window asks for no frame");
    assert_eq!(looks.of(1, after(start, 400)), faded);
}

#[test]
fn a_pane_that_is_turned_back_mid_way_goes_from_where_it_is_and_does_not_jump() {
    let (start, faded) = (t0(), Fade { surface: AMOUNT, content: AMOUNT });
    let mut looks = Looks::default();
    looks.look(&[(1, Fade::NONE)], start, true);
    looks.look(&[(1, faded)], start, true);
    let middle = after(start, 90);
    let there = looks.of(1, middle);
    looks.look(&[(1, Fade::NONE)], middle, true);
    let here = looks.of(1, middle);
    assert_eq!(here, there, "the way back begins at the place the way there had come to");
    assert!(looks.moving());
}

#[test]
fn where_there_is_no_motion_a_pane_is_at_what_it_is_to_be_at_once() {
    let (start, faded) = (t0(), Fade { surface: 0.0, content: AMOUNT });
    let mut looks = Looks::default();
    looks.look(&[(1, Fade::NONE)], start, false);
    looks.look(&[(1, faded)], start, false);
    assert_eq!(looks.of(1, start), faded);
    assert!(!looks.moving());
}

#[test]
fn a_pane_that_goes_from_the_list_is_forgotten_and_comes_back_at_what_it_is_to_be() {
    let (start, faded) = (t0(), Fade { surface: 0.0, content: AMOUNT });
    let mut looks = Looks::default();
    looks.look(&[(1, faded), (2, faded)], start, true);
    looks.look(&[(2, faded)], after(start, 10), true);
    assert_eq!(looks.of(1, after(start, 10)), Fade::NONE, "a pane of a tab that is not drawn has no fade of its own");
    looks.look(&[(1, Fade::NONE), (2, faded)], after(start, 20), true);
    assert!(!looks.moving(), "a pane that comes back is not on a way");
}

#[test]
fn the_line_round_the_pane_in_front_is_quiet_only_in_a_window_that_a_person_has_put_behind() {
    let mut looks = Looks::default();
    assert_eq!(looks.line_strength(), 1.0, "a window that nothing was told of keeps the whole line");
    looks.window_is_in_front(false, false);
    assert_eq!(looks.line_strength(), AWAY_LINE, "a window that is not in front draws it at the share that Rex Beta keeps");
    looks.window_is_in_front(true, false);
    assert_eq!(looks.line_strength(), 1.0, "and it is whole again the frame the window is in front");
    // A script's offscreen window never gets the keyboard: it is in front for the line, or every picture of a split tab would show the quiet one.
    looks.window_is_in_front(false, true);
    assert_eq!(looks.line_strength(), 1.0, "a window that a script drives keeps the whole line");
}

#[test]
fn a_scene_that_says_active_no_is_believed_and_one_that_says_nothing_keeps_the_whole_line() {
    assert!(driven(true, None), "a script that has not said how the window stands: its offscreen window is in front for the line");
    assert!(!driven(true, Some(false)) && !driven(true, Some(true)), "a script that said `active no` or `active yes` is believed");
    assert!(!driven(false, None) && !driven(false, Some(false)), "and a window that no script drives has only its own state to tell it");
    let mut looks = Looks::default();
    looks.window_is_in_front(false, driven(true, Some(false)));
    assert_eq!(looks.line_strength(), AWAY_LINE, "`active no`: the quiet line");
    looks.window_is_in_front(false, driven(true, None));
    assert_eq!(looks.line_strength(), 1.0, "a scene that says nothing: the whole line");
}

/// The two looks that Cursio ships as its own, plain: Cursio Dark and Cursio Light.
fn cursio_looks() -> (crate::theme::Theme, crate::theme::Theme) {
    use crate::theme::{Appearance, Theme, schemes};
    (Theme::from_scheme(schemes::default_for(Appearance::Dark)), Theme::from_scheme(schemes::default_for(Appearance::Light)))
}

#[test]
fn a_dark_look_fades_by_what_the_file_says_and_a_light_one_takes_its_share_of_the_steps_only() {
    use crate::config::{FADE_DEFAULT, FADE_STEPS, fade_amount_of};
    let (dark, light) = cursio_looks();
    for said in [0.0, 0.1, 0.2, 0.3, 0.45, 0.5, 0.6, 0.8, 1.5, f32::NAN] {
        assert_eq!(amount_in(&dark, said), fade_amount_of(said), "a dark look takes the number as the file says it: {said}");
    }
    for (name, step) in FADE_STEPS {
        let by = amount_in(&light, step);
        assert!(by < step && (by - step * light.fade_reach()).abs() < 1e-6, "the step {name} ({step}) comes to its share in a light look, {by}");
        assert!(by >= 0.1, "and it stays a fade that is seen (`FADE_LEAST` is 0.1): {by}");
    }
    assert!((amount_in(&light, FADE_DEFAULT) - 0.18).abs() < 1e-6, "the default of a light look: {}", amount_in(&light, FADE_DEFAULT));
    for said in [0.1, 0.15, 0.25, 0.4, 0.45, 0.5, 0.7, 0.8] {
        assert_eq!(amount_in(&light, said), said, "a number that the person wrote himself is not a step and is never moved: {said}");
    }
}

/// What an ink reads as over `pane` once the part of the pane that holds it is faded by `amount`: it is drawn at `1 - amount` of its own alpha, the way `look_at_the_panes` asks for it.
fn read_when_faded(ink: gpui_kit::Hsla, pane: gpui_kit::Hsla, amount: f32) -> f32 {
    crate::theme::contrast(crate::theme::over(gpui_kit::Hsla { a: ink.a * (1.0 - amount), ..ink }, pane), pane)
}

/// The grain a look's quiet inks are made in: `theme::firm` raises an ink's alpha by this much at a time until it
/// reads its floor on every surface it lies on, so two looks' readings can only agree to about one step's worth.
const INK_STEP: f32 = 0.02;

#[test]
fn a_pane_that_is_not_in_front_keeps_its_words_in_a_light_look_as_in_a_dark_one_at_the_default() {
    use crate::glass_style::{Platform, Strength};
    use crate::theme::{Theme, over, to_hsla, typical_desktop};
    let (dark, light) = cursio_looks();
    let pane = |theme: &Theme| if theme.glass { theme.pane_over(theme.held_desktop(typical_desktop())) } else { over(theme.card, to_hsla(theme.term.bg)) };
    let looks = [
        ("Classic", dark, light),
        ("the Glass of a Mac", dark.glassy_on(Platform::Mac, Strength::Calm), light.glassy_on(Platform::Mac, Strength::Calm)),
        ("the Glass of macOS 26", dark.glassy_on(Platform::MacTinted, Strength::Calm), light.glassy_on(Platform::MacTinted, Strength::Calm)),
    ];
    let mut wrong = Vec::new();
    for (name, dark, light) in looks {
        let (by_dark, by_light) = (amount_in(&dark, crate::config::FADE_DEFAULT), amount_in(&light, crate::config::FADE_DEFAULT));
        let inks = |theme: &Theme| [("the words", theme.text), ("the quiet words", theme.text_dim), ("the faintest words", theme.text_faint), ("a glyph at rest", theme.chrome_rest)];
        for ((what, was), (_, now)) in inks(&dark).into_iter().zip(inks(&light)) {
            let (dark_reads, light_reads) = (read_when_faded(was, pane(&dark), by_dark), read_when_faded(now, pane(&light), by_light));
            // As much as a dark look keeps, up to the 4.5 that words are asked: the primary ink of a light look is not a brighter white and reads less than a dark look's on the same fade, and that is no fault.
            // Held to the new fact: a look makes its inks on its own surfaces, one `INK_STEP` of alpha at a time, so when a
            // surface is changed on purpose (the picked row of Light was made softer) its quiet inks move by a step and
            // the two looks part by what a step is worth. That grain is no fault; more than a step is a light look gone flatter.
            let grain = light_reads - read_when_faded(gpui_kit::Hsla { a: now.a - INK_STEP, ..now }, pane(&light), by_light);
            if light_reads < dark_reads.min(4.5) - grain {
                wrong.push(format!("{name}: {what} of a pane that is not in front read {light_reads:.2} to 1 in a light look and {dark_reads:.2} in a dark one"));
            }
        }
    }
    assert!(wrong.is_empty(), "a light look is flatter than a dark one on a pane that is not in front:\n{}", wrong.join("\n"));
}
