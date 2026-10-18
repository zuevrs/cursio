//! Vendor specification for OpenCode.

use super::{VendorId, VendorSpec};

pub const SPEC: VendorSpec = VendorSpec {
    id: VendorId::OpenCode,
    key: "opencode",
    display_name: "OpenCode",
    chip_label: "OpenCode",
    tui_binary: "opencode",
    binaries: &["opencode", "opencode-acp"],
    aliases: &["open-code", "open code"],
    default_acp_command: Some("opencode acp"),
    starts_as_thread: false,
    requires_base_binary_on_path: false,
    initial_prompt_flag: Some("--prompt "),
    config_env_var: Some("OPENCODE_CONFIG_DIR"),
    config_env_vars: &["OPENCODE_CONFIG_DIR"],
    default_home_rel: ".config/opencode",
    keeps_local_session_files: false,
    link_keeps_address: true,
    elicit_other_suffix: None,
    logo: "cursio/logo-opencode.svg",
};
