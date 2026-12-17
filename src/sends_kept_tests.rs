//! The file that keeps the messages that may be lost with a window that ends (`sends_kept`): what is written is read back whole under every key of the Thread, a file that cannot be read is set
//! aside and never takes the place of a good one, and the records of two Threads are never mixed.

use super::*;
use crate::scrollsave::SavedChip;

fn state(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-sends-kept-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn keys(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| name.to_string()).collect()
}

fn who() -> Who {
    Who { host: String::new(), project: "/work/app".into(), agent: "claude".into(), account: "work".into(), session: Some("s1".into()) }
}

fn kept(id: &str, words: &str) -> Kept {
    Kept {
        id: id.into(),
        origin: Origin::Typed,
        standing: Standing::Unknown,
        words: words.into(),
        chips: Vec::new(),
        files: Vec::new(),
        rows_before: 4,
        at: 1_800_000_000,
        who: who(),
        again: 0,
    }
}

#[test]
fn what_is_written_is_read_back_whole_under_each_key_of_the_thread() {
    let dir = state("roundtrip");
    let mut record = kept("a-1", "fix the build and tell me why it broke");
    record.origin = Origin::Spoken;
    record.standing = Standing::NotSent;
    record.again = 1;
    record.files = vec![KeptFile { path: "/work/app/log.txt".into(), size: 42, modified: 1_799_999_000 }];
    record.chips = vec![SavedChip { start: 4, end: 9, id: "file".into(), label: "build".into() }];
    let both = keys(&["chat-session::s1", "chat-pane::7"]);
    write_in(&dir, &both, std::slice::from_ref(&record)).unwrap();
    for key in &both {
        assert_eq!(read_in(&dir, std::slice::from_ref(key)), vec![record.clone()], "{key}");
    }
    assert!(path(&dir, &both[0]).exists() && path(&dir, &both[0]) != path(&dir, &both[1]));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn the_first_key_that_has_records_is_the_one_that_is_read() {
    let dir = state("first");
    write_in(&dir, &keys(&["chat-pane::7"]), &[kept("pane", "from the pane")]).unwrap();
    write_in(&dir, &keys(&["chat-session::s1"]), &[kept("session", "from the session")]).unwrap();
    let ids = |order: &[&str]| read_in(&dir, &keys(order)).into_iter().map(|record| record.id).collect::<Vec<_>>();
    assert_eq!(ids(&["chat-session::s1", "chat-pane::7"]), ["session"]);
    assert_eq!(ids(&["chat-pane::7", "chat-session::s1"]), ["pane"]);
    assert_eq!(ids(&["chat-pane::8", "chat-pane::7"]), ["pane"], "a key with no file is passed over");
    assert!(ids(&["chat-pane::8", ""]).is_empty());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn writing_nothing_lets_the_files_of_every_key_go() {
    let dir = state("clear");
    let both = keys(&["chat-session::s1", "chat-pane::7"]);
    write_in(&dir, &both, &[kept("x", "words")]).unwrap();
    assert!(!read_in(&dir, &both).is_empty());
    write_in(&dir, &both, &[]).unwrap();
    assert!(read_in(&dir, &both).is_empty());
    assert!(!path(&dir, &both[0]).exists() && !path(&dir, &both[1]).exists());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_file_that_cannot_be_read_is_set_aside_and_is_read_as_none_and_the_next_write_takes_its_place() {
    let dir = state("bad");
    let key = keys(&["chat-session::s1"]);
    fs::create_dir_all(folder(&dir)).unwrap();
    let target = path(&dir, &key[0]);
    fs::write(&target, b"{\"v\":1,\"kept\":[{\"id\":\"cut off in the middle").unwrap();
    assert!(read_in(&dir, &key).is_empty(), "nothing is made of a half file");
    let aside: Vec<_> = fs::read_dir(folder(&dir)).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).filter(|name| name.contains(".bad")).collect();
    assert_eq!(aside.len(), 1, "what could not be read is kept for the person: {aside:?}");
    write_in(&dir, &key, &[kept("fresh", "new words")]).unwrap();
    assert_eq!(read_in(&dir, &key)[0].id, "fresh");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn only_the_newest_records_are_kept_and_the_words_of_the_last_are_never_cut() {
    let dir = state("bound");
    let key = keys(&["chat-session::s1"]);
    let many: Vec<Kept> = (0..MOST_RECORDS + 5).map(|n| kept(&format!("id-{n}"), &format!("words {n}"))).collect();
    write_in(&dir, &key, &many).unwrap();
    let back = read_in(&dir, &key);
    assert_eq!(back.len(), MOST_RECORDS);
    assert_eq!(back.first().map(|record| record.id.as_str()), Some("id-5"), "the oldest went");
    assert_eq!(back.last().map(|record| record.id.as_str()), Some("id-36"));
    // Words that fill the file twice over: the older records go before the newest loses a letter.
    let big = "x".repeat(MOST_BYTES / 2 + 10);
    write_in(&dir, &key, &[kept("old", "small"), kept("middle", &big), kept("newest", &big)]).unwrap();
    let back = read_in(&dir, &key);
    assert_eq!(back.iter().map(|record| record.id.as_str()).collect::<Vec<_>>(), ["newest"]);
    assert_eq!(back[0].words.len(), big.len(), "the words that are left are whole");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn no_character_of_a_key_reaches_the_file_system() {
    let dir = state("names");
    let nasty = "chat-session:../../etc:ssh/host:\u{1f600}\n";
    let file = path(&dir, nasty);
    assert_eq!(file.parent(), Some(folder(&dir).as_path()));
    let name = file.file_name().unwrap().to_string_lossy().into_owned();
    assert!(name.ends_with(".sends.json") && name[..16].bytes().all(|byte| byte.is_ascii_hexdigit()), "{name}");
    assert_eq!(path(&dir, nasty), file, "one key, one file");
    assert_ne!(path(&dir, "chat-pane::1"), path(&dir, "chat-pane::2"));
    let _ = fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn the_file_is_the_persons_alone() {
    use std::os::unix::fs::PermissionsExt;
    let dir = state("mode");
    let key = keys(&["chat-session::s1"]);
    write_in(&dir, &key, &[kept("x", "private words")]).unwrap();
    assert_eq!(fs::metadata(path(&dir, &key[0])).unwrap().permissions().mode() & 0o777, 0o600);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_file_that_nobody_has_touched_for_a_month_goes_when_a_new_one_is_made() {
    let dir = state("sweep");
    write_in(&dir, &keys(&["chat-session::old"]), &[kept("old", "forgotten")]).unwrap();
    let old = path(&dir, "chat-session::old");
    let long_ago = std::time::SystemTime::now() - crate::scrollsave::MAX_AGE - std::time::Duration::from_secs(3600);
    fs::File::options().write(true).open(&old).unwrap().set_modified(long_ago).unwrap();
    write_in(&dir, &keys(&["chat-session::young"]), &[kept("young", "recent")]).unwrap();
    assert!(!old.exists(), "the old one went");
    assert_eq!(read_in(&dir, &keys(&["chat-session::young"]))[0].id, "young");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn what_a_windows_thread_kept_is_read_back_whole_with_its_backslashes_its_letters_and_its_spaces() {
    let dir = state("windows-roundtrip");
    // Paths as a Windows laptop writes them. They are text in a record and no file is made or asked of them, so a system that is not Windows reads and keeps them the same way.
    let folder = r"C:\Users\Анна Петрова\проект №1";
    let mut record = kept("w-1", "посмотри на это (копия)");
    record.who = Who { host: "рабочий ноутбук".into(), project: folder.into(), agent: "codex".into(), account: "личный".into(), session: Some("019b-ж".into()) };
    record.files = vec![
        KeptFile { path: format!(r"{folder}\снимок экрана 2026-12-17 в 07.30.png"), size: 4096, modified: 1_799_999_000 },
        KeptFile { path: r"\\?\C:\Users\Анна Петрова\заметки.md".into(), size: 0, modified: 0 },
        KeptFile { path: r"\\server\share\отчёт.pdf".into(), size: 7, modified: 8 },
    ];
    let both = keys(&["chat-session:рабочий ноутбук:019b-ж", "chat-pane:рабочий ноутбук:7"]);
    write_in(&dir, &both, std::slice::from_ref(&record)).unwrap();
    for key in &both {
        assert_eq!(read_in(&dir, std::slice::from_ref(key)), vec![record.clone()], "{key}");
        let name = path(&dir, key).file_name().unwrap().to_string_lossy().into_owned();
        assert!(name.is_ascii() && !name.contains([':', '\\', '/', '?', '*', '"', '<', '>', '|']), "the name of the file is no part of the key and has no character that Windows refuses in one: {name}");
    }
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_pane_that_takes_the_place_of_another_finds_what_was_said_in_its_conversation_and_not_what_was_said_in_another() {
    let dir = state("pane-replaced");
    let said = kept("r-1", "said in the pane before");
    write_in(&dir, &keys(&["chat-session::s1", "chat-pane::3"]), std::slice::from_ref(&said)).unwrap();
    // The pane that takes its place has a number of its own and asks for the conversation first: it finds the record, and the Thread that it is is the one that the record was said in.
    let found = read_in(&dir, &keys(&["chat-session::s1", "chat-pane::9"]));
    assert_eq!(found, vec![said.clone()]);
    assert_eq!(found[0].who.moved_to(&who()), None, "the same Thread, so the card is offered there");
    // A pane that has the number of the one before and another conversation finds the record by the number, and is another Thread: the card is not offered there.
    let by_number = read_in(&dir, &keys(&["chat-session::s2", "chat-pane::3"]));
    assert_eq!(by_number, vec![said]);
    let other = Who { session: Some("s2".into()), ..who() };
    assert_eq!(by_number[0].who.moved_to(&other), Some(crate::send_policy::Moved::Conversation), "another conversation: not offered");
    // Another number and another conversation find nothing.
    assert!(read_in(&dir, &keys(&["chat-session::s2", "chat-pane::9"])).is_empty());
    let _ = fs::remove_dir_all(&dir);
}
