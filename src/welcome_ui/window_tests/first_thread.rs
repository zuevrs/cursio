//! The card of a first run asks which agent the first Thread is of, then in which folder, and then shows what will be done for that agent before any of it is (`steps`, `folders_page`,
//! `choosing`): nobody is chosen for the person where two agents are ready, nothing is written or fetched before the review's one button and then only for the agent that was chosen, an agent
//! that is not here or has to sign in keeps the choice and the folder, Skip and Esc end the card on any step with nothing done, and a repeated Enter opens one Thread. Every file is in a home of
//! the test's own, no program is run and nothing outside the test's home is read.

use super::*;
use crate::welcome::folders::Folder;
use folders_page::stand_in_folders;

/// The card of a first run over these rows: it was told to look in the history, which a test that gives none finds empty.
pub(super) fn first_run_card(cx: &mut TestAppContext, rows: Vec<Row>, places: Option<Places>) -> (WindowGuard, AnyWindowHandle, Entity<WelcomeView>) {
    FETCHED.with(|fetched| fetched.borrow_mut().clear());
    let (guard, handle, view) = welcome_window(cx, rows, places, WIDE);
    cx.update(|cx| view.update(cx, |view, cx| view.look_for_folders(cx)));
    (guard, handle, view)
}

/// What the cards of this thread asked the adapters' fetch for, by the cards' keys.
pub(super) fn fetched() -> Vec<&'static str> {
    FETCHED.with(|fetched| fetched.borrow().clone())
}

/// What the window has been asked for so far, taken.
pub(super) fn heard_so_far(heard: &Rc<RefCell<Vec<Heard>>>) -> Vec<Heard> {
    std::mem::take(&mut *heard.borrow_mut())
}

/// The person presses the mark of an agent, as a click does.
pub(super) fn choose(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<WelcomeView>, agent: Agent) {
    let name = format!("welcome-mark-{}", crate::probe::slug(agent.title(), String::new));
    bring_into_view(cx, handle, view, &name);
    press_where_it_is(cx, handle, &name, 1);
}

/// A folder that the step offers and that is there: a folder of the test's own under its home.
pub(super) fn offered(home: &Path, name: &str) -> Folder {
    let path = home.join("work").join(name);
    std::fs::create_dir_all(&path).unwrap();
    Folder { path, name: name.to_string(), shown: format!("/work/{name}"), agent: Some(crate::sessions::Product::Claude), ago: "1h ago".to_string(), editor: None }
}

/// What the step offers to the cards of this test, taken back when the test ends (the thread may run another).
pub(super) struct History;

impl Drop for History {
    fn drop(&mut self) {
        stand_in_folders(Vec::new());
    }
}

/// Whether nothing at all was written in the home of the test but the library it made first.
pub(super) fn nothing_written(home: &Path, places: &Places) -> bool {
    files_under(home, places).is_empty()
}

/// The step that the card is on: `agent`, `folders` or `review`.
pub(super) fn page_of(cx: &mut TestAppContext, view: &Entity<WelcomeView>) -> String {
    describe(cx, view).lines().find_map(|line| line.trim().strip_prefix("page: ").map(str::to_string)).unwrap_or_default()
}

/// The person presses the button of the step, once the step has been in front of them for a while (a press that comes with the step is nobody's, `Settling`).
pub(super) fn go_on(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<WelcomeView>, name: &'static str) {
    let_the_failure_be_read(cx, view);
    click(cx, handle, view, name);
}

/// What the first run says, once, when it is skipped: nothing was changed and where the steps come back.
pub(super) fn skipped() -> Option<String> {
    Some(tr!(steps::SKIPPED).to_string())
}

#[gpui_kit::test]
fn with_two_agents_ready_nobody_is_chosen_and_continue_goes_nowhere_until_the_person_chooses(cx: &mut TestAppContext) {
    let (home, places) = home_of("first-two");
    for agent in [Agent::Claude, Agent::Codex] {
        folder_of(&home, agent);
    }
    let (_guard, handle, view) = first_run_card(cx, vec![ready(Agent::Claude), ready(Agent::Codex)], Some(places.clone()));
    let said = describe(cx, &view);
    assert_eq!(page_of(cx, &view), "agent");
    assert!(said.contains("[Continue (off)]"), "{said}");
    assert!(!said.contains("  choice: ") && !said.contains("  will:") && !said.contains("  switch:"), "nobody is chosen for the person, and nothing is said to be changed here: {said}");
    assert!(!is_drawn(cx, handle, "welcome-switch") && is_drawn(cx, handle, "welcome-mark-codex"), "{:?}", drawn(cx, handle));
    // Continue with nobody chosen goes nowhere, and Skip ends the card at once: no Thread, nothing written, nothing fetched.
    let (heard, _listening) = listen(cx, &view);
    click(cx, handle, &view, "welcome-next");
    assert_eq!(page_of(cx, &view), "agent", "nobody is chosen: Continue has nowhere to go");
    assert!(heard_so_far(&heard).is_empty());
    click(cx, handle, &view, "welcome-skip");
    assert_eq!(heard_so_far(&heard), [Heard::Continued { told: skipped(), note: false }]);
    assert!(nothing_written(&home, &places) && fetched().is_empty(), "{:?} {:?}", files_under(&home, &places), fetched());
    finish(&home);
}

/// Mended to the new fact (the agent, the folder and the review are three steps, and the dialog for a folder only gives the folder that is selected): what Continue would change is said by the review
/// before the one button that writes it, and the Thread opens in the folder that the dialog gave, for the agent that was chosen and for no other.
#[gpui_kit::test]
fn choosing_the_second_agent_sets_up_the_second_after_the_review_and_starts_its_thread_in_the_folder_the_dialog_gave(cx: &mut TestAppContext) {
    let (home, places) = home_of("first-second");
    for agent in [Agent::Claude, Agent::Codex] {
        folder_of(&home, agent);
    }
    let work = home.join("work").join("api");
    std::fs::create_dir_all(&work).unwrap();
    let (_guard, handle, view) = first_run_card(cx, vec![ready(Agent::Claude), ready(Agent::Codex)], Some(places.clone()));
    let (heard, _listening) = listen(cx, &view);
    // The second of the two is chosen by a press on its mark; nothing is said to change yet, and nothing is.
    choose(cx, handle, &view, Agent::Codex);
    let said = describe(cx, &view);
    assert!(said.contains("  choice: Codex\n") && !said.contains("  will:"), "{said}");
    assert!(nothing_written(&home, &places) && fetched().is_empty());
    click(cx, handle, &view, "welcome-next");
    // The step of a clean machine: no folder is offered, and the one button is the system's dialog.
    let page = describe(cx, &view);
    assert!(page.contains("  page: folders\n") && page.contains("  first thread: Your first Thread is with Codex.\n") && !page.contains("  folder 1:"), "{page}");
    go_on(cx, handle, &view, "welcome-folders-start");
    assert!(cx.did_prompt_for_paths(), "the system's dialog for a folder was asked for");
    let chosen = work.clone();
    cx.simulate_path_prompt_response(move |_| Some(vec![chosen.clone()]));
    cx.run_until_parked();
    // The folder that the dialog gave is selected, not started in.
    let page = describe(cx, &view);
    assert!(heard_so_far(&heard).is_empty() && page.contains("  folder 1: api,") && page.contains("[ticked]"), "{page}");
    assert!(nothing_written(&home, &places) && fetched().is_empty());
    // Continue goes to the review, which says what will be done for Codex and for nobody else, and changes nothing.
    go_on(cx, handle, &view, "welcome-folders-start");
    let review = describe(cx, &view);
    assert_eq!(page_of(cx, &view), "review");
    assert!(review.contains("  agent: Codex (") && review.contains("  folder: api ("), "{review}");
    assert!(review.contains("  changes: Changes for Codex only:\n") && review.contains(".codex") && !review.contains(".claude"), "{review}");
    assert!(review.contains("  switch: on"), "{review}");
    assert!(nothing_written(&home, &places) && fetched().is_empty(), "saying what would change changes nothing");
    // The button of the review writes once and opens the Thread.
    go_on(cx, handle, &view, "welcome-review-open");
    assert_eq!(heard_so_far(&heard), [Heard::Started { folder: work, agent: Some(Agent::Codex), told: plan::told_after_review(&[Agent::Codex], &[]), note: true }]);
    // Codex was set up and fetched for, and Claude Code, which is ready too, is as the person left it.
    assert!(home.join(".codex/skills/cursio/SKILL.md").exists());
    assert!(!home.join(".claude/skills").exists() && !home.join(".claude/settings.json").exists(), "{:?}", files_under(&home, &places));
    assert_eq!(fetched(), [Agent::Codex.spec().key]);
    finish(&home);
}

#[gpui_kit::test]
fn the_only_agent_that_is_ready_is_chosen_in_sight_and_the_person_can_let_it_go(cx: &mut TestAppContext) {
    let (home, places) = home_of("first-one");
    folder_of(&home, Agent::Claude);
    let (_guard, handle, view) = first_run_card(cx, vec![ready(Agent::Claude), away(Agent::Codex), signed_out(Agent::Pi)], Some(places.clone()));
    let said = describe(cx, &view);
    // Mended to the new fact: the first step says how the agent stands and what comes next; what would change for it is the review's to say.
    assert!(said.contains("  choice: Claude Code\n") && !said.contains("  will:") && !said.contains("  changes:"), "{said}");
    // Letting go is a press on the mark that is chosen: nobody is chosen, and the card does not choose again by itself.
    choose(cx, handle, &view, Agent::Claude);
    let said = describe(cx, &view);
    assert!(said.contains("  choice: nobody\n") && said.contains("(off)"), "{said}");
    cx.update(|cx| view.update(cx, |view, cx| view.heard(Found::Done, cx)));
    assert!(describe(cx, &view).contains("  choice: nobody\n"), "what the person did is not undone by the card: {}", describe(cx, &view));
    // Esc then sets nothing up, fetches nothing and starts nothing. Mended to the new fact: on the first run it is a Skip, and says where the steps come back.
    let (heard, _listening) = listen(cx, &view);
    cx.simulate_keystrokes(handle, "escape");
    assert_eq!(heard_so_far(&heard), [Heard::Continued { told: skipped(), note: false }]);
    assert!(nothing_written(&home, &places) && fetched().is_empty());
    finish(&home);
}

/// Mended to the new fact (Continue does not wait for an agent that is not here: the folder can be chosen meanwhile, and the review is where the agent is looked at again, with its button): the
/// agent and the folder stay through the looks, nothing stands in for the agent, and nothing is written until it is here and the person has pressed the button.
#[gpui_kit::test]
fn a_chosen_agent_that_is_not_here_goes_on_to_the_review_where_it_is_looked_at_again_and_nothing_stands_in_for_it(cx: &mut TestAppContext) {
    let (home, places) = home_of("first-absent");
    folder_of(&home, Agent::Claude);
    stand_in_folders(vec![offered(&home, "alpha")]);
    let _history = History;
    let (_guard, handle, view) = first_run_card(cx, vec![ready(Agent::Claude), away(Agent::Codex)], Some(places.clone()));
    let (heard, _listening) = listen(cx, &view);
    choose(cx, handle, &view, Agent::Codex);
    let said = describe(cx, &view);
    assert!(said.contains("  choice: Codex\n") && said.contains("  line: Codex is not installed: "), "{said}");
    click(cx, handle, &view, "welcome-next");
    assert!(describe(cx, &view).contains("  first thread: Your first Thread is with Codex.\n"), "{}", describe(cx, &view));
    go_on(cx, handle, &view, "welcome-folders-start");
    let review = describe(cx, &view);
    assert_eq!(page_of(cx, &view), "review");
    assert!(review.contains("  agent: Codex (") && review.contains("  folder: alpha ("), "{review}");
    assert!(!review.contains("  will:"), "nothing is said to be done for an agent that is not here: {review}");
    // The button of the review looks again, and writes, fetches and starts nothing; Claude Code, which is ready, does not stand in.
    stand_in_agents(vec![ready(Agent::Claude), away(Agent::Codex)]);
    go_on(cx, handle, &view, "welcome-review-open");
    cx.run_until_parked();
    assert_eq!(page_of(cx, &view), "review");
    assert!(heard_so_far(&heard).is_empty() && nothing_written(&home, &places) && fetched().is_empty());
    // The program is put in meanwhile: the next press finds it, with the same agent and folder in the review, and is not an apply.
    stand_in_agents(vec![ready(Agent::Claude), ready(Agent::Codex)]);
    go_on(cx, handle, &view, "welcome-review-open");
    cx.run_until_parked();
    let review = describe(cx, &view);
    assert!(review.contains("  agent: Codex (") && review.contains("  folder: alpha (") && review.contains("  changes: Changes for Codex only:\n"), "{review}");
    assert!(heard_so_far(&heard).is_empty() && nothing_written(&home, &places) && fetched().is_empty(), "finding the agent is no apply");
    // The one after it opens the Thread of Codex, in that folder, once.
    go_on(cx, handle, &view, "welcome-review-open");
    let heard = heard_so_far(&heard);
    assert!(matches!(heard.as_slice(), [Heard::Started { folder, agent: Some(Agent::Codex), told: Some(_), note: true }] if *folder == home.join("work/alpha")), "{heard:?}");
    assert!(home.join(".codex/skills/cursio/SKILL.md").exists() && !home.join(".claude/skills").exists(), "{:?}", files_under(&home, &places));
    finish(&home);
}

/// Mended to the new fact (the Thread of an agent that has to sign in opens from the review, which says nothing is written for it): the Thread is still the one of the agent that was chosen.
#[gpui_kit::test]
fn a_chosen_agent_that_has_to_sign_in_is_not_written_to_and_its_thread_is_still_the_one_that_opens(cx: &mut TestAppContext) {
    let (home, places) = home_of("first-signed-out");
    for agent in [Agent::Claude, Agent::Codex] {
        folder_of(&home, agent);
    }
    stand_in_folders(vec![offered(&home, "alpha")]);
    let _history = History;
    let (_guard, handle, view) = first_run_card(cx, vec![ready(Agent::Claude), signed_out(Agent::Codex)], Some(places.clone()));
    assert!(describe(cx, &view).contains("  choice: Claude Code\n"), "the one that can be set up is chosen first: {}", describe(cx, &view));
    let (heard, _listening) = listen(cx, &view);
    choose(cx, handle, &view, Agent::Codex);
    let said = describe(cx, &view);
    assert!(said.contains("  choice: Codex\n") && said.contains("  line: Codex needs sign-in."), "{said}");
    // The agent that has to sign in goes on to the review: there is nothing to set up for it yet, and nothing is set up for Claude Code in its place.
    click(cx, handle, &view, "welcome-next");
    go_on(cx, handle, &view, "welcome-folders-start");
    let review = describe(cx, &view);
    assert!(review.contains("  agent: Codex (") && review.contains("  folder: alpha (") && !review.contains("  will:"), "{review}");
    assert!(is_drawn(cx, handle, "welcome-recheck"), "a person who signs in elsewhere can have the review look again: {:?}", drawn(cx, handle));
    go_on(cx, handle, &view, "welcome-review-open");
    assert_eq!(heard_so_far(&heard), [Heard::Started { folder: home.join("work/alpha"), agent: Some(Agent::Codex), told: None, note: false }]);
    assert!(nothing_written(&home, &places) && fetched().is_empty(), "{:?} {:?}", files_under(&home, &places), fetched());
    finish(&home);
}

#[gpui_kit::test]
fn an_agent_that_vanishes_after_it_was_chosen_is_not_replaced_by_one_that_is_ready(cx: &mut TestAppContext) {
    let (home, places) = home_of("first-vanished");
    for agent in [Agent::Claude, Agent::Codex] {
        folder_of(&home, agent);
    }
    let (_guard, handle, view) = first_run_card(cx, vec![ready(Agent::Claude), ready(Agent::Codex)], Some(places.clone()));
    choose(cx, handle, &view, Agent::Codex);
    assert!(describe(cx, &view).contains("  choice: Codex\n"));
    // The program is gone when the card looks again: the choice stays, and says what is next for it. Nothing is chosen in its place.
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            view.rows[1] = away(Agent::Codex);
            view.heard(Found::Done, cx);
        })
    });
    let said = describe(cx, &view);
    assert!(said.contains("  choice: Codex\n") && said.contains("  line: Codex is not installed: "), "{said}");
    let (heard, _listening) = listen(cx, &view);
    click(cx, handle, &view, "welcome-next");
    let page = describe(cx, &view);
    assert!(page.contains("  page: folders\n") && page.contains("  first thread: Your first Thread is with Codex.\n"), "{page}");
    assert!(heard_so_far(&heard).is_empty() && nothing_written(&home, &places) && fetched().is_empty());
    finish(&home);
}

#[gpui_kit::test]
fn with_no_agent_found_nothing_is_chosen_and_an_absent_agent_can_still_be_the_choice(cx: &mut TestAppContext) {
    let (home, places) = home_of("first-none");
    let (_guard, handle, view) = first_run_card(cx, none_found(), Some(places.clone()));
    let said = describe(cx, &view);
    assert!(said.contains("  line: No agent found on this Mac: Settings, Agents shows how to install one\n") && !said.contains("  choice: Claude"), "{said}");
    // A person who is about to install an agent says which one comes first, and the steps go on without it.
    choose(cx, handle, &view, Agent::Gemini);
    let said = describe(cx, &view);
    assert!(said.contains("  choice: Gemini CLI\n") && said.contains("  line: Gemini CLI is not installed: "), "{said}");
    let (heard, _listening) = listen(cx, &view);
    click(cx, handle, &view, "welcome-next");
    assert_eq!(page_of(cx, &view), "folders");
    assert!(heard_so_far(&heard).is_empty() && nothing_written(&home, &places));
    // Esc is the way out, and starts nothing.
    cx.simulate_keystrokes(handle, "escape");
    assert_eq!(heard_so_far(&heard), [Heard::Continued { told: skipped(), note: false }]);
    finish(&home);
}

/// Mended to the new fact (the dialog only selects, Back keeps what was chosen, and Esc is a Skip with a line of its own): a dialog that is cancelled changes nothing, and neither does going back.
#[gpui_kit::test]
fn escape_a_cancelled_dialog_and_back_write_fetch_and_start_nothing_and_keep_the_choice(cx: &mut TestAppContext) {
    let (home, places) = home_of("first-cancel");
    for agent in [Agent::Claude, Agent::Codex] {
        folder_of(&home, agent);
    }
    let (_guard, handle, view) = first_run_card(cx, vec![ready(Agent::Claude), ready(Agent::Codex)], Some(places.clone()));
    let (heard, _listening) = listen(cx, &view);
    choose(cx, handle, &view, Agent::Codex);
    click(cx, handle, &view, "welcome-next");
    go_on(cx, handle, &view, "welcome-folders-start");
    // The dialog is cancelled: the step and the agent stay, and nothing is started.
    cx.simulate_path_prompt_response(|_| None);
    cx.run_until_parked();
    assert!(heard_so_far(&heard).is_empty());
    assert!(describe(cx, &view).contains("  first thread: Your first Thread is with Codex.\n"), "{}", describe(cx, &view));
    // Back keeps the agent, and Continue brings the step again with nothing lost.
    click(cx, handle, &view, "welcome-back");
    assert_eq!(page_of(cx, &view), "agent");
    assert!(describe(cx, &view).contains("  choice: Codex\n"), "{}", describe(cx, &view));
    go_on(cx, handle, &view, "welcome-next");
    assert_eq!(page_of(cx, &view), "folders");
    // Esc on the step ends the card as a Skip does, and no Thread is started, though an agent is chosen.
    cx.simulate_keystrokes(handle, "escape");
    assert_eq!(heard_so_far(&heard), [Heard::Continued { told: skipped(), note: false }]);
    assert!(nothing_written(&home, &places) && fetched().is_empty());
    finish(&home);
}

#[gpui_kit::test]
fn escape_on_the_card_with_an_agent_chosen_sets_up_fetches_and_starts_nothing(cx: &mut TestAppContext) {
    let (home, places) = home_of("first-esc");
    for agent in [Agent::Claude, Agent::Codex] {
        folder_of(&home, agent);
    }
    let (_guard, handle, view) = first_run_card(cx, vec![ready(Agent::Claude), ready(Agent::Codex)], Some(places.clone()));
    let (heard, _listening) = listen(cx, &view);
    choose(cx, handle, &view, Agent::Codex);
    cx.simulate_keystrokes(handle, "escape");
    // Mended to the new fact: on the first run Esc is a Skip, and says once where the steps come back.
    assert_eq!(heard_so_far(&heard), [Heard::Continued { told: skipped(), note: false }]);
    assert!(nothing_written(&home, &places) && fetched().is_empty(), "{:?} {:?}", files_under(&home, &places), fetched());
    finish(&home);
}

/// Mended to the new fact (three steps, an Enter for each, and the Thread opens from the review): a hand that is slow to lift presses nothing on the step that has just come, and one card opens one Thread.
#[gpui_kit::test]
fn a_repeated_enter_ends_the_card_once_and_opens_one_thread(cx: &mut TestAppContext) {
    let (home, places) = home_of("first-enter");
    folder_of(&home, Agent::Claude);
    stand_in_folders(vec![offered(&home, "alpha")]);
    let _history = History;
    let (_guard, handle, view) = first_run_card(cx, vec![ready(Agent::Claude), away(Agent::Codex)], Some(places.clone()));
    let (heard, _listening) = listen(cx, &view);
    // Enter on the first step is Continue, and the Enter that comes at once is not a press of the step that has just come.
    tap(cx, handle, "enter");
    tap(cx, handle, "enter");
    assert_eq!(page_of(cx, &view), "folders");
    let_the_failure_be_read(cx, &view);
    tap(cx, handle, "enter");
    tap(cx, handle, "enter");
    assert_eq!(page_of(cx, &view), "review", "one Enter for each step");
    assert!(heard_so_far(&heard).is_empty() && nothing_written(&home, &places) && fetched().is_empty());
    // Enter on the review opens the Thread once, whatever follows it.
    let_the_failure_be_read(cx, &view);
    for _ in 0..3 {
        tap(cx, handle, "enter");
    }
    let heard = heard_so_far(&heard);
    assert!(matches!(heard.as_slice(), [Heard::Started { agent: Some(Agent::Claude), .. }]), "one Thread is started by one card: {heard:?}");
    assert_eq!(fetched(), [Agent::Claude.spec().key], "and its adapter is asked for once");
    finish(&home);
}

#[gpui_kit::test]
fn a_recent_folder_that_disappears_is_said_on_the_step_and_taken_off_it_and_the_choice_and_the_other_folders_stay(cx: &mut TestAppContext) {
    let (home, places) = home_of("first-vanished-folder");
    folder_of(&home, Agent::Claude);
    let alpha = offered(&home, "alpha");
    let beta = offered(&home, "beta");
    let alpha_path = alpha.path.clone();
    let beta_path = beta.path.clone();
    stand_in_folders(vec![alpha, beta]);
    let _history = History;
    let (_guard, handle, view) = first_run_card(cx, vec![ready(Agent::Claude), signed_out(Agent::Codex)], Some(places.clone()));
    let (heard, _listening) = listen(cx, &view);
    click(cx, handle, &view, "welcome-next");
    // The folder that is ticked is gone when it is asked for.
    std::fs::remove_dir_all(&alpha_path).unwrap();
    go_on(cx, handle, &view, "welcome-folders-start");
    assert_eq!(page_of(cx, &view), "folders", "a folder that is not there is not gone on with");
    let said = describe(cx, &view);
    assert!(said.contains("  refused: ") && said.contains("is not there any more."), "{said}");
    assert!(said.contains("  first thread: Your first Thread is with Claude Code.\n") && said.contains("  folder 1: beta,") && !said.contains("  folder 2:"), "{said}");
    // The next Continue is the folder that took its place, for the same agent, and the review names it.
    go_on(cx, handle, &view, "welcome-folders-start");
    assert!(describe(cx, &view).contains("  folder: beta ("), "{}", describe(cx, &view));
    go_on(cx, handle, &view, "welcome-review-open");
    let heard = heard_so_far(&heard);
    assert!(matches!(heard.as_slice(), [Heard::Started { folder, agent: Some(Agent::Claude), .. }] if *folder == beta_path), "{heard:?}");
    finish(&home);
}

/// The folder is looked at once more at the press that writes: a folder that went while the review was open sends the person back to the step, and nothing is written.
#[gpui_kit::test]
fn a_folder_that_goes_while_the_review_is_open_sends_the_person_back_to_the_step_and_nothing_is_written(cx: &mut TestAppContext) {
    let (home, places) = home_of("first-folder-gone-in-review");
    folder_of(&home, Agent::Claude);
    let alpha = offered(&home, "alpha");
    let alpha_path = alpha.path.clone();
    stand_in_folders(vec![alpha]);
    let _history = History;
    let (_guard, handle, view) = first_run_card(cx, vec![ready(Agent::Claude)], Some(places.clone()));
    let (heard, _listening) = listen(cx, &view);
    click(cx, handle, &view, "welcome-next");
    go_on(cx, handle, &view, "welcome-folders-start");
    assert_eq!(page_of(cx, &view), "review");
    std::fs::remove_dir_all(&alpha_path).unwrap();
    go_on(cx, handle, &view, "welcome-review-open");
    let said = describe(cx, &view);
    assert_eq!(page_of(cx, &view), "folders", "{said}");
    assert!(said.contains("  refused: ") && !said.contains("  folder 1:"), "the folder is said to be gone and is taken off the step: {said}");
    assert!(heard_so_far(&heard).is_empty() && nothing_written(&home, &places) && fetched().is_empty(), "{:?} {:?}", files_under(&home, &places), fetched());
    finish(&home);
}

/// A card on the review of Claude Code, whose folder cannot be written to, after the first press of its button: what could not be done is said, and the card is still there.
#[cfg(unix)]
fn after_a_refusal(cx: &mut TestAppContext, name: &str) -> Option<(PathBuf, Places, WindowGuard, AnyWindowHandle, Entity<WelcomeView>, Rc<RefCell<Vec<Heard>>>, gpui_kit::Subscription)> {
    let (home, places) = home_where_claude_cannot_be_written(name);
    if can_write_where_it_should_not(&home) {
        finish(&home);
        return None;
    }
    stand_in_folders(vec![offered(&home, "alpha")]);
    let (guard, handle, view) = first_run_card(cx, vec![ready(Agent::Claude), ready(Agent::Codex)], Some(places.clone()));
    let (heard, listening) = listen(cx, &view);
    choose(cx, handle, &view, Agent::Claude);
    click(cx, handle, &view, "welcome-next");
    go_on(cx, handle, &view, "welcome-folders-start");
    go_on(cx, handle, &view, "welcome-review-open");
    let said = describe(cx, &view);
    assert_eq!(page_of(cx, &view), "review", "{said}");
    assert!(heard_so_far(&heard).is_empty() && said.contains("  failed: Claude Code could not be set up: "), "{said}");
    assert!(said.contains("  agent: Claude Code ("), "the agent stays: {said}");
    assert!(!home.join(".codex/skills").exists(), "Codex, which is ready too, is not written to for Claude Code");
    Some((home, places, guard, handle, view, heard, listening))
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_refusal_to_write_keeps_the_review_and_the_choice_and_skip_says_what_could_not_be_done(cx: &mut TestAppContext) {
    let _history = History;
    let Some((home, _places, _guard, handle, view, heard, _listening)) = after_a_refusal(cx, "first-refused-skip") else { return };
    // Skip is a way out that starts nothing, and says what could not be done, and never that nothing was changed.
    click(cx, handle, &view, "welcome-review-skip");
    let heard = heard_so_far(&heard);
    assert!(matches!(heard.as_slice(), [Heard::Continued { told: Some(told), .. }] if told.contains("Claude Code could not be set up")), "{heard:?}");
    finish(&home);
}

#[cfg(unix)]
#[gpui_kit::test]
fn repeated_refusal_requires_explicit_opt_out_before_launch(cx: &mut TestAppContext) {
    let _history = History;
    let Some((home, _places, _guard, handle, view, heard, _listening)) = after_a_refusal(cx, "first-refused-go-on") else { return };
    go_on(cx, handle, &view, "welcome-review-open");
    assert!(heard_so_far(&heard).is_empty() && fetched().is_empty());
    assert_eq!(page_of(cx, &view), "review");
    click(cx, handle, &view, "welcome-switch");
    go_on(cx, handle, &view, "welcome-review-open");
    assert!(matches!(heard_so_far(&heard).as_slice(), [Heard::Started { agent: Some(Agent::Claude), note: false, .. }]));
    assert!(fetched().is_empty());
    finish(&home);
}

#[gpui_kit::test]
fn the_card_that_the_menu_opens_again_keeps_its_switch_for_every_agent_and_asks_nobody(cx: &mut TestAppContext) {
    let (home, places) = home_of("first-again");
    for agent in [Agent::Claude, Agent::Codex] {
        folder_of(&home, agent);
    }
    // No card but the first run's is told to look for folders: this one is the palette's.
    let (_guard, handle, view) = welcome_window(cx, vec![ready(Agent::Claude), ready(Agent::Codex)], Some(places.clone()), WIDE);
    let said = describe(cx, &view);
    assert!(said.contains("  switch: on") && !said.contains("  choice: ") && !said.contains("Choose the agent"), "{said}");
    // Its marks are not pressed: a press on one chooses nothing.
    click(cx, handle, &view, "welcome-mark-codex");
    assert!(!describe(cx, &view).contains("  choice: "), "{}", describe(cx, &view));
    let (heard, _listening) = listen(cx, &view);
    click(cx, handle, &view, "welcome-next");
    let heard = heard_so_far(&heard);
    assert!(matches!(heard.as_slice(), [Heard::Continued { told: Some(told), note: true }] if told.contains("Claude Code") && told.contains("Codex")), "{heard:?}");
    for folder in [".claude", ".codex"] {
        assert!(home.join(folder).join("skills/cursio/SKILL.md").exists(), "{folder}");
    }
    finish(&home);
}

#[cfg(unix)]
#[gpui_kit::test]
fn changing_agent_after_a_refusal_discards_the_old_apply_and_starts_only_the_new_thread(cx: &mut TestAppContext) {
    let _history = History;
    let Some((home, _places, _guard, handle, view, heard, _listening)) = after_a_refusal(cx, "first-refused-change") else { return };
    click(cx, handle, &view, "welcome-review-agent-change");
    choose(cx, handle, &view, Agent::Codex);
    go_on(cx, handle, &view, "welcome-next");
    go_on(cx, handle, &view, "welcome-folders-start");
    cx.update(|cx| {
        let card = view.read(cx);
        assert!(card.partial.is_none() && card.failed.is_empty() && !card.tried);
    });
    assert!(heard_so_far(&heard).is_empty() && fetched().is_empty());
    go_on(cx, handle, &view, "welcome-review-open");
    assert!(matches!(heard_so_far(&heard).as_slice(), [Heard::Started { agent: Some(Agent::Codex), folder, .. }] if *folder == home.join("work/alpha")));
    finish(&home);
}
