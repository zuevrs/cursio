//! What an approval pins of a Python or a Node plugin: the file that `run` names and the script files of its language that stand with it (the SDK's copy beside `main.py`), and nothing
//! else. A plugin that is not a script keeps the digest that it always had, so an approval that was given before is still the approval.

use super::*;
use crate::testkit::scratch::Scratch;

/// A plugin folder of the test's own, with these files in it.
fn plugin(files: &[(&str, &str)]) -> Scratch {
    let dir = Scratch::new("script-pin");
    dir.create();
    for (name, text) in files {
        let path = dir.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    dir
}

fn words(list: &[&str]) -> Vec<String> {
    list.iter().map(|word| word.to_string()).collect()
}

/// The pin of the program that `run` names in `dir`: there is one, and no cap was passed.
fn pinned(run: &[&str], dir: &Path) -> String {
    pin(&words(run), dir).expect("the folder is within the caps").expect("the program is there")
}

/// What the named files alone digest to: the pin of a program that has no script beside it.
fn alone(run: &[&str], dir: &Path) -> String {
    digest_at(&words(run), dir, SystemTime::now(), MAX_READ).expect("the program is there")
}

const PYTHON: [&str; 3] = ["python3", "-B", "src/main.py"];
const NODE: [&str; 2] = ["node", "src/main.mjs"];

#[test]
fn a_program_that_stands_alone_has_the_digest_that_it_always_had() {
    let dir = plugin(&[("src/main.py", "print()\n"), ("notes.txt", "x\n"), ("src/data.json", "{}\n")]);
    assert_eq!(pinned(&PYTHON, &dir), alone(&PYTHON, &dir), "no script file beside it, so the approval that was given for it is still the approval");

    let shell = plugin(&[("run.sh", "echo\n"), ("other.sh", "echo\n"), ("lib.py", "x = 1\n")]);
    assert_eq!(pinned(&["sh", "run.sh"], &shell), alone(&["sh", "run.sh"], &shell), "a program that is no script of a family has no files beside it");
}

#[test]
fn a_script_that_stands_with_the_program_is_pinned_with_it_and_an_edit_of_it_is_a_change() {
    let dir = plugin(&[("src/main.py", "import cursio_plugin\n"), ("src/cursio_plugin.py", "one = 1\n")]);
    let before = pinned(&PYTHON, &dir);
    assert_ne!(before, alone(&PYTHON, &dir), "a script beside the program is part of what is approved");

    std::fs::write(dir.join("src/cursio_plugin.py"), "one = 2\n").unwrap();
    let edited = pinned(&PYTHON, &dir);
    assert_ne!(edited, before, "the copy of the SDK, edited, is a changed program");

    std::fs::write(dir.join("src/more.py"), "x = 0\n").unwrap();
    assert_ne!(pinned(&PYTHON, &dir), edited, "a script that appears beside the program is a change too");

    std::fs::write(dir.join("src/main.py"), "import cursio_plugin\nprint()\n").unwrap();
    std::fs::remove_file(dir.join("src/more.py")).unwrap();
    assert_ne!(pinned(&PYTHON, &dir), edited, "and the program itself, as it always was");
}

#[test]
fn the_same_bytes_under_another_name_are_another_program() {
    let one = plugin(&[("src/main.py", "m\n"), ("src/helper.py", "same\n")]);
    let other = plugin(&[("src/main.py", "m\n"), ("src/renamed.py", "same\n")]);
    assert_ne!(pinned(&PYTHON, &one), pinned(&PYTHON, &other));
}

#[test]
fn the_pin_does_not_depend_on_where_the_folder_is() {
    let one = plugin(&[("src/main.py", "m\n"), ("src/util/helper.py", "h\n")]);
    let other = plugin(&[("src/main.py", "m\n"), ("src/util/helper.py", "h\n")]);
    assert_eq!(pinned(&PYTHON, &one), pinned(&PYTHON, &other), "one plugin copied to another place is the same plugin");
}

#[test]
fn only_the_files_of_the_language_of_the_program_stand_with_it() {
    let dir = plugin(&[("src/main.py", "m\n"), ("src/data.json", "{}\n"), ("src/notes.md", "n\n"), ("src/app.mjs", "a\n"), ("src/run.sh", "r\n")]);
    let baseline = pinned(&PYTHON, &dir);
    assert_eq!(baseline, alone(&PYTHON, &dir), "a Python program has no file of another language, or of no language, with it");

    std::fs::write(dir.join("src/Helper.PY"), "h\n").unwrap();
    assert_ne!(pinned(&PYTHON, &dir), baseline, "the ending of a file is read in any case of letters");
    std::fs::remove_file(dir.join("src/Helper.PY")).unwrap();

    let node = plugin(&[("src/main.mjs", "m\n"), ("src/lib.py", "p\n"), ("src/data.json", "{}\n")]);
    let node_baseline = pinned(&NODE, &node);
    assert_eq!(node_baseline, alone(&NODE, &node), "and a Node program has no Python file with it");
    for ending in ["js", "cjs", "mjs", "ts", "mts", "cts", "JS"] {
        let file = node.join(format!("src/extra.{ending}"));
        std::fs::write(&file, "x\n").unwrap();
        assert_ne!(pinned(&NODE, &node), node_baseline, "a `.{ending}` file is with a Node program");
        std::fs::remove_file(file).unwrap();
    }
}

#[test]
fn folders_that_hold_what_a_package_manager_or_an_interpreter_made_are_not_the_program() {
    let skipped = [
        "src/node_modules/dep/index.js",
        "src/Node_Modules/dep/index.js",
        "src/__pycache__/main.py",
        "src/site-packages/dep.py",
        "src/venv/lib.py",
        "src/target/gen.py",
        "src/.git/hook.py",
        "src/.cache/x.py",
    ];
    let mut files = vec![("src/main.py", "m\n")];
    files.extend(skipped.iter().map(|name| (*name, "x\n")));
    let dir = plugin(&files);
    assert_eq!(pinned(&PYTHON, &dir), alone(&PYTHON, &dir), "none of {skipped:?} is part of the program");

    std::fs::create_dir_all(dir.join("src/lib")).unwrap();
    std::fs::write(dir.join("src/lib/util.py"), "u\n").unwrap();
    assert_ne!(pinned(&PYTHON, &dir), alone(&PYTHON, &dir), "a folder of the program's own is");
}

#[test]
fn scripts_above_the_folder_of_the_program_are_not_pinned() {
    let dir = plugin(&[("src/main.py", "m\n"), ("tools/release.py", "t\n"), ("setup.py", "s\n")]);
    assert_eq!(pinned(&PYTHON, &dir), alone(&PYTHON, &dir), "what is pinned is the folder of the named script and below it");
}

#[test]
fn a_program_that_is_not_there_has_no_pin_whatever_stands_beside_it() {
    let dir = plugin(&[("src/other.py", "x\n")]);
    assert_eq!(pin(&words(&PYTHON), &dir), Ok(None));
    assert_eq!(pin(&[], &dir), Ok(None));
}

#[test]
fn a_folder_that_holds_more_than_a_program_is_refused_in_words_and_never_pinned_in_part() {
    let caps = |files, bytes, entries| Caps { files, bytes, entries };
    let now = SystemTime::now();
    let dir = plugin(&[("src/main.py", "m"), ("src/a.py", "a"), ("src/b.py", "b"), ("src/c.py", "c")]);
    let run = words(&PYTHON);

    let too_many = pin_at(&run, &dir, now, MAX_READ, caps(2, 1 << 20, 100)).expect_err("three scripts beside it is over two");
    assert!(too_many.contains("at most 2 script files"), "{too_many}");
    let too_heavy = pin_at(&run, &dir, now, MAX_READ, caps(100, 2, 100)).expect_err("three bytes are over two");
    assert!(too_heavy.contains("script files weigh at most"), "{too_heavy}");
    let too_wide = pin_at(&run, &dir, now, MAX_READ, caps(100, 1 << 20, 3)).expect_err("four entries are over three");
    assert!(too_wide.contains("holds more than 3 files and folders"), "{too_wide}");

    assert!(pin_at(&run, &dir, now, MAX_READ, caps(3, 3, 4)).is_ok_and(|pin| pin.is_some()), "a folder at the caps is within them");
}

#[test]
fn what_the_caps_are_for_a_program_of_a_person() {
    assert_eq!((SCRIPT_CAPS.files, SCRIPT_CAPS.bytes, SCRIPT_CAPS.entries), (512, 16 << 20, 8192));
}

#[cfg(unix)]
#[test]
fn a_link_to_a_script_is_a_script_and_a_link_that_leads_nowhere_or_back_is_no_trouble() {
    use std::os::unix::fs::symlink;
    let dir = plugin(&[("src/main.py", "m\n"), ("elsewhere/real.py", "r = 1\n")]);
    let baseline = pinned(&PYTHON, &dir);

    symlink("../elsewhere/real.py", dir.join("src/linked.py")).unwrap();
    let linked = pinned(&PYTHON, &dir);
    assert_ne!(linked, baseline, "a link to a file is the file that it leads to");
    std::fs::write(dir.join("elsewhere/real.py"), "r = 2\n").unwrap();
    assert_ne!(pinned(&PYTHON, &dir), linked, "and an edit of that file is a change");

    symlink("nowhere.py", dir.join("src/dangling.py")).unwrap();
    symlink("..", dir.join("src/back")).unwrap();
    symlink("../elsewhere", dir.join("src/folder")).unwrap();
    let ended = pin(&words(&PYTHON), &dir);
    assert!(ended.is_ok_and(|pin| pin.is_some()), "a link that leads nowhere or leads back ends the look, it does not loop");
}
