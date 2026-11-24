//! What `kind = "luau"` of `plugin.toml` may say (b2707): a plugin that is Luau code and no program.
//!
//! A Luau plugin runs inside the window, so the host starts no process for it and its manifest has no `run` and no `build`: the code is the files of its own folder, started from `init.luau`
//! (`LUAU_ENTRY`) and with whatever other `.luau` files of the folder that code loads. The manifest may hold every other table that a plugin may, for the code to answer; which of them an
//! engine answers is the engine's, and this module only keeps the manifest from naming a program. What the manifest says is checked here in the words of its other tables (`line N: ...`); the files
//! are looked at where they are read (`luau_files`: the entry is there, the folder is held, and every `.luau` file is pinned by the approval).
//!
//! A manifest of this kind names, in `engines.cursio`, the Cursio that first reads it (`LUAU_SINCE`). A Cursio that does not know the kind would ignore the key and then fail to read a plugin with
//! no `run`, so its turn-on refuses the plugin by the lowest build the manifest names (`needs::turn_on_refusal`), in words that say which Cursio it needs; and this one refuses a manifest of the
//! kind that does not name that build, so that no manifest it accepts can slip past an older one (the way `[[backgrounds]]` does it: `backgrounds`). Both are pinned in `luau_kind_tests`.
//!
//! The code runs in a window (`luau_window`): a build that has no window to run it in, the session server of a computer that has none, lists a Luau plugin that is turned on as `Failed` and says so
//! (`NO_ENGINE`), and nothing of it is run or started in its name.

use super::*;

/// What the plugin's card says in a build that has no engine to run Luau code (it has no window): the plugin is on and approved, and nothing of it can run here.
pub const NO_ENGINE: &str = "this build of Cursio has no window to run Luau code in, so the plugin cannot run here";

/// What a manifest of kind `luau` may say: no `run` and no `build` (it is code, not a program), and the Cursio that reads it named in `engines.cursio`. A manifest of another kind is not looked at.
pub(super) fn check(manifest: &PluginManifest, raw: &str) -> Result<(), String> {
    if manifest.kind != PluginKind::Luau {
        return Ok(());
    }
    if !manifest.run.is_empty() {
        let line = line_of(raw, "run");
        return Err(format!("line {line}: a plugin of kind `luau` has no `run`: its code runs in the window and no program is started (take `run` out, or make it a plugin of kind `process`)"));
    }
    if manifest.build.is_some() {
        let line = line_of(raw, "build");
        return Err(format!("line {line}: a plugin of kind `luau` has no `build`: its code runs as it is (take `build` out, or make it a plugin of kind `process`)"));
    }
    let named = manifest.engines.cursio.as_deref();
    if named.is_none_or(|needs| crate::update_version::is_newer(needs, LUAU_SINCE)) {
        let line = line_of(raw, "kind");
        let said = named.map(|needs| format!(" (it names {})", shown(needs, 40))).unwrap_or_default();
        return Err(format!(
            "line {line}: `kind = \"luau\"` needs `engines.cursio = \"{LUAU_SINCE}\"` or newer: a Cursio that does not know Luau would ignore the key, and fail to read a plugin that has no `run`{said}"
        ));
    }
    Ok(())
}

/// What a Luau plugin's files add to the manifest's own words: the files are looked at, and `line N:` is the line of `kind`, which is what makes the folder a Luau plugin's. The digest is what an
/// approval pins beside the manifest's hash (`luau_files::pin`).
pub fn pin_of_folder(raw: &str, dir: &Path) -> Result<String, String> {
    luau_files::pin(dir).map_err(|why| format!("line {}: {why}", line_of(raw, "kind")))
}
