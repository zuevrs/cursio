//! What ⌘V puts in the field of a Thread when what was copied is a file, or words that are the path of one: a picture goes along with the message, as a picture that
//! is dropped on the field does (`ChatView::attach`), and anything else stays its path in the words. A file copied in the Finder (or by a tool that leaves its file) was
//! pasted as its path, as every file is, so the same picture was a picture when it was dropped and a line of text when it was pasted, and so were the words of a tool
//! that puts the picture's own path beside the picture's bytes (`fix205_thread_paste_picture`). Which file is a picture and which words name one is decided here, as
//! plain functions; the paste itself is `ChatView::paste_picture`, and where a picture cannot go (the agent takes none, it is too large) `attach` says so.

use super::*;

/// The most bytes of words that are looked at for a path: a path is at most 1,024 bytes (`PATH_MAX`), and written as a `file:` address with every byte escaped it is under
/// three times that. A paste of 20 MB is not a path, and is not read to find that out.
const MOST_WORDS: usize = 4096;

/// Whether the file at `path` is a plain file, found without following a link. Nothing but a plain file is opened for what a clipboard says: a pipe or a device that is called `x.png`
/// would stop whoever reads it, and a link may lead anywhere. The disk is asked on a thread of its own and waited for a moment (`stuck_disk::asked_in`): a file in a folder that does not answer is not known to be a
/// plain file, and stays its path in the words.
fn is_plain_file(path: &Path) -> bool {
    let asked = path.to_path_buf();
    crate::stuck_disk::asked_in("paste", path, move || std::fs::symlink_metadata(&asked).is_ok_and(|meta| meta.file_type().is_file())).unwrap_or(false)
}

/// Whether the file at `path` is a picture that goes along with a message as a file: its ending says so (`is_picture`), or its first bytes do (`picture_files::sniff`: a photo that
/// has the ending of another kind, or none), and it is a plain file.
pub(super) fn is_plain_picture(path: &Path) -> bool {
    is_plain_file(path) && (is_picture(path) || picture_files::sniff(path).is_some())
}

/// Copied files told apart: the pictures, which go along with the message, and the paths that are words (a file that is no picture, a folder, a picture that is not there
/// or is no plain file). Each keeps the order that it was copied in. What is in a file is looked at for no more of those whose ending says nothing than a message carries
/// (`MOST_FILES`): a folder of a thousand files that were copied is not opened a thousand times (a file kept in a cloud is fetched to be read), and the pictures that came
/// after that many would not go along in any case.
pub(super) fn sort(paths: Vec<PathBuf>) -> (Vec<PathBuf>, Vec<PathBuf>) {
    let mut looked_into = 0;
    paths.into_iter().partition(|path| {
        if is_picture(path) {
            return is_plain_file(path);
        }
        looked_into += 1;
        looked_into <= MOST_FILES && is_plain_picture(path)
    })
}

/// The picture that the words on the clipboard name, when they are one text that is that and nothing else (`picture_named`). A picture's bytes beside the words change
/// nothing: the file that the words name is the picture, and it is the file that goes along, with its own name.
pub(super) fn picture_in(item: &ClipboardItem) -> Option<PathBuf> {
    let mut texts = item.entries().iter().filter_map(|entry| match entry {
        ClipboardEntry::String(text) => Some(text.text().as_str()),
        _ => None,
    });
    let words = texts.next()?;
    if texts.next().is_some() {
        return None;
    }
    picture_named(words)
}

/// The picture that `words` name, when they are only that: one absolute path, or the `file:` address of one (`osc::file_path`: this Mac's own, with the escapes that an
/// address has), with one pair of double quotes round it where `path_words` would have put them, of a plain file that is a picture by its ending (`is_plain_picture`).
/// The disk is asked about that one path and about nothing else.
fn picture_named(words: &str) -> Option<PathBuf> {
    if words.len() > MOST_WORDS {
        return None;
    }
    let word = path_of_word(words.trim());
    if word.chars().any(char::is_control) {
        return None;
    }
    let path = if word.get(..5).is_some_and(|head| head.eq_ignore_ascii_case("file:")) {
        PathBuf::from(crate::osc::file_path(word.as_bytes())?)
    } else {
        PathBuf::from(word)
    };
    (path.is_absolute() && is_plain_picture(&path)).then_some(path)
}
