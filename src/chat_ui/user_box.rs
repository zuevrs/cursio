//! The box that holds what the user said, as plain data and plain functions, so that it is tested without a window (`chat_ui::user_row`
//! draws it): when his words are too long to be shown whole, the room that the corner of the box (the time, Copy and the arrow back)
//! takes from the last line of the words, and whether the corner is there for good. (A conversation that is taken back lets go of the
//! boxes that were opened, as it does of every disclosure: the list takes it for one that began again, see `ChatView::sync`.)

use super::{PROSE, PROSE_LINE, READABLE, S4, STRIP, dim};
use crate::chat::Item;
use crate::design::{self, Tone};
use crate::scale::px;
use crate::theme::{SELECTED_STEP, Theme, contrast, mix, over};
use gpui_kit::{BoxShadow, Hsla, point};

/// How many lines of his words the box shows while it is cut: three and a half, as Cursor's does. The half line, faded into the box,
/// is what says that there is more.
pub(super) const CUT_LINES: f32 = 3.5;

/// How high his words are while the box is cut: 68 points.
pub(super) const CUT_HEIGHT: f32 = PROSE * PROSE_LINE * CUT_LINES;

/// How high the fade is, in the words, above the place where they are cut. The box's own padding below it is the same tone, whole.
pub(super) const FADE: f32 = 24.0;

/// The room that the box leaves at its left, so that it is as wide as the column but for this. It is the column's own margin (`S4`: each
/// row of the list is set in by it) once on each side, 32 points, which is also the least that Cursor keeps (`max(32px, ...)`). The box
/// stands at the right edge, so all of the room is at its left, and a pane that is narrow loses nothing more than this.
pub(super) const INSET: f32 = 2.0 * S4;

/// How wide the corner of the box is, at the most: the time of day (`META` words, 40 points with the room round them) and three round
/// buttons of `STRIP` with the 2 points between them (`chat_msgs::actions` gives his message three while the agent is idle: Copy, Quote,
/// and the arrow back). The words keep this much clear at the end of their last line. It is one number for every state, so that the
/// words do not wrap again when the agent begins its turn and the arrow goes.
pub(super) const CORNER_ROOM: f32 = 40.0 + 3.0 * STRIP + 2.0 * 2.0;

/// The most characters of the prose that a line of the box holds, in the widest column there is: `COLUMN` less the inset and the box's
/// padding of `S3` on each side is 724 points, and the narrowest characters of the prose font (an `i`, a `t`, a space) are 5.2 points at
/// 13. See `user_fold`.
const LINE_CHARS: usize = 140;

/// What the corner's room is spent in at the end of the words: an em space is as wide as the type is high, in any font that has it, and
/// the library wraps a line between one such character and the next (it breaks a line before any character that is no letter and no
/// space), so the run is not held together. See `with_corner_room`.
const EM_SPACE: char = '\u{2003}';

/// How many lines his words take, at the least: each line that he ended by hand is one, and a line of more than `LINE_CHARS` characters
/// takes as many as it needs.
fn lines_at_least(words: &str) -> usize {
    words.trim_end().lines().map(|line| line.chars().count().div_ceil(LINE_CHARS).max(1)).sum()
}

/// Whether his words are too long to be shown whole: more than three and a half lines (`CUT_LINES`), so that the box is cut and a press
/// on it opens it.
///
/// A rule of the words alone, and not a measure of the text as it is laid out, on purpose. The list builds a row before it knows how wide
/// the column is, and what is decided here changes what is drawn (the cut, the fade, what a press does), so it has to be the same in every
/// pane. It is made never to say "long" of words that the widest column shows in fewer than four lines (`LINE_CHARS` is the most that such
/// a line holds), so a box is never faded that has nothing under its fade. The words that a narrow pane wraps into more lines than are
/// counted here are not cut there: they are shown whole, as every message of his was before.
pub(super) fn user_fold(words: &str) -> bool {
    lines_at_least(words) as f32 > CUT_LINES
}

/// His words, set so that the last line of them leaves the room that the corner of the box needs at the bottom right, where the time,
/// Copy and the arrow stand over it. There is no way in the library to float a box into the end of a line, so the words end in a run of
/// em spaces as wide as the corner: where the last line has that much room left, the run is on it; where it has not, the run wraps to a
/// line of its own, which is where the corner then stands, clear of the words. Trailing blank lines are let go: the corner has the last line.
pub(super) fn with_corner_room(words: &str) -> String {
    let mut set = words.trim_end().to_string();
    set.extend(std::iter::repeat_n(EM_SPACE, (CORNER_ROOM / PROSE).ceil() as usize));
    set
}

/// The name by which the open state of the box at `ix` is kept among what the user opened (`ChatView::toggle`), and by which a script
/// knows its press target.
pub(super) fn key(ix: usize) -> String {
    format!("user-{ix}")
}

/// Whether the message at `ix` is the one that began the last turn that is over: the last thing that the user said (a message that waits
/// is not yet said) is it, and a footer ends the turn that follows. The corner of its box is there for good, as the buttons under the last
/// answer are, where the corner of the others shows when the pointer is on them.
pub(super) fn begins_last_turn(items: &[Item], ix: usize) -> bool {
    items.iter().rposition(|item| matches!(item, Item::User { queued: false, .. })) == Some(ix)
        && items[ix + 1..].iter().any(|item| matches!(item, Item::Footer { .. }))
}

// ---- the tone of the box --------------------------------------------------------------------------------------------------------

/// How plainly his box must stand out from the pane, as the web counts contrast: a step of tone that is seen at a glance and not found
/// by looking for it. The lit step of 10 per cent that the box had was 1.28 to 1 of the pane in the darkest scheme and 1.20 to 1.23 in
/// the light ones, which is where his words were seen to merge with the pane; 1.27 is where the dark ones already were, so that only the
/// light ones move (see `step`).
pub(super) const TOLD: f32 = 1.27;

/// How much more than at rest the box is lit while the pointer is on one that can be edited, and the buttons of its corner when they are
/// pointed at: the step that `design` puts between one state and the next (`PRESSED_STEP` less `SELECTED_STEP`).
const POINTED: f32 = 0.05;

/// The most that the box is lit: past it a light box would be a grey slab and not a step.
const MOST_STEP: f32 = 0.18;

/// How strong the edge of a box in glass is: a tenth of the text's colour, a hairline just inside the box.
const EDGE: f32 = 0.10;

/// The colour of the pane that the box lies on, the terminal's own in every scheme.
fn pane_of(theme: &Theme) -> Hsla {
    crate::theme::to_hsla(theme.term.bg)
}

/// The tone that the box is a step of: the raised tone, solid (a window that is see-through lets the desktop through the pane, and the
/// box lets none through).
fn base_of(theme: &Theme) -> Hsla {
    Hsla { a: 1.0, ..design::fill(theme, Tone::Raised) }
}

/// How far towards the text the box is lit from the pane: the step that every card has (`SELECTED_STEP`) where that tells the box from the
/// pane (`TOLD`), and the least more that does where it does not (the light schemes, whose text is a dark colour on a pale ground and
/// whose steps are the smaller for it), no more than `MOST_STEP`. Over glass the pane is see-through, so that no step of tone is the same on
/// every desktop: there the step stays what it was and the box has an edge (`edge`).
pub(super) fn step(theme: &Theme) -> f32 {
    if theme.glass {
        return SELECTED_STEP;
    }
    let (pane, base) = (pane_of(theme), base_of(theme));
    (0..)
        .map(|n| SELECTED_STEP + n as f32 * 0.01)
        .take_while(|step| *step <= MOST_STEP)
        .find(|step| contrast(mix(base, theme.text, *step), pane) >= TOLD)
        .unwrap_or(MOST_STEP)
}

/// What the box is filled with.
pub(super) fn ground(theme: &Theme) -> Hsla {
    mix(base_of(theme), theme.text, step(theme))
}

/// What the box is filled with while the pointer is on one that can be edited, and what a button in its corner is lit with.
pub(super) fn pointed(theme: &Theme) -> Hsla {
    mix(base_of(theme), theme.text, step(theme) + POINTED)
}

/// The edge that a box has in a window that is see-through, where a step of tone alone is lost on some desktops: a colour for a
/// hairline just inside the box (`edge_shadow`), or nothing.
pub(super) fn edge(theme: &Theme) -> Option<Hsla> {
    theme.glass.then(|| Hsla { a: EDGE, ..theme.text })
}

/// The edge as a shadow that lies inside the box, a point wide, and takes no room: none where the box has no edge.
pub(super) fn edge_shadow(theme: &Theme) -> Vec<BoxShadow> {
    edge(theme)
        .map(|color| BoxShadow { color, offset: point(px(0.0), px(0.0)), blur_radius: px(0.0), spread_radius: px(1.0), inset: true })
        .into_iter()
        .collect()
}

/// The colours that the fade of a cut box runs between: the box's own tone, clear and whole, so that it ends where the box goes on.
pub(super) fn fade(theme: &Theme) -> (Hsla, Hsla) {
    let ground = ground(theme);
    (design::fade(ground, 0.0), ground)
}

/// The theme that the corner of the box is set in: its quiet words are moved towards the text as far as they must be to read on the box,
/// which is darker than the pane in a light scheme.
pub(super) fn corner_theme(theme: Theme) -> Theme {
    let ground = ground(&theme);
    let quiet = dim(theme);
    let ink = (0..=10).map(|n| mix(quiet, theme.text, n as f32 / 10.0)).find(|ink| contrast(over(*ink, ground), ground) >= READABLE).unwrap_or(theme.text);
    Theme { text_dim: ink, ..theme }
}

#[cfg(test)]
mod tests {
    use super::super::{COLUMN, S2};
    use super::*;
    use crate::chat::How;

    fn lines(count: usize) -> String {
        (1..=count).map(|n| format!("line {n}")).collect::<Vec<_>>().join("\n")
    }

    #[test]
    fn words_are_cut_when_they_take_more_than_three_and_a_half_lines() {
        assert!(!user_fold(""));
        assert!(!user_fold("fix the build"));
        assert!(!user_fold(&lines(3)), "three lines are shown whole");
        assert!(user_fold(&lines(4)), "a fourth line is more than the half line that the cut leaves");
        assert!(user_fold(&lines(40)));
        // Blank lines are lines too, and the ones at the end are not: they are let go.
        assert!(user_fold("a\n\n\nb"));
        assert!(!user_fold("a\nb\nc\n\n\n"));
        assert!(!user_fold("a\nb\nc\n   \n"));
    }

    #[test]
    fn a_line_longer_than_a_line_of_the_widest_column_counts_as_the_lines_it_needs() {
        let line = |chars: usize| "word ".repeat(chars / 5 + 1).chars().take(chars).collect::<String>();
        assert!(!user_fold(&line(LINE_CHARS)), "one full line is one line");
        assert!(!user_fold(&line(LINE_CHARS * 3)), "three full lines are three");
        assert!(user_fold(&line(LINE_CHARS * 3 + 1)), "a character past the third is a fourth");
        assert!(user_fold(&format!("{}\nand then\nthis", line(LINE_CHARS * 2 + 1))), "a hard line break is a line of its own");
    }

    #[test]
    fn what_is_counted_is_characters_and_not_bytes() {
        // 140 characters of 3 bytes each are one line of the box; counted by bytes they would be three.
        assert!(!user_fold(&"\u{3042}".repeat(LINE_CHARS)));
        assert!(!user_fold("\u{1F600}\n\u{1F600}\n\u{1F600}"));
    }

    #[test]
    fn the_cut_is_three_and_a_half_lines_of_the_prose_which_is_68_points() {
        assert_eq!(CUT_LINES, 3.5);
        assert!((CUT_HEIGHT - 68.25).abs() < 1e-4, "{CUT_HEIGHT}");
        const { assert!(FADE < CUT_HEIGHT && FADE > PROSE * PROSE_LINE, "the fade takes most of the last line and not the lines above it") };
    }

    #[test]
    fn the_inset_is_the_margin_of_the_column_on_both_sides_and_what_is_left_holds_the_words() {
        assert_eq!(INSET, 32.0);
        assert_eq!(INSET, 2.0 * S4, "the column's own padding, once on each side");
        // The narrowest pane that is looked at is 360 points; its column is 360 less the margin on each side, and the box is that less the inset.
        let box_at_360 = 360.0 - 2.0 * S4 - INSET;
        assert!(box_at_360 > CORNER_ROOM + 2.0 * S2, "a box of {box_at_360} points holds its corner and some words");
        assert!(COLUMN - INSET > box_at_360);
    }

    #[test]
    fn the_last_line_leaves_the_room_of_the_corner_and_nothing_else_changes() {
        let set = with_corner_room("fix the build");
        let room = set.chars().rev().take_while(|c| *c == EM_SPACE).count();
        assert_eq!(set.trim_end_matches(EM_SPACE), "fix the build");
        assert!(room as f32 * PROSE >= CORNER_ROOM, "{room} em spaces are {} points; the corner needs {CORNER_ROOM}", room as f32 * PROSE);
        assert!((room as f32 - 1.0) * PROSE < CORNER_ROOM, "and not a space more than it takes");
        // Blank lines at the end are let go so that the corner is on the last line of words, and the lines inside are kept as they are.
        assert_eq!(with_corner_room("a\n\nb\n\n\n"), with_corner_room("a\n\nb"));
        assert!(with_corner_room("a\n\nb").starts_with("a\n\nb"));
        assert_eq!(with_corner_room("").trim_end_matches(EM_SPACE), "");
    }

    #[test]
    fn the_corner_is_wide_enough_for_the_time_and_the_longest_list_of_buttons_that_a_message_of_his_has() {
        use crate::chat_msgs::{Now, actions};
        let his = Item::User { text: "hi".into(), queued: false, files: Vec::new() };
        let most = [Now { open: true, busy: false, can_fork: false }, Now { open: true, busy: false, can_fork: true }]
            .into_iter()
            .map(|now| actions(&his, false, now).len())
            .max()
            .unwrap();
        let wanted = 40.0 + most as f32 * STRIP + (most as f32 - 1.0) * 2.0;
        assert!(CORNER_ROOM >= wanted, "the corner needs {wanted} for {most} buttons and the time, and is given {CORNER_ROOM}");
    }

    #[test]
    fn the_corner_is_there_for_good_only_on_the_message_that_began_the_last_turn_that_is_over() {
        let said = |text: &str| Item::User { text: text.into(), queued: false, files: Vec::new() };
        let waits = |text: &str| Item::User { text: text.into(), queued: true, files: Vec::new() };
        let footer = || Item::Footer { how: How::Fine, words: "done".into(), secs: 1 };
        let items = vec![said("one"), Item::Said("a".into()), footer(), said("two"), Item::Said("b".into()), footer()];
        assert!(!begins_last_turn(&items, 0), "an older turn: the corner shows when it is pointed at");
        assert!(begins_last_turn(&items, 3));
        assert!(!begins_last_turn(&items, 1), "an answer is no message of his");
        // A turn that goes on has no footer yet: nothing is for good while the agent works.
        let going = vec![said("one"), Item::Said("a".into()), footer(), said("two"), Item::Said("b".into())];
        assert!(!begins_last_turn(&going, 3));
        // A message that waits is not yet said: the last turn is still the one before it.
        let waiting = vec![said("one"), Item::Said("a".into()), footer(), waits("later")];
        assert!(begins_last_turn(&waiting, 0));
        assert!(!begins_last_turn(&waiting, 3));
        assert!(!begins_last_turn(&[], 0));
    }

    #[test]
    fn the_key_of_an_open_box_is_by_the_place_of_its_message() {
        assert_eq!(key(12), "user-12");
        assert_ne!(key(1), key(11));
    }

    use crate::theme::schemes;
    use gpui_kit::{black, white};

    fn hex(color: Hsla) -> String {
        let rgb = color.to_rgb();
        let part = |value: f32| (value * 255.0).round().clamp(0.0, 255.0) as u8;
        format!("{:02x}{:02x}{:02x}", part(rgb.r), part(rgb.g), part(rgb.b))
    }

    /// Every look that there is: each of the schemes as it is and in a window that is see-through.
    fn looks() -> Vec<(String, Theme)> {
        schemes::all()
            .iter()
            .flat_map(|scheme| {
                let theme = Theme::from_scheme(scheme);
                [(scheme.name.to_string(), theme), (format!("{} (glass)", scheme.name), theme.glassy())]
            })
            .collect()
    }

    /// The desktops that a see-through pane may lie over: black, a middle grey, white.
    fn desktops() -> [Hsla; 3] {
        [black(), mix(black(), white(), 0.5), white()]
    }

    fn pane_of(theme: &Theme) -> Hsla {
        crate::theme::to_hsla(theme.term.bg)
    }

    #[test]
    fn his_box_is_told_from_the_pane_by_its_tone_in_every_scheme() {
        for (name, theme) in looks().iter().filter(|(_, theme)| !theme.glass) {
            let seen = contrast(ground(theme), pane_of(theme));
            assert!(seen >= TOLD, "{name}: the box is {seen:.3} to 1 of the pane, under {TOLD}");
            assert!(contrast(ground(theme), pane_of(theme)) < 1.6, "{name}: a step, and no slab: {seen:.3}");
        }
    }

    #[test]
    fn a_scheme_whose_box_was_clear_already_keeps_the_box_it_had() {
        for (name, theme) in looks().iter().filter(|(_, theme)| !theme.glass) {
            let before = design::selected(theme, Tone::Raised);
            if contrast(before, pane_of(theme)) >= TOLD {
                assert_eq!(ground(theme), before, "{name}: nothing is changed where nothing was wrong");
            }
        }
    }

    #[test]
    fn in_a_window_that_is_see_through_the_box_or_its_edge_is_told_on_every_desktop() {
        for (name, theme) in looks().iter().filter(|(_, theme)| theme.glass) {
            for desktop in desktops() {
                let pane = over(theme.card, desktop);
                let tone = contrast(ground(theme), pane);
                let edge = edge(theme).map(|edge| contrast(over(edge, ground(theme)), pane)).unwrap_or(1.0);
                assert!(tone.max(edge) >= GLASS_TOLD, "{name}: over {} the tone is {tone:.3} and the edge {edge:.3}, under {GLASS_TOLD}", hex(desktop));
            }
        }
    }

    /// The least that the box or its edge is told by over a see-through pane, whatever is behind the window.
    const GLASS_TOLD: f32 = 1.10;

    #[test]
    fn the_edge_is_a_calm_hairline_of_the_text_in_glass_only() {
        for (name, theme) in looks() {
            match edge(&theme) {
                Some(edge) => {
                    assert!(theme.glass, "{name}: a window that is not see-through needs no edge");
                    assert!(edge.a > 0.0 && edge.a <= 0.14, "{name}: calm, and no frame: {}", edge.a);
                    assert_eq!((edge.h, edge.s, edge.l), (theme.text.h, theme.text.s, theme.text.l), "{name}: the colour of the text, no accent");
                }
                None => assert!(!theme.glass, "{name}: glass has its edge"),
            }
        }
    }

    #[test]
    fn the_box_that_is_pointed_at_is_lit_past_its_rest_in_every_look() {
        for (name, theme) in looks() {
            let seen = contrast(pointed(&theme), ground(&theme));
            assert!(seen >= 1.04, "{name}: pointed at it is {seen:.3} to 1 of what it was");
        }
    }

    #[test]
    fn the_fade_of_a_cut_box_ends_in_the_tone_of_the_box_and_starts_clear() {
        for (name, theme) in looks() {
            let (from, to) = fade(&theme);
            assert_eq!(to, ground(&theme), "{name}: it ends in the box's own tone");
            assert_eq!((from.h, from.s, from.l, from.a), (to.h, to.s, to.l, 0.0), "{name}: it starts as the same tone, clear");
        }
    }

    #[test]
    fn the_quiet_words_of_the_corner_read_on_the_box_in_every_look() {
        for (name, theme) in looks() {
            let seen = contrast(over(super::super::dim(corner_theme(theme)), ground(&theme)), ground(&theme));
            assert!(seen >= super::super::READABLE, "{name}: the words of the corner are {seen:.2} to 1 of the box");
        }
    }

    /// The numbers of the report, one line for each look: `cargo test --release --features offscreen table_of_the_box -- --ignored --nocapture`.
    #[test]
    #[ignore = "prints the table of the contrast of the box for the report"]
    fn table_of_the_box_in_every_look() {
        fn lab(color: Hsla) -> [f32; 3] {
            let rgb = color.to_rgb();
            let line = |part: f32| if part <= 0.04045 { part / 12.92 } else { ((part + 0.055) / 1.055).powf(2.4) };
            let (r, g, b) = (line(rgb.r), line(rgb.g), line(rgb.b));
            let (x, y, z) = ((0.4124 * r + 0.3576 * g + 0.1805 * b) / 0.95047, 0.2126 * r + 0.7152 * g + 0.0722 * b, (0.0193 * r + 0.1192 * g + 0.9505 * b) / 1.08883);
            let f = |t: f32| if t > 0.008856 { t.cbrt() } else { 7.787 * t + 16.0 / 116.0 };
            [116.0 * f(y) - 16.0, 500.0 * (f(x) - f(y)), 200.0 * (f(y) - f(z))]
        }
        fn delta_e(a: Hsla, b: Hsla) -> f32 {
            let (a, b) = (lab(a), lab(b));
            ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
        }
        for (name, theme) in looks() {
            let (before, after) = (design::selected(&theme, Tone::Raised), ground(&theme));
            if theme.glass {
                for (what, desktop) in ["black", "grey", "white"].into_iter().zip(desktops()) {
                    let pane = over(theme.card, desktop);
                    let ring = edge(&theme).map(|edge| over(edge, after));
                    println!(
                        "{name:<30} on {what:<5} pane {} box {} old {:.3} new {:.3} dE {:.1} edge {}",
                        hex(pane),
                        hex(after),
                        contrast(before, pane),
                        contrast(after, pane),
                        delta_e(after, pane),
                        ring.map(|ring| format!("{:.3} dE {:.1}", contrast(ring, pane), delta_e(ring, pane))).unwrap_or_else(|| "none".into())
                    );
                }
            } else {
                let pane = pane_of(&theme);
                println!(
                    "{name:<30} pane {} box {} -> {} step {:.2} -> {:.2}  old {:.3} new {:.3} dE {:.1} -> {:.1}",
                    hex(pane),
                    hex(before),
                    hex(after),
                    SELECTED_STEP,
                    step(&theme),
                    contrast(before, pane),
                    contrast(after, pane),
                    delta_e(before, pane),
                    delta_e(after, pane)
                );
            }
        }
    }
}
