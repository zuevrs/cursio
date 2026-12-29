//! The rules of an agent's own permissions as a list for its page: each rule of `permissions.allow` and `permissions.deny` of Cursor Agent's `cli-config.json`, one row, with the kind
//! that the rule itself says before its brackets (`Shell(ls)` is a `Shell` rule, `Read(src/**)` a `Read` one, `Write(...)`, `Mcp(...)`: as the file says it, whatever the agent writes
//! one day) and the press `Remove` that takes THAT rule out of THAT list (`write::forget_rule`). A rule that the person typed and one that the agent wrote when it was told `always
//! allow` are the same line in the same file, and look the same here.
//!
//! This reads and never writes. It reads the two lists and nothing else of the file: the identity that the agent keeps in the same file (`authInfo`), a model, a token under another
//! name are never taken out of the text, and a rule is never put into a name that a script or a log knows a row by. A file that is
//! not there, or that cannot be read, has no list; a file that is JSON in a way the editor does not touch (a name that stands twice, a comment, a list that is not one) says why and offers no `Remove`.
//!
//! A rule is told in the words that are safe to show and never as the file spells it (`permissions::rule_words`, the third rule of `agent_sheet`): a command may carry a secret, so its words end at
//! the first one that is not plain and a `…` stands for the rest, and a value that is no text is told as `…`. The rule that a press takes out is the whole text, kept beside what is shown and
//! never drawn, never put into a name and never said to a script.

use super::{FileFact, FileState, json, permissions, read_text};
use crate::vendors::VendorId;
use crate::vendors::settings_sheet::{FileFormat, KeyKind};

/// The agents whose own rules the page takes out of their file by a press, one rule at a time: the agent has the key `permissions` on its card (`PermissionRules`), the file is JSON that
/// is not read with comments in it, and its two lists are the ones that this reads and `write::forget_rule` takes a rule out of.
pub const TAKES_OUT: &[VendorId] = &[VendorId::Cursor];

/// The most rules that a page lists: a list that has more says how many it leaves out, and the file is where the rest are.
pub const MOST_RULES: usize = 40;

/// Whether the page takes rules out of this agent's file (the card says what is there, `TAKES_OUT` says that Cursio changes it).
pub fn takes_out(vendor: VendorId) -> bool {
    let Some(sheet) = vendor.spec().settings_sheet else { return false };
    let Some(file) = sheet.file else { return false };
    TAKES_OUT.contains(&vendor)
        && file.format == FileFormat::Json
        && sheet.keys.iter().any(|key| matches!(key.kind, KeyKind::PermissionRules) && key.paths.iter().any(|path| path.len() == 1 && path[0] == "permissions"))
}

/// One of the two lists of rules.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuleList {
    Allow,
    Deny,
}

impl RuleList {
    pub const BOTH: [RuleList; 2] = [RuleList::Allow, RuleList::Deny];

    /// The name of the list in the file: `permissions.allow`, `permissions.deny`.
    pub fn key(self) -> &'static str {
        match self {
            RuleList::Allow => "allow",
            RuleList::Deny => "deny",
        }
    }

    /// What the page calls the list.
    pub fn caption(self) -> &'static str {
        match self {
            RuleList::Allow => tr!("Allowed"),
            RuleList::Deny => tr!("Denied"),
        }
    }
}

/// One rule of a list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rule {
    pub list: RuleList,
    /// The rule as the file has it, whole: what `Remove` names. For a value that is no string (a number, an object, a list) it is that value as compact JSON, and it is shown and never removed.
    pub text: String,
    /// What the rule says before its brackets (`Shell`, `Read`, `Write`, `Mcp`); none for a rule that has no such shape, which is shown as its text.
    pub kind: Option<String>,
    /// What a line of the page says of the rule: the part in the brackets where it has a kind, else the whole of it, in the words that are safe to show (`permissions::rule_words`); a long one is cut.
    pub shown: String,
    /// Words were left out of `shown`: the file has more than the page says.
    pub reduced: bool,
    /// Whether the page offers `Remove`: a string is a rule that is taken out by what it says, and nothing else is.
    pub removable: bool,
}

/// What a page has to say of the rules of an agent's file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Listed {
    /// No list: not an agent whose rules the page takes out, no file, a file that cannot be read (the line of the file says why) or a file with no `permissions` in it.
    Nothing,
    /// The rules of both lists, the allowed first, each in the order of the file; `more` are left out for there are more than `MOST_RULES`.
    Rules { rules: Vec<Rule>, more: usize },
    /// The file reads and the rules are not listed, because it is not what the editor takes a rule out of: why, in a sentence that has nothing of the file in it.
    Unlisted(&'static str),
}

impl Listed {
    /// The rules that are listed, none for what is not. Only the tests ask for the list as a slice; the page matches the enum.
    #[cfg(any(test, test_support))]
    pub fn rules(&self) -> &[Rule] {
        match self {
            Listed::Rules { rules, .. } => rules,
            _ => &[],
        }
    }
}

/// What the page says for the file of `vendor`, read now. It only reads.
pub fn read(vendor: VendorId, file: Option<&FileFact>) -> Listed {
    let Some(file) = file.filter(|_| takes_out(vendor)) else { return Listed::Nothing };
    if !matches!(file.state, FileState::Found { .. }) {
        return Listed::Nothing;
    }
    match read_text(&file.path) {
        Ok(text) => list_of(&text),
        Err(_) => Listed::Nothing,
    }
}

/// The two lists of the text of a file.
pub(super) fn list_of(text: &str) -> Listed {
    // A byte order mark is not JSON; an empty file is an object with nothing in it (the reader and the writer read both so).
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let text = if text.trim().is_empty() { "{}" } else { text };
    let mut rules = Vec::new();
    for list in RuleList::BOTH {
        match json::elements(text, &["permissions", list.key()]) {
            Ok(Some(elements)) => rules.extend(elements.into_iter().map(|element| rule_of(list, element))),
            Ok(None) => {}
            Err(json::Fault::Twice) => return Listed::Unlisted(tr!("A name stands twice in the file, so the rules are not listed. Edit them in the file.")),
            Err(json::Fault::NotOneValue) => return Listed::Unlisted(tr!("The rules in the file are not a list of words, so they are not listed. Edit them in the file.")),
            Err(_) => return Listed::Unlisted(tr!("The file is not valid JSON, so the rules are not listed. Mend it in the file.")),
        }
    }
    if rules.is_empty() {
        return Listed::Nothing;
    }
    let more = rules.len().saturating_sub(MOST_RULES);
    rules.truncate(MOST_RULES);
    Listed::Rules { rules, more }
}

fn rule_of(list: RuleList, element: json::Element) -> Rule {
    let split = if element.is_string { kind_of(&element.text) } else { None };
    // What the page says is the rule in the words that are safe to show; a value that is no text cannot be taken apart and is told as the mark alone.
    let (words, reduced) = if element.is_string { permissions::rule_words(&element.text) } else { (permissions::LEFT_OUT.to_string(), true) };
    let inner = split.and_then(|(kind, _)| words.strip_prefix(kind)).and_then(|rest| rest.strip_prefix('(')).map(|rest| rest.strip_suffix(')').unwrap_or(rest));
    let shown = inner.map_or(words.as_str(), str::trim).to_string();
    let kind = split.map(|(kind, _)| kind.to_string());
    Rule { list, kind, shown, reduced, removable: element.is_string, text: element.text }
}

/// The kind and the part in the brackets of a rule that is shaped `Kind(...)`: a word of letters (and `-` or `_`) that begins with a letter, then the brackets that end the rule.
fn kind_of(text: &str) -> Option<(&str, &str)> {
    let (kind, rest) = text.split_at(text.find('(')?);
    let inner = rest.strip_prefix('(')?.strip_suffix(')')?;
    let word = kind.chars().next().is_some_and(|first| first.is_ascii_alphabetic()) && kind.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_');
    word.then_some((kind, inner))
}
