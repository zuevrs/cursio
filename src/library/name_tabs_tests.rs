//! The built-in skill and the switch `agents_name_tabs` (`build105`, t1): the skill says the same as the note at the start of a session, with
//! the line that asks an agent to name its tab under it when the person turned the switch on, and a switch that is turned follows into the
//! file that agents read through their links, as far as the file is Cursio's own words.

use super::*;

fn library(tag: &str) -> (Library, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("cursio-skill-name-tabs-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    (Library::at(&dir), dir)
}

fn written(library: &Library) -> String {
    std::fs::read_to_string(library.skill_dir(BUILTIN_CURSIO_SKILL_NAME).join("SKILL.md")).unwrap()
}

#[test]
fn the_skill_with_the_naming_line_is_the_skill_and_one_line_more_and_still_short() {
    assert_eq!(builtin_cursio_skill_body(false), BUILTIN_CURSIO_SKILL_BODY, "off, the body is the one that was");
    assert_eq!(builtin_cursio_skill_md_with(false), builtin_cursio_skill_md());
    let on = builtin_cursio_skill_md_with(true);
    let off = builtin_cursio_skill_md();
    assert_eq!(on.replace(&format!("\n{}", crate::hint::NAME_LINE), ""), off, "the only difference is the one line under the note");
    assert!(on.contains(&format!("{}\n{}\n", crate::hint::WHERE_LINE, crate::hint::ACT_LINE)));
    assert!(on.contains(&format!("{}\n{}\n", crate::hint::SENDER_LINE, crate::hint::NAME_LINE)), "it stands under the note's five lines");
    assert_eq!(on.lines().count(), off.lines().count() + 1);
    assert!(on.lines().count() <= 25, "SKILL.md stays within 25 lines with its front-matter: {}", on.lines().count());
    assert!(!off.contains("cursio name"), "off, the skill does not ask for names");
}

#[test]
fn turning_the_switch_changes_the_skill_that_cursio_made_and_back() {
    let (library, dir) = library("follow");
    // No skill in the library yet: nothing is made by a switch.
    assert_eq!(library.follow_name_tabs(true), Ok(false));
    assert!(!library.skill_dir(BUILTIN_CURSIO_SKILL_NAME).exists());

    library.ensure_builtin_skill(BUILTIN_CURSIO_SKILL_NAME).unwrap();
    assert_eq!(written(&library), builtin_cursio_skill_md());
    assert_eq!(library.follow_name_tabs(false), Ok(false), "already as the switch says");

    assert_eq!(library.follow_name_tabs(true), Ok(true));
    assert_eq!(written(&library), builtin_cursio_skill_md_with(true));
    assert!(library.skill_is_managed(BUILTIN_CURSIO_SKILL_NAME), "it is still the file that Cursio made");
    assert_eq!(library.follow_name_tabs(true), Ok(false), "a second time changes nothing");

    assert_eq!(library.follow_name_tabs(false), Ok(true));
    assert_eq!(written(&library), builtin_cursio_skill_md(), "off, it is the old file again, byte for byte");
    let _ = std::fs::remove_dir_all(&dir);
}

// Mended to the new fact (fix164, A6): the name used to say that a text an older Cursio wrote is left as it is too, which was never tried here and
// is not true any more: a word-for-word older text is brought up to today's (`older_skill_tests.rs`). Only a person's own words stay.
#[test]
fn a_skill_that_a_person_changed_is_left_as_it_is() {
    let (library, dir) = library("theirs");
    library.ensure_builtin_skill(BUILTIN_CURSIO_SKILL_NAME).unwrap();
    let path = library.skill_dir(BUILTIN_CURSIO_SKILL_NAME).join("SKILL.md");
    let theirs = format!("{}\nAlways answer in French.\n", builtin_cursio_skill_md());
    std::fs::write(&path, &theirs).unwrap();
    assert_eq!(library.follow_name_tabs(true), Ok(false), "a person's own words are not rewritten");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), theirs);

    // A copy with no mark of Cursio's is a person's own skill that has the name of the built-in one.
    std::fs::write(&path, builtin_cursio_skill_md()).unwrap();
    std::fs::remove_file(library.skill_dir(BUILTIN_CURSIO_SKILL_NAME).join(MARKER)).unwrap();
    assert_eq!(library.follow_name_tabs(true), Ok(false));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), builtin_cursio_skill_md());
    let _ = std::fs::remove_dir_all(&dir);
}
