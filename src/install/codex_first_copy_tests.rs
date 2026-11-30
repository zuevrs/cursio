//! Codex's two files, `hooks.json` and `config.toml`, are changed by the install and again by the uninstall, and the copy that stays beside each is the file as the person had it before Cursio first changed
//! it, as the copy of every other agent's hooks is (`hooks_first_copy_tests`). A card that wrote with `change` made the copy again at every change (b4549's sweep).

use super::*;
use crate::testkit::scratch::Scratch;

/// Codex's hooks are in a file of JSON that Cursio writes in its own layout, and Codex is told to trust them in its `config.toml`, which the install and the uninstall both change. The two
/// copies that stay beside them are the person's own files before Cursio first touched them, and the uninstall that follows the install and the install after that must not take them over
/// (b4549's sweep: the card wrote with `change`, which makes the copy again at every change, where the hooks of the other cards keep the first).
#[test]
fn the_copies_beside_codex_hooks_and_config_are_the_files_as_the_person_had_them_after_the_uninstall_and_the_install_again() {
    use crate::vendors::codex::{codex_install, codex_uninstall};
    let root = Scratch::new("codex-first-copy");
    root.create();
    let (hooks, config) = (root.join("hooks.json"), root.join("config.toml"));
    let (mine_hooks, mine_config) = (r#"{"hooks": {"Stop": [{"hooks": [{"type": "command", "command": "say done"}]}]}}"#, "model = \"o3\"\n# my own note\n");
    std::fs::write(&hooks, mine_hooks).unwrap();
    std::fs::write(&config, mine_config).unwrap();
    for (what, install) in [("the install", true), ("the uninstall that follows it", false), ("the install that follows that", true)] {
        let (lines, problem) = if install { codex_install(&hooks, &config, false, true) } else { codex_uninstall(&hooks, &config, false) };
        assert_eq!(problem, None, "{what}: {lines:?}");
        assert_eq!(std::fs::read_to_string(backup_path(&hooks)).unwrap(), mine_hooks, "after {what} the copy of hooks.json is the file as the person had it");
        assert_eq!(std::fs::read_to_string(backup_path(&config)).unwrap(), mine_config, "after {what} the copy of config.toml is the file as the person had it");
    }
}
