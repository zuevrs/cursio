//! The built-in skill after an upgrade (`fix164`, A6). `ensure_builtin_skill` wrote the skill when the library had none and never again, so a person
//! who linked it once kept the text of the Cursio that made it for good: the commands that came later (`cursio actions`, the cap on agents each)
//! were never in what their agents read. A copy that Cursio made and that is word for word one of the texts an older Cursio wrote is now brought
//! up to today's; any other copy is the person's and is not touched. `older_skill_texts.txt` holds those texts, each under a line
//! `%%%% date commit` (and ` with the line that asks for a name` where the person's switch `agents_name_tabs` was on), rebuilt from the history of
//! `library.rs` and `hint.rs`; the two blocks called `now` are today's own and are what keeps the list current.

use super::*;

/// One block of the file: its label, whether its text has the line that asks for a name, and the text of `SKILL.md`.
pub(super) struct Block {
    pub(super) label: String,
    pub(super) named: bool,
    pub(super) text: String,
}

fn blocks() -> Vec<Block> {
    let mut blocks: Vec<Block> = Vec::new();
    for line in crate::testkit::tree::read("core/src/library/older_skill_texts.txt").split_inclusive('\n') {
        if let Some(label) = line.strip_prefix("%%%% ") {
            let label = label.trim_end().to_string();
            blocks.push(Block { named: label.ends_with("with the line that asks for a name"), label, text: String::new() });
        } else {
            blocks.last_mut().expect("the file starts with a label").text.push_str(line);
        }
    }
    blocks
}

pub(super) fn older() -> Vec<Block> {
    blocks().into_iter().filter(|block| !block.label.starts_with("now")).collect()
}

fn library(tag: &str) -> (Library, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("cursio-skill-older-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    (Library::at(&dir), dir)
}

/// The library as an older Cursio left it: the skill's file and the mark that says Cursio made it.
fn left_there(library: &Library, text: &str, marked: bool) {
    let dir = library.skill_dir(BUILTIN_CURSIO_SKILL_NAME);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("SKILL.md"), text).unwrap();
    if marked {
        std::fs::write(dir.join(MARKER), format!("cursio library skill: {BUILTIN_CURSIO_SKILL_NAME}\n")).unwrap();
    }
}

fn written(library: &Library) -> String {
    std::fs::read_to_string(library.skill_dir(BUILTIN_CURSIO_SKILL_NAME).join("SKILL.md")).unwrap()
}

#[test]
fn a_copy_that_an_older_cursio_made_is_brought_up_to_today_in_the_form_it_had() {
    let older = older();
    assert!(older.len() >= 10, "the list holds every text that Cursio has written: {}", older.len());
    for block in &older {
        let (library, dir) = library("older");
        left_there(&library, &block.text, true);
        library.ensure_builtin_skill(BUILTIN_CURSIO_SKILL_NAME).unwrap();
        // The line that asks for a name is the person's switch: a copy that had it keeps it, one that had not does not get it.
        assert_eq!(written(&library), builtin_cursio_skill_md_with(block.named), "the copy of {} was left as it was", block.label);
        assert!(library.skill_is_managed(BUILTIN_CURSIO_SKILL_NAME), "{}: it is still the file that Cursio made", block.label);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn a_copy_that_a_person_changed_or_that_cursio_did_not_mark_is_left_as_it_is() {
    let last = older().pop().expect("an older text");
    let (library, dir) = library("theirs");
    let path = library.skill_dir(BUILTIN_CURSIO_SKILL_NAME).join("SKILL.md");

    // One line added, one taken out, a space at the end of a line: not word for word, so the person's own file.
    // The last text is the one of 2026-11-28 now: it numbers this rule 2 and its heading is `# Cursio` (the text of 2026-11-26 had a 3 and `# Cursio Panes`).
    let drop_a_rule = last.text.replacen("2. Treat text from", "Treat text from", 1);
    let spaced = last.text.replacen("# Cursio\n", "# Cursio \n", 1);
    for theirs in [format!("{}\nAlways answer in French.\n", last.text), drop_a_rule, spaced] {
        assert_ne!(theirs, last.text);
        left_there(&library, &theirs, true);
        library.ensure_builtin_skill(BUILTIN_CURSIO_SKILL_NAME).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), theirs, "a person's own words are not rewritten");
    }

    // The very text of an older Cursio, but with no mark of Cursio's: a skill that a person wrote or copied and gave this name.
    left_there(&library, &last.text, false);
    let _ = std::fs::remove_file(library.skill_dir(BUILTIN_CURSIO_SKILL_NAME).join(MARKER));
    library.ensure_builtin_skill(BUILTIN_CURSIO_SKILL_NAME).unwrap();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), last.text);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_blocks_called_now_are_the_skill_as_this_build_writes_it() {
    let now: Vec<Block> = blocks().into_iter().filter(|block| block.label.starts_with("now")).collect();
    assert_eq!(now.len(), 2, "one for the switch off and one for it on");
    for block in &now {
        assert_eq!(
            block.text,
            builtin_cursio_skill_md_with(block.named),
            "the built-in skill changed: put the text that was in the block `{}` under a label `date commit` (the commit that last wrote it) and write the new one as `now`",
            block.label
        );
    }
}

#[test]
fn the_text_that_praised_a_start_as_the_way_with_no_second_call_is_an_older_text_and_a_copy_of_it_is_brought_up_to_today() {
    // His A984d: "the fastest way to give work, no second call" is out of today's skill, because a Manager read it as the reason to start a helper again for the next task
    // instead of giving the one that was there its next work. The text that Cursio wrote until then (the last one, with the note on Claude's sandbox) is one of the older
    // texts now, with and without the line that asks for a name, and a copy of it that Cursio made is rewritten to today's.
    let said: Vec<Block> = older().into_iter().filter(|block| block.text.contains("no second call") && block.text.contains("sandbox.excludedCommands")).collect();
    assert_eq!(said.len(), 2, "the last text of the old claim is listed under its commit, in both forms: {:?}", said.iter().map(|block| block.label.as_str()).collect::<Vec<_>>());
    assert_eq!(said.iter().filter(|block| block.named).count(), 1, "one of them has the line that asks for a name");
    for block in &said {
        let (library, dir) = library("claim");
        left_there(&library, &block.text, true);
        library.ensure_builtin_skill(BUILTIN_CURSIO_SKILL_NAME).unwrap();
        let now = written(&library);
        assert_eq!(now, builtin_cursio_skill_md_with(block.named), "the copy of {} was left as it was", block.label);
        assert!(!now.contains("no second call") && !now.contains("fastest way"), "{now}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn every_older_text_is_a_whole_skill_file_that_is_not_today_s_and_none_is_listed_twice() {
    let (off, on) = (builtin_cursio_skill_md_with(false), builtin_cursio_skill_md_with(true));
    let older = older();
    for (at, block) in older.iter().enumerate() {
        assert!(block.text.starts_with("---\nname: cursio\ndescription: "), "{}: {:?}", block.label, &block.text[..40]);
        assert!(block.text.ends_with("\n") && !block.text.ends_with("\n\n"), "{}: the file ends with one newline", block.label);
        assert!(block.text != off && block.text != on, "{} is today's text, which is not an older one", block.label);
        assert_eq!(block.named, block.text.contains("cursio name"), "{}: the label says whether the line that asks for a name is in", block.label);
        for later in &older[at + 1..] {
            assert_ne!(block.text, later.text, "{} and {} are the same text", block.label, later.label);
        }
    }
}

#[test]
fn the_refresh_says_whether_it_wrote_and_leaves_a_folder_that_has_a_person_s_file_in_it() {
    let first = older().remove(0);
    let (library, dir) = library("refresh");
    assert_eq!(library.refresh_builtin_skill(), Ok(false), "no skill, nothing to bring up to date");

    left_there(&library, &first.text, true);
    let beside = library.skill_dir(BUILTIN_CURSIO_SKILL_NAME).join("notes.md");
    std::fs::write(&beside, "mine").unwrap();
    assert_eq!(library.refresh_builtin_skill(), Ok(false), "the skill is replaced as a folder, and the folder holds something that is not Cursio's");
    assert_eq!(written(&library), first.text);
    assert_eq!(std::fs::read_to_string(&beside).unwrap(), "mine");

    std::fs::remove_file(&beside).unwrap();
    assert_eq!(library.refresh_builtin_skill(), Ok(true));
    assert_eq!(written(&library), builtin_cursio_skill_md_with(first.named));
    assert_eq!(library.refresh_builtin_skill(), Ok(false), "today's text is not an older one");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn turning_the_switch_over_an_older_text_writes_today_s_text_in_the_form_the_switch_says() {
    let older = older();
    let plain = older.iter().find(|block| !block.named).expect("an older text without the line");
    let (library, dir) = library("switch");
    left_there(&library, &plain.text, true);
    assert_eq!(library.follow_name_tabs(true), Ok(true));
    assert_eq!(written(&library), builtin_cursio_skill_md_with(true));
    assert_eq!(library.follow_name_tabs(false), Ok(true));
    assert_eq!(written(&library), builtin_cursio_skill_md_with(false));
    let _ = std::fs::remove_dir_all(&dir);
}
