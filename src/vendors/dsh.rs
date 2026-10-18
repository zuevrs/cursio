//! Vendor specification for DeepSeek CLI (`dsh`).

use super::{VendorId, VendorSpec};

pub const SPEC: VendorSpec = VendorSpec {
    id: VendorId::Dsh,
    key: "dsh",
    display_name: "dsh",
    chip_label: "dsh",
    tui_binary: "dsh",
    binaries: &["dsh"],
    aliases: &[],
    default_acp_command: Some("dsh --profile acp"),
    starts_as_thread: false,
    requires_base_binary_on_path: false,
    initial_prompt_flag: None,
    config_env_var: None,
    config_env_vars: &[],
    default_home_rel: ".dsh",
    keeps_local_session_files: false,
    link_keeps_address: true,
    elicit_other_suffix: None,
    logo: "cursio/logo-deepseek.svg",
};
