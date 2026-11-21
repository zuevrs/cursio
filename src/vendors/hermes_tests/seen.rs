//! What the real look at Hermes Agent 0.23.2 settled, each fact as a line that reads it: what its program prints for its version, the model flag that is NOT named (its help says that `-m`
//! applies to `-z/--oneshot` and `--tui`, and the screen that a pane runs is plain `hermes`), and the one place where a model that a Thread shows is not put on the line of its screen.

use super::hermes;
use crate::agents::StartLine;
use crate::chat::Setting;
use crate::control::with_agent_model;

/// The first line that `hermes --version` printed, as it was seen; the install folder follows on the next line and is never read.
const VERSION_LINE: &str = "Hermes Agent v0.23.2 (2026.9.24) · upstream 27ea115f";

#[test]
fn the_version_in_its_line_is_the_first_word_that_reads_as_one_and_not_the_date_or_the_commit() {
    assert_eq!(hermes().version_args, Some(&["--version"][..]), "the card asks with the flag that the program answers");
    assert_eq!(crate::update_check::agents::installed_in(VERSION_LINE).as_deref(), Some("0.23.2"));
    // The date after it (`2026.9.24`) has dots and a digit first too: the first word that reads as a version wins, so the line without its `v` and cut before the date reads alike.
    assert_eq!(crate::update_check::agents::installed_in("Hermes Agent 0.23.2 (2026.9.24)").as_deref(), Some("0.23.2"));
    // A line that has no version in it (the commit has no dot) is no version, and no guess is made of it.
    assert_eq!(crate::update_check::agents::installed_in("Hermes Agent (upstream 27ea115f)"), None);
}

// Mended to the new fact (its `--help` read in full, not the part that was cut off): `-m/--model MODEL` "applies to -z/--oneshot and --tui", and a pane of it runs plain `hermes`, so the card
// names no model flag again. The test of the commit before this one ran `hermes -m glm-5.3-flash` as a line that was known to work.
#[test]
fn a_helper_started_in_a_terminal_with_a_model_is_refused_in_words_because_dash_m_is_not_known_to_be_read_by_its_screen_and_a_thread_helper_takes_cursios_own_flag() {
    assert_eq!(hermes().terminal_model_flag, None, "`-m/--model MODEL` applies to `-z/--oneshot` and `--tui`, which is not said of the screen that plain `hermes` shows");
    let refused = with_agent_model(StartLine::AsGiven("hermes".to_string()), Some("glm-5.3-flash")).expect_err("no flag is named, so no model is put on its line");
    assert!(refused.contains("`hermes` has no model flag on its vendor card for Terminal mode"), "{refused}");
    // A Thread helper goes through `cursio acp`, whose flag is `--model`, and the program's own line after `--` is left alone.
    let thread = "\"$CURSIO_BIN\" acp --name \"Hermes Agent\" -- hermes acp";
    let (line, is_thread) = with_agent_model(StartLine::AsGiven(thread.to_string()), Some("glm-5.3-flash")).expect("a Thread helper takes a model");
    assert_eq!(line, "\"$CURSIO_BIN\" acp --name \"Hermes Agent\" --model glm-5.3-flash -- hermes acp");
    assert!(is_thread);
}

#[test]
fn the_picks_of_a_thread_are_not_put_on_the_line_of_its_screen_because_no_flag_of_the_screen_is_known_to_read_them() {
    let spec = hermes();
    let pick = |id: &str, category: &str, current: &str| Setting { id: id.into(), name: id.into(), category: category.into(), current: current.into(), choices: Vec::new(), note: String::new() };
    // What `session/new` of a real run said: the model `custom:glm-5.3-flash` (the screen's own line reads `glm-5.3-flash · Nous Research`) and the level `medium` of `reasoning_effort`.
    let picks = [pick("model", "model", "custom:glm-5.3-flash"), pick("reasoning_effort", "thought_level", "medium")];
    assert_eq!(spec.terminal_model_flag, None);
    assert!(spec.terminal_picks.words(spec.terminal_model_flag, &picks).is_empty(), "nothing of a Thread is put on its screen's line");
}
