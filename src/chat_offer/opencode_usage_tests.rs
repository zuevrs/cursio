//! `/usage` and `/stats` typed in a Thread of OpenCode (b5524). Its screen has both (`usage.show`, "View usage": the Go allowance and the budgets of its Console workspace; `stats.open`,
//! "Usage statistics"), its ACP advertises neither (the commands of the recorded 2.4.4 are `RECORDED_2_4_4`) and carries the limits nowhere (`usage_update` has `used`, `size` and `cost`),
//! so a line typed with one of them went to the model as words and nothing came back. These tests hold the Thread to saying where the screen is, and the agent's or a skill's own command
//! of the name to stay theirs.

use super::screen_lists_tests::{thread_of, typed_forms};
use super::*;
use crate::vendors::VendorId;

/// What OpenCode 2.4.4 said it has in its `available_commands_update` (`.par/ref/owner_2026-12-04/a1248/wire/v2_2.4.4.jsonl`): neither `usage` nor `stats` is one of them.
const RECORDED_2_4_4: [&str; 8] = ["init", "review", "goal", "automation", "compact", "opencode", "report", "browser"];

fn skill(name: &str) -> Skill {
    Skill { name: name.into(), about: String::new(), badge: String::new(), path: PathBuf::new(), foreign: false }
}

#[test]
fn usage_and_stats_are_commands_of_opencodes_screen_and_never_words_for_its_model() {
    let talk = thread_of(VendorId::OpenCode.spec(), &RECORDED_2_4_4);
    for name in ["usage", "stats"] {
        assert!(!RECORDED_2_4_4.contains(&name), "/{name} is not something that the recorded OpenCode said it has");
        for text in typed_forms(name) {
            assert_eq!(said(&talk, &[], &text), Said::Away(name), "{text:?} is a command of its screen, and the Thread has none of it");
        }
    }
}

#[test]
fn the_menu_lists_them_as_commands_of_the_screen_once_something_they_begin_with_is_typed() {
    let talk = thread_of(VendorId::OpenCode.spec(), &RECORDED_2_4_4);
    assert!(offers(&talk, &[], "", 80).iter().all(|row| !matches!(row, Offer::TerminalOnly(_))), "none until something is typed");
    for (typed, name) in [("us", "usage"), ("usa", "usage"), ("stat", "stats")] {
        let rows = offers(&talk, &[], typed, 40);
        assert!(rows.iter().any(|row| matches!(row, Offer::TerminalOnly(away) if away.name == name)), "{typed:?} lists /{name} as the screen's: {rows:?}");
    }
}

#[test]
fn a_command_of_the_name_that_opencode_advertises_or_a_skill_has_stays_theirs() {
    // A later OpenCode that runs `/usage` itself is believed: the Thread sends it on as it was typed.
    let advertised = thread_of(VendorId::OpenCode.spec(), &["usage", "stats"]);
    for name in ["usage", "stats"] {
        assert_eq!(said(&advertised, &[], &format!("/{name}")), Said::Agent, "/{name} is what the agent says it has");
    }
    // A skill of the person's under the name is theirs too.
    let plain = thread_of(VendorId::OpenCode.spec(), &RECORDED_2_4_4);
    assert_eq!(said(&plain, &[skill("stats")], "/stats"), Said::Agent, "/stats as a skill");
    assert_eq!(said(&plain, &[skill("usage")], "/usage"), Said::Agent, "/usage as a skill");
}

#[test]
fn the_words_that_say_where_the_screen_is_name_the_command_and_the_way_to_it() {
    let words = away_words("OpenCode", "usage", true);
    assert!(words.starts_with("/usage is a screen of OpenCode's terminal"), "{words}");
    assert!(words.contains("Open in Terminal"), "the door that the menu names: {words}");
}
