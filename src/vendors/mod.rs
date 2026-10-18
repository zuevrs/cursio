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
