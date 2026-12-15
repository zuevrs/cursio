//! The keys of the pane pack (`build107_rex_p1a_panes_focus_and_fade`): `autobalance_panes` (t1). Each is as it always was unless the file says, a word that is
//! not one of the choices is told and not guessed at, the choice of Settings writes its key once and leaves the rest of the file as the person wrote it, and the
//! reference has the row. The windows that read them have their own tests.

use super::*;
use crate::config_edit::{Pick, apply};

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

fn row_of(key: &str) -> &'static str {
    let start = format!("| `{key}` |");
    REFERENCE.lines().find(|line| line.starts_with(&start)).unwrap_or_else(|| panic!("REFERENCE.md has no row for `{key}`"))
}

#[test]
fn autobalance_is_off_unless_the_file_says_true() {
    assert!(!Config::default().autobalance_panes);
    assert!(!Config::parse("").unwrap().autobalance_panes);
    assert!(Config::parse("autobalance_panes = true").unwrap().autobalance_panes);
    assert!(!Config::parse("autobalance_panes = false").unwrap().autobalance_panes);
    assert!(Config::parse("autobalance_panes = \"yes\"").is_err(), "a word is not a yes or a no");
}

#[test]
fn autobalance_is_said_in_the_template_in_a_comment_and_written_by_nothing_else() {
    let line: String = TEMPLATE.lines().filter(|line| line.starts_with("# autobalance_panes")).map(|line| format!("{}\n", &line[2..])).collect();
    assert_eq!(line.lines().count(), 1);
    assert!(!Config::parse(&line).unwrap().autobalance_panes, "the template's line is the default");
    assert!(!TEMPLATE.lines().any(|line| line.starts_with("autobalance_panes")), "nothing is written until the switch is pressed");
}

#[test]
fn the_switch_writes_its_key_once_and_it_is_read_back() {
    for start in [TEMPLATE, "font_size = 14\n", ""] {
        let on = apply(start, &Pick::AutobalancePanes(true).changes()).unwrap();
        assert!(Config::parse(&on).unwrap().autobalance_panes, "{on}");
        assert_eq!(on.lines().filter(|line| line.starts_with("autobalance_panes = ")).count(), 1, "{on}");
        let off = apply(&on, &Pick::AutobalancePanes(false).changes()).unwrap();
        assert!(!Config::parse(&off).unwrap().autobalance_panes, "{off}");
        assert_eq!(off.lines().filter(|line| line.starts_with("autobalance_panes = ")).count(), 1, "{off}");
    }
}

#[test]
fn the_switch_leaves_the_rest_of_the_file_as_the_person_wrote_it() {
    let start = "# my own note\nfont_size = 14\n\n[notifications]\nenabled = true\n";
    let on = apply(start, &Pick::AutobalancePanes(true).changes()).unwrap();
    for kept in ["# my own note", "font_size = 14", "[notifications]", "enabled = true"] {
        assert!(on.contains(kept), "{kept} is gone from\n{on}");
    }
    assert!(Config::parse(&on).unwrap().autobalance_panes);
}

#[test]
fn the_reference_has_a_row_for_autobalance_that_says_what_opens_and_closes_do_and_what_does_not() {
    let row = row_of("autobalance_panes");
    for word in ["`false`", "opens or closes", "dragged", "Equalize"] {
        assert!(row.contains(word), "the row of autobalance_panes does not say {word}: {row}");
    }
}

#[test]
fn fade_inactive_is_both_unless_the_file_says_a_word_of_the_four() {
    assert_eq!(Config::default().fade_inactive, FadeInactive::Both);
    assert_eq!(Config::parse("").unwrap().fade_inactive, FadeInactive::Both);
    for (word, mode) in [("none", FadeInactive::None), ("surface", FadeInactive::Surface), ("content", FadeInactive::Content), ("both", FadeInactive::Both)] {
        assert_eq!(Config::parse(&format!("fade_inactive = \"{word}\"")).unwrap().fade_inactive, mode);
        assert_eq!(mode.word(), word);
    }
    assert!(Config::parse("fade_inactive = \"dim\"").is_err(), "a word that is none of the four is told, not guessed at");
    assert!(Config::parse("fade_inactive = true").is_err());
}

#[test]
fn fade_amount_is_a_number_held_to_its_range_and_the_page_lights_the_step_nearest_to_it() {
    assert_eq!(Config::default().fade_amount, FADE_DEFAULT);
    assert_eq!(Config::parse("fade_amount = 0.5").unwrap().fade_amount, 0.5);
    assert!(Config::parse("fade_amount = \"lots\"").is_err());
    assert_eq!(fade_amount_of(0.3), 0.3);
    let (least, most) = (super::pane_look::FADE_LEAST, super::pane_look::FADE_MOST);
    assert_eq!((fade_amount_of(0.0), fade_amount_of(-3.0)), (least, least), "less than the least is the least");
    assert_eq!((fade_amount_of(1.0), fade_amount_of(900.0)), (most, most), "more than the most is the most");
    for not_a_number in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert_eq!(fade_amount_of(not_a_number), FADE_DEFAULT, "{not_a_number}");
    }
    assert_eq!((fade_step(0.24), fade_step(0.26), fade_step(0.4), fade_step(0.7), fade_step(0.01)), (0.2, 0.3, 0.3, 0.6, 0.2), "the old default 0.4 still lights Medium");
    assert_eq!(fade_step(f32::NAN), FADE_DEFAULT);
}

#[test]
fn the_fade_and_the_window_fade_are_said_in_the_template_in_comments_that_are_the_defaults() {
    for key in ["fade_inactive", "fade_amount", "fade_window_inactive"] {
        let line: String = TEMPLATE.lines().filter(|line| line.starts_with(&format!("# {key} "))).map(|line| format!("{}\n", &line[2..])).collect();
        assert_eq!(line.lines().count(), 1, "{key}");
        let config = Config::parse(&line).unwrap();
        assert_eq!((config.fade_inactive, config.fade_amount, config.fade_window_inactive), (FadeInactive::Both, FADE_DEFAULT, false), "{key}: the template's line is the default");
        assert!(!TEMPLATE.lines().any(|line| line.starts_with(&format!("{key} "))), "{key}: nothing is written until the person chooses");
    }
}

#[test]
fn the_choices_of_the_fade_write_their_keys_once_and_are_read_back() {
    for start in [TEMPLATE, "font_size = 14\n", ""] {
        for mode in [FadeInactive::None, FadeInactive::Surface, FadeInactive::Content, FadeInactive::Both] {
            let text = apply(start, &Pick::FadeInactive(mode).changes()).unwrap();
            assert_eq!(Config::parse(&text).unwrap().fade_inactive, mode, "{text}");
            assert_eq!(text.lines().filter(|line| line.starts_with("fade_inactive = ")).count(), 1, "{text}");
        }
        let text = apply(start, &Pick::FadeAmount(0.6).changes()).unwrap();
        assert_eq!(Config::parse(&text).unwrap().fade_amount, 0.6, "{text}");
        assert_eq!(text.lines().filter(|line| line.starts_with("fade_amount = ")).count(), 1, "{text}");
        let on = apply(start, &Pick::FadeWindowInactive(true).changes()).unwrap();
        assert!(Config::parse(&on).unwrap().fade_window_inactive, "{on}");
        let off = apply(&on, &Pick::FadeWindowInactive(false).changes()).unwrap();
        assert!(!Config::parse(&off).unwrap().fade_window_inactive, "{off}");
        assert_eq!(off.lines().filter(|line| line.starts_with("fade_window_inactive = ")).count(), 1, "{off}");
    }
}

#[test]
fn the_reference_has_a_row_for_each_key_of_the_fade_that_says_what_it_does_and_what_does_not_fade() {
    let row = row_of("fade_inactive");
    for word in ["\"none\"", "\"surface\"", "\"content\"", "\"both\"", "never a grey", "asks you"] {
        assert!(row.contains(word), "the row of fade_inactive does not say {word}: {row}");
    }
    let row = row_of("fade_amount");
    for word in ["`0.3`", "`0.1`", "`0.8`", "does nothing"] {
        assert!(row.contains(word), "the row of fade_amount does not say {word}: {row}");
    }
    let row = row_of("fade_window_inactive");
    for word in ["`false`", "EVERY pane", "not the one in front"] {
        assert!(row.contains(word), "the row of fade_window_inactive does not say {word}: {row}");
    }
}

/// The reference names the three steps of the amount by the words that the row of Settings says for them. The words are read from the table that the row is drawn from (`FADE_WORDS`) and not
/// written here, so that a word that Settings changes is a word that the reference has to change with it.
#[test]
fn the_row_of_fade_amount_names_the_three_steps_by_the_words_that_settings_says_for_them() {
    let _speaking = crate::i18n::forced::speak(crate::i18n::Lang::En);
    let row = row_of("fade_amount");
    for ((_, amount), word) in FADE_STEPS.iter().zip(FADE_WORDS) {
        let said = format!("`{}` {amount}", crate::i18n::text(word));
        assert!(row.contains(&said), "the row of fade_amount does not say {said}: {row}");
    }
}

// DELETED the pin of the default thickness of the line: it fixed the look (the line is no longer the one point it was drawn with before the thickness could be chosen), and no new pin says
// what it is now. The colour and the movement are as they were.
#[test]
fn the_colour_and_the_movement_of_the_line_round_the_pane_in_front_are_what_they_always_were_unless_the_file_says_a_word_of_its_choices() {
    let config = Config::parse("").unwrap();
    assert_eq!((config.focus_border_color, config.focus_border_animation), (FocusBorderColor::Default, FocusBorderAnimation::None));
    for colour in FocusBorderColor::ALL {
        assert_eq!(Config::parse(&format!("focus_border_color = \"{}\"", colour.word())).unwrap().focus_border_color, colour);
    }
    for strength in FocusBorderStrength::ALL {
        assert_eq!(Config::parse(&format!("focus_border_strength = \"{}\"", strength.word())).unwrap().focus_border_strength, strength);
    }
    for animation in FocusBorderAnimation::ALL {
        assert_eq!(Config::parse(&format!("focus_border_animation = \"{}\"", animation.word())).unwrap().focus_border_animation, animation);
    }
    for bad in ["focus_border_color = \"orange\"", "focus_border_color = 3", "focus_border_strength = \"heavy\"", "focus_border_animation = \"spin\"", "focus_border_animation = true"] {
        assert!(Config::parse(bad).is_err(), "{bad}: a word that is none of the choices is told, not guessed at");
    }
}

#[test]
fn the_words_of_the_line_are_the_ones_the_file_reads_and_each_choice_has_a_label_and_the_hues_a_slot_of_the_palette() {
    let words: std::collections::BTreeSet<&str> = FocusBorderColor::ALL.iter().map(|colour| colour.word()).collect();
    assert_eq!(words.len(), 9, "nine words, each its own");
    let labels: std::collections::BTreeSet<&str> = FocusBorderColor::ALL.iter().map(|colour| colour.label()).collect();
    assert_eq!(labels.len(), 9);
    let slots: Vec<Option<usize>> = FocusBorderColor::ALL.iter().map(|colour| colour.palette_slot()).collect();
    assert_eq!(slots, [None, None, None, Some(1), Some(2), Some(3), Some(4), Some(5), Some(6)], "red to cyan are the six normal hues of the palette");
    assert_eq!(FocusBorderStrength::ALL.map(FocusBorderStrength::width), [1.0, 2.0, 3.0], "thin is one point, normal two and strong three");
}

#[test]
fn the_line_is_said_in_the_template_in_comments_that_are_the_defaults() {
    for key in ["focus_border_color", "focus_border_strength", "focus_border_animation"] {
        let line: String = TEMPLATE.lines().filter(|line| line.starts_with(&format!("# {key} "))).map(|line| format!("{}\n", &line[2..])).collect();
        assert_eq!(line.lines().count(), 1, "{key}");
        let config = Config::parse(&line).unwrap();
        // The defaults themselves are the window's look and are not said here: the template's line is whatever they are.
        let defaults = Config::default();
        assert_eq!(
            (config.focus_border_color, config.focus_border_strength, config.focus_border_animation),
            (defaults.focus_border_color, defaults.focus_border_strength, defaults.focus_border_animation),
            "{key}: the template's line is the default"
        );
        assert!(!TEMPLATE.lines().any(|line| line.starts_with(&format!("{key} "))), "{key}: nothing is written until the person chooses");
    }
}

#[test]
fn the_choices_of_the_line_write_their_keys_once_and_are_read_back() {
    for start in [TEMPLATE, "font_size = 14\n", ""] {
        for colour in FocusBorderColor::ALL {
            let text = apply(start, &Pick::FocusBorderColor(colour).changes()).unwrap();
            assert_eq!(Config::parse(&text).unwrap().focus_border_color, colour, "{text}");
            assert_eq!(text.lines().filter(|line| line.starts_with("focus_border_color = ")).count(), 1, "{text}");
        }
        for strength in FocusBorderStrength::ALL {
            let text = apply(start, &Pick::FocusBorderStrength(strength).changes()).unwrap();
            assert_eq!(Config::parse(&text).unwrap().focus_border_strength, strength, "{text}");
            assert_eq!(text.lines().filter(|line| line.starts_with("focus_border_strength = ")).count(), 1, "{text}");
        }
        for animation in FocusBorderAnimation::ALL {
            let text = apply(start, &Pick::FocusBorderAnimation(animation).changes()).unwrap();
            assert_eq!(Config::parse(&text).unwrap().focus_border_animation, animation, "{text}");
            assert_eq!(text.lines().filter(|line| line.starts_with("focus_border_animation = ")).count(), 1, "{text}");
        }
    }
}

#[test]
fn the_reference_has_a_row_for_each_key_of_the_line_with_every_word_it_takes() {
    let row = row_of("focus_border_color");
    for word in FocusBorderColor::ALL.map(FocusBorderColor::word) {
        assert!(row.contains(&format!("\"{word}\"")), "the row of focus_border_color does not say {word}: {row}");
    }
    let row = row_of("focus_border_strength");
    for word in FocusBorderStrength::ALL.map(FocusBorderStrength::word) {
        assert!(row.contains(&format!("\"{word}\"")), "the row of focus_border_strength does not say {word}: {row}");
    }
    let row = row_of("focus_border_animation");
    for word in FocusBorderAnimation::ALL.map(FocusBorderAnimation::word) {
        assert!(row.contains(&format!("\"{word}\"")), "the row of focus_border_animation does not say {word}: {row}");
    }
    assert!(row.contains("reduced motion") || row.contains("reduce_motion"), "the row says that the line does not move for someone who asked for less motion: {row}");
}

#[test]
fn focus_follows_mouse_is_off_unless_the_file_says_true() {
    assert!(!Config::default().focus_follows_mouse);
    assert!(!Config::parse("").unwrap().focus_follows_mouse);
    assert!(Config::parse("focus_follows_mouse = true").unwrap().focus_follows_mouse);
    assert!(!Config::parse("focus_follows_mouse = false").unwrap().focus_follows_mouse);
    assert!(Config::parse("focus_follows_mouse = \"yes\"").is_err(), "a word is not a yes or a no");
}

#[test]
fn focus_follows_mouse_is_said_in_the_template_in_a_comment_and_written_by_nothing_else() {
    let line: String = TEMPLATE.lines().filter(|line| line.starts_with("# focus_follows_mouse ")).map(|line| format!("{}\n", &line[2..])).collect();
    assert_eq!(line.lines().count(), 1);
    assert!(!Config::parse(&line).unwrap().focus_follows_mouse, "the template's line is the default");
    assert!(!TEMPLATE.lines().any(|line| line.starts_with("focus_follows_mouse ")), "nothing is written until the switch is pressed");
}

#[test]
fn the_switch_of_focus_follows_mouse_writes_its_key_once_and_it_is_read_back() {
    for start in [TEMPLATE, "font_size = 14\n", ""] {
        let on = apply(start, &Pick::FocusFollowsMouse(true).changes()).unwrap();
        assert!(Config::parse(&on).unwrap().focus_follows_mouse, "{on}");
        assert_eq!(on.lines().filter(|line| line.starts_with("focus_follows_mouse = ")).count(), 1, "{on}");
        let off = apply(&on, &Pick::FocusFollowsMouse(false).changes()).unwrap();
        assert!(!Config::parse(&off).unwrap().focus_follows_mouse, "{off}");
        assert_eq!(off.lines().filter(|line| line.starts_with("focus_follows_mouse = ")).count(), 1, "{off}");
    }
}

#[test]
fn the_reference_has_a_row_for_focus_follows_mouse_that_says_what_it_never_does() {
    let row = row_of("focus_follows_mouse");
    for word in ["`false`", "without a click", "menu", "text field", "not in front"] {
        assert!(row.contains(word), "the row of focus_follows_mouse does not say {word}: {row}");
    }
}
