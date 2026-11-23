//! The agent's line in the message of a merge (`merge_line`, the key `merge_drop_agent_line`): which lines name an agent, what is taken out of a message and what stays, the message that is made of what
//! `gh` printed for the commits of a pull request, and the words that `gh` is given to merge with it. Nothing here runs `gh`; the merge itself, against a stand-in, is in `merge_tests`.

use super::merge_line::{MergeAs, is_agent, merge_args, message_without_agent_lines, without_agent_lines};
use crate::gitops::Error;

/// The line that an agent puts into the message of each commit it makes.
const AGENT: &str = "Co-Authored-By: Claude <noreply@anthropic.com>";

/// What `gh pr view --json commits` prints for commits that have these headlines and bodies.
fn printed(commits: &[(&str, &str)]) -> String {
    let list: Vec<String> = commits
        .iter()
        .map(|(headline, body)| format!(r#"{{"authoredDate":"2026-11-22T08:00:00Z","messageBody":{body:?},"messageHeadline":{headline:?},"oid":"0123456789abcdef"}}"#))
        .collect();
    format!(r#"{{"commits":[{}]}}"#, list.join(","))
}

#[test]
fn a_line_names_an_agent_by_its_address_and_by_its_name_when_it_has_none_and_a_person_is_not_one() {
    for agent in [
        " Claude <noreply@anthropic.com>",
        " Claude Opus 4.5 <noreply@anthropic.com>",
        " Cursor Agent <cursoragent@cursor.com>",
        " Copilot <175728472+Copilot@users.noreply.github.com>",
        " Devin AI <158243242+devin-ai-integration[bot]@users.noreply.github.com>",
        " codex <codex@openai.com>",
        " Someone Else <noreply@anthropic.com>",
        " Claude",
        " Claude Code",
    ] {
        assert!(is_agent(agent), "{agent:?} names an agent");
    }
    for person in [
        " Ada Lovelace <ada@example.com>",
        " Claude Shannon <claude@example.com>",
        " Amplify Dev <dev@example.com>",
        " Rex <rex@anthropic.com>",
        " Ampersand",
        "",
        " <>",
    ] {
        assert!(!is_agent(person), "{person:?} is a person's");
    }
}

#[test]
fn the_lines_of_agents_are_taken_out_of_a_message_and_everything_else_stays_as_it_is() {
    let message = format!("Fix the parser\n\nIt stopped at the first error.\n\nSigned-off-by: Ada <ada@example.com>\n{AGENT}\nco-authored-by: Grace <grace@example.com>\n");
    let (kept, removed) = without_agent_lines(&message);
    assert!(removed);
    assert_eq!(
        kept, "Fix the parser\n\nIt stopped at the first error.\n\nSigned-off-by: Ada <ada@example.com>\nco-authored-by: Grace <grace@example.com>",
        "the lines of people stay, in their places"
    );
    // The key is read in any capitals, spaces round it do not hide it, and the blank lines that the line leaves at the end go with it.
    let (kept, removed) = without_agent_lines("Body\n\n  CO-AUTHORED-BY :  Claude <noreply@anthropic.com>  \n\n");
    assert_eq!((kept.as_str(), removed), ("Body", true));
    // A person's line is not touched, and a sentence that only has the words in it is no such line.
    let (kept, removed) = without_agent_lines("A\n\nco-authored-by: Ada <ada@example.com>\nWe talked about Co-Authored-By: Claude in the docs\n");
    assert!(!removed, "nothing was taken out");
    assert!(kept.contains("co-authored-by: Ada <ada@example.com>") && kept.contains("We talked about Co-Authored-By: Claude"), "{kept:?}");
}

#[test]
fn the_message_of_a_squash_is_made_of_the_commits_without_the_agents_line_the_way_github_makes_it() {
    // One commit: its body, as GitHub makes the body of a squash of one.
    let first = format!("It stopped at the first error.\n\n{AGENT}");
    let one = printed(&[("Fix the parser", first.as_str())]);
    assert_eq!(message_without_agent_lines(&one), Ok(Some("It stopped at the first error.".to_string())));
    // Several: each headline after `* ` with its body under it, one after the other; a commit that had only the line has only its headline.
    let several = printed(&[("Fix the parser", first.as_str()), ("Add a test", AGENT), ("Mend the docs", "")]);
    assert_eq!(
        message_without_agent_lines(&several),
        Ok(Some("* Fix the parser\n\nIt stopped at the first error.\n\n* Add a test\n\n* Mend the docs".to_string()))
    );
    // Nothing to take out: no message of ours, and GitHub makes it as the repository says.
    let none = printed(&[("Fix the parser", "Co-Authored-By: Ada <ada@example.com>"), ("Add a test", "")]);
    assert_eq!(message_without_agent_lines(&none), Ok(None));
    assert_eq!(message_without_agent_lines(r#"{"commits":[]}"#), Ok(None), "a pull request with no commit");
    assert_eq!(message_without_agent_lines("{}"), Ok(None), "and one that gh printed no list of");
    // What gh printed that is not that: a merge is not made on a guess.
    assert!(matches!(message_without_agent_lines("not json"), Err(Error::GhFailed { .. })));
}

#[test]
fn gh_is_given_a_squash_the_commit_that_was_looked_at_and_the_message_only_when_there_is_one() {
    assert_eq!(merge_args("12", None, false), ["pr", "merge", "12", "--squash"], "as it always was");
    assert_eq!(merge_args("12", Some("0123456"), false), ["pr", "merge", "12", "--squash", "--match-head-commit", "0123456"]);
    assert_eq!(merge_args("12", Some("0123456"), true), ["pr", "merge", "12", "--squash", "--match-head-commit", "0123456", "--body-file", "-"]);
    for args in [merge_args("12", None, true), merge_args("12", Some("0123456"), true)] {
        for never in ["--admin", "--delete-branch", "--auto", "--merge", "--rebase", "--force", "-d"] {
            assert!(!args.contains(&never), "{never} is never given to gh: {args:?}");
        }
    }
    assert!(!MergeAs::default().drop_agent_line, "a merge is asked as it always was until the key says otherwise");
}
