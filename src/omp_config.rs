//! `omp config` as a backend: reading, setting and resetting the settings of an `omp`
//! installation, here or on another computer.
//!
//! `omp config list --json` gives the current values, types (`boolean`, `number`, `enum`,
//! `string`, `array`, `record`), descriptions and `redacted: true` for credentials that hold
//! a secret, while `omp config list` gives the `[tab]` headers and the `a|b|c` choices of
//! every `enum`. `parse` joins the two into a single list of settings.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;

/// The kind of a setting, with the valid values of an `enum` choice.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "choices", rename_all = "snake_case")]
pub enum Kind {
    Bool,
    Number,
    Choice(Vec<String>),
    Text,
    List,
    Record,
}

/// One setting of `omp`, with its tab, kind, value and description.
///
/// A credential that holds a secret has `redacted: true` and `value: None`: its secret is
/// never kept, shown, logged or written back.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Setting {
    pub id: String,
    pub tab: String,
    pub kind: Kind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub redacted: bool,
    pub description: String,
}

/// What `parse` and `list` return: the settings (excluding `internal`) and how many lines
/// of the text output could not be placed.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Parsed {
    pub settings: Vec<Setting>,
    pub skipped: usize,
}

/// What can go wrong when talking to `omp config` or reading what it printed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "message", rename_all = "snake_case")]
pub enum Error {
    Invalid(String),
    Unknown(String),
    Refused(String),
    NoOmp(String),
    Timeout(String),
    Format(String),
    Ssh(String),
    Failed(String),
}

impl Error {
    /// The short machine-readable tag for the CLI and the window.
    pub fn kind(&self) -> &'static str {
        match self {
            Error::Invalid(_) => "invalid",
            Error::Unknown(_) => "unknown",
            Error::Refused(_) => "refused",
            Error::NoOmp(_) => "no_omp",
            Error::Timeout(_) => "timeout",
            Error::Format(_) => "format",
            Error::Ssh(_) => "ssh",
            Error::Failed(_) => "failed",
        }
    }

    /// The human-readable explanation of what went wrong.
    pub fn message(&self) -> &str {
        match self {
            Error::Invalid(text)
            | Error::Unknown(text)
            | Error::Refused(text)
            | Error::NoOmp(text)
            | Error::Timeout(text)
            | Error::Format(text)
            | Error::Ssh(text)
            | Error::Failed(text) => text,
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

impl std::error::Error for Error {}

#[derive(Deserialize)]
struct RawEntry {
    #[serde(default)]
    value: Option<serde_json::Value>,
    #[serde(default)]
    redacted: bool,
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    description: String,
}

/// Strips ANSI CSI escape sequences so a line of `omp config list` parses even if `NO_COLOR=1` was ignored.
fn strip_ansi(line: &str) -> String {
    let bytes = line.as_bytes();
    let mut out = String::with_capacity(line.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == 0x1b && bytes.get(i + 1) == Some(&b'[') {
            i += 2;
            while i < bytes.len() && !(0x40..=0x7e).contains(&bytes[i]) {
                i += 1;
            }
            if i < bytes.len() {
                i += 1;
            }
        } else if let Some(ch) = line[i..].chars().next() {
            out.push(ch);
            i += ch.len_utf8();
        } else {
            break;
        }
    }
    out
}

fn kind_of(json_type: &str, display_type: &str) -> Option<Kind> {
    if json_type == "enum" || display_type.contains('|') {
        let choices: Vec<String> = display_type
            .split('|')
            .map(str::trim)
            .filter(|choice| !choice.is_empty())
            .map(str::to_string)
            .collect();
        if choices.is_empty() {
            return None;
        }
        return Some(Kind::Choice(choices));
    }
    match json_type {
        "boolean" => Some(Kind::Bool),
        "number" => Some(Kind::Number),
        "string" => Some(Kind::Text),
        "array" => Some(Kind::List),
        "record" => Some(Kind::Record),
        _ => match display_type {
            "boolean" => Some(Kind::Bool),
            "number" => Some(Kind::Number),
            "string" => Some(Kind::Text),
            "array" => Some(Kind::List),
            "record" => Some(Kind::Record),
            _ => None,
        },
    }
}

/// Joins `omp config list --json` and `omp config list` into the settings that `/settings` shows.
///
/// The `[internal]` tab is left out, as omp's own `/settings` screen hides it. Lines that do not
/// match `<id> = <value> (<kind>)` or have no entry in the JSON map are counted in `skipped`; if
/// there is no `[tab]` header at all, or more than one setting line in ten cannot be placed,
/// `Error::Format` is returned so the window can offer to open omp's own terminal screen instead.
pub fn parse(list_json: &str, list_text: &str) -> Result<Parsed, Error> {
    let entries: BTreeMap<String, RawEntry> = serde_json::from_str(list_json)
        .map_err(|error| Error::Format(format!("omp config list --json is not valid JSON: {error}")))?;

    let mut current_tab: Option<String> = None;
    let mut saw_tab = false;
    let mut total_lines = 0usize;
    let mut skipped = 0usize;
    let mut settings = Vec::new();

    for raw_line in list_text.lines() {
        let clean = strip_ansi(raw_line);
        let trimmed = clean.trim();
        if trimmed.is_empty() || trimmed == "Settings:" {
            continue;
        }
        if let Some(tab) = trimmed.strip_prefix('[').and_then(|rest| rest.strip_suffix(']'))
            && !tab.is_empty()
            && !tab.contains(char::is_whitespace)
        {
            current_tab = Some(tab.to_string());
            saw_tab = true;
            continue;
        }

        total_lines += 1;
        let Some(tab) = current_tab.as_deref() else {
            skipped += 1;
            continue;
        };
        let Some((id, rhs)) = trimmed.split_once(" = ") else {
            skipped += 1;
            continue;
        };
        let id = id.trim();
        if id.is_empty() || id.contains(char::is_whitespace) || !rhs.ends_with(')') {
            skipped += 1;
            continue;
        };
        let without_close = &rhs[..rhs.len() - 1];
        let Some((val_str, display_type)) = without_close.rsplit_once(" (") else {
            skipped += 1;
            continue;
        };
        let Some(entry) = entries.get(id) else {
            skipped += 1;
            continue;
        };
        let Some(kind) = kind_of(&entry.kind, display_type.trim()) else {
            skipped += 1;
            continue;
        };

        if tab == "internal" {
            continue;
        }

        let redacted = entry.redacted || val_str.trim() == "********";
        let value = if redacted {
            None
        } else {
            entry.value.clone().filter(|val| !val.is_null())
        };
        settings.push(Setting {
            id: id.to_string(),
            tab: tab.to_string(),
            kind,
            value,
            redacted,
            description: entry.description.clone(),
        });
    }

    if !saw_tab || total_lines == 0 {
        return Err(Error::Format(
            "omp config list did not print any [tab] sections; open omp in its own terminal screen".to_string(),
        ));
    }
    if skipped * 10 > total_lines {
        return Err(Error::Format(format!(
            "omp config list had {skipped} unrecognised lines out of {total_lines}; open omp in its own terminal screen"
        )));
    }

    Ok(Parsed { settings, skipped })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// A ~30-setting hand-cut fixture from `.par/ref/omp_config/list_clean.*` covering all ten
    /// visible tabs, every `Kind` (`Bool`, `Number`, `Choice`, `Text`, `List`, `Record`), a
    /// 3-choice enum (`unicode|nerd|ascii`), a redacted credential (`images.urls.credentials`),
    /// an `internal` setting (`compaction.enabled`), and one malformed line.
    const SAMPLE_JSON: &str = r#"{
  "colorBlindMode": { "value": false, "type": "boolean", "description": "Use blue instead of green for diff additions" },
  "symbolPreset": { "value": "unicode", "type": "enum", "description": "Icon and symbol style preset" },
  "theme.dark": { "value": "dark", "type": "string", "description": "Dark mode theme name" },
  "statusLine.preset": { "value": "default", "type": "enum", "description": "Status line layout preset" },
  "statusLine.leftSegments": { "value": ["model", "git"], "type": "array", "description": "Segments on the left side" },
  "statusLine.refreshInterval": { "value": 1000, "type": "number", "description": "Interval in ms for status line refresh" },
  "autoCompact": { "value": true, "type": "boolean", "description": "Automatically compact context when threshold is reached" },
  "compactThreshold": { "value": 0.8, "type": "number", "description": "Context usage threshold fraction" },
  "contextFiles": { "value": [], "type": "array", "description": "Additional context file names to load" },
  "contextPromotion.strategy": { "value": "off", "type": "enum", "description": "Context promotion strategy" },
  "disabledExtensions": { "value": [], "type": "array", "description": "Disabled extension IDs" },
  "fuzzy.enabled": { "value": true, "type": "boolean", "description": "Enable fuzzy file path matching" },
  "gitignore.respect": { "value": true, "type": "boolean", "description": "Respect .gitignore files when searching" },
  "doubleEscapeAction": { "value": "tree", "type": "enum", "description": "Action when pressing Escape twice" },
  "steeringMode": { "value": "one-at-a-time", "type": "enum", "description": "How queued steering messages are delivered" },
  "interruptMode": { "value": "immediate", "type": "enum", "description": "When interrupts are processed" },
  "notifications.Sound": { "value": false, "type": "boolean", "description": "Play a sound when agent finishes" },
  "hindsight.enabled": { "value": false, "type": "boolean", "description": "Enable Hindsight memory integration" },
  "hindsight.apiToken": { "value": "", "type": "string", "description": "Bearer token for Hindsight API authentication" },
  "hindsight.port": { "value": 9077, "type": "number", "description": "Local daemon port for Hindsight" },
  "modelRoles": { "value": {}, "type": "record", "description": "Model role assignments (e.g. default, small, commit)" },
  "modelTags": { "value": { "fast": "haiku" }, "type": "record", "description": "User-defined model tags" },
  "commit.model": { "type": "string", "description": "Model override for commit message generation" },
  "thinking.default": { "value": "medium", "type": "enum", "description": "Default thinking effort level" },
  "providers.webSearch": { "value": "auto", "type": "enum", "description": "Preferred web search provider" },
  "shell.customPath": { "type": "string", "description": "Custom shell executable path" },
  "shell.timeout": { "value": 120, "type": "number", "description": "Default shell command timeout in seconds" },
  "todo.enabled": { "value": true, "type": "boolean", "description": "Enable task list tracking" },
  "edit.mode": { "value": "replace", "type": "enum", "description": "Default file editing mode" },
  "images.autoResize": { "value": true, "type": "boolean", "description": "Resize large images automatically" },
  "images.urls.credentials": { "redacted": true, "type": "string", "description": "Basic auth credentials (user:password) for fetching images from URLs" },
  "compaction.enabled": { "value": true, "type": "boolean", "description": "Internal compaction toggle" }
}"#;

    const SAMPLE_TEXT: &str = "\
Settings:

[appearance]
  colorBlindMode = false (boolean)
  symbolPreset = unicode (unicode|nerd|ascii)
  theme.dark = dark (string)
  statusLine.preset = default (default|minimal|compact|full|nerd|ascii|custom)
  statusLine.leftSegments = [\"model\",\"git\"] (array)
  statusLine.refreshInterval = 1000 (number)

[context]
  autoCompact = true (boolean)
  compactThreshold = 0.8 (number)
  contextFiles = [] (array)
  contextPromotion.strategy = off (off|aggressive)

[files]
  disabledExtensions = [] (array)
  fuzzy.enabled = true (boolean)
  gitignore.respect = true (boolean)

[interaction]
  doubleEscapeAction = tree (branch|tree|none)
  steeringMode = one-at-a-time (all|one-at-a-time)
  interruptMode = immediate (immediate|wait)
  notifications.Sound = false (boolean)
  this line is broken and has no setting format at all

[memory]
  hindsight.enabled = false (boolean)
  hindsight.apiToken =  (string)
  hindsight.port = 9077 (number)

[model]
  modelRoles = {} (record)
  modelTags = {\"fast\":\"haiku\"} (record)
  commit.model = undefined (string)
  thinking.default = medium (off|minimal|low|medium|high|xhigh)

[providers]
  providers.webSearch = auto (auto|exa|perplexity|tavily|brave|jina|kimi|ddg)

[shell]
  shell.customPath = undefined (string)
  shell.timeout = 120 (number)

[tasks]
  todo.enabled = true (boolean)

[tools]
  edit.mode = replace (replace|patch|hashline)
  images.autoResize = true (boolean)
  images.urls.credentials = ******** (string)

[internal]
  compaction.enabled = true (boolean)
";

    #[test]
    fn parse_joins_json_and_text_across_all_kinds_and_skips_internal_and_one_broken_line() {
        let parsed = parse(SAMPLE_JSON, SAMPLE_TEXT).expect("sample should parse");
        assert_eq!(parsed.skipped, 1, "one broken line should be counted in skipped");
        assert_eq!(parsed.settings.len(), 31, "31 visible settings, internal left out");
        assert!(
            parsed.settings.iter().all(|s| s.tab != "internal" && s.id != "compaction.enabled"),
            "internal settings must be excluded"
        );

        let by_id = |id: &str| -> &Setting {
            parsed.settings.iter().find(|s| s.id == id).unwrap_or_else(|| panic!("missing {id}"))
        };

        // Bool
        let auto = by_id("autoCompact");
        assert_eq!(auto.tab, "context");
        assert_eq!(auto.kind, Kind::Bool);
        assert_eq!(auto.value, Some(json!(true)));
        assert!(!auto.redacted);
        assert_eq!(auto.description, "Automatically compact context when threshold is reached");

        // Number
        let threshold = by_id("compactThreshold");
        assert_eq!(threshold.tab, "context");
        assert_eq!(threshold.kind, Kind::Number);
        assert_eq!(threshold.value, Some(json!(0.8)));

        // 3-choice enum
        let preset = by_id("symbolPreset");
        assert_eq!(preset.tab, "appearance");
        assert_eq!(
            preset.kind,
            Kind::Choice(vec!["unicode".into(), "nerd".into(), "ascii".into()])
        );
        assert_eq!(preset.value, Some(json!("unicode")));

        // Text (set and unset)
        let dark = by_id("theme.dark");
        assert_eq!(dark.kind, Kind::Text);
        assert_eq!(dark.value, Some(json!("dark")));
        let commit_model = by_id("commit.model");
        assert_eq!(commit_model.tab, "model");
        assert_eq!(commit_model.kind, Kind::Text);
        assert_eq!(commit_model.value, None);

        // List
        let left = by_id("statusLine.leftSegments");
        assert_eq!(left.kind, Kind::List);
        assert_eq!(left.value, Some(json!(["model", "git"])));

        // Record
        let tags = by_id("modelTags");
        assert_eq!(tags.kind, Kind::Record);
        assert_eq!(tags.value, Some(json!({ "fast": "haiku" })));

        // Redacted credential vs unset credential
        let cred = by_id("images.urls.credentials");
        assert_eq!(cred.tab, "tools");
        assert_eq!(cred.kind, Kind::Text);
        assert!(cred.redacted);
        assert_eq!(cred.value, None);

        let unset_cred = by_id("hindsight.apiToken");
        assert!(!unset_cred.redacted);
        assert_eq!(unset_cred.value, Some(json!("")));
    }

    #[test]
    fn parse_rejects_text_without_tabs_or_with_more_than_a_tenth_unplaceable() {
        let no_tabs = "Settings:\n  colorBlindMode = false (boolean)\n";
        let err = parse(SAMPLE_JSON, no_tabs).unwrap_err();
        assert_eq!(err.kind(), "format");

        let too_many_bad = "\
Settings:

[appearance]
  colorBlindMode = false (boolean)
  symbolPreset = unicode (unicode|nerd|ascii)
  broken line one
  broken line two
";
        let err = parse(SAMPLE_JSON, too_many_bad).unwrap_err();
        assert_eq!(err.kind(), "format");
    }
}
