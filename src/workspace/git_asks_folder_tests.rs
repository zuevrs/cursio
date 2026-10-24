//! The word `{folder}` and the new words of the ask of conflicts (`build17_branch_view`, deliverable 4): the ask names the folder the agent
//! works in, the branch and the base, says what the agent is not to do and what it is to tell back, and no `{word}` of ours is ever left
//! in a text that goes on the line of an agent.

use super::*;

fn conflicting() -> Pull {
    Pull { number: 15, url: "https://github.com/o/r/pull/15".into(), conflicting: true }
}

/// A branch of a task that GitHub says conflicts with its base.
fn in_a_task() -> Git {
    Git {
        branch: Some("cursio/fix-parser".into()),
        base: Some("main".into()),
        pull: Some(conflicting()),
        folder: Some("/work/fix-parser".into()),
        ..Git::default()
    }
}

#[test]
fn the_ask_of_conflicts_says_where_to_work_what_to_do_what_not_to_do_and_what_to_tell_back() {
    let text = Ask::Conflicts.text(&in_a_task(), &Config::default()).expect("a branch that conflicts has the ask");
    assert_eq!(
        text,
        "Work in /work/fix-parser, which is on cursio/fix-parser. Bring it up to date with main: merge main in and settle the conflicts so that the \
         changes of both stay. Do not push, do not switch branches and do not touch main. Run the tests when it is done, then tell me for each \
         conflict which side you kept and why."
    );
}

#[test]
fn the_folder_is_cleaned_as_the_other_names_are_and_no_word_of_ours_is_left_in_any_state() {
    let config = Config::default();
    let odd = Git { folder: Some("/work/odd\u{1b}[31m folder\n\u{202e}name".into()), ..in_a_task() };
    let text = Ask::Conflicts.text(&odd, &config).unwrap();
    assert!(text.starts_with("Work in /work/odd[31m folder name, which is on cursio/fix-parser."), "{text:?}");
    assert!(text.chars().all(|ch| ch == '\n' || !ch.is_control()) && !text.contains('\u{202e}'), "{text:?}");
    for git in [in_a_task(), odd, Git { pull: None, behind: 2, ..in_a_task() }, Git { conflicts: 1, pull: None, ..in_a_task() }] {
        for ask in Ask::ALL {
            if let Some(text) = ask.text(&git, &config) {
                for word in ["{branch}", "{base}", "{pull}", "{folder}"] {
                    assert!(!text.contains(word), "{ask:?} left {word} in: {text}");
                }
            }
        }
    }
}

#[test]
fn an_ask_that_names_the_folder_is_not_offered_where_the_folder_is_not_known() {
    let config = Config::default();
    for folder in [None, Some(String::new()), Some("  \n ".to_string())] {
        let git = Git { folder, ..in_a_task() };
        assert_eq!(Ask::Conflicts.text(&git, &config), None, "{git:?}");
        assert!(!offers(&git, &config).iter().any(|offer| offer.ask == Ask::Conflicts));
    }
    // The ask still fits the project (it is the words that are missing a fact), so the other asks that need no folder are untouched.
    assert!(Ask::Conflicts.fits(&Git { folder: None, ..in_a_task() }));
    assert!(offers(&Git { folder: None, ..in_a_task() }, &config).iter().any(|offer| offer.ask == Ask::Review));
}

#[test]
fn the_words_of_the_person_replace_ours_and_may_name_the_folder_or_not() {
    let mut config = Config::default();
    config.prompts.git_conflicts = Some("Settle {base} in {branch}.".into());
    assert_eq!(Ask::Conflicts.text(&Git { folder: None, ..in_a_task() }, &config).as_deref(), Some("Settle main in cursio/fix-parser."));
    config.prompts.git_conflicts = Some("In {folder}: settle {base} in {branch}.".into());
    assert_eq!(Ask::Conflicts.text(&in_a_task(), &config).as_deref(), Some("In /work/fix-parser: settle main in cursio/fix-parser."));
    // A word in braces that is none of ours is the person's own text.
    config.prompts.git_conflicts = Some("Keep {folders} and {folder} as they are.".into());
    assert_eq!(Ask::Conflicts.text(&in_a_task(), &config).as_deref(), Some("Keep {folders} and /work/fix-parser as they are."));
}

#[test]
fn the_folder_of_the_asks_of_the_changes_view_is_the_folder_it_read_and_no_other() {
    let mut ship = ship::Ship::default();
    let status = gitops::Status {
        branch: gitops::Branch { name: Some("cursio/fix-parser".into()), oid: Some("abc".into()), ..gitops::Branch::default() },
        files: Vec::new(),
        more: 0,
    };
    ship.read = Some(ship::Read {
        root: PathBuf::from("/work/fix-parser"),
        status,
        branch_changes: None,
        at: Instant::now(),
        of: Vec::new(),
        settled: Vec::new(),
    });
    let shown = Path::new("/work/fix-parser");
    assert_eq!(git_of(&ship, Some(shown)).folder.as_deref(), Some("/work/fix-parser"));
    assert_eq!(git_of(&ship, Some(Path::new("/work/other"))).folder, None, "what was read is not of another project");
    assert_eq!(git_of(&ship, None), Git::default());
}
