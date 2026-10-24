//! The second line of a vertical tab (`Needs you`, `Failed ...`) is WORDS, 11.5 points of them, and says it in the colour of a state's words: `warn` for what
//! asks for the person, `danger` for what failed. It was in `Status::colour`, the colour of the status DOT (`waiting` is made to be seen at 3 to 1: in Cursio
//! Light it read under 4.5 to 1 on the sidebar). `second_line_ink` is the one place that says it, and `look_rules` refuses a dot's colour to `text_color`.
//! The words of a failure were already in `danger`, a colour made for words and the same as the failure's dot, so they do not change.
//!
//! What the words are read at is what the theme holds them to: 4.5 to 1 on the sidebar and on the ground, at rest and pointed at (`Theme::from_scheme` makes
//! `warn`, `ok` and `danger` readable on those). On the other fills of a row (pressed, the row a drop would go under, the pill of the tab in front) a dark scheme
//! holds no state word to anything, and the line is held to what it can be there, which is better than its dot and at least the 3 to 1 that a mark has. The light
//! schemes hold them to 4.5 to 1 on those fills too (`scheme_contrast`): in Cursio Light `warn` read 3.8 to 4.4 there until `build19_light_contrast` made the three
//! inks one step deeper, so the line is held to words' floor in a light scheme.

use super::*;
use crate::rail::Look;
use crate::theme::{Appearance, contrast, mix, over, schemes, to_hsla};
use gpui_kit::{Hsla, black};

/// What a word is read at (WCAG 1.4.3).
const WORDS: f32 = 4.5;
/// What a mark is seen at (WCAG 1.4.11): the least that the dot of the same state is held to.
const MARKS: f32 = 3.0;

/// What a row stands on at rest and when it is pointed at: the sidebar's fill and the ground of the window, each bare and with the wash of what is pointed at over it.
fn resting(theme: &Theme) -> Vec<(String, Hsla)> {
    let mut found = Vec::new();
    for (base_name, base) in [("the sidebar", theme.sidebar), ("the ground", Hsla { a: 1.0, ..design::fill(theme, Tone::Ground) })] {
        found.push((base_name.to_string(), base));
        found.push((format!("a row pointed at on {base_name}"), design::hover_over(theme, base)));
    }
    found
}

/// What a row stands on in its other states: the press over the sidebar and over the ground, the fill of the row that a drop would go under, and the middle of
/// the pill of the tab in front, where the second line stands (as `theme::tests` has it: the pill half way down, over the bar as the pill's own shadow has darkened it).
fn lit(theme: &Theme) -> Vec<(String, Hsla)> {
    let pill = design::picked_look(theme);
    let bar = to_hsla(theme.term.bg);
    let shaded = over(Hsla { a: pill.shadow.color.a, ..black() }, bar);
    vec![
        ("a row pressed on the sidebar".to_string(), design::pressed_over(theme, theme.sidebar)),
        ("a row pressed on the ground".to_string(), design::pressed_over(theme, Hsla { a: 1.0, ..design::fill(theme, Tone::Ground) })),
        ("a row that a drop would go under".to_string(), design::selected(theme, Tone::Ground)),
        ("the middle of the pill of the tab in front".to_string(), over(mix(pill.top, pill.bottom, 0.5), shaded)),
    ]
}

#[test]
fn the_second_line_of_a_tab_that_asks_is_in_warn_one_that_failed_in_danger_and_every_other_is_quiet() {
    for scheme in schemes::all() {
        let theme = Theme::from_scheme(scheme);
        let name = scheme.name;
        assert_eq!(second_line_ink(Some(mark::Status::Needs), theme), theme.warn, "{name}: what asks for the person is in `warn`");
        assert_eq!(second_line_ink(Some(mark::Status::Failed), theme), theme.danger, "{name}: what failed is in `danger`");
        for quiet in [Some(mark::Status::Unseen), Some(mark::Status::Working), None] {
            assert_eq!(second_line_ink(quiet, theme), theme.text_dim, "{name}: {quiet:?} has the quiet line");
        }
        assert_ne!(second_line_ink(Some(mark::Status::Needs), theme), theme.waiting, "{name}: `waiting` is the colour of a dot and is not said in words");
    }
}

#[test]
fn a_row_says_it_through_the_status_that_its_agent_stands_in() {
    for scheme in schemes::all() {
        let theme = Theme::from_scheme(scheme);
        let name = scheme.name;
        let ink = |look, unread| second_line_ink(mark::Status::of(look, unread), theme);
        assert_eq!(ink(Look::Waiting, false), theme.warn, "{name}: an agent that asks");
        assert_eq!(ink(Look::Waiting, true), theme.warn, "{name}: and one that asked while the person was away");
        assert_eq!(ink(Look::Error, true), theme.danger, "{name}: an agent that failed");
        assert_eq!(ink(Look::Done, true), theme.text_dim, "{name}: what finished while the person was away has the quiet line, and the green dot");
        assert_eq!(ink(Look::Working, false), theme.text_dim, "{name}: what works");
        assert_eq!(ink(Look::Idle, false), theme.text_dim, "{name}: what is idle");
    }
}

#[test]
fn the_second_line_that_asks_or_failed_is_read_at_rest_and_pointed_at_on_the_sidebar_and_the_ground_in_every_scheme() {
    for scheme in schemes::all() {
        let theme = Theme::from_scheme(scheme);
        for status in [mark::Status::Needs, mark::Status::Failed] {
            let ink = second_line_ink(Some(status), theme);
            for (ground_name, ground) in resting(&theme) {
                let seen = contrast(over(ink, ground), ground);
                assert!(seen >= WORDS, "{}: the second line of a tab that {status:?} on {ground_name} reads {seen:.2} to 1 and words need {WORDS}", scheme.name);
            }
        }
    }
}

#[test]
fn on_the_other_fills_of_a_row_the_line_that_asks_reads_better_than_its_dot_would_and_as_words_are_read_in_a_light_scheme_and_as_a_mark_is_seen_in_a_dark_one() {
    for scheme in schemes::all() {
        let theme = Theme::from_scheme(scheme);
        let ink = second_line_ink(Some(mark::Status::Needs), theme);
        // Words' floor in a light scheme (`build19_light_contrast`), a mark's in a dark one, where the theme holds no state word to these fills.
        let least = if theme.appearance == Appearance::Light { WORDS } else { MARKS };
        for (ground_name, ground) in lit(&theme) {
            let (words, dot) = (contrast(over(ink, ground), ground), contrast(theme.waiting, ground));
            assert!(words > dot, "{}: on {ground_name} the line reads {words:.2} to 1 and the dot's colour would read {dot:.2}", scheme.name);
            assert!(words >= least, "{}: on {ground_name} the line reads {words:.2} to 1, under the {least} that it is held to", scheme.name);
        }
    }
}

#[test]
fn in_cursio_light_a_tab_that_asks_has_the_deeper_amber_and_it_reads_on_the_sidebar_where_the_dots_orange_does_not() {
    let light = Theme::new(Appearance::Light);
    let ink = second_line_ink(Some(mark::Status::Needs), light);
    assert!(ink.l < light.waiting.l, "deeper than the dot on a light ground: {} against {}", ink.l, light.waiting.l);
    for (ground_name, ground) in resting(&light) {
        let (words, dot) = (contrast(ink, ground), contrast(light.waiting, ground));
        assert!(words >= WORDS, "on {ground_name} the line reads {words:.2} to 1");
        assert!(dot < WORDS, "on {ground_name} the dot's orange read {dot:.2} to 1: it was made to be seen, and not to be read");
    }
}
