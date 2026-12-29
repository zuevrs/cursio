//! A skill that the library gave to an agent by a link in the agent's folder (`os_fs::link_folder`: a symbolic link, or a junction where a Windows account may not make one) is shown once, as the
//! library's, with the agent among its readers. `what_the_library_gave_is_one_thing_with_its_link_and_the_builtin_skill_is_cursios` of `tests` says it for the symbolic link of a Unix (it is for a
//! Unix alone); this says it for the link that every system makes.

use super::*;
use crate::vendors::customize::Kind;
use std::fs;
use std::path::{Path, PathBuf};

fn folder(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("cursio-customize-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();
    path
}

fn skill(dir: &Path, name: &str, about: &str) {
    let file = dir.join(name).join("SKILL.md");
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, format!("---\nname: {name}\ndescription: {about}\n---\nBody of {name}.\n")).unwrap();
}

#[test]
fn a_skill_that_the_library_gave_by_a_link_of_any_kind_is_one_entry_with_the_librarys_own() {
    let dir = folder("library-any-link");
    let home = dir.join("home");
    let world = World::under(&home, None);
    let claude_skills = VendorId::Claude.spec().default_home_in(&home).join("skills");
    skill(&world.library.skills_dir(), "docs", "Write the docs");
    fs::create_dir_all(&claude_skills).unwrap();
    crate::os_fs::link_folder(&world.library.skills_dir().join("docs"), &claude_skills.join("docs")).expect("a link of the kind that this account may make");
    let list = read(&world);

    let docs: Vec<&Entry> = list.entries[Kind::Skills.index()].iter().filter(|entry| entry.name == "docs").collect();
    let all: Vec<_> = list.entries[Kind::Skills.index()].iter().map(|entry| (&entry.name, &entry.file)).collect();
    assert_eq!(docs.len(), 1, "the library's copy and the link in Claude's folder are one entry: {all:?}");
    assert_eq!((docs[0].scope, docs[0].source, docs[0].agent), (Scope::Library, Source::Library, None));
    assert_eq!(docs[0].readers, vec![VendorId::Claude]);
    assert_eq!(docs[0].about, "Write the docs");
    let _ = fs::remove_dir_all(&dir);
}
