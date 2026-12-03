//! The thing of a row, as Cursor reads its rows in two levels: what a verb was done to, and the time or the count after it, are in the faint ink of the theme, a step quieter than the verb's.
//! The faint ink is fitted to read 4.5 to 1 on every ground (`theme::FAINT_LEAST`), so it is no less a word than the quiet one; `rich::thing_ink` takes it where it is quieter than the verb's own
//! step over the pane and keeps the verb's ink where it is not, so that no look is made louder by it. What the window draws of it is `window_tests/rows_two_levels.rs`; here are the inks of every
//! scheme in the ways a window wears it, and the numbers of the two looks of Cursio.

use super::*;
use crate::backdrop::Backdrop;
use crate::glass_style::{Platform, Strength};
use crate::theme::ink_ladder_tests::level;
use crate::theme::FAINT_LEAST;

/// One scheme in the ways a window wears it: its own colours, on Mica, and in the glass of a Mac and of a Mac with macOS 26.
fn worn(scheme: &crate::theme::Scheme) -> Vec<(String, Theme)> {
    let plain = Theme::from_scheme(scheme);
    vec![
        (format!("{} in Classic", scheme.name), plain),
        (format!("{} on Mica", scheme.name), plain.on(Backdrop::Mica)),
        (format!("{} in the glass of a Mac", scheme.name), plain.glassy_on(Platform::Mac, Strength::Calm)),
        (format!("{} in the glass of macOS 26", scheme.name), plain.glassy_on(Platform::MacTinted, Strength::Calm)),
    ]
}

#[test]
fn the_thing_of_a_row_is_the_faint_ink_where_that_is_quieter_than_the_verb_and_the_verbs_own_ink_where_it_is_not_in_every_scheme() {
    let mut kept: Vec<String> = Vec::new();
    for scheme in crate::theme::schemes::all() {
        for (name, theme) in worn(scheme) {
            let (verb, faint, thing, on) = (code_blocks::dim(theme), theme.text_faint, rich::thing_ink(theme), code_blocks::pane(theme));
            if code_blocks::contrast(faint, on) < code_blocks::contrast(verb, on) {
                assert_eq!(thing, faint, "{name}: the faint ink is quieter than the verb's, so it is the thing's");
                assert!(code_blocks::contrast(thing, on) >= FAINT_LEAST - 0.01, "{name}: the thing is words and reads at {FAINT_LEAST} to 1 on the pane: {:.2}", code_blocks::contrast(thing, on));
            } else {
                assert_eq!(thing, verb, "{name}: a faint ink that is not quieter than the verb's leaves the row as it was");
                kept.push(name);
            }
        }
    }
    // The looks that keep the one level they had, if there are any, are told here for the report; Cursio's two looks are never among them.
    eprintln!("looks whose faint ink is not quieter than the verb's, so that their rows keep one level: {kept:?}");
    assert!(kept.iter().all(|name| !name.starts_with("Cursio ")), "Cursio's own looks have the two levels: {kept:?}");
}

#[test]
fn the_three_inks_of_cursio_dark_and_cursio_light_step_down_from_the_text_to_the_verb_and_to_the_thing_and_the_numbers_are_told() {
    for appearance in [Appearance::Dark, Appearance::Light] {
        let theme = Theme::new(appearance);
        let dark = appearance == Appearance::Dark;
        let on = code_blocks::pane(theme);
        let (text, verb, thing) = (level(theme.text, on, dark), level(code_blocks::dim(theme), on, dark), level(rich::thing_ink(theme), on, dark));
        eprintln!("{appearance:?}: over the pane the text stands at {text:.0}, the verb of a row at {verb:.0} and its thing at {thing:.0} of 255 (louder is more)");
        assert!(text > verb && verb > thing, "{appearance:?}: text {text:.0}, verb {verb:.0}, thing {thing:.0}: each is quieter than the one before");
        assert_eq!(rich::thing_ink(theme), theme.text_faint, "{appearance:?}: the thing is the faint ink of the theme and no new colour");
        assert_ne!(code_blocks::dim(theme), theme.text_faint, "{appearance:?}: the verb and the thing are two inks");
    }
}

#[test]
fn the_two_levels_of_a_thought_are_the_words_of_its_row_cut_in_two_and_never_other_words() {
    use std::time::Duration;
    for thinking in [true, false] {
        for title in [None, Some("Mapping the loader")] {
            for took in [None, Some(Duration::from_millis(100)), Some(Duration::from_secs(4)), Some(Duration::from_secs(100))] {
                let words = rows::thought_words(thinking, took, title);
                let (lead, then) = rows::thought_parts(thinking, took, title);
                let joined = match &then {
                    Some(then) => format!("{lead} {then}"),
                    None => lead.clone(),
                };
                assert_eq!(joined, words, "thinking {thinking}, title {title:?}, took {took:?}: the two levels say what the row says");
                assert!(!lead.is_empty(), "thinking {thinking}, title {title:?}, took {took:?}: the first level has words");
            }
        }
    }
    // Where the cut falls: after the verb, and before the time that comes after a title.
    let secs = |at: u64| Some(Duration::from_secs(at));
    assert_eq!(rows::thought_parts(false, secs(4), None), ("Thought".to_string(), Some(crate::elapsed::took_secs(4))));
    assert_eq!(rows::thought_parts(false, Some(Duration::from_millis(100)), None), ("Thought".to_string(), Some("briefly".to_string())));
    assert_eq!(rows::thought_parts(false, secs(100), None), ("Thought".to_string(), Some(crate::elapsed::took_secs(100))));
    assert_eq!(rows::thought_parts(false, secs(4), Some("Mapping the loader")), ("Mapping the loader".to_string(), Some(crate::elapsed::took_secs(4))));
    assert_eq!(rows::thought_parts(false, None, Some("Mapping the loader")), ("Mapping the loader".to_string(), None));
    assert_eq!(rows::thought_parts(true, None, None), ("Thinking".to_string(), None));
    // MENDED to the new fact (b4864): a thought at work is the one word and has no second level, whatever title it has given itself; the line that it leaves says the title.
    assert_eq!(rows::thought_parts(true, None, Some("Mapping the loader")), rows::thought_parts(true, None, None));
}
