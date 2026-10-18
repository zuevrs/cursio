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

use std::path::Path;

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
