//! One table of facts for every coding-agent vendor Cursio knows (`Claude`, `Codex`, `Omp`, `Pi`, `Cursor`,
//! `OpenCode`, `Gemini`, `Grok`, `Dsh`). Each vendor's facts live in `src/vendors/<agent>.rs`; this module
//! provides `VendorId`, `VendorSpec`, and the lookups by key and by binary.

pub mod claude;
pub mod codex;
pub mod cursor;
pub mod dsh;
pub mod gemini;
pub mod grok;
pub mod omp;
pub mod opencode;
pub mod pi;

use std::path::{Path, PathBuf};

/// Every first-class coding-agent vendor Cursio knows, in the order shown on the Settings Agents page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum VendorId {
    Claude,
    Codex,
    Omp,
    Pi,
    Cursor,
    OpenCode,
    Gemini,
    Grok,
    Dsh,
}

/// The serialization shape of an agent's MCP server configuration file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum McpConfigShape {
    /// Standard JSON object under `top_key` (`"mcpServers"`): `{"mcpServers": {"name": {"command": "...", "args": [...]}}}`.
    StandardMcpServers { top_key: &'static str },
    /// OpenCode JSON/JSONC object under `"mcp"`: `{"mcp": {"name": {"type": "local", "command": ["cmd", "arg"], "environment": {...}}}}`.
    OpenCodeMcp,
    /// Codex TOML `[mcp_servers.<name>]` table in `config.toml`.
    CodexToml,
}

impl McpConfigShape {
    /// The top-level key or table name under which MCP servers are listed.
    pub const fn top_key(self) -> &'static str {
        match self {
            McpConfigShape::StandardMcpServers { top_key } => top_key,
            McpConfigShape::OpenCodeMcp => "mcp",
            McpConfigShape::CodexToml => "mcp_servers",
        }
    }
}

/// CLI arguments used by `cursio mcp install` / `uninstall` when an agent provides its own `mcp add` / `mcp remove` subcommand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct McpCliSetup {
    /// Prefix words before `<exe> mcp <serve...>` (or before `<description> -- <exe> mcp <serve...>` when `deferred_description` is true).
    pub add_prefix: &'static [&'static str],
    /// Words passed to the agent's binary to remove Cursio's MCP server.
    pub remove_args: &'static [&'static str],
    /// Whether `add_prefix` takes a dynamic description string followed by `"--"` (`pi mcp add`).
    pub deferred_description: bool,
}

/// Static facts about a coding-agent vendor: its identity, binaries, launch defaults, and home folder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VendorSpec {
    pub id: VendorId,
    /// Short canonical vendor slug (`"claude"`, `"codex"`, `"omp"`, `"pi"`, `"cursor"`, `"opencode"`, `"gemini"`, `"grok"`, `"dsh"`).
    pub key: &'static str,
    /// Full display name (`"Claude Code"`, `"Codex"`, `"omp"`, `"pi"`, `"Cursor Agent"`, `"OpenCode"`, `"Gemini CLI"`, `"Grok"`, `"dsh"`).
    pub display_name: &'static str,
    /// Compact label for narrow chips (`"Claude"`, `"Codex"`, `"omp"`, `"pi"`, `"Cursor"`, `"OpenCode"`, `"Gemini"`, `"Grok"`, `"dsh"`).
    pub chip_label: &'static str,
    /// The binary that runs the agent in its own terminal screen (`"cursor-agent"` for Cursor; equal to `key` for the rest).
    pub tui_binary: &'static str,
    /// All binary names that identify this vendor in a terminal or ACP command line.
    pub binaries: &'static [&'static str],
    /// Alternate human or CLI spellings accepted by `by_key` (`"claude-code"`, `"oh-my-pi"`, `"open-code"`, `"gemini-cli"`, …).
    pub aliases: &'static [&'static str],
    /// The default ACP command line (`Product::adapter` and `agents::KNOWN`).
    pub default_acp_command: Option<&'static str>,
    /// Whether the agent starts as a Thread by default rather than in its own screen.
    pub starts_as_thread: bool,
    /// Whether the ACP adapter (such as `npx -y pi-acp`) still requires `tui_binary` on `PATH`.
    pub requires_base_binary_on_path: bool,
    /// Flag prefix placed before a single-quoted initial prompt in a terminal launch (`Some("")` for positional, `Some("--prompt ")`, `Some("-i ")`, or `None`).
    pub initial_prompt_flag: Option<&'static str>,
    /// Environment variable Cursio sets when launching the agent with an isolated account profile directory.
    pub config_env_var: Option<&'static str>,
    /// Environment variables the vendor reads to locate its configuration and session directory, in precedence order.
    pub config_env_vars: &'static [&'static str],
    /// Default configuration/session directory relative to the user's home directory (`".claude"`, `".codex"`, `".omp/agent"`, …).
    pub default_home_rel: &'static str,
    /// Whether Cursio reads session files directly from the local filesystem for this vendor.
    pub keeps_local_session_files: bool,
    /// Whether `file://` links in terminal output retain their address when rendered.
    pub link_keeps_address: bool,
    /// Field-name suffix used by the vendor's elicitation schema for free-text "other" notes.
    pub elicit_other_suffix: Option<&'static str>,
    /// Built-in SVG asset path for the vendor's mark.
    pub logo: &'static str,
    /// Relative path to the agent's primary MCP configuration file (relative to `default_home_rel`, or to the home root when `mcp_config_in_home_root` is true).
    pub mcp_config_rel: Option<&'static str>,
    /// Candidate filenames checked in order when the agent accepts more than one filename (`["opencode.json", "opencode.jsonc"]`).
    pub mcp_config_alt_rels: &'static [&'static str],
    /// Whether `mcp_config_rel` sits directly in the user's home root (or `$CLAUDE_CONFIG_DIR`) rather than inside `default_home_rel`.
    pub mcp_config_in_home_root: bool,
    /// Serialization shape of the agent's MCP configuration file.
    pub mcp_shape: Option<McpConfigShape>,
    /// Whether stdio/http entries in `StandardMcpServers` include `"type": "stdio"` / `"type": "http"` (`Claude`, `Omp`).
    pub mcp_entry_has_type: bool,
    /// JSON key used for a remote server's URL in `StandardMcpServers` or `CodexToml` (`"httpUrl"` for Gemini, `"url"` for the rest).
    pub mcp_remote_url_key: &'static str,
    /// Optional CLI subcommand specification for registering `cursio mcp` via the agent's own binary (`mcp_setup.rs`).
    pub mcp_cli_setup: Option<McpCliSetup>,
    /// Project-relative MCP config paths scanned by `acp::tools::discover_native_agent_mcp`.
    pub mcp_project_discovery_rels: &'static [&'static str],
    /// Home-relative MCP config paths scanned by `acp::tools::discover_native_agent_mcp`.
    pub mcp_home_discovery_rels: &'static [&'static str],
    /// Whether the user-level MCP config file contains an embedded `"projects": { "<root>": { "mcpServers": ... } }` map (`Claude`).
    pub mcp_has_embedded_projects_table: bool,
    /// Subdirectory under the agent's home folder where skills (`<name>/SKILL.md`) are linked (`Some("skills")` or `None`).
    pub skills_subdir: Option<&'static str>,
    /// Explanation shown when the agent is in the Library list but is not offered skills (`Gemini`).
    pub no_skills_reason: Option<&'static str>,
    /// Whether the parent of `default_home_rel` existing on disk (`~/.omp`, `~/.pi`) counts as the agent having been run here.
    pub parent_dir_marks_presence: bool,
    /// Whether the agent has a start-of-session hook that can take Cursio's Teach hint (`library::Agent::can_take_hint`).
    pub can_take_session_start_hint: bool,
    /// Subdirectories under the agent's home folder where slash commands / prompts live (`(subdir, is_toml)`), used by `library_import`.
    pub prompt_folders: &'static [(&'static str, bool)],
}

impl VendorSpec {
    /// Default configuration/session directory under a given home directory (`home.join(self.default_home_rel)`).
    pub fn default_home_in(&self, home: &Path) -> PathBuf {
        home.join(self.default_home_rel)
    }

    /// Resolves the vendor's active configuration/session directory in the current process environment.
    pub fn current_home(&self) -> PathBuf {
        match self.id {
            VendorId::Claude => crate::install::claude_folder(),
            VendorId::Codex => crate::install::codex_folder(),
            VendorId::Cursor => crate::install::cursor_folder(),
            VendorId::Gemini => crate::install::gemini_folder(),
            VendorId::Grok => crate::install::grok_folder(),
            VendorId::OpenCode => crate::plugins::Which::OpenCode.folder(),
            VendorId::Omp => omp::omp_folder(),
            VendorId::Pi => crate::plugins::Which::Pi.folder(),
            VendorId::Dsh => crate::procinfo::home().unwrap_or_default().join(self.default_home_rel),
        }
    }

    /// Resolves the vendor's MCP configuration file inside an already-resolved agent folder.
    pub fn mcp_file_in_folder(&self, agent_folder: &Path) -> Option<PathBuf> {
        let rel = self.mcp_config_rel?;
        if !self.mcp_config_alt_rels.is_empty() {
            return Some(
                self.mcp_config_alt_rels
                    .iter()
                    .map(|name| agent_folder.join(name))
                    .find(|file| file.exists())
                    .unwrap_or_else(|| agent_folder.join(rel)),
            );
        }
        Some(agent_folder.join(rel))
    }

    /// Resolves the vendor's MCP configuration file under a given home root (ignoring process environment overrides).
    pub fn mcp_file_under_home(&self, home: &Path) -> Option<PathBuf> {
        if self.mcp_config_in_home_root {
            return self.mcp_config_rel.map(|rel| home.join(rel));
        }
        self.mcp_file_in_folder(&self.default_home_in(home))
    }

    /// Resolves the vendor's active MCP configuration file in the current process environment.
    pub fn current_mcp_file(&self) -> Option<PathBuf> {
        if self.mcp_config_in_home_root {
            let rel = self.mcp_config_rel?;
            let base = self
                .config_env_var
                .and_then(std::env::var_os)
                .filter(|path| !path.is_empty())
                .map(PathBuf::from)
                .unwrap_or_else(|| crate::procinfo::home().unwrap_or_default());
            return Some(base.join(rel));
        }
        self.mcp_file_in_folder(&self.current_home())
    }

    /// Top-level JSON key or TOML table name for this vendor's MCP server map.
    pub const fn mcp_top_key(&self) -> &'static str {
        match self.mcp_shape {
            Some(shape) => shape.top_key(),
            None => "mcpServers",
        }
    }
}

impl VendorId {
    /// Every vendor in the order of the Settings Agents page (`agents::both_ways`).
    pub const ALL: [VendorId; 9] = [
        VendorId::Claude,
        VendorId::Codex,
        VendorId::Omp,
        VendorId::Pi,
        VendorId::Cursor,
        VendorId::OpenCode,
        VendorId::Gemini,
        VendorId::Grok,
        VendorId::Dsh,
    ];

    /// The static specification for this vendor.
    pub const fn spec(self) -> &'static VendorSpec {
        match self {
            VendorId::Claude => &claude::SPEC,
            VendorId::Codex => &codex::SPEC,
            VendorId::Omp => &omp::SPEC,
            VendorId::Pi => &pi::SPEC,
            VendorId::Cursor => &cursor::SPEC,
            VendorId::OpenCode => &opencode::SPEC,
            VendorId::Gemini => &gemini::SPEC,
            VendorId::Grok => &grok::SPEC,
            VendorId::Dsh => &dsh::SPEC,
        }
    }
}

/// Every vendor in the order of the Settings Agents page.
pub const fn all() -> &'static [VendorId] {
    &VendorId::ALL
}

/// Looks up a vendor by its key, TUI binary, display name, chip label, or known alias (case-insensitive, ignoring a trailing `" (ACP)"`).
pub fn by_key(word: &str) -> Option<VendorId> {
    let trimmed = word.trim();
    if trimmed.is_empty() {
        return None;
    }
    let stripped = trimmed
        .strip_suffix(" (ACP)")
        .or_else(|| trimmed.strip_suffix(" (acp)"))
        .unwrap_or(trimmed)
        .trim();
    if stripped.is_empty() {
        return None;
    }
    for &vendor in all() {
        let spec = vendor.spec();
        if stripped.eq_ignore_ascii_case(spec.key)
            || stripped.eq_ignore_ascii_case(spec.tui_binary)
            || stripped.eq_ignore_ascii_case(spec.display_name)
            || stripped.eq_ignore_ascii_case(spec.chip_label)
            || spec.aliases.iter().any(|alias| stripped.eq_ignore_ascii_case(alias))
        {
            return Some(vendor);
        }
    }
    None
}

/// Looks up a vendor by an executable name or path (`"claude"`, `"/usr/local/bin/claude-agent-acp"`, `"cursor-agent"`, …).
pub fn by_binary(bin: &str) -> Option<VendorId> {
    let trimmed = bin.trim().trim_matches(|c| c == '"' || c == '\'').trim();
    if trimmed.is_empty() {
        return None;
    }
    let base = Path::new(trimmed)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(trimmed);
    for &vendor in all() {
        let spec = vendor.spec();
        if spec.binaries.iter().any(|b| base.eq_ignore_ascii_case(b)) {
            return Some(vendor);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sessions::Product;
    use std::collections::HashSet;

    #[test]
    fn every_vendor_has_a_spec_and_keys_and_binaries_are_unique() {
        assert_eq!(all().len(), 9);
        let mut keys = HashSet::new();
        let mut tui_binaries = HashSet::new();
        let mut display_names = HashSet::new();
        let mut binaries = HashSet::new();

        for &vendor in all() {
            let spec = vendor.spec();
            assert_eq!(spec.id, vendor);
            assert!(!spec.key.is_empty(), "{vendor:?}");
            assert!(!spec.display_name.is_empty(), "{vendor:?}");
            assert!(!spec.chip_label.is_empty(), "{vendor:?}");
            assert!(!spec.tui_binary.is_empty(), "{vendor:?}");
            assert!(!spec.binaries.is_empty(), "{vendor:?}");
            assert!(!spec.default_home_rel.is_empty(), "{vendor:?}");
            assert!(!spec.logo.is_empty(), "{vendor:?}");
            assert!(
                spec.binaries.contains(&spec.tui_binary),
                "{vendor:?} binaries {:?} must include tui_binary {:?}",
                spec.binaries,
                spec.tui_binary
            );

            assert!(keys.insert(spec.key), "duplicate vendor key: {}", spec.key);
            assert!(
                tui_binaries.insert(spec.tui_binary),
                "duplicate vendor tui_binary: {}",
                spec.tui_binary
            );
            assert!(
                display_names.insert(spec.display_name),
                "duplicate vendor display_name: {}",
                spec.display_name
            );

            assert_eq!(by_key(spec.key), Some(vendor));
            assert_eq!(by_key(spec.tui_binary), Some(vendor));
            assert_eq!(by_key(spec.display_name), Some(vendor));
            assert_eq!(by_key(spec.chip_label), Some(vendor));
            assert_eq!(by_key(&format!("{} (ACP)", spec.display_name)), Some(vendor));
            for &alias in spec.aliases {
                assert_eq!(by_key(alias), Some(vendor), "alias {alias} for {vendor:?}");
            }

            for &bin in spec.binaries {
                assert!(
                    binaries.insert(bin),
                    "binary {bin:?} claimed by more than one vendor"
                );
                assert_eq!(by_binary(bin), Some(vendor));
                assert_eq!(by_binary(&format!("/usr/local/bin/{bin}")), Some(vendor));
                assert_eq!(by_binary(&format!("\"/opt/agents/{bin}\"")), Some(vendor));
            }
        }

        assert_eq!(by_key(""), None);
        assert_eq!(by_key("   "), None);
        assert_eq!(by_key("unknown-vendor"), None);
        assert_eq!(by_binary(""), None);
        assert_eq!(by_binary("unknown-bin"), None);
    }

    #[test]
    fn welcome_order_and_settings_agents_page_order_are_preserved() {
        let welcome_order: Vec<VendorId> = crate::welcome::Agent::all()
            .iter()
            .copied()
            .map(VendorId::from)
            .collect();
        assert_eq!(
            welcome_order,
            vec![
                VendorId::Claude,
                VendorId::Codex,
                VendorId::Gemini,
                VendorId::Cursor,
                VendorId::Grok,
                VendorId::Pi,
                VendorId::OpenCode,
                VendorId::Omp,
                VendorId::Dsh,
            ]
        );
        let welcome_words: Vec<&str> = crate::welcome::Agent::all()
            .iter()
            .copied()
            .map(crate::welcome::Agent::word)
            .collect();
        assert_eq!(
            welcome_words,
            vec!["claude", "codex", "gemini", "cursor-agent", "grok", "pi", "opencode", "omp", "dsh"]
        );

        let vendor_order: Vec<&str> = all().iter().map(|v| v.spec().display_name).collect();
        assert_eq!(
            vendor_order,
            vec![
                "Claude Code",
                "Codex",
                "omp",
                "pi",
                "Cursor Agent",
                "OpenCode",
                "Gemini CLI",
                "Grok",
                "dsh",
            ]
        );

        let settings_both_ways_vendors: Vec<&str> = crate::agents::both_ways()
            .into_iter()
            .filter(|name| by_key(name).is_some())
            .collect();
        assert_eq!(
            settings_both_ways_vendors,
            vec![
                "Claude Code",
                "Codex",
                "omp",
                "pi",
                "OpenCode",
                "Gemini CLI",
                "Cursor Agent",
                "Grok",
            ]
        );
    }

    #[test]
    fn enum_bridges_and_delegated_lookups_agree_across_modules() {
        for product in Product::ALL {
            let vendor = VendorId::from(product);
            assert_eq!(Product::try_from(vendor), Ok(product));
            assert_eq!(product.name(), vendor.spec().display_name);
            assert_eq!(product.key(), vendor.spec().tui_binary);
            assert_eq!(product.binary(), vendor.spec().tui_binary);
            assert_eq!(product.keeps_files(), vendor.spec().keeps_local_session_files);
            assert_eq!(
                product.adapter(),
                Some((
                    vendor.spec().display_name,
                    vendor.spec().default_acp_command.expect("adapter command")
                ))
            );
            assert_eq!(crate::accounts::product_slug(product), vendor.spec().key);
            assert_eq!(crate::accounts::env_var(product), vendor.spec().config_env_var);
            assert_eq!(crate::accounts::product_named(vendor.spec().key), Some(product));
            assert_eq!(crate::accounts::product_named(vendor.spec().tui_binary), Some(product));
            assert_eq!(crate::accounts::product_named(vendor.spec().display_name), Some(product));
            for &bin in vendor.spec().binaries {
                assert_eq!(crate::accounts::product_named(bin), Some(product));
            }
        }

        for agent in crate::welcome::Agent::ALL {
            let vendor = VendorId::from(agent);
            assert_eq!(crate::welcome::Agent::from(vendor), agent);
            assert_eq!(agent.word(), vendor.spec().tui_binary);
            assert_eq!(agent.title(), vendor.spec().display_name);
        }

        for agent in crate::mcp_setup::Agent::ALL {
            let vendor = VendorId::from(agent);
            assert_eq!(crate::mcp_setup::Agent::try_from(vendor), Ok(agent));
            assert_eq!(agent.word(), vendor.spec().tui_binary);
            assert_eq!(agent.title(), vendor.spec().display_name);
        }

        for agent in crate::library::Agent::ALL {
            let vendor = VendorId::from(agent);
            assert_eq!(crate::library::Agent::try_from(vendor), Ok(agent));
            assert_eq!(agent.word(), vendor.spec().key);
            assert_eq!(agent.title(), vendor.spec().display_name);
        }

        assert_eq!(
            crate::handoff::terminal_with_prompt(Product::Claude, "claude", "fix it"),
            "claude 'fix it'"
        );
        assert_eq!(
            crate::handoff::terminal_with_prompt(Product::OpenCode, "opencode", "fix it"),
            "opencode --prompt 'fix it'"
        );
    }

    #[test]
    fn mcp_and_library_specs_round_trip_per_shape_and_per_agent_in_throwaway_home() {
        use crate::library::{Agent as LibAgent, Folders, Library, Server};
        use serde_json::{Value, json};

        // Vendors without MCP support have no shape or config path.
        for vendor in [VendorId::Grok, VendorId::Dsh] {
            let spec = vendor.spec();
            assert_eq!(spec.mcp_shape, None, "{vendor:?}");
            assert_eq!(spec.mcp_config_rel, None, "{vendor:?}");
            assert_eq!(spec.skills_subdir, None, "{vendor:?}");
            assert!(!spec.can_take_session_start_hint, "{vendor:?}");
            assert!(spec.prompt_folders.is_empty(), "{vendor:?}");
        }

        let temp = std::env::temp_dir().join(format!("cursio-vendors-mcp-lib-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&temp);
        std::fs::create_dir_all(&temp).unwrap();
        let home = temp.canonicalize().unwrap();

        // Seed each agent's folder and a native MCP config file that the agent itself would have written.
        for agent in LibAgent::ALL {
            std::fs::create_dir_all(agent.spec().default_home_in(&home)).unwrap();
        }
        std::fs::write(
            home.join(".claude.json"),
            r#"{"numStartups":2,"mcpServers":{"native-claude":{"type":"stdio","command":"claude-srv","args":["--v"]}}}"#,
        )
        .unwrap();
        std::fs::write(
            home.join(".codex/config.toml"),
            "model = \"o3\"\n\n[mcp_servers.native-codex]\ncommand = \"codex-srv\"\nargs = [\"--c\"]\n",
        )
        .unwrap();
        std::fs::write(
            home.join(".cursor/mcp.json"),
            r#"{"mcpServers":{"native-cursor":{"command":"cursor-srv","args":["--u"]}}}"#,
        )
        .unwrap();
        std::fs::write(
            home.join(".gemini/settings.json"),
            r#"{"theme":"Default","mcpServers":{"native-gemini":{"command":"gemini-srv","args":["--g"]}}}"#,
        )
        .unwrap();
        std::fs::write(
            home.join(".config/opencode/opencode.json"),
            r#"{"$schema":"https://opencode.ai/config.json","mcp":{"native-opencode":{"type":"local","command":["oc-srv","--o"],"enabled":true}}}"#,
        )
        .unwrap();
        std::fs::write(
            home.join(".omp/agent/mcp.json"),
            r#"{"mcpServers":{"native-omp":{"type":"stdio","command":"omp-srv","args":["--m"]}}}"#,
        )
        .unwrap();
        std::fs::write(
            home.join(".pi/agent/mcp.json"),
            r#"{"mcpServers":{"native-pi":{"command":"pi-srv","args":["--p"]}}}"#,
        )
        .unwrap();

        let folders = Folders::under(&home);
        let library = Library::at(home.join("library"));
        let mut stdio = Server::stdio("lib-stdio", "npx", &["-y", "srv-pkg"]);
        stdio.env.insert("API_TOKEN".into(), "tok-1".into());
        library.add_server(stdio, false).unwrap();
        let mut remote = Server::remote("lib-http", "https://mcp.example.com/v1");
        remote.headers.insert("Authorization".into(), "Bearer b-1".into());
        library.add_server(remote, false).unwrap();

        for (agent, expected_native, expected_shape) in [
            (LibAgent::Claude, "native-claude", McpConfigShape::StandardMcpServers { top_key: "mcpServers" }),
            (LibAgent::Codex, "native-codex", McpConfigShape::CodexToml),
            (LibAgent::Cursor, "native-cursor", McpConfigShape::StandardMcpServers { top_key: "mcpServers" }),
            (LibAgent::Gemini, "native-gemini", McpConfigShape::StandardMcpServers { top_key: "mcpServers" }),
            (LibAgent::OpenCode, "native-opencode", McpConfigShape::OpenCodeMcp),
            (LibAgent::Omp, "native-omp", McpConfigShape::StandardMcpServers { top_key: "mcpServers" }),
            (LibAgent::Pi, "native-pi", McpConfigShape::StandardMcpServers { top_key: "mcpServers" }),
        ] {
            assert_eq!(agent.spec().mcp_shape, Some(expected_shape), "{agent:?}");
            assert_eq!(crate::library_mcp::list_key(agent), expected_shape.top_key(), "{agent:?}");

            // 1. Read the native config via library_import::scan.
            let offer = crate::library_import::scan(agent, &folders, &library);
            assert_eq!(
                offer.servers.iter().map(|s| s.server.name.as_str()).collect::<Vec<_>>(),
                vec![expected_native],
                "import scan for {agent:?}"
            );

            // 2. Write both library servers into the agent's config and verify the resulting file & entries.
            let names = vec!["lib-stdio".to_string(), "lib-http".to_string()];
            let plan = crate::library_mcp::servers_plan(&library, &folders, agent, &names, false).unwrap();
            assert!(plan.changes(), "plan must change for {agent:?}");
            let lines = crate::library_mcp::apply(&library, &plan);
            assert!(lines.iter().all(|l| !l.bad), "apply failed for {agent:?}: {lines:?}");

            let mcp_path = folders.mcp_file(agent);
            let raw = std::fs::read_to_string(&mcp_path).unwrap();
            let entries: std::collections::BTreeMap<String, Value> =
                crate::library_mcp::read_entries(agent, Some(&raw)).unwrap().into_iter().collect();
            assert!(entries.contains_key(expected_native), "{agent:?} lost native entry");
            assert_eq!(
                entries.get("lib-stdio"),
                Some(&crate::library_mcp::entry_for(agent, &library.server("lib-stdio").unwrap())),
                "{agent:?} stdio entry mismatch"
            );
            assert_eq!(
                entries.get("lib-http"),
                Some(&crate::library_mcp::entry_for(agent, &library.server("lib-http").unwrap())),
                "{agent:?} remote entry mismatch"
            );

            match expected_shape {
                McpConfigShape::CodexToml => {
                    assert!(raw.starts_with("model = \"o3\"\n\n[mcp_servers.native-codex]\n"));
                    assert!(raw.contains("[mcp_servers.lib-stdio]\n"));
                    assert!(raw.contains("[mcp_servers.lib-http]\n"));
                    assert!(raw.contains("http_headers = { Authorization = \"Bearer b-1\" }"));
                }
                McpConfigShape::OpenCodeMcp => {
                    let parsed: Value = serde_json::from_str(&raw).unwrap();
                    assert_eq!(
                        parsed["mcp"]["lib-stdio"],
                        json!({"type":"local","command":["npx","-y","srv-pkg"],"enabled":true,"environment":{"API_TOKEN":"tok-1"}})
                    );
                    assert_eq!(
                        parsed["mcp"]["lib-http"],
                        json!({"type":"remote","url":"https://mcp.example.com/v1","enabled":true,"headers":{"Authorization":"Bearer b-1"}})
                    );
                }
                McpConfigShape::StandardMcpServers { top_key } => {
                    let parsed: Value = serde_json::from_str(&raw).unwrap();
                    let url_key = agent.spec().mcp_remote_url_key;
                    assert_eq!(parsed[top_key]["lib-http"][url_key], json!("https://mcp.example.com/v1"));
                    if agent.spec().mcp_entry_has_type {
                        assert_eq!(parsed[top_key]["lib-stdio"]["type"], json!("stdio"));
                        assert_eq!(parsed[top_key]["lib-http"]["type"], json!("http"));
                    } else {
                        assert!(parsed[top_key]["lib-stdio"].get("type").is_none());
                        assert!(parsed[top_key]["lib-http"].get("type").is_none());
                    }
                }
            }
        }

        let _ = std::fs::remove_dir_all(&home);
    }

    #[cfg(feature = "gui")]
    #[test]
    fn product_adapter_and_custom_acp_after_dash_dash_agree() {
        for product in Product::ALL {
            let chat = product.chat(Some("sess-1")).expect("chat command");
            assert_eq!(
                crate::workspace::Workspace::custom_acp_after_dash_dash_for_test(&chat),
                None,
                "Product::adapter and custom_acp_after_dash_dash drifted for {product:?}"
            );
            for &bin in product.spec().binaries {
                assert_eq!(
                    crate::workspace::Workspace::custom_acp_after_dash_dash_for_test(&format!(
                        "\"$CURSIO_BIN\" acp -- {bin}"
                    )),
                    None,
                    "binary {bin:?} of {product:?} must not be treated as custom ACP"
                );
            }
        }
    }
}
