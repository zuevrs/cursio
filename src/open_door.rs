//! What the window is asked over its door (`window.sock`, which `railstatus` serves) to open a path or to go to a tab (build84, c2 to c4):
//! the words that `cursio .`, `cursio PATH` and `cursio -e` put to it, and the words it answers with. The window runs on its own and the
//! command line is another program, so what is said between them is one line each way, plain text, and nothing here needs the window:
//! both sides call the same functions.
//!
//! A path is written with every byte that is not a letter, a digit or one of `/ . _ - ~` as `%` and two capital hex digits, so a name that
//! has a space, a newline or a percent sign in it is still ONE word on ONE line and arrives as it was. The folders that Finder and the Dock
//! hand over are `file:` addresses, which are read here too (`path_of_url`), with the same reading of `%`.

use crate::io_words;
use crate::os_fs::OsStrExt;
// What the tests make a name of bytes with (a Windows name is not made of bytes).
#[cfg(all(test, unix))]
use std::ffi::OsString;
use std::io::{ErrorKind, Read, Write};
#[cfg(all(test, unix))]
use std::os::unix::ffi::OsStringExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// What the window is asked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Asked {
    /// A folder to open as a tab, or a file to show.
    Open(PathBuf),
    /// The tab that has this pane to the front.
    Go(u32),
    /// The window itself to the front: what a second Cursio asks of the first (Windows, `start`), which has no window of its own to start.
    Show,
    /// A `cursio://` link, as it was written (`cursio ADDRESS`, and the launcher of a PC for a link that was pressed in a browser, a tracker or a notification): the window reads it as it reads the one that
    /// the system hands over (`deeplink::parse`) and does what that one does. Only a person's call asks it; what is no link of ours, or is refused, is answered in a sentence.
    Link(String),
    /// The line of the menu on the app's icon that has this number among the tasks (`dock_menu::tasks`): what a task of the Jump List of Windows asks of the window that runs when it starts the program with
    /// `--dock-action N`.
    Dock(usize),
    /// An assistant's tool asks that the person of the Thread in this pane be shown work that it would hand to another agent (`cursio assistant hand`): the request is the file `key` of the data folder
    /// (`assistant_hand`). It comes from an agent and not from a person, so the window does not come forward for it, and nothing is begun by it: a card stands over the field of that Thread, and a
    /// press of the person on the card is the only yes.
    Hand { pane: u32, key: String },
    /// The local assistant and optional binding for MCP discovery. No proposal is made.
    HandScope(u32),
    AssistantExtra(String),
}

/// What came of putting a question to the window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Door {
    /// The window answered, with this text.
    Answered(String),
    /// No window listens here: none is open for this home.
    Nobody,
    /// A window may be there, but the question could not be put or answered, for this reason.
    Failed(String),
}

/// How long a question is given: the window answers within 3 seconds (`app.rs`), so a longer silence is none.
const WAIT: Duration = Duration::from_secs(5);

/// What a link of ours begins with (`deeplink::SCHEME`, which a test holds this to): what tells a link from a path on a command line.
pub const LINK_START: &str = "cursio://";

/// The most bytes of a question that the window reads (`railstatus` reads one line of no more). The rail's questions are a few words, and a path that `cursio .` asks it to open is longer
/// (`encode` writes a byte of a path as three at most); a link is too (`encode_link`).
pub const MOST_QUESTION: usize = 16 * 1024;

/// The most bytes of an answer that are read: what a window says is a line of words, and a door that goes on past this is not a window's.
const MOST_ANSWER: u64 = 64 * 1024;

/// The old name of the type of plain text on a pasteboard, which the Services entry for words names in `Info.plist` beside the system's own (`public.utf8-plain-text`), so that a program that
/// still gives its selection under the old name is offered the entry. `services::text_on` asks for both, and `plist_tests` keeps the plist's two names in step with it.
#[cfg(target_os = "macos")]
pub const OLD_TEXT_TYPE: &str = "NSStringPboardType";

/// Where the window listens: the file `window.sock` in the data folder (`CURSIO_HOME` moves it). `railstatus::serve` listens there, and a
/// test of that holds the two paths together.
pub fn door_path() -> PathBuf {
    crate::config::data_dir().join("window.sock")
}

/// Puts one question to the window that runs here.
pub fn ask(question: &str) -> Door {
    ask_at(&door_path(), question)
}

/// Puts one question to the window at `path`, and says how it ended in the three ways that a command which opens things must tell apart:
/// the window answered, none listens there (so the app may be started), or it could not be asked or did not answer.
pub fn ask_at(path: &Path, question: &str) -> Door {
    // Asked quickly: a window that was killed left a door that nothing listens at, which Windows refuses only after two seconds, and the answer for that is `Nobody`.
    let mut stream = match crate::os_socket::connect_quickly(path) {
        Ok(stream) => stream,
        Err(error) if matches!(error.kind(), ErrorKind::NotFound | ErrorKind::ConnectionRefused) => return Door::Nobody,
        Err(error) => return Door::Failed(format!("cannot ask the window at {}: {}", path.display(), io_words::why(&error))),
    };
    let _ = stream.set_read_timeout(Some(WAIT));
    let _ = stream.set_write_timeout(Some(WAIT));
    if let Err(error) = writeln!(stream, "{question}") {
        return Door::Failed(format!("cannot ask the window: {}", io_words::why(&error)));
    }
    let mut text = String::new();
    if let Err(error) = (&mut stream).take(MOST_ANSWER + 1).read_to_string(&mut text) {
        return Door::Failed(match error.kind() {
            ErrorKind::WouldBlock | ErrorKind::TimedOut => "the window did not answer in time".to_string(),
            _ => format!("the window did not answer: {}", io_words::why(&error)),
        });
    }
    if text.len() as u64 > MOST_ANSWER {
        return Door::Failed("the window answered more than any window says".to_string());
    }
    if text.is_empty() {
        Door::Failed("the window answered nothing".to_string())
    } else {
        Door::Answered(text)
    }
}

/// What a start of Cursio for one home comes to (Windows: one window and one icon in the notification area, not two). A start asks the window that runs to come forward, and only the
/// window's own word that it did (`Said::Forward`) ends the start (`Forward`): no window here, one that cannot be asked and one of a build that does not know the question leave the start to
/// open a window, as it always did. A window that is leaving for a new build (`leaving`) does not come forward either, and the start is that new build: it waits for that window to end, as
/// for one on its way up, so that the claim that the leaving window holds goes to the window that takes its place and not to a start that comes in between (b2809).
///
/// A window is not asked for until it has opened its door, a second or two after its start begins, so a second start that came within that time found no door and opened a window of its
/// own (b2596). The window that opens holds a claim on the home while it runs (`StartClaim`), and a start that meets none at the door but finds the claim held waits for the door.
#[cfg(any(windows, test))]
pub enum Start {
    /// This start opens the window. It holds the claim until it ends, where it could be had: `None` where another start holds it and its window cannot be asked to come forward (or it
    /// does not come up in time, or it is leaving and does not end in time), and where the folder of the claim cannot be written.
    Window(Option<StartClaim>),
    /// The window that runs for this home came forward at the asking of this start: there is nothing to open.
    Forward,
}

/// The claim on opening the window of one home: an exclusive lock on a file of the data folder, held as long as this is. The system lets it go when the process ends, however it ends (a
/// window that was killed leaves no claim behind), and the programs that a pane starts do not have it (the handle is not inherited).
#[cfg(any(windows, test))]
pub struct StartClaim {
    _file: std::fs::File,
}

/// What the claim on a home came to.
#[cfg(any(windows, test))]
enum Claim {
    Got(StartClaim),
    /// Another start holds it: a window is on its way up, or is up.
    Held,
    /// No claim can be made here (the folder cannot be written, or the system does not lock): this start goes on as it did before there was one.
    Unclaimable,
}

/// The claim on the home whose data folder is `folder`, if no other start holds it.
#[cfg(any(windows, test))]
fn claim_at(folder: &Path) -> Claim {
    let _ = std::fs::create_dir_all(folder);
    let Ok(file) = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(folder.join("start.lock")) else {
        return Claim::Unclaimable;
    };
    match file.try_lock() {
        Ok(()) => Claim::Got(StartClaim { _file: file }),
        Err(std::fs::TryLockError::WouldBlock) => Claim::Held,
        Err(std::fs::TryLockError::Error(_)) => Claim::Unclaimable,
    }
}

/// How long a start waits for the door of a window that another start is bringing up: that window opens its door a second or two after it begins, and longer on a slow disk.
#[cfg(windows)]
const PATIENCE: Duration = Duration::from_secs(10);

/// The start of Cursio for this home (`start_at` for its data folder and its door), with the right to the front passed on to the window that is asked to come forward.
#[cfg(windows)]
pub fn start() -> Start {
    pass_on_the_front();
    start_at(&crate::config::data_dir(), &door_path(), PATIENCE)
}

/// What a start comes to for the home whose data folder is `folder` and whose window listens at `door`, waiting for a window that is on its way up for `patience` at the most.
#[cfg(any(windows, test))]
pub fn start_at(folder: &Path, door: &Path, patience: Duration) -> Start {
    let until = std::time::Instant::now() + patience;
    loop {
        match asked_to_come_forward(door) {
            Reply::Forward => return Start::Forward,
            // A window that is there and does not come forward is not waited for: this start opens one, as it always did.
            Reply::Declined => {
                return Start::Window(match claim_at(folder) {
                    Claim::Got(claim) => Some(claim),
                    Claim::Held | Claim::Unclaimable => None,
                });
            }
            // A window that is leaving holds the claim of the home until it ends (b2809). A window opened beside it would hold none, and the claim would be free for a third start the moment
            // the leaving window is gone, which opens a window of its own before this one has its door: it is waited for, and what is taken after it is the claim, as for a window on its way up.
            Reply::Nobody | Reply::Leaving => {}
        }
        match claim_at(folder) {
            Claim::Got(claim) => return Start::Window(Some(claim)),
            Claim::Unclaimable => return Start::Window(None),
            // Another start holds the claim, and its window is on its way up: its door is waited for, for as long as this start has patience.
            Claim::Held if std::time::Instant::now() >= until => return Start::Window(None),
            Claim::Held => std::thread::sleep(Duration::from_millis(100)),
        }
    }
}

/// What the window at a door does when it is asked to come forward.
#[cfg(any(windows, test))]
enum Reply {
    /// It came forward: its own word says so, and nothing else does.
    Forward,
    /// No window listens there.
    Nobody,
    /// A window is there that says that it is leaving for a new build (`said_to_a_second`): it is going, and its door and its claim go with it.
    Leaving,
    /// A window is there and did not say that it came forward: one of a build that does not know the question, one that hangs up, one that cannot be asked.
    Declined,
}

/// Asks the window at `door` to come forward (`Asked::Show`), and tells what it did.
#[cfg(any(windows, test))]
fn asked_to_come_forward(door: &Path) -> Reply {
    match ask_at(door, &question(&Asked::Show)) {
        Door::Answered(text) => match Said::read(&text) {
            Said::Forward => Reply::Forward,
            said if said == said_to_a_second(true) => Reply::Leaving,
            _ => Reply::Declined,
        },
        Door::Nobody => Reply::Nobody,
        Door::Failed(_) => Reply::Declined,
    }
}

/// Windows lets only the program that had the last input take the front, so a window that is asked to come forward by another program would only flash its button. A second Cursio is
/// started by a person's act and may pass that right on to the first (`AllowSetForegroundWindow`, to any program: the first is not known by its number here), as the system's own advice
/// is for a program that asks another to show itself. Where it is refused nothing is lost: the button flashes, as it would.
#[cfg(windows)]
fn pass_on_the_front() {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn AllowSetForegroundWindow(process: u32) -> i32;
    }
    const ASFW_ANY: u32 = u32::MAX;
    // SAFETY: a call with a number that says any program; it takes no pointer and nothing is kept of it.
    unsafe {
        AllowSetForegroundWindow(ASFW_ANY);
    }
}

/// Whether the window that listens at `path` comes forward when it is asked to (`Start::Forward`): its own word that it did, and nothing else, says so. What a start does with the
/// other answers is `start_at`'s.
#[cfg(test)]
pub fn first_comes_forward_at(path: &Path) -> bool {
    matches!(asked_to_come_forward(path), Reply::Forward)
}

/// What the window says to a second Cursio that asks it to come forward: that it does, or, while it is leaving for a new build that is starting already, that it does not, so that the
/// new one is not sent away by the one that is going.
pub fn said_to_a_second(leaving: bool) -> Said {
    if leaving { Said::Refused("this window is leaving for a new build".to_string()) } else { Said::Forward }
}

/// Whether this window has begun to leave for a new build (`leaving`).
static LEAVING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// This window begins to leave for a new build that it has started (an update from the window), or stays after all (the new build could not be started): while it leaves it does not
/// come forward for a second Cursio, which is the new build.
pub fn leaving(yes: bool) {
    LEAVING.store(yes, std::sync::atomic::Ordering::SeqCst);
}

/// Whether this window is leaving for a new build.
pub fn is_leaving() -> bool {
    LEAVING.load(std::sync::atomic::Ordering::SeqCst)
}

/// The line to put to the window.
pub fn question(asked: &Asked) -> String {
    match asked {
        Asked::Open(path) => format!("open {}", encode(path)),
        Asked::Go(pane) => format!("go {pane}"),
        Asked::Show => "show".to_string(),
        Asked::Link(link) => format!("link {}", encode_link(link)),
        Asked::Dock(number) => format!("dock {number}"),
        Asked::AssistantExtra(body) => format!("assistant-extra {body}"),
        Asked::HandScope(pane) => format!("hand-scope {pane}"),
        Asked::Hand { pane, key } => format!("hand {pane} {key}"),
    }
}

/// A link as one word: every byte that is not a printable ASCII character, and the `%` that writes the others, is `%XX`, so that the address is ONE word on ONE line and arrives as it was whatever it
/// holds (a space, a line break, a quote, text that is not ASCII). The signs of an address (`:/?=&+#.-_~`) stay as they are, so a person can read the line.
fn encode_link(link: &str) -> String {
    let mut word = String::with_capacity(link.len());
    for &byte in link.as_bytes() {
        if byte.is_ascii_graphic() && byte != b'%' {
            word.push(char::from(byte));
        } else {
            word.push_str(&format!("%{byte:02X}"));
        }
    }
    word
}

/// Whether a link can be asked: the window reads a question up to `MOST_QUESTION` bytes, and a line that is cut is no question (`railstatus` answers that it is too long), for an address that is cut
/// short is another address.
pub fn link_fits(link: &str) -> bool {
    question(&Asked::Link(link.to_string())).len() < MOST_QUESTION
}

/// What a line asks, or none when it is not a question of this kind (the rail's `status` is another one's, and a line that is cut or
/// has no path in it is nobody's).
pub fn parse(line: &str) -> Option<Asked> {
    // The one question that is a word and no more.
    if line.trim() == "show" {
        return Some(Asked::Show);
    }
    let (word, rest) = line.trim().split_once(' ')?;
    let rest = rest.trim();
    match word {
        "open" if !rest.is_empty() => Some(Asked::Open(decode(rest)?)),
        "go" => rest.parse().ok().map(Asked::Go),
        "link" if !rest.is_empty() => String::from_utf8(unescape(rest)?).ok().map(Asked::Link),
        "dock" => rest.parse().ok().map(Asked::Dock),
        "assistant-extra" if line.trim_end().len() < MOST_QUESTION && !rest.contains(['\r', '\n'])
            && rest.starts_with('{') && rest.ends_with('}') => Some(Asked::AssistantExtra(rest.to_owned())),
        "hand-scope" => rest.parse().ok().map(Asked::HandScope),
        "hand" => {
            let (pane, key) = rest.split_once(' ')?;
            let key = key.trim();
            crate::assistant_hand::is_key(key).then(|| pane.parse().ok().map(|pane| Asked::Hand { pane, key: key.to_string() })).flatten()
        }
        _ => None,
    }
}

/// A path as one word: its bytes, with all but the plain ones as `%XX`.
pub fn encode(path: &Path) -> String {
    let mut word = String::new();
    for &byte in path.as_os_str().as_bytes() {
        if byte.is_ascii_alphanumeric() || b"/._-~".contains(&byte) {
            word.push(char::from(byte));
        } else {
            word.push_str(&format!("%{byte:02X}"));
        }
    }
    word
}

/// The path that `encode` made a word of. A `%` that is not followed by two hex digits is no word of ours, and so is a path that has a
/// NUL in it (no system call can name one).
pub fn decode(word: &str) -> Option<PathBuf> {
    let bytes = unescape(word)?;
    (!bytes.contains(&0)).then(|| PathBuf::from(crate::os_fs::os_str_from_bytes(&bytes).into_owned()))
}

fn unescape(word: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(word.len());
    let mut bytes = word.bytes();
    while let Some(byte) = bytes.next() {
        if byte != b'%' {
            out.push(byte);
            continue;
        }
        let (high, low) = (bytes.next()?, bytes.next()?);
        let digit = |hex: u8| char::from(hex).to_digit(16).map(|d| d as u8);
        out.push(digit(high)? * 16 + digit(low)?);
    }
    Some(out)
}

/// The folder or file that a `file:` address names, as Finder and the Dock give it (`file:///Users/me/My%20App/`): the host must be none
/// or `localhost`, a trailing `/` is dropped, and anything that is not a `file:` address of this Mac gives none.
pub fn path_of_url(url: &str) -> Option<PathBuf> {
    let rest = url.trim().strip_prefix("file://")?;
    let path = rest.strip_prefix("localhost").unwrap_or(rest);
    if !path.starts_with('/') {
        return None;
    }
    let decoded = decode(path)?;
    let text = decoded.as_os_str().as_bytes();
    let trimmed = if text.len() > 1 { text.strip_suffix(b"/").unwrap_or(text) } else { text };
    Some(PathBuf::from(crate::os_fs::os_str_from_bytes(trimmed).into_owned()))
}

/// What the window says back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Said {
    /// A tab was opened in the folder.
    Opened,
    /// The file is shown.
    Shown,
    /// The tab is in front.
    Went,
    /// The window itself came to the front, for a second Cursio that asked it to (`Asked::Show`).
    Forward,
    /// The tab is not in the window yet (the window hears of a new tab a moment after the one who made it does).
    NotYet,
    /// It was refused, in these words.
    Refused(String),
    /// The card stands over the field of the Thread, and waits for a person: this is the task that it is for (`Asked::Hand`).
    Offered(String),
    /// A rule that the person made covers the work, and it was begun: this is the task (`Asked::Hand`).
    Begun(String),
}

impl Said {
    /// The line that goes back: one line, whatever the words of a refusal were.
    pub fn line(&self) -> String {
        match self {
            Said::Opened => "opened\n".to_string(),
            Said::Shown => "shown\n".to_string(),
            Said::Went => "went\n".to_string(),
            Said::Forward => "forward\n".to_string(),
            Said::NotYet => "not yet\n".to_string(),
            Said::Refused(words) => format!("cursio: {}\n", words.split_whitespace().collect::<Vec<_>>().join(" ")),
            Said::Offered(task) => format!("offered {task}\n"),
            Said::Begun(task) => format!("begun {task}\n"),
        }
    }

    /// What a line that came back says. A line that is none of these is a refusal in its own words (the window of an older build, which
    /// does not know the question, answers that it has no answer to it).
    pub fn read(text: &str) -> Said {
        match text.trim() {
            "opened" => Said::Opened,
            "shown" => Said::Shown,
            "went" => Said::Went,
            "forward" => Said::Forward,
            "not yet" => Said::NotYet,
            other => match (other.strip_prefix("offered "), other.strip_prefix("begun ")) {
                (Some(task), _) => Said::Offered(task.trim().to_string()),
                (_, Some(task)) => Said::Begun(task.trim().to_string()),
                _ => Said::Refused(other.strip_prefix("cursio: ").unwrap_or(other).to_string()),
            },
        }
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod url_tests;
#[cfg(test)]
mod answer_tests;
#[cfg(test)]
mod link_tests;
#[cfg(test)]
mod hand_tests;
#[cfg(test)]
mod dock_tests;
#[cfg(all(test, windows))]
mod windows_tests;

#[cfg(test)]
#[test]
fn assistant_extra_preserves_one_bounded_json_object() {
    let ask = Asked::AssistantExtra(r#"{"pane":7,"action":{"remember":{"text":"a b\nc"}}}"#.into());
    assert_eq!(parse(&question(&ask)), Some(ask));
    for bad in ["assistant-extra", "assistant-extra []", "assistant-extra {", "assistant-extra {}\nshow {}"] {
        assert_eq!(parse(bad), None);
    }
    assert_eq!(parse(&format!("assistant-extra {{{}}}", " ".repeat(MOST_QUESTION))), None);
}
