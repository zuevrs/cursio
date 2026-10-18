//! Vendor specification for Grok CLI.

use super::{VendorId, VendorSpec};

pub const SPEC: VendorSpec = VendorSpec {
    id: VendorId::Grok,
    key: "grok",
    display_name: "Grok",
    chip_label: "Grok",
    tui_binary: "grok",
    binaries: &["grok"],
    aliases: &[],
    default_acp_command: Some("grok agent stdio"),
    starts_as_thread: false,
    requires_base_binary_on_path: false,
    initial_prompt_flag: None,
    config_env_var: Some("GROK_HOME"),
    config_env_vars: &["GROK_HOME"],
    default_home_rel: ".grok",
    keeps_local_session_files: false,
    link_keeps_address: true,
    elicit_other_suffix: None,
    logo: "cursio/logo-grok.svg",
};
