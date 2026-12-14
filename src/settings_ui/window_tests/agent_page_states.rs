//! The three states of the page of one agent in which it is not simply an agent that is ready (`agent_page`, behind its hidden key): an agent that is not installed has the block
//! of how to get it where the frames of how it starts and of Cursio in it would be; one that is not signed in says where Sign in goes and keeps the rest of its page; and a
//! line of what it has with nothing in it says what to do and never `None`. The window has the files of the agents in a home of the test's own: nothing of this computer's
//! agents is read, written or run, and a button that would run one is not pressed.

use super::agent_list::entries_named;
use super::agent_page::{open_agent_more, pick, pick_open, the_page};
use super::agents_health::{fine, told};
use super::agents_update::tabs_asked;
use super::*;
use crate::agents_health::Found;
use crate::catalogue::State;
use crate::welcome::Agent;

fn names(boxes: &Drawn) -> Vec<&String> {
    boxes.0.keys().collect()
}

#[gpui_kit::test]
fn an_agent_that_is_not_installed_has_the_block_of_how_to_get_it_and_neither_how_it_starts_nor_cursio_in_it(cx: &mut TestAppContext) {
    let (_guard, handle, view, _home) = the_page(cx, "agent-page-missing", &[("gemini", State::NotFound)]);
    let entry = entries_named(&[Agent::Gemini.title()]).remove(0);
    let boxes = pick(cx, handle, "gemini");
    let seen = said(cx, &view);
    // The head has the one button, the page has the block with a Copy for each line that the card knows and nothing else of an agent that is here.
    assert!(boxes.has("agent-page-action-install") && boxes.has("agent-page-frame-get"), "{:?}", names(&boxes));
    assert!(!entry.how_to_install.is_empty(), "the card of Gemini CLI has a line to get it by");
    for at in 1..=entry.how_to_install.len() {
        assert!(boxes.has(&format!("agent-page-copy-{at}")), "a Copy for line {at}: {:?}", names(&boxes));
    }
    assert!(!boxes.has(&format!("agent-page-copy-{}", entry.how_to_install.len() + 1)), "a Copy for each line and for no more");
    assert!(boxes.has("agent-page-says-set-up"), "the sentence of what Cursio does once it is here");
    assert_eq!(boxes.has("agent-page-homepage"), !entry.homepage.is_empty(), "Open homepage where the card has one");
    for frame in ["starts", "cursio", "has"] {
        assert!(!boxes.has(&format!("agent-page-frame-{frame}")), "nothing of an agent that is not here is drawn: {frame}");
    }
    assert!(!boxes.has("agent-page-action-sign-in") && !boxes.has("agent-page-says-sign-in"), "{:?}", names(&boxes));
    assert!(
        seen.contains(&format!("    get: {} | {} | Cursio sets itself up for {} once it is here.\n", Agent::Gemini.title(), entry.how_to_install.len(), Agent::Gemini.title())),
        "{seen}"
    );
    // A Copy puts its line on the clipboard and says so; the block is in the column of the page.
    click(cx, handle, "agent-page-copy-1");
    let copied = cx.update(|cx| cx.read_from_clipboard().and_then(|item| item.text()));
    assert_eq!(copied.as_deref(), Some(entry.how_to_install[0].command.as_str()));
    let (get, column) = (drawn(cx, handle).at("agent-page-frame-get"), boxes.at("agent-page-column"));
    // Mended to the new fact: the head's column is one step in from the frames' edge, inside it.
    assert!(column.x >= get.x - 0.5 && column.right() <= get.right() + 0.5, "{get:?} {column:?}");
}

#[gpui_kit::test]
fn an_agent_that_is_not_signed_in_says_where_sign_in_goes_and_the_rest_of_its_page_stands(cx: &mut TestAppContext) {
    let (_guard, handle, view, home) = the_page(cx, "agent-page-sign-in", &[("codex", State::NeedsSignIn)]);
    // Codex has a settings file and one skill in the home of the test, and its values are read whatever the sign-in is.
    std::fs::create_dir_all(home.join(".codex/skills/one")).unwrap();
    std::fs::write(home.join(".codex/skills/one/SKILL.md"), "---\nname: one\ndescription: a skill\n---\nbody\n").unwrap();
    std::fs::write(home.join(".codex/config.toml"), "model = \"a-model\"\n").unwrap();
    // What it has and its settings file are behind the fold of the page (More), which this one opens.
    let boxes = pick_open(cx, handle, &view, "codex");
    let seen = said(cx, &view);
    assert!(boxes.has("agent-page-action-sign-in") && boxes.has("agent-page-says-sign-in"), "{:?}", names(&boxes));
    // One `Sign in` on the page: the head has it, so the door's block does not draw a second, and Codex has a command that says whether it is signed in, so nothing is said of Cursio not seeing it.
    assert!(!boxes.has("agent-page-sign-in") && !boxes.has("agent-page-says-unseen"), "{:?}", names(&boxes));
    let command = Agent::Codex.spec().sign_in;
    let says = if command.is_empty() {
        "Sign in opens Codex\u{2019}s own screen in a tab, where it signs you in.".to_string()
    } else {
        format!("Sign in opens Codex\u{2019}s own screen in a tab, where it signs you in ({command}).")
    };
    assert!(seen.contains(&format!("    says: {says}\n")), "{seen}");
    for frame in ["starts", "cursio", "has"] {
        assert!(boxes.has(&format!("agent-page-frame-{frame}")), "the rest of the page stands: {frame}: {:?}", names(&boxes));
    }
    assert!(!boxes.has("agent-page-frame-get") && !boxes.has("agent-page-action-install"), "{:?}", names(&boxes));
    // The file is read without a sign-in, and so is what the home has of it.
    assert!(seen.contains("    file: ") && seen.contains("(found)"), "{seen}");
    assert!(seen.contains("    has skills: 1 | one\n"), "{seen}");
    assert!(boxes.has("agent-page-has-skills-value") && boxes.has("agent-page-file"), "{:?}", names(&boxes));
}

#[gpui_kit::test]
fn the_door_sign_in_is_at_the_top_only_where_the_agent_needs_one_and_a_quiet_row_in_the_part_for_accounts_is_for_an_agent_with_an_account_that_cursio_cannot_see(cx: &mut TestAppContext) {
    let (_guard, handle, view, _home) = the_page(cx, "agent-page-door-sign-in", &[]);
    let (tabs, _listening) = tabs_asked(cx, &view);
    // MENDED to the new fact (the door that stood on the page of every agent is drawn only where a sign-in is needed, and one quiet row behind the fold, More, is for an agent that has an account:
    // `agent_page_signed_in.rs`): the page is told that the look found no sign-in, and every agent is here and none said that it is signed out, so no page has the door at the top.
    told(cx, &view, Agent::all().iter().map(|agent| (agent.id(), Found { signed_in: None, ..fine("/stand-in") })).collect());
    for agent in Agent::all() {
        let (spec, key) = (agent.spec(), agent.spec().key);
        let shut = pick(cx, handle, key);
        let boxes = open_agent_more(cx, handle, &view);
        let seen = said(cx, &view);
        assert!(!spec.sign_in.is_empty(), "{key}: the card has a line");
        assert!(!shut.has("agent-page-says-sign-in") && !boxes.has("agent-page-says-sign-in") && !seen.contains("    says: "), "{key}: no door at the top where none is needed: {:?}", names(&boxes));
        assert!(!boxes.has("agent-page-action-sign-in"), "{key}: and no `Sign in` of the head: {:?}", names(&boxes));
        // The row says that Cursio cannot see whether it is signed in where the agent has an account and its card has no command for it (Claude Code, Codex, Cursor Agent and Devin have one and
        // are not asked here); an agent that takes the person's own provider keys (OpenCode, pi, omp, Hermes Agent) has no account to be signed in to, and has none.
        let can_ask = spec.first_screen.signed_in.command.is_some();
        let row = !spec.first_screen.takes_provider_keys && !can_ask;
        assert_eq!(boxes.has("agent-page-sign-in-row"), row, "{key}: {:?}", names(&boxes));
        assert_eq!(boxes.has("agent-page-says-unseen"), row, "{key}: {:?}", names(&boxes));
        assert_eq!(boxes.has("agent-page-sign-in"), row, "{key}: one small button in the row: {:?}", names(&boxes));
        assert_eq!(seen.contains("    unseen: "), row, "{key}: {seen}");
        // Mended to the new fact (one card for each agent): the row is the first line of the part for accounts and is drawn with the fold shut, as it is with More open (it was behind the fold).
        assert_eq!(shut.has("agent-page-sign-in-row"), row, "{key}: the row stands in the part for accounts: {:?}", names(&shut));
        assert_eq!(shut.has("agent-page-sign-in"), row, "{key}: with its one small button: {:?}", names(&shut));
    }
    // A press opens the agent's own screen in a tab, as the head's button does: the window is asked for the chat that signs in, and for nothing else.
    pick_open(cx, handle, &view, "gemini");
    click(cx, handle, "agent-page-sign-in");
    let line = entries_named(&[Agent::Gemini.title()]).remove(0).sign_in_line(&[]);
    assert_eq!(*tabs.borrow(), [(line, true)], "the agent is started in a new tab, where it asks the person to sign in");
}

#[gpui_kit::test]
fn a_line_of_what_it_has_with_nothing_in_it_says_what_to_do_and_never_none(cx: &mut TestAppContext) {
    let (_guard, handle, view, _home) = the_page(cx, "agent-page-nothing", &[]);
    let boxes = pick_open(cx, handle, &view, "codex");
    let seen = said(cx, &view);
    assert!(boxes.has("agent-page-frame-has"), "{:?}", names(&boxes));
    // Where the agent has a place for it, the line says where to put one; where it has none, why; nothing is a number that is 0 and nothing is the word None.
    for (kind, place) in [("skills", "~/.codex/skills"), ("commands", "~/.codex/prompts"), ("servers", "~/.codex/config.toml")] {
        assert!(seen.contains(&format!("    has {kind}: - | Add one in {place}\n")), "{kind}: {seen}");
        // Mended to the new fact (the calm More): the kinds with nothing in them are ONE row, not a row each.
        assert!(!boxes.has(&format!("agent-page-has-{kind}")), "{kind}: {:?}", names(&boxes));
    }
    assert!(boxes.has("agent-page-has-nothing") && boxes.has("agent-page-has-nothing-says"), "{:?}", names(&boxes));
    let has: Vec<&str> = seen.lines().filter(|line| line.starts_with("    has ")).collect();
    // MENDED to the new fact (the lines of what it has are the kinds that it HAS): the five that Codex has, and not the two that Cursio does not read of it.
    // Mended again (2026-12-05): its custom agents are read now, so six lines, and its plugins are the one kind that Cursio does not read of it.
    assert_eq!(has.len(), 6, "a line for each of the six kinds that Codex has: {seen}");
    assert!(has.iter().all(|line| !line.contains("None") && !line.contains(": 0 ")), "{has:?}");
    // MENDED to the new fact: an agent that has no such thing at all has no line for it, where it said why (the card's words are Customize's to say).
    // Mended again (2026-12-01): it has no line of what it HAS, and the page says `None` and the card's reason in a line of its own (`agent-page-none-skills`, pinned by
    // `every_kind_is_a_line_for_every_agent_as_its_card_stands...`); the lines that begin `    has ` are still only the ones that Cursio reads.
    // Mended to the NEW fact (the skill folders of Gemini CLI, `gemini_grok_skills_tests`): Gemini CLI has a line of its skills now, so the agent that stands here for one that has none of a kind is pi, whose
    // card says that it has no subagents.
    let boxes = pick_open(cx, handle, &view, "pi");
    let seen = said(cx, &view);
    assert!(!seen.contains("    has subagents:") && !boxes.has("agent-page-has-subagents"), "{seen} {:?}", names(&boxes));
}
