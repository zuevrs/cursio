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
