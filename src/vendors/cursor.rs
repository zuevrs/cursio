//! Vendor specification for Cursor Agent.

use super::{VendorId, VendorSpec};

pub const SPEC: VendorSpec = VendorSpec {
    id: VendorId::Cursor,
    key: "cursor",
    display_name: "Cursor Agent",
    chip_label: "Cursor",
    tui_binary: "cursor-agent",
    binaries: &["cursor-agent", "cursor-acp"],
    aliases: &[],
    default_acp_command: Some("cursor-agent acp"),
    starts_as_thread: false,
    requires_base_binary_on_path: false,
    initial_prompt_flag: Some(""),
    config_env_var: Some("CURSOR_CONFIG_DIR"),
    config_env_vars: &["CURSOR_CONFIG_DIR"],
    default_home_rel: ".cursor",
    keeps_local_session_files: false,
    link_keeps_address: true,
    elicit_other_suffix: None,
    logo: "cursio/logo-cursor.svg",
};
