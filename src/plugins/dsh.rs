//! Cursio's plugin for dsh, the DeepSeek Harness. dsh has no hook that runs a command, so there is no settings file to
//! put one in: its home has a `cordis.patch.yml` that every profile of it reads on top of its own, and a row of that
//! file can insert a plugin that is a file. `cursio hooks install dsh` writes the plugin (`extensions/dsh.mjs`) beside
//! that file and adds one block to it that names the plugin; `uninstall` takes both out again.
//!
//! The patch file is the owner's. What is in it stays as it was (comments, order, the other rows) and what Cursio
//! added sits between two comments that say so, so that it can be found and taken out. A file that is not a plain
//! list of rows is not touched at all, and what to do by hand is said.

use super::is_ours;
use crate::procinfo;
use std::path::PathBuf;

/// The plugin, as it is written beside the patch file. A `static`, so that the program holds its text once (a `const` is copied into each
/// unit of the compiler that reads it).
pub static PLUGIN: &str = include_str!("../../extensions/dsh.mjs");
/// Its file in dsh's home. The patch names it `./cursio-status.mjs`, which dsh reads as beside the patch file.
pub const PLUGIN_FILE: &str = "cursio-status.mjs";
/// The patches that every profile of dsh reads, in its home.
pub const PATCH_FILE: &str = "cordis.patch.yml";

const BEGIN: &str = "# cursio-dsh begin";
const END: &str = "# cursio-dsh end";

/// Whether a file of the plugin's name is Cursio's: it says so on its first line.
pub fn plugin_is_ours(text: &str) -> bool {
    is_ours(text)
}

/// Whose a file of the plugin's name is, against the plugin that this Cursio writes: another Cursio's is put right when asked, and one that a person changed is theirs.
pub(crate) fn whose(text: &str) -> super::Mine {
    super::mine(text, PLUGIN)
}

/// dsh's home, the way dsh finds it: the folder `DSH_HOME` names (`~` is the user's home, a folder that is not
/// absolute is from where this runs), or `~/.dsh`.
pub fn folder() -> PathBuf {
    folder_from(std::env::var("DSH_HOME").ok().as_deref(), procinfo::home(), std::env::current_dir().ok())
}

fn folder_from(given: Option<&str>, home: Option<PathBuf>, here: Option<PathBuf>) -> PathBuf {
    let home = home.unwrap_or_default();
    let Some(given) = given.filter(|given| !given.trim().is_empty()) else {
        return home.join(".dsh");
    };
    let path = match crate::os_paths::tilde_below(given) {
        Some(rest) => crate::os_paths::below(&home, rest),
        None if given == "~" => home,
        None => PathBuf::from(given),
    };
    if path.is_absolute() { path } else { here.unwrap_or_default().join(path) }
}

/// The lines Cursio adds to the patch file, after `indent` (the way the rows of the owner's list are indented).
fn block_at(indent: &str) -> String {
    format!(
        "{indent}{BEGIN}: what tells Cursio how dsh is; `cursio hooks uninstall dsh` takes this block out\n\
         {indent}- insert:\n\
         {indent}    - id: cursio-status\n\
         {indent}      name: ./{PLUGIN_FILE}\n\
         {indent}{END}\n"
    )
}

/// What `cursio hooks install dsh` adds to the patch file.
pub fn block() -> String {
    block_at("")
}

/// What a patch file is like, as far as adding to it goes.
enum Shape {
    /// Nothing but comments and blank lines, or nothing at all.
    Blank,
    /// A list in block style, whose rows begin with a dash after this much indent.
    List(String),
    /// `[]`, a list of nothing, on the line of this number.
    Empty(usize),
}

fn shape(text: &str) -> Result<Shape, String> {
    let mut found: Option<Shape> = None;
    let mut started = false;
    for (at, line) in text.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        // A document of its own: the one that is meant, when `---` is the first thing there is.
        if line.starts_with("---") || line.starts_with("...") {
            if started || trimmed != "---" {
                return Err("has more than one YAML document, and Cursio cannot tell which one dsh reads".into());
            }
            started = true;
            continue;
        }
        started = true;
        match &found {
            None if trimmed == "[]" => found = Some(Shape::Empty(at)),
            None if trimmed == "-" || trimmed.starts_with("- ") => {
                let indent: String = line.chars().take_while(|ch| ch.is_whitespace()).collect();
                if indent.contains('\t') {
                    return Err("is indented with tabs, which YAML does not allow".into());
                }
                found = Some(Shape::List(indent));
            }
            None => {
                return Err(format!(
                    "is not a list of rows (`- insert: ...`) written one under the other, which is all Cursio adds a block to \
                     without rewriting the file; put the block that `cursio hooks dsh` shows in by hand (line {})",
                    at + 1
                ));
            }
            Some(Shape::Empty(_)) => return Err("has `[]` and more after it".into()),
            Some(_) => {}
        }
    }
    Ok(found.unwrap_or(Shape::Blank))
}

/// The lines of Cursio's block, first and last, when the text has it. A block that begins and does not end (or is
/// there twice) is a file somebody has been at, and is said.
fn marked(text: &str) -> Result<Option<(usize, usize)>, String> {
    let begins: Vec<usize> = text.lines().enumerate().filter(|(_, line)| line.trim_start().starts_with(BEGIN)).map(|(at, _)| at).collect();
    let ends: Vec<usize> = text.lines().enumerate().filter(|(_, line)| line.trim() == END).map(|(at, _)| at).collect();
    match (begins.as_slice(), ends.as_slice()) {
        ([], []) => Ok(None),
        ([first], [last]) if first < last => Ok(Some((*first, *last))),
        _ => Err(format!(
            "has the line that begins Cursio's block (`{BEGIN}`) and not, once, the one that ends it (`{END}`): \
             take what is between them out by hand, and `cursio hooks install dsh` puts it back"
        )),
    }
}

/// Whether the patch file has Cursio's block.
pub fn has(text: Option<&str>) -> Result<bool, String> {
    Ok(marked(text.unwrap_or(""))?.is_some())
}

/// The patch file with Cursio's block added after what is there (the file as it was otherwise, to the byte), or
/// `None` when it has the block already.
pub fn add(text: Option<&str>) -> Result<Option<String>, String> {
    let text = text.unwrap_or("");
    if marked(text)?.is_some() {
        return Ok(None);
    }
    let (mut kept, indent) = match shape(text)? {
        Shape::Blank if text.trim().is_empty() => (String::new(), String::new()),
        Shape::Blank => (text.to_string(), String::new()),
        Shape::List(indent) => (text.to_string(), indent),
        // `[]` is a list of nothing: the block is its place.
        Shape::Empty(line) => (text.split_inclusive('\n').enumerate().filter(|(at, _)| *at != line).map(|(_, row)| row).collect(), String::new()),
    };
    if !kept.is_empty() {
        if !kept.ends_with('\n') {
            kept.push('\n');
        }
        // A blank line between, which `remove` takes out with the block.
        kept.push('\n');
    }
    kept.push_str(&block_at(&indent));
    Ok(Some(kept))
}

/// The patch file with Cursio's block taken out, and the blank line `add` put before it, or `None` when it has no
/// block. What is left may be nothing but comments, which dsh does not start with (a patch file must be a list), so
/// `[]` is put in: an empty text is left empty, for the file to be removed.
pub fn remove(text: Option<&str>) -> Result<Option<String>, String> {
    let Some(text) = text else { return Ok(None) };
    let Some((first, last)) = marked(text)? else { return Ok(None) };
    let rows: Vec<&str> = text.split_inclusive('\n').collect();
    let from = if first > 0 && rows[first - 1].trim().is_empty() { first - 1 } else { first };
    let mut left = rows[..from].concat();
    left.push_str(&rows[last + 1..].concat());
    if matches!(shape(&left), Ok(Shape::Blank)) {
        if left.trim().is_empty() {
            return Ok(Some(String::new()));
        }
        if !left.ends_with('\n') {
            left.push('\n');
        }
        left.push_str("[]\n");
    }
    Ok(Some(left))
}

/// What `cursio hooks dsh` says: what is put where, and the plugin whole.
pub fn explain() -> String {
    let home = folder();
    format!(
        "dsh: the DeepSeek Harness runs no command on its events, so Cursio gives it a plugin that listens to what its\n\
         agent loop does (a turn begins, it asks you, it is done, an error) and tells the pane. `cursio hooks install dsh`\n\
         writes the plugin to {plugin} and adds this block to {patch}, which dsh reads for every\n\
         profile (what is in that file stays as it was; `uninstall` takes the block and the plugin out again):\n\n{block}\n\
         It does nothing where CURSIO_BIN is not set, which is anywhere but a pane of Cursio, and under `--profile acp`\n\
         (Cursio's chat speaks ACP to dsh, and knows how it is by that). The plugin, which begins with the line that\n\
         `cursio hooks uninstall` knows it by:\n\n{PLUGIN}",
        plugin = crate::install::shown(&home.join(PLUGIN_FILE)),
        patch = crate::install::shown(&home.join(PATCH_FILE)),
        block = block(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const OWNERS: &str = "# my patches\n- insert:\n    - id: mine\n      name: ./mine.mjs\n\n# keep this\n- remove: [other]\n";

    #[test]
    fn the_plugin_is_cursios_and_says_so_on_its_first_line() {
        assert!(PLUGIN.lines().next().unwrap().contains("cursio-extension:"));
        assert!(plugin_is_ours(PLUGIN));
        assert!(!plugin_is_ours("export const name = 'mine'\n"));
        // What the patch names is the file that is written.
        assert!(block().contains(&format!("name: ./{PLUGIN_FILE}")));
    }

    #[test]
    fn the_block_goes_after_what_the_owner_wrote_and_comes_out_with_nothing_else_changed() {
        let added = add(Some(OWNERS)).unwrap().unwrap();
        assert!(added.starts_with(OWNERS), "what was there is kept to the byte");
        assert_eq!(&added[OWNERS.len()..], format!("\n{}", block()), "a blank line, and the block");
        assert_eq!(has(Some(&added)), Ok(true));
        assert_eq!(remove(Some(&added)).unwrap().as_deref(), Some(OWNERS), "out again, as it was");
        // Twice is once.
        assert_eq!(add(Some(&added)), Ok(None));
        // A file that ends in the middle of a line gets its line ended first, and is as it was but for that.
        let rough = add(Some("- remove: [a]")).unwrap().unwrap();
        assert!(rough.starts_with("- remove: [a]\n\n# cursio-dsh begin"), "{rough}");
        assert_eq!(remove(Some(&rough)).unwrap().as_deref(), Some("- remove: [a]\n"));
        // What has no block has nothing to take out.
        assert_eq!(remove(Some(OWNERS)), Ok(None));
        assert_eq!(remove(None), Ok(None));
    }

    #[test]
    fn a_missing_or_blank_file_becomes_the_block_and_goes_again_when_nothing_else_is_in_it() {
        let made = add(None).unwrap().unwrap();
        assert_eq!(made, block());
        assert_eq!(remove(Some(&made)).unwrap().as_deref(), Some(""), "nothing left: the file is for removing");
        assert_eq!(add(Some("\n \n")).unwrap().unwrap(), block());
    }

    #[test]
    fn the_file_dsh_reads_is_never_left_a_comment_that_is_not_a_list() {
        // A file of comments only is not a list, and dsh does not start with one: with the block it is.
        let added = add(Some("# nothing yet\n")).unwrap().unwrap();
        assert!(added.starts_with("# nothing yet\n\n# cursio-dsh begin"), "{added}");
        // And taking the block out puts `[]` where a list has to be.
        assert_eq!(remove(Some(&added)).unwrap().as_deref(), Some("# nothing yet\n[]\n"));
        // `[]` is a list of nothing: the block takes its place, the comments around it stay.
        let added = add(Some("# mine\n[]\n# more\n")).unwrap().unwrap();
        assert!(!added.contains("[]"), "{added}");
        assert!(added.starts_with("# mine\n# more\n\n# cursio-dsh begin"), "{added}");
        // A document marker on top is kept.
        assert!(add(Some("---\n- remove: [a]\n")).unwrap().unwrap().starts_with("---\n- remove: [a]\n\n# cursio"));
    }

    #[test]
    fn a_list_that_is_indented_gets_a_block_that_is_indented_the_same() {
        let theirs = "  - remove: [a]\n  - remove: [b]\n";
        let added = add(Some(theirs)).unwrap().unwrap();
        assert!(added.contains("\n  - insert:\n      - id: cursio-status\n        name: ./cursio-status.mjs\n"), "{added}");
        assert_eq!(remove(Some(&added)).unwrap().as_deref(), Some(theirs));
    }

    #[test]
    fn what_is_not_a_plain_list_is_left_alone_and_the_way_to_do_it_by_hand_is_said() {
        for odd in ["insert: []\n", "[- remove: a]\n", "{a: 1}\n", "[{insert: []}]\n", "just words\n", "[]\n- insert: []\n", "- a: 1\n---\n- b: 2\n", "\t- a: 1\n"] {
            let why = add(Some(odd)).unwrap_err();
            assert!(!why.is_empty(), "{odd:?}");
        }
        assert!(add(Some("a: 1\n")).unwrap_err().contains("cursio hooks dsh"));
    }

    #[test]
    fn a_block_somebody_cut_in_half_is_said_and_neither_added_to_nor_taken_out() {
        for cut in [
            "# cursio-dsh begin: x\n- insert: []\n",
            "- insert: []\n# cursio-dsh end\n",
            "# cursio-dsh end\n# cursio-dsh begin: x\n",
            "# cursio-dsh begin: a\n# cursio-dsh end\n# cursio-dsh begin: b\n# cursio-dsh end\n",
        ] {
            assert!(add(Some(cut)).unwrap_err().contains("cursio-dsh"), "{cut:?}");
            assert!(remove(Some(cut)).is_err(), "{cut:?}");
            assert!(has(Some(cut)).is_err(), "{cut:?}");
        }
    }

    #[test]
    fn dsh_home_is_found_the_way_dsh_finds_it() {
        let (home, here) = (Some(PathBuf::from("/h")), Some(PathBuf::from("/w")));
        let at = |given: Option<&str>| folder_from(given, home.clone(), here.clone());
        assert_eq!(at(None), PathBuf::from("/h/.dsh"));
        assert_eq!(at(Some("")), PathBuf::from("/h/.dsh"));
        assert_eq!(at(Some("  ")), PathBuf::from("/h/.dsh"), "blank is not given");
        assert_eq!(at(Some("/x/dsh")), PathBuf::from("/x/dsh"));
        assert_eq!(at(Some("~")), PathBuf::from("/h"));
        assert_eq!(at(Some("~/store")), PathBuf::from("/h/store"));
        assert_eq!(at(Some("rel/dsh")), PathBuf::from("/w/rel/dsh"));
    }
}
