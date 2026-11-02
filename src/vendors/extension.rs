//! The extension of Cursio's that an agent loads from a folder of its own (`plugins.rs`; `build121_one_card_per_agent`, C5): pi's
//! `extensions/cursio.ts` and OpenCode's `plugins/cursio.js` are the two there are. A card that has one says where the agent keeps its things and
//! what the file says, and `cursio hooks install` puts it there; a card that has none says `None` and is not one of `plugins::Which`.

/// What a card says of its agent's extension.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Extension {
    /// What the file says, with the mark of Cursio's on its first line (the `include_str!` of a file of `extensions/`).
    pub source: &'static str,
    /// The variable of the environment that names the agent's folder outright (`PI_CODING_AGENT_DIR`), where it has one.
    pub folder_var: Option<&'static str>,
    /// The folder that the freedesktop way (`XDG_CONFIG_HOME`) puts the agent's things in, where the agent obeys it (`opencode`).
    pub xdg_subdir: Option<&'static str>,
    /// The agent's folder under the home folder when nothing moves it: `.pi/agent`, `.config/opencode`.
    pub home_rel: &'static [&'static str],
    /// The file of Cursio's, in the agent's folder: `extensions/cursio.ts`, `plugins/cursio.js`.
    pub file_rel: &'static [&'static str],
    /// What the agent calls such files, for the words of the hooks command: `extensions`, `plugins`.
    pub noun: &'static str,
    /// When a program that is running reads such files again, for the words said after `install`.
    pub when_read: &'static str,
}

impl Extension {
    /// What says nothing: the answer for a card that has no extension, which a `plugins::Which` is never made of.
    pub const NONE: Extension =
        Extension { source: "", folder_var: None, xdg_subdir: None, home_rel: &[], file_rel: &[], noun: "", when_read: "" };
}
