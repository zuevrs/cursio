//! The folders of one computer, for the tests of the window's half: a folder of plugins, a folder of data, and the approvals between them. Nothing here is the person's own folder.

use std::path::PathBuf;

use super::plan::Wanted;
use crate::plugin_host::{ApprovalStore, discover_one};
use crate::plugin_proto::LUAU_SINCE;
use crate::testkit::scratch::Scratch;

pub(crate) struct World {
    root: Scratch,
}

impl World {
    pub(crate) fn new(name: &str) -> World {
        let root = Scratch::new(name);
        root.create();
        std::fs::create_dir_all(root.join("plugins")).expect("the folder of plugins");
        std::fs::create_dir_all(root.join("data")).expect("the folder of data");
        World { root }
    }

    pub(crate) fn plugins(&self) -> PathBuf {
        self.root.join("plugins")
    }

    pub(crate) fn data(&self) -> PathBuf {
        self.root.join("data")
    }

    pub(crate) fn dir(&self, id: &str) -> PathBuf {
        self.plugins().join(id)
    }

    /// A plugin of kind `luau` called `id` that may fill places and has a panel, `board`, whose `init.luau` is `code`.
    pub(crate) fn plugin(&self, id: &str, code: &str) {
        self.plugin_with(id, code, "[\"places\"]");
    }

    /// The same with the capabilities that the manifest declares: `capabilities` is the text of the list.
    pub(crate) fn plugin_with(&self, id: &str, code: &str, capabilities: &str) {
        let manifest = format!(
            "id = \"{id}\"\nname = \"Plugin {id}\"\nversion = \"0.1.0\"\nkind = \"luau\"\ncapabilities = {capabilities}\nengines = {{ cursio = \"{LUAU_SINCE}\" }}\n\n[[panels]]\nid = \"board\"\ntitle = \"Board\"\n"
        );
        std::fs::create_dir_all(self.dir(id)).expect("the plugin's folder");
        std::fs::write(self.dir(id).join("plugin.toml"), manifest).expect("a manifest");
        self.write(id, "init.luau", code);
    }

    /// A file of the plugin's folder, written (or written again) with `text`.
    pub(crate) fn write(&self, id: &str, file: &str, text: &str) {
        let path = self.dir(id).join(file);
        std::fs::create_dir_all(path.parent().expect("a folder")).expect("the file's folder");
        std::fs::write(path, text).expect("a file of the plugin");
    }

    /// What the person's turning the plugin on writes on this computer: the manifest and the Luau files as they are now.
    pub(crate) fn approve(&self, id: &str) {
        let found = discover_one(id, &self.dir(id));
        let mut approvals = ApprovalStore::load(&self.data());
        approvals.approve(id, found.manifest_sha256.as_deref().expect("a manifest that reads"), "cli", 1);
        approvals.look_at_files(id, found.manifest_sha256.as_deref(), found.run_sha256.as_deref());
        approvals.save(&self.data()).expect("the approvals are kept");
    }

    /// What this computer asks to run: the plugins `enabled`, on a Cursio that reads the kind.
    pub(crate) fn wanted(&self, enabled: &[&str]) -> Wanted {
        Wanted {
            plugins_dir: self.plugins(),
            data_dir: self.data(),
            enabled: enabled.iter().map(|id| id.to_string()).collect(),
            safe_mode: false,
            running: LUAU_SINCE.to_string(),
        }
    }

    /// The plan for what is asked, with the approvals that are kept.
    pub(crate) fn plan(&self, enabled: &[&str]) -> super::plan::Plan {
        super::plan::plan(&self.wanted(enabled), ApprovalStore::load(&self.data()))
    }

    /// The log that the window wrote for the plugin `id`, or nothing.
    pub(crate) fn log(&self, id: &str) -> String {
        std::fs::read_to_string(crate::plugin_host::plugin_log_path(&self.data(), id)).unwrap_or_default()
    }
}
