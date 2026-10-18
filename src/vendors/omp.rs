//! Vendor specification for omp (Oh My Pi).

use super::{VendorId, VendorSpec};

pub const SPEC: VendorSpec = VendorSpec {
    id: VendorId::Omp,
    key: "omp",
    display_name: "omp",
    chip_label: "omp",
    tui_binary: "omp",
    binaries: &["omp"],
    aliases: &["oh-my-pi", "oh my pi"],
    default_acp_command: Some("omp acp"),
    starts_as_thread: true,
    requires_base_binary_on_path: false,
    initial_prompt_flag: Some(""),
    config_env_var: Some("PI_CODING_AGENT_DIR"),
    config_env_vars: &["OMP_CODING_AGENT_DIR", "PI_CODING_AGENT_DIR"],
    default_home_rel: ".omp/agent",
    keeps_local_session_files: true,
    link_keeps_address: false,
    elicit_other_suffix: Some("__other"),
    logo: "cursio/logo-omp.svg",
};
