//! What the card at the end of a turn that changed thousands of files costs: it is made again at every frame while it is in sight, so a
//! loop in it that runs once for each pair of files is a window that is slow at rest (2,000 files: 98 ms a frame, night_big_inputs). The tests
//! count what the work did, never time. `turn_edits` is held to one look for each path it is told (b19: it compared the path with every file
//! listed so far).

use super::*;

/// What `cursor::dirs_shown` says by its plain definition: the folder of a file, when another file has the same bare name.
fn plain_dirs_shown(paths: &[&str]) -> Vec<String> {
    let bare = |path: &str| path.rsplit('/').next().unwrap_or(path).to_string();
    paths
        .iter()
        .map(|path| {
            let name = bare(path);
            if paths.iter().filter(|other| bare(other) == name).count() > 1 { path[..path.len() - name.len()].to_string() } else { String::new() }
        })
        .collect()
}

#[test]
fn the_folders_that_tell_two_files_apart_are_found_with_one_look_at_each_name() {
    let paths: Vec<String> = (0..3_000).map(|n| format!("src/gen/dir_{}/file_{n}.rs", n % 50)).collect();
    let refs: Vec<&str> = paths.iter().map(String::as_str).collect();
    cursor::BARE_CALLS.with(|calls| calls.set(0));
    let shown = cursor::dirs_shown(&refs);
    let looked = cursor::BARE_CALLS.with(|calls| calls.get());
    assert!(shown.iter().all(String::is_empty), "no two of them have the same name");
    assert!(looked <= 2 * refs.len(), "{looked} names were taken out for {} paths: each was compared with every other", refs.len());
}

#[test]
fn the_folders_that_tell_two_files_apart_are_the_ones_the_plain_definition_gives() {
    // Every seventh file is called mod.rs and every eleventh lib.rs, each in a folder of its own; a few have no folder at all.
    let paths: Vec<String> = (0..400)
        .map(|n| match (n % 7, n % 11) {
            (0, _) => format!("src/part_{n}/mod.rs"),
            (_, 0) => format!("crates/c{n}/lib.rs"),
            _ if n % 13 == 0 => format!("note_{}.md", n % 3),
            _ => format!("src/file_{n}.rs"),
        })
        .collect();
    let refs: Vec<&str> = paths.iter().map(String::as_str).collect();
    let shown = cursor::dirs_shown(&refs);
    assert_eq!(shown, plain_dirs_shown(&refs));
    assert!(shown.iter().any(|dir| dir == "src/part_0/") && shown.iter().any(|dir| dir.is_empty()), "the set has both kinds");
}

/// `cards::turn_edits` as it was made before it found a file by its place in an index: the same walk of the turn, and for each path a
/// search of the files so far with `position`. It is the oracle of the test of the one that is linear, and it counts the files it looked at.
fn plain_turn_edits(items: &[Item], footer: usize) -> (Vec<Edited>, usize) {
    let end = footer.min(items.len());
    let start = items[..end].iter().rposition(|item| matches!(item, Item::User { queued: false, .. })).map_or(0, |at| at + 1);
    let mut files: Vec<Edited> = Vec::new();
    let mut looked = 0;
    for item in &items[start..end] {
        let Item::Tool(tool) = item else { continue };
        let mut at: Option<usize> = None;
        for detail in &tool.details {
            match detail {
                Detail::File(path) => {
                    at = Some(
                        files
                            .iter()
                            .position(|file| {
                                looked += 1;
                                &file.path == path
                            })
                            .unwrap_or_else(|| {
                                files.push(Edited { path: path.clone(), added: 0, removed: 0, lines: Vec::new() });
                                files.len() - 1
                            }),
                    );
                    files[at.unwrap()].lines.push(detail.clone());
                }
                Detail::Added(_) | Detail::Removed(_) | Detail::Same(_) | Detail::Skip(_) | Detail::More(_) => {
                    if let Some(file) = at.and_then(|at| files.get_mut(at)) {
                        match detail {
                            Detail::Added(_) => file.added += 1,
                            Detail::Removed(_) => file.removed += 1,
                            _ => {}
                        }
                        file.lines.push(detail.clone());
                    }
                }
                _ => {}
            }
        }
    }
    (files, looked)
}

/// The items of a turn that changed `files` files, after the end of another turn that changed one of the same: one round of tools changes
/// each of them, a second changes every third again (backwards) and a third every seventh, twenty files to a tool as a patch of many files
/// is. A change has every kind of line that a diff has; before the first file of a tool there is a line that belongs to none and a line that
/// a tool printed, and after its last file the lines a command prints. The transcript cuts a turn at 2,000 files (`acp/transcript.rs`).
fn big_turn_items(files: usize) -> Vec<Item> {
    let path = |n: usize| format!("src/gen/dir_{}/file_{n}.rs", n % 50);
    let change = |n: usize, round: usize| {
        vec![
            Detail::File(path(n)),
            Detail::Same("kept".into()),
            Detail::Removed(format!("old {round}")),
            Detail::Added(format!("new {round}")),
            Detail::Skip(3),
            Detail::Added(format!("more {round}")),
            Detail::More(n),
        ]
    };
    let mut items = vec![
        user("before"),
        edit("old", vec![Detail::File(path(0)), Detail::Added("not of this turn".into())]),
        footer(),
        user("go"),
    ];
    for (round, (step, backwards)) in [(1, false), (3, true), (7, false)].into_iter().enumerate() {
        let mut order: Vec<usize> = (0..files).step_by(step).collect();
        if backwards {
            order.reverse();
        }
        for (group, chunk) in order.chunks(20).enumerate() {
            let mut details = vec![Detail::Added("of no file".into()), Detail::Output("printed".into())];
            chunk.iter().for_each(|&n| details.extend(change(n, round)));
            details.extend([Detail::Left(4), Detail::Exit(1)]);
            items.push(edit(&format!("round{round}-{group}"), details));
        }
        items.push(Item::Said(format!("round {round} is done")));
    }
    items.push(footer());
    items
}

/// How many times a path is told, in the items of the turn that `big_turn_items` makes (the four before it are of the turn before).
fn paths_told(items: &[Item]) -> usize {
    items.iter().skip(4).map(|item| if let Item::Tool(tool) = item { tool.details.iter().filter(|detail| matches!(detail, Detail::File(_))).count() } else { 0 }).sum()
}

#[test]
fn the_files_of_a_turn_of_two_thousand_are_the_ones_the_plain_search_finds() {
    let items = big_turn_items(2_000);
    let footer_at = items.len() - 1;
    let (plain, _) = plain_turn_edits(&items, footer_at);
    let files = turn_edits(&items, footer_at, "");
    assert_eq!(files.len(), 2_000, "each file once, whatever the times it was changed");
    assert_eq!(files, plain, "the same files, in the same order, with the same lines and counts");
    // Spot checks, so that the oracle is not the only witness: the order is the order of the first change, and a file that three
    // rounds changed (21 is a multiple of 3 and 7) has the lines of all of them.
    assert_eq!(files[1].path, "src/gen/dir_1/file_1.rs");
    let three = &files[21];
    assert_eq!((three.added, three.removed), (6, 3), "three changes of a new line and a more line, and an old line each");
    assert_eq!(three.lines.len(), 3 * 7, "all seven lines of each of the three changes");
    // What the turn before did is not of this turn, and a footer past the end of the items is the end.
    assert!(files.iter().all(|file| !file.lines.contains(&Detail::Added("not of this turn".into()))));
    assert_eq!(turn_edits(&items, items.len() + 40, ""), files);
    assert_eq!(turn_edits(&items, 2, "").iter().map(|file| file.path.as_str()).collect::<Vec<_>>(), ["src/gen/dir_0/file_0.rs"], "the turn before is its own");
    // A message that waits in the queue does not begin a turn: the files before it are still of the turn.
    let mut queued = items.clone();
    queued.insert(10, Item::User { text: "and then".into(), queued: true, files: Vec::new() });
    assert_eq!(turn_edits(&queued, queued.len() - 1, ""), plain_turn_edits(&queued, queued.len() - 1).0);
    assert_eq!(turn_edits(&queued, queued.len() - 1, "").len(), 2_000);
}

#[test]
fn the_files_of_a_turn_are_found_with_one_look_each_however_many_there_are() {
    let mut counted = Vec::new();
    for files in [500, 2_000] {
        let items = big_turn_items(files);
        let told = paths_told(&items);
        cards::FILES_LOOKED_AT.with(|looks| looks.set(0));
        let edited = turn_edits(&items, items.len() - 1, "");
        let looked = cards::FILES_LOOKED_AT.with(|looks| looks.get());
        let (_, plain_looked) = plain_turn_edits(&items, items.len() - 1);
        assert_eq!(edited.len(), files);
        assert!(looked <= 2 * told, "{looked} files were looked at to place {told} paths of {files} files: each path was compared with the files before it");
        // The plain search is what this is held against: it looks at every file listed so far for every path that is new.
        assert!(plain_looked > 20 * told, "the turn must be one that the plain search is slow at ({plain_looked} looks for {told} paths), or the count above proves nothing");
        counted.push(looked);
    }
    assert!(counted[1] <= 5 * counted[0], "four times the files, {} looks after {}: the work grows with the square of the files", counted[1], counted[0]);
}

#[test]
fn whether_a_turn_changed_a_file_is_told_by_the_first_file_and_agrees_with_the_lists_everywhere() {
    let items = big_turn_items(2_000);
    cards::FILES_LOOKED_AT.with(|looks| looks.set(0));
    assert!(cards::turn_touches_files(&items, items.len() - 1, ""));
    let looked = cards::FILES_LOOKED_AT.with(|looks| looks.get());
    assert_eq!(looked, 1, "the answer is the first file of a turn of two thousand, and not a walk over all of it");
    // A turn that read and ran and said, and a turn with no end yet, answer as the lists do; so does every end of a turn there is, and the places past the items.
    let mut mixed = big_turn_items(30);
    mixed.insert(1, edit("read", vec![Detail::Output("printed".into()), Detail::Exit(0)]));
    mixed.extend([user("then read"), edit("run", vec![Detail::Output("ok".into())]), Item::Said("done".into()), footer()]);
    for items in [&items[..], &mixed[..]] {
        for footer_at in (0..items.len() + 3).step_by(7).chain([items.len() - 1]) {
            assert_eq!(cards::turn_touches_files(items, footer_at, ""), !turn_counts(items, footer_at, "").is_empty(), "the turn that ends at {footer_at}");
            assert_eq!(cards::turn_touches_files(items, footer_at, ""), !turn_edits(items, footer_at, "").is_empty(), "the card of the turn that ends at {footer_at}");
        }
    }
    assert!(!cards::turn_touches_files(&mixed, mixed.len() - 1, ""), "the last turn only read, ran and said");
}

#[test]
fn the_card_of_a_turn_is_made_once_while_the_rows_stay_and_again_when_they_change() {
    let mut rows = crate::chat::filed_rows::Rows::from(big_turn_items(300));
    let last = rows.len() - 1;
    let first = cards::turn_edits_kept(&rows, last, "");
    assert_eq!(*first, turn_edits(&rows, last, ""), "what is kept is the card of the turn");
    assert!(std::sync::Arc::ptr_eq(&first, &cards::turn_edits_kept(&rows, last, "")), "asked again in the next frame, it is the same card and the turn is not walked again");
    let before = cards::turn_edits_kept(&rows, 2, "");
    assert_eq!(before.len(), 1, "the turn before is its own");
    assert!(std::sync::Arc::ptr_eq(&first, &cards::turn_edits_kept(&rows, last, "")), "another turn's card does not push the first out");
    assert!(!std::sync::Arc::ptr_eq(&first, &cards::turn_edits_kept(&rows, last, "/elsewhere")), "the folder a path is told under is part of the question");
    // A change of the rows (a file told into the turn, before its end) makes the next frame ask again, and the card has it.
    rows.insert(last, edit("late", vec![Detail::File("src/late.rs".into()), Detail::Added("one".into())]));
    let later = cards::turn_edits_kept(&rows, last + 1, "");
    assert_eq!(later.len(), 301);
    assert_eq!(later.last().map(|file| file.path.as_str()), Some("src/late.rs"));
    assert!(!std::sync::Arc::ptr_eq(&first, &cards::turn_edits_kept(&rows, last, "")), "the old answer was let go with the change");
}
