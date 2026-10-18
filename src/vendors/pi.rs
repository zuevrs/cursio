//! Vendor specification for pi.

use super::{VendorId, VendorSpec};

pub const SPEC: VendorSpec = VendorSpec {
    id: VendorId::Pi,
    key: "pi",
    display_name: "pi",
    chip_label: "pi",
    tui_binary: "pi",
    binaries: &["pi", "pi-acp"],
    aliases: &[],
    default_acp_command: Some("npx -y pi-acp"),
    starts_as_thread: false,
    requires_base_binary_on_path: true,
    initial_prompt_flag: Some(""),
    config_env_var: None,
    config_env_vars: &["PI_CODING_AGENT_DIR"],
    default_home_rel: ".pi/agent",
    keeps_local_session_files: true,
    link_keeps_address: true,
    elicit_other_suffix: None,
    logo: "cursio/logo-pi.svg",
};
