//! Vendor specification for pi.

use super::{McpCliSetup, McpConfigShape, SessionFold, VendorHooks, VendorId, VendorSessionStore, VendorSpec};
use crate::hooks::{Verdict, warp};
use crate::install::Hooked;
use crate::plugins::{self, Which};
use crate::sessions::{Homes, Past, Product, Reach};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

pub struct PiHooks;
pub static HOOKS: PiHooks = PiHooks;

pub struct PiSessions;
pub static SESSIONS: PiSessions = PiSessions;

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
    mcp_config_rel: Some("mcp.json"),
    mcp_config_alt_rels: &[],
    mcp_config_in_home_root: false,
    mcp_shape: Some(McpConfigShape::StandardMcpServers { top_key: "mcpServers" }),
    mcp_entry_has_type: false,
    mcp_remote_url_key: "url",
    mcp_cli_setup: Some(McpCliSetup {
        add_prefix: &["mcp", "add", "cursio", "--exposure", "deferred", "--description"],
        remove_args: &["mcp", "remove", "cursio"],
        deferred_description: true,
    }),
    mcp_project_discovery_rels: &[],
    mcp_home_discovery_rels: &[".pi/agent/mcp.json", ".pi/mcp.json"],
    mcp_has_embedded_projects_table: false,
    skills_subdir: Some("skills"),
    no_skills_reason: None,
    parent_dir_marks_presence: true,
    can_take_session_start_hint: false,
    prompt_folders: &[("prompts", false)],
    hooks: Some(&HOOKS),
    sessions: Some(&SESSIONS),
};

impl VendorSessionStore for PiSessions {
    fn home_in<'a>(&self, homes: &'a Homes) -> &'a Path {
        &homes.pi
    }

    fn profile_sessions_dir(&self, dir: &Path) -> PathBuf {
        dir.join("sessions")
    }

    fn session_exists(&self, home: &Path, session_id: &str) -> bool {
        super::omp::omp_session_exists(home, session_id)
    }

    fn sessions(&self, roots: &[PathBuf], home: &Path, now: SystemTime, going: bool, reach: Reach<'_>) -> Vec<Past> {
        super::omp::omp_sessions(Product::Pi, roots, home, now, going, reach)
    }

    fn new_fold(&self) -> Box<dyn SessionFold> {
        Box::new(super::omp::OmpFold::default())
    }

    fn handoff_line(&self, line: &Value, into: &mut crate::handoff::Builder) {
        super::omp::omp_handoff_line(line, into);
    }
}

impl VendorHooks for PiHooks {
    fn parse_hook_stdin(&self, report: &Value) -> Verdict {
        warp(report)
    }

    fn folder(&self) -> PathBuf {
        Which::Pi.folder()
    }

    fn is_installed(&self) -> (Hooked, String) {
        plugins::hooked(Which::Pi)
    }

    fn is_installed_in(&self, folder: &Path) -> (Hooked, String) {
        plugins::hooked_in(Which::Pi, folder)
    }

    fn install_or_remove(&self, verb: &str, dry: bool, _trust: bool) -> (Vec<String>, Option<String>) {
        plugins::command(verb, Which::Pi, dry)
    }

    fn install_or_remove_in(&self, folder: &Path, verb: &str, dry: bool, _trust: bool) -> (Vec<String>, Option<String>) {
        let path = Which::Pi.file_in(folder);
        match verb {
            "install" if !dry => {
                if let Some(parent) = path.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                match std::fs::write(&path, Which::Pi.source()) {
                    Ok(()) => (vec![format!("put Cursio's extension in {}", path.display())], None),
                    Err(e) => (Vec::new(), Some(format!("cannot write {}: {e}", path.display()))),
                }
            }
            "uninstall" if !dry => {
                let _ = std::fs::remove_file(&path);
                (vec![format!("took Cursio's extension out of {}", path.display())], None)
            }
            _ => plugins::command(verb, Which::Pi, dry),
        }
    }
}
