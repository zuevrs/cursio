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
fn many_cursios_that_start_in_the_same_moment_make_the_file_once() {
    const STARTERS: usize = 8;
    for round in 0..300 {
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
