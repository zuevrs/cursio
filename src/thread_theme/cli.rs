//! `cursio plugin theme`: share the look of a plugin's scenes as one file, look at a file, and add one. It is the way that needs no window, and the way that a script or an agent that was asked to has.
//!
//! `export` says what the file would hold and what is left behind (the code of the plugin) and writes nothing until it is told where the file goes (`--out`). `check` reads a file and says what it
//! holds and what is not in it, and writes nothing.
//! `import` does the same and writes nothing either until it is told `--yes`; and `--yes` is the person's to say: a command that runs in an agent's pane is told to say it in a terminal of the
//! person's own. Each verb is a function of the places it works in, so that a test runs it in folders of its own.

use super::export::{self, Request};
use super::file::{EXTENSION, MOST_FILE_BYTES};
use super::{import, lost, read};
use crate::control::Args;
use crate::plugin_customize::Places;
use crate::plugin_host::is_valid_plugin_id;
use crate::plugin_included::Roots;
use std::io::{Read as _, Write};
use std::path::{Path, PathBuf};

/// What a word of the command that is not a verb says.
const VERBS: &str = "export ID [--scene SCENE]... [--name TEXT] [--out FILE] [--force], check FILE, or import FILE [--yes]";

/// `cursio plugin theme ...` on this computer.
pub(crate) fn command(rest: &[String]) -> Result<i32, String> {
    let in_pane = crate::control::current_pane().is_some() || std::env::var_os("CURSIO_PANE").is_some();
    let (config, _) = crate::config::Config::load();
    run(rest, &Places::here(), &Roots::here(), config.thread_background.word(), in_pane, &mut std::io::stdout())
}

/// `command` in the places that are given: where the plugins are, what the person's Thread background is now (the note of a theme that is added keeps it), whether the call is made in an agent's
/// pane, and where the words go.
pub(crate) fn run(rest: &[String], places: &Places, roots: &Roots, background: &str, in_pane: bool, out: &mut dyn Write) -> Result<i32, String> {
    let Some((verb, rest)) = rest.split_first() else {
        return Err(format!("what to do with a theme? `cursio plugin theme {VERBS}`"));
    };
    match verb.as_str() {
        "export" => export_verb(rest, roots, out),
        "check" => look_at(rest, places, out, None),
        "import" => look_at(rest, places, out, Some((background, in_pane))),
        other => Err(format!("`{other}` is not a theme command: `cursio plugin theme {VERBS}`")),
    }
}

/// What a line says when a word of the person's goes into it: nothing that would bend the line.
fn shown(text: &str) -> String {
    crate::program_status::shown(text, 120)
}

fn said(error: std::io::Error) -> String {
    crate::io_words::why(&error)
}

fn export_verb(rest: &[String], roots: &Roots, out: &mut dyn Write) -> Result<i32, String> {
    let args = Args::read(rest, &["--force"], &["--scene", "--name", "--out"])?;
    let [id] = args.words.as_slice() else {
        return Err("which plugin? `cursio plugin theme export ID [--scene SCENE]... [--name TEXT] [--out FILE] [--force]`".to_string());
    };
    if !is_valid_plugin_id(id) {
        return Err(format!("`{}` is not a plugin id", shown(id)));
    }
    let dir = roots.folder(id);
    if !dir.join("plugin.toml").is_file() {
        return Err(format!("no plugin is called `{id}`"));
    }
    let scenes: Vec<String> = args.options(&["--scene"]).into_iter().map(str::to_string).collect();
    let built = export::build(&Request { id, dir: &dir, scenes: &scenes, name: args.option(&["--name"]) })?;
    let target: Option<PathBuf> = args.option(&["--out"]).map(PathBuf::from);
    if let Some(there) = target.as_deref().filter(|file| std::fs::symlink_metadata(file).is_ok() && !args.flag(&["--force"])) {
        return Err(format!("{} is already there: choose another name with --out, or say --force to replace it", there.display()));
    }
    // What the file holds and what stays behind is said first, whether or not a file is asked for: the person reads it before anything is written.
    let names: Vec<&str> = built.scenes.iter().map(|(_, name)| name.as_str()).collect();
    let _ = writeln!(
        out,
        "{id}: the theme \"{}\" has {} scene{} ({}) and {} picture{} ({})",
        shown(&built.name),
        built.scenes.len(),
        plural(built.scenes.len()),
        names.join(", "),
        built.pictures,
        plural(built.pictures),
        import::size(built.picture_bytes)
    );
    if built.stripped > 0 {
        let _ = writeln!(out, "{} bytes of what the pictures said of who made them and where were left out", built.stripped);
    }
    if !built.left_out.is_empty() {
        let _ = writeln!(out, "{}", lost::heading());
        for code in &built.left_out {
            let _ = writeln!(out, "  {}", lost::words(code));
        }
    }
    let Some(target) = target else {
        let _ = writeln!(out, "Nothing was written. Say where the file goes, for example --out {id}.{EXTENSION}");
        return Ok(0);
    };
    crate::atomic_file::write(&target, built.text.as_bytes(), crate::atomic_file::Mode::Usual).map_err(|error| format!("write {}: {}", target.display(), said(error)))?;
    let _ = writeln!(out, "Written to {}.", target.display());
    Ok(0)
}

fn plural(count: usize) -> &'static str {
    if count == 1 { "" } else { "s" }
}

/// `check` (`add` is none) and `import` (`add` is the background to keep in the note and whether the call is made in an agent's pane): the file is read and looked at, and said; it is added only
/// where `--yes` was said, by a person.
fn look_at(rest: &[String], places: &Places, out: &mut dyn Write, add: Option<(&str, bool)>) -> Result<i32, String> {
    let flags: &[&str] = if add.is_some() { &["--yes"] } else { &[] };
    let args = Args::read(rest, flags, &[])?;
    let [path] = args.words.as_slice() else {
        return Err(format!("which file? `cursio plugin theme {} FILE`", if add.is_some() { "import" } else { "check" }));
    };
    let bytes = read_file(Path::new(path))?;
    let checked = read::check(&bytes).map_err(|refusal| format!("{path} was not taken. {refusal}"))?;
    let plan = import::plan(checked, places)?;
    for line in import::summary(&plan) {
        let _ = writeln!(out, "{line}");
    }
    let Some((background, in_pane)) = add else {
        let _ = writeln!(out, "Nothing was written.");
        return Ok(0);
    };
    if !args.flag(&["--yes"]) {
        let _ = writeln!(out, "Nothing was added. Say it again with --yes to add it.");
        return Ok(0);
    }
    if in_pane {
        return Err("adding a theme is for you to say: run `cursio plugin theme import FILE --yes` in a terminal of your own, not in an agent's pane".to_string());
    }
    let added = import::apply(&plan, places, background)?;
    let _ = writeln!(
        out,
        "{}: added, switched off ({} scene{}, in {}). Look at it with the scenes in Settings, Appearance, Thread background; turn it on in Settings, Plugins.",
        added.id,
        added.scenes.len(),
        plural(added.scenes.len()),
        added.dir.display()
    );
    Ok(0)
}

/// The bytes of a theme file, as many as a theme file may have and one more, so that a file that is too big is told so and is never read whole.
fn read_file(path: &Path) -> Result<Vec<u8>, String> {
    let meta = std::fs::metadata(path).map_err(|error| format!("{}: {}", path.display(), crate::io_words::why_at(path, &error)))?;
    if !meta.is_file() {
        return Err(format!("{} is not a file", path.display()));
    }
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .and_then(|file| file.take(MOST_FILE_BYTES as u64 + 1).read_to_end(&mut bytes))
        .map_err(|error| format!("{}: {}", path.display(), crate::io_words::why_at(path, &error)))?;
    Ok(bytes)
}

#[cfg(test)]
#[path = "cli_tests.rs"]
mod tests;
