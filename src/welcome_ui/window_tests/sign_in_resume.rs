//! A person who starts to sign an agent in elsewhere and gives it up comes back to the review of the first run where they left it: Check again finds the agent still signed out, and the review is the
//! same one, with the same agent and the same folder, and nothing is written, fetched or started by the looks, however many there are. The look that finds it signed in goes on from there: the review
//! says what will be done for that agent, and its one button writes once and opens the Thread. Every file is in a home of the test's own and no program is run: the agent's answers are the test's.

use super::first_thread::{History, choose, fetched, first_run_card, go_on, heard_so_far, offered, page_of};
use super::*;
use folders_page::stand_in_folders;

/// What an agent says of itself when it is asked: it runs, and it is signed in or out.
pub(super) fn signed(on: bool) -> Probe {
    Probe::Answered { version: Some("1.0".into()), signed_in: Some(on) }
}

/// The person presses Check again, and the program of `agent` says `said` when it is asked: one question, to that agent alone.
pub(super) fn check_again(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<WelcomeView>, agent: Agent, said: Probe) {
    hold_answers();
    click(cx, handle, view, "welcome-recheck");
    cx.run_until_parked();
    let asked = held_answers();
    assert_eq!(asked.len(), 1, "{agent:?} is asked once");
    asked[0](Found::Probed(agent, said));
    asked[0](Found::Done);
    cx.run_until_parked();
}

/// The lines of the review that say which agent and which folder it is for.
pub(super) fn who_and_where(said: &str) -> Vec<String> {
    said.lines().map(str::trim).filter(|line| line.starts_with("agent: ") || line.starts_with("folder: ")).map(str::to_string).collect()
}

#[gpui_kit::test]
fn a_sign_in_that_was_given_up_leaves_the_review_where_it_was_and_the_look_that_finds_it_signed_in_goes_on_from_there(cx: &mut TestAppContext) {
    let (home, places) = home_of("steps-sign-in-given-up");
    for agent in [Agent::Claude, Agent::Codex] {
        folder_of(&home, agent);
    }
    stand_in_folders(vec![offered(&home, "alpha")]);
    let _history = History;
    let (_guard, handle, view) = first_run_card(cx, vec![ready(Agent::Claude), signed_out(Agent::Codex)], Some(places.clone()));
    let (heard, _listening) = listen(cx, &view);
    choose(cx, handle, &view, Agent::Codex);
    click(cx, handle, &view, "welcome-next");
    go_on(cx, handle, &view, "welcome-folders-start");
    let waiting = describe(cx, &view);
    let (who, files) = (who_and_where(&waiting), files_under(&home, &places));
    assert_eq!(page_of(cx, &view), "review");
    assert_eq!(who.len(), 2, "{waiting}");
    assert!(is_drawn(cx, handle, "welcome-recheck"), "{:?}", drawn(cx, handle));
    // The person goes to sign in in a terminal and gives it up, twice: the program says that it is still signed out, and the review is the one it was.
    stand_in_agents(vec![ready(Agent::Claude), signed_out(Agent::Codex)]);
    for round in 1..=2 {
        check_again(cx, handle, &view, Agent::Codex, signed(false));
        let said = describe(cx, &view);
        assert_eq!(page_of(cx, &view), "review", "round {round}: {said}");
        assert_eq!(who_and_where(&said), who, "round {round}: the same agent and the same folder");
        assert!(is_drawn(cx, handle, "welcome-recheck"), "round {round}: it can be looked at again: {:?}", drawn(cx, handle));
        assert!(!said.contains("  changes: Changes for Codex only:\n"), "round {round}: nothing is said to be done for an agent that is signed out: {said}");
        assert!(heard_so_far(&heard).is_empty() && fetched().is_empty() && files_under(&home, &places) == files, "round {round}: looking again changed nothing");
    }
    // The person signs in at last, and the next look finds it: the same review says what will be done for Codex, and nobody else.
    check_again(cx, handle, &view, Agent::Codex, signed(true));
    let review = describe(cx, &view);
    assert_eq!(page_of(cx, &view), "review");
    let signed_in = who.iter().map(|line| line.replace("(needs sign-in)", "(ready)")).collect::<Vec<_>>();
    assert_eq!(who_and_where(&review), signed_in, "the same agent and folder, and the agent is ready now: {review}");
    assert!(review.contains("  changes: Changes for Codex only:\n") && !review.contains(".claude") && !is_drawn(cx, handle, "welcome-recheck"), "{review}");
    assert!(heard_so_far(&heard).is_empty() && fetched().is_empty() && files_under(&home, &places) == files, "finding it signed in is no apply");
    // One press writes, once, and opens the Thread of Codex in the folder that was ticked all along.
    go_on(cx, handle, &view, "welcome-review-open");
    let heard = heard_so_far(&heard);
    assert!(matches!(heard.as_slice(), [Heard::Started { folder, agent: Some(Agent::Codex), told: Some(_), note: true }] if *folder == home.join("work/alpha")), "{heard:?}");
    assert!(home.join(".codex/skills/cursio/SKILL.md").exists() && !home.join(".claude/skills").exists(), "{:?}", files_under(&home, &places));
    finish(&home);
}
