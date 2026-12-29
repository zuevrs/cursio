//! The verbs of `cursio git`, said the same by every list that says them. The command line has no table of its own: its verbs are the arms of
//! one `match` in `gitops/cli.rs`, so that is what is read here, and each list (the shell's completion, the scripts for zsh, bash and fish, the
//! skill that agents read) has to say these verbs and no others. `graph` and `probe` came to the command line with `build17_branch_graph_data`
//! and to none of the lists (`b78`). The usage text of `main.rs` is held to `completions::VERBS` by its own test there, so a verb that the
//! scripts say is also in the usage text.

use super::*;
use std::collections::BTreeSet;

/// The verbs the command line takes: the words in the heads of the arms of `match verb.as_str()` in `gitops/cli.rs`. An arm is a line indented
/// by eight spaces, `"status" => {` or `verb @ ("stage" | "unstage") => {`; what an arm does is indented further, so a word there is not read.
fn taken() -> BTreeSet<String> {
    let source = crate::testkit::tree::read("core/src/gitops/cli.rs");
    let from = source.find("match verb.as_str() {").expect("the match on the verb is gone from gitops/cli.rs: read the verbs from where they are now");
    let arms = &source[from..];
    let to = arms.find("other => Err(Told::Usage(").expect("the last arm of the command line is gone from gitops/cli.rs: read the verbs from where they are now");
    let mut found = BTreeSet::new();
    for line in arms[..to].lines().skip(1) {
        let Some(rest) = line.strip_prefix("        ").filter(|rest| !rest.starts_with(' ')) else { continue };
        let Some((head, _)) = rest.split_once(" => ") else { continue };
        // The words between the quotes of the head: `"stage"` and `"unstage"` of `verb @ ("stage" | "unstage")`.
        found.extend(head.split('"').skip(1).step_by(2).map(str::to_string));
    }
    assert!(
        found.len() >= 20 && ["status", "commit", "pr", "diff"].iter().all(|verb| found.contains(*verb)),
        "the arms of gitops/cli.rs were read and these verbs came out, which is not the command line: {found:?}"
    );
    found
}

/// What the shell's completion offers after `cursio git `: the verbs (the flags beside them are not verbs).
fn offered() -> BTreeSet<String> {
    let nowhere = Path::new("/nonexistent-cursio-verbs");
    let said = complete_cursio(nowhere, nowhere, &["git".to_string()], "");
    said.into_iter().map(|candidate| candidate.word).filter(|word| !word.starts_with('-')).collect()
}

/// What the generated scripts for zsh, bash and fish offer after `cursio git `.
fn scripted() -> BTreeSet<String> {
    let git = crate::completions::VERBS.iter().find(|verb| verb.name == "git").expect("`git` is not a verb of completions::VERBS");
    git.then.iter().map(|word| word.to_string()).collect()
}

/// What the skill that agents read says after `cursio git`: the alternatives that end the command of its line, `status|stage|...`.
fn skilled() -> BTreeSet<String> {
    let skill = crate::control::skill_markdown();
    let line = skill.lines().find(|line| line.starts_with("- `cursio git ")).expect("the skill has no line for `cursio git`");
    let command = line.strip_prefix("- `").and_then(|rest| rest.split('`').next()).unwrap_or_default();
    command.rsplit(' ').next().unwrap_or_default().split('|').map(str::to_string).collect()
}

#[test]
fn every_list_of_the_verbs_of_cursio_git_says_the_verbs_the_command_line_takes_and_no_others() {
    let taken = taken();
    let mut wrong = Vec::new();
    for (list, said) in [("the shell's completion (complete.rs)", offered()), ("the scripts (completions.rs)", scripted()), ("the skill (control.rs)", skilled())] {
        let missing: Vec<_> = taken.difference(&said).collect();
        let extra: Vec<_> = said.difference(&taken).collect();
        if !missing.is_empty() || !extra.is_empty() {
            wrong.push(format!("{list}: the command line takes {missing:?} and it does not say them; it says {extra:?} and the command line does not take them"));
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

#[test]
fn each_verb_the_shell_completes_has_a_line_of_words_in_the_shape_of_its_neighbours() {
    let nowhere = Path::new("/nonexistent-cursio-verbs");
    for candidate in complete_cursio(nowhere, nowhere, &["git".to_string()], "") {
        let note = candidate.note.trim();
        assert!(!note.is_empty(), "{}: no line of words", candidate.word);
        assert!(!note.ends_with('.') && !note.contains('\n') && note.chars().next().is_some_and(char::is_lowercase), "{}: {note:?}", candidate.word);
    }
}
