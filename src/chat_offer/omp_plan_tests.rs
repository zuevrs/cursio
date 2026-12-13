//! `/plan` typed in a Thread of omp over rpc (`fix170_omp_plan_twin_bubble_pinned_card`, b619). omp's RPC has no Plan mode to switch, so what the bridge tells
//! has no `mode`, the Thread has no `/plan` of the window's own, and what is typed is not words for omp's model: it is held, with a quiet note that says where
//! omp's Plan mode is. Where an agent has a `plan` mode to switch (`omp acp`, any other agent that says it), `/plan` is the window's own, as it always was.

use super::*;
use crate::chat::{Choose, Command, Setting};

fn setting(id: &str, category: &str, current: &str, choices: &[(&str, &str)]) -> Setting {
    Setting {
        id: id.into(),
        name: id.into(),
        category: category.into(),
        current: current.into(),
        choices: choices.iter().map(|(value, name)| Choose { value: (*value).into(), name: (*name).into(), note: String::new(), group: String::new() }).collect(),
        note: String::new(),
    }
}

fn model() -> Setting {
    setting("model", "model", "anthropic/claude-sonnet-4-5", &[("anthropic/claude-sonnet-4-5", "Claude Sonnet 4.5")])
}

fn mode() -> Setting {
    setting("mode", "mode", "default", &[("default", "Default"), ("plan", "Plan")])
}

fn thread_of(who: &str, settings: Vec<Setting>) -> Talk {
    Talk { who: who.into(), ready: true, settings, commands: Vec::new(), last_user: Some(1), working: false, screen: true, git: false, side: false }
}

#[test]
fn plan_typed_in_a_thread_of_omp_over_rpc_is_held_and_says_where_it_is_and_nothing_is_for_the_model() {
    // What the bridge tells of omp over rpc: a model, and no mode.
    let talk = thread_of("omp", vec![model()]);
    for text in ["/plan", "/plan add a retry", "  /plan  ", "/Plan"] {
        assert_eq!(said(&talk, &[], text), Said::Held("plan"), "{text:?} is no words for the model, and the field keeps them");
    }
    let words = away_words(&talk.who, "plan", talk.screen);
    assert_eq!(words, "omp's Plan mode is in its own screen: Show Terminal opens it.");
    assert!(!builtins(&talk).contains(&Builtin::Plan), "there is no switch for it");
    assert!(offers(&talk, &[], "pl", 40).iter().all(|row| !matches!(row, Offer::Builtin(own) if own.which == Builtin::Plan)), "and no row of the list");
    assert!(chat_options::footer(&talk.who, &talk.settings).mode.is_none(), "and no Mode, so no chip and no row of it");
}

#[test]
fn a_plan_that_is_somebodys_own_is_still_theirs_and_one_that_cannot_be_known_yet_says_so() {
    let talk = thread_of("omp", vec![model()]);
    // A skill of the person's named plan, or a command that omp itself says it has, is what was typed: it goes as it is.
    let skill = Skill { name: "plan".into(), about: String::new(), badge: "omp".into(), path: PathBuf::new(), foreign: false };
    assert_eq!(said(&talk, &[skill], "/plan"), Said::Agent);
    let advertised = Talk { commands: vec![Command { name: "plan".into(), about: String::new(), hint: None }], ..thread_of("omp", vec![model()]) };
    assert_eq!(said(&advertised, &[], "/plan"), Said::Agent);
    // Before the Thread is ready it is not known whether omp's session has a mode to switch (`omp acp` has), so the common note is the true one.
    let early = Talk { ready: false, ..thread_of("omp", Vec::new()) };
    assert_eq!(said(&early, &[], "/plan"), Said::Cannot("The Thread is not ready yet.".to_string()));
}

#[test]
fn where_an_agent_has_a_plan_mode_to_switch_the_slash_is_the_windows_own_and_where_it_has_none_it_says_so_in_its_name() {
    let omp_acp = thread_of("omp", vec![model(), mode()]);
    assert_eq!(said(&omp_acp, &[], "/plan"), Said::Own(Builtin::Plan, String::new()));
    let claude = thread_of("Claude", vec![model()]);
    assert_eq!(said(&claude, &[], "/plan"), Said::Cannot("Claude has no plan mode to switch.".to_string()));
}

#[test]
fn plan_typed_whole_is_a_row_of_the_screen_and_the_first_so_that_return_takes_no_command_that_has_the_word_in_its_words() {
    // omp's own `/security` has `plan` in its hint and in its words (the recorded list of its RPC mode, `src/acp/tests/wires/omp-18.13.3-rpc-pong.jsonl`), and its Return used to put it in the field.
    let security = Command { name: "security".into(), about: "Plan, run, inspect and compare scans".into(), hint: Some("<plan|scan|status|cancel>".into()) };
    let talk = Talk { commands: vec![security], ..thread_of("omp", vec![model()]) };
    let first = |talk: &Talk, typed: &str| offers(talk, &[], typed, 40).into_iter().next();
    assert!(matches!(first(&talk, "plan"), Some(Offer::TerminalOnly(away)) if away.name == "plan"), "the whole word is the row of omp's screen, and the one that Return takes");
    assert!(matches!(first(&talk, "pla"), Some(Offer::Command(command)) if command.name == "security"), "a part of the word is a part of a word, and nothing is made of it");
    // The row is the screen's, so where there is no screen to go to it is no row, and what Return does is what it did: the Thread says where the mode is.
    let no_screen = Talk { screen: false, ..talk.clone() };
    assert!(matches!(first(&no_screen, "plan"), Some(Offer::Command(command)) if command.name == "security"));
    assert!(matches!(said(&no_screen, &[], "/plan"), Said::Held("plan")));
    // The agent's own command of the name is what was typed: it stays the row, and nothing of the screen's stands before it.
    let advertised = Talk { commands: vec![Command { name: "plan".into(), about: String::new(), hint: None }], ..talk.clone() };
    assert!(matches!(first(&advertised, "plan"), Some(Offer::Command(command)) if command.name == "plan"));
    // dsh has its Plan mode on its screen too, and says it the same way.
    let dsh = thread_of("dsh", vec![model()]);
    assert!(matches!(said(&dsh, &[], "/plan"), Said::Away("plan")));
    assert!(matches!(first(&dsh, "plan"), Some(Offer::TerminalOnly(away)) if away.name == "plan"));
}
