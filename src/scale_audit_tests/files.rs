//! The rows of the Files panel: the burst of events that a build or a checkout makes in a project's folder, and the tree that a folder with many
//! files and many changes asks for its lines and their marks. The sizes that a person meets are 20,000 events in a burst and a project of 20,000
//! files.

use super::input;
use crate::disk::{Change, Entry, Listing, Mark};
use crate::files::Tree;
use crate::testkit::mutate::Rng;
use crate::testkit::scale::{Grown, fixed, once};
use ignore::gitignore::GitignoreBuilder;
use std::path::PathBuf;

/// The burst of `events` paths that the system tells a project's watcher after a build: most under `target`, some in the sources, some that the
/// `.gitignore` leaves out, some in the git folder that say nothing, and a few that move the index.
fn burst(rng: &mut Rng, root: &std::path::Path, events: usize) -> Vec<PathBuf> {
    (0..events)
        .map(|number| match number % 10 {
            0..=3 => root.join("target/debug/deps").join(format!("lib{}_{number}.rlib", input::words(rng, 1))),
            4..=6 => root.join(input::path(rng, number)),
            7 => root.join(format!("logs/{}.log", number)),
            8 => root.join(format!(".git/objects/{:02x}/{:038x}", number % 256, rng.word())),
            _ => root.join(".git/index"),
        })
        .collect()
}

/// What the watcher does with each thing it hears: whether it is news for the panels (the ignore file, the folders that are never looked at, the
/// git folder's own names). Real: 20,000 events.
fn watch_work(events: usize) -> impl FnOnce() -> usize {
    let root = PathBuf::from("/work/project");
    let git = root.join(".git");
    let mut builder = GitignoreBuilder::new(&root);
    for line in ["*.log", "/dist/", "*.tmp", "coverage/", ".DS_Store", "*.swp", "/build-*/"] {
        builder.add_line(None, line).unwrap();
    }
    let ignore = builder.build().unwrap();
    let paths = burst(&mut Rng::new(61), &root, events);
    move || paths.iter().filter(|path| crate::watch::relevant(&root, &git, path, &ignore)).count()
}

pub(super) fn watch_burst() -> Grown {
    fixed("files/watch_burst", 20_000).grow(watch_work)
}

/// A far tree (nothing is read from a disk) of `folders` folders that are all open, with twenty files in each, and a list of changes: what the
/// panel asks of it when it is drawn is its lines, and for each line how it stands with git and how many changes are under it. Real: 1,000 open
/// folders of twenty files, which is a project of 20,000 files.
fn tree_work(folders: usize) -> impl FnOnce() -> (usize, usize, Tree) {
    let root = PathBuf::from("/work/project");
    let mut tree = Tree::far(root.clone());
    let mut rng = Rng::new(62);
    let top: Vec<Entry> = (0..folders).map(|at| Entry { path: root.join(format!("dir{at:05}")), name: format!("dir{at:05}"), dir: true, link: false, target: None, ignored: false }).collect();
    // The root is open already (a tree begins with its first level open); the folders under it are opened here.
    tree.fill(&root, Listing { entries: top.clone(), more: 0, shut: None });
    let mut changes = Vec::new();
    for folder in &top {
        tree.toggle_deferred(&folder.path);
        let entries: Vec<Entry> = (0..20)
            .map(|at| {
                let name = format!("{}_{at}.rs", input::words(&mut rng, 1));
                Entry { path: folder.path.join(&name), name, dir: false, link: false, target: None, ignored: false }
            })
            .collect();
        if changes.len() < 3000 {
            changes.push(Change { path: format!("{}/{}", folder.name, entries[0].name), mark: Mark::Modified, from: None });
        }
        tree.fill(&folder.path, Listing { entries, more: 0, shut: None });
    }
    tree.set_changes(changes);
    move || {
        let rows = tree.rows();
        let mut marked = 0;
        for row in &rows {
            if let crate::files::Row::Item { entry, .. } = row {
                marked += usize::from(tree.mark_of(&entry.path).is_some()) + tree.changed_under(&entry.path);
            }
        }
        (rows.len(), marked, tree)
    }
}

pub(super) fn tree_lines() -> Grown {
    fixed("files/tree_lines", 640).grow(tree_work)
}

#[test]
#[ignore = "the sizes of a real project; run it alone on a quiet machine with CURSIO_FULL_OPT=1 (the study `night_scaling_not_quadratic` says how)"]
fn the_files_rows_at_the_sizes_of_a_person() {
    once("files/watch_burst", 20_000, watch_work);
    once("files/tree_lines", 1_000, tree_work);
}
