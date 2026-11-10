//! What the six facts say on a Windows computer (`build231_agents_page_health`, item 5): the model reads the card's `windows` slice (`vendors::windows`) and nothing else
//! differs there, so it compiles and answers on Windows with no code of its own. The cards of these tests are the real card of Claude Code with the slice put in its place, so
//! that an agent whose way on Windows changes (Codex and OpenCode have none today, `build228` t1b gives them one) moves no test here.

use super::*;
use crate::vendors;
use crate::vendors::windows::OnWindows;
use crate::welcome::Standing as Hooks;

/// The card of Claude Code with this slice in place of its own.
fn card_with(windows: OnWindows) -> VendorSpec {
    VendorSpec { windows, ..*VendorId::Claude.spec() }
}

fn not_here() -> Found {
    Found::default()
}

/// How the fact `Installed` of this card stands on a computer, and the words of its line.
fn installed_line(card: &VendorSpec, found: &Found, windows: bool) -> (Grade, String) {
    let health = judge(card, found, windows);
    let fact = health.fact(Kind::Installed);
    (fact.grade.clone(), fact.line().to_string())
}

#[test]
fn an_agent_with_no_way_of_its_own_on_windows_says_so_in_the_cards_words_where_it_is_not_installed() {
    let card = card_with(OnWindows::NEEDS_WSL);
    let words = OnWindows::NEEDS_WSL.words().expect("the card of an agent that needs WSL has words for it");
    let (grade, line) = installed_line(&card, &not_here(), true);
    assert_eq!(grade, Grade::Missing(words.to_string()), "what a person reads in the details and in the table is the slice's own sentence");
    assert_eq!(line, words);
    assert_eq!(judge(&card, &not_here(), true).fact(Kind::Installed).fix, None, "nothing that the window does gets it there: no fix is offered");
    assert_eq!(installed_line(&card, &not_here(), false).1, "Not installed", "on every other system it is plainly not installed");
}

#[test]
fn an_agent_that_asks_something_of_the_computer_says_what_on_windows_only() {
    let card = card_with(OnWindows { needs: Some("Node.js 22.19 or newer"), ..OnWindows::NATIVE });
    assert_eq!(installed_line(&card, &not_here(), true).1, "Not installed. It needs Node.js 22.19 or newer");
    assert_eq!(installed_line(&card, &not_here(), false).1, "Not installed");
    for plain in [OnWindows::NATIVE, OnWindows::UNKNOWN] {
        assert_eq!(installed_line(&card_with(plain), &not_here(), true).1, "Not installed", "an agent that asks nothing of it has nothing to add");
    }
}

#[test]
fn an_agent_that_is_there_is_there_on_windows_whatever_its_way() {
    let there = Found { here: true, version: Some("1.2.3".into()), ..Found::default() };
    for slice in [OnWindows::UNKNOWN, OnWindows::NATIVE, OnWindows::NEEDS_WSL] {
        let (grade, line) = installed_line(&card_with(slice), &there, true);
        assert_eq!((grade, line.as_str()), (Grade::Ok, "1.2.3"), "{:?}", slice.way);
    }
}

#[test]
fn only_the_installed_fact_reads_the_slice_the_other_five_are_judged_alike_on_every_system() {
    let places = [
        not_here(),
        Found { here: true, ..Found::default() },
        Found { here: true, signed_in: Some(false), hooks: Some(Hooks::Open), ..Found::default() },
        Found { here: true, signed_in: Some(true), hooks: Some(Hooks::Some(1, 2)), ..Found::default() },
    ];
    for id in vendors::all() {
        let card = id.spec();
        for found in &places {
            let (windows, elsewhere) = (judge(card, found, true), judge(card, found, false));
            assert_eq!(windows.facts.iter().map(|fact| fact.kind).collect::<Vec<_>>(), Kind::ALL, "{}: six facts in order on Windows too", card.key);
            assert_eq!(windows.facts[1..], elsewhere.facts[1..], "{}: the other five facts do not know which system this is", card.key);
        }
    }
}
