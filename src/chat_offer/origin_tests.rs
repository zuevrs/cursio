//! Where a row of the `/` menu came from, as its tip says it (`Offer::origin`, `Offer::tip_lines`): a skill of the Library and a command that the agent listed each have a last line that
//! says so, and a command of the window's own, whatever the shape of its row, has none. The lists are joined in `slash`, and the rows keep what they were: a skill is a `Skill` and a
//! command is a `Command`, so no field of its own is carried; a door of the window is the one command that the rows do not tell from the agent's, and the list that goes with them does.

use super::*;

fn skill(name: &str, about: &str) -> Skill {
    Skill { name: name.into(), about: about.into(), badge: "Claude".into(), path: PathBuf::from("/home/ada/.claude/skills/x/SKILL.md"), foreign: false }
}

fn command(name: &str, about: &str, hint: Option<&str>) -> Command {
    Command { name: name.into(), about: about.into(), hint: hint.map(str::to_string) }
}

/// The last line of a tip, where it has one.
fn last_of(lines: &[String]) -> Option<&str> {
    lines.last().map(String::as_str)
}

#[test]
fn an_offer_of_the_library_and_one_of_the_agent_say_where_they_came_from_and_a_window_command_says_none() {
    let library = Offer::Skill(skill("ship", "Ship the change"));
    let agent = Offer::Command(command("compact", "Free up room", Some("what to keep")));
    let door = Offer::Command(command("copy", "Copy the last answer", None));
    let from_library = library.tip_lines(false);
    let from_agent = agent.tip_lines(false);
    assert_eq!(last_of(&from_library), Some(Origin::Library.words().as_str()), "{from_library:?}");
    assert_eq!(last_of(&from_agent), Some(Origin::Agent.words().as_str()), "{from_agent:?}");
    assert_ne!(Origin::Library.words(), Origin::Agent.words(), "the two lines are two lines");
    assert_eq!(from_library.iter().chain(&from_agent).filter(|line| line.starts_with("From the")).count(), 2, "one line in each tip, and no other line is a source");
    // The window's command is a `Command` as the agent's are, and is told by the list of doors (`window`): it says nothing of where it came from.
    assert_eq!(door.tip_lines(true), Vec::<String>::new(), "a door of the window has no source line");
    assert_eq!(door.origin(true), None);
    assert_eq!(door.origin(false), Some(Origin::Agent), "the same row is the agent's where the list of doors does not say it is the window's");
}

#[test]
fn the_tip_says_what_the_row_is_and_what_it_does_before_it_says_where_it_came_from() {
    let library = Offer::Skill(skill("ship", "Ship the change"));
    let agent = Offer::Command(command("compact", "Free up room", Some("what to keep")));
    let bare = Offer::Command(command("init", "", None));
    assert_eq!(library.tip_lines(false), ["/ship".to_string(), "Ship the change".to_string(), Origin::Library.words()]);
    assert_eq!(agent.tip_lines(false), ["/compact".to_string(), "<what to keep>  Free up room".to_string(), Origin::Agent.words()]);
    assert_eq!(bare.tip_lines(false), ["/init".to_string(), Origin::Agent.words()], "a row that says nothing after its name has no empty line in its tip");
}

#[test]
fn what_is_not_a_command_or_a_skill_has_no_source_to_say() {
    let rows = [
        Offer::File("src/main.rs".into()),
        Offer::Folder("src".into()),
        Offer::Context(Context::Diff),
        Offer::Url("https://example.com".into()),
        Offer::Settings("omp"),
        Offer::Hint(HINTS[0]),
    ];
    for row in &rows {
        assert_eq!(row.origin(false), None, "{row:?}");
        assert!(row.tip_lines(false).is_empty(), "{row:?}");
    }
}
