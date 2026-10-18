//! Vendor specification for Codex.

use super::{VendorId, VendorSpec};

pub const SPEC: VendorSpec = VendorSpec {
    id: VendorId::Codex,
    key: "codex",
    display_name: "Codex",
    chip_label: "Codex",
    tui_binary: "codex",
    binaries: &["codex", "codex-acp"],
    aliases: &[],
    default_acp_command: Some("npx -y @agentclientprotocol/codex-acp"),
    starts_as_thread: false,
    requires_base_binary_on_path: false,
    initial_prompt_flag: Some(""),
    config_env_var: Some("CODEX_HOME"),
    config_env_vars: &["CODEX_HOME"],
    default_home_rel: ".codex",
    keeps_local_session_files: true,
    link_keeps_address: true,
    elicit_other_suffix: Some("_note"),
    logo: "cursio/logo-codex.svg",
};
