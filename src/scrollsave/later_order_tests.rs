//! What the writer of drafts (`later`) leaves on the disk is what the same asks would have left if each had been written where it was made, in the order they were made.
//!
//! A pause in the typing asks the writer for a save and goes on; what comes after the ask (a clear, a save that must be on the disk when it returns, the end of the app) has to find the words as the
//! ask left them, and never an older save on top of it. The writer is held back at its next ask (`later::hold_back`) so that each order below is the one that a slow disk makes, and not the one that
//! a quick disk happens to: a burst of edits and the clear that ends it, the Threads beside it, one save at the end, a small fixed sequence and seeded ones against the bytes that writing them in place
//! leaves, and a disk that refuses a write.

use super::*;
use crate::atomic_file::kit;
use std::time::Duration;

fn keys(of: &[&str]) -> Vec<String> {
    of.iter().map(|key| (*key).to_string()).collect()
}

/// The draft of a Thread with a file attached: it is written as a structured file, where words alone are written as they are.
fn with_a_file(words: &str) -> ChatDraft {
    ChatDraft { text: words.into(), files: vec!["/tmp/a.rs".into()], ..Default::default() }
}

fn words_only(words: &str) -> ChatDraft {
    ChatDraft { text: words.into(), ..Default::default() }
}

/// What the file of a draft holds, as the next start finds it: read as a file, so that nothing waits for the writer and nothing says what shape the draft has.
fn on_disk(state: &Path, key: &str) -> Option<Vec<u8>> {
    fs::read(draft_path(state, key)).ok()
}

/// The names of the files in the folder of drafts, in order. A folder that is not there has none.
fn names(state: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(drafts_folder(state)).into_iter().flatten().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

/// Runs `call` on a thread of its own, as the save of a Thread runs on the window's, and gives the writer that is held back the time that a slow disk takes. The thread is the test's to join once
/// the writer is let go.
fn started<T: Send + 'static>(call: impl FnOnce() -> T + Send + 'static) -> std::thread::JoinHandle<T> {
    let running = std::thread::spawn(call);
    std::thread::sleep(Duration::from_millis(40));
    running
}

const HEADER: &[u8] = b"\0CURSIO_DRAFT_V1\n";

/// The bytes of a structured draft with one file, as they stand on the disk.
fn structured(json: &str) -> Vec<u8> {
    [HEADER, json.as_bytes()].concat()
}

#[test]
fn a_burst_of_edits_and_the_clear_that_ends_it_leave_no_draft_while_the_writer_is_behind() {
    let state = kit::folder("draft-order-burst");
    let one = keys(&["chat-session::burst", "chat-pane::31"]);
    let gate = later::hold_back();
    for typed in ["h", "he", "hel", "hell", "hello"] {
        write_chat_draft_later(state.clone(), one.clone(), with_a_file(typed));
    }
    // The field is emptied (`ChatView::clear_field`): its own save is of what the field holds now, which is nothing, and it waits for what was asked before it.
    let emptied = started({
        let (state, one) = (state.clone(), one.clone());
        move || write_chat_draft_in(&state, &one, &ChatDraft::default())
    });
    assert!(!emptied.is_finished(), "the clear does not go past a save that is still to be written");
    drop(gate);
    emptied.join().unwrap().unwrap();
    assert_eq!(names(&state), Vec::<String>::new(), "no file of the burst is left, under either key");
    assert_eq!(read_chat_draft_in(&state, &one), None, "and the next start finds no draft");
    let _ = fs::remove_dir_all(&state);
}

#[test]
fn the_words_of_a_message_that_was_sent_do_not_come_back_and_the_next_message_is_kept() {
    let state = kit::folder("draft-order-sent");
    let one = keys(&["chat-pane::32"]);
    let gate = later::hold_back();
    write_draft_later(state.clone(), one.clone(), "the message, as typed".into());
    // The message goes out: its draft is let go of (`ChatView::draft_forget`), once what was asked for is written.
    let sent = started({
        let (state, one) = (state.clone(), one.clone());
        move || clear_draft_in(&state, &one)
    });
    assert!(!sent.is_finished(), "the draft is not let go of before the save that is still to be written, or that save would come back over it");
    drop(gate);
    sent.join().unwrap();
    assert_eq!(on_disk(&state, &one[0]), None, "what was sent does not come back");
    // The words of the next message are asked for after the clear and are what stays.
    write_draft_later(state.clone(), one.clone(), "the next message".into());
    assert_eq!(read_draft_in(&state, &one).as_deref(), Some("the next message"));
    assert_eq!(on_disk(&state, &one[0]).as_deref(), Some(&b"the next message"[..]), "as the bytes of one file");
    let _ = fs::remove_dir_all(&state);
}

#[test]
fn the_clear_of_one_thread_leaves_the_words_that_another_is_still_to_have_written() {
    let state = kit::folder("draft-order-two");
    // The keys of a Thread are its Computer, its session and its pane (`ChatView::current_draft_keys`): its name and its folder are in none of them, so Threads that are named alike, or sit in folders
    // that are, have keys that differ, here in the last letter of the session and in the number of the pane.
    let (first, second) = (keys(&["chat-session:work:fix-login-a", "chat-pane:work:41"]), keys(&["chat-session:work:fix-login-b", "chat-pane:work:42"]));
    let gate = later::hold_back();
    write_chat_draft_later(state.clone(), first.clone(), with_a_file("words of the first"));
    write_chat_draft_later(state.clone(), second.clone(), with_a_file("words of the second"));
    let clearing = started({
        let (state, first) = (state.clone(), first.clone());
        move || clear_draft_in(&state, &first)
    });
    assert!(!clearing.is_finished());
    drop(gate);
    clearing.join().unwrap();
    assert_eq!(read_chat_draft_in(&state, &first), None, "the first is gone");
    assert_eq!(read_chat_draft_in(&state, &second), Some(with_a_file("words of the second")), "the second has its words, whole, under both of its keys");
    assert_eq!(read_chat_draft_in(&state, &second[1..]), Some(with_a_file("words of the second")));
    assert_eq!(names(&state).len(), 2, "two files: the second's, one for each of its keys");
    let _ = fs::remove_dir_all(&state);
}

#[test]
fn the_same_asks_for_the_same_keys_in_two_folders_are_two_drafts() {
    let (here, there) = (kit::folder("draft-order-here"), kit::folder("draft-order-there"));
    let one = keys(&["chat-pane::43"]);
    let gate = later::hold_back();
    // The writer takes this ask first and waits at the gate with it, so that the two after it are both still waiting when the second is asked.
    write_draft_later(here.clone(), keys(&["chat-pane::56"]), "held at the gate".into());
    std::thread::sleep(Duration::from_millis(40));
    write_draft_later(here.clone(), one.clone(), "words kept here".into());
    write_draft_later(there.clone(), one.clone(), "words kept there".into());
    drop(gate);
    assert_eq!(read_draft_in(&here, &one).as_deref(), Some("words kept here"), "an ask is not taken for the one of another folder, which is another state");
    assert_eq!(read_draft_in(&there, &one).as_deref(), Some("words kept there"));
    let _ = fs::remove_dir_all(&here);
    let _ = fs::remove_dir_all(&there);
}

#[test]
fn asks_for_keys_that_share_a_file_are_written_in_the_order_they_were_made() {
    let state = kit::folder("draft-order-shared");
    // A Thread asks by its pane while its session is not known, and by the session and the pane once it is: the file of the pane is the one that both ask for, and the later ask is the one that stays.
    let (pane, both) = (keys(&["chat-pane::54"]), keys(&["chat-session::s-54", "chat-pane::54"]));
    let gate = later::hold_back();
    // The writer takes this ask first and waits at the gate with it, so that the two after it are both still waiting.
    write_draft_later(state.clone(), keys(&["chat-pane::55"]), "held at the gate".into());
    std::thread::sleep(Duration::from_millis(40));
    write_chat_draft_later(state.clone(), pane.clone(), words_only("typed before the session was known"));
    write_chat_draft_later(state.clone(), both.clone(), with_a_file("typed once the session was known"));
    drop(gate);
    assert_eq!(read_chat_draft_in(&state, &pane), Some(with_a_file("typed once the session was known")), "the file of the pane has what was asked last");
    let last = structured(r#"{"text":"typed once the session was known","files":["/tmp/a.rs"]}"#);
    for key in &both {
        assert_eq!(on_disk(&state, key), Some(last.clone()), "under {key}");
    }
    let _ = fs::remove_dir_all(&state);
}

#[test]
fn one_save_at_the_end_of_the_app_puts_every_ask_in_line_on_the_disk_for_the_next_start() {
    let state = kit::folder("draft-order-end");
    let (thread, with_file, prompt, in_front) = (keys(&["chat-pane::44"]), keys(&["chat-session::s-45", "chat-pane::45"]), keys(&["prompt-pane:46", "prompt-cwd:/work/app"]), keys(&["chat-pane::47"]));
    let gate = later::hold_back();
    write_chat_draft_later(state.clone(), thread.clone(), words_only("a Thread, typed a moment ago"));
    write_chat_draft_later(state.clone(), with_file.clone(), with_a_file("a Thread with a file"));
    write_draft_later(state.clone(), prompt.clone(), "git status".into());
    // The end of the app: the Thread in front saves what its field holds (`ChatView::draft_save_now`), and returns when that is on the disk.
    let ending = started({
        let (state, in_front) = (state.clone(), in_front.clone());
        move || write_chat_draft_in(&state, &in_front, &words_only("the Thread in front"))
    });
    assert!(!ending.is_finished(), "the save at the end waits for the line");
    drop(gate);
    ending.join().unwrap().unwrap();
    // What the next start finds is what stands in the files, read as files.
    assert_eq!(on_disk(&state, &thread[0]).as_deref(), Some(&b"a Thread, typed a moment ago"[..]));
    assert_eq!(on_disk(&state, &in_front[0]).as_deref(), Some(&b"the Thread in front"[..]));
    for key in &prompt {
        assert_eq!(on_disk(&state, key).as_deref(), Some(&b"git status"[..]), "the prompt bar's words under {key}");
    }
    let file_draft = structured(r#"{"text":"a Thread with a file","files":["/tmp/a.rs"]}"#);
    for key in &with_file {
        assert_eq!(on_disk(&state, key), Some(file_draft.clone()), "the Thread with a file, under {key}");
    }
    assert!(names(&state).iter().all(|name| name.ends_with(".draft")), "nothing of a write is left beside the drafts: {:?}", names(&state));
    let _ = fs::remove_dir_all(&state);
}

#[test]
fn a_clear_of_a_draft_that_was_never_written_is_harmless_and_what_is_asked_after_it_is_kept() {
    let state = kit::folder("draft-order-nothing");
    let one = keys(&["chat-pane::48"]);
    clear_draft_in(&state, &one);
    assert!(!drafts_folder(&state).exists(), "a clear makes no folder");
    write_draft_later(state.clone(), one.clone(), "first words".into());
    assert_eq!(read_draft_in(&state, &one).as_deref(), Some("first words"));
    let _ = fs::remove_dir_all(&state);
}

#[test]
fn a_burst_of_edits_leaves_the_last_words_as_the_bytes_of_one_file_whether_the_writer_is_behind_or_not() {
    let prose = "A line of words that is typed, and then another, and a third, \u{e9} and \u{65e5}\u{672c}\u{8a9e} among them.\n".repeat(600);
    for (behind, label) in [(true, "behind"), (false, "keeping up")] {
        let state = kit::folder(&format!("draft-order-grow-{label}"));
        let (plain, with_file) = (keys(&["chat-pane::49"]), keys(&["chat-session::s-50", "chat-pane::50"]));
        let gate = behind.then(later::hold_back);
        // Each edit asks again with a little more of the same words, for a Thread with a file attached and for the prompt bar.
        let mut at = 0;
        while at < prose.len() {
            at = (at + 997).min(prose.len());
            let typed = crate::graphemes::head_bytes(&prose, at);
            write_draft_later(state.clone(), plain.clone(), typed.to_string());
            write_chat_draft_later(state.clone(), with_file.clone(), with_a_file(typed));
        }
        drop(gate);
        assert_eq!(read_draft_in(&state, &plain).as_deref(), Some(prose.as_str()), "{label}: the words of the last ask, whole");
        assert_eq!(on_disk(&state, &plain[0]), Some(prose.clone().into_bytes()), "{label}: the bytes of the file are the words");
        let draft = read_chat_draft_in(&state, &with_file).expect("a draft");
        assert_eq!((draft.text.as_str(), draft.files.len()), (prose.as_str(), 1), "{label}: the last words and their file");
        assert_eq!(names(&state).len(), 3, "{label}: one file for each key and no file of an edit that was passed over: {:?}", names(&state));
        let _ = fs::remove_dir_all(&state);
    }
}

/// One step of what the field of a Thread, or the prompt bar, asks of the disk.
#[derive(Clone, Debug)]
enum Step {
    /// The prompt bar's pause in the typing: asked of the writer, written when it comes to it.
    Plain(usize, String),
    /// A Thread's pause in the typing, the same.
    Chat(usize, ChatDraft),
    /// A save that is on the disk when it returns (`draft_save_now`: the field is let go of, a tab is closed).
    Now(usize, ChatDraft),
    /// The draft is let go of (a send, a field that was cleared).
    Clear(usize),
}

/// The keys of the places that the steps name: a Thread by its pane, and by its session as well once that is known (it shares the pane's key); a Thread of another Computer with the same pane
/// number; another Thread; and the prompt bar of a shell pane, by its pane and its folder.
fn places() -> Vec<Vec<String>> {
    vec![
        keys(&["chat-pane::1"]),
        keys(&["chat-session::s-1", "chat-pane::1"]),
        keys(&["chat-pane::2"]),
        keys(&["chat-pane:work:1"]),
        keys(&["prompt-pane:3", "prompt-cwd:/work/app"]),
    ]
}

/// The steps as the app takes them: the asks go to the writer, which is held back before the ones that `hold` names and let go of when a save or a clear that waits for it comes; the end waits for
/// the line to be written.
fn queued(state: &Path, places: &[Vec<String>], steps: &[Step], hold: impl Fn(usize) -> bool) {
    let mut gate = None;
    for (at, step) in steps.iter().enumerate() {
        match step {
            Step::Plain(place, words) => {
                if gate.is_none() && hold(at) {
                    gate = Some(later::hold_back());
                }
                write_draft_later(state.to_path_buf(), places[*place].clone(), words.clone());
            }
            Step::Chat(place, draft) => {
                if gate.is_none() && hold(at) {
                    gate = Some(later::hold_back());
                }
                write_chat_draft_later(state.to_path_buf(), places[*place].clone(), draft.clone());
            }
            Step::Now(place, draft) => {
                // A save that waits for the line cannot be made by the thread that holds the writer back.
                drop(gate.take());
                write_chat_draft_in(state, &places[*place], draft).unwrap();
            }
            Step::Clear(place) => {
                drop(gate.take());
                clear_draft_in(state, &places[*place]);
            }
        }
    }
    drop(gate);
    later::settle();
}

/// The same steps written where they are made, one after the other: what the build before the writer left on the disk.
fn in_place(state: &Path, places: &[Vec<String>], steps: &[Step]) {
    for step in steps {
        match step {
            Step::Plain(place, words) => write_draft_now(state, &places[*place], words).unwrap(),
            Step::Chat(place, draft) | Step::Now(place, draft) => write_chat_draft_now(state, &places[*place], draft).unwrap(),
            Step::Clear(place) => clear_draft_now(state, &places[*place]),
        }
    }
}

/// What every key holds in the two folders, as bytes, and the names of the files in them.
fn same_bytes(left: &Path, right: &Path, places: &[Vec<String>], what: &str) {
    for key in places.iter().flatten() {
        assert_eq!(on_disk(left, key), on_disk(right, key), "{what}: the file of {key}");
    }
    assert_eq!(names(left), names(right), "{what}: the files in the folder");
}

#[test]
fn a_small_sequence_leaves_the_bytes_that_writing_it_in_place_leaves_whatever_the_writer_does() {
    let places = places();
    let steps = vec![
        Step::Chat(0, words_only("he")),
        Step::Chat(0, words_only("hello")),
        Step::Chat(1, with_a_file("hello w")),
        Step::Plain(4, "git sta".into()),
        Step::Chat(2, words_only("b1")),
        Step::Now(1, with_a_file("hello world")),
        Step::Plain(4, "git status".into()),
        Step::Clear(2),
        Step::Chat(2, words_only("b2")),
        Step::Chat(3, words_only("c1")),
        Step::Plain(4, "   ".into()),
        Step::Chat(1, with_a_file("hello world!!")),
    ];
    let reference = kit::folder("draft-order-small-reference");
    in_place(&reference, &places, &steps);
    // What is left, as the steps say: Thread 1 under its session and its pane with the file, Thread 2 by its words alone, the Computer's Thread, and nothing of the prompt bar (blank words let it go).
    let first = structured(r#"{"text":"hello world!!","files":["/tmp/a.rs"]}"#);
    assert_eq!(on_disk(&reference, "chat-session::s-1"), Some(first.clone()));
    assert_eq!(on_disk(&reference, "chat-pane::1"), Some(first));
    assert_eq!(on_disk(&reference, "chat-pane::2").as_deref(), Some(&b"b2"[..]));
    assert_eq!(on_disk(&reference, "chat-pane:work:1").as_deref(), Some(&b"c1"[..]));
    assert_eq!(on_disk(&reference, "prompt-pane:3"), None);
    assert_eq!(on_disk(&reference, "prompt-cwd:/work/app"), None);
    assert_eq!(names(&reference).len(), 4);
    let ways: [(&str, fn(usize) -> bool); 3] = [
        ("the writer behind at every ask", |_| true),
        ("the writer keeping up", |_| false),
        ("the writer behind at every third step", |at| at % 3 == 0),
    ];
    for (label, hold) in ways {
        let state = kit::folder("draft-order-small");
        queued(&state, &places, &steps, hold);
        same_bytes(&state, &reference, &places, label);
        let _ = fs::remove_dir_all(&state);
    }
    let _ = fs::remove_dir_all(&reference);
}

/// Numbers that are the same on every run, so that a schedule that went wrong once goes wrong the same way again.
struct Seeded(u64);

impl Seeded {
    fn below(&mut self, most: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % most as u64) as usize
    }
}

const WORDS: [&str; 8] = ["a", "ab", "abc", "na\u{ef}ve caf\u{e9}", "two\nlines", "   ", "", "\u{65e5}\u{672c}\u{8a9e} text"];

fn schedule(seed: u64, length: usize) -> (Vec<Step>, Vec<bool>) {
    let mut random = Seeded(seed);
    let mut steps = Vec::new();
    let mut holds = Vec::new();
    for _ in 0..length {
        let place = random.below(5);
        let words = WORDS[random.below(WORDS.len())].to_string();
        let files = if random.below(3) == 0 { vec!["/tmp/a.rs".to_string()] } else { Vec::new() };
        let draft = ChatDraft { text: words.clone(), files, ..Default::default() };
        steps.push(match random.below(6) {
            0 => Step::Clear(place),
            1 => Step::Now(place, draft),
            2 => Step::Plain(place, words),
            _ => Step::Chat(place, draft),
        });
        holds.push(random.below(2) == 0);
    }
    (steps, holds)
}

#[test]
fn schedules_of_asks_saves_and_clears_leave_the_bytes_that_writing_them_in_place_leaves() {
    let places = places();
    for seed in [3_u64, 17, 101, 2026, 90_210, 1_216_001] {
        let (steps, holds) = schedule(seed, 40);
        let (state, reference) = (kit::folder(&format!("draft-order-seed-{seed}")), kit::folder(&format!("draft-order-seed-{seed}-reference")));
        in_place(&reference, &places, &steps);
        queued(&state, &places, &steps, |at| holds[at]);
        same_bytes(&state, &reference, &places, &format!("seed {seed}"));
        let _ = fs::remove_dir_all(&state);
        let _ = fs::remove_dir_all(&reference);
    }
}

/// A folder of drafts that no file can be made in, for as long as the value lives (a failed assertion lets it go as well, so that the folder can be taken away).
#[cfg(unix)]
struct Refusing(PathBuf);

#[cfg(unix)]
impl Refusing {
    fn new(state: &Path) -> Refusing {
        use std::os::unix::fs::PermissionsExt as _;
        let folder = drafts_folder(state);
        fs::set_permissions(&folder, fs::Permissions::from_mode(0o555)).unwrap();
        Refusing(folder)
    }
}

#[cfg(unix)]
impl Drop for Refusing {
    fn drop(&mut self) {
        use std::os::unix::fs::PermissionsExt as _;
        let _ = fs::set_permissions(&self.0, fs::Permissions::from_mode(0o700));
    }
}

#[cfg(unix)]
#[test]
fn a_write_that_the_disk_refuses_is_told_to_the_save_that_must_have_it_and_the_words_that_were_there_stay() {
    if kit::is_root() {
        println!("SKIPPED: root is not stopped by a folder at 0555");
        return;
    }
    let state = kit::folder("draft-order-refused");
    let one = keys(&["chat-session::refused", "chat-pane::51"]);
    write_draft_in(&state, &one, "words that were kept").unwrap();
    let kept: Vec<Option<Vec<u8>>> = one.iter().map(|key| on_disk(&state, key)).collect();
    assert!(kept.iter().all(|bytes| bytes.as_deref() == Some(&b"words that were kept"[..])), "{kept:?}");
    {
        let _refusing = Refusing::new(&state);
        let told = write_chat_draft_in(&state, &one, &with_a_file("words that the disk will not take")).expect_err("a save that must be on the disk says that it is not");
        assert_eq!(told.kind(), std::io::ErrorKind::PermissionDenied);
        let told = write_draft_in(&state, &one, "plain words that the disk will not take").expect_err("so does the save of the prompt bar");
        assert_eq!(told.kind(), std::io::ErrorKind::PermissionDenied);
        for (key, before) in one.iter().zip(&kept) {
            assert_eq!(&on_disk(&state, key), before, "the draft under {key} is as it was, whole");
        }
        assert_eq!(read_draft_in(&state, &one).as_deref(), Some("words that were kept"), "and it is what the next start reads");
        // The pause in the typing says nothing of the refusal (nobody is waiting for it): the writer tries, fails, and is at its next ask.
        write_draft_later(state.clone(), one.clone(), "words asked for in the pause".into());
        assert_eq!(read_draft_in(&state, &one).as_deref(), Some("words that were kept"), "a save that was refused leaves the words that were there");
    }
    write_draft_later(state.clone(), one.clone(), "words after the refusal".into());
    assert_eq!(read_draft_in(&state, &one).as_deref(), Some("words after the refusal"), "a writer that met a refusal is not stopped by it: the next ask is written");
    for key in &one {
        assert_eq!(on_disk(&state, key).as_deref(), Some(&b"words after the refusal"[..]), "under {key}");
    }
    assert!(names(&state).iter().all(|name| name.ends_with(".draft")), "nothing of a refused write is left in the folder: {:?}", names(&state));
    let _ = fs::remove_dir_all(&state);
}

#[cfg(unix)]
#[test]
fn a_refused_ask_in_the_line_leaves_no_file_and_holds_back_neither_the_save_behind_it_nor_the_asks_after_it() {
    if kit::is_root() {
        println!("SKIPPED: root is not stopped by a folder at 0555");
        return;
    }
    let state = kit::folder("draft-order-refused-line");
    let (one, other) = (keys(&["chat-pane::52"]), keys(&["chat-pane::53"]));
    write_draft_in(&state, &other, "another Thread, kept").unwrap();
    let gate = later::hold_back();
    write_draft_later(state.clone(), one.clone(), "asked for while the disk is refusing".into());
    let refusing = Refusing::new(&state);
    // The writer is let go while the disk refuses: the ask is written to nothing, and the save that waited for it is told that its own was refused.
    let saving = started({
        let (state, other) = (state.clone(), other.clone());
        move || write_draft_in(&state, &other, "another Thread, typed again")
    });
    drop(gate);
    let told = saving.join().unwrap().expect_err("refused");
    assert_eq!(told.kind(), std::io::ErrorKind::PermissionDenied);
    assert_eq!(on_disk(&state, &one[0]), None, "the ask that the disk refused left no file, and no piece of one");
    assert_eq!(on_disk(&state, &other[0]).as_deref(), Some(&b"another Thread, kept"[..]), "the other Thread has its words from before");
    drop(refusing);
    // The disk gives way: the next ask for the same key is written, and so is the save.
    write_draft_later(state.clone(), one.clone(), "asked for again".into());
    write_draft_in(&state, &other, "another Thread, typed again").unwrap();
    assert_eq!(on_disk(&state, &one[0]).as_deref(), Some(&b"asked for again"[..]));
    assert_eq!(on_disk(&state, &other[0]).as_deref(), Some(&b"another Thread, typed again"[..]));
    let _ = fs::remove_dir_all(&state);
}
