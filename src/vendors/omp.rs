//! Vendor specification for omp (Oh My Pi).

use std::path::{Path, PathBuf};

use super::{McpConfigShape, VendorId, VendorSpec};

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
    mcp_config_rel: Some("mcp.json"),
    mcp_config_alt_rels: &[],
    mcp_config_in_home_root: false,
    mcp_shape: Some(McpConfigShape::StandardMcpServers { top_key: "mcpServers" }),
    mcp_entry_has_type: true,
    mcp_remote_url_key: "url",
    mcp_cli_setup: None,
    mcp_project_discovery_rels: &[".omp/mcp.json"],
    mcp_home_discovery_rels: &[".omp/agent/mcp.json", ".omp/mcp.json"],
    mcp_has_embedded_projects_table: false,
    skills_subdir: Some("skills"),
    no_skills_reason: None,
    parent_dir_marks_presence: true,
    can_take_session_start_hint: false,
    prompt_folders: &[],
    hooks: None,
};

/// Where omp keeps its things: in the folder `PI_CODING_AGENT_DIR` names, or
/// `agent` in the one `PI_CONFIG_DIR` names (`.omp`) in the home folder.
pub fn omp_folder() -> PathBuf {
    let given = |variable: &str| std::env::var_os(variable).filter(|path| !path.is_empty());
    omp_folder_in(&crate::procinfo::home().unwrap_or_default(), given("PI_CODING_AGENT_DIR"), given("PI_CONFIG_DIR"))
}

pub fn omp_folder_in(home: &Path, agent_dir: Option<std::ffi::OsString>, config_dir: Option<std::ffi::OsString>) -> PathBuf {
    match agent_dir {
        Some(dir) => PathBuf::from(dir),
        None => home.join(config_dir.map_or_else(|| PathBuf::from(".omp"), PathBuf::from)).join("agent"),
    }
}
