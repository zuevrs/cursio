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
    /// The other form in which a newer line of the agent reads the same extension, where there is one (`FolderForm`).
    pub folder_form: Option<FolderForm>,
}

/// A form of the extension that is a folder of files and not one file: OpenCode 2 reads the part of a plugin that runs in its own screen only from a folder that has the part for its
/// server (`index.js`) beside it, and reads a plugin of one file for its server alone, which has no terminal to tell. Which of the two forms a program reads is a fact about the
/// program that is on the computer (`VendorHooks::extension_in_a_folder`), so a card has both and says, when asked, which one stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FolderForm {
    /// The folder, under the agent's own: `plugins/cursio`.
    pub folder_rel: &'static [&'static str],
    /// Each file in the folder by its name, with what it says (the mark of Cursio's on the first line of each).
    pub files: &'static [(&'static str, &'static str)],
}

impl Extension {
    /// What says nothing: the answer for a card that has no extension, which a `plugins::Which` is never made of.
    pub const NONE: Extension = Extension {
        source: "",
        folder_var: None,
        xdg_subdir: None,
        home_rel: &[],
        file_rel: &[],
        noun: "",
        when_read: "",
        folder_form: None,
    };
}
