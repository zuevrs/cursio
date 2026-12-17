//! Files of every odd name and kind that a disk has, dropped or picked for the field (`attach`): each goes along with the message or is refused in a line that names it, none goes without a word,
//! and none goes twice. A folder is no file: dropped, it is its path in the words of the message, quoted as any path with a space or a quote in it is.

#[cfg(any(unix, windows))]
use super::*;

#[cfg(unix)]
#[gpui_kit::test]
fn a_file_of_any_odd_name_or_kind_goes_along_or_is_refused_in_a_line_that_names_it(cx: &mut TestAppContext) {
    use std::os::unix::ffi::OsStrExt as _;
    use std::os::unix::fs::{PermissionsExt as _, symlink};

    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![Event::Takes { image: true }]);
    let dir = crate::testkit::scratch::fresh("attach-odd");
    let file = |name: &str, body: &str| {
        let path = dir.join(name);
        std::fs::write(&path, body).unwrap();
        path
    };
    let text = |path: &Path| path.to_string_lossy().into_owned();

    // These go along: names with a space, a quote, a dollar, a backtick, a backslash, Cyrillic and a family of emoji; a file with nothing in it; a link to a file.
    let target = file("target.txt", "words");
    let link = dir.join("link.txt");
    symlink(&target, &link).unwrap();
    let goes = [
        file("a name with spaces.txt", "words"),
        file("Привет, мир.txt", "слова"),
        file("it's \"quoted\" $HOME `tick` \\back.txt", "words"),
        file("👨\u{200d}👩\u{200d}👧\u{200d}👦 семья.txt", "words"),
        file("empty.txt", ""),
        link,
    ];
    // These are refused: a file that is not there, a link to nothing, a file over the most that a message holds, a name that is not text (a disk of this Mac would not even take it), and a file that may not be read.
    let dangling = dir.join("dangling.txt");
    symlink(dir.join("nowhere.txt"), &dangling).unwrap();
    let huge = dir.join("huge.bin");
    std::fs::File::create(&huge).unwrap().set_len(crate::chat::MOST_FILE + 1).unwrap();
    let refused = vec![
        ("missing.txt".to_string(), dir.join("missing.txt")),
        ("dangling.txt".to_string(), dangling),
        ("huge.bin".to_string(), huge),
        ("bad-\u{fffd}.txt".to_string(), dir.join(std::ffi::OsStr::from_bytes(b"bad-\xff.txt"))),
    ];
    let locked = file("locked.txt", "words");
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).unwrap();
    // Whoever may read anything (a test run by the administrator) is given the file like any other.
    let read_anyway = std::fs::File::open(&locked).is_ok();

    cx.update_window(handle, |_, window, cx| {
        for path in goes.iter().chain(refused.iter().map(|(_, path)| path)).chain([&locked]) {
            view.update(cx, |view, cx| view.attach(std::slice::from_ref(path), cx));
        }
        // The same file once more is the one file.
        view.update(cx, |view, cx| view.attach(&goes[..2], cx));
        let mut expected: Vec<String> = goes.iter().map(|path| text(path)).collect();
        if read_anyway {
            expected.push(text(&locked));
        }
        assert_eq!(view.read(cx).attached(), expected);

        let said = notes(&terminal, cx);
        let refusals: Vec<&String> = said.iter().filter(|note| note.contains("not attached")).collect();
        for (name, _) in &refused {
            assert!(refusals.iter().any(|note| note.contains(name.as_str())), "no line names {name}: {said:?}");
        }
        if !read_anyway {
            assert!(refusals.iter().any(|note| note.contains("locked.txt")), "no line names locked.txt: {said:?}");
        }
        assert_eq!(refusals.len(), refused.len() + usize::from(!read_anyway), "one line for each refusal and none for a file that went along: {said:?}");

        // A folder is its path in the words, as a path with a space and a quote in it is spelled, and what goes along with the message is untouched by it.
        let folder = dir.join("a folder \"x\"");
        std::fs::create_dir(&folder).unwrap();
        view.update(cx, |view, cx| view.drop_paths(std::slice::from_ref(&folder), window, cx));
        assert_eq!(view.read(cx).draft(cx), path_words(std::slice::from_ref(&folder)));
        assert_eq!(view.read(cx).attached().len(), expected.len());
    })
    .unwrap();
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o644)).unwrap();
}

/// What a disk of Windows has, dropped or picked for the field as the test above does for a Unix (`attach`): the names that a person's disk has (a space, brackets, a percent sign, Cyrillic letters, a family of
/// emoji, the marks of a shell, a name that begins with a dot), a file with nothing in it, a file that is not there, a file over the most that a message holds and a file that another program holds shut. Each goes
/// along or is refused in a line that names it and says why, none goes without a word, and none goes twice.
#[cfg(windows)]
#[gpui_kit::test]
fn a_file_of_any_name_or_state_that_a_disk_of_windows_has_goes_along_or_is_refused_in_a_line_that_names_it(cx: &mut TestAppContext) {
    use std::os::windows::fs::OpenOptionsExt as _;

    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![Event::Takes { image: true }]);
    let dir = crate::testkit::scratch::fresh("attach-odd-windows");
    let file = |name: &str, body: &str| {
        let path = dir.join(name);
        std::fs::write(&path, body).unwrap();
        path
    };
    let text = |path: &Path| path.to_string_lossy().into_owned();

    let goes = [
        file("a name with spaces (2) [x] 100%.txt", "words"),
        file("Привет, мир.txt", "слова"),
        file("👨\u{200d}👩\u{200d}👧\u{200d}👦 семья.txt", "words"),
        file(".dot & $money ^caret !bang 'quote'.txt", "words"),
        file("empty.txt", ""),
    ];
    let huge = dir.join("huge.bin");
    std::fs::File::create(&huge).unwrap().set_len(crate::chat::MOST_FILE + 1).unwrap();
    let shut = file("shut.txt", "words");
    // Another program has it open and lets no one read it for as long as it does.
    let held = std::fs::OpenOptions::new().read(true).share_mode(0).open(&shut).unwrap();
    let refused = vec![("missing.txt".to_string(), dir.join("missing.txt")), ("huge.bin".to_string(), huge.clone()), ("shut.txt".to_string(), shut)];

    cx.update_window(handle, |_, window, cx| {
        for path in goes.iter().chain(refused.iter().map(|(_, path)| path)) {
            view.update(cx, |view, cx| view.attach(std::slice::from_ref(path), cx));
        }
        // The same files once more are the same files.
        view.update(cx, |view, cx| view.attach(&goes[..2], cx));
        let expected: Vec<String> = goes.iter().map(|path| text(path)).collect();
        assert_eq!(view.read(cx).attached(), expected);

        let said = notes(&terminal, cx);
        let refusals: Vec<&String> = said.iter().filter(|note| note.contains("not attached")).collect();
        for (name, _) in &refused {
            assert!(refusals.iter().any(|note| note.contains(name.as_str())), "no line names {name}: {said:?}");
        }
        assert_eq!(refusals.len(), refused.len(), "one line for each refusal and none for a file that went along: {said:?}");
        assert!(refusals.iter().any(|note| note.contains("another program is using it")), "the file that is held shut says why: {said:?}");

        // A folder is its path in the words, quoted as a path with a space in it is, and what goes along with the message is untouched by it.
        let folder = dir.join("a folder (x) y");
        std::fs::create_dir(&folder).unwrap();
        view.update(cx, |view, cx| view.drop_paths(std::slice::from_ref(&folder), window, cx));
        assert_eq!(view.read(cx).draft(cx), path_words(std::slice::from_ref(&folder)));
        assert_eq!(view.read(cx).attached().len(), expected.len());
    })
    .unwrap();
    drop(held);
    let _ = std::fs::remove_file(&huge);
}
