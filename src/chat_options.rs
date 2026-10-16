//! What the chat composer footer shows of an agent's session settings, and the pure
//! rules that reconcile ACP `configOptions` with legacy `modes` and `models`.

use crate::chat;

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
}
