//! Tests only: how the sheet that sets up every agent decides what it offers, how many agents a press goes to and how each step stands while the agents are set up one after the other.
//! Pure functions of what the sheet holds, so no window is made and no file is touched.

use super::*;
use crate::vendors::VendorId;

fn agent(id: VendorId) -> welcome::Agent {
    welcome::Agent::from(id)
}

fn lacking(id: VendorId) -> Missing {
    Missing { agent: agent(id), parts: vec![Part { what: bring_in::What::Status, place: "~/.agent/settings.json".to_string() }], left: None }
}

fn left_alone(id: VendorId) -> Missing {
    Missing { agent: agent(id), parts: Vec::new(), left: Some("its settings cannot be read".to_string()) }
}

fn offer(missing: Missing, ticked: bool, signed_out: bool) -> Offer {
    Offer { missing, ticked, signed_out }
}

fn verdict(id: VendorId, why: Option<&str>) -> Verdict {
    Verdict { agent: agent(id), why: why.map(str::to_string) }
}

#[test]
fn an_agent_starts_ticked_when_a_press_would_write_to_it_and_it_did_not_say_that_it_wants_signing_in() {
    assert!(starts_ticked(&lacking(VendorId::Claude), false));
    assert!(!starts_ticked(&lacking(VendorId::Claude), true), "an agent that wants signing in is listed and left for the person to tick");
    assert!(!starts_ticked(&left_alone(VendorId::Claude), false), "nothing is written to an agent that is left alone, so there is nothing to tick");
}

#[test]
fn the_count_of_the_press_is_the_agents_that_are_ticked_and_lack_something_and_no_more() {
    let offers = vec![
        offer(lacking(VendorId::Claude), true, false),
        offer(lacking(VendorId::Gemini), false, false),
        offer(lacking(VendorId::Codex), true, true),
        offer(left_alone(VendorId::Cursor), true, false),
    ];
    assert_eq!(ticked_in(&offers), 2, "a ticked agent that is signed out counts once the person ticked it; one that is left alone and one that is not ticked do not");
    assert_eq!(ticked_in(&[]), 0);
    assert!(go_words(3).contains('3'), "the button says how many it sets up: {}", go_words(3));
    assert!(!go_words(0).chars().any(|letter| letter.is_ascii_digit()), "with none ticked it has no count to say: {}", go_words(0));
}

#[test]
fn each_agent_is_ticked_off_when_its_own_step_ends_and_the_one_after_it_goes_on_now() {
    let ok = verdict(VendorId::Claude, None);
    let failed = verdict(VendorId::Gemini, Some("its settings cannot be written"));
    let marks = |ended: &[Verdict], running: bool| (0..3).map(|at| mark_of(at, ended, running)).collect::<Vec<_>>();
    use leave::Mark::{Done, Failed, Now, Todo};
    assert_eq!(marks(&[], true), [Now, Todo, Todo], "the first step goes on as the press is made");
    assert_eq!(marks(std::slice::from_ref(&ok), true), [Done, Now, Todo]);
    assert_eq!(marks(&[ok.clone(), failed.clone()], true), [Done, Failed, Now], "a step that failed is marked so, and the next one goes on all the same");
    assert_eq!(marks(&[ok.clone(), failed.clone(), ok.clone()], false), [Done, Failed, Done], "when the job is over every step has its own mark");
    assert_eq!(marks(&[], false), [Todo, Todo, Todo], "before the press no step goes on");
}

#[test]
fn a_failed_step_names_its_file_from_the_home_folder_and_a_line_with_no_home_in_it_is_as_it_was() {
    let home = std::path::Path::new("/Users/someone");
    assert_eq!(tilde_in_words(Some(home), "cannot read /Users/someone/.gemini/settings.json: part of the path is not a folder"), "cannot read ~/.gemini/settings.json: part of the path is not a folder");
    assert_eq!(tilde_in_words(Some(home), "its settings cannot be read"), "its settings cannot be read");
    // Where the home is not known, or is the root of the disk, the line is not touched: every slash would be a `~` of the root else.
    assert_eq!(tilde_in_words(None, "cannot read /Users/someone/.gemini"), "cannot read /Users/someone/.gemini");
    assert_eq!(tilde_in_words(Some(std::path::Path::new("/")), "cannot read /etc/hosts"), "cannot read /etc/hosts");
}

#[test]
fn the_head_of_the_done_sheet_counts_the_agents_in_the_form_of_their_number() {
    // A person with one agent, whose one step failed, is told of 1 agent and not of "1 agents"; the sentence for every agent is not touched by it.
    let _english = crate::testkit::i18n::forced::speak(crate::i18n::Lang::En);
    let one = in_words(0, 1);
    assert!(one.contains("1 agent") && !one.contains("1 agents"), "{one}");
    assert!(in_words(1, 3).contains("3 agents"), "{}", in_words(1, 3));
    assert!(in_words(2, 2).contains("all 2 agents"), "{}", in_words(2, 2));
    // In Russian the noun after the number has the form of the number: 1 агента, 2 агентов, 5 агентов, 21 агента.
    let _speaking = crate::testkit::i18n::forced::speak(crate::i18n::Lang::Ru);
    for (all, noun) in [(1, "агента"), (2, "агентов"), (5, "агентов"), (11, "агентов"), (21, "агента"), (22, "агентов")] {
        let said = in_words(0, all);
        assert!(said.contains(&format!("{all} {noun}")), "{said}");
    }
}
