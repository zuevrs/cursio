//! What the chat composer footer shows of an agent's session settings, and the pure
//! rules that reconcile ACP `configOptions` with legacy `modes` and `models`.

#![allow(dead_code)]

use crate::chat;

/// Maximum character count on a footer setting chip before truncation with an ellipsis.
pub const CHIP_WORDS: usize = 22;

/// Plain-language replacement for omp's internal `"Standard ACP headless mode"` description
/// on the `"default"` mode (`@oh-my-pi/pi-coding-agent/src/modes/acp/acp-agent.ts:1830,1846-1868`,
/// where `"default"` disables read-only plan mode and leaves normal editing and tool execution on).
pub const OMP_DEFAULT_MODE_NOTE: &str = "Full tool access to edit files and run commands";

#[derive(Clone, Debug, PartialEq)]
pub struct Footer {
    pub model: Option<ModelControl>,
    pub mode: Option<ModeControl>,
    pub others: Vec<chat::Setting>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModelControl {
    pub id: String,
    pub chip: String,
    pub level: Option<String>,
    pub mark: String,
    pub searchable: bool,
    pub rows: Vec<ModelRow>,
    pub levels_id: Option<String>,
    pub levels_title: String,
    pub levels: Vec<LevelRow>,
    pub levels_note: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModelRow {
    pub value: String,
    pub title: String,
    pub tip: Option<String>,
    pub thinks: bool,
    pub group: String,
    pub current: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LevelRow {
    pub value: String,
    pub label: String,
    pub tip: Option<String>,
    pub current: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModeControl {
    pub id: String,
    pub chip: String,
    pub rows: Vec<ModeRow>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModeRow {
    pub value: String,
    pub title: String,
    pub note: String,
    pub current: bool,
}

/// A value that is cut where it is long, with an ellipsis, for a chip.
pub fn short(value: &str, most: usize) -> String {
    if value.chars().count() > most {
        let mut cut: String = value.chars().take(most.saturating_sub(1)).collect();
        cut.push('\u{2026}');
        cut
    } else {
        value.to_string()
    }
}

/// The label on the model chip: strips a trailing parenthetical qualifier like `" (auto, off-peak)"` when the full label is long
/// (the menu shows the full qualifier on its row), then caps at `CHIP_WORDS` characters so the composer bar fits on one line.
pub fn model_chip_label(name: &str) -> String {
    let trimmed = if name.chars().count() > CHIP_WORDS && name.ends_with(')') {
        match name.find(" (") {
            Some(idx) if name[..idx].chars().count() >= 4 => name[..idx].trim_end(),
            _ => name,
        }
    } else {
        name
    };
    short(trimmed, CHIP_WORDS)
}

fn has_known_logo(kind: &str) -> bool {
    #[cfg(feature = "gui")]
    {
        crate::mark::auto_logo(kind).is_some()
    }
    #[cfg(not(feature = "gui"))]
    {
        const INSIDE: [&str; 9] = ["claude", "codex", "gemini", "opencode", "openhands", "deepseek", "copilot", "cursor", "mistral"];
        const WORD: [&str; 13] = ["grok", "qwen", "kimi", "goose", "cline", "devin", "junie", "trae", "amp", "vibe", "dsh", "pi", "omp"];
        let name = kind.trim().to_lowercase();
        name.chars().filter(|ch| ch.is_alphanumeric()).collect::<String>().contains("ohmypi")
            || INSIDE.iter().any(|word| name.contains(word))
            || WORD.iter().any(|short| name.split(|ch: char| !ch.is_alphanumeric()).any(|word| word == *short))
    }
}

fn strip_level_prefix(text: &str) -> &str {
    let trimmed = text.trim();
    for prefix in ["thinking:", "effort:"] {
        if trimmed.len() >= prefix.len() && trimmed[..prefix.len()].eq_ignore_ascii_case(prefix) {
            return trimmed[prefix.len()..].trim();
        }
    }
    trimmed
}

fn capitalize_first(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        None => String::new(),
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
    }
}

fn chip_level_of(effort: &chat::Setting) -> Option<String> {
    let val = effort.current.trim();
    let clean = strip_level_prefix(effort.current_name());
    if matches!(val.to_ascii_lowercase().as_str(), "" | "default" | "auto" | "provider default")
        || matches!(clean.to_ascii_lowercase().as_str(), "" | "default" | "auto" | "provider default")
    {
        return None;
    }
    if matches!(val.to_ascii_lowercase().as_str(), "off" | "false")
        || matches!(clean.to_ascii_lowercase().as_str(), "off" | "false")
    {
        return Some("Thinking off".to_string());
    }
    let is_boolean = effort.choices.len() == 2
        && effort
            .choices
            .iter()
            .all(|c| matches!(c.value.to_ascii_lowercase().as_str(), "true" | "false"));
    if is_boolean && (val.eq_ignore_ascii_case("true") || clean.eq_ignore_ascii_case("on")) {
        return Some("Thinking on".to_string());
    }
    if !clean.contains(char::is_whitespace) {
        Some(clean.to_ascii_lowercase())
    } else {
        Some(clean.to_string())
    }
}

fn model_thinks(choice: &chat::Choose, is_current: bool, has_multi_levels: bool) -> bool {
    if is_current && has_multi_levels {
        return true;
    }
    let lower = format!("{} {}", choice.name.to_ascii_lowercase(), choice.value.to_ascii_lowercase());
    ["thinking", "reasoner", "r1", "o1", "o3", "o4", "qwq"]
        .iter()
        .any(|kw| lower.contains(kw))
}

/// Builds the pure model of the composer footer controls from the agent's name (`who`) and session `settings`.
pub fn footer(who: &str, settings: &[chat::Setting]) -> Footer {
    let at_of = |cat: &str| settings.iter().position(|s| s.category == cat || s.id == cat);
    let (mode_at, model_at, effort_at) = (at_of("mode"), at_of("model"), at_of("thought_level"));

    let effort_setting = effort_at.map(|at| &settings[at]);
    let has_multi_levels = effort_setting.is_some_and(|e| e.choices.len() > 2);

    let (level, levels_id, levels_title, levels, levels_note) = match effort_setting {
        Some(effort) => {
            let levels: Vec<LevelRow> = effort
                .choices
                .iter()
                .map(|choice| LevelRow {
                    value: choice.value.clone(),
                    label: capitalize_first(strip_level_prefix(&choice.name)),
                    tip: (!choice.note.is_empty()).then(|| choice.note.clone()),
                    current: choice.value == effort.current,
                })
                .collect();
            let levels_note = (who.eq_ignore_ascii_case("omp") && levels.len() == 2)
                .then(|| "This model is marked non-reasoning in omp's catalogue".to_string());
            let title = if effort.name.trim().is_empty() {
                "Thinking".to_string()
            } else {
                effort.name.clone()
            };
            (chip_level_of(effort), Some(effort.id.clone()), title, levels, levels_note)
        }
        None => (None, None, "Thinking".to_string(), Vec::new(), None),
    };

    let model = if let Some(at) = model_at {
        let setting = &settings[at];
        let mark = [setting.current_name(), setting.current.as_str()]
            .into_iter()
            .find(|words| has_known_logo(words))
            .unwrap_or(who)
            .to_string();
        let rows: Vec<ModelRow> = setting
            .choices
            .iter()
            .map(|choice| {
                let is_current = choice.value == setting.current;
                let tip = (!choice.note.is_empty() && choice.note != choice.name && choice.note != choice.value)
                    .then(|| choice.note.clone());
                ModelRow {
                    value: choice.value.clone(),
                    title: choice.name.clone(),
                    tip,
                    thinks: model_thinks(choice, is_current, has_multi_levels),
                    group: choice.group.clone(),
                    current: is_current,
                }
            })
            .collect();
        let searchable = rows.len() > 8;
        Some(ModelControl {
            id: setting.id.clone(),
            chip: model_chip_label(setting.current_name()),
            level,
            mark,
            searchable,
            rows,
            levels_id,
            levels_title,
            levels,
            levels_note,
        })
    } else if !who.is_empty() {
        Some(ModelControl {
            id: String::new(),
            chip: model_chip_label(who),
            level,
            mark: who.to_string(),
            searchable: false,
            rows: Vec::new(),
            levels_id,
            levels_title,
            levels,
            levels_note,
        })
    } else {
        None
    };

    let mode = mode_at.map(|at| {
        let setting = &settings[at];
        let rows = setting
            .choices
            .iter()
            .map(|choice| {
                let note = if choice.note == "Standard ACP headless mode" {
                    OMP_DEFAULT_MODE_NOTE.to_string()
                } else if choice.note == choice.name {
                    String::new()
                } else {
                    choice.note.clone()
                };
                ModeRow {
                    value: choice.value.clone(),
                    title: choice.name.clone(),
                    note,
                    current: choice.value == setting.current,
                }
            })
            .collect();
        ModeControl {
            id: setting.id.clone(),
            chip: short(setting.current_name(), CHIP_WORDS),
            rows,
        }
    });

    let others = settings
        .iter()
        .enumerate()
        .filter(|(at, s)| {
            Some(*at) != mode_at
                && Some(*at) != model_at
                && Some(*at) != effort_at
                && !matches!(s.category.as_str(), "mode" | "model" | "thought_level")
                && !matches!(s.id.as_str(), "mode" | "model" | "thought_level")
        })
        .map(|(_, s)| s.clone())
        .collect();

    Footer { model, mode, others }
}

/// Whether a legacy `modes` list merely repeats the values of the agent's own `thought_level`
/// option (`pi-acp 0.0.25` `dist/index.js:2735-2791` puts thinking levels in `modes` while also
/// advertising `thought_level` in `configOptions`).
pub fn modes_repeat_thinking(modes: &[chat::Choose], thinking: Option<&chat::Setting>) -> bool {
    let Some(thinking) = thinking else {
        return false;
    };
    !modes.is_empty()
        && !thinking.choices.is_empty()
        && modes.iter().all(|mode| {
            thinking
                .choices
                .iter()
                .any(|choice| choice.value.eq_ignore_ascii_case(&mode.value))
        })
}

#[cfg(test)]
pub(crate) mod fixtures {
    use crate::chat;
    use serde_json::{Value, json};

    /// Runs `Engine::learn_settings` on a `session/new` or `session/load` result payload.
    pub(crate) fn learned(said: &Value) -> Vec<chat::Setting> {
        crate::acp::learned_settings(said)
    }

    /// `omp acp` (`acp-agent.ts:1739-1796,1829-1840`) when `session.model.reasoning` is `false`:
    /// `#buildThinkingOptions` returns only `Off` and `Auto`, and each model's `description` echoes `provider/id`.
    pub(crate) fn omp_non_reasoning() -> Value {
        json!({
            "sessionId": "omp-s1",
            "configOptions": [
                {
                    "id": "mode",
                    "name": "Mode",
                    "category": "mode",
                    "type": "select",
                    "currentValue": "default",
                    "options": [
                        {"value": "default", "name": "Default", "description": "Standard ACP headless mode"},
                        {"value": "plan", "name": "Plan", "description": "Read-only planning mode that drafts a plan to a markdown file before any code changes"}
                    ]
                },
                {
                    "id": "model",
                    "name": "Model",
                    "category": "model",
                    "type": "select",
                    "currentValue": "llm-router/deepseek",
                    "options": [
                        {"value": "llm-router/deepseek", "name": "DeepSeek-V4.1-Flash (auto, off-peak)", "description": "llm-router/deepseek"},
                        {"value": "llm-router/glm-5.3-flashx", "name": "GLM-5.3-FlashX (llm-router)", "description": "llm-router/glm-5.3-flashx"},
                        {"value": "anthropic/claude-sonnet-4-5", "name": "Claude Sonnet 4.5", "description": "anthropic/claude-sonnet-4-5"}
                    ]
                },
                {
                    "id": "thinking",
                    "name": "Thinking",
                    "category": "thought_level",
                    "type": "select",
                    "currentValue": "off",
                    "options": [
                        {"value": "off", "name": "Off"},
                        {"value": "auto", "name": "Auto", "description": "Auto-detect per prompt"}
                    ]
                }
            ],
            "modes": {
                "currentModeId": "default",
                "availableModes": [
                    {"id": "default", "name": "Default", "description": "Standard ACP headless mode"},
                    {"id": "plan", "name": "Plan", "description": "Read-only planning mode that drafts a plan to a markdown file before any code changes"}
                ]
            }
        })
    }

    /// `omp acp` (`acp-agent.ts:1739-1796`) when `session.model.reasoning` is `true`:
    /// `#buildThinkingOptions` appends `session.getAvailableThinkingLevels()`.
    pub(crate) fn omp_reasoning() -> Value {
        json!({
            "sessionId": "omp-s2",
            "configOptions": [
                {
                    "id": "mode",
                    "name": "Mode",
                    "category": "mode",
                    "type": "select",
                    "currentValue": "default",
                    "options": [
                        {"value": "default", "name": "Default", "description": "Standard ACP headless mode"},
                        {"value": "plan", "name": "Plan", "description": "Read-only planning mode that drafts a plan to a markdown file before any code changes"}
                    ]
                },
                {
                    "id": "model",
                    "name": "Model",
                    "category": "model",
                    "type": "select",
                    "currentValue": "llm-router/glm-5.3-flashx",
                    "options": [
                        {"value": "llm-router/deepseek", "name": "DeepSeek-V4.1-Flash (auto, off-peak)", "description": "llm-router/deepseek"},
                        {"value": "llm-router/glm-5.3-flashx", "name": "GLM-5.3-FlashX (llm-router)", "description": "llm-router/glm-5.3-flashx"},
                        {"value": "anthropic/claude-sonnet-4-5", "name": "Claude Sonnet 4.5", "description": "anthropic/claude-sonnet-4-5"}
                    ]
                },
                {
                    "id": "thinking",
                    "name": "Thinking",
                    "category": "thought_level",
                    "type": "select",
                    "currentValue": "high",
                    "options": [
                        {"value": "off", "name": "Off"},
                        {"value": "auto", "name": "Auto", "description": "Auto-detect per prompt"},
                        {"value": "minimal", "name": "minimal"},
                        {"value": "low", "name": "low"},
                        {"value": "medium", "name": "medium"},
                        {"value": "high", "name": "high"}
                    ]
                }
            ],
            "modes": {
                "currentModeId": "default",
                "availableModes": [
                    {"id": "default", "name": "Default", "description": "Standard ACP headless mode"},
                    {"id": "plan", "name": "Plan", "description": "Read-only planning mode that drafts a plan to a markdown file before any code changes"}
                ]
            }
        })
    }

    /// `@agentclientprotocol/claude-agent-acp` (`Claude Code`): human descriptions on models and modes, plus `effort` (`thought_level`).
    pub(crate) fn claude_code() -> Value {
        json!({
            "sessionId": "claude-s1",
            "configOptions": [
                {
                    "id": "mode",
                    "name": "Mode",
                    "category": "mode",
                    "type": "select",
                    "currentValue": "default",
                    "options": [
                        {"value": "default", "name": "Default", "description": "Standard behavior, prompts for dangerous operations"},
                        {"value": "acceptEdits", "name": "Accept Edits", "description": "Auto-accept file edit operations"},
                        {"value": "plan", "name": "Plan Mode", "description": "Planning mode, no actual tool execution"},
                        {"value": "dontAsk", "name": "Don't Ask", "description": "Don't prompt for permissions, deny if not pre-approved"},
                        {"value": "bypassPermissions", "name": "Bypass Permissions", "description": "Bypass all permission checks"}
                    ]
                },
                {
                    "id": "model",
                    "name": "Model",
                    "category": "model",
                    "type": "select",
                    "currentValue": "default",
                    "options": [
                        {"value": "default", "name": "Default (recommended)", "description": "Use the default model (currently Sonnet 4.5)"},
                        {"value": "opus", "name": "Opus", "description": "Claude Opus 4.5 for complex tasks"},
                        {"value": "haiku", "name": "Haiku", "description": "Claude Haiku 4.5 for quick responses"}
                    ]
                },
                {
                    "id": "effort",
                    "name": "Effort",
                    "category": "thought_level",
                    "type": "select",
                    "currentValue": "default",
                    "options": [
                        {"value": "default", "name": "Default"},
                        {"value": "low", "name": "Low"},
                        {"value": "medium", "name": "Medium"},
                        {"value": "high", "name": "High"},
                        {"value": "max", "name": "Max"}
                    ]
                }
            ]
        })
    }

    /// `@agentclientprotocol/codex-acp` (`Codex`): `Approval Preset` mode, human descriptions on models and `reasoning_effort`.
    pub(crate) fn codex() -> Value {
        json!({
            "sessionId": "codex-s1",
            "configOptions": [
                {
                    "id": "mode",
                    "name": "Approval Preset",
                    "category": "mode",
                    "type": "select",
                    "currentValue": "auto",
                    "options": [
                        {"value": "read-only", "name": "Read Only", "description": "Codex can read files, but asks before edits or commands"},
                        {"value": "auto", "name": "Default", "description": "Codex can read and edit files and run commands in the workspace"},
                        {"value": "full-access", "name": "Full Access", "description": "Codex can edit files and run commands without asking"}
                    ]
                },
                {
                    "id": "model",
                    "name": "Model",
                    "category": "model",
                    "type": "select",
                    "currentValue": "gpt-5.4",
                    "options": [
                        {"value": "gpt-5.4", "name": "gpt-5.4", "description": "Latest frontier agentic coding model"},
                        {"value": "gpt-5.4-mini", "name": "gpt-5.4-mini", "description": "Faster frontier coding model"},
                        {"value": "o3", "name": "o3", "description": "Reasoning model for complex tasks"}
                    ]
                },
                {
                    "id": "reasoning_effort",
                    "name": "Reasoning Effort",
                    "category": "thought_level",
                    "type": "select",
                    "currentValue": "medium",
                    "options": [
                        {"value": "low", "name": "Low", "description": "Fast responses with lighter reasoning"},
                        {"value": "medium", "name": "Medium", "description": "Balances speed and reasoning depth for everyday tasks"},
                        {"value": "high", "name": "High", "description": "Greater reasoning depth for complex problems"},
                        {"value": "xhigh", "name": "Extra High", "description": "Maximum reasoning depth for the hardest problems"}
                    ]
                }
            ]
        })
    }

    /// `cursor-agent acp` (`3990.index.js`) with parameterized select `effort`.
    pub(crate) fn cursor_select() -> Value {
        json!({
            "sessionId": "cursor-s1",
            "configOptions": [
                {
                    "id": "mode",
                    "name": "Mode",
                    "description": "Controls how the agent executes tasks",
                    "category": "mode",
                    "type": "select",
                    "currentValue": "agent",
                    "options": [
                        {"value": "agent", "name": "Agent", "description": "Full agent capabilities with tool access"},
                        {"value": "plan", "name": "Plan", "description": "Read-only mode for planning and designing before implementation"},
                        {"value": "ask", "name": "Ask", "description": "Q&A mode - no edits or command execution"}
                    ]
                },
                {
                    "id": "model",
                    "name": "Model",
                    "description": "Controls which model is used for responses",
                    "category": "model",
                    "type": "select",
                    "currentValue": "claude-4.5-sonnet",
                    "options": [
                        {"value": "claude-4.5-sonnet", "name": "Claude 4.5 Sonnet"},
                        {"value": "gpt-5.2", "name": "GPT-5.2"}
                    ]
                },
                {
                    "id": "effort",
                    "name": "Effort",
                    "category": "thought_level",
                    "type": "select",
                    "currentValue": "high",
                    "options": [
                        {"value": "low", "name": "Low"},
                        {"value": "medium", "name": "Medium"},
                        {"value": "high", "name": "High"}
                    ]
                }
            ],
            "modes": {
                "currentModeId": "agent",
                "availableModes": [
                    {"id": "agent", "name": "Agent", "description": "Full agent capabilities with tool access"},
                    {"id": "plan", "name": "Plan", "description": "Read-only mode for planning and designing before implementation"},
                    {"id": "ask", "name": "Ask", "description": "Q&A mode - no edits or command execution"}
                ]
            }
        })
    }

    /// `cursor-agent acp` (`3990.index.js`) with boolean `thinking` (`category: "thought_level"`) and boolean `fast_mode`.
    pub(crate) fn cursor_boolean() -> Value {
        json!({
            "sessionId": "cursor-s2",
            "configOptions": [
                {
                    "id": "mode",
                    "name": "Mode",
                    "category": "mode",
                    "type": "select",
                    "currentValue": "agent",
                    "options": [
                        {"value": "agent", "name": "Agent", "description": "Full agent capabilities with tool access"},
                        {"value": "plan", "name": "Plan", "description": "Read-only mode for planning and designing before implementation"},
                        {"value": "ask", "name": "Ask", "description": "Q&A mode - no edits or command execution"}
                    ]
                },
                {
                    "id": "model",
                    "name": "Model",
                    "category": "model",
                    "type": "select",
                    "currentValue": "claude-4.5-sonnet",
                    "options": [
                        {"value": "claude-4.5-sonnet", "name": "Claude 4.5 Sonnet"},
                        {"value": "gpt-5.2", "name": "GPT-5.2"}
                    ]
                },
                {
                    "id": "thinking",
                    "name": "Thinking",
                    "category": "thought_level",
                    "type": "boolean",
                    "currentValue": true
                },
                {
                    "id": "fast_mode",
                    "name": "Fast Mode",
                    "type": "boolean",
                    "currentValue": false
                }
            ]
        })
    }

    /// `opencode acp`: `Session Mode` (`build` / `plan`), `Model`, and `Thinking` (`effort` with `Default`).
    pub(crate) fn opencode() -> Value {
        json!({
            "sessionId": "opencode-s1",
            "configOptions": [
                {
                    "id": "mode",
                    "name": "Session Mode",
                    "category": "mode",
                    "type": "select",
                    "currentValue": "build",
                    "options": [
                        {"value": "build", "name": "build", "description": "Default agent with all tools enabled"},
                        {"value": "plan", "name": "plan", "description": "Plan mode with edit tools disabled"}
                    ]
                },
                {
                    "id": "model",
                    "name": "Model",
                    "category": "model",
                    "type": "select",
                    "currentValue": "anthropic/claude-sonnet-4-5",
                    "options": [
                        {"value": "anthropic/claude-sonnet-4-5", "name": "Claude Sonnet 4.5"},
                        {"value": "openai/gpt-5.2", "name": "GPT-5.2"}
                    ]
                },
                {
                    "id": "effort",
                    "name": "Thinking",
                    "category": "thought_level",
                    "type": "select",
                    "currentValue": "default",
                    "options": [
                        {"value": "default", "name": "Default"},
                        {"value": "high", "name": "High"},
                        {"value": "max", "name": "Max"}
                    ]
                }
            ]
        })
    }

    /// `pi-acp 0.0.25` (`dist/index.js:2735-2791`): `configOptions` has only `model` and `thought_level`,
    /// while legacy `modes` repeats the thinking levels (`off`, `minimal`, `low`, `medium`, `high`, `xhigh`).
    pub(crate) fn pi() -> Value {
        json!({
            "sessionId": "pi-s1",
            "configOptions": [
                {
                    "type": "select",
                    "id": "model",
                    "category": "model",
                    "name": "Model",
                    "description": "Select the model for this session",
                    "currentValue": "anthropic/claude-sonnet-4-5",
                    "options": [
                        {"value": "anthropic/claude-sonnet-4-5", "name": "Claude Sonnet 4.5", "description": null}
                    ]
                },
                {
                    "type": "select",
                    "id": "thought_level",
                    "category": "thought_level",
                    "name": "Thinking",
                    "description": "Set the reasoning effort for this session",
                    "currentValue": "medium",
                    "options": [
                        {"value": "off", "name": "Thinking: off", "description": null},
                        {"value": "minimal", "name": "Thinking: minimal", "description": null},
                        {"value": "low", "name": "Thinking: low", "description": null},
                        {"value": "medium", "name": "Thinking: medium", "description": null},
                        {"value": "high", "name": "Thinking: high", "description": null},
                        {"value": "xhigh", "name": "Thinking: xhigh", "description": null}
                    ]
                }
            ],
            "models": {
                "currentModelId": "anthropic/claude-sonnet-4-5",
                "availableModels": [
                    {"modelId": "anthropic/claude-sonnet-4-5", "name": "Claude Sonnet 4.5", "description": null}
                ]
            },
            "modes": {
                "currentModeId": "medium",
                "availableModes": [
                    {"id": "off", "name": "Thinking: off", "description": null},
                    {"id": "minimal", "name": "Thinking: minimal", "description": null},
                    {"id": "low", "name": "Thinking: low", "description": null},
                    {"id": "medium", "name": "Thinking: medium", "description": null},
                    {"id": "high", "name": "Thinking: high", "description": null},
                    {"id": "xhigh", "name": "Thinking: xhigh", "description": null}
                ]
            }
        })
    }

    /// `@deepseek-ai/dsh-acp` (`dsh`): grouped model options (`SessionConfigSelectGroup`) and `Provider default` (`""`) thinking level.
    pub(crate) fn dsh() -> Value {
        json!({
            "sessionId": "dsh-s1",
            "configOptions": [
                {
                    "id": "mode",
                    "name": "Mode",
                    "category": "mode",
                    "type": "select",
                    "currentValue": "agent",
                    "options": [
                        {"value": "agent", "name": "Agent", "description": "Default coding agent"},
                        {"value": "plan", "name": "Plan", "description": "Read-only planning mode"}
                    ]
                },
                {
                    "id": "model",
                    "name": "Model",
                    "category": "model",
                    "type": "select",
                    "currentValue": "deepseek/deepseek-chat",
                    "options": [
                        {
                            "group": "deepseek",
                            "name": "DeepSeek",
                            "options": [
                                {"value": "deepseek/deepseek-chat", "name": "DeepSeek V3"},
                                {"value": "deepseek/deepseek-reasoner", "name": "DeepSeek R1"}
                            ]
                        },
                        {
                            "group": "anthropic",
                            "name": "Anthropic",
                            "options": [
                                {"value": "anthropic/claude-sonnet-4-5", "name": "Claude Sonnet 4.5"}
                            ]
                        }
                    ]
                },
                {
                    "id": "reasoning_effort",
                    "name": "Thinking",
                    "category": "thought_level",
                    "type": "select",
                    "currentValue": "",
                    "options": [
                        {"value": "", "name": "Provider default"},
                        {"value": "low", "name": "Low"},
                        {"value": "medium", "name": "Medium"},
                        {"value": "high", "name": "High"}
                    ]
                }
            ]
        })
    }
}

#[cfg(test)]
mod tests {
    use super::fixtures;

    #[test]
    fn shared_agent_fixtures_parse_through_learn_settings() {
        let cases = [
            ("omp (non-reasoning)", fixtures::omp_non_reasoning(), vec![("mode", "mode", "Default"), ("model", "model", "DeepSeek-V4.1-Flash (auto, off-peak)"), ("thinking", "thought_level", "Off")]),
            ("omp (reasoning)", fixtures::omp_reasoning(), vec![("mode", "mode", "Default"), ("model", "model", "GLM-5.3-FlashX (llm-router)"), ("thinking", "thought_level", "high")]),
            ("Claude Code", fixtures::claude_code(), vec![("mode", "mode", "Default"), ("model", "model", "Default (recommended)"), ("effort", "thought_level", "Default")]),
            ("Codex", fixtures::codex(), vec![("mode", "mode", "Default"), ("model", "model", "gpt-5.4"), ("reasoning_effort", "thought_level", "Medium")]),
            ("Cursor (select)", fixtures::cursor_select(), vec![("mode", "mode", "Agent"), ("model", "model", "Claude 4.5 Sonnet"), ("effort", "thought_level", "High")]),
            ("Cursor (boolean)", fixtures::cursor_boolean(), vec![("mode", "mode", "Agent"), ("model", "model", "Claude 4.5 Sonnet"), ("thinking", "thought_level", "On"), ("fast_mode", "boolean", "Off")]),
            ("OpenCode", fixtures::opencode(), vec![("mode", "mode", "build"), ("model", "model", "Claude Sonnet 4.5"), ("effort", "thought_level", "Default")]),
            ("dsh", fixtures::dsh(), vec![("mode", "mode", "Agent"), ("model", "model", "DeepSeek V3"), ("reasoning_effort", "thought_level", "Provider default")]),
        ];
        for (label, payload, expected) in cases {
            let items = fixtures::learned(&payload);
            let got: Vec<(&str, &str, &str)> = items.iter().map(|s| (s.id.as_str(), s.category.as_str(), s.current_name())).collect();
            assert_eq!(got, expected, "{label}");
        }
    }

    #[test]
    fn pi_modes_repeat_thinking_is_skipped_while_legacy_modes_stay() {
        let items = fixtures::learned(&fixtures::pi());
        let ids: Vec<&str> = items.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(ids, vec!["model", "thought_level"], "Pi should not synthesize a duplicate mode setting");

        let legacy = fixtures::learned(&serde_json::json!({
            "modes": {
                "currentModeId": "ask",
                "availableModes": [
                    {"id": "ask", "name": "Ask"},
                    {"id": "code", "name": "Code"}
                ]
            }
        }));
        assert_eq!(legacy.len(), 1);
        assert_eq!((legacy[0].id.as_str(), legacy[0].current.as_str()), ("mode", "ask"));
    }

    #[test]
    fn grouped_select_options_preserve_group_titles_and_old_json_defaults_group_to_empty() {
        let old: crate::chat::Choose = serde_json::from_str(r#"{"value":"m1","name":"Model 1"}"#).unwrap();
        assert_eq!(old.group, "");
        assert_eq!(old.note, "");

        let items = fixtures::learned(&fixtures::dsh());
        let model = items.iter().find(|s| s.id == "model").expect("dsh model setting");
        let groups: Vec<(&str, &str, &str)> = model
            .choices
            .iter()
            .map(|c| (c.value.as_str(), c.name.as_str(), c.group.as_str()))
            .collect();
        assert_eq!(
            groups,
            vec![
                ("deepseek/deepseek-chat", "DeepSeek V3", "DeepSeek"),
                ("deepseek/deepseek-reasoner", "DeepSeek R1", "DeepSeek"),
                ("anthropic/claude-sonnet-4-5", "Claude Sonnet 4.5", "Anthropic"),
            ]
        );
    }

    #[test]
    fn model_chip_label_compacts_parentheticals_and_truncates_long_names() {
        use super::{CHIP_WORDS, model_chip_label, short};
        assert_eq!(CHIP_WORDS, 22);
        assert_eq!(short("Opus 4.5", CHIP_WORDS), "Opus 4.5");
        assert_eq!(model_chip_label("DeepSeek-V4.1-Flash (auto, off-peak)"), "DeepSeek-V4.1-Flash");
        assert_eq!(model_chip_label("GLM-5.3-FlashX (llm-router)"), "GLM-5.3-FlashX");
        assert_eq!(model_chip_label("Default (recommended)"), "Default (recommended)");
        assert_eq!(
            model_chip_label("anthropic/claude-sonnet-4-20250514-with-a-very-long-name-thinking"),
            short("anthropic/claude-sonnet-4-20250514-with-a-very-long-name-thinking", CHIP_WORDS)
        );
    }

    #[test]
    fn seven_agents_real_payloads_produce_expected_footer_models() {
        use super::*;

        // 1. omp with reasoning: false (DeepSeek-V4.1-Flash, 2 thinking options: Off, Auto)
        let omp_off = footer("omp", &fixtures::learned(&fixtures::omp_non_reasoning()));
        assert_eq!(
            omp_off,
            Footer {
                model: Some(ModelControl {
                    id: "model".into(),
                    chip: "DeepSeek-V4.1-Flash".into(),
                    level: Some("Thinking off".into()),
                    mark: "DeepSeek-V4.1-Flash (auto, off-peak)".into(),
                    searchable: false,
                    rows: vec![
                        ModelRow {
                            value: "llm-router/deepseek".into(),
                            title: "DeepSeek-V4.1-Flash (auto, off-peak)".into(),
                            tip: None,
                            thinks: false,
                            group: String::new(),
                            current: true,
                        },
                        ModelRow {
                            value: "llm-router/glm-5.3-flashx".into(),
                            title: "GLM-5.3-FlashX (llm-router)".into(),
                            tip: None,
                            thinks: false,
                            group: String::new(),
                            current: false,
                        },
                        ModelRow {
                            value: "anthropic/claude-sonnet-4-5".into(),
                            title: "Claude Sonnet 4.5".into(),
                            tip: None,
                            thinks: false,
                            group: String::new(),
                            current: false,
                        },
                    ],
                    levels_id: Some("thinking".into()),
                    levels_title: "Thinking".into(),
                    levels: vec![
                        LevelRow { value: "off".into(), label: "Off".into(), tip: None, current: true },
                        LevelRow { value: "auto".into(), label: "Auto".into(), tip: Some("Auto-detect per prompt".into()), current: false },
                    ],
                    levels_note: Some("This model is marked non-reasoning in omp's catalogue".into()),
                }),
                mode: Some(ModeControl {
                    id: "mode".into(),
                    chip: "Default".into(),
                    rows: vec![
                        ModeRow {
                            value: "default".into(),
                            title: "Default".into(),
                            note: OMP_DEFAULT_MODE_NOTE.into(),
                            current: true,
                        },
                        ModeRow {
                            value: "plan".into(),
                            title: "Plan".into(),
                            note: "Read-only planning mode that drafts a plan to a markdown file before any code changes".into(),
                            current: false,
                        },
                    ],
                }),
                others: vec![],
            }
        );

        // 2. omp with reasoning: true (GLM-5.3-FlashX, 6 thinking options, current "high")
        let omp_on = footer("omp", &fixtures::learned(&fixtures::omp_reasoning()));
        let omp_on_model = omp_on.model.expect("omp reasoning model");
        assert_eq!(omp_on_model.chip, "GLM-5.3-FlashX");
        assert_eq!(omp_on_model.level, Some("high".into()));
        assert_eq!(omp_on_model.levels_note, None);
        assert_eq!(omp_on_model.rows.iter().map(|r| (r.value.as_str(), r.thinks, r.current)).collect::<Vec<_>>(), vec![
            ("llm-router/deepseek", false, false),
            ("llm-router/glm-5.3-flashx", true, true),
            ("anthropic/claude-sonnet-4-5", false, false),
        ]);
        assert_eq!(
            omp_on_model.levels.iter().map(|l| (l.value.as_str(), l.label.as_str(), l.current)).collect::<Vec<_>>(),
            vec![
                ("off", "Off", false),
                ("auto", "Auto", false),
                ("minimal", "Minimal", false),
                ("low", "Low", false),
                ("medium", "Medium", false),
                ("high", "High", true),
            ]
        );

        // 3. Claude Code
        let claude = footer("Claude", &fixtures::learned(&fixtures::claude_code()));
        let claude_model = claude.model.expect("claude model");
        assert_eq!(claude_model.chip, "Default (recommended)");
        assert_eq!(claude_model.level, None, "default effort is omitted from chip");
        assert_eq!(claude_model.mark, "Claude");
        assert_eq!(claude_model.rows[0].tip, Some("Use the default model (currently Sonnet 4.5)".into()));
        assert_eq!(claude_model.rows[1].tip, Some("Claude Opus 4.5 for complex tasks".into()));
        assert_eq!(claude_model.levels_title, "Effort");
        assert_eq!(claude.mode.expect("claude mode").rows.len(), 5);

        // 4. Codex
        let codex = footer("Codex", &fixtures::learned(&fixtures::codex()));
        let codex_model = codex.model.expect("codex model");
        assert_eq!(codex_model.chip, "gpt-5.4");
        assert_eq!(codex_model.level, Some("medium".into()));
        assert_eq!(codex_model.rows[0].tip, Some("Latest frontier agentic coding model".into()));
        assert_eq!(codex_model.rows.iter().map(|r| (r.value.as_str(), r.thinks)).collect::<Vec<_>>(), vec![
            ("gpt-5.4", true),
            ("gpt-5.4-mini", false),
            ("o3", true),
        ]);
        assert_eq!(codex_model.levels_id, Some("reasoning_effort".into()));
        assert_eq!(codex.mode.expect("codex mode").chip, "Default");

        // 5. Cursor Agent (select effort)
        let cursor_sel = footer("Cursor", &fixtures::learned(&fixtures::cursor_select()));
        let cursor_sel_model = cursor_sel.model.expect("cursor select model");
        assert_eq!(cursor_sel_model.chip, "Claude 4.5 Sonnet");
        assert_eq!(cursor_sel_model.level, Some("high".into()));
        assert_eq!(cursor_sel_model.mark, "Claude 4.5 Sonnet");
        assert!(cursor_sel.others.is_empty());

        // 6. Cursor Agent (boolean effort + boolean fast_mode)
        let cursor_bool = footer("Cursor", &fixtures::learned(&fixtures::cursor_boolean()));
        let cursor_bool_model = cursor_bool.model.expect("cursor boolean model");
        assert_eq!(cursor_bool_model.level, Some("Thinking on".into()));
        assert_eq!(cursor_bool.others.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(), vec!["fast_mode"]);

        // 7. OpenCode
        let opencode = footer("OpenCode", &fixtures::learned(&fixtures::opencode()));
        let opencode_model = opencode.model.expect("opencode model");
        assert_eq!(opencode_model.chip, "Claude Sonnet 4.5");
        assert_eq!(opencode_model.level, None);
        assert_eq!(opencode.mode.expect("opencode mode").chip, "build");

        // 8. Pi (no duplicate mode, Thinking: prefix stripped on chip and level rows)
        let pi = footer("Pi", &fixtures::learned(&fixtures::pi()));
        assert_eq!(pi.mode, None);
        let pi_model = pi.model.expect("pi model");
        assert_eq!(pi_model.chip, "Claude Sonnet 4.5");
        assert_eq!(pi_model.level, Some("medium".into()));
        assert_eq!(
            pi_model.levels.iter().map(|l| (l.value.as_str(), l.label.as_str(), l.current)).collect::<Vec<_>>(),
            vec![
                ("off", "Off", false),
                ("minimal", "Minimal", false),
                ("low", "Low", false),
                ("medium", "Medium", true),
                ("high", "High", false),
                ("xhigh", "Xhigh", false),
            ]
        );

        // 9. dsh (grouped models, Provider default "" level omitted from chip)
        let dsh = footer("dsh", &fixtures::learned(&fixtures::dsh()));
        let dsh_model = dsh.model.expect("dsh model");
        assert_eq!(dsh_model.chip, "DeepSeek V3");
        assert_eq!(dsh_model.level, None);
        assert_eq!(
            dsh_model.rows.iter().map(|r| (r.value.as_str(), r.group.as_str(), r.thinks)).collect::<Vec<_>>(),
            vec![
                ("deepseek/deepseek-chat", "DeepSeek", true),
                ("deepseek/deepseek-reasoner", "DeepSeek", true),
                ("anthropic/claude-sonnet-4-5", "Anthropic", false),
            ]
        );
    }

    #[test]
    fn read_only_agent_badge_when_settings_have_no_model_and_searchable_above_eight_models() {
        use super::*;
        use crate::chat::{Choose, Setting};

        let badge = footer("Claude Code", &[]);
        assert_eq!(
            badge,
            Footer {
                model: Some(ModelControl {
                    id: String::new(),
                    chip: "Claude Code".into(),
                    level: None,
                    mark: "Claude Code".into(),
                    searchable: false,
                    rows: vec![],
                    levels_id: None,
                    levels_title: "Thinking".into(),
                    levels: vec![],
                    levels_note: None,
                }),
                mode: None,
                others: vec![],
            }
        );
        assert_eq!(footer("", &[]).model, None);

        let nine_choices: Vec<Choose> = (1..=9)
            .map(|i| Choose { value: format!("m{i}"), name: format!("Model {i}"), note: String::new(), group: String::new() })
            .collect();
        let nine = Setting {
            id: "model".into(),
            name: "Model".into(),
            category: "model".into(),
            current: "m1".into(),
            choices: nine_choices,
        };
        assert!(footer("omp", std::slice::from_ref(&nine)).model.unwrap().searchable);
        let mut eight = nine;
        eight.choices.pop();
        assert!(!footer("omp", &[eight]).model.unwrap().searchable);
    }
}
