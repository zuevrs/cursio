//! Changes to the chosen session during a review never press Apply.

use super::first_thread::{History, choose, fetched, first_run_card, go_on, heard_so_far, offered};
use super::*;
use super::program_changed::comes_back;
use super::sign_in_resume::{check_again, signed};

use folders_page::stand_in_folders;

#[gpui_kit::test]
fn expiry_during_review_then_removal_and_return_keep_the_same_selection(cx: &mut TestAppContext) {
    let (home, places) = home_of("review-expiration");
    for agent in [Agent::Claude, Agent::Codex] {
        folder_of(&home, agent);
    }
    stand_in_folders(vec![offered(&home, "alpha")]);
    let _history = History;
    let (_guard, handle, view) = first_run_card(cx, vec![ready(Agent::Claude), ready(Agent::Codex)], Some(places.clone()));
    let (heard, _listening) = listen(cx, &view);
    choose(cx, handle, &view, Agent::Codex);
    click(cx, handle, &view, "welcome-next");
    go_on(cx, handle, &view, "welcome-folders-start");
    let chosen = Agent::Codex;
    let original = cx.update(|cx| view.read(cx).selected_folder());
    let state = |cx: &mut TestAppContext| cx.update(|cx| view.read(cx).under());
    let files = files_under(&home, &places);
    assert!(original.is_some());
    assert!(matches!(state(cx), Under::Served(agent) if agent == chosen));
    assert!(is_drawn(cx, handle, "welcome-sign-in-confirmed"));

    stand_in_agents(vec![signed_out(chosen), ready(Agent::Claude)]);
    hold_answers();
    comes_back(cx, handle);
    cx.run_until_parked();
    let answers = held_answers();
    assert_eq!(answers.len(), 1);
    assert!(matches!(state(cx), Under::Looking));
    assert!(is_drawn(cx, handle, "welcome-sign-in-checking"));
    answers[0](Found::Probed(Agent::Claude, signed(true)));
    cx.run_until_parked();
    assert!(matches!(state(cx), Under::Looking));
    go_on(cx, handle, &view, "welcome-review-open");
    assert!(heard_so_far(&heard).is_empty() && fetched().is_empty());
    assert_eq!(files_under(&home, &places), files);
    answers[0](Found::Probed(chosen, signed(false)));
    answers[0](Found::Done);
    cx.run_until_parked();
    assert!(matches!(state(cx), Under::NeedsSignIn(agent) if agent == chosen));
    assert!(cx.update(|cx| view.read(cx).planned.is_empty()));
    assert!(is_drawn(cx, handle, "welcome-recheck"));
    assert!(is_drawn(cx, handle, "welcome-sign-in-required"));

    stand_in_agents(vec![away(chosen), ready(Agent::Claude)]);
    check_again(cx, handle, &view, chosen, signed(true));
    assert!(matches!(state(cx), Under::NotHere(agent) if agent == chosen));
    assert!(is_drawn(cx, handle, "welcome-program-unavailable"));
    assert!(cx.update(|cx| view.read(cx).planned.is_empty()));

    stand_in_agents(vec![ready(Agent::Claude), signed_out(chosen)]);
    go_on(cx, handle, &view, "welcome-review-open");
    cx.run_until_parked();
    assert!(matches!(state(cx), Under::NeedsSignIn(agent) if agent == chosen));
    let unknown = Probe::Answered { version: None, signed_in: None };
    check_again(cx, handle, &view, chosen, unknown);
    assert!(is_drawn(cx, handle, "welcome-sign-in-unknown"));
    assert!(!is_drawn(cx, handle, "welcome-sign-in-confirmed"));
    assert!(is_drawn(cx, handle, "welcome-recheck"));
    check_again(cx, handle, &view, chosen, signed(true));
    assert!(matches!(state(cx), Under::Served(agent) if agent == chosen));
    assert!(is_drawn(cx, handle, "welcome-sign-in-confirmed"));
    cx.update(|cx| {
        let card = view.read(cx);
        assert_eq!(card.selected_folder(), original);
        assert!(!card.planned.is_empty());
        assert!(card.planned.iter().all(|change| change.agent == chosen));
    });
    assert!(heard_so_far(&heard).is_empty() && fetched().is_empty());
    assert_eq!(files_under(&home, &places), files);
    // Another editor can change a setting without changing the dry run's line counts.
    let config = cx.update(|cx| {
        view.read(cx).planned.iter().flat_map(|change| &change.put.puts)
            .find(|put| matches!(put.kind, crate::settings_ui::agents_page::PutKind::Hooks))
            .and_then(|put| put.place.clone()).expect("the selected program has a settings file")
    });
    assert!(config.starts_with(&home));
    std::fs::write(&config, "# external change\n").unwrap();
    go_on(cx, handle, &view, "welcome-review-open");
    assert!(heard_so_far(&heard).is_empty() && fetched().is_empty());
    let reviewed = cx.update(|cx| view.read(cx).planned.clone());
    std::fs::write(&config, "# another external change on the same line\n").unwrap();
    let edited = files_under(&home, &places);
    go_on(cx, handle, &view, "welcome-review-open");
    assert_eq!(files_under(&home, &places), edited);
    assert!(heard_so_far(&heard).is_empty() && fetched().is_empty());
    assert_eq!(cx.update(|cx| view.read(cx).planned.clone()), reviewed);
    finish(&home);
}
