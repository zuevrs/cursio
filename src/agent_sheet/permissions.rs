//! The rules of an agent's own `permissions` table as the page lists them (`settings_ui::agent_page::allowed`): what each one answers, and the rule in the words that are safe to show.
//!
//! The rules are the person's own, and a command rule may have a secret in it (`Bash(curl -H "Authorization: Bearer ..." :*)`), so the third rule of `agent_sheet` holds here too: a rule that
//! names a file, a folder or a site is told as the file spells it (a name is no secret), and a command is told by its PLAIN words only, the program, a subcommand, a flag, a path in lower
//! case letters. The first word that is not plain, and everything after it, is left out and said as `…`; the file has all of it and the page opens the file. A rule that cannot be taken
//! apart is told as `…` and no more. Nothing here reads a file: `permissions_of` takes the table that `Facts::read_in` already parsed.

use super::cut;
use serde_json::Value;

/// The most rules the page lists; a person who allowed every command they ever ran has hundreds, and the page counts the rest (`Facts::permissions_more`).
pub const MOST_RULES: usize = 40;

/// What stands for the words that are left out.
pub const LEFT_OUT: &str = "\u{2026}";

/// The most plain words of a command that are shown.
const MOST_WORDS: usize = 8;

/// The longest word of a command that is plain: a program, a subcommand or a flag is never longer, and a token that is would not be a word at all.
const LONGEST_WORD: usize = 24;

/// The tools whose rule names a file, a folder, a site or a server's tool and not a command: what stands in the brackets is shown as it is written (`Mcp` is Cursor Agent's `Mcp(server:tool)`).
/// Every other tool, a command's (`Bash`, `Shell`) or one that the page does not know, is told by its plain words.
const NAMING_TOOLS: &[&str] = &["Read", "Edit", "Write", "MultiEdit", "NotebookEdit", "Glob", "Grep", "LS", "WebFetch", "WebSearch", "Task", "Skill", "Mcp"];

/// What a rule answers for the call it matches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    Allow,
    Ask,
    Deny,
}

impl Answer {
    /// The word the page puts before a rule of this answer.
    pub fn word(self) -> &'static str {
        match self {
            Answer::Allow => tr!("Allowed"),
            Answer::Ask => tr!("Ask first"),
            Answer::Deny => tr!("Denied"),
        }
    }

    /// The word the scripts read, the same in every language.
    pub fn name(self) -> &'static str {
        match self {
            Answer::Allow => "allow",
            Answer::Ask => "ask",
            Answer::Deny => "deny",
        }
    }
}

/// One rule of the table, as the page lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Permission {
    pub answer: Answer,
    /// The rule in the words that are safe to show (`rule_words`).
    pub rule: String,
    /// Words were left out of `rule`: the file has more than the page says.
    pub reduced: bool,
}

/// The keys of the cards that say whether the agent's commands run inside a sandbox: Claude Code's `sandbox.enabled` and Antigravity's `enableTerminalSandbox`. Codex's `sandbox_mode` is a choice of
/// words and has its own row among the ones the page writes. They are names of the agents' own files, so they stand here and not among the words that the Settings page says.
pub const SANDBOX_KEYS: [&str; 2] = ["sandbox", "enableTerminalSandbox"];

/// The rules of a `permissions` table: the `allow` list, then `ask`, then `deny`, the first `MOST_RULES` of them, and how many more the table has. An entry that is not a text is no rule and is
/// not counted. A table that is not a table has none.
pub fn permissions_of(table: &Value) -> (Vec<Permission>, usize) {
    let mut listed = Vec::new();
    let mut more = 0;
    for (key, answer) in [("allow", Answer::Allow), ("ask", Answer::Ask), ("deny", Answer::Deny)] {
        let Some(rules) = table.get(key).and_then(Value::as_array) else { continue };
        for rule in rules.iter().filter_map(Value::as_str) {
            if listed.len() < MOST_RULES {
                let (rule, reduced) = rule_words(rule);
                listed.push(Permission { answer, rule, reduced });
            } else {
                more += 1;
            }
        }
    }
    (listed, more)
}

/// A rule as the page says it, and whether words were left out of it.
pub fn rule_words(rule: &str) -> (String, bool) {
    let rule = rule.trim();
    let Some((tool, rest)) = rule.split_once('(') else {
        // A bare name: `Bash`, `WebFetch`, `mcp__github__get_issue`.
        return if name_like(rule) { (cut(rule), false) } else { (LEFT_OUT.to_string(), true) };
    };
    let tool = tool.trim();
    if !name_like(tool) {
        return (LEFT_OUT.to_string(), true);
    }
    let Some(specifier) = rest.trim_end().strip_suffix(')') else {
        return (format!("{tool}({LEFT_OUT})"), true);
    };
    if NAMING_TOOLS.contains(&tool) || tool.starts_with("mcp__") {
        // An address may carry a key or a password in its query or in front of the host, and a path never does: those two marks are what is left out.
        return if specifier.contains(['=', '@']) || specifier.chars().any(char::is_control) {
            (format!("{tool}({LEFT_OUT})"), true)
        } else {
            (cut(&format!("{tool}({})", specifier.trim())), false)
        };
    }
    let words: Vec<&str> = specifier.split_whitespace().collect();
    let shown: Vec<&str> = words.iter().copied().take(MOST_WORDS).take_while(|word| plain(word.strip_suffix(":*").unwrap_or(word))).collect();
    if shown.len() == words.len() {
        return (cut(&format!("{tool}({})", shown.join(" "))), false);
    }
    if shown.is_empty() {
        return (format!("{tool}({LEFT_OUT})"), true);
    }
    (cut(&format!("{tool}({} {LEFT_OUT})", shown.join(" "))), true)
}

/// Whether a text is a name: letters, digits and the few marks that a tool's name and an `mcp__server__tool` name are made of, and short.
fn name_like(text: &str) -> bool {
    !text.is_empty() && text.chars().count() <= 64 && text.chars().all(|letter| letter.is_ascii_alphanumeric() || matches!(letter, '_' | '*' | '.' | ':' | '-'))
}

/// Whether a word of a command is plain, so that it cannot be a secret: a lone `*`, or a word of lower case letters, dashes, dots, underscores and slashes with at most two digits, that
/// begins with a letter, a digit, a dot or a slash (after the dashes of a flag) and is short. A token has capitals, more digits, `=`, `:` or `@`, or is long.
fn plain(word: &str) -> bool {
    if word == "*" {
        return true;
    }
    let body = word.trim_start_matches('-');
    let dashes = word.len() - body.len();
    let begins = body.chars().next().is_some_and(|first| first.is_ascii_lowercase() || first.is_ascii_digit() || matches!(first, '.' | '/'));
    dashes <= 2
        && begins
        && body.len() <= LONGEST_WORD
        && body.chars().all(|letter| letter.is_ascii_lowercase() || letter.is_ascii_digit() || matches!(letter, '-' | '_' | '.' | '/'))
        && body.chars().filter(char::is_ascii_digit).count() <= 2
}
