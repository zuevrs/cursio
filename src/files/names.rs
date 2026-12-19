//! Why a name cannot be used for a new file or folder on this computer. Windows keeps a name from a file that a Mac or a Linux keeps as it is: a colon in it
//! makes a stream of another file, a name that belongs to a device (`NUL`) makes no file, and a dot or a blank at the end is dropped. The Files panel's new
//! file or folder and a plan's Save to file ask for each part of the name they are given, so that the two say the same thing and the disk is not asked.

/// Why `part`, a name between two slashes, cannot be used here, as the words that follow a colon (`The file was not made: a name cannot hold a colon here`):
/// none on a Mac or a Linux, where every part is a name.
pub(crate) fn why_not(part: &str) -> Option<String> {
    why_not_on(cfg!(windows), part)
}

/// `why_not` for a system that is said, so that what Windows keeps from a name is tested wherever the tests run.
pub(crate) fn why_not_on(windows: bool, part: &str) -> Option<String> {
    if !windows {
        return None;
    }
    if let Some(found) = part.chars().find(|&c| matches!(c, ':' | '<' | '>' | '"' | '|' | '?' | '*')) {
        return Some(cannot_hold(found));
    }
    if let Some(device) = crate::os_fs::device_named(part) {
        return Some(crate::io_words::device_words(&device));
    }
    if part.ends_with(['.', ' ']) {
        return Some(tr!("a name cannot end with a dot or a blank here").to_string());
    }
    None
}

/// What a name cannot hold, said for the character that was found in it.
fn cannot_hold(found: char) -> String {
    match found {
        ':' => tr!("a name cannot hold a colon here"),
        '<' => tr!("a name cannot hold a less-than sign here"),
        '>' => tr!("a name cannot hold a greater-than sign here"),
        '"' => tr!("a name cannot hold a double quote here"),
        '|' => tr!("a name cannot hold a bar here"),
        '?' => tr!("a name cannot hold a question mark here"),
        _ => tr!("a name cannot hold a star here"),
    }
    .to_string()
}