//! The small words that Rex says at the place of a control and Cursio now says too (`build134_rex_small_words`, his form of 2026-11-04 17:2x,
//! the 40 small things of `research22`): when a change takes effect, which switch turns a row on, what a field takes. Each test says the
//! sentence itself, so that a later edit of the words has to be said here, and says where the sentence must NOT be, since a line that tells
//! what the code does not do is worse than none.

use super::*;
use agents_page::Places;
use catalogue_page::rows;

/// A family of emoji: seven `char`s joined, one cluster.
const FAMILY: &str = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}\u{200d}\u{1f466}";

#[test]
fn the_note_and_set_up_say_that_a_change_reaches_new_sessions_and_the_caps_do_not() {
    // The note is said by the hook when a session starts; a change is told to the sessions that start after it.
    // Mended to the new fact: the line is shorter and says it in fewer words; what it must keep is that a change reaches new sessions only.
    assert!(teach_page::TELL_AGENTS_ABOUT.contains("new sessions"), "{}", teach_page::TELL_AGENTS_ABOUT);
    assert_eq!(
        rows::SET_UP_TIP,
        "Lets the agent tell Cursio when it works or waits, and teaches it about Cursio. Applies to new sessions"
    );
    // The caps are `[orchestration]`, which the server reads each time an agent starts another (the module doc of `teach_page`), so they are
    // in force at once: what they say of themselves must not send a person to wait for a new session. (The master switch is not pinned here:
    // it also decides which tools a NEW Thread is given, so a line about sessions might be right for it one day.)
    for on in [true, false] {
        assert!(!teach_page::caps_words(on, 2, 6).contains("session"), "the caps say nothing of sessions");
    }
}

#[test]
fn the_option_row_says_which_terminals_it_covers() {
    // `Shell::apply_config` hands the choice to every computer's panes and `add_pane` to each new one: the key is turned into bytes in this window.
    // b1445: the row also says what Auto does, the default since b1423, in a sentence before the scope; the pin follows the new words and the scope is still the last.
    assert_eq!(
        terminal_page::OPTION_KEY.0,
        "Alt sends Escape before the key; Special types the layout\u{2019}s characters. Auto sends Alt, except where the layout types a plain sign, as the German @, | and [. Applies to every Terminal, also on another computer"
    );
    // The search still finds the row by `auto`, and the line does not name the key: a Mac calls it Option and a PC Alt, and only the row's title is said both ways.
    assert!(terminal_page::OPTION_KEY.1.split_whitespace().any(|word| word == "auto"), "{}", terminal_page::OPTION_KEY.1);
    assert!(!terminal_page::OPTION_KEY.0.contains("Option"), "{}", terminal_page::OPTION_KEY.0);
}

#[test]
fn a_faded_column_names_the_switch_that_brings_it_back_by_the_titles_of_its_row_and_its_column() {
    use crate::config::grid::Way;
    let said = notify_grid::faded_columns_words;
    assert_eq!(said(false, false), None, "no column is faded, so the page says nothing more than it did");
    let (banner, badge, both) = (said(true, false).unwrap(), said(false, true).unwrap(), said(true, true).unwrap());
    assert_eq!(banner, "Turn on Banners above to use the Banner column");
    assert_eq!(badge, "Turn on Dock badge above to use the Badge column");
    assert_eq!(both, "Turn on Banners and Dock badge above to use the Banner and Badge columns");
    // The columns are said by the names that the head of the grid gives them, so a renamed column carries its sentence along.
    assert!(banner.contains(Way::Banner.title()) && !banner.contains(Way::Badge.title()), "{banner}");
    assert!(badge.contains(Way::Badge.title()) && !badge.contains(Way::Banner.title()), "{badge}");
    assert!(both.contains(Way::Banner.title()) && both.contains(Way::Badge.title()), "{both}");
    // Mark and Sound have no switch above them, and no sentence is about them.
    for words in [banner, badge, both] {
        assert!(!words.contains(Way::Mark.title()) && !words.contains(Way::Sound.title()), "{words}");
        assert!(!words.ends_with('.') && !words.contains('!'), "{words}");
    }
}

#[test]
fn the_border_animation_row_says_what_reduce_motion_does_to_it_and_the_search_finds_it_by_that() {
    let (words, search) = pane_rows::BORDER_ANIMATION;
    for choice in ["Fade", "Glide", "None"] {
        assert!(words.contains(choice), "the three choices are still said: {words}");
    }
    assert!(words.ends_with("and so does Reduce motion in System Settings"), "{words}");
    assert!(search.contains("reduce motion"), "{search}");
    // The sentence belongs to the row of the movement only: the row of the line's strength beside it says nothing of motion.
    assert!(!pane_rows::BORDER_STRENGTH.0.contains("Reduce motion"));
}

#[test]
fn the_border_animation_row_names_the_switch_of_the_system_it_runs_on() {
    // A Mac keeps it in System Settings; Windows says the same thing without that name (`build208_win_words_and_dead_rows`, w6).
    assert_eq!(pane_rows::border_animation_about_as(false), pane_rows::BORDER_ANIMATION.0, "a Mac says it as it was written");
    let windows = pane_rows::border_animation_about_as(true);
    assert!(windows.ends_with("and so does the setting of the system for less motion"), "{windows}");
    assert!(!windows.contains("System Settings") && !windows.contains("Reduce motion"), "{windows}");
    for choice in ["Fade", "Glide", "None"] {
        assert!(windows.contains(choice), "the three choices are said on Windows too: {windows}");
    }
}

#[test]
fn a_failed_set_up_says_what_could_not_be_done_and_for_which_agent() {
    use welcome::Agent as A;
    // The subject comes first: `words_test` refuses an error that opens with `Could not` (mended in r182 to the lint's way of saying it).
    assert_eq!(agents_page::setup_failed(A::Claude, false, None), format!("Cursio could not be set up for {}", A::Claude.title()));
    assert_eq!(agents_page::setup_failed(A::Codex, true, None), format!("Cursio could not be taken out of {}", A::Codex.title()));
    // On another computer the sentence says which one.
    let title = agents_page::setup_failed(A::Claude, false, None);
    assert_eq!(agents_page::setup_failed(A::Claude, false, Some("devbox")), format!("{title} on devbox"));
    // The computer's name is the person's own: nothing, spaces, a trailing space, 5,000 characters, emoji.
    for computer in ["", "   ", "\t"] {
        assert_eq!(agents_page::setup_failed(A::Claude, false, Some(computer)), title, "{computer:?}");
    }
    let said = |computer: &str| agents_page::setup_failed(A::Claude, false, Some(computer));
    assert_eq!(said("devbox "), format!("{title} on devbox"));
    assert_eq!(said(&"d".repeat(32)), format!("{title} on {}", "d".repeat(32)));
    assert_eq!(said(&"d".repeat(33)), format!("{title} on {}\u{2026}", "d".repeat(32)));
    assert_eq!(said(&"h".repeat(5_000)), format!("{title} on {}\u{2026}", "h".repeat(32)));
    // Seven `char`s to a family: four whole ones are 28, and a fifth would be 35.
    assert_eq!(said(&FAMILY.repeat(10)), format!("{title} on {}\u{2026}", FAMILY.repeat(4)));
}

#[test]
fn what_a_failed_change_leaves_under_the_row_starts_with_the_title_and_the_lines_name_the_agent() {
    use welcome::Agent as A;
    let home = crate::testkit::scratch::fresh("rex-words-setup");
    let places = Places::under(&home);
    places.library.ensure_builtin_skill("cursio").expect("the built-in skill");
    // MENDED to the new fact: a folder of the person's own where the link would go is left alone and is no failure any more, so it cannot be the failure that this test needs. A file
    // where the folder of skills must be is one on every system: nothing can be put in it, and the person's file is left as it is.
    let skills = places.folders.skills_dir(crate::library::Agent::Claude).unwrap();
    std::fs::create_dir_all(skills.parent().unwrap()).unwrap();
    std::fs::write(&skills, "mine").unwrap();
    let lines = agents_page::failed_lines(A::Claude, false, agents_page::change(&places, A::Claude, false));
    assert_eq!(lines.first().map(String::as_str), Some("Cursio could not be set up for Claude Code"), "{lines:?}");
    let named = format!("{}: ", A::Claude.title());
    assert!(lines.iter().skip(1).any(|line| line.starts_with(&named) && line.contains("cursio")), "{lines:?}");
    assert_eq!(std::fs::read_to_string(&skills).unwrap(), "mine", "the person's file is left as it is");
    // Nothing failed, nothing is said: there is no title over no lines.
    assert!(agents_page::failed_lines(A::Claude, false, Vec::new()).is_empty());
    let _ = std::fs::remove_dir_all(&home);
}
