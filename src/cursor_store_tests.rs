//! The bridge between Cursor Agent's two stores (`cursor_store`): the md5 that names a folder's chats, which side a session goes to, which
//! side wins, and what a hostile folder, id or target does. Every place is made by the test in a folder of its own; nothing here runs an
//! agent or looks at the person's own `~/.cursor`.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use serde_json::{Value, json};

use crate::cursor_store::*;
use crate::testkit::scratch::fresh;

const ID: &str = "d55f0a3e-7c1b-4f1e-9d52-0a1b2c3d4e5f";
const STORE_NAMES: [&str; 3] = ["store.db", "store.db-wal", "store.db-shm"];

/// A base for Cursor's files and a folder to run in, both in the test's own place. The folder is given by its real path, which is what the
/// screen hashes (a temporary folder on a Mac is under a link).
struct Place {
    base: PathBuf,
    folder: PathBuf,
}

fn place(name: &str) -> Place {
    let root = fresh(name);
    let folder = root.join("project");
    fs::create_dir_all(&folder).unwrap();
    Place { base: root.join(".cursor"), folder: crate::os_fs::canonical(&folder).unwrap() }
}

fn ago(seconds: u64) -> SystemTime {
    SystemTime::now() - Duration::from_secs(seconds)
}

fn stamp(path: &Path, time: SystemTime) {
    crate::os_fs::set_modified(path, time).unwrap();
}

/// The three files of a store, each saying `tag` so that a test can tell whose they are, last written at `written`.
fn write_store(dir: &Path, tag: &str, written: SystemTime) {
    fs::create_dir_all(dir).unwrap();
    for (name, body) in [("store.db", format!("SQLite format 3 {tag}")), ("store.db-wal", format!("{tag} wal frames")), ("store.db-shm", format!("{tag} shm"))] {
        let file = dir.join(name);
        fs::write(&file, body).unwrap();
        stamp(&file, written);
    }
}

/// A Thread's session as Cursor's ACP agent files it.
fn write_thread(base: &Path, folder: &Path, title: Option<&str>, tag: &str, written: SystemTime) -> PathBuf {
    let dir = thread_dir(base, ID);
    write_store(&dir, tag, written);
    let mut meta = json!({ "schemaVersion": 1, "cwd": folder.to_string_lossy() });
    if let Some(title) = title {
        meta["title"] = json!(title);
    }
    fs::write(dir.join("meta.json"), meta.to_string()).unwrap();
    dir
}

/// A chat as the agent's own screen files it.
fn write_chat(base: &Path, folder: &Path, has: bool, tag: &str, written: SystemTime) -> PathBuf {
    let dir = chat_dir(base, &chat_hash(base, folder), ID);
    write_store(&dir, tag, written);
    let meta = json!({ "schemaVersion": 1, "createdAtMs": 1000, "hasConversation": has, "updatedAtMs": 2000, "cwd": folder.to_string_lossy() });
    fs::write(dir.join("meta.json"), meta.to_string()).unwrap();
    dir
}

fn chat_of(place: &Place) -> PathBuf {
    chat_dir(&place.base, &chat_hash(&place.base, &place.folder), ID)
}

fn read(dir: &Path, name: &str) -> String {
    fs::read_to_string(dir.join(name)).unwrap()
}

fn meta(dir: &Path) -> Value {
    serde_json::from_str(&read(dir, "meta.json")).unwrap()
}

fn mtime(path: &Path) -> SystemTime {
    fs::metadata(path).unwrap().modified().unwrap()
}

fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

fn refusal(outcome: Outcome) -> String {
    match outcome {
        Outcome::Refused(words) => words,
        other => panic!("not refused: {other:?}"),
    }
}

#[test]
fn md5_is_rfc_1321s_and_the_systems_at_every_length_around_a_block() {
    for (text, digest) in [
        ("", "d41d8cd98f00b204e9800998ecf8427e"),
        ("a", "0cc175b9c0f1b6a831c399e269772661"),
        ("abc", "900150983cd24fb0d6963f7d28e17f72"),
        ("message digest", "f96b697d7cb7938d525a2f31aaf161d0"),
        ("abcdefghijklmnopqrstuvwxyz", "c3fcd3d76192e4007dfb496cca67e13b"),
        ("ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789", "d174ab98d277d9f5a5611c2c9f419d9f"),
        ("12345678901234567890123456789012345678901234567890123456789012345678901234567890", "57edf4a22be3c955ac49da2e2107b67a"),
    ] {
        assert_eq!(md5_hex(text.as_bytes()), digest, "{text}");
    }
    // The padding is where a hand-written hash goes wrong: the lengths that end a block, begin the next and cross it.
    for (len, digest) in [
        (55, "ef1772b6dff9a122358552954ad0df65"),
        (56, "3b0c8ac703f828b04c6c197006d17218"),
        (57, "652b906d60af96844ebd21b674f35e93"),
        (63, "b06521f39153d618550606be297466d5"),
        (64, "014842d480b571495a4a0363793f7367"),
        (65, "c743a45e0d2e6a95cb859adae0248435"),
        (119, "8a7bd0732ed6a28ce75f6dabc90e1613"),
        (120, "5f61c0ccad4cac44c75ff505e1f1e537"),
        (121, "f6acfca2d47c87f2b14ca038234d3614"),
        (128, "e510683b3f5ffe4093d021808bc6ff70"),
        (1000, "cabe45dcc9ae5b66ba86600cca6b8ba8"),
    ] {
        assert_eq!(md5_hex(&vec![b'a'; len]), digest, "{len} letters");
    }
    assert_eq!(md5_hex(&vec![b'a'; 1_000_000]), "7707d6ae4e027c70eea2a935c2296f21");
}

// The name is the md5 of the text of a path as a Mac writes it, and the value is what Cursor wrote there. What Cursor writes for a folder of
// Windows was looked for on a PC where its agent has run (b3098): the name of a folder of its chats there is the md5 of the plain spelling of the folder
// it ran in, and `the_screens_name_for_a_folder_of_windows_is_the_md5_of_its_plain_spelling` holds the code to that (it was not known when this was written).
#[cfg(unix)]
#[test]
fn the_screens_name_for_the_home_folder_is_the_one_cursor_wrote() {
    // What `ls ~/.cursor/chats` showed on the machine where the real agent was looked at was the md5 of the home folder's text; this is that rule for the home of `ann`.
    assert_eq!(md5_hex(b"/Users/ann"), "7ee0da7f31d6d32b5370c99232496510");
    let nowhere = fresh("hash-vector");
    assert_eq!(chat_hash(&nowhere, Path::new("/Users/ann")), "7ee0da7f31d6d32b5370c99232496510");
}

#[test]
fn a_folders_chats_are_filed_under_the_md5_of_its_real_path_and_a_link_to_it_is_the_same_folder() {
    let place = place("hash-real");
    let real = place.folder.to_string_lossy().into_owned();
    let expected = md5_hex(real.as_bytes());
    assert_eq!(chat_hash(&place.base, &place.folder), expected);
    let link = place.folder.parent().unwrap().join("by-link");
    crate::os_fs::link_folder(&place.folder, &link).unwrap();
    assert_eq!(chat_hash(&place.base, &link), expected, "the screen runs where getcwd says, which is the real folder");
}

// What Cursor Agent hashes on Windows was measured (b3098), on the PC where its agent runs: of nine spellings of the folder that a run of it worked in (the plain one the system gives, `C:\Users\me\app`, with a
// capital drive letter and backslashes and nothing at its end; a small drive letter; slashes; both; a separator at the end of three of those; the `\\?\` form; the whole path in capitals) the plain one is the only
// one whose md5 is the name of a folder of its chats, and none of the other eight is. The code gives that name for the folder in any of the spellings, and for a folder that is not there it hashes the spelling
// that it was given, as it stands.
#[cfg(windows)]
#[test]
fn the_screens_name_for_a_folder_of_windows_is_the_md5_of_its_plain_spelling() {
    let place = place("hash-windows");
    let plain = place.folder.to_string_lossy().into_owned();
    let expected = md5_hex(plain.as_bytes());
    assert!(!plain.starts_with(r"\\?\") && !plain.contains('/') && !plain.ends_with('\\'), "a real folder is given in its plain spelling: {plain}");
    assert!(plain.as_bytes()[0].is_ascii_uppercase() && plain[1..].starts_with(r":\"), "with the drive letter as the system gives it, a capital: {plain}");
    assert_eq!(chat_hash(&place.base, &place.folder), expected);
    // The same folder in the other spellings has the one name.
    let drive = plain[..1].to_ascii_lowercase();
    let small_with_slashes = format!("{drive}{}", plain[1..].replace('\\', "/"));
    let spellings = [
        format!("{drive}{}", &plain[1..]),
        small_with_slashes.clone(),
        format!("{plain}\\"),
        format!("{small_with_slashes}/"),
        format!(r"\\?\{plain}"),
    ];
    for spelling in &spellings {
        assert_eq!(chat_hash(&place.base, Path::new(spelling)), expected, "{spelling}");
    }
    // A folder that is not there is hashed as it was given: nothing is made lower case, no slash is turned and no end is cut.
    let nowhere = fresh("hash-windows-nowhere");
    for given in [r"C:\Users\me\app", r"C:\Users\me\My App (2)"] {
        assert_eq!(chat_hash(&nowhere, Path::new(given)), md5_hex(given.as_bytes()), "{given}");
    }
}

#[test]
fn a_folder_with_spaces_and_accents_is_bridged_under_its_real_path() {
    let root = fresh("hash-unicode");
    let folder = root.join("мой проект \u{65e5}\u{672c} (2) 'q'");
    fs::create_dir_all(&folder).unwrap();
    let folder = crate::os_fs::canonical(&folder).unwrap();
    let base = root.join(".cursor");
    write_thread(&base, &folder, Some("Тред"), "thread", ago(100));
    assert_eq!(to_screen(&base, &folder, ID), Outcome::Copied);
    let chat = chat_dir(&base, &md5_hex(folder.to_string_lossy().as_bytes()), ID);
    assert_eq!(read(&chat, "store.db"), "SQLite format 3 thread");
    assert_eq!(meta(&chat)["cwd"], json!(folder.to_string_lossy()));
}

#[test]
fn the_folder_that_cursor_made_for_a_folder_is_used_before_a_name_that_is_worked_out() {
    let place = place("hash-known");
    // Cursor's own name for it, which is not what the rule gives: whatever Cursor made is where its screen looks.
    let theirs = "0123456789abcdef0123456789abcdef";
    let decoy = "fedcba9876543210fedcba9876543210";
    for (name, cwd) in [(decoy, "/somewhere/else"), (theirs, place.folder.to_str().unwrap())] {
        let dir = place.base.join("chats").join(name).join("an-older-chat");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("meta.json"), json!({ "schemaVersion": 1, "hasConversation": true, "cwd": cwd }).to_string()).unwrap();
    }
    assert_eq!(chat_hash(&place.base, &place.folder), theirs);
    // A trailing slash is the same folder to it.
    let slashed = PathBuf::from(format!("{}/", place.folder.display()));
    assert_eq!(chat_hash(&place.base, &slashed), theirs);
    write_thread(&place.base, &place.folder, Some("T"), "thread", ago(100));
    assert_eq!(to_screen(&place.base, &place.folder, ID), Outcome::Copied);
    assert_eq!(read(&place.base.join("chats").join(theirs).join(ID), "store.db"), "SQLite format 3 thread");
    assert!(!place.base.join("chats").join(md5_hex(place.folder.to_str().unwrap().as_bytes())).exists());
}

#[test]
fn a_thread_goes_to_the_screen_under_the_same_id_with_the_files_and_the_times_of_the_thread() {
    let place = place("to-screen");
    let thread = write_thread(&place.base, &place.folder, Some("Code Word Remembered"), "thread", ago(100));
    assert_eq!(to_screen(&place.base, &place.folder, ID), Outcome::Copied);
    let chat = chat_of(&place);
    for name in STORE_NAMES {
        assert_eq!(read(&chat, name), read(&thread, name), "{name}");
        assert_eq!(mtime(&chat.join(name)), mtime(&thread.join(name)), "{name}'s time is the thread's");
    }
    let said = meta(&chat);
    assert_eq!(said["schemaVersion"], json!(1));
    assert_eq!(said["hasConversation"], json!(true));
    assert_eq!(said["cwd"], json!(place.folder.to_string_lossy()));
    assert!(said["createdAtMs"].is_u64() && said["updatedAtMs"].is_u64(), "{said}");
    let at = mtime(&thread.join("store.db")).duration_since(SystemTime::UNIX_EPOCH).unwrap().as_millis() as u64;
    assert_eq!(said["updatedAtMs"].as_u64(), Some(at), "the chat was last written when the thread was");
    assert_eq!(names(&chat), ["meta.json", "store.db", "store.db-shm", "store.db-wal"]);
    assert_eq!(names(chat.parent().unwrap()), [ID], "nothing of the copy is left beside it");
    assert_eq!(read(&thread, "store.db"), "SQLite format 3 thread", "the thread's own files are not touched");
}

#[test]
fn a_chat_goes_to_the_thread_under_the_same_id_in_the_shape_the_thread_reads() {
    let place = place("to-thread");
    let chat = write_chat(&place.base, &place.folder, true, "chat", ago(100));
    assert_eq!(to_thread(&place.base, &place.folder, ID), Outcome::Copied);
    let thread = thread_dir(&place.base, ID);
    for name in STORE_NAMES {
        assert_eq!(read(&thread, name), read(&chat, name), "{name}");
        assert_eq!(mtime(&thread.join(name)), mtime(&chat.join(name)), "{name}");
    }
    let said = meta(&thread);
    assert_eq!(said["schemaVersion"], json!(1));
    assert_eq!(said["cwd"], json!(place.folder.to_string_lossy()));
    assert_eq!(said["title"], json!("Cursor Agent"), "a chat of the screen has no title, and the agent is named");
    assert!(said.get("hasConversation").is_none(), "the thread's meta has the thread's keys");
    assert_eq!(names(&thread), ["meta.json", "store.db", "store.db-shm", "store.db-wal"]);
    assert_eq!(names(thread.parent().unwrap()), [ID]);
}

#[test]
fn the_title_of_a_thread_stays_when_its_session_goes_out_and_comes_back() {
    let place = place("title");
    write_thread(&place.base, &place.folder, Some("Code Word Remembered"), "thread", ago(100));
    assert_eq!(to_screen(&place.base, &place.folder, ID), Outcome::Copied);
    // The person went on in the screen, so the chat is the newer.
    let chat = chat_of(&place);
    for name in STORE_NAMES {
        fs::write(chat.join(name), format!("screen went on {name}")).unwrap();
        stamp(&chat.join(name), ago(10));
    }
    assert_eq!(to_thread(&place.base, &place.folder, ID), Outcome::Copied);
    let thread = thread_dir(&place.base, ID);
    assert_eq!(read(&thread, "store.db"), "screen went on store.db");
    assert_eq!(meta(&thread)["title"], json!("Code Word Remembered"), "the screen's chat has no title; the thread's own is kept");
}

#[test]
fn a_second_call_with_nothing_changed_copies_nothing() {
    let place = place("twice");
    write_thread(&place.base, &place.folder, Some("T"), "thread", ago(100));
    assert_eq!(to_screen(&place.base, &place.folder, ID), Outcome::Copied);
    let chat = chat_of(&place);
    // A mark in the copy that a second copy would take away.
    let kept = mtime(&chat.join("store.db"));
    fs::write(chat.join("store.db"), "mark").unwrap();
    stamp(&chat.join("store.db"), kept);
    assert_eq!(to_screen(&place.base, &place.folder, ID), Outcome::AlreadyThere);
    assert_eq!(to_thread(&place.base, &place.folder, ID), Outcome::AlreadyThere, "the two say the same, so neither is the newer");
    assert_eq!(read(&chat, "store.db"), "mark");
}

#[test]
fn the_side_that_was_written_last_wins_either_way() {
    let place = place("newer");
    let thread = write_thread(&place.base, &place.folder, Some("T"), "thread", ago(100));
    let chat = write_chat(&place.base, &place.folder, true, "chat", ago(50));
    assert_eq!(to_screen(&place.base, &place.folder, ID), Outcome::AlreadyThere, "the chat is the newer");
    assert_eq!(read(&chat, "store.db"), "SQLite format 3 chat");
    assert_eq!(to_thread(&place.base, &place.folder, ID), Outcome::Copied);
    assert_eq!(read(&thread, "store.db"), "SQLite format 3 chat");
    // The thread is written to again, after.
    write_store(&thread, "thread again", ago(10));
    assert_eq!(to_thread(&place.base, &place.folder, ID), Outcome::AlreadyThere, "the thread is the newer");
    assert_eq!(to_screen(&place.base, &place.folder, ID), Outcome::Copied);
    assert_eq!(read(&chat, "store.db"), "SQLite format 3 thread again");
    assert_eq!(meta(&chat)["createdAtMs"], json!(1000), "what the chat already said of itself is kept");
}

#[test]
fn a_chat_that_holds_no_conversation_is_replaced_even_when_it_is_the_newer() {
    let place = place("empty-chat");
    write_thread(&place.base, &place.folder, Some("T"), "thread", ago(100));
    let chat = write_chat(&place.base, &place.folder, false, "empty", ago(5));
    assert_eq!(to_screen(&place.base, &place.folder, ID), Outcome::Copied);
    assert_eq!(read(&chat, "store.db"), "SQLite format 3 thread");
    assert_eq!(meta(&chat)["hasConversation"], json!(true));
}

#[test]
fn a_side_that_holds_a_conversation_is_never_replaced_by_one_that_holds_less() {
    let place = place("holds-less");
    let thread = write_thread(&place.base, &place.folder, Some("T"), "thread", ago(100));
    // The screen was opened on the id while the thread was away, and made an empty chat under it, the newer.
    let chat = write_chat(&place.base, &place.folder, false, "empty", ago(5));
    assert_eq!(to_thread(&place.base, &place.folder, ID), Outcome::AlreadyThere);
    assert_eq!(read(&thread, "store.db"), "SQLite format 3 thread");
    assert_eq!(read(&chat, "store.db"), "SQLite format 3 empty");
    // No chat at all is the same.
    fs::remove_dir_all(&chat).unwrap();
    assert_eq!(to_thread(&place.base, &place.folder, ID), Outcome::AlreadyThere);
    assert_eq!(read(&thread, "store.db"), "SQLite format 3 thread");
}

#[test]
fn where_neither_side_holds_a_conversation_there_is_nothing_to_copy_and_nothing_is_made() {
    let place = place("nothing");
    assert_eq!(to_screen(&place.base, &place.folder, ID), Outcome::NothingToCopy);
    assert_eq!(to_thread(&place.base, &place.folder, ID), Outcome::NothingToCopy);
    assert!(!place.base.exists(), "a source that is not there makes no folder");
    write_chat(&place.base, &place.folder, false, "empty", ago(100));
    assert_eq!(to_thread(&place.base, &place.folder, ID), Outcome::NothingToCopy);
    assert!(!thread_dir(&place.base, ID).exists());
}

#[test]
fn an_id_that_is_a_path_or_not_an_id_is_refused_whole_and_nothing_is_touched() {
    let place = place("ids");
    write_thread(&place.base, &place.folder, Some("T"), "thread", ago(100));
    let outside = place.base.parent().unwrap().to_path_buf();
    for id in ["../x", "a/b", "..", ".", "", "-rf", "a b", "x\0y", "/etc/passwd", "id\n"] {
        for outcome in [to_screen(&place.base, &place.folder, id), to_thread(&place.base, &place.folder, id)] {
            let words = refusal(outcome);
            assert!(words.contains("id") && !words.contains("os error"), "{id:?}: {words}");
        }
    }
    assert!(!place.base.join("chats").exists(), "no chat was made");
    assert_eq!(names(&outside), [".cursor", "project"], "nothing went up out of the base");
}

#[test]
fn a_folder_reached_through_a_link_is_bridged_under_the_real_one() {
    let place = place("link");
    write_thread(&place.base, &place.folder, Some("T"), "thread", ago(100));
    let link = place.folder.parent().unwrap().join("by-link");
    crate::os_fs::link_folder(&place.folder, &link).unwrap();
    assert_eq!(to_screen(&place.base, &link, ID), Outcome::Copied);
    assert_eq!(to_screen(&place.base, &place.folder, ID), Outcome::AlreadyThere, "the real folder is where it went");
    assert_eq!(names(&place.base.join("chats")), [md5_hex(place.folder.to_str().unwrap().as_bytes())]);
}

#[cfg(unix)]
#[test]
fn a_target_that_cannot_be_written_to_is_refused_in_plain_words_and_left_as_it_was() {
    #[cfg(unix)]
    use std::os::unix::fs::PermissionsExt;
    let place = place("read-only");
    write_thread(&place.base, &place.folder, Some("T"), "thread", ago(100));
    let hashed = place.base.join("chats").join(chat_hash(&place.base, &place.folder));
    fs::create_dir_all(&hashed).unwrap();
    fs::set_permissions(&hashed, fs::Permissions::from_mode(0o555)).unwrap();
    // A person who may write anywhere (root) cannot be refused, and the test has nothing to say.
    let probe = hashed.join("probe");
    let may = fs::create_dir(&probe).is_ok();
    let outcome = to_screen(&place.base, &place.folder, ID);
    fs::set_permissions(&hashed, fs::Permissions::from_mode(0o755)).unwrap();
    if may {
        return;
    }
    let words = refusal(outcome);
    assert!(words.contains("permission was denied"), "{words}");
    // The line is said in the window's words, as every line of a switch is (`voice.md`): the agent's screen and the earlier messages of the Thread, no session.
    assert!(words.contains("Cursor Agent's screen") && !words.contains("os error") && !words.contains("Invalid params"), "{words}");
    assert!(names(&hashed).is_empty(), "nothing was left in it: {:?}", names(&hashed));
}

#[test]
fn a_half_copied_target_and_what_a_crash_left_beside_it_are_made_whole() {
    let place = place("crash");
    write_thread(&place.base, &place.folder, Some("T"), "thread", ago(100));
    // A chat that a crash cut short: a store of two bytes, no meta, no log, and the newer by the clock.
    let chat = chat_of(&place);
    fs::create_dir_all(&chat).unwrap();
    fs::write(chat.join("store.db"), "ab").unwrap();
    // And the folders a copy leaves when it is killed: they are old, so they are no copy that is running.
    let parent = chat.parent().unwrap();
    for name in [format!(".{ID}.cursio-new-1-1"), format!(".{ID}.cursio-old-1-2")] {
        let left = parent.join(name);
        fs::create_dir_all(&left).unwrap();
        fs::write(left.join("store.db"), "junk").unwrap();
        stamp(&left, ago(3600));
    }
    // A copy that is running now in another window is not taken from.
    let live = parent.join(format!(".{ID}.cursio-new-2-1"));
    fs::create_dir_all(&live).unwrap();
    assert_eq!(to_screen(&place.base, &place.folder, ID), Outcome::Copied);
    assert_eq!(read(&chat, "store.db"), "SQLite format 3 thread");
    assert_eq!(meta(&chat)["hasConversation"], json!(true));
    assert_eq!(names(parent), [format!(".{ID}.cursio-new-2-1"), ID.to_string()], "only the one that may be running is left");
}

#[test]
fn a_chat_that_a_crash_set_aside_between_the_two_renames_comes_back() {
    let place = place("set-aside");
    let chat = write_chat(&place.base, &place.folder, true, "chat", ago(100));
    let parent = chat.parent().unwrap().to_path_buf();
    let aside = parent.join(format!(".{ID}.cursio-old-7-7"));
    fs::rename(&chat, &aside).unwrap();
    stamp(&aside, ago(3600));
    // The thread has nothing, and the chat is the whole of the conversation: it is back, and is what the thread is given.
    assert_eq!(to_thread(&place.base, &place.folder, ID), Outcome::Copied);
    assert_eq!(read(&chat, "store.db"), "SQLite format 3 chat");
    assert_eq!(read(&thread_dir(&place.base, ID), "store.db"), "SQLite format 3 chat");
    assert_eq!(names(&parent), [ID]);
}

#[test]
fn a_target_that_is_a_link_is_left_alone_and_said_so() {
    let place = place("target-link");
    write_thread(&place.base, &place.folder, Some("T"), "thread", ago(100));
    let chat = chat_of(&place);
    let elsewhere = place.base.parent().unwrap().join("elsewhere");
    fs::create_dir_all(&elsewhere).unwrap();
    fs::create_dir_all(chat.parent().unwrap()).unwrap();
    crate::os_fs::link_folder(&elsewhere, &chat).unwrap();
    let words = refusal(to_screen(&place.base, &place.folder, ID));
    assert!(words.contains("link"), "{words}");
    assert!(fs::symlink_metadata(&chat).unwrap().file_type().is_symlink());
    assert!(names(&elsewhere).is_empty());
}

#[test]
fn a_source_that_is_still_being_written_to_is_not_copied_until_it_stops() {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    let place = place("busy");
    let thread = write_thread(&place.base, &place.folder, Some("T"), "thread", ago(100));
    let stop = Arc::new(AtomicBool::new(false));
    let writer = {
        let (stop, wal) = (stop.clone(), thread.join("store.db-wal"));
        std::thread::spawn(move || {
            let mut n = 0;
            while !stop.load(Ordering::Relaxed) {
                n += 1;
                let _ = fs::write(&wal, format!("busy wal frames {n}"));
                std::thread::sleep(Duration::from_millis(5));
            }
        })
    };
    let words = refusal(to_screen(&place.base, &place.folder, ID));
    stop.store(true, Ordering::Relaxed);
    writer.join().unwrap();
    assert!(words.contains("still writing"), "{words}");
    assert!(!chat_of(&place).exists(), "nothing of a torn copy was put in place");
    assert!(!place.base.join("chats").exists(), "and no folder was made for it");
    assert_eq!(to_screen(&place.base, &place.folder, ID), Outcome::Copied, "once it has stopped");
}

#[test]
fn a_thread_and_a_screen_that_keep_their_files_in_two_bases_are_bridged_between_them() {
    let place = place("two-bases");
    let account = place.base.parent().unwrap().join("account-profile");
    let bases = Bases { thread: account.clone(), screen: place.base.clone() };
    write_thread(&account, &place.folder, Some("T"), "thread", ago(100));
    assert_eq!(carry(Way::ToScreen, &bases, &place.folder, ID), Outcome::Copied);
    let chat = chat_of(&place);
    assert_eq!(read(&chat, "store.db"), "SQLite format 3 thread");
    assert!(!account.join("chats").exists() && !place.base.join("acp-sessions").exists(), "each side stays in its own base");
    write_store(&chat, "screen", ago(10));
    assert_eq!(carry(Way::ToThread, &bases, &place.folder, ID), Outcome::Copied);
    assert_eq!(read(&thread_dir(&account, ID), "store.db"), "SQLite format 3 screen");
}

#[cfg(unix)]
#[test]
fn what_a_copy_makes_is_the_persons_alone_to_read_and_a_store_that_was_read_only_is_copied_all_the_same() {
    #[cfg(unix)]
    use std::os::unix::fs::PermissionsExt;
    let place = place("private");
    let thread = write_thread(&place.base, &place.folder, Some("T"), "thread", ago(100));
    fs::set_permissions(thread.join("store.db"), fs::Permissions::from_mode(0o444)).unwrap();
    assert_eq!(to_screen(&place.base, &place.folder, ID), Outcome::Copied);
    let chat = chat_of(&place);
    assert_eq!(fs::metadata(&chat).unwrap().permissions().mode() & 0o777, 0o700);
    assert_eq!(fs::metadata(chat.join("meta.json")).unwrap().permissions().mode() & 0o777, 0o600);
    assert_eq!(read(&chat, "store.db"), "SQLite format 3 thread");
}

// What a Windows has in the place of the rights of a Unix: a file is read-only by a mark of its own, and a folder is held by a program that has a file in it open.
#[cfg(windows)]
#[test]
fn a_store_that_was_read_only_is_copied_all_the_same_and_leaves_nothing_when_it_is_replaced() {
    let place = place("read-only-windows");
    let thread = write_thread(&place.base, &place.folder, Some("T"), "thread", ago(100));
    let mark = |dir: &Path, read_only: bool| {
        for name in STORE_NAMES {
            let file = dir.join(name);
            let mut rights = fs::metadata(&file).unwrap().permissions();
            rights.set_readonly(read_only);
            fs::set_permissions(&file, rights).unwrap();
        }
    };
    mark(&thread, true);
    assert_eq!(to_screen(&place.base, &place.folder, ID), Outcome::Copied);
    let chat = chat_of(&place);
    assert_eq!(read(&chat, "store.db"), "SQLite format 3 thread");
    // The agent writes again: the copy that was read-only is put out of its place by a newer one, and nothing of it is left beside the new one.
    mark(&thread, false);
    write_store(&thread, "newer", ago(10));
    assert_eq!(to_screen(&place.base, &place.folder, ID), Outcome::Copied);
    assert_eq!(read(&chat, "store.db"), "SQLite format 3 newer");
    assert_eq!(names(chat.parent().unwrap()), [ID], "nothing of the first copy is left beside the second");
}

#[cfg(windows)]
#[test]
fn a_chat_that_a_program_has_a_file_open_in_is_refused_in_plain_words_and_left_as_it_was() {
    let place = place("held-windows");
    write_chat(&place.base, &place.folder, true, "chat", ago(1000));
    write_thread(&place.base, &place.folder, Some("T"), "thread", ago(100));
    let chat = chat_of(&place);
    // Windows does not move a folder that has a file open in it, however the program opened it: the screen has the store of a chat open for as long as it is on it.
    let held = fs::File::open(chat.join("store.db")).unwrap();
    let words = refusal(to_screen(&place.base, &place.folder, ID));
    assert!(words.contains("Cursor Agent's screen") && !words.contains("os error") && !words.contains("Invalid params"), "{words}");
    assert!(words.contains("another program holds it") || words.contains("permission was denied"), "{words}");
    assert_eq!(read(&chat, "store.db"), "SQLite format 3 chat", "the chat is as it was");
    assert_eq!(names(chat.parent().unwrap()), [ID], "nothing was left beside it");
    drop(held);
    assert_eq!(to_screen(&place.base, &place.folder, ID), Outcome::Copied, "once the program has let go");
    assert_eq!(read(&chat, "store.db"), "SQLite format 3 thread");
}

#[test]
fn what_a_thread_session_holds_is_what_its_files_can_say() {
    let place = place("holds");
    assert_eq!(thread_holds(&place.base, ID), Has::No, "no folder");
    let thread = write_thread(&place.base, &place.folder, None, "thread", ago(100));
    assert_eq!(thread_holds(&place.base, ID), Has::Maybe, "a store and no title: nothing says it is empty");
    write_thread(&place.base, &place.folder, Some("Code Word Remembered"), "thread", ago(100));
    assert_eq!(thread_holds(&place.base, ID), Has::Yes, "it has been named, which Cursor does after the first answer");
    write_thread(&place.base, &place.folder, Some("  "), "thread", ago(100));
    assert_eq!(thread_holds(&place.base, ID), Has::Maybe, "a blank title says nothing");
    fs::remove_file(thread.join("meta.json")).unwrap();
    assert_eq!(thread_holds(&place.base, ID), Has::Maybe, "a store with no meta is not empty either");
    fs::remove_file(thread.join("store.db")).unwrap();
    assert_eq!(thread_holds(&place.base, ID), Has::No, "no store is no conversation");
    assert_eq!(thread_holds(&place.base, "../x"), Has::No, "an id that is a path is looked up nowhere");
}

#[test]
fn the_bases_are_the_variable_then_the_account_then_the_home_folder() {
    let home = Some(PathBuf::from("/home/p"));
    assert_eq!(base_of(Some("/own".into()), home.clone()), Some(PathBuf::from("/own")));
    assert_eq!(base_of(Some("".into()), home.clone()), Some(PathBuf::from("/home/p/.cursor")), "an empty variable is none");
    assert_eq!(base_of(None, home), Some(PathBuf::from("/home/p/.cursor")));
    assert_eq!(base_of(None, None), None);
    let base = Some(PathBuf::from("/home/p/.cursor"));
    assert_eq!(thread_base_of(Some(PathBuf::from("/accounts/work")), base.clone()), Some(PathBuf::from("/accounts/work")));
    assert_eq!(thread_base_of(None, base.clone()), base);
}

#[test]
fn what_a_session_is_brought_from_is_there_only_where_cursor_agent_has_filed_it() {
    let place = place("layout");
    let bases = Bases::one(&place.base);
    for way in [Way::ToScreen, Way::ToThread] {
        assert!(!layout_there(way, &bases), "{way:?}: an agent that has filed nothing here has no layout to bring from");
    }
    write_thread(&place.base, &place.folder, Some("T"), "thread", ago(100));
    assert!(layout_there(Way::ToScreen, &bases), "the Thread's sessions are filed here");
    assert!(!layout_there(Way::ToThread, &bases), "and no chat of the screen is, so there is none to bring to a Thread");
    write_chat(&place.base, &place.folder, true, "screen", ago(50));
    assert!(layout_there(Way::ToThread, &bases));
    // Two bases: the Thread's account folder and the screen's own are asked each for what it keeps.
    let account = place.base.parent().unwrap().join("account-profile");
    let apart = Bases { thread: account.clone(), screen: place.base.clone() };
    assert!(!layout_there(Way::ToScreen, &apart), "the account folder has no sessions of the Thread");
    assert!(layout_there(Way::ToThread, &apart));
    // A file where the folder should be is no folder.
    fs::remove_dir_all(place.base.join("acp-sessions")).unwrap();
    fs::write(place.base.join("acp-sessions"), "not a folder").unwrap();
    assert!(!layout_there(Way::ToScreen, &bases));
}

#[test]
fn a_meta_that_cannot_be_read_is_no_conversation_and_never_costs_one() {
    let place = place("garbled-meta");
    let thread = write_thread(&place.base, &place.folder, Some("T"), "thread", ago(100));
    // The newer chat's meta is not JSON: that chat brings nothing, and the Thread keeps what it holds.
    let chat = write_chat(&place.base, &place.folder, true, "screen", ago(5));
    fs::write(chat.join("meta.json"), "{ this is not json").unwrap();
    assert_eq!(to_thread(&place.base, &place.folder, ID), Outcome::AlreadyThere);
    assert_eq!(read(&thread, "store.db"), "SQLite format 3 thread");
    // A meta too big to be a few facts is the same, and is never read whole.
    fs::write(chat.join("meta.json"), format!("{{\"hasConversation\":true,\"pad\":\"{}\"}}", "x".repeat(2 << 20))).unwrap();
    assert_eq!(to_thread(&place.base, &place.folder, ID), Outcome::AlreadyThere);
    assert_eq!(read(&thread, "store.db"), "SQLite format 3 thread");
    // A meta that is JSON and not an object, or that does not say whether the chat holds a conversation, is the same too.
    for odd in ["[1, 2, 3]", "\"text\"", "null", "{ \"cwd\": \"/somewhere\" }", "{ \"hasConversation\": \"yes\" }"] {
        fs::write(chat.join("meta.json"), odd).unwrap();
        assert_eq!(to_thread(&place.base, &place.folder, ID), Outcome::AlreadyThere, "{odd}");
        assert_eq!(read(&thread, "store.db"), "SQLite format 3 thread", "{odd}");
    }
    // A Thread whose own meta is garbage holds nothing that can be told, and a chat that holds a conversation takes its place, with a meta
    // the Thread can read.
    write_chat(&place.base, &place.folder, true, "screen", ago(5));
    fs::write(thread.join("meta.json"), "[1, 2").unwrap();
    assert_eq!(to_thread(&place.base, &place.folder, ID), Outcome::Copied);
    assert_eq!(read(&thread, "store.db"), "SQLite format 3 screen");
    assert_eq!(meta(&thread)["cwd"], json!(place.folder.to_string_lossy()));
    assert_eq!(meta(&thread)["title"], json!("Cursor Agent"));
}

#[test]
fn a_store_that_is_a_folder_or_has_no_database_is_no_conversation() {
    let place = place("odd-store");
    let thread = write_thread(&place.base, &place.folder, Some("T"), "thread", ago(100));
    // A log and a shared-memory file of a database that is not there say nothing.
    fs::remove_file(thread.join("store.db")).unwrap();
    assert_eq!(to_screen(&place.base, &place.folder, ID), Outcome::NothingToCopy);
    // A folder where the database should be is no database either.
    fs::create_dir(thread.join("store.db")).unwrap();
    assert_eq!(to_screen(&place.base, &place.folder, ID), Outcome::NothingToCopy);
    assert!(!place.base.join("chats").exists(), "nothing was made for it");
    assert_eq!(thread_holds(&place.base, ID), Has::No);
}

#[test]
fn a_chat_is_found_by_its_id_when_the_folder_given_is_not_the_one_it_is_filed_under() {
    let place = place("by-id");
    write_chat(&place.base, &place.folder, true, "chat", ago(5));
    let elsewhere = place.folder.parent().unwrap().join("elsewhere");
    fs::create_dir_all(&elsewhere).unwrap();
    // A pane whose folder could not be read says another one, or the one it was started in: the id is what names a session.
    assert_eq!(to_thread(&place.base, &elsewhere, ID), Outcome::Copied);
    let thread = thread_dir(&place.base, ID);
    assert_eq!(read(&thread, "store.db"), "SQLite format 3 chat");
    assert_eq!(meta(&thread)["cwd"], json!(place.folder.to_string_lossy()), "it says the folder the chat is of, not the one that was given");
}

#[test]
fn a_chat_that_comes_back_needs_no_folder_at_all() {
    let first = place("no-folder");
    write_chat(&first.base, &first.folder, true, "chat", ago(5));
    assert_eq!(carry_in(Way::ToThread, &Bases::one(&first.base), None, ID), Outcome::Copied);
    assert_eq!(read(&thread_dir(&first.base, ID), "store.db"), "SQLite format 3 chat");
    assert_eq!(meta(&thread_dir(&first.base, ID))["cwd"], json!(first.folder.to_string_lossy()));
    // A session that no chat has is nothing to copy, whatever is said of the folder.
    let other = place("no-folder-none");
    assert_eq!(carry_in(Way::ToThread, &Bases::one(&other.base), None, ID), Outcome::NothingToCopy);
    assert_eq!(to_thread(&other.base, &other.folder, ID), Outcome::NothingToCopy);
}

#[test]
fn a_thread_cannot_go_to_a_screen_whose_folder_is_not_known_and_is_told_so() {
    let place = place("thread-no-folder");
    write_thread(&place.base, &place.folder, Some("A title"), "thread", ago(5));
    let words = refusal(carry_in(Way::ToScreen, &Bases::one(&place.base), None, ID));
    assert!(words.contains("the folder it runs in is not known"), "{words}");
    assert!(!place.base.join("chats").exists(), "nothing is made in the screen's store, in a folder that is guessed");
}

#[test]
fn only_folders_named_as_the_screen_names_them_are_looked_in_for_an_id() {
    let place = place("by-id-hostile");
    let stray = place.base.join("chats").join("not-a-hash").join(ID);
    write_store(&stray, "stray", ago(5));
    fs::write(stray.join("meta.json"), json!({ "hasConversation": true, "cwd": "/" }).to_string()).unwrap();
    assert_eq!(carry_in(Way::ToThread, &Bases::one(&place.base), None, ID), Outcome::NothingToCopy);
    assert!(!thread_dir(&place.base, ID).exists(), "nothing was brought from a folder that is no screen's");
}
