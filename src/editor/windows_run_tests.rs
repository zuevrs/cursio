//! Open in Editor, RUN on a Windows: the launcher of VS Code is a stand-in (`code.cmd`, in a folder with a space in its name as the real one's is) on a PATH that the test gives, found as it is on a
//! person's PC (`detect`), planned and started as the door does it (`plan`, `spawn`), and it writes down what it was given. A folder, and a file with a line, arrive as the one or the two arguments
//! that were meant, whatever the names hold. What a person sees (the window of the editor, the file at its line) is not here (`docs/WINDOWS.md`).

use super::*;
use crate::testkit::recorder::{RECORDER, given};
use crate::testkit::scratch::Scratch;

/// What the door starts the launcher with for `place` (`meant`), and what the launcher says it was given (`came`).
fn arrives(found: &[Found], launcher_folder: &Path, place: &Place) -> (Vec<String>, Vec<String>) {
    let launch = plan(Which::Is(Editor::VsCode), Ask::default(), found, place).expect("the editor is planned for a place that is there");
    let meant: Vec<String> = launch.args.iter().map(|part| part.to_string_lossy().into_owned()).collect();
    spawn(&launch.program, &launch.args).expect("the launcher starts");
    let came = given(launcher_folder).expect("the launcher was started and wrote what it was given");
    (meant, came)
}

/// A path of more than 259 units, made with `\\?\` in front (the disk takes that), and the file `f.rs` in it: the path that the door is given is the plain one.
fn long_file(root: &Path) -> PathBuf {
    let units = |path: &Path| path.as_os_str().to_string_lossy().encode_utf16().count();
    let mut folder = root.join("long");
    let mut count = 0;
    while units(&folder.join("f.rs")) < 275 {
        folder.push(format!("level-{count:02}-{}", "x".repeat(20)));
        count += 1;
    }
    let made = PathBuf::from(format!(r"\\?\{}", folder.display()));
    std::fs::create_dir_all(&made).expect("a folder of more than 259 units is made with the `\\\\?\\` form");
    std::fs::write(made.join("f.rs"), "fn main() {}\n").unwrap();
    folder.join("f.rs")
}

#[test]
fn a_folder_and_a_file_with_a_line_arrive_whole_at_the_launcher_of_vs_code_on_a_pc() {
    let scratch = Scratch::new("editor-real");
    let root = scratch.create();
    // The folder of the launcher has a space in it, as `Microsoft VS Code\bin` has, and it is the one folder of the PATH that `detect` is given.
    let bin = root.join("Microsoft VS Code").join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::write(bin.join("code.cmd"), RECORDER).unwrap();
    let found = detect(&Roots { apps: vec![], path: vec![bin.clone()], ..Roots::default() });
    assert_eq!(found, vec![Found { editor: Editor::VsCode, launcher: bin.join("code.cmd") }], "the stand-in is found on the PATH as `code.cmd` is");
    let work = root.join("work");
    std::fs::create_dir_all(&work).unwrap();
    let mut wrong: Vec<String> = Vec::new();
    let mut check = |what: &str, path: PathBuf, line: Option<u32>| {
        let place = Place { path, line, there: None, project: None };
        let (meant, came) = arrives(&found, &bin, &place);
        if meant != came {
            wrong.push(format!("{what}: the door started it with {meant:?} and it was given {came:?}"));
        }
        let wanted = match line {
            None => vec![place.path.display().to_string()],
            Some(line) => vec!["--goto".to_string(), format!("{}:{line}", place.path.display())],
        };
        if meant != wanted {
            wrong.push(format!("{what}: the door started it with {meant:?}, and {wanted:?} was meant"));
        }
    };
    for (what, name) in [
        ("a folder with a space and an ampersand", "my project & b"),
        ("a folder with Russian letters and an umlaut", "\u{43f}\u{440}\u{43e}\u{435}\u{43a}\u{442} \u{fc}"),
        ("a folder with parentheses, a caret, an apostrophe and a comma", "a (1) ^ b' ,c"),
        ("a folder with a comma and no space", "one,two"),
    ] {
        let folder = work.join(name);
        std::fs::create_dir_all(&folder).unwrap();
        check(what, folder, None);
    }
    for (what, name, line) in [
        ("a file with a space and an ampersand, at a line", "main & more.rs", 12),
        ("a file with Russian letters and an umlaut, at a line", "\u{444}\u{430}\u{439}\u{43b} \u{fc}.rs", 7),
        ("a file with a comma and no space, at a line", "a,b.rs", 3),
    ] {
        let file = work.join(name);
        std::fs::write(&file, "fn main() {}\n").unwrap();
        check(what, file, Some(line));
    }
    check("a file at more than 259 units, at a line", long_file(root), Some(5));
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
