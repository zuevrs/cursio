//! `/shell` (b3392: Cursor's menu has a `shell` command, and the survey of 2026-11-22 built that block): the window's own word for a command that is asked of the agent in words,
//! which runs it by its own leave. It is offered by every Thread that is ready, last in the list, and is the agent's or a skill's wherever one has a command of the name, and the screen's
//! where the agent's card lists the name as a command of its own screen (Cursor Agent's).

use super::*;

fn thread(commands: &[&str]) -> Talk {
    Talk {
        who: "Claude Code".into(),
        ready: true,
        settings: Vec::new(),
        commands: commands.iter().map(|name| Command { name: name.to_string(), about: String::new(), hint: None }).collect(),
        last_user: None,
        working: false,
        screen: true,
        git: false,
        side: false,
    }
}

fn skill(name: &str) -> Skill {
    Skill { name: name.to_string(), about: "mine".to_string(), badge: "Project".to_string(), path: PathBuf::from("/work/.claude/commands/x.md"), foreign: false }
}

fn titles(talk: &Talk, typed: &str) -> Vec<String> {
    offers(talk, &[], typed, 40).into_iter().map(|row| row.title()).collect()
}

#[test]
fn shell_and_bash_are_one_command_with_a_line_of_words_that_a_ready_thread_offers_just_before_the_fireworks() {
    assert_eq!(Builtin::Shell.names(), &["shell", "bash"]);
    assert_eq!(Builtin::named("SHELL"), Some(Builtin::Shell));
    assert_eq!(Builtin::named("bash"), Some(Builtin::Shell));
    assert!(!Builtin::Shell.is_said() && !Builtin::Shell.has_picks() && !Builtin::Shell.is_git(), "the window asks, it is told neither as it was typed nor with a list of values");
    assert!(Builtin::Shell.gives_way(), "the agent's own command of the name and a skill's are theirs");
    assert!(!Builtin::Shell.about().is_empty());
    // Mended by b4552: `/fireworks` is the window's own too and stands after it, so the shell line is the one before the last. Mended again: `/restart` stands after that, so the shell line is the one before the two last.
    assert_eq!(Builtin::ALL.iter().rev().nth(2), Some(&Builtin::Shell));
    assert_eq!(Builtin::ALL.iter().rev().nth(1), Some(&Builtin::Fireworks));
    assert_eq!(Builtin::ALL.last(), Some(&Builtin::Restart));
    assert_eq!(builtins(&thread(&[])).iter().rev().nth(2), Some(&Builtin::Shell));
    assert!(!builtins(&Talk { ready: false, ..thread(&[]) }).contains(&Builtin::Shell), "a Thread that is not ready has no commands");
    assert!(titles(&thread(&[]), "sh").contains(&"/shell".to_string()), "{:?}", titles(&thread(&[]), "sh"));
}

#[test]
fn a_typed_shell_is_the_windows_with_the_line_after_the_name_unless_the_agent_or_a_skill_has_one() {
    let talk = thread(&[]);
    assert!(matches!(said(&talk, &[], "/shell ls -la"), Said::Own(Builtin::Shell, line) if line == "ls -la"));
    assert!(matches!(said(&talk, &[], "/bash  git status  "), Said::Own(Builtin::Shell, line) if line == "git status"), "the other name, with the line trimmed");
    assert!(matches!(said(&talk, &[], "/shell"), Said::Own(Builtin::Shell, line) if line.is_empty()));
    assert!(matches!(said(&talk, &[], "/shell ls\nand more"), Said::Agent), "words on more than one line are a message for the agent");
    assert!(matches!(said(&thread(&["shell"]), &[], "/shell ls"), Said::Agent), "the agent's own command of the name is its");
    assert!(matches!(said(&talk, &[skill("shell")], "/shell ls"), Said::Agent), "a skill of the person's under the name is theirs");
    assert!(matches!(said(&thread(&["shell"]), &[], "/bash ls"), Said::Own(Builtin::Shell, _)), "the name that is left is still the window's");
    assert!(matches!(said(&Talk { ready: false, ..thread(&[]) }, &[], "/shell ls"), Said::Cannot(words) if !words.trim().is_empty()));
}

#[test]
fn where_the_agents_card_lists_a_shell_command_of_its_screen_the_name_is_the_screens_and_bash_is_still_the_windows() {
    // Cursor Agent's screen has a `/shell` of its own (its card lists the name), so a Thread of it says where that screen is, as it does for every name of a card's list; the window's own line
    // is asked for by the other name, and an agent that advertises a command of the name has it as its own.
    let cursor = Talk { who: "Cursor Agent".into(), ..thread(&[]) };
    assert_eq!(said(&cursor, &[], "/shell ls"), Said::Away("shell"));
    assert_eq!(said(&cursor, &[], "/SHELL"), Said::Away("shell"));
    assert!(matches!(said(&cursor, &[], "/bash ls"), Said::Own(Builtin::Shell, line) if line == "ls"), "the name that is left is still the window's");
    let typed = offers(&cursor, &[], "shell", 40);
    assert!(typed.iter().any(|row| matches!(row, Offer::TerminalOnly(away) if away.name == "shell")), "the screen's command is a row that goes to it: {typed:?}");
    assert!(!typed.iter().any(|row| matches!(row, Offer::Builtin(own) if own.which == Builtin::Shell && own.name == "shell")), "and the window's own row does not take the name: {typed:?}");
    let bare = offers(&cursor, &[], "", 40);
    assert!(bare.iter().any(|row| matches!(row, Offer::Builtin(own) if own.which == Builtin::Shell && own.name == "bash")), "the window's line is offered under the name that is left: {bare:?}");
    let advertising = Talk { who: "Cursor Agent".into(), ..thread(&["shell"]) };
    assert_eq!(said(&advertising, &[], "/shell ls"), Said::Agent, "the agent's own command of the name is its");
    assert_eq!(said(&cursor, &[skill("shell")], "/shell ls"), Said::Agent, "a skill of the person's under the name is theirs");
}
