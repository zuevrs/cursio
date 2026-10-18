//! Vendor specification for Gemini CLI.

use super::{VendorId, VendorSpec};

pub const SPEC: VendorSpec = VendorSpec {
    id: VendorId::Gemini,
    key: "gemini",
    display_name: "Gemini CLI",
    chip_label: "Gemini",
    tui_binary: "gemini",
    binaries: &["gemini"],
    aliases: &["gemini-cli"],
    default_acp_command: Some("gemini --acp"),
    starts_as_thread: false,
    requires_base_binary_on_path: false,
    initial_prompt_flag: Some("-i "),
    config_env_var: Some("GEMINI_CLI_HOME"),
    config_env_vars: &["GEMINI_CLI_HOME"],
    default_home_rel: ".gemini",
    keeps_local_session_files: false,
    link_keeps_address: true,
    elicit_other_suffix: None,
    logo: "cursio/logo-gemini.svg",
};
