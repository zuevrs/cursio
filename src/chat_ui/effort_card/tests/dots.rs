//! The dots of the stops that the fill has passed (`build86_effort_like_the_video`, e5): the one rule that takes a dot down from the ink that
//! `Colours::dot_over` gives it, what is left of it, and that a stop which lies ahead of the handle is never dimmed. The video's dot over the fill
//! reads about half as bright as one of ours at full ink, and the old line (`PASSED_DOT`, 0.35) could only raise a strength, never lower one.

use crate::chat_ui::effort_card::colours::colours;
use crate::chat_ui::effort_card::paint::{PASSED_SHARE, passed_ink};
use crate::theme::{self, Theme, schemes};
use crate::vendors::{DEFAULT_EFFORT_LOOK, EffortLook};
use gpui_kit::Hsla;

/// The least that a dot the fill has passed reads on the fill where it stands: a decoration (the stop's name is in the head of the block and the keys
/// reach it), so it is not held to the 3 : 1 of a mark, only to being seen.
const PASSED_SEEN: f32 = 1.6;

fn looks() -> Vec<(String, EffortLook)> {
    let mut rows: Vec<(String, EffortLook)> = crate::testkit::vendors::all().iter().map(|&vendor| (format!("{vendor:?}"), vendor.spec().effort_look)).collect();
    rows.push(("the default look".to_string(), DEFAULT_EFFORT_LOOK));
    rows
}

fn themes() -> Vec<(String, Theme)> {
    schemes::all().iter().map(|scheme| (scheme.id.to_string(), Theme::from_scheme(scheme))).collect()
}

#[test]
fn a_dot_keeps_all_of_its_ink_while_the_handle_is_on_it_and_71_in_100_of_it_when_the_handle_is_14_points_beyond_and_dims_only_along_the_way() {
    assert_eq!(passed_ink(0.0), 1.0);
    assert!((PASSED_SHARE - 0.71).abs() < 1e-6 && (passed_ink(1.0) - PASSED_SHARE).abs() < 1e-6, "{}", passed_ink(1.0));
    let mut last = 1.0_f32;
    for k in 0..=100 {
        let share = passed_ink(k as f32 / 100.0);
        assert!(share <= last + 1e-6 && share >= PASSED_SHARE - 1e-6, "{share} after {last} at {k} in 100");
        last = share;
    }
    // Beyond its two ends the share holds: the code asks with a clamped number, and a stop to the right of the handle asks with 0.
    assert_eq!(passed_ink(-3.0), 1.0);
    assert!((passed_ink(9.0) - PASSED_SHARE).abs() < 1e-6);
}

#[test]
fn a_dot_the_fill_has_passed_is_dimmer_than_the_ink_it_had_ahead_and_still_reads_on_the_fill_where_it_stands_on_every_scheme_for_every_look() {
    let mut faults = Vec::new();
    let mut worst = (f32::MAX, String::new());
    for (scheme, theme) in themes() {
        for (who, look) in looks() {
            for place in [0.25_f32, 0.5, 1.0] {
                let palette = colours(&theme, &look, place);
                for k in 0..=8 {
                    let along = k as f32 / 8.0;
                    // MENDED for design49_effort_ascii_track: the dot stands on the strip under the characters (the fill's gradient at half its strength).
                    let ground = palette.strip_ground(along);
                    let ink = palette.dot_over(ground);
                    let passed = Hsla { a: ink.a * passed_ink(1.0), ..ink };
                    assert!(passed.a < ink.a, "{who} on {scheme}: a passed dot has {} of ink and the one ahead {}", passed.a, ink.a);
                    let seen = theme::contrast(theme::over(passed, ground), ground);
                    if seen < worst.0 {
                        worst = (seen, format!("{who} on {scheme} at {place}, {along} of the way along the fill"));
                    }
                    if seen < PASSED_SEEN {
                        faults.push(format!("{who} on {scheme} at {place}: a passed dot reads {seen:.2} : 1 at {along} of the way along the fill"));
                    }
                }
            }
        }
    }
    assert!(faults.is_empty(), "{} places read under {PASSED_SEEN} : 1 (the worst, {:.2} : 1: {})\n{}", faults.len(), worst.0, worst.1, faults.join("\n"));
}
