//! What the page counts of pi's extensions (C14): the scripts that lie directly in `~/.pi/agent/extensions` and in `.pi/extensions` of the project, the two places that pi's own `docs/extensions.md`
//! (pi 1.5.2, "Extension Locations") says it finds them in. A COUNT and a door, never a write: reading changes nothing in either folder. Stand-in homes, nothing of the real home, no real agent.

use super::VendorId;
use crate::customize::{read, Customize, Entry, Scope, World};
use crate::testkit::scratch::Scratch;
use crate::vendors::customize::{Base, Cell, Kind, Standing};
use std::fs;
use std::path::{Path, PathBuf};

fn put(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn names(list: &Customize, kind: Kind) -> Vec<&str> {
    let mut found: Vec<&str> = list.entries[kind.index()].iter().map(|entry| entry.name.as_str()).collect();
    found.sort_unstable();
    found
}

fn named<'a>(list: &'a Customize, kind: Kind, name: &str) -> &'a Entry {
    list.entries[kind.index()].iter().find(|entry| entry.name == name).unwrap_or_else(|| panic!("no {name} among {:?}", names(list, kind)))
}

/// Every file under `root` with its length: what a read must leave as it found it.
fn listing(root: &Path) -> Vec<(PathBuf, u64)> {
    let mut found = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in fs::read_dir(&dir).unwrap().flatten() {
            let path = entry.path();
            match entry.metadata() {
                Ok(meta) if meta.is_dir() => stack.push(path),
                Ok(meta) => found.push((path, meta.len())),
                Err(_) => {}
            }
        }
    }
    found.sort();
    found
}

#[test]
fn the_card_of_pi_names_its_folder_of_extensions_and_the_one_of_a_project_and_reads_both() {
    let card = VendorId::Pi.spec();
    let Cell::Has(place) = &card.customize.plugins else { panic!("pi's extensions are read") };
    assert_eq!(place.spots.iter().map(|spot| (spot.base, spot.path)).collect::<Vec<_>>(), [(Base::Agent, "extensions"), (Base::Project, ".pi/extensions")]);
    assert_eq!(card.customize.cell(Kind::Plugins).standing(), Standing::Reads);
}

#[test]
fn the_scripts_of_the_folder_and_of_the_project_are_counted_with_their_scope_and_nothing_is_written() {
    let scene = Scratch::new("pi-extensions");
    let root = scene.create().to_path_buf();
    let (home, project) = (root.join("home"), root.join("project"));
    let pi = VendorId::Pi.spec().default_home_in(&home);
    put(&pi.join("extensions/tidy.ts"), "// tidies the folder\n");
    put(&pi.join("extensions/plain.js"), "// a script\n");
    put(&project.join(".pi/extensions/local.ts"), "// the project's own\n");
    // What is no script, and a folder with an `index.ts` in it: the page counts the scripts that lie in the folder, as it does for omp and OpenCode.
    put(&pi.join("extensions/notes.md"), "not a script\n");
    put(&pi.join("extensions/packed/index.ts"), "// an extension that is a folder\n");
    put(&project.join(".pi/extensions/readme.txt"), "not a script\n");
    let world = World::under(&home, Some(&project));
    let before = listing(&root);
    let list = read(&world);
    assert_eq!(listing(&root), before, "a count writes nothing, in the folder of pi or in the project");
    assert_eq!(list.here, vec![VendorId::Pi]);
    assert_eq!(names(&list, Kind::Plugins), ["local", "plain", "tidy"]);
    assert_eq!(named(&list, Kind::Plugins, "tidy").scope, Scope::User);
    assert_eq!(named(&list, Kind::Plugins, "tidy").about, "tidies the folder");
    assert_eq!(named(&list, Kind::Plugins, "local").scope, Scope::Project, "the project's own folder is counted too, and said to be the project's");
    // Without a project in the tab, the project's folder is not asked about.
    let alone = read(&World::under(&home, None));
    assert_eq!(names(&alone, Kind::Plugins), ["plain", "tidy"]);
}

#[test]
fn a_folder_with_no_extension_says_none_and_is_not_one_that_is_not_looked_at() {
    let scene = Scratch::new("pi-extensions-none");
    let home = scene.create().join("home");
    fs::create_dir_all(VendorId::Pi.spec().default_home_in(&home)).unwrap();
    let list = read(&World::under(&home, None));
    assert_eq!(list.here, vec![VendorId::Pi]);
    assert!(names(&list, Kind::Plugins).is_empty(), "no script: none, from a folder that was read");
}
