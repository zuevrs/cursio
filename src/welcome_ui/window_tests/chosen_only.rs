//! The card with a choice made (`welcome::choice`): Continue, Esc and the fetch of adapters are for the agent that was chosen and for no other, whatever else is ready, whatever order the
//! rows come in and however late a program answers. Every file is in a home of the test's own, where each agent has a folder with one file of the person's in it, so that what a press wrote
//! for an agent is a folder that holds more than that one file; the fetch is what the cards of this thread asked `adapters::install_in_background` for (`FETCHED`), which reaches for nothing.

// Every test of this file makes files and folders of agents, which `folder_of` makes for a Unix only, so the imports are a Unix's too: Windows would count them unused.
#[cfg(unix)]
use super::*;

/// The agents of the fixtures, in the order of their folders in the home.
#[cfg(unix)]
const FIVE: [Agent; 5] = [Agent::Claude, Agent::Codex, Agent::Gemini, Agent::Pi, Agent::Cursor];

/// What the cards of this thread asked the adapters' fetch for, by the cards' keys.
#[cfg(unix)]
fn fetched() -> Vec<&'static str> {
    FETCHED.with(|fetched| fetched.borrow().clone())
}

/// A home where five agents have a folder of the person's own with a file in it, and the rows as the card finds them: Claude Code, Codex and Gemini CLI are ready, pi is signed out and
/// Cursor Agent is not here (its folder is the editor's, which a person has without the agent).
#[cfg(unix)]
fn five_agents(name: &str) -> (PathBuf, Places, Vec<Row>) {
    let (home, places) = home_of(name);
    for agent in FIVE {
        std::fs::write(folder_of(&home, agent).join("keep-me"), "mine").unwrap();
    }
    FETCHED.with(|fetched| fetched.borrow_mut().clear());
    let rows = vec![ready(Agent::Claude), ready(Agent::Codex), signed_out(Agent::Pi), away(Agent::Cursor), ready(Agent::Gemini)];
    (home, places, rows)
}

/// The agents whose folder holds something that the person did not put there: what a press wrote for.
#[cfg(unix)]
fn written_for(home: &Path) -> Vec<Agent> {
    FIVE.iter().copied().filter(|agent| std::fs::read_dir(agent.spec().default_home_in(home)).map_or(0, Iterator::count) > 1).collect()
}

/// The person chooses an agent.
#[cfg(unix)]
fn pick(cx: &mut TestAppContext, view: &Entity<WelcomeView>, agent: Agent) {
    cx.update(|cx| view.update(cx, |view, cx| view.choose(agent, cx)));
}

/// A late answer of an agent's program, as the card hears it (`WelcomeView::heard`).
#[cfg(unix)]
fn answers(cx: &mut TestAppContext, view: &Entity<WelcomeView>, agent: Agent, signed_in: Option<bool>) {
    let probe = Probe::Answered { version: Some("1.0".into()), signed_in };
    cx.update(|cx| view.update(cx, |view, cx| view.heard(Found::Probed(agent, probe), cx)));
}

#[cfg(unix)]
fn done_of(cx: &mut TestAppContext, view: &Entity<WelcomeView>) -> Vec<Agent> {
    cx.update(|cx| view.read(cx).done.clone())
}

/// The line that the card says of the choice.
#[cfg(unix)]
fn says_choice(cx: &mut TestAppContext, view: &Entity<WelcomeView>, what: &str) -> bool {
    describe(cx, view).contains(&format!("  choice: {what}\n"))
}

#[cfg(unix)]
#[gpui_kit::test]
fn with_nothing_chosen_continue_is_for_every_agent_that_is_ready_as_it_always_was(cx: &mut TestAppContext) {
    let (home, places, rows) = five_agents("no-choice");
    let (_guard, handle, view) = welcome_window(cx, rows, Some(places), WIDE);
    assert!(!describe(cx, &view).contains("  choice:"), "{}", describe(cx, &view));
    click(cx, handle, &view, "welcome-next");
    assert_eq!(done_of(cx, &view), [Agent::Claude, Agent::Codex, Agent::Gemini]);
    assert_eq!(written_for(&home), [Agent::Claude, Agent::Codex, Agent::Gemini], "pi is signed out and Cursor Agent is not here: neither is written to");
    assert_eq!(fetched(), [Agent::Claude.spec().key, Agent::Codex.spec().key]);
    finish(&home);
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_agent_that_was_chosen_is_set_up_and_fetched_for_and_no_other(cx: &mut TestAppContext) {
    let (home, places, rows) = five_agents("chosen-only");
    let (_guard, handle, view) = welcome_window(cx, rows, Some(places), WIDE);
    let (heard, _listening) = listen(cx, &view);
    pick(cx, &view, Agent::Codex);
    assert!(says_choice(cx, &view, Agent::Codex.title()), "{}", describe(cx, &view));
    click(cx, handle, &view, "welcome-next");
    let heard = std::mem::take(&mut *heard.borrow_mut());
    let [Heard::Continued { told, .. }] = &heard[..] else { panic!("one Continue closes the welcome: {heard:?}") };
    assert_eq!(*told, plan::told(&[Agent::Codex], &[]), "what is said is what was done, for Codex alone");
    assert_eq!(done_of(cx, &view), [Agent::Codex]);
    assert_eq!(written_for(&home), [Agent::Codex], "the folders of Claude Code and Gemini CLI, which are ready too, are as the person left them");
    assert_eq!(fetched(), [Agent::Codex.spec().key], "the adapter of Codex and of no other");
    finish(&home);
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_choice_stays_with_the_agent_when_the_rows_come_in_another_order_and_a_program_answers_late(cx: &mut TestAppContext) {
    let (home, places, rows) = five_agents("reordered");
    let (_guard, handle, view) = welcome_window(cx, rows, Some(places), WIDE);
    pick(cx, &view, Agent::Codex);
    // The rows come in another order, and the other programs say what they were slow to say: Claude Code is signed out after all, and Codex has finished signing in.
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            view.rows.reverse();
            cx.notify();
        })
    });
    answers(cx, &view, Agent::Claude, Some(false));
    answers(cx, &view, Agent::Codex, Some(true));
    answers(cx, &view, Agent::Gemini, None);
    assert!(says_choice(cx, &view, Agent::Codex.title()), "{}", describe(cx, &view));
    click(cx, handle, &view, "welcome-next");
    assert_eq!(done_of(cx, &view), [Agent::Codex]);
    assert_eq!(written_for(&home), [Agent::Codex]);
    assert_eq!(fetched(), [Agent::Codex.spec().key]);
    finish(&home);
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_late_sign_in_of_the_chosen_agent_sets_up_that_agent_and_not_the_one_that_was_ready_meanwhile(cx: &mut TestAppContext) {
    let (home, places, mut rows) = five_agents("late-sign-in");
    // Codex is signed out when the card opens: Claude Code and Gemini CLI, which are ready, are not its stand-ins.
    rows[1] = signed_out(Agent::Codex);
    let (_guard, handle, view) = welcome_window(cx, rows, Some(places), WIDE);
    pick(cx, &view, Agent::Codex);
    // The sign-in is finished in the program's own window, and the card hears it.
    answers(cx, &view, Agent::Codex, Some(true));
    assert!(says_choice(cx, &view, Agent::Codex.title()), "{}", describe(cx, &view));
    click(cx, handle, &view, "welcome-next");
    assert_eq!(done_of(cx, &view), [Agent::Codex]);
    assert_eq!(written_for(&home), [Agent::Codex]);
    assert_eq!(fetched(), [Agent::Codex.spec().key]);
    finish(&home);
}

/// A press of Continue for an agent that is chosen and cannot be set up (not here, signed out): nothing is written and nothing is fetched, for it or for any other.
#[cfg(unix)]
fn sets_nobody_up(cx: &mut TestAppContext, name: &str, chosen: Agent) {
    let (home, places, rows) = five_agents(name);
    let (_guard, handle, view) = welcome_window(cx, rows, Some(places), WIDE);
    pick(cx, &view, chosen);
    click(cx, handle, &view, "welcome-next");
    assert!(done_of(cx, &view).is_empty(), "{:?}", done_of(cx, &view));
    assert!(written_for(&home).is_empty(), "Claude Code, Codex and Gemini CLI are ready and are not written to: {:?}", written_for(&home));
    assert!(fetched().is_empty(), "{:?}", fetched());
    finish(&home);
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_chosen_agent_that_is_not_here_sets_nobody_up_and_no_other_agent_stands_in(cx: &mut TestAppContext) {
    sets_nobody_up(cx, "missing", Agent::Cursor);
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_chosen_agent_that_is_signed_out_sets_nobody_up_and_no_other_agent_stands_in(cx: &mut TestAppContext) {
    sets_nobody_up(cx, "signed-out", Agent::Pi);
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_person_who_opts_out_has_nothing_set_up_or_fetched_by_continue(cx: &mut TestAppContext) {
    let (home, places, rows) = five_agents("opt-out");
    let (_guard, handle, view) = welcome_window(cx, rows, Some(places), WIDE);
    cx.update(|cx| view.update(cx, |view, cx| view.opt_out(cx)));
    assert!(says_choice(cx, &view, "nobody"), "{}", describe(cx, &view));
    click(cx, handle, &view, "welcome-next");
    assert!(done_of(cx, &view).is_empty() && written_for(&home).is_empty() && fetched().is_empty(), "{:?} {:?} {:?}", done_of(cx, &view), written_for(&home), fetched());
    finish(&home);
}

/// Esc, a cancelled run, after a choice that is a skip or an agent: nothing is written and nothing is fetched, though agents are ready.
#[cfg(unix)]
fn esc_after(cx: &mut TestAppContext, name: &str, skip: bool) {
    let (home, places, rows) = five_agents(name);
    let (_guard, handle, view) = welcome_window(cx, rows, Some(places), WIDE);
    let (heard, _listening) = listen(cx, &view);
    if skip {
        cx.update(|cx| view.update(cx, |view, cx| view.opt_out(cx)));
    } else {
        pick(cx, &view, Agent::Claude);
    }
    cx.simulate_keystrokes(handle, "escape");
    assert_eq!(*heard.borrow(), [Heard::Done], "Esc sets nothing up");
    assert!(written_for(&home).is_empty() && fetched().is_empty(), "{:?} {:?}", written_for(&home), fetched());
    finish(&home);
}

#[cfg(unix)]
#[gpui_kit::test]
fn esc_after_a_skip_writes_and_fetches_nothing(cx: &mut TestAppContext) {
    esc_after(cx, "esc-skipped", true);
}

#[cfg(unix)]
#[gpui_kit::test]
fn esc_after_a_choice_writes_and_fetches_nothing(cx: &mut TestAppContext) {
    esc_after(cx, "esc-chosen", false);
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_switch_turned_off_wins_over_a_chosen_agent(cx: &mut TestAppContext) {
    let (home, places, rows) = five_agents("switch-off");
    let (_guard, handle, view) = welcome_window(cx, rows, Some(places), WIDE);
    pick(cx, &view, Agent::Gemini);
    click(cx, handle, &view, "welcome-switch");
    assert!(describe(cx, &view).contains("  switch: off"), "{}", describe(cx, &view));
    click(cx, handle, &view, "welcome-next");
    assert!(done_of(cx, &view).is_empty() && written_for(&home).is_empty() && fetched().is_empty(), "{:?} {:?} {:?}", done_of(cx, &view), written_for(&home), fetched());
    finish(&home);
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_failed_write_keeps_the_choice_and_the_second_press_tries_that_agent_alone_and_goes_on(cx: &mut TestAppContext) {
    use std::os::unix::fs::PermissionsExt as _;
    let (home, places, rows) = five_agents("fails");
    let skills = places.folders.skills_dir(crate::library::Agent::Claude).expect("Claude Code reads skills");
    std::fs::create_dir_all(&skills).unwrap();
    std::fs::set_permissions(&skills, std::fs::Permissions::from_mode(0o555)).unwrap();
    // A user that may write anywhere (a build that runs as root) cannot be refused by a mode: the test is for the others.
    if std::fs::write(skills.join("probe"), "x").is_ok() {
        finish(&home);
        return;
    }
    let (_guard, handle, view) = welcome_window(cx, rows, Some(places), WIDE);
    let (heard, _listening) = listen(cx, &view);
    pick(cx, &view, Agent::Claude);
    click(cx, handle, &view, "welcome-next");
    assert!(heard.borrow().is_empty(), "the welcome stays on a failure: {:?}", heard.borrow());
    let said = describe(cx, &view);
    assert!(said.contains(&format!("  {}: could not be set up\n", Agent::Claude.title())) && says_choice(cx, &view, Agent::Claude.title()), "{said}");
    assert!(said.contains(&format!("  {}: ready\n", Agent::Codex.title())) && said.contains(&format!("  {}: ready\n", Agent::Gemini.title())), "the others are ready and untouched: {said}");
    // The second Continue, once the red line has been read, tries Claude Code again and goes on whatever it finds.
    let_the_failure_be_read(cx, &view);
    click(cx, handle, &view, "welcome-next");
    let heard = std::mem::take(&mut *heard.borrow_mut());
    let [Heard::Continued { told, .. }] = &heard[..] else { panic!("the second Continue goes on: {heard:?}") };
    assert_eq!(*told, plan::told(&[], &[Agent::Claude]));
    assert!(done_of(cx, &view).is_empty());
    let others: Vec<Agent> = written_for(&home).into_iter().filter(|agent| *agent != Agent::Claude).collect();
    assert!(others.is_empty(), "nobody else was written to, on either press: {others:?}");
    assert!(!fetched().is_empty() && fetched().iter().all(|key| *key == Agent::Claude.spec().key), "the adapter of the chosen agent, as often as it was asked for: {:?}", fetched());
    finish(&home);
}

/// What the card says that Continue would change for the choice and the switch as they stand, which writes nothing.
#[cfg(unix)]
fn planned(cx: &mut TestAppContext, view: &Entity<WelcomeView>) -> Vec<crate::welcome::choice::Changes<crate::settings_ui::agents_page::PutIn>> {
    cx.update(|cx| view.read(cx).planned_changes())
}

/// The agents that Continue would change something for.
#[cfg(unix)]
fn planned_agents(cx: &mut TestAppContext, view: &Entity<WelcomeView>) -> Vec<Agent> {
    planned(cx, view).iter().map(|each| each.agent).collect()
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_changes_that_are_shown_before_continue_are_the_ones_it_then_makes(cx: &mut TestAppContext) {
    let (home, places, rows) = five_agents("preview");
    let (_guard, handle, view) = welcome_window(cx, rows, Some(places), WIDE);
    pick(cx, &view, Agent::Codex);
    let shown = planned(cx, &view);
    assert_eq!(shown.iter().map(|each| each.agent).collect::<Vec<_>>(), [Agent::Codex]);
    assert!(written_for(&home).is_empty() && fetched().is_empty(), "showing what would change writes and fetches nothing");
    assert_eq!(shown.iter().filter_map(|each| each.adapter).collect::<Vec<_>>(), [Agent::Codex.spec().key]);
    click(cx, handle, &view, "welcome-next");
    assert_eq!(written_for(&home), [Agent::Codex]);
    assert_eq!(fetched(), [Agent::Codex.spec().key], "the adapter that was shown is the one that is fetched");
    for place in shown[0].put.puts.iter().filter_map(|put| put.place.as_deref()) {
        assert!(std::fs::symlink_metadata(place).is_ok(), "{} was shown and is there now", place.display());
    }
    finish(&home);
}

#[cfg(unix)]
#[gpui_kit::test]
fn nothing_is_shown_as_changing_where_continue_would_write_nothing(cx: &mut TestAppContext) {
    let (home, places, rows) = five_agents("preview-none");
    let (_guard, handle, view) = welcome_window(cx, rows, Some(places), WIDE);
    assert_eq!(planned_agents(cx, &view), [Agent::Claude, Agent::Codex, Agent::Gemini], "nothing is chosen yet: what Continue has always done");
    pick(cx, &view, Agent::Pi);
    assert!(planned_agents(cx, &view).is_empty(), "signed out: no other agent stands in");
    pick(cx, &view, Agent::Cursor);
    assert!(planned_agents(cx, &view).is_empty(), "not here: no other agent stands in");
    pick(cx, &view, Agent::Gemini);
    assert_eq!(planned_agents(cx, &view), [Agent::Gemini]);
    click(cx, handle, &view, "welcome-switch");
    assert!(planned_agents(cx, &view).is_empty(), "the switch turned off wins over the choice");
    cx.update(|cx| view.update(cx, |view, cx| view.opt_out(cx)));
    assert!(planned_agents(cx, &view).is_empty());
    assert!(written_for(&home).is_empty() && fetched().is_empty());
    finish(&home);
}
