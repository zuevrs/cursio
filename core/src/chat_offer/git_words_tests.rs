//! The two git words of the slash menu (`g4`, build95): `/stage` and `/commit` are offered in a folder that is a repository and nowhere else, are the
//! window's own only where neither the agent nor a skill of the person's has a command of the name, and say in words why they cannot be run.

use super::*;

fn thread(git: bool, commands: &[&str]) -> Talk {
    Talk {
        who: "Claude Code".into(),
        ready: true,
        settings: Vec::new(),
        commands: commands.iter().map(|name| Command { name: name.to_string(), about: String::new(), hint: None }).collect(),
        last_user: Some(1),
        working: false,
        screen: true,
        git,
        side: false,
    }
}

fn skill(name: &str) -> Skill {
    Skill { name: name.to_string(), about: "mine".to_string(), badge: "Project".to_string(), path: PathBuf::from("/work/.claude/commands/x.md"), foreign: false }
}

fn names(talk: &Talk) -> Vec<&'static str> {
    builtins(talk).into_iter().map(|which| which.names()[0]).collect()
}

#[test]
fn the_two_words_are_in_the_menu_of_a_repository_and_in_no_other_folder() {
    let inside = names(&thread(true, &[]));
    assert!(inside.contains(&"stage") && inside.contains(&"commit"), "{inside:?}");
    let outside = names(&thread(false, &[]));
    assert!(!outside.contains(&"stage") && !outside.contains(&"commit"), "a folder that is no repository has neither: {outside:?}");
    let typed = |talk: &Talk, text: &str| offers(talk, &[], text, 40).into_iter().map(|row| row.title()).collect::<Vec<_>>();
    assert!(typed(&thread(true, &[]), "sta").contains(&"/stage".to_string()));
    assert!(typed(&thread(true, &[]), "comm").contains(&"/commit".to_string()));
    assert!(!typed(&thread(false, &[]), "comm").contains(&"/commit".to_string()));
}

#[test]
fn each_has_its_name_a_line_of_words_and_no_picks() {
    assert_eq!(Builtin::Stage.names(), &["stage"]);
    assert_eq!(Builtin::Commit.names(), &["commit"]);
    assert_eq!(Builtin::named("stage"), Some(Builtin::Stage));
    assert_eq!(Builtin::named("commit"), Some(Builtin::Commit));
    assert!(Builtin::Stage.is_git() && Builtin::Commit.is_git() && !Builtin::Diff.is_git());
    assert!(!Builtin::Stage.has_picks() && !Builtin::Commit.has_picks(), "no list of values follows either");
    assert!(!Builtin::Stage.about().is_empty() && !Builtin::Commit.about().is_empty());
}

#[test]
fn a_typed_stage_or_commit_is_the_windows_with_the_words_after_the_name() {
    let talk = thread(true, &[]);
    assert!(matches!(said(&talk, &[], "/stage"), Said::Own(Builtin::Stage, words) if words.is_empty()));
    assert!(matches!(said(&talk, &[], "/commit  Fix the build  "), Said::Own(Builtin::Commit, words) if words == "Fix the build"), "the words are what is after the name, trimmed");
    assert!(matches!(said(&talk, &[], "/COMMIT x"), Said::Own(Builtin::Commit, _)), "a capital does not matter");
    assert!(matches!(said(&talk, &[], "/commit\nand more"), Said::Agent), "words on more than one line are a message for the agent");
    assert!(matches!(said(&talk, &[], "commit this"), Said::Agent), "a word with no slash is a message");
}

#[test]
fn the_agents_own_command_of_the_name_and_a_skill_of_the_person_are_theirs_and_the_window_leaves_them_be() {
    let claude = thread(true, &["commit"]);
    assert!(!names(&claude).contains(&"commit") && names(&claude).contains(&"stage"), "the agent has /commit: only /stage is the window's");
    assert!(matches!(said(&claude, &[], "/commit fix"), Said::Agent));
    assert!(matches!(said(&claude, &[], "/stage"), Said::Own(Builtin::Stage, _)));
    let talk = thread(true, &[]);
    let mine = [skill("stage")];
    assert!(matches!(said(&talk, &mine, "/stage"), Said::Agent), "a skill of the person's under the name is still theirs");
    assert!(!offers(&talk, &mine, "stage", 40).into_iter().any(|row| matches!(row, Offer::Builtin(own) if own.which == Builtin::Stage)), "and the window's own row is not listed beside it");
    assert!(matches!(said(&talk, &mine, "/commit x"), Said::Own(Builtin::Commit, _)), "the other word is not touched by it");
}

#[test]
fn where_there_is_no_repository_a_typed_word_says_so_in_words_and_sends_nothing_to_the_agent() {
    let talk = thread(false, &[]);
    assert!(matches!(said(&talk, &[], "/stage"), Said::Cannot(words) if words == "This folder has no git repository to stage in."));
    assert!(matches!(said(&talk, &[], "/commit x"), Said::Cannot(words) if words == "This folder has no git repository to commit in."));
    let not_ready = Talk { ready: false, ..thread(true, &[]) };
    assert!(matches!(said(&not_ready, &[], "/stage"), Said::Cannot(words) if words == "The Thread is not ready yet."));
}
