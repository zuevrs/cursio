//! The three steps of the first run, one against the other: what Back keeps, how a change of an earlier step reaches the review, that a plan the disk has outlived is not applied, that one press
//! writes once, that Skip and Esc on any step leave the person's files as they were and start nothing, that the card that Settings opens again ends quietly, that an answer of an older look
//! never reaches the card, that a person who signs in elsewhere finds the review where it was, and that the foot of each step is in the lowest window. Every file is in a home of the test's
//! own and no program is run. They run on Windows as they do on a Mac: the skill of an agent is put in its folder as the account may put it there (a link, on Windows a junction, or a copy where the
//! account may make neither), and a test reads the skill through its folder, whichever of the three it is.

use super::first_thread::{History, choose, fetched, first_run_card, go_on, heard_so_far, nothing_written, offered, page_of, skipped};
use super::*;
use folders_page::stand_in_folders;

/// The lines that the review says will be done, in the order it says them.
fn will_lines(said: &str) -> Vec<String> {
    said.lines().filter_map(|line| line.trim_start().strip_prefix("will: ")).map(str::to_string).collect()
}

/// The step has come this moment: the hand of the person is still on the press that brought it, whatever the machine took to draw it.
fn just_arrived(cx: &mut TestAppContext, view: &Entity<WelcomeView>) {
    cx.update(|cx| view.update(cx, |view, _| view.settling.begin(Instant::now())));
}

/// The name of the folder that the review shows and the step has ticked, as the card says them.
fn ticked_folder(said: &str) -> Option<String> {
    said.lines().find(|line| line.contains("[ticked]")).map(|line| line.trim().to_string())
}

#[gpui_kit::test]
fn back_keeps_the_agent_and_the_folder_through_every_step_and_writes_nothing(cx: &mut TestAppContext) {
    let (home, places) = home_of("steps-back");
    for agent in [Agent::Claude, Agent::Codex] {
        folder_of(&home, agent);
    }
    stand_in_folders(vec![offered(&home, "alpha"), offered(&home, "beta")]);
    let _history = History;
    let (_guard, handle, view) = first_run_card(cx, vec![ready(Agent::Claude), ready(Agent::Codex)], Some(places.clone()));
    let (heard, _listening) = listen(cx, &view);
    choose(cx, handle, &view, Agent::Codex);
    click(cx, handle, &view, "welcome-next");
    // The second folder is the person's pick.
    click(cx, handle, &view, "welcome-folder-1");
    let picked = ticked_folder(&describe(cx, &view)).expect("a folder is ticked");
    assert!(picked.contains("beta"), "{picked}");
    go_on(cx, handle, &view, "welcome-folders-start");
    let review = describe(cx, &view);
    assert_eq!(page_of(cx, &view), "review");
    assert!(review.contains("  agent: Codex (") && review.contains("  folder: beta ("), "{review}");
    let snapshot = files_under(&home, &places);
    click(cx, handle, &view, "welcome-details");
    assert!(is_drawn(cx, handle, "welcome-changes"));
    click(cx, handle, &view, "welcome-details");
    assert!(!is_drawn(cx, handle, "welcome-changes"));
    assert_eq!(files_under(&home, &places), snapshot);
    assert!(heard_so_far(&heard).is_empty() && fetched().is_empty());
    // Back is one step, and the folder is where it was.
    click(cx, handle, &view, "welcome-back");
    assert_eq!(page_of(cx, &view), "folders");
    assert_eq!(ticked_folder(&describe(cx, &view)), Some(picked.clone()), "the folder stays ticked");
    click(cx, handle, &view, "welcome-back");
    assert_eq!(page_of(cx, &view), "agent");
    assert!(describe(cx, &view).contains("  choice: Codex\n"), "{}", describe(cx, &view));
    // Forward again: the same agent, the same folder, and the same review.
    go_on(cx, handle, &view, "welcome-next");
    go_on(cx, handle, &view, "welcome-folders-start");
    assert_eq!(describe(cx, &view), review, "the review is as it was");
    assert!(heard_so_far(&heard).is_empty() && nothing_written(&home, &places) && fetched().is_empty(), "{:?}", files_under(&home, &places));
    finish(&home);
}

#[gpui_kit::test]
fn changing_the_agent_from_the_review_gives_the_review_of_the_new_agent_and_nothing_of_the_old(cx: &mut TestAppContext) {
    let (home, places) = home_of("steps-change");
    for agent in [Agent::Claude, Agent::Codex] {
        folder_of(&home, agent);
    }
    stand_in_folders(vec![offered(&home, "alpha")]);
    let _history = History;
    let (_guard, handle, view) = first_run_card(cx, vec![ready(Agent::Claude), ready(Agent::Codex)], Some(places.clone()));
    let (heard, _listening) = listen(cx, &view);
    choose(cx, handle, &view, Agent::Claude);
    click(cx, handle, &view, "welcome-next");
    go_on(cx, handle, &view, "welcome-folders-start");
    let first = describe(cx, &view);
    assert!(first.contains("  changes: Changes for Claude Code only:\n") && first.contains(".claude") && !first.contains(".codex"), "{first}");
    // The word beside the agent goes back to its step, where another agent is chosen and the folder stays.
    click(cx, handle, &view, "welcome-review-agent-change");
    assert_eq!(page_of(cx, &view), "agent");
    choose(cx, handle, &view, Agent::Codex);
    go_on(cx, handle, &view, "welcome-next");
    assert!(ticked_folder(&describe(cx, &view)).is_some_and(|line| line.contains("alpha")), "{}", describe(cx, &view));
    go_on(cx, handle, &view, "welcome-folders-start");
    let second = describe(cx, &view);
    assert!(second.contains("  agent: Codex (") && second.contains("  changes: Changes for Codex only:\n"), "{second}");
    assert!(second.contains(".codex") && !second.contains(".claude"), "the plan is the new agent's and no trace of the old one is left in it: {second}");
    assert_ne!(will_lines(&first), will_lines(&second));
    assert!(heard_so_far(&heard).is_empty() && nothing_written(&home, &places) && fetched().is_empty());
    // The one press writes for Codex alone.
    go_on(cx, handle, &view, "welcome-review-open");
    assert!(matches!(heard_so_far(&heard).as_slice(), [Heard::Started { agent: Some(Agent::Codex), .. }]));
    assert!(home.join(".codex/skills/cursio/SKILL.md").exists() && !home.join(".claude/skills").exists(), "{:?}", files_under(&home, &places));
    assert_eq!(fetched(), [Agent::Codex.spec().key]);
    finish(&home);
}

/// What was shown is what is done: a plan that the disk has outlived while the review was open is shown again, and the press that found it is not an apply.
#[gpui_kit::test]
fn a_plan_that_the_disk_has_outlived_is_shown_again_and_not_applied_and_the_next_press_applies_what_is_shown(cx: &mut TestAppContext) {
    let (home, places) = home_of("steps-stale-plan");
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
    let shown = will_lines(&describe(cx, &view));
    assert!(!shown.is_empty(), "{}", describe(cx, &view));
    // The agent's own settings file is written by somebody else while the review is open.
    let theirs = home.join(".codex/config.toml");
    std::fs::write(&theirs, "model = \"mine\"\n").unwrap();
    let before = files_under(&home, &places);
    go_on(cx, handle, &view, "welcome-review-open");
    let now = describe(cx, &view);
    assert_eq!(page_of(cx, &view), "review");
    assert!(now.contains("  said: What would be done changed since you looked. Check it, then go on.\n"), "{now}");
    assert_ne!(will_lines(&now), shown, "the review says what is true now: {now}");
    assert!(heard_so_far(&heard).is_empty() && fetched().is_empty(), "the press that found the change started nothing and fetched nothing");
    assert_eq!(files_under(&home, &places), before, "and wrote nothing");
    // The next press is the person's word on what is shown now.
    go_on(cx, handle, &view, "welcome-review-open");
    assert!(matches!(heard_so_far(&heard).as_slice(), [Heard::Started { agent: Some(Agent::Codex), .. }]));
    let kept = std::fs::read_to_string(&theirs).unwrap();
    assert!(kept.contains("model = \"mine\""), "what the person had in the file is still there: {kept}");
    assert_eq!(fetched(), [Agent::Codex.spec().key]);
    finish(&home);
}

#[gpui_kit::test]
fn the_button_of_the_review_writes_once_whatever_the_hand_repeats(cx: &mut TestAppContext) {
    let (home, places) = home_of("steps-once");
    folder_of(&home, Agent::Claude);
    stand_in_folders(vec![offered(&home, "alpha")]);
    let _history = History;
    let (_guard, handle, view) = first_run_card(cx, vec![ready(Agent::Claude)], Some(places.clone()));
    let (heard, _listening) = listen(cx, &view);
    click(cx, handle, &view, "welcome-next");
    go_on(cx, handle, &view, "welcome-folders-start");
    // The press that comes with the step is nobody's, and neither is the second click of a double click.
    just_arrived(cx, &view);
    press_where_it_is(cx, handle, "welcome-review-open", 1);
    assert!(heard_so_far(&heard).is_empty() && nothing_written(&home, &places), "a press that comes with the step is not an apply");
    let_the_failure_be_read(cx, &view);
    press_where_it_is(cx, handle, "welcome-review-open", 2);
    assert!(heard_so_far(&heard).is_empty() && nothing_written(&home, &places), "the second click of a double click is not an apply");
    // The press of the person is one, and what comes after it is not another.
    let_the_failure_be_read(cx, &view);
    press_where_it_is(cx, handle, "welcome-review-open", 1);
    for _ in 0..2 {
        press_where_it_is(cx, handle, "welcome-review-open", 1);
    }
    tap(cx, handle, "enter");
    let heard = heard_so_far(&heard);
    assert!(matches!(heard.as_slice(), [Heard::Started { agent: Some(Agent::Claude), .. }]), "one Thread: {heard:?}");
    assert_eq!(fetched(), [Agent::Claude.spec().key], "and one fetch");
    finish(&home);
}

#[gpui_kit::test]
fn skip_and_escape_on_every_step_leave_the_home_as_it_was_and_start_and_fetch_nothing(cx: &mut TestAppContext) {
    for (at, skip) in ["welcome-skip", "welcome-folders-skip", "welcome-review-skip"].into_iter().enumerate() {
        for by_key in [false, true] {
            let (home, places) = home_of(&format!("steps-skip-{at}-{by_key}"));
            for agent in [Agent::Claude, Agent::Codex] {
                folder_of(&home, agent);
            }
            stand_in_folders(vec![offered(&home, "alpha")]);
            let _history = History;
            let before = files_under(&home, &places);
            let (_guard, handle, view) = first_run_card(cx, vec![ready(Agent::Claude), ready(Agent::Codex)], Some(places.clone()));
            let (heard, _listening) = listen(cx, &view);
            choose(cx, handle, &view, Agent::Codex);
            if at >= 1 {
                go_on(cx, handle, &view, "welcome-next");
            }
            if at >= 2 {
                go_on(cx, handle, &view, "welcome-folders-start");
            }
            assert_eq!(page_of(cx, &view), ["agent", "folders", "review"][at]);
            if by_key {
                cx.simulate_keystrokes(handle, "escape");
            } else {
                click(cx, handle, &view, skip);
            }
            let way = if by_key { "Esc" } else { "Skip" };
            assert_eq!(heard_so_far(&heard), [Heard::Continued { told: skipped(), note: false }], "{way} on step {}", at + 1);
            assert_eq!(files_under(&home, &places), before, "{way} on step {}: the home is as it was", at + 1);
            assert!(fetched().is_empty(), "{way} on step {}: {:?}", at + 1, fetched());
            finish(&home);
        }
    }
}

#[gpui_kit::test]
fn the_card_that_settings_opens_again_says_nothing_when_it_is_skipped_and_starts_no_thread(cx: &mut TestAppContext) {
    let (home, places) = home_of("steps-reopened-skip");
    folder_of(&home, Agent::Claude);
    stand_in_folders(vec![offered(&home, "alpha")]);
    let _history = History;
    let (_guard, handle, view) = first_run_card(cx, vec![ready(Agent::Claude), ready(Agent::Codex)], Some(places.clone()));
    cx.update(|cx| view.update(cx, |view, _| view.reopen()));
    let (heard, _listening) = listen(cx, &view);
    choose(cx, handle, &view, Agent::Codex);
    go_on(cx, handle, &view, "welcome-next");
    click(cx, handle, &view, "welcome-folders-skip");
    assert_eq!(heard_so_far(&heard), [Heard::Done], "a person who asked for the steps is told nothing of them when they leave");
    assert!(nothing_written(&home, &places) && fetched().is_empty());
    finish(&home);
}

#[gpui_kit::test]
fn the_card_that_settings_opens_again_goes_through_the_same_steps_and_opens_the_thread_once(cx: &mut TestAppContext) {
    let (home, places) = home_of("steps-reopened-go");
    folder_of(&home, Agent::Codex);
    stand_in_folders(vec![offered(&home, "alpha")]);
    let _history = History;
    let (_guard, handle, view) = first_run_card(cx, vec![ready(Agent::Claude), ready(Agent::Codex)], Some(places.clone()));
    cx.update(|cx| view.update(cx, |view, _| view.reopen()));
    let (heard, _listening) = listen(cx, &view);
    choose(cx, handle, &view, Agent::Codex);
    go_on(cx, handle, &view, "welcome-next");
    go_on(cx, handle, &view, "welcome-folders-start");
    go_on(cx, handle, &view, "welcome-review-open");
    let heard = heard_so_far(&heard);
    assert!(matches!(heard.as_slice(), [Heard::Started { agent: Some(Agent::Codex), told: Some(_), note: true, .. }]), "{heard:?}");
    finish(&home);
}

#[gpui_kit::test]
fn with_the_switch_of_the_review_off_nothing_is_written_and_the_thread_still_opens(cx: &mut TestAppContext) {
    let (home, places) = home_of("steps-switch-off");
    folder_of(&home, Agent::Claude);
    stand_in_folders(vec![offered(&home, "alpha")]);
    let _history = History;
    let (_guard, handle, view) = first_run_card(cx, vec![ready(Agent::Claude)], Some(places.clone()));
    let (heard, _listening) = listen(cx, &view);
    click(cx, handle, &view, "welcome-next");
    go_on(cx, handle, &view, "welcome-folders-start");
    assert!(describe(cx, &view).contains("  switch: on"), "{}", describe(cx, &view));
    click(cx, handle, &view, "welcome-switch");
    let said = describe(cx, &view);
    assert!(said.contains("  switch: off") && said.contains("Nothing in Claude Code's own settings will change.") && will_lines(&said).is_empty(), "{said}");
    go_on(cx, handle, &view, "welcome-review-open");
    assert_eq!(heard_so_far(&heard), [Heard::Started { folder: home.join("work/alpha"), agent: Some(Agent::Claude), told: None, note: false }]);
    assert!(nothing_written(&home, &places) && fetched().is_empty(), "{:?} {:?}", files_under(&home, &places), fetched());
    finish(&home);
}

/// A look that a newer look has replaced says nothing to the card, whatever it found and whenever it says it; the newer look's word is the card's.
#[gpui_kit::test]
fn the_answer_of_a_look_that_a_newer_look_has_replaced_never_reaches_the_card(cx: &mut TestAppContext) {
    let (home, places) = home_of("steps-stale-look");
    for agent in [Agent::Claude, Agent::Codex] {
        folder_of(&home, agent);
    }
    let (_guard, handle, view) = first_run_card(cx, vec![ready(Agent::Claude), ready(Agent::Codex)], Some(places.clone()));
    choose(cx, handle, &view, Agent::Codex);
    let signed_in = |on: bool| Probe::Answered { version: Some("1.0".into()), signed_in: Some(on) };
    let codex = |cx: &mut TestAppContext| cx.update(|cx| view.read(cx).rows.iter().find(|row| row.agent == Agent::Codex).map(|row| row.probe.clone()));
    // Two looks begin, one after the other, and neither says anything yet.
    stand_in_agents(vec![ready(Agent::Claude), ready(Agent::Codex)]);
    hold_answers();
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            view.ask(cx);
            view.ask(cx);
        })
    });
    let told = held_answers();
    assert_eq!(told.len(), 2);
    assert!(cx.update(|cx| view.read(cx).asking), "the card is asking");
    // The older one says that Codex is signed out, and that it is done: the card does not hear it.
    told[0](Found::Probed(Agent::Codex, signed_in(false)));
    told[0](Found::Done);
    cx.run_until_parked();
    assert_eq!(codex(cx), Some(signed_in(true)), "the answer of the older look is not the card's");
    assert!(cx.update(|cx| view.read(cx).asking), "and it did not end the newer look");
    // The newer one says what it found, and the card takes it in.
    told[1](Found::Probed(Agent::Codex, signed_in(false)));
    told[1](Found::Done);
    cx.run_until_parked();
    assert_eq!(codex(cx), Some(signed_in(false)));
    assert!(!cx.update(|cx| view.read(cx).asking));
    assert!(describe(cx, &view).contains("  choice: Codex\n"), "the choice stays: {}", describe(cx, &view));
    finish(&home);
}

/// A person who signs in elsewhere, or mends the program, and presses Check again, finds the review where it was: the same agent, the same folder, nothing written meanwhile.
#[gpui_kit::test]
fn an_agent_that_signed_in_elsewhere_is_looked_at_again_on_the_review_with_the_same_agent_and_folder(cx: &mut TestAppContext) {
    let (home, places) = home_of("steps-signed-in");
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
    assert!(waiting.contains("  agent: Codex (") && waiting.contains("  folder: alpha (") && will_lines(&waiting).is_empty(), "{waiting}");
    assert!(is_drawn(cx, handle, "welcome-recheck"), "{:?}", drawn(cx, handle));
    // The person signs in in a terminal and presses Check again. The program says so, when it is asked.
    stand_in_agents(vec![ready(Agent::Claude), signed_out(Agent::Codex)]);
    hold_answers();
    click(cx, handle, &view, "welcome-recheck");
    cx.run_until_parked();
    let asked = held_answers();
    assert_eq!(asked.len(), 1, "Codex is asked once");
    asked[0](Found::Probed(Agent::Codex, Probe::Answered { version: Some("1.0".into()), signed_in: Some(true) }));
    asked[0](Found::Done);
    cx.run_until_parked();
    let review = describe(cx, &view);
    assert_eq!(page_of(cx, &view), "review");
    assert!(review.contains("  agent: Codex (") && review.contains("  folder: alpha ("), "the same agent and the same folder: {review}");
    assert!(review.contains("  changes: Changes for Codex only:\n") && !is_drawn(cx, handle, "welcome-recheck"), "{review}");
    assert!(heard_so_far(&heard).is_empty() && nothing_written(&home, &places) && fetched().is_empty(), "looking again wrote nothing");
    go_on(cx, handle, &view, "welcome-review-open");
    assert_eq!(heard_so_far(&heard), [Heard::Started { folder: home.join("work/alpha"), agent: Some(Agent::Codex), told: plan::told_after_review(&[Agent::Codex], &[]), note: true }]);
    finish(&home);
}

/// The program that could not be run, mended, is looked at again by the review's button, and the review goes on with what was chosen.
#[gpui_kit::test]
fn an_agent_that_could_not_be_run_is_looked_at_again_by_the_button_of_the_review_and_the_choice_stays(cx: &mut TestAppContext) {
    let (home, places) = home_of("steps-mended");
    for agent in [Agent::Claude, Agent::Codex] {
        folder_of(&home, agent);
    }
    stand_in_folders(vec![offered(&home, "alpha")]);
    let _history = History;
    let broken = Row { probe: Probe::Broken("it did not start".into()), ..ready(Agent::Codex) };
    let (_guard, handle, view) = first_run_card(cx, vec![ready(Agent::Claude), broken.clone()], Some(places.clone()));
    let (heard, _listening) = listen(cx, &view);
    choose(cx, handle, &view, Agent::Codex);
    click(cx, handle, &view, "welcome-next");
    go_on(cx, handle, &view, "welcome-folders-start");
    let said = describe(cx, &view);
    assert!(said.contains("  agent: Codex (") && said.contains("  cannot run: ") && said.contains("[Check again]"), "{said}");
    // The program is mended; the button looks at it again, and says nothing is written by that.
    stand_in_agents(vec![ready(Agent::Claude), broken]);
    hold_answers();
    go_on(cx, handle, &view, "welcome-review-open");
    cx.run_until_parked();
    let asked = held_answers();
    assert_eq!(asked.len(), 1);
    asked[0](Found::Probed(Agent::Codex, Probe::Answered { version: Some("2.0".into()), signed_in: Some(true) }));
    asked[0](Found::Done);
    cx.run_until_parked();
    let said = describe(cx, &view);
    assert!(said.contains("  agent: Codex (") && said.contains("  folder: alpha ("), "{said}");
    assert!(heard_so_far(&heard).is_empty() && nothing_written(&home, &places) && fetched().is_empty());
    finish(&home);
}

/// Every step shows its foot, whole, in the lowest window, and the card does not draw any more than it did to get there.
#[gpui_kit::test]
fn the_foot_of_every_step_is_whole_in_the_lowest_window(cx: &mut TestAppContext) {
    let (home, places) = home_of("steps-low");
    for agent in [Agent::Claude, Agent::Codex] {
        folder_of(&home, agent);
    }
    stand_in_folders(vec![offered(&home, "alpha"), offered(&home, "beta")]);
    let _history = History;
    FETCHED.with(|fetched| fetched.borrow_mut().clear());
    let (_guard, handle, view) = welcome_window(cx, every_agent_ready(), Some(places.clone()), LOW);
    cx.update(|cx| view.update(cx, |view, cx| view.look_for_folders(cx)));
    choose(cx, handle, &view, Agent::Codex);
    let inside = |cx: &mut TestAppContext, names: &[&str]| {
        let shown = spots(cx, handle);
        for name in names {
            let [left, top, width, height] = shown.get(*name).copied().unwrap_or_else(|| panic!("{name} is not drawn: {:?}", shown.keys().collect::<Vec<_>>()));
            assert!(left >= 0.0 && top >= 0.0 && left + width <= LOW.0 + 0.5 && top + height <= LOW.1 + 0.5, "{name} is at {left}, {top}, {width} by {height} in {LOW:?}");
        }
    };
    inside(cx, &["welcome-skip", "welcome-next"]);
    go_on(cx, handle, &view, "welcome-next");
    inside(cx, &["welcome-back", "welcome-folders-skip", "welcome-folders-start"]);
    go_on(cx, handle, &view, "welcome-folders-start");
    inside(cx, &["welcome-back", "welcome-review-skip", "welcome-review-open"]);
    finish(&home);
}

/// With nobody chosen Continue is off, and it stays off while the programs are still being asked: a press that waits for them would wait for nothing, since no agent is the person's pick yet.
#[gpui_kit::test]
fn continue_is_off_with_nobody_chosen_also_while_the_programs_are_still_asked_and_a_press_waits_for_nothing(cx: &mut TestAppContext) {
    let (home, places) = home_of("steps-looking");
    for agent in [Agent::Claude, Agent::Codex] {
        folder_of(&home, agent);
    }
    let (_guard, handle, view) = first_run_card(cx, vec![ready(Agent::Claude), ready(Agent::Codex)], Some(places.clone()));
    let (heard, _listening) = listen(cx, &view);
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            view.asking = true;
            cx.notify();
        })
    });
    assert!(describe(cx, &view).contains("[Continue (off)]"), "{}", describe(cx, &view));
    click(cx, handle, &view, "welcome-next");
    cx.simulate_keystrokes(handle, "enter");
    let said = describe(cx, &view);
    assert!(!said.contains("continue: waiting") && !is_drawn(cx, handle, "welcome-continue-spin"), "no press is kept for nobody: {said}");
    assert_eq!(page_of(cx, &view), "agent");
    // An agent that is chosen while the programs are asked is the pick, and the press for it is kept until they have answered.
    cx.update(|cx| view.update(cx, |view, cx| view.choose(Agent::Codex, cx)));
    assert!(!describe(cx, &view).contains("(off)"), "{}", describe(cx, &view));
    assert!(heard_so_far(&heard).is_empty() && nothing_written(&home, &places) && fetched().is_empty(), "{:?}", files_under(&home, &places));
    finish(&home);
}

#[gpui_kit::test]
fn escape_then_reopen_starts_only_the_agent_confirmed_on_the_second_card(cx: &mut TestAppContext) {
    let (home, places) = home_of("steps-cancel-return");
    folder_of(&home, Agent::Codex);
    let _history = History;
    let folder = offered(&home, "alpha");
    let before = files_under(&home, &places);
    for returning in [false, true] {
        stand_in_folders(vec![folder.clone()]);
        let (_guard, handle, view) = first_run_card(cx, vec![ready(Agent::Claude), ready(Agent::Codex)], Some(places.clone()));
        if returning {
            cx.update(|cx| view.update(cx, |view, _| view.reopen()));
        }
        let (heard, _listening) = listen(cx, &view);
        choose(cx, handle, &view, if returning { Agent::Codex } else { Agent::Claude });
        go_on(cx, handle, &view, "welcome-next");
        go_on(cx, handle, &view, "welcome-folders-start");
        assert!(heard_so_far(&heard).is_empty() && fetched().is_empty());
        if returning {
            go_on(cx, handle, &view, "welcome-review-open");
            assert!(matches!(heard_so_far(&heard).as_slice(), [Heard::Started { agent: Some(Agent::Codex), folder, .. }] if *folder == home.join("work/alpha")));
        } else {
            cx.simulate_keystrokes(handle, "escape");
            assert!(matches!(heard_so_far(&heard).as_slice(), [Heard::Continued { note: false, .. }]));
            assert!(fetched().is_empty());
            assert_eq!(files_under(&home, &places), before);
        }
    }
    finish(&home);
}
