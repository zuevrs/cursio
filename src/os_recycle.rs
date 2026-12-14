//! The Recycle Bin of Windows: where a file goes that a person has taken away and may want back (the bin on the row of a custom look,
//! `theme::custom::delete`). It is no folder that a program moves a file into and finds it again by: the shell keeps a record beside every file that
//! it takes in, and that record is what lets the person put the file back from the window of the Bin. So the shell is asked to take the file in:
//! `SHFileOperationW` with `FO_DELETE` and `FOF_ALLOWUNDO`, which is a move into the bin and no deletion for as long as the bin can take the file.
//!
//! The call is declared here, as `os_identity` declares its own, and nothing is linked but the system library that has it. What the call is given
//! is made by functions with no system in them (`request`, `names`), so that a test on any system reads exactly what the shell would be told. A Windows that runs the tests asks the
//! real bin with a file that the test made in a folder of its own and takes out again (`real_bin_tests`); the one call that a custom look makes (`theme::custom::delete`) is none in a build of
//! the tests, so that no other test can put a file into the real bin of the person who runs it. On any other system there is no such bin, and what this file has outside of tests is `Refused::Stopped`,
//! the one word of a refusal that the helper of `uninstall::pc` names on every system.
//!
//! The shell takes a folder in as it takes a file, with a path that has no `\` at its end: the helper that the last button of `Remove Cursio from this PC` starts (`uninstall::pc`) gives it the folder of a
//! program that was unpacked from a zip, once the program has ended.

/// `FO_DELETE` of `shellapi.h`: the operation that takes files away; the bin takes them in where `FOF_ALLOWUNDO` is said, and without it they are removed.
#[cfg(any(windows, test))]
const FO_DELETE: u32 = 0x0003;
/// No window with a bar that fills while the shell works.
#[cfg(any(windows, test))]
const FOF_SILENT: u16 = 0x0004;
/// No question: the person was asked once in Cursio's own window, and said yes.
#[cfg(any(windows, test))]
const FOF_NOCONFIRMATION: u16 = 0x0010;
/// Put the file in the Recycle Bin, where the bin can take it. Without this flag the call removes the file for good.
#[cfg(any(windows, test))]
const FOF_ALLOWUNDO: u16 = 0x0040;
/// No window for an error: the caller says it in its own words.
#[cfg(any(windows, test))]
const FOF_NOERRORUI: u16 = 0x0400;
/// A file that the bin cannot take (a drive that has no bin, a file that is too big for it, a bin that the company has switched off) is removed for
/// good by the call, with no question, when `FOF_NOCONFIRMATION` is said. This flag keeps the question of the system for exactly that case.
#[cfg(any(windows, test))]
const FOF_WANTNUKEWARNING: u16 = 0x4000;

/// What the call is told to do and how. The values are those of `shellapi.h`.
#[cfg(any(windows, test))]
const FLAGS: u16 = FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_SILENT | FOF_NOERRORUI | FOF_WANTNUKEWARNING;

/// The longest path that the call takes, in UTF-16 units, without the zeros that end it: `MAX_PATH` is 260 and counts the zero of the end of a path.
#[cfg(any(windows, test))]
const LONGEST: usize = 259;

/// What the shell is asked to do with a file: the operation, its flags, and the list of the names (`names`) that it is done to. The record that the
/// call takes is made of this.
#[cfg(any(windows, test))]
#[derive(Debug, PartialEq, Eq)]
struct Request {
    function: u32,
    flags: u16,
    from: Vec<u16>,
}

/// What is asked of the shell to put the file `file` (a path written as text) in the Recycle Bin, or why it is not asked at all.
#[cfg(any(windows, test))]
fn request(file: &str) -> Result<Request, String> {
    Ok(Request { function: FO_DELETE, flags: FLAGS, from: names(file)? })
}

/// The list of names that the call takes for one file: its whole path, with `\` between the names, in UTF-16, with two zeros at the end (the end of
/// the name, and the end of the list). A path that cannot be given as it is, is not given, and the reason is one that the person can read:
///
/// - the call reads a path that is not whole (no drive, no share) as one to find from where the program is, which is not where the file is, and it
///   removes a file for good where it cannot find the bin's way to it, whatever the flags say;
/// - `*` and `?` make a pattern of a name, which may name more files than one (no name of a file has them, so none is meant);
/// - it does not take a path that begins `\\?\` or `\\.\`, nor one that is `MAX_PATH` long or more, nor one that ends in `\`, which is a folder.
#[cfg(any(windows, test))]
fn names(path: &str) -> Result<Vec<u16>, String> {
    let path = path.replace('/', "\\");
    if path.starts_with("\\\\?\\") || path.starts_with("\\\\.\\") {
        return Err(tr!("its path is one of the long kind, which the bin does not take").to_string());
    }
    // A share is `\\server\share\...`: the two at the front and one after each of the two names make four.
    let on_a_share_with_no_name = path.starts_with("\\\\") && path.matches('\\').count() < 4;
    if !crate::marks::is_a_whole_place(&path) || on_a_share_with_no_name {
        return Err(tr!("its path does not begin with a drive or a share, and the bin needs the whole path").to_string());
    }
    if path.ends_with('\\') {
        return Err(tr!("it is a folder, and the bin is only asked for files").to_string());
    }
    if path.chars().any(|letter| matches!(letter, '*' | '?') || letter.is_control()) {
        return Err(tr!("its path has a letter in it that no file name has").to_string());
    }
    let mut units: Vec<u16> = path.encode_utf16().collect();
    if units.len() > LONGEST {
        return Err(tr!("its path is too long for the bin").to_string());
    }
    units.extend([0, 0]);
    Ok(units)
}

/// What the shell answers when it does not do it, in words that read after "The Recycle Bin did not take it:". Most codes are those of `shellapi.h` (`DE_*`), which are not the codes of the
/// system's errors, but the call hands on two of the system's own as they are, and a run on a PC found both: 2 and 3 for a file or a folder that is not there, and 32 and 33 for a file that
/// another program holds open without letting it be moved. Any other code is told as it is.
#[cfg(any(windows, test))]
fn failure_words(code: i32) -> String {
    match code {
        0x75 => tr!("it was canceled").to_string(),
        0x78 => tr!("the system does not let the file be changed, or another program has it open").to_string(),
        0x79 | 0x81 => tr!("its path is too long for the bin").to_string(),
        0x85 => tr!("the file is too big for the bin").to_string(),
        0x2 | 0x3 | 0x7c | 0x402 => tr!("the file is not there, or its path is not a good one").to_string(),
        0x20 | 0x21 => tr!("another program has the file open").to_string(),
        other => tr_f!("the system answered with the code {code}", code = format!("{other:#x}")),
    }
}

/// Why the shell did not put a file in the bin, for a caller that tries again after a stop and must not after a No. Only a Windows asks the shell, so only a Windows (and a test of the caller, which
/// stands in for it) has a No to tell of: on any other system the variant is not there, and neither is `words`, which only `recycle` reads.
#[derive(Debug, PartialEq, Eq)]
pub enum Refused {
    /// The person answered No to the question that the shell asks before it deletes a file for good (a file that is too big for the bin, or on a drive that has none): asking again puts the same question to them again.
    #[cfg(any(windows, test))]
    Declined(String),
    /// The shell could not do it, in these words: another program may have the file open for a moment, so it may work a little later.
    Stopped(String),
}

#[cfg(windows)]
impl Refused {
    /// The words of the refusal, whichever it was.
    pub fn words(self) -> String {
        match self {
            Refused::Declined(words) | Refused::Stopped(words) => words,
        }
    }
}

/// Puts the file in the Recycle Bin of the person who runs the program, from where it can be put back. The shell is asked once and the answer is
/// waited for; a file that is gone by then is the caller's to see (`theme::custom::delete`). A build of the tests has it for `real_bin_tests` alone.
#[cfg(windows)]
pub fn recycle(file: &std::path::Path) -> Result<(), String> {
    recycle_or_decline(file).map_err(Refused::words)
}

/// `recycle`, saying whether the shell stopped or the person answered No to its question (`Refused`).
#[cfg(windows)]
pub fn recycle_or_decline(file: &std::path::Path) -> Result<(), Refused> {
    use std::ffi::c_void;

    // The record of `shellapi.h` that the call takes. A 32-bit program has it packed to one byte (the header says `pshpack1.h`), a 64-bit one has the
    // fields where their size puts them; the two sizes are pinned so that a record that is not the system's is no build.
    #[cfg_attr(target_arch = "x86", repr(C, packed(1)))]
    #[cfg_attr(not(target_arch = "x86"), repr(C))]
    struct Operation {
        window: *mut c_void,
        function: u32,
        from: *const u16,
        to: *const u16,
        flags: u16,
        any_aborted: i32,
        mappings: *mut c_void,
        title: *const u16,
    }
    #[cfg(target_arch = "x86")]
    const _: () = assert!(size_of::<Operation>() == 30);
    #[cfg(target_pointer_width = "64")]
    const _: () = assert!(size_of::<Operation>() == 56);

    #[link(name = "shell32")]
    unsafe extern "system" {
        fn SHFileOperationW(operation: *mut Operation) -> i32;
    }

    let said = |why: String| tr_f!("could not put {} in the Recycle Bin: {}", file.display(), why);
    let text = file.to_str().ok_or_else(|| Refused::Stopped(said(tr!("its name is not text").to_string())))?;
    let asked = request(text).map_err(|why| Refused::Stopped(said(why)))?;
    let mut operation = Operation {
        window: std::ptr::null_mut(),
        function: asked.function,
        from: asked.from.as_ptr(),
        to: std::ptr::null(),
        flags: asked.flags,
        any_aborted: 0,
        mappings: std::ptr::null_mut(),
        title: std::ptr::null(),
    };
    // SAFETY: `operation` is a record of the shape that the call takes (pinned above), and `from` points into `asked`, a list of UTF-16 that is
    // ended by two zeros and stays where it is through the call; no other pointer is set, and the call keeps none of them.
    let code = unsafe { SHFileOperationW(&mut operation) };
    let aborted = operation.any_aborted != 0;
    match (code, aborted) {
        (0, false) => Ok(()),
        (_, true) => Err(Refused::Declined(said(failure_words(0x75)))),
        (code, false) => Err(Refused::Stopped(said(failure_words(code)))),
    }
}

#[cfg(all(test, windows))]
mod real_bin_tests;

#[cfg(test)]
mod tests {
    use super::*;

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain([0, 0]).collect()
    }

    #[test]
    fn the_shell_is_asked_to_delete_with_undo_and_to_ask_nothing_but_the_one_question_of_a_file_that_cannot_be_kept() {
        // The values are those of `shellapi.h`: FOF_SILENT 4, FOF_NOCONFIRMATION 0x10, FOF_ALLOWUNDO 0x40, FOF_NOERRORUI 0x400, FOF_WANTNUKEWARNING 0x4000.
        assert_eq!((FO_DELETE, FLAGS), (3, 0x4454));
        assert_ne!(FLAGS & FOF_ALLOWUNDO, 0, "without it the call removes the file for good");
        for asked in [FOF_SILENT, FOF_NOCONFIRMATION, FOF_NOERRORUI] {
            assert_ne!(FLAGS & asked, 0);
        }
        assert_ne!(FLAGS & FOF_WANTNUKEWARNING, 0, "a file that the bin cannot take is not removed with no word");
        let asked = request(r"C:\Users\me\AppData\Roaming\cursio\schemes\midnight.toml").unwrap();
        assert_eq!(asked.function, FO_DELETE);
        assert_eq!(asked.flags, FLAGS);
        assert_eq!(asked.from, wide(r"C:\Users\me\AppData\Roaming\cursio\schemes\midnight.toml"));
    }

    #[test]
    fn a_path_is_given_whole_with_a_backslash_between_its_names_and_two_zeros_at_its_end() {
        let list = names("C:/Users/me/a b/\u{43f}.toml").unwrap();
        assert_eq!(list, wide("C:\\Users\\me\\a b\\\u{43f}.toml"), "the slash is a backslash, and a Russian letter is the one UTF-16 unit that it is");
        assert_eq!(list[list.len() - 2..], [0, 0]);
        assert_eq!(list.iter().filter(|&&unit| unit == 0).count(), 2, "no zero but the two at the end");
        assert_eq!(names(r"d:\x.toml").unwrap(), wide(r"d:\x.toml"));
        assert_eq!(names(r"\\server\share\dir\x.toml").unwrap(), wide(r"\\server\share\dir\x.toml"));
    }

    #[test]
    fn a_path_that_the_call_would_read_otherwise_than_it_is_meant_is_not_given_to_it() {
        for (path, said) in [
            (r"schemes\midnight.toml", "begin with a drive"),
            (r"midnight.toml", "begin with a drive"),
            (r"\Users\me\midnight.toml", "begin with a drive"),
            (r"C:midnight.toml", "begin with a drive"),
            (r"\\server\midnight.toml", "begin with a drive"),
            ("", "begin with a drive"),
            (r"\\?\C:\Users\me\midnight.toml", "long kind"),
            (r"\\.\C:\midnight.toml", "long kind"),
            (r"C:\Users\me\schemes\", "folder"),
            (r"C:\Users\me\*.toml", "no file name has"),
            (r"C:\Users\me\mid?ight.toml", "no file name has"),
            ("C:\\Users\\me\\a\nb.toml", "no file name has"),
            ("C:\\Users\\me\\a\0b.toml", "no file name has"),
        ] {
            let why = request(path).unwrap_err();
            assert!(why.contains(said), "{path:?}: {why}");
            assert!(!why.contains(": "), "{path:?}: the caller shows what follows the last colon, and this is all of it: {why}");
        }
        // The longest path that the call takes is 259 units, and one more is too long.
        let name = |units: usize| format!("C:\\{}", "a".repeat(units - 3));
        assert!(names(&name(259)).is_ok());
        assert!(names(&name(260)).unwrap_err().contains("too long"));
    }

    #[test]
    fn the_codes_that_the_shell_answers_with_are_said_in_words_and_the_others_as_they_are() {
        assert!(failure_words(0x75).contains("canceled"));
        assert!(failure_words(0x78).contains("open"));
        assert!(failure_words(0x79).contains("too long") && failure_words(0x81).contains("too long"));
        assert!(failure_words(0x85).contains("too big"));
        assert!(failure_words(0x7c).contains("not there") && failure_words(0x402).contains("not there"));
        // The system's own errors that the call hands on: a file that is not there (2, 3) and one that another program holds open (32, 33), which a run on a PC answered with 2 and 32.
        assert!(failure_words(0x2).contains("not there") && failure_words(0x3).contains("not there"));
        assert!(failure_words(0x20).contains("open") && failure_words(0x21).contains("open"));
        assert_eq!(failure_words(0x1234), "the system answered with the code 0x1234");
        for code in [0x75, 0x78, 0x79, 0x81, 0x85, 0x7c, 0x402, 0x2, 0x3, 0x20, 0x21, 5] {
            assert!(!failure_words(code).contains(": "), "{code:#x}");
        }
    }

    #[test]
    fn the_words_that_a_refusal_gives_the_person_are_in_the_language_of_the_window() {
        // The window shows what follows the last colon of these (`workspace::look_delete`): a Russian window that read `it was canceled` there would say half of its sentence in English.
        let _speaking = crate::testkit::i18n::forced::speak(crate::i18n::Lang::Ru);
        let in_russian = |text: &str| text.chars().any(|letter| ('\u{430}'..='\u{44f}').contains(&letter));
        let mut said: Vec<String> = [0x75, 0x78, 0x79, 0x81, 0x85, 0x7c, 0x402, 0x2, 0x3, 0x20, 0x21, 0x1234].map(failure_words).to_vec();
        for path in [r"schemes\midnight.toml", r"\\?\C:\x.toml", r"C:\Users\me\schemes\", r"C:\Users\me\*.toml", &format!("C:\\{}", "a".repeat(300))] {
            said.push(request(path).unwrap_err());
        }
        for words in said {
            assert!(in_russian(&words), "no Russian in: {words}");
            assert!(!words.contains(": "), "{words}");
        }
    }
}
