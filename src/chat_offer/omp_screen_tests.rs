//! The commands that only omp's own screen has, typed in a Thread of omp (`OMP_SCREEN_ONLY`). omp's RPC mode answers none of them, so
//! before this they went to the model as words: the study `research18_tern_omp_surfaces` (backlog b288) counted 29 of omp 18.13.0's 42
//! screen-only commands that no list of the window knew. The names below are the rows that its table marked LEAK, one by one.

use super::*;
use crate::acp::omp_rpc::{RpcCommand, translate_prompt_text_to_rpc};

/// The 29 names of the study's table (`commands_in_cursio.tsv`, route LEAK), in its order.
const STUDY_LEAK: [&str; 29] = [
    "collab", "join", "leave", "copy", "open", "live", "record", "pause", "quit", "delete", "btw", "tan", "omfg", "cleanse", "debug", "exit", "restart",
    "plan-review", "vibe", "goal", "guided-goal", "loop", "queue", "agents", "git", "local", "hub", "skills", "seance",
];

/// The one of them that the bridge answers itself, before omp is asked (`translate_prompt_text_to_rpc`), and that it advertises: it never
/// reached the model, so it is not a leak and is not in the list.
const ANSWERED_BY_THE_BRIDGE: &str = "goal";

fn thread_of(who: &str, commands: &[&str]) -> Talk {
    let mut log = ChatLog { who: who.into(), ready: true, ..ChatLog::default() };
    log.items = vec![Item::User { text: "hello".into(), queued: false, files: Vec::new() }];
    log.commands = commands.iter().map(|name| Command { name: (*name).into(), about: String::new(), hint: None }).collect();
    Talk::of(&log, true)
}

fn skill(name: &str) -> Skill {
    Skill { name: name.into(), about: String::new(), badge: "omp".into(), path: PathBuf::new(), foreign: false }
}

#[test]
fn every_name_of_the_studys_list_that_leaked_is_held_and_never_said_to_the_model() {
    let talk = thread_of("omp", &["compact", "mcp"]);
    let mut leaked = 0;
    for name in STUDY_LEAK.iter().filter(|name| **name != ANSWERED_BY_THE_BRIDGE) {
        leaked += 1;
        for text in [format!("/{name}"), format!("/{name} what is this"), format!("/{}", name.to_uppercase()), format!("  /{name}  ")] {
            assert_eq!(said(&talk, &[], &text), Said::Held(name), "{text:?} is a command of omp's screen, and the Thread has none of it");
        }
    }
    assert_eq!(leaked, 28, "the study's 29 rows less the one that the bridge answers");
    assert_eq!(OMP_SCREEN_ONLY.len(), 28);
    for name in OMP_SCREEN_ONLY {
        assert!(STUDY_LEAK.contains(name), "{name} is not a row of the study's list");
    }
    for name in STUDY_LEAK.iter().filter(|name| **name != ANSWERED_BY_THE_BRIDGE) {
        assert!(OMP_SCREEN_ONLY.contains(name), "{name} is a row of the study's list and is not held");
    }
}

#[test]
fn goal_is_answered_by_the_bridge_and_is_the_agents_so_it_is_said_as_it_was_typed() {
    // The bridge turns it into omp's goal command before the model is asked, and tells the window that it has it.
    let command = translate_prompt_text_to_rpc("/goal ship the release", Vec::new(), false);
    assert!(matches!(command.as_slice(), [RpcCommand::Goal { .. }]), "{command:?}");
    let talk = thread_of("omp", &["goal"]);
    assert_eq!(said(&talk, &[], "/goal ship the release"), Said::Agent);
    // Not advertised yet (the commands have not come): it is still no word of the model's, and no leak of the window's.
    assert_eq!(said(&thread_of("omp", &[]), &[], "/goal ship the release"), Said::Agent);
}

#[test]
fn what_omp_or_a_skill_says_it_has_under_one_of_these_names_is_theirs() {
    // A newer omp that gives `/queue` an answer, or a skill that is called `git`: the person's own thing, as for the other screen commands.
    let talk = thread_of("omp", &["queue"]);
    assert_eq!(said(&talk, &[], "/queue three"), Said::Agent);
    assert_eq!(said(&talk, &[skill("git")], "/git status"), Said::Agent);
    assert_eq!(said(&talk, &[], "/git status"), Said::Held("git"), "and without the skill it is omp's screen");
}

#[test]
fn the_names_are_omps_alone() {
    // Another agent has its own commands under these names and says them (`/copy` and `/open` are Claude Code's and Codex's own).
    for who in ["Claude Code", "Codex", "Cursor Agent", "OpenCode", "pi", "Gemini CLI", "dsh", "Helper"] {
        let talk = thread_of(who, &[]);
        for name in OMP_SCREEN_ONLY {
            assert_eq!(said(&talk, &[], &format!("/{name} x")), Said::Agent, "{who}: /{name}");
        }
    }
}

#[test]
fn the_slash_list_has_them_as_doors_to_omps_screen_once_something_is_typed_and_never_before() {
    let talk = thread_of("omp", &["compact"]);
    for name in OMP_SCREEN_ONLY {
        let rows = offers(&talk, &[], name, 80);
        assert!(rows.iter().any(|row| matches!(row, Offer::TerminalOnly(away) if away.name == *name && away.terminal)), "/{name}: {rows:?}");
    }
    assert!(offers(&talk, &[], "", 80).iter().all(|row| !matches!(row, Offer::TerminalOnly(_))), "a bare slash lists none of them");
    // The agent that says it has one lists its own, and nothing of that name from the screen.
    let rows = offers(&thread_of("omp", &["queue"]), &[], "queue", 80);
    assert!(rows.iter().all(|row| !matches!(row, Offer::TerminalOnly(_))), "{rows:?}");
    // Another agent has none of them.
    let rows = offers(&thread_of("Claude Code", &[]), &[], "btw", 80);
    assert!(rows.iter().all(|row| !matches!(row, Offer::TerminalOnly(_))), "{rows:?}");
}

#[test]
fn the_note_says_where_the_command_is_and_never_says_it_is_a_message() {
    let on_this_computer = thread_of("omp", &[]);
    assert_eq!(away_words(&on_this_computer.who, "btw", on_this_computer.screen), "/btw is a screen of omp's terminal. Choose it from the / menu to open it.");
    // On another computer the window cannot open omp's screen: it says that it is not to be had in a Thread.
    let far = Talk { screen: false, ..thread_of("omp", &[]) };
    assert_eq!(away_words(&far.who, "btw", far.screen), "/btw is not available in a Thread with omp.");
    assert_eq!(said(&far, &[], "/btw x"), Said::Held("btw"), "the word is held there as well");
}
