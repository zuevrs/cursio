//! The card of a first run asks which agent the first Thread is of, and Continue takes that agent and the folder after it all the way to the window (`choosing`, `folders_page`): nobody
//! is chosen for the person where two agents are ready, what Continue would change is said before it is pressed and is done for the agent that was chosen and for no other, an agent that
//! is not here or has to sign in keeps the choice and the folder, and Esc, Cancel and a repeated Enter write, fetch and start nothing more than they were asked. Every file is in a home of the test's own, no
//! program is run and nothing outside the test's home is read.

// The tests of this file make folders and files of agents, which `folder_of` makes for a Unix only, so the imports are a Unix's too: Windows would count them unused.
#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::welcome::folders::Folder;
#[cfg(unix)]
use folders_page::stand_in_folders;

/// The card of a first run over these rows: it was told to look in the history, which a test that gives none finds empty.
#[cfg(unix)]
fn first_run_card(cx: &mut TestAppContext, rows: Vec<Row>, places: Option<Places>) -> (WindowGuard, AnyWindowHandle, Entity<WelcomeView>) {
    FETCHED.with(|fetched| fetched.borrow_mut().clear());
    let (guard, handle, view) = welcome_window(cx, rows, places, WIDE);
    cx.update(|cx| view.update(cx, |view, cx| view.look_for_folders(cx)));
    (guard, handle, view)
}

/// What the cards of this thread asked the adapters' fetch for, by the cards' keys.
#[cfg(unix)]
fn fetched() -> Vec<&'static str> {
    FETCHED.with(|fetched| fetched.borrow().clone())
}

/// What the window has been asked for so far, taken.
#[cfg(unix)]
fn heard_so_far(heard: &Rc<RefCell<Vec<Heard>>>) -> Vec<Heard> {
    std::mem::take(&mut *heard.borrow_mut())
}

/// The person presses the mark of an agent, as a click does.
#[cfg(unix)]
fn choose(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<WelcomeView>, agent: Agent) {
    let name = format!("welcome-mark-{}", crate::probe::slug(agent.title(), String::new));
    bring_into_view(cx, handle, view, &name);
    press_where_it_is(cx, handle, &name, 1);
}

/// A folder that the page offers and that is there: a folder of the test's own under its home.
#[cfg(unix)]
fn offered(home: &Path, name: &str) -> Folder {
    let path = home.join("work").join(name);
    std::fs::create_dir_all(&path).unwrap();
    Folder { path, name: name.to_string(), shown: format!("/work/{name}"), agent: crate::sessions::Product::Claude, ago: "1h ago".to_string() }
}

/// What the page offers to the cards of this test, taken back when the test ends (the thread may run another).
#[cfg(unix)]
struct History;

#[cfg(unix)]
impl Drop for History {
    fn drop(&mut self) {
        stand_in_folders(Vec::new());
    }
}

/// Whether nothing at all was written in the home of the test but the library it made first.
#[cfg(unix)]
fn nothing_written(home: &Path, places: &Places) -> bool {
    files_under(home, places).is_empty()
}

#[cfg(unix)]
#[gpui_kit::test]
fn with_two_agents_ready_nobody_is_chosen_and_the_card_says_so_and_nothing_is_changed(cx: &mut TestAppContext) {
    let (home, places) = home_of("first-two");
    for agent in [Agent::Claude, Agent::Codex] {
        folder_of(&home, agent);
    }
    let (_guard, handle, view) = first_run_card(cx, vec![ready(Agent::Claude), ready(Agent::Codex)], Some(places.clone()));
    let said = describe(cx, &view);
    assert!(said.contains("  line: Choose the agent for your first Thread\n") && said.contains("  said: Nothing is changed until you do.\n"), "{said}");
    assert!(!said.contains("  choice: ") && !said.contains("  changes:") && !said.contains("  switch:"), "nobody is chosen for the person, and nothing is said to be changed: {said}");
    assert!(!is_drawn(cx, handle, "welcome-switch") && is_drawn(cx, handle, "welcome-mark-codex"), "{:?}", drawn(cx, handle));
    // Continue with nobody chosen goes on to the page of folders, and Skip ends the card as Continue always ended it without the page: no Thread, nothing written, nothing fetched.
    let (heard, _listening) = listen(cx, &view);
    click(cx, handle, &view, "welcome-next");
    assert!(heard_so_far(&heard).is_empty(), "the page of folders comes first");
    let_the_failure_be_read(cx, &view);
    click(cx, handle, &view, "welcome-folders-skip");
    assert_eq!(heard_so_far(&heard), [Heard::Continued { told: None, note: false }]);
    assert!(nothing_written(&home, &places) && fetched().is_empty(), "{:?} {:?}", files_under(&home, &places), fetched());
    finish(&home);
}

#[cfg(unix)]
#[gpui_kit::test]
fn choosing_the_second_agent_sets_up_the_second_and_starts_its_thread_in_the_folder_the_dialog_gave(cx: &mut TestAppContext) {
    let (home, places) = home_of("first-second");
    for agent in [Agent::Claude, Agent::Codex] {
        folder_of(&home, agent);
    }
    let work = home.join("work").join("api");
    std::fs::create_dir_all(&work).unwrap();
    let (_guard, handle, view) = first_run_card(cx, vec![ready(Agent::Claude), ready(Agent::Codex)], Some(places.clone()));
    let (heard, _listening) = listen(cx, &view);
    // The second of the two is chosen by a press on its mark, and what Continue would change for it, and only for it, is said before anything is pressed.
    choose(cx, handle, &view, Agent::Codex);
    let said = describe(cx, &view);
    assert!(said.contains("  choice: Codex\n") && said.contains("  changes: Changes for Codex only:\n"), "{said}");
    assert!(said.contains(".codex") && !said.contains(".claude"), "the places that are named are Codex's and nobody else's: {said}");
    assert!(said.contains("  switch: on"), "{said}");
    assert!(nothing_written(&home, &places) && fetched().is_empty(), "saying what would change changes nothing");
    click(cx, handle, &view, "welcome-next");
    // The page of a clean machine: no folder is offered, and the one button is the system's dialog.
    let page = describe(cx, &view);
    assert!(page.contains("  page: folders\n") && page.contains("  first thread: Your first Thread is with Codex.\n"), "{page}");
    assert!(page.contains("  footer: [Skip] [Choose a folder\u{2026}]\n") && !page.contains("  folder 1:"), "{page}");
    assert!(heard_so_far(&heard).is_empty());
    let_the_failure_be_read(cx, &view);
    click(cx, handle, &view, "welcome-folders-start");
    assert!(cx.did_prompt_for_paths(), "the system's dialog for a folder was asked for");
    let chosen = work.clone();
    cx.simulate_path_prompt_response(move |_| Some(vec![chosen.clone()]));
    cx.run_until_parked();
    assert_eq!(
        heard_so_far(&heard),
        [Heard::Started {
            folder: work,
            agent: Some(Agent::Codex),
            told: plan::told(&[Agent::Codex], &[]),
            note: true
        }]
    );
    // Codex was set up and fetched for, and Claude Code, which is ready too, is as the person left it.
    assert!(home.join(".codex/skills/cursio/SKILL.md").exists());
    assert!(!home.join(".claude/skills").exists() && !home.join(".claude/settings.json").exists(), "{:?}", files_under(&home, &places));
    assert_eq!(fetched(), [Agent::Codex.spec().key]);
    finish(&home);
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_only_agent_that_is_ready_is_chosen_in_sight_and_the_person_can_let_it_go(cx: &mut TestAppContext) {
    let (home, places) = home_of("first-one");
    folder_of(&home, Agent::Claude);
    let (_guard, handle, view) = first_run_card(cx, vec![ready(Agent::Claude), away(Agent::Codex), signed_out(Agent::Pi)], Some(places.clone()));
    let said = describe(cx, &view);
    assert!(said.contains("  choice: Claude Code\n") && said.contains("  changes: Changes for Claude Code only:\n"), "{said}");
    // Letting go is a press on the mark that is chosen: nobody is chosen, nothing is said to change, and the card does not choose again by itself.
    choose(cx, handle, &view, Agent::Claude);
    let said = describe(cx, &view);
    assert!(said.contains("  choice: nobody\n") && said.contains("  line: Choose the agent for your first Thread\n") && !said.contains("  changes:"), "{said}");
    cx.update(|cx| view.update(cx, |view, cx| view.heard(Found::Done, cx)));
    assert!(describe(cx, &view).contains("  choice: nobody\n"), "what the person did is not undone by the card: {}", describe(cx, &view));
    // Esc then sets nothing up, fetches nothing and starts nothing.
    let (heard, _listening) = listen(cx, &view);
    cx.simulate_keystrokes(handle, "escape");
    assert_eq!(heard_so_far(&heard), [Heard::Done]);
    assert!(nothing_written(&home, &places) && fetched().is_empty());
    finish(&home);
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_chosen_agent_that_is_not_here_keeps_continue_waiting_and_the_return_goes_on_once(cx: &mut TestAppContext) {
    let (home, places) = home_of("first-absent");
    folder_of(&home, Agent::Claude);
    let (_guard, handle, view) = first_run_card(cx, vec![ready(Agent::Claude), away(Agent::Codex)], Some(places.clone()));
    let (heard, _listening) = listen(cx, &view);
    choose(cx, handle, &view, Agent::Codex);
    let said = describe(cx, &view);
    assert!(said.contains("  choice: Codex\n") && said.contains("  line: Codex is not installed: "), "{said}");
    assert!(said.contains("  said: Continue goes on once it is here.\n") && !said.contains("  switch:"), "{said}");
    // Continue waits, with the ring beside it, and Claude Code, which is ready, does not stand in: nothing is written, fetched or started.
    click(cx, handle, &view, "welcome-next");
    click(cx, handle, &view, "welcome-next");
    assert!(heard_so_far(&heard).is_empty());
    assert!(describe(cx, &view).contains("  continue: waiting for Codex to be here\n"), "{}", describe(cx, &view));
    assert!(nothing_written(&home, &places) && fetched().is_empty());
    // The window comes back to the front and finds Codex: the card keeps what it had (the agent), and the one press that waited is answered, once.
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            view.heard(Found::ByShell(Agent::Codex), cx);
            view.heard(Found::Done, cx);
        })
    });
    let said = describe(cx, &view);
    assert!(said.contains("  page: folders\n") && said.contains("  first thread: Your first Thread is with Codex.\n"), "{said}");
    assert!(!said.contains("continue: waiting"), "{said}");
    assert!(home.join(".codex/skills/cursio/SKILL.md").exists() && !home.join(".claude/skills").exists(), "{:?}", files_under(&home, &places));
    // The page ends with the Thread of that agent, and no folder.
    let_the_failure_be_read(cx, &view);
    click(cx, handle, &view, "welcome-folders-skip");
    let heard = heard_so_far(&heard);
    assert!(matches!(heard.as_slice(), [Heard::FirstThread { agent: Agent::Codex, note: true, .. }]), "{heard:?}");
    finish(&home);
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_chosen_agent_that_has_to_sign_in_is_not_written_to_and_its_thread_is_still_the_one_that_starts(cx: &mut TestAppContext) {
    let (home, places) = home_of("first-signed-out");
    for agent in [Agent::Claude, Agent::Codex] {
        folder_of(&home, agent);
    }
    let (_guard, handle, view) = first_run_card(cx, vec![ready(Agent::Claude), signed_out(Agent::Codex)], Some(places.clone()));
    assert!(describe(cx, &view).contains("  choice: Claude Code\n"), "the one that can be set up is chosen first: {}", describe(cx, &view));
    let (heard, _listening) = listen(cx, &view);
    choose(cx, handle, &view, Agent::Codex);
    let said = describe(cx, &view);
    assert!(said.contains("  choice: Codex\n") && said.contains("  line: Codex needs sign-in."), "{said}");
    // Continue goes on to the page: there is nothing to set up for it yet, and nothing is set up for Claude Code in its place. Skip starts the Thread of Codex, which says where to sign in.
    click(cx, handle, &view, "welcome-next");
    assert!(describe(cx, &view).contains("  first thread: Your first Thread is with Codex.\n"), "{}", describe(cx, &view));
    let_the_failure_be_read(cx, &view);
    click(cx, handle, &view, "welcome-folders-skip");
    assert_eq!(heard_so_far(&heard), [Heard::FirstThread { agent: Agent::Codex, told: None, note: false }]);
    assert!(nothing_written(&home, &places) && fetched().is_empty(), "{:?} {:?}", files_under(&home, &places), fetched());
    finish(&home);
}

#[cfg(unix)]
#[gpui_kit::test]
fn an_agent_that_vanishes_after_it_was_chosen_is_not_replaced_by_one_that_is_ready(cx: &mut TestAppContext) {
    let (home, places) = home_of("first-vanished");
    for agent in [Agent::Claude, Agent::Codex] {
        folder_of(&home, agent);
    }
    let (_guard, handle, view) = first_run_card(cx, vec![ready(Agent::Claude), ready(Agent::Codex)], Some(places.clone()));
    choose(cx, handle, &view, Agent::Codex);
    assert!(describe(cx, &view).contains("  changes: Changes for Codex only:\n"));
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
    assert!(heard_so_far(&heard).is_empty() && nothing_written(&home, &places) && fetched().is_empty());
    finish(&home);
}

#[cfg(unix)]
#[gpui_kit::test]
fn with_no_agent_found_nothing_is_chosen_and_an_absent_agent_can_still_be_the_choice(cx: &mut TestAppContext) {
    let (home, places) = home_of("first-none");
    let (_guard, handle, view) = first_run_card(cx, none_found(), Some(places.clone()));
    let said = describe(cx, &view);
    assert!(said.contains("  line: No agent found on this Mac: Settings, Agents shows how to install one\n") && !said.contains("  choice: Claude"), "{said}");
    // A person who is about to install an agent says which one comes first, and Continue waits for it.
    choose(cx, handle, &view, Agent::Gemini);
    let said = describe(cx, &view);
    assert!(said.contains("  choice: Gemini CLI\n") && said.contains("  line: Gemini CLI is not installed: "), "{said}");
    let (heard, _listening) = listen(cx, &view);
    click(cx, handle, &view, "welcome-next");
    assert!(heard_so_far(&heard).is_empty() && nothing_written(&home, &places));
    // Esc is the way out, and starts nothing.
    cx.simulate_keystrokes(handle, "escape");
    assert_eq!(heard_so_far(&heard), [Heard::Done]);
    finish(&home);
}

#[cfg(unix)]
#[gpui_kit::test]
fn escape_and_a_cancelled_dialog_write_fetch_and_start_nothing_and_keep_the_choice(cx: &mut TestAppContext) {
    let (home, places) = home_of("first-cancel");
    for agent in [Agent::Claude, Agent::Codex] {
        folder_of(&home, agent);
    }
    let (_guard, handle, view) = first_run_card(cx, vec![ready(Agent::Claude), ready(Agent::Codex)], Some(places.clone()));
    let (heard, _listening) = listen(cx, &view);
    choose(cx, handle, &view, Agent::Codex);
    click(cx, handle, &view, "welcome-next");
    let_the_failure_be_read(cx, &view);
    click(cx, handle, &view, "welcome-folders-start");
    // The dialog is cancelled: the page, the agent and what was set up for it stay, and nothing is started.
    cx.simulate_path_prompt_response(|_| None);
    cx.run_until_parked();
    assert!(heard_so_far(&heard).is_empty());
    assert!(describe(cx, &view).contains("  first thread: Your first Thread is with Codex.\n"), "{}", describe(cx, &view));
    // Esc on the page ends the card as Continue ends it without the page, and no Thread is started, though an agent is chosen.
    cx.simulate_keystrokes(handle, "escape");
    let heard = heard_so_far(&heard);
    assert!(matches!(heard.as_slice(), [Heard::Continued { .. }]), "Esc starts no Thread: {heard:?}");
    finish(&home);
}

#[cfg(unix)]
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
    assert_eq!(heard_so_far(&heard), [Heard::Done]);
    assert!(nothing_written(&home, &places) && fetched().is_empty(), "{:?} {:?}", files_under(&home, &places), fetched());
    finish(&home);
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_repeated_enter_ends_the_card_once_and_starts_one_thread(cx: &mut TestAppContext) {
    let (home, places) = home_of("first-enter");
    folder_of(&home, Agent::Claude);
    stand_in_folders(vec![offered(&home, "alpha")]);
    let _history = History;
    let (_guard, handle, view) = first_run_card(cx, vec![ready(Agent::Claude), away(Agent::Codex)], Some(places.clone()));
    let (heard, _listening) = listen(cx, &view);
    // Enter on the card is Continue, and the Enter that comes at once (a hand that is slow to lift) is not a Start of the page that has just come.
    tap(cx, handle, "enter");
    tap(cx, handle, "enter");
    assert!(heard_so_far(&heard).is_empty(), "the page of folders is there and nothing was started");
    let_the_failure_be_read(cx, &view);
    // Enter starts in the ticked folder, once, whatever follows it.
    for _ in 0..3 {
        tap(cx, handle, "enter");
    }
    let heard = heard_so_far(&heard);
    assert!(matches!(heard.as_slice(), [Heard::Started { agent: Some(Agent::Claude), .. }]), "one Thread is started by one card: {heard:?}");
    finish(&home);
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_recent_folder_that_disappears_is_said_on_the_page_and_taken_off_it_and_the_choice_and_the_other_folders_stay(cx: &mut TestAppContext) {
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
    let_the_failure_be_read(cx, &view);
    click(cx, handle, &view, "welcome-folders-start");
    assert!(heard_so_far(&heard).is_empty(), "a folder that is not there is not started in");
    let said = describe(cx, &view);
    assert!(said.contains("  refused: ") && said.contains("is not there any more."), "{said}");
    assert!(said.contains("  first thread: Your first Thread is with Claude Code.\n") && said.contains("  folder 1: beta,") && !said.contains("  folder 2:"), "{said}");
    // The next Start is the folder that took its place, for the same agent.
    click(cx, handle, &view, "welcome-folders-start");
    let heard = heard_so_far(&heard);
    assert!(matches!(heard.as_slice(), [Heard::Started { folder, agent: Some(Agent::Claude), .. }] if *folder == beta_path), "{heard:?}");
    finish(&home);
}

/// A home where Claude Code's folder cannot be written to and Codex's can, and the card of a first run over both.
#[cfg(unix)]
#[gpui_kit::test]
fn a_refusal_to_write_keeps_the_card_the_choice_and_the_unfinished_work_and_escape_starts_nothing(cx: &mut TestAppContext) {
    let (home, places) = home_where_claude_cannot_be_written("first-refused");
    if can_write_where_it_should_not(&home) {
        finish(&home);
        return;
    }
    let (_guard, handle, view) = first_run_card(cx, vec![ready(Agent::Claude), ready(Agent::Codex)], Some(places.clone()));
    let (heard, _listening) = listen(cx, &view);
    choose(cx, handle, &view, Agent::Claude);
    click(cx, handle, &view, "welcome-next");
    let said = describe(cx, &view);
    assert!(heard_so_far(&heard).is_empty() && said.contains("  failed: Claude Code could not be set up: "), "{said}");
    assert!(said.contains("  choice: Claude Code\n"), "the choice stays: {said}");
    assert!(!home.join(".codex/skills").exists(), "Codex, which is ready too, is not written to for Claude Code");
    // Esc is a way out that starts nothing, and says what could not be done.
    cx.simulate_keystrokes(handle, "escape");
    let heard = heard_so_far(&heard);
    assert!(matches!(heard.as_slice(), [Heard::Continued { told: Some(told), .. }] if told.contains("Claude Code could not be set up")), "{heard:?}");
    finish(&home);
}

#[cfg(unix)]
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
