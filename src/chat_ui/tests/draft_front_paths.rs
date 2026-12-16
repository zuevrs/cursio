//! The reader of a draft that was kept with a mark of what stood in front (`draft_front::place`), with files spelled as Windows has them: a drive with a space and Cyrillic letters, the long spelling, a
//! share, one name in many folders, and a spelling that is not the one that the mark was kept with. The paths are only text to it: it is told which files are still there, and here that is a set of
//! strings, so nothing asks the disk, which for a share is a question put to the network. The spellings are plain strings on every system, so a Unix reads these as the same words.

use crate::chat_ui::draft_front::{Aside, Rules, place};
use crate::scrollsave::{ChatDraft, Front, SavedChip};

/// Eight files that are no one file: drives with a space and Cyrillic letters, a small drive letter, the long spelling, two shares and a share written with forward slashes.
const EIGHT: [&str; 8] = [
    r"C:\Users\Иван Петров\Документы\план (1).txt",
    r"D:\Мои документы\Проект (2)\черновик 1.txt",
    r"E:\Рабочий диск 2\a b.txt",
    r"c:\Users\Иван Петров\Рабочий стол\схема – финал.pdf",
    r"\\?\C:\Users\Иван Петров\длинный путь.txt",
    r"\\nas-01\Общие документы\отчёт 2026.pdf",
    r"\\?\UNC\nas-01\Общие документы\баланс.xlsx",
    r"//nas-01/share/forward slashes.txt",
];

/// The one file of the field's own, which is none of the eight.
const REPLY: &str = r"C:\Users\Иван Петров\Загрузки\ответ (1).txt";

/// The same name `notes.txt` in nine places: folders of a drive, of another, of a share, and the same place spelled long, with forward slashes and as a share by its long spelling.
const NOTES: [&str; 9] = [
    r"C:\a\notes.txt",
    r"C:\b\notes.txt",
    r"D:\a\notes.txt",
    r"D:\b\notes.txt",
    r"\\nas-01\a\notes.txt",
    r"\\nas-01\b\notes.txt",
    r"\\?\C:\a\notes.txt",
    r"C:/a/notes.txt",
    r"\\?\UNC\nas-01\a\notes.txt",
];

fn names(files: &[&str]) -> Vec<String> {
    files.iter().map(|file| file.to_string()).collect()
}

/// The saved draft of a field with `front` in front of its own words, as `ChatView::draft_now` makes it: the words joined by a blank line, the files of the front first and then the field's own, each once,
/// and the mark of what stood in front.
fn kept(front: (&str, &[&str]), own: (&str, &[&str])) -> ChatDraft {
    let words: Vec<&str> = [front.0, own.0].into_iter().filter(|text| !text.trim().is_empty()).collect();
    let mut files = names(front.1);
    for file in names(own.1) {
        if !files.contains(&file) {
            files.push(file);
        }
    }
    ChatDraft { text: words.join("\n\n"), files, front: Some(Front { text: front.0.to_string(), files: names(front.1) }), ..Default::default() }
}

/// The place of `path` written another way: `how` 0 is a small drive letter for the capital, 1 is slashes for backslashes, and 2 is the long spelling.
fn respelled(how: usize, path: &str) -> String {
    match how {
        0 => path.replacen("C:", "c:", 1),
        1 => path.replace('\\', "/"),
        _ => format!(r"\\?\{path}"),
    }
}

/// What the field takes of the saved draft where a message carries `most` files, all of which are still there (the window is told so from what the disk said, and here nothing asks it).
fn placed(saved: &ChatDraft, most: usize) -> (ChatDraft, Option<Aside>) {
    let is_pick = |_: &str| false;
    let room_for_pick = |held: usize| held < 2;
    let here = |_: &str| true;
    place(saved.clone(), &Rules { most, is_pick: &is_pick, room_for_pick: &room_for_pick, here: &here })
}

#[test]
fn eight_files_in_the_spellings_of_windows_find_room_and_the_draft_is_read_back_as_it_was_kept() {
    let saved = kept(("the draft", &EIGHT[..5]), ("the reply", &EIGHT[5..]));
    assert_eq!(saved.files, names(&EIGHT));
    let (field, aside) = placed(&saved, 8);
    assert_eq!(field, saved, "the draft is the field's, the mark and all");
    assert_eq!(aside, None, "and nothing is put aside");
}

#[test]
fn a_draft_aside_of_eight_such_files_stays_aside_whole_and_the_reply_keeps_its_own_file() {
    let saved = kept(("the draft", &EIGHT), ("the reply", &[REPLY]));
    assert_eq!(saved.files.len(), 9, "the two are more files than a message carries");
    let (field, aside) = placed(&saved, 8);
    let aside = aside.expect("the draft is put aside");
    assert_eq!((field.text.as_str(), field.files.clone()), ("the reply", names(&[REPLY])), "the field has the reply and its file");
    assert_eq!((aside.text.as_str(), aside.files.clone()), ("the draft", names(&EIGHT)), "the draft is aside with its eight files, each as it was spelled and in its order");
    assert_eq!(field.front, None, "what the field reads has no mark of its own");
}

#[test]
fn one_name_in_many_places_is_as_many_files_and_what_has_no_room_is_found_by_its_place_and_not_by_its_name() {
    // No mark: nine files of one name, and the one that has no room is the ninth by the order they stand in, with its whole path.
    let plain = ChatDraft { text: "words".into(), files: names(&NOTES), ..Default::default() };
    let (field, aside) = placed(&plain, 8);
    assert_eq!(field.files, names(&NOTES[..8]), "the field has the first eight, each by its path");
    assert_eq!(aside.expect("what has no room is aside").files, names(&NOTES[8..]), "and the ninth, which has the name of the others, is aside by its own path");
    // A mark: the draft in front has eight and the reply has the ninth, and they come back as the two places that they were.
    let saved = kept(("the draft", &NOTES[..8]), ("the reply", &NOTES[8..]));
    let (field, aside) = placed(&saved, 8);
    assert_eq!(field.files, names(&NOTES[8..]), "the reply keeps its file");
    assert_eq!(aside.expect("the draft is aside").files, names(&NOTES[..8]), "and the draft has its eight, none taken for another by its name");
}

#[test]
fn a_mark_that_was_kept_with_one_spelling_where_the_draft_has_another_is_taken_for_nothing_and_no_file_is_let_go_of() {
    let saved = kept(("the draft", &EIGHT), ("the reply", &[REPLY]));
    // The same place, written otherwise than the mark was kept with it: a small drive letter for a capital, a slash for a backslash, the long spelling.
    for (how, what) in ["a small drive letter for a capital", "slashes for backslashes", "the long spelling"].into_iter().enumerate() {
        let mut draft = saved.clone();
        draft.files[0] = respelled(how, &draft.files[0]);
        assert_ne!(draft.files[0], saved.files[0], "{what}: the first file is spelled otherwise");
        let (field, aside) = placed(&draft, 8);
        let aside = aside.unwrap_or_else(|| panic!("{what}: what has no room is aside"));
        // The mark is not what the draft is now: the words stay whole in the field, as they do for a draft that was kept without a mark, and the file that has no room is the last, aside, alone.
        assert_eq!(field.text, draft.text, "{what}: the words stay whole in the field");
        assert_eq!(field.files, draft.files[..8], "{what}: the field has what a message carries, in the order of the draft");
        assert_eq!((aside.text.as_str(), aside.files.clone()), ("", names(&[REPLY])), "{what}: and the file that had no room is aside, alone");
    }
}

#[test]
fn chips_with_the_names_of_files_stand_where_their_words_stand_whatever_the_bytes_of_the_letters() {
    // Names of other alphabets and of the planes beyond the first: a byte is not a letter, and the places of the chips are bytes of the words.
    let face = '\u{1F600}';
    let front_words = format!("смотри @план ({face}) и @отчёт");
    let own_words = format!("и @{face}-файл.txt");
    let chip = |words: &str, name: &str, id: &str| {
        let start = words.find(name).unwrap();
        SavedChip { start, end: start + name.len(), id: id.into(), label: name.trim_start_matches('@').into() }
    };
    let in_front = [chip(&front_words, "@план", "f1"), chip(&front_words, "@отчёт", "f2")];
    let own = chip(&own_words, &format!("@{face}-файл.txt"), "f3");
    let mut saved = kept((&front_words, &EIGHT), (&own_words, &[REPLY]));
    let shift = front_words.len() + "\n\n".len();
    saved.chips = vec![in_front[0].clone(), in_front[1].clone(), SavedChip { start: own.start + shift, end: own.end + shift, ..own.clone() }];
    let (field, aside) = placed(&saved, 8);
    let aside = aside.expect("the draft is aside");
    assert_eq!(aside.chips, in_front, "the chips of the draft stand where they stood in its words");
    assert_eq!(field.chips, std::slice::from_ref(&own), "the chip of the reply stands where it stands in the reply's words");
    assert_eq!(&field.text[own.start..own.end], format!("@{face}-файл.txt"));
    assert_eq!(&aside.text[in_front[1].start..in_front[1].end], "@отчёт");
}
