//! What the card of a tab says of its branch, its changes and its pull request, in the language of the window: a count takes the form of its number, and no value of a row is left in English.

use super::*;
use crate::i18n::{self, Lang};

fn branch(dirty: u32, ahead: u32, behind: u32) -> Branch {
    Branch { name: "fix-login".into(), dirty, ahead, behind, ..Branch::default() }
}

/// The value of the row with that label, as the card tells it.
fn value(facts: &Facts, label: &str) -> Option<String> {
    card(facts, 0).into_iter().find(|row| row.label == label).map(|row| row.value)
}

fn on_branch(dirty: u32, ahead: u32, behind: u32) -> Facts {
    Facts { branch: Some(branch(dirty, ahead, behind)), ..Facts::default() }
}

#[test]
fn the_files_a_tab_changed_are_counted_in_the_form_their_number_takes() {
    let table = [
        (1, "1 file changed", "1 файл изменён"),
        (2, "2 files changed", "2 файла изменено"),
        (5, "5 files changed", "5 файлов изменено"),
        (11, "11 files changed", "11 файлов изменено"),
        (21, "21 files changed", "21 файл изменён"),
        (22, "22 files changed", "22 файла изменено"),
    ];
    for (count, english, _) in table {
        assert_eq!(value(&on_branch(count, 0, 0), CHANGES).as_deref(), Some(english), "{count}");
    }
    let _speaking = i18n::forced::speak(Lang::Ru);
    for (count, _, russian) in table {
        assert_eq!(value(&on_branch(count, 0, 0), CHANGES).as_deref(), Some(russian), "{count}");
    }
}

#[test]
fn how_far_a_branch_is_from_its_remote_is_said_in_the_window_s_words() {
    let facts = on_branch(0, 2, 1);
    assert_eq!(value(&facts, "Remote").as_deref(), Some("2 ahead, 1 behind"));
    assert_eq!(value(&on_branch(0, 0, 3), "Remote").as_deref(), Some("3 behind"));

    let _speaking = i18n::forced::speak(Lang::Ru);
    assert_eq!(value(&facts, "Remote").as_deref(), Some("впереди на 2, позади на 1"));
    assert_eq!(value(&on_branch(0, 0, 3), "Remote").as_deref(), Some("позади на 3"));
    assert_eq!(label_words("Remote"), "Удалённый", "the label over it is said in the window's words too");
}

#[test]
fn a_detached_head_and_a_pull_request_are_said_in_the_window_s_words() {
    let detached = Facts { branch: Some(Branch { name: "a1b2c3d".into(), detached: true, ..Branch::default() }), ..Facts::default() };
    let pr = |state, checks| Facts { pr: Some(PrFact { number: 42, state, checks }), ..Facts::default() };
    let open_failing = pr(PrState::Open, Checks::Failing);
    let merged = pr(PrState::Merged, Checks::Absent);
    assert_eq!(value(&detached, "Branch").as_deref(), Some("detached at a1b2c3d"));
    assert_eq!(value(&open_failing, "Pull request").as_deref(), Some("#42 open, checks failing"));

    let _speaking = i18n::forced::speak(Lang::Ru);
    assert_eq!(value(&detached, "Branch").as_deref(), Some("HEAD отсоединён на a1b2c3d"));
    assert_eq!(value(&open_failing, "Pull request").as_deref(), Some("#42 открыт, проверки не пройдены"));
    assert_eq!(value(&pr(PrState::Draft, Checks::Passing), "Pull request").as_deref(), Some("#42 черновик, проверки пройдены"));
    assert_eq!(value(&pr(PrState::Open, Checks::Pending), "Pull request").as_deref(), Some("#42 открыт, проверки идут"));
    assert_eq!(value(&merged, "Pull request").as_deref(), Some("#42 слит"), "a pull request with no checks says none");
}

/// Every label that the card can set over a row has words of the window, and so has the row that follows it: nothing of what one tab says of itself is left in English.
#[test]
fn every_label_of_the_card_and_everything_under_it_is_in_the_window_s_words() {
    let full = Facts {
        branch: Some(Branch { name: "fix-login".into(), dirty: 3, ahead: 1, behind: 1, ..Branch::default() }),
        ports: vec![3000],
        pr: Some(PrFact { number: 7, state: PrState::Open, checks: Checks::Pending }),
        last: Some(Last { text: "Done".into(), who: "claude".into(), at: None }),
        state: None,
    };
    assert_eq!(card(&full, 0).len(), 6, "the last word, the branch, its changes, its remote, the ports and the pull request");
    let _speaking = i18n::forced::speak(Lang::Ru);
    for row in card(&full, 0).iter().filter(|row| !row.says_itself()) {
        assert_ne!(label_words(row.label), row.label, "`{}` has no Russian row", row.label);
    }
    // The values that are built from words (the branch's name, the ports and the last word are the person's and the program's own).
    for row in card(&full, 0).iter().filter(|row| [CHANGES, "Remote", "Pull request"].contains(&row.label)) {
        assert!(row.value.chars().any(|letter| ('а'..='я').contains(&letter)), "`{}` says `{}` in English", row.label, row.value);
    }
}

/// What an agent that waits asks stays in the line of its state, under the word of the wait or the word of a request to be allowed something, whichever language the window speaks: the card
/// sets that line in a well of its own, and a Russian card whose line lost the question showed it again below as a quotation.
#[test]
fn what_a_waiting_agent_asks_stays_in_the_line_of_its_state_in_every_language() {
    let line = |said: &str| state_line(Some(AgentState::Waiting), said, None, None).expect("a waiting agent has a line").0;
    let held_in = || {
        for word in [tr!("Needs you"), tr!("Needs approval")] {
            let said = format!("{word}: Run the tests?");
            assert_eq!(line(&said), said, "what it asks stays under `{word}`");
        }
        assert_eq!(line(tr!("Needs you")), tr!("Needs you"), "a wait that asks nothing is the word alone");
        assert_eq!(line("Run the tests?"), tr!("Needs you"), "words that do not begin with a word of the wait are not its line");
    };
    held_in();
    let _speaking = i18n::forced::speak(Lang::Ru);
    held_in();
}
