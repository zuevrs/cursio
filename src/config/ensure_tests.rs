//! The config file that Cursio makes from its template when there is none (`ensure_config_file`): two Cursios that start in the same
//! moment both find it missing, and only one of them may make it, or the second writes over what the first made and the person has
//! begun to edit. The tests give the function a path of their own and never touch the person's config.

use super::*;

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-ensure-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn the_template_is_made_once_whole_when_there_is_no_file_and_the_folder_too() {
    let dir = folder("once");
    let path = dir.join("not").join("yet").join("config.toml");
    assert!(ensure_config_file_at(&path).unwrap(), "the file was not made");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), TEMPLATE);
    assert!(!ensure_config_file_at(&path).unwrap(), "the file was made twice");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), TEMPLATE);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_file_that_is_there_is_left_as_it_is() {
    let dir = folder("there");
    let path = dir.join("config.toml");
    std::fs::write(&path, "# mine\nfont_size = 15\n").unwrap();
    assert!(!ensure_config_file_at(&path).unwrap());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "# mine\nfont_size = 15\n");
    // An empty file is the person's too: it is not made again.
    std::fs::write(&path, "").unwrap();
    assert!(!ensure_config_file_at(&path).unwrap());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_disk_that_fills_while_the_template_is_written_leaves_no_file_and_the_next_ask_makes_it_whole() {
    use crate::atomic_file::kit::{DISK_FULL, WRITE_CUT, WriteCut};
    let dir = folder("cut");
    let path = dir.join("cursio").join("config.toml");
    // The write is cut a few bytes in: a file that was made by its name and then written is, here, a settings file with a piece of the template in it, which the next start leaves as the person's.
    WRITE_CUT.with(|slot| slot.set(Some(WriteCut { skip: 0, kept: 40, code: DISK_FULL })));
    let error = ensure_config_file_at(&path).expect_err("the disk was full");
    assert!(WRITE_CUT.with(std::cell::Cell::take).is_none(), "the write was not cut, so this shows nothing: {error}");
    assert_eq!(error.kind(), std::io::ErrorKind::StorageFull, "{error}");
    assert!(!path.exists(), "a file that is begun was left where the config is");
    let beside = crate::testkit::scratch::names_in(path.parent().unwrap());
    assert!(beside.is_empty(), "something was left beside it: {beside:?}");
    // Room again: the template is made whole, once.
    assert!(ensure_config_file_at(&path).unwrap(), "the file was not made");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), TEMPLATE);
    assert_eq!(crate::testkit::scratch::names_in(path.parent().unwrap()), ["config.toml"]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_piece_of_a_cursio_that_was_killed_making_the_file_is_not_the_file_and_is_taken_away() {
    let dir = folder("killed");
    let path = dir.join("config.toml");
    // What a process that was killed in the middle leaves (no program has the number 3999999): the begun template under the name of a piece, never at the name of the file.
    std::fs::write(dir.join("config.toml.3999999-0.part"), "# Cursio settings, begun and not").unwrap();
    assert!(ensure_config_file_at(&path).unwrap(), "the file was not made: the piece was taken for it");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), TEMPLATE);
    assert_eq!(crate::testkit::scratch::names_in(&dir), ["config.toml"], "the piece of the killed Cursio is gone");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn many_cursios_that_start_in_the_same_moment_make_the_file_once() {
    const STARTERS: usize = 8;
    // Each starter stages a whole piece of the template and links it, so a round costs several times what the `create_new` that it replaced did, and on Windows, where the virus scanner looks at every new file, a good deal
    // more (300 rounds took about a minute). In every round all the starters are inside the step that the link closes, and twenty-five rounds meet it as often as the test needs.
    const ROUNDS: usize = 25;
    for round in 0..ROUNDS {
        let dir = folder(&format!("race-{round}"));
        let path = dir.join("cursio").join("config.toml");
        let gate = std::sync::Arc::new(std::sync::Barrier::new(STARTERS));
        let starters: Vec<_> = (0..STARTERS)
            .map(|_| {
                let (path, gate) = (path.clone(), gate.clone());
                std::thread::spawn(move || {
                    gate.wait();
                    ensure_config_file_at(&path)
                })
            })
            .collect();
        let made = starters.into_iter().map(|starter| starter.join().unwrap().unwrap()).filter(|made| *made).count();
        assert_eq!(made, 1, "round {round}: {made} of {STARTERS} Cursios made the file, and each wrote over the one before");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), TEMPLATE, "round {round}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
