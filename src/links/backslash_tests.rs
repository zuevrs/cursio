//! A path that Windows writes in the output of a program: `C:\Users\Роман\проект\файл.rs:12:3`, `src\main.rs:12:5`, `.\src\lib.rs:7:1`. The `\` is the separator of its folders and the colon after the
//! drive letter is the drive's, so the whole of it is the path, and the numbers after it are the place in the file. A parser that took the `\` for the end of a path offered the name after
//! the last one (`файл.rs`, `main.rs`) as a path of the pane's own folder, which is another file or none.

use super::odd_names_tests::around;

#[test]
fn a_windows_path_written_with_backslashes_is_one_path_and_the_numbers_after_it_are_the_place_in_the_file() {
    for (text, needle, path, line, column) in [
        (r"error at C:\Users\Роман\проект\файл.rs:12:3", "файл", r"C:\Users\Роман\проект\файл.rs", Some(12), Some(3)),
        (r"error at C:\Users\Роман\проект\файл.rs:12:3", "Users", r"C:\Users\Роман\проект\файл.rs", Some(12), Some(3)),
        (r"  --> src\main.rs:12:5", "main", r"src\main.rs", Some(12), Some(5)),
        (r"thread 'main' panicked at .\src\lib.rs:7:1:", "lib", r".\src\lib.rs", Some(7), Some(1)),
        ("At C:/Users/Роман/проект/файл.ps1:12 char:3", "файл", "C:/Users/Роман/проект/файл.ps1", Some(12), None),
        (r"at Object.<anonymous> (C:\Users\Роман\проект\app.js:3:9)", "app", r"C:\Users\Роман\проект\app.js", Some(3), Some(9)),
        // Python words the line after the path, and the line is read (it was none before `worded_place`).
        (r#"File "C:\Users\Роман\проект\app.py", line 12, in <module>"#, "app", r"C:\Users\Роман\проект\app.py", Some(12), None),
        (r"modified: C:\Users\Роман\проект\README", "README", r"C:\Users\Роман\проект\README", None, None),
        (r"see \\server\share\папка\a.rs:4", "a.rs", r"\\server\share\папка\a.rs", Some(4), None),
    ] {
        let written = around(text, needle).unwrap_or_else(|| panic!("no path in {text:?} at {needle}"));
        assert_eq!((written.path.as_str(), written.line, written.column), (path, line, column), "{text:?} at {needle}");
    }
}

#[test]
fn the_colon_after_a_drive_letter_is_no_line_and_the_last_colon_of_the_path_is() {
    let written = around(r"C:\work\a.rs:5", "a.rs").expect("a path");
    assert_eq!((written.path.as_str(), written.line, written.column), (r"C:\work\a.rs", Some(5), None));
    let written = around(r"C:\work\a.rs", "a.rs").expect("a path");
    assert_eq!((written.path.as_str(), written.line), (r"C:\work\a.rs", None));
    // What is not a path stays as it was: an address, a drive alone, a prompt with no file in it, a backslash by itself.
    for (text, needle) in [("https://example.com/a/page.html", "page"), (r"cd C:\", "cd"), ("a lone \\ slash", "\\"), (r"x C:", "C:")] {
        assert!(around(text, needle).is_none(), "{text:?} at {needle}: {:?}", around(text, needle));
    }
}
