//! The agent's line in the message of a merge (`merge_drop_agent_line`, pack_wv_set_links item 9). GitHub makes the message of a squash from the commits of the pull request, and an agent that made
//! them has put a line into each that names it as a co-author (`Co-Authored-By: Claude <noreply@anthropic.com>`). A person who does not want that line in the history of the project turns the key
//! on: the merge is then asked of GitHub with a message that is made of the same commits, the way GitHub makes it, without the lines that name an agent. A line that names a person stays, and so
//! does every other line. Where the commits have no such line nothing is changed and GitHub makes the message as the settings of the repository say. A message that cannot be made (`gh` could not
//! say what the commits are) is a merge that is not made: the person asked for no line, and a merge that has it would be none of what was asked.

use super::{VIEW, failure, gh};
use crate::gitops::Error;
use serde::Deserialize;
use std::path::Path;

/// How a merge is asked of GitHub. The way is always the one (a squash, of the branch's own pull request, never forced); this says what is done to the message of the commit.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MergeAs {
    /// The lines of the commits that name an agent as a co-author are left out of the message (the key `merge_drop_agent_line`).
    pub drop_agent_line: bool,
}

/// The addresses that agents sign their `Co-Authored-By` lines from, in lower case: a line whose address holds one of these is an agent's, whatever name stands before it. A line with an address
/// that is none of these is a person's, and stays.
const AGENT_ADDRESSES: &[&str] = &[
    "noreply@anthropic.com",
    "cursoragent@cursor.com",
    "noreply@openai.com",
    "codex@openai.com",
    "copilot@users.noreply.github.com",
    "devin-ai-integration",
    "noreply@aider.chat",
    "noreply@opencode.ai",
    "amp@ampcode.com",
    "factory-droid",
];

/// The names that agents sign with, in lower case, for a line that has no address at all: it is an agent's when its name begins with one of these as a word (`Claude`, `Claude Opus 4.5`).
const AGENT_NAMES: &[&str] = &["claude", "cursor agent", "codex", "copilot", "gemini", "devin", "aider", "opencode", "amp"];

/// Whether what a `Co-Authored-By` line says after its colon names an agent: by the address when it has one, and by the name when it has none.
pub(super) fn is_agent(value: &str) -> bool {
    let value = value.trim().to_lowercase();
    match (value.rfind('<'), value.rfind('>')) {
        (Some(open), Some(close)) if open < close => {
            let address = &value[open + 1..close];
            AGENT_ADDRESSES.iter().any(|known| address.contains(known))
        }
        _ => AGENT_NAMES.iter().any(|name| {
            value.strip_prefix(name).is_some_and(|rest| rest.is_empty() || rest.starts_with([' ', '(', '[']))
        }),
    }
}

/// Whether a line of a commit's message is the `Co-Authored-By` line of an agent: the word before the colon is that (in any capitals), and what follows it names an agent.
fn is_agent_line(line: &str) -> bool {
    let Some((key, value)) = line.trim().split_once(':') else {
        return false;
    };
    key.trim().eq_ignore_ascii_case("co-authored-by") && is_agent(value)
}

/// `text` without the lines of agents, and whether there was one. The blank lines that such a line leaves at the end of the text go with it; nothing else is touched.
pub(super) fn without_agent_lines(text: &str) -> (String, bool) {
    let mut removed = false;
    let mut kept: Vec<&str> = text
        .lines()
        .filter(|line| {
            let agent = is_agent_line(line);
            removed |= agent;
            !agent
        })
        .collect();
    if removed {
        while kept.last().is_some_and(|line| line.trim().is_empty()) {
            kept.pop();
        }
    }
    (kept.join("\n"), removed)
}

/// One commit as `gh pr view --json commits` prints it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawCommit {
    #[serde(default)]
    message_headline: Option<String>,
    #[serde(default)]
    message_body: Option<String>,
}

/// The commits of a pull request as `gh pr view --json commits` prints them.
#[derive(Deserialize)]
struct RawCommits {
    #[serde(default)]
    commits: Vec<RawCommit>,
}

/// The message that GitHub makes of a squash, made of what `gh pr view --json commits` printed and without the lines that name an agent as a co-author: the body of the commit when the pull request
/// has one, and the headline of each with its body under it, one after the other, when it has more (each headline after a `* `). `None` where there is no such line to take out, and GitHub is
/// then left to make the message as the repository says.
pub(super) fn message_without_agent_lines(printed: &str) -> Result<Option<String>, Error> {
    let raw: RawCommits = serde_json::from_str(printed).map_err(|problem| Error::GhFailed { code: None, output: format!("what gh printed could not be read: {problem}") })?;
    let mut dropped = false;
    let parts: Vec<(String, String)> = raw
        .commits
        .iter()
        .map(|commit| {
            let (body, removed) = without_agent_lines(commit.message_body.as_deref().unwrap_or(""));
            dropped |= removed;
            (commit.message_headline.as_deref().unwrap_or("").trim().to_string(), body.trim().to_string())
        })
        .collect();
    if !dropped {
        return Ok(None);
    }
    let message = match parts.as_slice() {
        [(_, body)] => body.clone(),
        many => many
            .iter()
            .map(|(headline, body)| if body.is_empty() { format!("* {headline}") } else { format!("* {headline}\n\n{body}") })
            .collect::<Vec<_>>()
            .join("\n\n"),
    };
    Ok(Some(message))
}

/// The message to merge pull request `number` with when the key says the agent's line is left out: asked of `gh` (what the commits are) and made of the answer. `None` is no message of ours.
pub(super) fn message_for(root: &Path, number: &str) -> Result<Option<String>, Error> {
    let ran = gh(root, &["pr", "view", number, "--json", "commits"], None, VIEW)?;
    if !ran.ok() {
        return Err(failure(&ran));
    }
    message_without_agent_lines(&ran.out())
}

/// The words that `gh` is given to merge: a squash of pull request `number`, of the commit that was looked at when there is one (`--match-head-commit`), and with the message on its standard
/// input when there is one (`--body-file -`). Nothing else is ever given: no `--admin`, no `--auto`, no other way of merging.
pub(super) fn merge_args<'a>(number: &'a str, matching: Option<&'a str>, message: bool) -> Vec<&'a str> {
    let mut args = vec!["pr", "merge", number, "--squash"];
    if let Some(head) = matching {
        args.extend(["--match-head-commit", head]);
    }
    if message {
        args.extend(["--body-file", "-"]);
    }
    args
}
