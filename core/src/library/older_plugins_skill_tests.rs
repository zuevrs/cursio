//! The built-in plugin skill (`cursio-plugins`) after an upgrade. `ensure_builtin_skill` wrote it when the library had none and never again, so an agent that a person gave
//! it to once read "Cursio Plugins (Rust)" for good, and was told to write a Rust plugin for a person who asked for a Python one: the text of the first Cursio that had it.
//! A copy that Cursio made and that is word for word one of the texts an older Cursio wrote is now brought up to today's, as the `cursio` skill is (`older_skill_tests.rs`);
//! any other copy is the person's and is not touched. `older_plugins_skill_texts.txt` holds those texts, each under a line `%%%% date commit`, rebuilt from the history of
//! `library.rs`; the block called `now` is today's own and is what keeps the list current.

use super::*;

/// One block of the file: its label and the text of `SKILL.md`.
struct Block {
    label: String,
    text: String,
}

fn blocks() -> Vec<Block> {
    let mut blocks: Vec<Block> = Vec::new();
    for line in include_str!("older_plugins_skill_texts.txt").split_inclusive('\n') {
        if let Some(label) = line.strip_prefix("%%%% ") {
            blocks.push(Block { label: label.trim_end().to_string(), text: String::new() });
        } else {
            blocks.last_mut().expect("the file starts with a label").text.push_str(line);
        }
    }
    blocks
}

fn older() -> Vec<Block> {
    blocks().into_iter().filter(|block| !block.label.starts_with("now")).collect()
}

fn library(tag: &str) -> (Library, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("cursio-plugins-skill-older-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    (Library::at(&dir), dir)
}

/// The library as an older Cursio left it: the skill's file and the mark that says Cursio made it.
fn left_there(library: &Library, text: &str, marked: bool) {
    let dir = library.skill_dir(BUILTIN_CURSIO_PLUGINS_SKILL_NAME);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("SKILL.md"), text).unwrap();
    if marked {
        std::fs::write(dir.join(MARKER), format!("cursio library skill: {BUILTIN_CURSIO_PLUGINS_SKILL_NAME}\n")).unwrap();
    }
}

fn written(library: &Library) -> String {
    std::fs::read_to_string(library.skill_dir(BUILTIN_CURSIO_PLUGINS_SKILL_NAME).join("SKILL.md")).unwrap()
}

#[test]
fn a_plugin_skill_that_an_older_cursio_made_is_brought_up_to_today() {
    let older = older();
    assert!(older.len() >= 3, "the list holds the texts that Cursio has written: {}", older.len());
    for block in &older {
        let (library, dir) = library("older");
        left_there(&library, &block.text, true);
        library.ensure_builtin_skill(BUILTIN_CURSIO_PLUGINS_SKILL_NAME).unwrap();
        assert_eq!(written(&library), builtin_cursio_plugins_skill_md(), "the copy of {} was left as it was", block.label);
        assert!(library.skill_is_managed(BUILTIN_CURSIO_PLUGINS_SKILL_NAME), "{}: it is still the file that Cursio made", block.label);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn the_refresh_says_whether_it_wrote_the_file() {
    let (library, dir) = library("says");
    let last = older().pop().expect("an older text");
    left_there(&library, &last.text, true);
    assert_eq!(library.refresh_builtin_plugins_skill(), Ok(true), "an older text is written again");
    assert_eq!(library.refresh_builtin_plugins_skill(), Ok(false), "today's text is left");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_copy_that_a_person_changed_or_that_cursio_did_not_mark_or_that_has_a_file_beside_it_is_left_as_it_is() {
    let last = older().pop().expect("an older text");
    let (library, dir) = library("theirs");
    let folder = library.skill_dir(BUILTIN_CURSIO_PLUGINS_SKILL_NAME);
    let path = folder.join("SKILL.md");

    // One line added, one taken out, a space at the end of a line: not word for word, so the person's own file.
    let drop_a_rule = last.text.replacen("Rules & Limits:\n", "", 1);
    let spaced = last.text.replacen("# Cursio Plugins (Rust)\n", "# Cursio Plugins (Rust) \n", 1);
    for theirs in [format!("{}\nAlways answer in French.\n", last.text), drop_a_rule, spaced] {
        assert_ne!(theirs, last.text);
        left_there(&library, &theirs, true);
        library.ensure_builtin_skill(BUILTIN_CURSIO_PLUGINS_SKILL_NAME).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), theirs, "a person's own words are not rewritten");
    }

    // The very text of an older Cursio, but with no mark of Cursio's: a skill that a person wrote or copied and gave this name.
    left_there(&library, &last.text, false);
    let _ = std::fs::remove_file(folder.join(MARKER));
    library.ensure_builtin_skill(BUILTIN_CURSIO_PLUGINS_SKILL_NAME).unwrap();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), last.text);

    // The very text, marked, with a file of the person's beside it: replacing the folder would lose the file.
    left_there(&library, &last.text, true);
    std::fs::write(folder.join("notes.md"), "mine").unwrap();
    library.ensure_builtin_skill(BUILTIN_CURSIO_PLUGINS_SKILL_NAME).unwrap();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), last.text);
    assert_eq!(std::fs::read_to_string(folder.join("notes.md")).unwrap(), "mine");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_block_called_now_is_the_skill_as_this_build_writes_it() {
    let now: Vec<Block> = blocks().into_iter().filter(|block| block.label.starts_with("now")).collect();
    assert_eq!(now.len(), 1, "one block that is today's");
    assert_eq!(
        now[0].text,
        builtin_cursio_plugins_skill_md(),
        "the built-in plugin skill changed: put the text that was in the block `now` under a label `date commit` (the commit that last wrote it) and write the new one as `now`"
    );
}

#[test]
fn every_older_text_is_a_whole_skill_file_that_is_not_today_s_and_none_is_listed_twice() {
    let today = builtin_cursio_plugins_skill_md();
    let older = older();
    for (at, block) in older.iter().enumerate() {
        assert!(block.text.starts_with("---\nname: cursio-plugins\ndescription: "), "{}: {:?}", block.label, &block.text[..40]);
        assert!(block.text.ends_with('\n') && !block.text.ends_with("\n\n"), "{}: the file ends with one newline", block.label);
        assert!(block.text != today, "{} is today's text, which is not an older one", block.label);
        for later in &older[at + 1..] {
            assert_ne!(block.text, later.text, "{} and {} are the same text", block.label, later.label);
        }
    }
}
