//! The line under a row of the Agents page follows the files (`build231_agents_page_health`, item 6): the button `Install hooks` of a line writes the hooks into the agent's
//! own folder, as the row's `Set up` does, and the look at the computer that follows the step takes the line away. This is what the script `agents_health_gui.sh` does by hand in its
//! third part, proved here end to end in a home that the test made, at a place that the test gave to the look (`catalogue_look_in`): the page says an agent is here, as the
//! person's shell told it, while the look at the programs' folders found no program and the agent's own folder was never made, and the line is still judged as for an agent
//! that is here (before this item the hooks of such an agent were read as `Absent`, an unknown, and its line was never drawn).

use super::agent_list::{entries_named, home_of, the_list};
use super::*;
use crate::agents_health::Where;
use crate::catalogue::State;
use crate::welcome::Agent;
use agents_page::press::{Course, Press};
use agents_page::Places;

#[gpui_kit::test]
fn install_hooks_writes_them_into_the_agents_own_folder_and_the_next_look_takes_the_line_away(cx: &mut TestAppContext) {
    let home = home_of("agents-health-install");
    let places = Places::under(&home);
    places.library.ensure_builtin_skill("cursio").expect("the built-in skill");
    // Claude Code is set up and has nothing to say. Gemini CLI has no folder yet and wants a sign-in (how Check left it): its head says the sign-in, and the line says what
    // the head does not. No program of either is in the home: the page knows better than the look at the programs' folders.
    std::fs::create_dir_all(home.join(".claude")).unwrap();
    assert!(agents_page::change(&places, Agent::Claude, false).is_empty(), "Cursio is set up in Claude Code, in the test's own home");
    let claude_file = home.join(".claude/settings.json");
    let gemini_file = home.join(".gemini/settings.json");
    assert!(!home.join(".gemini").exists(), "Gemini CLI has never made its folder, and nothing of Cursio's is in it");
    let list = entries_named(&["Claude Code", "Gemini CLI"]).into_iter().zip([State::Ready, State::NeedsSignIn]).collect();
    let (_guard, handle, view) = the_list(cx, &Config::default(), list, &home);
    let seen = said(cx, &view);
    assert!(seen.contains("  health claude-code: not read\n") && seen.contains("  health gemini-cli: not read\n"), "no look yet: {seen}");

    cx.update(|cx| view.update(cx, |view, cx| view.catalogue_look_in(Where::under(&home), cx)));
    let (seen, boxes) = (said(cx, &view), drawn(cx, handle));
    assert!(seen.contains("  health claude-code: nothing to say\n"), "{seen}");
    assert!(seen.contains("  stand gemini-cli: Needs sign-in"), "{seen}");
    assert!(seen.contains("  health gemini-cli: hooks -- Hooks are not installed [Install hooks] (details shut)\n"), "{seen}");
    assert!(boxes.has("agents-health-fix-gemini-cli") && boxes.has("catalogue-signin-gemini-cli"), "the line's own fix and the head's Sign in: {:?}", boxes.0.keys().collect::<Vec<_>>());
    let claude_before = std::fs::read_to_string(&claude_file).expect("Claude Code's own settings file");

    click(cx, handle, "agents-health-fix-gemini-cli");
    cx.run_until_parked();
    let seen = said(cx, &view);
    // MENDED to the new fact (the owner's A741, a press keeps its answer): the look that follows the step finds the hooks in, and the line says what the press came to
    // in place of vanishing, with no button.
    assert!(seen.contains("  health gemini-cli: hooks -- Hooks are installed [no button] (details shut)\n"), "the hooks are in and the look that follows the step says so: {seen}");
    assert!(!drawn(cx, handle).has("agents-health-fix-gemini-cli"), "the button is gone");
    assert!(seen.contains("  stand gemini-cli: Needs sign-in"), "the sign-in is still to do, and the head still says it: {seen}");
    let gemini = std::fs::read_to_string(&gemini_file).expect("the hooks were written into Gemini CLI's own settings file");
    assert!(gemini.contains("hooks"), "{gemini}");
    assert_eq!(std::fs::read_to_string(&claude_file).unwrap(), claude_before, "nothing was done to the other agent's folder");
}

/// A row that is being set up draws no line of the facts that were read before the step, and the row under it does not move (b1461). The card's Set up puts the files in, and from then on the
/// head is Ready by the files and no longer says the hooks, while the facts of the page (read when it was opened, and again only when the step ends) still say `Hooks are not installed`: for a
/// moment a line stood under a row that says `Setting up...`, moved the next control down by its height and took it back (`agent_hint_gui.sh` pressed `setup-omp` on the empty place that
/// it left). The press is made half way (`setup_halfway`: begun, the files in, not ended), then it ends, then the facts are read again, and the row under the first stands in one place all along.
#[gpui_kit::test]
fn a_row_that_is_being_set_up_says_nothing_of_the_facts_that_were_read_before_and_the_row_under_it_stays_where_it_was(cx: &mut TestAppContext) {
    if !crate::testkit::links::allowed() { return; }
    let home = home_of("agents-setup-height");
    let places = Places::under(&home);
    places.library.ensure_builtin_skill("cursio").expect("the built-in skill");
    std::fs::create_dir_all(home.join(".claude")).unwrap();
    // Two agents that are here and signed in, with none of Cursio's hooks: each head says `Needs one step`, which is the hooks, and nothing stands under either.
    let list = entries_named(&["Claude Code", "Gemini CLI"]).into_iter().map(|entry| (entry, State::Ready)).collect();
    let (_guard, handle, view) = the_list(cx, &Config::default(), list, &home);
    cx.update(|cx| view.update(cx, |view, cx| view.catalogue_look_in(Where::under(&home), cx)));
    let rest = drawn(cx, handle);
    let seen = said(cx, &view);
    assert!(seen.contains("  stand claude-code: Needs one step [Set up]\n") && seen.contains("  health claude-code: nothing to say\n"), "{seen}");
    let under = rest.at("catalogue-row-gemini-cli").y;
    let stands = |cx: &mut TestAppContext, when: &str, word: &str| {
        let (seen, boxes) = (said(cx, &view), drawn(cx, handle));
        assert!(seen.contains(&format!("  stand claude-code: {word}\n")), "{when}: {seen}");
        assert!(seen.contains("  health claude-code: nothing to say\n"), "{when}: the facts of before the step say nothing under the row: {seen}");
        assert!(!boxes.has("agents-health-claude-code"), "{when}: no line is drawn under the row");
        let now = boxes.at("catalogue-row-gemini-cli").y;
        assert!(same(now, under), "{when}: the row under it stands where it stood ({under}) and not at {now}");
    };

    // Half way: the job has put the files in and the page was not told. The head says what it does, and the facts of before it say nothing.
    cx.update(|cx| view.update(cx, |view, _| view.setup_halfway(Agent::Claude, Press::SetUp)));
    assert!(agents_page::change(&places, Agent::Claude, false).is_empty(), "the files are in");
    stands(cx, "while the files are put in", "Setting up\u{2026} [no button]");
    // The job ends and the page is told; the facts are read a moment after.
    cx.update(|cx| view.update(cx, |view, _| view.setup_ended(Agent::Claude, Press::SetUp, Course::Done(None))));
    stands(cx, "when it ended and the facts were not read again yet", "Ready [no button]");
    cx.update(|cx| view.update(cx, |view, cx| view.catalogue_look_in(Where::under(&home), cx)));
    stands(cx, "once the facts were read again", "Ready [no button]");
    assert!(std::fs::read_to_string(home.join(".claude/settings.json")).unwrap().contains("hooks"), "the hooks are in");
    let _ = std::fs::remove_dir_all(&home);
}
