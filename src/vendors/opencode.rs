//! Vendor specification for OpenCode.

use super::{McpConfigShape, VendorHooks, VendorId, VendorSpec};
use crate::hooks::{Verdict, warp};
use crate::install::Hooked;
use crate::plugins::{self, Which};
use serde_json::Value;
use std::path::{Path, PathBuf};

pub struct OpenCodeHooks;
pub static HOOKS: OpenCodeHooks = OpenCodeHooks;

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
    mcp_config_rel: Some("opencode.json"),
    mcp_config_alt_rels: &["opencode.json", "opencode.jsonc"],
    mcp_config_in_home_root: false,
    mcp_shape: Some(McpConfigShape::OpenCodeMcp),
    mcp_entry_has_type: false,
    mcp_remote_url_key: "url",
    mcp_cli_setup: None,
    mcp_project_discovery_rels: &["opencode.json"],
    mcp_home_discovery_rels: &[".config/opencode/opencode.json"],
    mcp_has_embedded_projects_table: false,
    skills_subdir: Some("skills"),
    no_skills_reason: None,
    parent_dir_marks_presence: false,
    can_take_session_start_hint: false,
    prompt_folders: &[("command", false), ("commands", false)],
    hooks: Some(&HOOKS),
    sessions: None,
};

impl VendorHooks for OpenCodeHooks {
    fn parse_hook_stdin(&self, report: &Value) -> Verdict {
        warp(report)
    }

    fn folder(&self) -> PathBuf {
        Which::OpenCode.folder()
    }

    fn is_installed(&self) -> (Hooked, String) {
        plugins::hooked(Which::OpenCode)
    }

    fn is_installed_in(&self, folder: &Path) -> (Hooked, String) {
        plugins::hooked_in(Which::OpenCode, folder)
    }

    fn install_or_remove(&self, verb: &str, dry: bool, _trust: bool) -> (Vec<String>, Option<String>) {
        plugins::command(verb, Which::OpenCode, dry)
    }

    fn install_or_remove_in(&self, folder: &Path, verb: &str, dry: bool, _trust: bool) -> (Vec<String>, Option<String>) {
        let path = Which::OpenCode.file_in(folder);
        match verb {
            "install" if !dry => {
                if let Some(parent) = path.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                match std::fs::write(&path, Which::OpenCode.source()) {
                    Ok(()) => (vec![format!("put Cursio's extension in {}", path.display())], None),
                    Err(e) => (Vec::new(), Some(format!("cannot write {}: {e}", path.display()))),
                }
            }
            "uninstall" if !dry => {
                let _ = std::fs::remove_file(&path);
                (vec![format!("took Cursio's extension out of {}", path.display())], None)
            }
            _ => plugins::command(verb, Which::OpenCode, dry),
        }
    }
}
