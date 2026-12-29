//! Two `plugin new` of one id that begin at one instant. The folder of a plugin used to be looked at (`exists`) and made after (`create_dir_all`), and two that began together both saw
//! nothing and both wrote their files into one folder. It is made in one step that fails where it is there (`create_dir`), so exactly one of the two makes it, and the other is told what a
//! person is told who asks for an id that is made already.

use super::*;
use crate::testkit::scratch::Scratch;
use std::sync::{Arc, Barrier};

/// The seven files that `scaffold_plugin` writes.
const FILES: [&str; 7] = ["plugin.toml", "Cargo.toml", "Cargo.lock", ".gitignore", "README.md", "src/cursio_plugin.rs", "src/main.rs"];

/// Each of the seven files and what is in it (nothing, for a file that is not there).
fn bytes_of(dir: &Path) -> Vec<(&'static str, Vec<u8>)> {
    FILES.iter().map(|rel| (*rel, fs::read(dir.join(rel)).unwrap_or_default())).collect()
}

/// What a person is told who asks for an id that a folder of the plugins' folder has the name of already.
fn refusal(root: &Path, id: &str) -> String {
    format!("plugin `{id}` already exists at {} (refusing to overwrite)", root.join(id).display())
}

#[test]
fn a_second_plugin_new_of_one_id_is_refused_in_the_words_of_an_id_that_is_made_and_the_first_is_left_byte_for_byte() {
    let root = Scratch::new("scaffold-second");
    root.create();
    let first = scaffold_plugin(&root, "pr-watch", Some("Watches pull requests")).expect("the first is made");
    let made = bytes_of(&first);
    assert!(made.iter().all(|(_, bytes)| !bytes.is_empty()), "every file of the first has something in it");
    let said = scaffold_plugin(&root, "pr-watch", Some("Another description")).expect_err("the second is refused");
    assert_eq!(said, refusal(&root, "pr-watch"));
    assert_eq!(bytes_of(&first), made, "what the first wrote is not touched by the second");
    // A file that has the name of the id holds it as a folder does.
    fs::write(root.join("a-file"), b"not a plugin").unwrap();
    assert_eq!(scaffold_plugin(&root, "a-file", None).expect_err("the name is taken"), refusal(&root, "a-file"));
    assert_eq!(fs::read(root.join("a-file")).unwrap(), b"not a plugin");
}

#[test]
fn two_plugin_new_of_one_id_at_one_instant_make_exactly_one_plugin() {
    let root = Scratch::new("scaffold-race");
    root.create();
    for round in 0..20 {
        let id = format!("race-{round}");
        let together = Arc::new(Barrier::new(2));
        let starts: Vec<_> = (0..2)
            .map(|which| {
                let (root, id, together) = (root.to_path_buf(), id.clone(), Arc::clone(&together));
                std::thread::spawn(move || {
                    together.wait();
                    scaffold_plugin(&root, &id, Some(&format!("start {which}")))
                })
            })
            .collect();
        let said: Vec<Result<PathBuf, String>> = starts.into_iter().map(|start| start.join().expect("a start does not panic")).collect();
        let made = said.iter().filter(|one| one.is_ok()).count();
        assert_eq!(made, 1, "round {round}: exactly one of the two makes the plugin, and it came to {said:?}");
        let refused: Vec<&String> = said.iter().filter_map(|one| one.as_ref().err()).collect();
        assert_eq!(refused, [&refusal(&root, &id)], "round {round}: the other is told that the id is made");
        assert!(bytes_of(&root.join(&id)).iter().all(|(_, bytes)| !bytes.is_empty()), "round {round}: the plugin that stands has all its files");
    }
}
