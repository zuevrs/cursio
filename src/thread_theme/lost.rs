//! What a plugin does besides showing scenes, and so what a theme file made from it cannot carry: a theme file is pictures and scene settings, and the code, the program and the access of the plugin
//! it was made from stay where they are. The list is made before a file is written and shown again before one is added, so that nobody has to find out by the look that a chip or a command is
//! missing.
//!
//! Each thing is a short code that goes into the file (`left_out`), and `words` says it in the window's language. The codes are read from the manifest's own tables and, for Luau code, from the
//! text of its files (which places of the window it fills, by the names of those places): nothing of the code is run.

use crate::plugin_proto::{PLACE_COMPOSER_LINE, PLACE_PANE_CHIP, PLACE_PANE_MENU, PluginManifest};
use std::path::Path;

use super::file::MOST_LEFT_OUT;
use super::read::WINDOW_CHOICES;

/// The most files of Luau that are read, and the most bytes of them together: a plugin holds little code, and a folder that holds more is one code, which is what the list says of it.
const MOST_CODE_FILES: usize = 64;
const MOST_CODE_BYTES: u64 = 1 << 20;

/// The codes of what the plugin `manifest`, whose folder is `dir`, does besides showing scenes, in the order that `words` reads them: the code or the program first, then the places that it fills,
/// then what its manifest declares. Empty for a plugin that is a look and nothing else.
pub(crate) fn of_plugin(manifest: &PluginManifest, dir: &Path) -> Vec<String> {
    let mut codes: Vec<&'static str> = Vec::new();
    if manifest.is_luau() {
        codes.push("code");
    }
    if !manifest.run.is_empty() {
        codes.push("program");
    }
    if manifest.build.is_some() {
        codes.push("build");
    }
    if manifest.is_luau() {
        let text = luau_text(dir);
        for (word, code) in [(PLACE_PANE_CHIP, "chip"), (PLACE_COMPOSER_LINE, "line"), (PLACE_PANE_MENU, "menu"), ("cursio.panel", "panels")] {
            if text.contains(word) {
                codes.push(code);
            }
        }
    }
    let declared = [
        ("commands", !manifest.commands.is_empty()),
        ("rail", !manifest.rail.is_empty()),
        ("panels", !manifest.panels.is_empty()),
        ("fences", !manifest.fences.is_empty()),
        ("settings", manifest.settings.iter().any(|spec| !WINDOW_CHOICES.contains(&spec.key.as_str()))),
        ("pane_actions", !manifest.pane_actions.is_empty()),
        ("composer_actions", !manifest.composer_actions.is_empty()),
        ("openers", !manifest.openers.is_empty()),
        ("tools", !manifest.tools.is_empty()),
        ("cli", !manifest.cli.is_empty()),
        ("file_viewers", !manifest.file_viewers.is_empty()),
        ("messages", manifest.messages.is_some()),
        ("blocks", !manifest.blocks.is_empty()),
        ("sidebar_lists", !manifest.sidebar_lists.is_empty()),
        ("board_sections", !manifest.board_sections.is_empty()),
        ("message_actions", !manifest.message_actions.is_empty()),
        ("draft_transforms", !manifest.draft_transforms.is_empty()),
        ("checks_turns", manifest.checks_turns),
        ("access", manifest.capabilities.iter().any(|word| word != crate::plugin_host::places::PERMISSION)),
        ("other", !manifest.unknown.is_empty()),
    ];
    codes.extend(declared.into_iter().filter_map(|(code, held)| held.then_some(code)));
    let mut seen: Vec<&'static str> = Vec::new();
    for code in codes {
        if !seen.contains(&code) {
            seen.push(code);
        }
    }
    seen.into_iter().take(MOST_LEFT_OUT).map(str::to_string).collect()
}

/// The text of the Luau files of a plugin's folder (the folder itself and the folders one level below it), as far as `MOST_CODE_FILES` and `MOST_CODE_BYTES` go. A link is not followed.
fn luau_text(dir: &Path) -> String {
    let mut text = String::new();
    let (mut files, mut bytes) = (0usize, 0u64);
    let mut folders = vec![(dir.to_path_buf(), 0usize)];
    while let Some((folder, depth)) = folders.pop() {
        let Ok(entries) = std::fs::read_dir(&folder) else { continue };
        let mut entries: Vec<_> = entries.flatten().collect();
        entries.sort_by_key(|entry| entry.file_name());
        for entry in entries {
            let Ok(meta) = std::fs::symlink_metadata(entry.path()) else { continue };
            if meta.is_dir() && depth < 1 {
                folders.push((entry.path(), depth + 1));
            } else if meta.is_file() && entry.path().extension().is_some_and(|ending| ending == "luau") {
                files += 1;
                bytes += meta.len();
                if files > MOST_CODE_FILES || bytes > MOST_CODE_BYTES {
                    return text;
                }
                if let Ok(code) = std::fs::read_to_string(entry.path()) {
                    text.push_str(&code);
                    text.push('\n');
                }
            }
        }
    }
    text
}

/// What a code says, in the window's language. A code that this Cursio does not know (a file from a newer one) is said as something else that needs code, with the code as it is written.
pub(crate) fn words(code: &str) -> String {
    let words: &'static str = match code {
        "code" => tr!("Luau code that runs in the window"),
        "program" => tr!("A program that Cursio starts for the plugin"),
        "build" => tr!("A step that builds the plugin"),
        "chip" => tr!("Chips in the head of a pane"),
        "line" => tr!("A line under the composer"),
        "menu" => tr!("Items in the menu of a pane"),
        "panels" => tr!("Panels"),
        "commands" => tr!("Commands in the palette"),
        "rail" => tr!("Items in the rail"),
        "fences" => tr!("Drawing of fenced blocks in messages"),
        "settings" => tr!("Settings that the plugin's own code answers"),
        "pane_actions" => tr!("Actions in the head of a pane"),
        "composer_actions" => tr!("Actions at the composer"),
        "openers" => tr!("Ways to open a file"),
        "tools" => tr!("Tools that agents can call"),
        "cli" => tr!("Commands of the cursio command line"),
        "file_viewers" => tr!("Viewers for files"),
        "messages" => tr!("The way messages are drawn"),
        "blocks" => tr!("Blocks that the plugin draws in answers"),
        "sidebar_lists" => tr!("Lists of Threads for the side of the window"),
        "board_sections" => tr!("Sections of the Board"),
        "message_actions" => tr!("Actions on selected words and on messages"),
        "draft_transforms" => tr!("Rewrites of the draft"),
        "checks_turns" => tr!("Checks of what an agent did in a turn"),
        "access" => tr!("The access that the plugin asked for"),
        "other" => tr!("Other parts that this Cursio does not know"),
        _ => return tr_f!("Something else that needs code ({code})", code = crate::program_status::shown(code, 40)),
    };
    words.to_string()
}

/// The line that goes before the list wherever it is shown: what the list is.
pub(crate) fn heading() -> String {
    tr!("Not in the file, because it needs code, and a theme file carries none:").to_string()
}

#[cfg(test)]
#[path = "lost_tests.rs"]
mod tests;
