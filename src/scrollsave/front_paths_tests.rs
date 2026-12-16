//! What the mark of what stood in front of a draft (`Front`) keeps of the paths of its files when they are spelled as Windows has them: a drive and folders with a space and letters of other alphabets, the
//! long spelling that `canonicalize` gives (`\\?\C:\a`, `\\?\UNC\host\share\a`), a share, one name in many folders, and names with letters outside the first plane of Unicode. The draft is a JSON file,
//! so each `\` of a path is `\\` in it; what these tests say is that the strings come back as they went in, in their order, whatever else is changed beside them, and that a file written before the
//! mark existed reads as it did. The paths are only text here: nothing makes a `Path` of one or asks the disk about it, which for a share is a question put to the network. The spellings are plain strings
//! on every system, so a Unix reads these as the same words.

use super::*;
use crate::testkit::scratch;

/// Drives and folders as a person has them: a space, brackets, Cyrillic letters, an en dash, a small drive letter.
const ON_DRIVES: [&str; 4] = [
    r"D:\Мои документы\Проект (2)\черновик 1.txt",
    r"E:\Рабочий диск 2\a b.txt",
    r"c:\Users\Иван Петров\Рабочий стол\схема – финал.pdf",
    r"F:\Фото 2026 (лето)\IMG 0001.png",
];

/// The long spelling of a path with a drive (and of the first of `ON_DRIVES`), a share, a share by its long spelling, and a share written with forward slashes.
const LONG_AND_SHARES: [&str; 5] = [
    r"\\?\C:\Users\Иван Петров\a.txt",
    r"\\?\UNC\сервер\Общая папка\b.txt",
    r"\\nas-01\Общие документы\отчёт 2026.pdf",
    r"//nas-01/share/forward slashes.txt",
    r"\\?\D:\Мои документы\Проект (2)\черновик 1.txt",
];

fn names<S: AsRef<str>>(files: &[S]) -> Vec<String> {
    files.iter().map(|file| file.as_ref().to_string()).collect()
}

/// The saved draft of a field with `front` in front of its own words, as `ChatView::draft_now` makes it: the words joined by a blank line, the files of the front first and then the field's own, each
/// once, and the mark of what stood in front.
fn kept(front: (&str, &[String]), own: (&str, &[String])) -> ChatDraft {
    let words: Vec<&str> = [front.0, own.0].into_iter().filter(|text| !text.trim().is_empty()).collect();
    let mut files = front.1.to_vec();
    for file in own.1 {
        if !files.contains(file) {
            files.push(file.clone());
        }
    }
    ChatDraft { text: words.join("\n\n"), files, front: Some(Front { text: front.0.to_string(), files: front.1.to_vec() }), ..Default::default() }
}

/// What a draft written under `keys` says, as the reader of the file takes it up: the JSON after the header, as a value.
fn written(state: &Path, key: &str) -> (Vec<u8>, serde_json::Value) {
    let bytes = fs::read(draft_path(state, key)).unwrap();
    let json = bytes.strip_prefix(CHAT_DRAFT_HEADER).expect("a draft with files is a structured file");
    let value = serde_json::from_slice(json).unwrap();
    (json.to_vec(), value)
}

fn strings(value: &serde_json::Value) -> Vec<String> {
    value.as_array().unwrap().iter().map(|path| path.as_str().unwrap().to_string()).collect()
}

#[test]
fn the_paths_of_the_mark_stand_in_the_file_as_strings_with_every_backslash_written_twice() {
    let state = scratch::fresh("front-paths-trace");
    let keys = ["chat-session::front-paths-trace".to_string()];
    let in_front = names(&ON_DRIVES[..2]);
    let draft = kept(("the draft", &in_front), ("the reply", &names(&LONG_AND_SHARES[..3])));
    write_chat_draft_in(&state, &keys, &draft).unwrap();
    let (json, value) = written(&state, &keys[0]);
    // The fields of the file are the three that the draft has, and the files stand twice: once as the whole of them, once as the beginning that stood in front.
    let mut fields: Vec<&str> = value.as_object().unwrap().keys().map(String::as_str).collect();
    fields.sort_unstable();
    assert_eq!(fields, ["files", "front", "text"]);
    assert_eq!(strings(&value["files"]), draft.files);
    assert_eq!(strings(&value["front"]["files"]), in_front);
    assert_eq!(value["front"].as_object().unwrap().len(), 2, "the mark has its words and its files, and nothing else");
    // Each backslash of a path is two in the file, and a slash, a space and a letter of another alphabet are what they were.
    let text = String::from_utf8(json).expect("the file is text");
    for path in &draft.files {
        assert!(text.contains(&path.replace('\\', "\\\\")), "{path} stands in the file with its separators doubled");
    }
    assert_eq!(read_chat_draft_in(&state, &keys), Some(draft));
}

#[test]
fn drives_and_folders_with_a_space_and_letters_of_other_alphabets_come_back_as_written_with_their_mark() {
    // The state folder is under such names too (a person's folder on a PC is `C:\Users\Иван Петров\AppData\...`), and so is the name of the computer in the keys.
    let state = scratch::fresh("front-paths-drives").join("Мой диск (D)").join("cursio state");
    fs::create_dir_all(&state).unwrap();
    let keys = ["chat-session:Рабочий ПК:front-drives".to_string(), "chat-pane:Рабочий ПК:7".to_string()];
    let in_front = names(&ON_DRIVES[..3]);
    let own = names(&ON_DRIVES[2..]);
    let draft = kept(("черновик", &in_front), ("ответ", &own));
    assert_eq!(draft.files, names(&ON_DRIVES), "the file that stood in front and is the field's own is one file, at its place in front");
    write_chat_draft_in(&state, &keys, &draft).unwrap();
    for key in &keys {
        assert_eq!(read_chat_draft_in(&state, std::slice::from_ref(key)), Some(draft.clone()), "under {key}");
    }
}

#[test]
fn the_long_spelling_and_the_shares_come_back_as_they_were_spelled_and_none_is_folded_into_another() {
    let state = scratch::fresh("front-paths-far");
    let keys = ["chat-session::front-paths-far".to_string()];
    // The first of `ON_DRIVES` is here in its long spelling too: a mark and a draft say what they were given, and one place spelled two ways is two strings.
    let files = [names(&LONG_AND_SHARES), names(&ON_DRIVES[..1])].concat();
    let draft = kept(("from the share", &files[..3]), ("here", &files[3..]));
    write_chat_draft_in(&state, &keys, &draft).unwrap();
    let back = read_chat_draft_in(&state, &keys).expect("the draft is read");
    assert_eq!(back.files, files, "every spelling is kept, as it was written");
    assert_eq!(back.front.as_ref().map(|front| front.files.clone()), Some(files[..3].to_vec()), "and the mark has the first three of them");
    assert_eq!(back, draft);
}

#[test]
fn one_name_in_many_folders_is_as_many_files_in_the_mark_and_in_the_draft() {
    let state = scratch::fresh("front-paths-names");
    let keys = ["chat-session::front-paths-names".to_string()];
    // Folders on one drive, on others, on a share, in the long spelling, with forward slashes, and with other letters in the case of the name: none is another's.
    let same = names(&[
        r"C:\a\notes.txt",
        r"C:\b\notes.txt",
        r"D:\a\notes.txt",
        r"\\nas-01\a\notes.txt",
        r"\\?\C:\a\notes.txt",
        r"C:/a/notes.txt",
        r"c:\a\notes.txt",
        r"C:\A\Notes.txt",
    ]);
    let draft = kept(("one", &same[..5]), ("two", &same[5..]));
    assert_eq!(draft.files.len(), same.len(), "none of them is taken for another");
    write_chat_draft_in(&state, &keys, &draft).unwrap();
    let back = read_chat_draft_in(&state, &keys).expect("the draft is read");
    assert_eq!(back.files, same);
    assert_eq!(back.front.map(|front| front.files), Some(same[..5].to_vec()));
}

#[test]
fn the_files_keep_their_order_over_a_save_a_reload_and_a_save_of_what_was_read() {
    let state = scratch::fresh("front-paths-order");
    let keys = ["chat-session::front-paths-order".to_string()];
    // Drives, shares and long spellings in an order that no sort would give.
    let order = names(&[
        r"E:\Рабочий диск 2\z.txt",
        r"C:\Users\Иван Петров\a.txt",
        r"\\nas-01\Общие документы\m.pdf",
        r"D:\Мои документы\Проект (2)\b.txt",
        r"\\?\C:\Users\Иван Петров\y.txt",
        r"c:\a\k.txt",
        r"\\?\UNC\сервер\Общая папка\c.txt",
        r"F:\Фото 2026 (лето)\IMG 0001.png",
        r"//nas-01/share/x.txt",
        r"C:\a\a.txt",
        r"D:\z.txt",
        r"\\nas-01\a\b.txt",
    ]);
    // The mark is the beginning of the files, whatever its length: every beginning is kept and read back as such.
    for count in 1..=order.len() {
        let draft = kept(("words in front", &order[..count]), ("the field's own", &order[count..]));
        assert_eq!(draft.files, order, "the files stand in the order that they were given");
        write_chat_draft_in(&state, &keys, &draft).unwrap();
        let back = read_chat_draft_in(&state, &keys).expect("the draft is read");
        assert_eq!(back.files, order, "{count} in front: the files come back in their order");
        assert_eq!(back.front.as_ref().map(|front| front.files.as_slice()), Some(&order[..count]), "{count} in front: and the mark is the beginning of them");
        // A window that opens and closes again writes what it read: the same file again.
        write_chat_draft_in(&state, &keys, &back).unwrap();
        assert_eq!(read_chat_draft_in(&state, &keys), Some(draft), "{count} in front: written again, it is the same draft");
    }
}

#[test]
fn a_draft_that_a_build_without_the_mark_wrote_with_windows_files_reads_as_one_with_none() {
    let state = scratch::fresh("front-paths-older");
    let keys = ["chat-session::front-paths-older".to_string()];
    // The file as that build wrote it: a backslash is two in it and a letter of another alphabet is itself; the files of the draft and of an edit that was open, and no word of a mark.
    let older = r#"{"text":"see these","files":["D:\\Мои документы\\a.txt","\\\\nas-01\\Общие\\b.txt"],"edits":[{"ix":2,"text":"changed","files":["\\\\?\\C:\\x\\c.txt"]}],"open_edit":2}"#;
    fs::create_dir_all(drafts_folder(&state)).unwrap();
    fs::write(draft_path(&state, &keys[0]), [CHAT_DRAFT_HEADER, older.as_bytes()].concat()).unwrap();
    let back = read_chat_draft_in(&state, &keys).expect("an older draft is read");
    assert_eq!(back.front, None, "there is no mark in it");
    assert_eq!(back.files, [r"D:\Мои документы\a.txt", r"\\nas-01\Общие\b.txt"]);
    assert_eq!((back.edits.len(), back.open_edit), (1, Some(2)));
    assert_eq!(back.edits[0].files, [r"\\?\C:\x\c.txt"]);
    // This build writes it again as it was, and names no mark where it has none.
    write_chat_draft_in(&state, &keys, &back).unwrap();
    assert!(!String::from_utf8_lossy(&fs::read(draft_path(&state, &keys[0])).unwrap()).contains("front"), "a draft with no mark does not name one");
    assert_eq!(read_chat_draft_in(&state, &keys), Some(back));
}

#[test]
fn a_mark_that_is_null_or_empty_in_the_file_is_no_mark_that_places_a_file() {
    let state = scratch::fresh("front-paths-odd-marks");
    let keys = ["chat-session::front-paths-odd-marks".to_string()];
    let read = |json: &str| {
        fs::create_dir_all(drafts_folder(&state)).unwrap();
        fs::write(draft_path(&state, &keys[0]), [CHAT_DRAFT_HEADER, json.as_bytes()].concat()).unwrap();
        read_chat_draft_in(&state, &keys).expect("the draft is read")
    };
    assert_eq!(read(r#"{"text":"t","files":["C:\\a.txt"],"front":null}"#).front, None);
    assert_eq!(read(r#"{"text":"t","files":["C:\\a.txt"],"front":{}}"#).front, Some(Front::default()), "a mark of nothing is read as it is, and the reader of it takes it for none");
    let files_alone = read(r#"{"text":"t","files":["C:\\a.txt","\\\\nas-01\\b.txt"],"front":{"files":["C:\\a.txt"]}}"#);
    assert_eq!(files_alone.front, Some(Front { text: String::new(), files: vec![r"C:\a.txt".into()] }));
    assert_eq!(files_alone.files, [r"C:\a.txt", r"\\nas-01\b.txt"]);
}

#[test]
fn a_draft_of_plain_words_with_a_windows_path_in_them_and_line_ends_of_a_pc_is_read_as_it_was_written() {
    let state = scratch::fresh("front-paths-plain");
    let keys = ["chat-session::front-paths-plain".to_string()];
    // An older build wrote a draft with no files as the words themselves, and a Windows path in the words is words.
    let words = "see C:\\Users\\Иван Петров\\a.txt\r\nand \\\\nas-01\\share\\b.txt\r\n";
    fs::create_dir_all(drafts_folder(&state)).unwrap();
    fs::write(draft_path(&state, &keys[0]), words).unwrap();
    let back = read_chat_draft_in(&state, &keys).expect("the draft is read");
    assert_eq!((back.text.as_str(), back.files.is_empty(), back.front), (words, true, None));
}

#[test]
fn another_spelling_of_a_separator_and_of_a_letter_outside_the_first_plane_reads_as_the_same_strings() {
    let state = scratch::fresh("front-paths-spellings");
    let keys = ["chat-session::front-paths-spellings".to_string()];
    let face = '\u{1F600}';
    let wanted = format!(r"C:\Users\Иван\{face} a/b.txt");
    // JSON may write a backslash as `\\` or as `\u005c`, a slash as `\/`, and a letter outside the first plane as itself or as a pair of surrogates: a file that another program wrote, or a person edited, says it so.
    let spelled = r#"{"text":"t","files":["C:\u005cUsers\\Иван\\\ud83d\ude00 a\/b.txt"],"front":{"files":["C:\u005cUsers\\Иван\\\ud83d\ude00 a\/b.txt"]}}"#;
    fs::create_dir_all(drafts_folder(&state)).unwrap();
    fs::write(draft_path(&state, &keys[0]), [CHAT_DRAFT_HEADER, spelled.as_bytes()].concat()).unwrap();
    let back = read_chat_draft_in(&state, &keys).expect("the draft is read");
    assert_eq!(back.files, std::slice::from_ref(&wanted));
    assert_eq!(back.front.map(|front| front.files), Some(vec![wanted]));
}

#[test]
fn names_with_letters_outside_the_first_plane_come_back_whole_and_a_half_of_one_is_no_draft() {
    let state = scratch::fresh("front-paths-planes");
    let keys = ["chat-session::front-paths-planes".to_string(), "chat-pane::7".to_string()];
    // A face, a rare Chinese character and a script letter: four bytes in the file, two units in the names that Windows keeps.
    let (face, rare, script) = ('\u{1F600}', '\u{20000}', '\u{1D4B3}');
    let files = [
        format!(r"C:\Users\Иван\{face} смайлик.txt"),
        format!(r"D:\{rare}\{script} {script}.md"),
        format!(r"\\?\UNC\сервер\{rare}{rare}\{face}.txt"),
    ];
    let draft = kept(("words", &files[..2]), ("more", &files[2..]));
    write_chat_draft_in(&state, &keys[..1], &draft).unwrap();
    assert_eq!(read_chat_draft_in(&state, &keys[..1]), Some(draft.clone()));
    // A name that Windows keeps may be half of a pair, and no string is: the escape of one half is not a draft, and the next key is read instead.
    let half = r#"{"text":"t","files":["C:\\a\\\ud83d.txt"]}"#;
    fs::write(draft_path(&state, &keys[0]), [CHAT_DRAFT_HEADER, half.as_bytes()].concat()).unwrap();
    write_chat_draft_in(&state, &keys[1..], &draft).unwrap();
    assert_eq!(read_chat_draft_in(&state, &keys), Some(draft), "the draft of the second key is what is read");
}

/// A path of a long folder (Windows takes paths of thousands of letters, in the long spelling): a letter pair and a backslash, three hundred times, so that one in three of its letters is a backslash.
fn long_path(n: usize) -> String {
    format!(r"\\?\C:\{}f{n:02}.txt", r"ab\".repeat(300))
}

#[test]
fn a_mark_that_its_backslashes_would_push_over_the_file_is_what_goes_and_the_files_stay_whole_in_their_order() {
    let state = scratch::fresh("front-paths-budget");
    let keys = ["chat-session::front-paths-budget".to_string()];
    // The words that take the most room that a file gives a draft: a control letter is six bytes in JSON, and a text is at most `DRAFT_MAX_BYTES` of them.
    let words = "\u{1}".repeat(DRAFT_MAX_BYTES);
    // What the JSON of a draft may be (`fitted_draft` keeps the header and sixteen bytes back).
    let limit = DRAFT_FILE_MAX_BYTES - CHAT_DRAFT_HEADER.len() - 16;
    // A draft of `count` such files with the first half of them in front, and how many backslashes the mark has.
    let made = |count: usize| {
        let files: Vec<String> = (0..count).map(long_path).collect();
        let behind = files[..count / 2].to_vec();
        let backslashes: usize = behind.iter().map(|file| file.matches('\\').count()).sum();
        (ChatDraft { text: words.clone(), files, front: Some(Front { text: String::new(), files: behind }), ..Default::default() }, backslashes)
    };
    // The most files for which the mark would still fit beside the rest if each backslash of it were one byte: a count of the letters would keep it.
    let fits_if_counted_once = |count: usize| {
        let (draft, backslashes) = made(count);
        json_len(&draft).unwrap() - backslashes <= limit
    };
    let count = (2..200).step_by(2).take_while(|&count| fits_if_counted_once(count)).last().expect("two such files fit");
    let (draft, backslashes) = made(count);
    let bare = ChatDraft { front: None, ..draft.clone() };
    let (whole, alone) = (json_len(&draft).unwrap(), json_len(&bare).unwrap());
    assert!(alone <= limit, "the {count} files alone fit the file");
    assert!(whole > limit && whole - backslashes <= limit, "the mark fits with its backslashes counted once and does not with them counted twice");
    // The mark is the help to the reader and goes first: what is written is the words and every file, in their order, and the reader takes the file.
    let fit = fitted_draft(&draft).unwrap();
    assert_eq!(fit.front, None, "the mark is left out");
    assert_eq!(fit.files, draft.files, "and the files are whole, in their order");
    write_chat_draft_in(&state, &keys, &draft).unwrap();
    let size = fs::metadata(draft_path(&state, &keys[0])).unwrap().len();
    assert!(size <= DRAFT_FILE_MAX_BYTES as u64, "the file is {size} bytes, more than the reader takes");
    let back = read_chat_draft_in(&state, &keys).expect("the draft is read: the file is not one that the reader skips");
    assert_eq!((back.front, back.files.clone()), (None, draft.files.clone()));
    assert!(back.text == words, "{} of {} bytes of words came back", back.text.len(), words.len());
}
