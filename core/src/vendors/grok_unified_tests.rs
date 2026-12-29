//! What the Grok card says of the 2.x program, which is Grok's own since 2026-11-30 (`grok` and `cursor-agent` are one file on a computer that Grok Build's updater has run on, so a start line that a person
//! or a Manager writes with either name is a start of the same program). The words are those of its `--help` of 2.0.9 that the Cursor card holds already; the card that is named `grok` must read them the
//! same way, or a helper started as `grok --no-plan` would be read at the floor. No agent runs.

use super::VendorId;
use super::mode_look::ModeKind;
use super::power::{Level, power_of};
use crate::chat::{Choose, Setting};

fn level_under(id: VendorId, line: &str) -> Level {
    let words: Vec<String> = line.split_whitespace().map(str::to_string).collect();
    power_of(&words, id.spec())
}

/// Every start word of the 2.x program that the Cursor card names, said under both names: the two cards must give one level for it.
const WORDS_OF_THE_2X_PROGRAM: [&str; 12] = [
    "--always-approve",
    "--permission-mode bypassPermissions",
    "--permission-mode acceptEdits",
    "--permission-mode auto",
    "--permission-mode dontAsk",
    "--permission-mode plan",
    "--permission-mode default",
    "--no-plan",
    "--deny Bash(rm)",
    "--allow Bash(ls)",
    "--model grok-4.7",
    "--effort high",
];

#[test]
fn a_start_line_of_the_2x_program_is_read_the_same_under_either_name() {
    for words in WORDS_OF_THE_2X_PROGRAM {
        assert_eq!(level_under(VendorId::Grok, &format!("grok {words}")), level_under(VendorId::Cursor, &format!("cursor-agent {words}")), "{words}");
    }
}

#[test]
fn the_words_whose_meaning_was_not_read_are_held_at_the_top_under_the_grok_card_too() {
    assert_eq!(level_under(VendorId::Grok, "grok --no-plan"), Level::Full);
    assert_eq!(level_under(VendorId::Grok, "grok --permission-mode dontAsk"), Level::Full);
    // And the words that only narrow or only name a mode of reading raise nothing.
    for line in ["grok --deny Bash(rm)", "grok --permission-mode plan", "grok --permission-mode default"] {
        assert_eq!(level_under(VendorId::Grok, line), Level::Safe, "{line}");
    }
}

fn mode_setting(current: &str) -> Setting {
    let choice = |value: &&str| Choose { value: value.to_string(), name: value.to_string(), note: String::new(), group: String::new() };
    Setting {
        id: "mode".to_string(),
        name: "mode".to_string(),
        category: "mode".to_string(),
        current: current.to_string(),
        choices: ["default", "plan"].iter().map(choice).collect(),
        note: String::new(),
    }
}

#[test]
fn a_thread_of_the_2x_program_in_plan_opens_its_screen_in_plan_and_going_back_loses_the_plan_look() {
    let card = VendorId::Grok.spec();
    assert_eq!(card.session_picks.mode_words(&[mode_setting("plan")]), ["--permission-mode", "plan"]);
    // `default` is the program's own: no flag, and no look of its own either.
    assert!(card.session_picks.mode_words(&[mode_setting("default")]).is_empty());
    assert_eq!((card.mode_look.mode_kind("plan"), card.mode_look.mode_kind("default")), (Some(ModeKind::Plan), Some(ModeKind::Other)));
    // A mode that the program was not seen to list is a quiet dot, as it was.
    assert_eq!(card.mode_look.mode_kind("acceptEdits"), None);
}
