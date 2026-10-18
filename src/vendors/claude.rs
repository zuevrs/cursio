//! Vendor specification for Claude Code.

use super::{VendorId, VendorSpec};

pub const SPEC: VendorSpec = VendorSpec {
    id: VendorId::Claude,
    key: "claude",
    display_name: "Claude Code",
    chip_label: "Claude",
    tui_binary: "claude",
    binaries: &["claude", "claude-code", "claude-agent-acp", "claude-code-acp"],
    aliases: &["claude-code"],
    default_acp_command: Some("npx -y @agentclientprotocol/claude-agent-acp"),
    starts_as_thread: false,
    requires_base_binary_on_path: false,
    initial_prompt_flag: Some(""),
    config_env_var: Some("CLAUDE_CONFIG_DIR"),
    config_env_vars: &["CLAUDE_CONFIG_DIR"],
    default_home_rel: ".claude",
    keeps_local_session_files: true,
    link_keeps_address: true,
    elicit_other_suffix: Some("_custom"),
    logo: "cursio/logo-claude.svg",
};
