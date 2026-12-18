//! The words that wait in the composer when a plugin is to be changed with an agent: an unsent draft that the person reads, finishes and sends.
//!
//! It points at the copy and at nothing else: the original's folder is not named, so an agent that follows the draft has no reason to look there. It names what a plugin may use, from the tables that
//! the host itself holds (`plugin_host::places::TABLE`), and the guide that says how (`cursio plugin --skill`); and where the plugin holds something that an agent cannot change (a program that is
//! only built, with no source beside it), it says so before the agent finds out the hard way.

use super::copy::Left;
use crate::plugin_host::places;
use crate::plugin_proto::PluginManifest;
use std::fs;
use std::path::Path;

/// What a plugin is made of, as far as an agent can change it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Source {
    /// Luau code that the window runs in its own sandbox, and the scenes beside it.
    Luau,
    /// Scenes and words only: no code at all.
    Scenes,
    /// A program, with its source in the folder (a script, or code that a build turns into the program).
    Program,
    /// A program that is only built: its file is there and nothing that it was made from. What can still be changed is what the manifest and the scenes hold.
    Built { file: String },
    /// Luau code that also draws a file for the menu `Open with` (`[[file_viewers]]`): all that `Luau` is, and the functions `view_ID` that the manifest names, which are given the one file that is opened.
    LuauViewers,
}

/// Whether the start of a file is the start of a program that a system runs by itself (an ELF, a Mach-O or a Windows program), and no script and no text.
fn is_machine_code(start: &[u8]) -> bool {
    matches!(start, [0x7f, b'E', b'L', b'F', ..] | [0xcf | 0xce, 0xfa, 0xed, 0xfe, ..] | [0xfe, 0xed, 0xfa, 0xcf | 0xce, ..] | [0xca, 0xfe, 0xba, 0xbe, ..] | [b'M', b'Z', ..])
}

/// Whether the folder holds a file that a program could have been made from: what an agent would have to change. A look goes a few folders down and no further.
fn has_source(dir: &Path, depth: usize) -> bool {
    const ENDINGS: [&str; 14] = ["rs", "c", "cc", "cpp", "go", "py", "js", "mjs", "ts", "swift", "zig", "java", "rb", "sh"];
    let Ok(entries) = fs::read_dir(dir) else { return false };
    entries.flatten().any(|entry| {
        let path = entry.path();
        if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            return depth < 4 && !entry.file_name().to_string_lossy().starts_with('.') && has_source(&path, depth + 1);
        }
        path.extension().and_then(|extension| extension.to_str()).is_some_and(|extension| ENDINGS.contains(&extension))
    })
}

/// What the plugin whose manifest is `manifest` and whose folder is `dir` is made of.
pub(crate) fn source_of(manifest: &PluginManifest, dir: &Path) -> Source {
    if manifest.is_luau() {
        return if manifest.file_viewers.is_empty() { Source::Luau } else { Source::LuauViewers };
    }
    let Some(program) = manifest.run.first() else { return Source::Scenes };
    let file = dir.join(program);
    let machine = !Path::new(program).is_absolute()
        && fs::File::open(&file).ok().is_some_and(|mut open| {
            use std::io::Read as _;
            let mut start = [0u8; 4];
            open.read(&mut start).is_ok_and(|read| is_machine_code(&start[..read]))
        });
    if machine && manifest.build.is_none() && !has_source(dir, 0) {
        return Source::Built { file: program.clone() };
    }
    Source::Program
}

/// What a plugin that runs in the window may use, from the tables that the host holds, and what it may not. A plugin that already draws files with viewers may go on with them: the one file that is
/// opened with a viewer is given to it, and no other file is.
fn luau_line(places: &[&str], viewers: bool) -> String {
    let (own, files) = if viewers {
        ("the file viewers it already has (`[[file_viewers]]`, the functions `view_ID`, each given the one file that the person opens), ", "other files")
    } else {
        ("", "files")
    };
    format!(
        "Read `cursio plugin --skill` first and use only what it lists: scenes in `[[backgrounds]]` with pictures from the folder, the places {} (`cursio.place`), `cursio.panel`, {own}and nothing that reads {files}, the network, a shell, a transcript or another agent.",
        places.join(", ")
    )
}

/// The draft for a new look that was made from the template of `cursio plugin new ID --luau`: the plugin is called `name` and its folder is `dir`. It ends where the person's own words begin.
pub(crate) fn new_look(name: &str, dir: &Path) -> String {
    let places: Vec<&str> = places::TABLE.iter().map(|place| place.id).collect();
    [
        format!("Make the Cursio plugin \"{name}\" in `{}` into the look for the window that I describe. It works already, as a template: read its `README.md` first. Change files in that folder only.", dir.display()),
        luau_line(&places, false),
        format!("Check it with `cursio plugin check {}` (it starts no program). I will look at it and turn it on myself.", dir.display()),
        "I want it to ".to_string(),
    ]
    .join("\n")
}

/// The draft for changing the copy that is called `name`, whose folder is `dir`, made from the plugin that is called `original`. It ends where the person's own words begin.
pub(crate) fn prompt(name: &str, dir: &Path, original: &str, source: &Source, left_out: &Left) -> String {
    let places: Vec<&str> = places::TABLE.iter().map(|place| place.id).collect();
    let mut lines = vec![format!(
        "Change the Cursio plugin \"{name}\" in `{}`, a personal copy of \"{original}\". Change files in that folder only.",
        dir.display()
    )];
    lines.push(match source {
        Source::Luau | Source::Scenes => luau_line(&places, false),
        Source::LuauViewers => luau_line(&places, true),
        Source::Program | Source::Built { .. } => "Read `cursio plugin --skill` first and use only what it lists: the plugin's manifest, its scenes, and its protocol over standard input and output.".to_string(),
    });
    lines.push(format!("Check it with `cursio plugin check {}` (it starts no program). I will look at it and turn it on myself.", dir.display()));
    match source {
        Source::Built { file } => lines.push(format!(
            "The program `{file}` is built and has no source in this folder, so leave it as it is and change only what `plugin.toml` and the files you can read hold."
        )),
        Source::Program => lines.push("A change to the program only runs after I review it and turn the plugin on.".to_string()),
        Source::Luau | Source::LuauViewers | Source::Scenes => {}
    }
    if let Some(first) = &left_out.first {
        lines.push(format!("{} file(s) were not copied (links, secrets and build output stay behind), the first is `{first}`.", left_out.count));
    }
    lines.push("I want it to ".to_string());
    lines.join("\n")
}
