//! The `cursio://` links (`b3637`): an address that a page, a message or a README holds, handed to the app by the system (`open_paths`) and read here into
//! what the window may do for it. Seven acts are known. `cursio://prompt?text=WORDS` puts words on the line of a new Thread (with `&agent=KEY`, b2578, a Thread of that agent), `cursio://review?url=ADDRESS`
//! puts there the words that ask for the review of a pull request on GitHub (the address is the page of the pull request), and
//! `cursio://mcp?name=NAME&command=PROGRAM+WORDS` (or `url=ADDRESS` for a server that is reached) fills the form that adds an MCP server to the library of Customize.
//! `cursio://thread?agent=KEY&session=ID` (b3588, with `&message=N` for the N-th message of the person, b3634) goes back to a Thread that the person already has: it is the link
//! that `Copy link to this Thread` makes, and it sends nothing. `cursio://settings/PAGE/ROW` (b3477) opens the settings at a row: it is the link that `Copy link` on a
//! found row of the settings makes, and it shows a row and changes nothing; with no page (`cursio://settings`) it opens the settings where they stand, as the menu's Settings does, and
//! `cursio://diagnostics` (b5156) opens them at the page that says what Cursio finds on this computer. `cursio://open?folder=PATH` (b2578) opens a folder of this computer as a tab, as `cursio PATH` does, and never one that is
//! not there. A command line and the launcher of a PC hand a link to the window too (`open_door::Asked::Link`), so a link pressed in a browser or a tracker works where the system does not hand it over.
//!
//! A link is written by a stranger and pressed by a person who may not have read it, so a link never does what the person has not seen: nothing is sent to an
//! agent, nothing is run and nothing is saved. The words land on the line of a Thread that the link opens, and a server lands in the form that adds it, to be read,
//! changed and sent or added (or not) by the person.
//! What is read is strict for the same reason: the whole address is bounded; a field that is given twice is refused (the first and the last would be two
//! readings of one link); words that hide something (a control character, the marks that turn a line round, the invisible letters that spell a second message
//! that only an agent reads) are refused; and a link that asks for anything but the acts above is refused with a sentence, never guessed at.
//!
//! What the Services menu of another program hands over (`services.rs`: the words that a person selected, the files that a person picked) is no link but takes the same road and is read as strictly:
//! `selection` has the bounds and the refusals of a prompt's words, and `files` keeps the paths that the addresses name. Neither sends, runs or saves anything.

use crate::issue_ref::ref_of_url;
use crate::open_door::path_of_url;
use crate::sessions::{Product, valid_session_id};
use std::path::PathBuf;

/// The scheme of the addresses (`cursio://...`), as the app tells the system it takes.
pub const SCHEME: &str = "cursio";

/// The most characters that the words of a prompt hold.
pub const MOST_TEXT: usize = 8_000;

/// The most characters that a line of the form of a server holds (the program and its words, the address, the environment).
pub const MOST_LINE: usize = 2_000;

/// The most characters that the path of a folder holds (`cursio://open?folder=PATH`): longer than any that a Mac or a PC takes, so one that goes past it is a mistake or an attack.
pub const MOST_FOLDER: usize = 1_024;

/// The longest link that is read, in bytes: room for `MOST_TEXT` letters that are each written as an escape of three bytes (`%E2%9C%93`, nine bytes) and for
/// the rest of the address. One over this is a mistake or an attack, and is refused before any of it is read.
const MOST_LINK: usize = 100_000;

/// What a link, or the Services menu of another program, asks the window to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Link {
    /// These words go on the line of a new Thread. Nothing is sent.
    Prompt(String),
    /// A pull request on GitHub to be reviewed: the words that ask for it go on the line of a new Thread, as a prompt's do.
    Review { owner: String, repo: String, number: u64 },
    /// An MCP server for the library of Customize: the three lines of the form that adds one (its name; the program and its words, or the address; the environment or
    /// the headers). Nothing is added or started: the form is filled, and the person adds it.
    Server { name: String, first: String, second: String },
    /// A Thread that the person has already, told by its agent (the key of one that keeps sessions) and its session, and the N-th message of the person in it (from 1) where the link names one.
    /// The session is gone back to as a row of the sessions is; nothing is sent.
    Thread { agent: String, session: String, message: Option<usize> },
    /// A setting of Cursio's own (`cursio://settings/terminal/line-height`, b3477): the whole address, which the settings read as a page and a row (`SettingsView::show_link`). The window
    /// opens the settings there; nothing is changed, sent or run.
    Settings(String),
    /// A folder of this computer to open as a tab (`cursio://open?folder=PATH`, b2578), its whole path as the link wrote it, as `cursio PATH` opens one. The window looks at the folder before anything is
    /// opened: a path that is not a folder is refused in a sentence, and a link never makes one.
    Folder(String),
    /// These words go on the line of a new Thread of this agent (`cursio://prompt?agent=KEY&text=WORDS`, b2578): the key of one of the agents that keep sessions, as `thread` takes it. Nothing is sent.
    AgentPrompt { agent: String, text: String },
    /// Files that a person picked in another program's Services menu (`files`): a new Thread opens and they go along with the next message, as files that were dropped on it do. Nothing is sent.
    Files(Vec<PathBuf>),
}

/// Why a link of ours was not taken. The window says it in a sentence (`Workspace::open_link`); none of them says what the stranger wrote.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// A link that is not whole: no `//` after the scheme, a `%` that is not followed by two digits, or bytes that are not text.
    Malformed,
    /// Longer than `MOST_LINK`.
    TooLong,
    /// Asks for something other than the acts above.
    Unknown,
    /// A prompt with no words.
    NoText,
    /// A prompt of more than `MOST_TEXT` characters.
    TooMuchText,
    /// Words that hide something from the person who reads them.
    Hidden,
    /// A review of something that is not a pull request on github.com.
    NotAPullRequest,
    /// A server that is given no program to start and no address to reach, or both, or an address that is not a web address.
    NoServer,
    /// A server with no name, or one that the library cannot keep things under (`library::check_name`).
    BadName,
    /// A Thread that is not told by an agent that keeps sessions and a session that a command line may take, or a message that is not a whole number from one.
    NotAThread,
    /// A folder that is not given as a whole path of this computer (`cursio://open?folder=PATH`): none, a name or `~` or `..`, a share of another computer, or more than `MOST_FOLDER` characters.
    NotAFolder,
    /// A prompt that names an agent that Cursio does not know (`agent=KEY`).
    NotAnAgent,
    /// Selected words with nothing in them but blanks.
    NoSelection,
    /// Selected words of more than `MOST_TEXT` characters.
    TooMuchSelection,
    /// Selected words that hide something from the person who reads them.
    HiddenSelection,
    /// Addresses of which none names a file or a folder of this Mac.
    NoFiles,
}

/// What the system's hand-over leaves for the window: a link that can be done, or the reason that it cannot.
pub type Handed = Result<Link, Refusal>;

/// Reads an address that the system handed over. None when it is not one of ours (another scheme: a folder or a page that the system gave), and for one of
/// ours either the link or the reason that it was refused.
pub fn parse(url: &str) -> Option<Handed> {
    let (scheme, rest) = url.trim().split_once(':')?;
    scheme.eq_ignore_ascii_case(SCHEME).then(|| read(rest))
}

impl Link {
    /// The words that go on the line of the Thread that the link opens; none for a link that opens no Thread. A review names the pull request whole, with the repository,
    /// for it need not be the project that the Thread is in; it ends with a line break so that what the person adds starts on a line of its own.
    pub fn line(&self) -> Option<String> {
        match self {
            Link::Prompt(text) => Some(text.clone()),
            Link::Review { owner, repo, number } => {
                Some(format!("Review pull request {owner}/{repo}#{number}: https://github.com/{owner}/{repo}/pull/{number}\n"))
            }
            Link::AgentPrompt { text, .. } => Some(text.clone()),
            Link::Server { .. } | Link::Thread { .. } | Link::Settings(_) | Link::Folder(_) | Link::Files(_) => None,
        }
    }
}

/// The words that a person selected in another program and gave to Cursio's Services menu (`Ask the agent in Cursio`): they go on the line of a new Thread as a prompt's words do, and
/// are bounded and refused as those are. Blanks around them are not kept, and words of several lines end with a line break, so that what the person adds starts on a line of its own.
pub fn selection(text: &str) -> Handed {
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let text = text.trim();
    if text.is_empty() {
        return Err(Refusal::NoSelection);
    }
    if text.chars().count() > MOST_TEXT {
        return Err(Refusal::TooMuchSelection);
    }
    if text.chars().any(hides) {
        return Err(Refusal::HiddenSelection);
    }
    Ok(Link::Prompt(if text.contains('\n') { format!("{text}\n") } else { text.to_string() }))
}

/// The most paths that the Services menu's files are kept to: a Thread's field takes eight (`chat_ui::MOST_FILES`), so a list of thousands is never carried to the window.
pub const MOST_FILES: usize = 64;

/// The files that a person picked in another program and gave to Cursio's Services menu (`Attach to a Cursio Thread`), told by their `file:` addresses. What is not a path of this Mac is left
/// out; a folder stays in the list, and the Thread's own attaching leaves it out, as it does for a folder that was dropped. Each path is kept once, up to `MOST_FILES`.
pub fn files(urls: &[String]) -> Handed {
    let mut paths: Vec<PathBuf> = Vec::new();
    for path in urls.iter().filter_map(|url| path_of_url(url)) {
        if paths.len() == MOST_FILES {
            break;
        }
        if !paths.contains(&path) {
            paths.push(path);
        }
    }
    if paths.is_empty() {
        return Err(Refusal::NoFiles);
    }
    Ok(Link::Files(paths))
}

/// What follows `cursio:` in a link of ours.
fn read(rest: &str) -> Handed {
    if rest.len() > MOST_LINK {
        return Err(Refusal::TooLong);
    }
    let rest = rest.strip_prefix("//").ok_or(Refusal::Malformed)?;
    // A fragment (`#...`) belongs to the page that made the link; it says nothing to the window.
    let rest = rest.split('#').next().unwrap_or_default();
    let (act, query) = rest.split_once('?').unwrap_or((rest, ""));
    let fields = fields(query)?;
    let act = act.trim_end_matches('/');
    match act.to_ascii_lowercase().as_str() {
        "prompt" => prompt(&fields),
        "review" => review(&fields),
        "mcp" => server(&fields),
        "thread" => thread(&fields),
        "open" => open(&fields),
        lower if lower == "settings" || lower.starts_with("settings/") => settings(act),
        "diagnostics" => Ok(diagnostics()),
        _ => Err(Refusal::Unknown),
    }
}

/// `cursio://settings/PAGE/ROW` (b3477): kept whole, as the settings read it (`row_link::parse`: the page that scripts know by its name, the row by its English title in lower case with dashes),
/// so that what is not a page or a row of theirs opens nothing there. All that is asked here is that the address is short and hides nothing.
fn settings(act: &str) -> Handed {
    if act.len() > MOST_LINE {
        return Err(Refusal::TooLong);
    }
    if act.chars().any(hides) {
        return Err(Refusal::Hidden);
    }
    // The word that names the act is written in lower case, as the settings read it; the page and the row after it are theirs to read.
    Ok(Link::Settings(format!("{SCHEME}://settings{}", &act["settings".len()..])))
}

/// `cursio://diagnostics` (b5156, after Rex Beta's URL for Open Diagnostics): the link of the settings' own Diagnostics page, so that it is read, carried and opened as every link of the settings is and
/// shows what the page shows (agents, session server, logs, plugins) and changes nothing. It takes no words: what follows the act is none of its business. A link that would start or stop the session server is
/// not one of ours, for a link is pressed by a person who has not read it and that server holds the person's panes.
fn diagnostics() -> Link {
    Link::Settings(format!("{SCHEME}://settings/diagnostics"))
}

/// `cursio://prompt?text=WORDS`, and `&agent=KEY` for a Thread of that agent (b2578): the key is read as `thread` reads it, and one that no agent has is refused for that. No key, or an empty one, is
/// the plain prompt, which a new Thread takes the agent for.
fn prompt(fields: &[(String, String)]) -> Handed {
    let text = field(fields, "text").unwrap_or_default().replace("\r\n", "\n");
    let text = text.trim();
    if text.is_empty() {
        return Err(Refusal::NoText);
    }
    if text.chars().count() > MOST_TEXT {
        return Err(Refusal::TooMuchText);
    }
    if text.chars().any(hides) {
        return Err(Refusal::Hidden);
    }
    let Some(agent) = field(fields, "agent").map(str::trim).filter(|agent| !agent.is_empty()) else {
        return Ok(Link::Prompt(text.to_string()));
    };
    let product = Product::all().iter().copied().find(|product| product.key().eq_ignore_ascii_case(agent)).ok_or(Refusal::NotAnAgent)?;
    Ok(Link::AgentPrompt { agent: product.key().to_string(), text: text.to_string() })
}

/// `cursio://review?url=https://github.com/OWNER/REPO/pull/NUMBER`: the address is read as the rest of the window reads one (`issue_ref::ref_of_url`: github.com
/// and no other host, whole names, a number), and an issue is not a pull request.
fn review(fields: &[(String, String)]) -> Handed {
    let each = field(fields, "url").and_then(ref_of_url).filter(|each| each.pull).ok_or(Refusal::NotAPullRequest)?;
    Ok(Link::Review { owner: each.owner, repo: each.repo, number: each.number })
}

/// `cursio://mcp?name=NAME&command=PROGRAM+WORDS` or `...&url=https://ADDRESS`, and `env=NAME%3DVALUE+...` where the server wants it. The three lines are those of the form
/// that adds a server (`SettingsView::fill_server_form`), so they are what its own Add reads: a name that the library keeps things under; a program and its words, or a
/// web address, and not both; the environment or headers as it takes them. Each is one plain line, within bounds.
fn server(fields: &[(String, String)]) -> Handed {
    let name = field(fields, "name").unwrap_or_default().trim();
    if crate::library::check_name(name).is_err() {
        return Err(Refusal::BadName);
    }
    let first = match (field(fields, "command"), field(fields, "url")) {
        (Some(program), None) => program.trim(),
        (None, Some(address)) => {
            let address = address.trim();
            // As the form reads it: only the lower case scheme makes the line an address (any other is taken for a program).
            let web = address.starts_with("https://") || address.starts_with("http://");
            if !web || address.contains(char::is_whitespace) {
                return Err(Refusal::NoServer);
            }
            address
        }
        _ => return Err(Refusal::NoServer),
    };
    if first.is_empty() {
        return Err(Refusal::NoServer);
    }
    let second = field(fields, "env").unwrap_or_default().trim();
    for line in [name, first, second] {
        if line.chars().count() > MOST_LINE {
            return Err(Refusal::TooMuchText);
        }
        if line.chars().any(|ch| hides(ch) || matches!(ch, '\n' | '\t')) {
            return Err(Refusal::Hidden);
        }
    }
    Ok(Link::Server { name: name.to_string(), first: first.to_string(), second: second.to_string() })
}

/// The most bytes that a session's number holds: the longest that the agents write is a few dozen.
const MOST_ID: usize = 128;

/// `cursio://thread?agent=KEY&session=ID` and `&message=N` (b3588, b3634): the agent is the key of one that keeps sessions (`claude`, `codex` ... as `Product::key` writes it), the session is a
/// plain identifier that a command line may take (`valid_session_id`: letters, digits, `-` and `_`; no path, no flag, no blank), and the message is the N-th of the person's in it, a whole
/// number from one. What is read goes back to a Thread that the person has; it carries no words.
fn thread(fields: &[(String, String)]) -> Handed {
    let agent = field(fields, "agent").unwrap_or_default().trim();
    let session = field(fields, "session").unwrap_or_default().trim();
    let product = Product::all().iter().copied().find(|product| product.key().eq_ignore_ascii_case(agent)).ok_or(Refusal::NotAThread)?;
    if session.len() > MOST_ID || !valid_session_id(session) {
        return Err(Refusal::NotAThread);
    }
    let message = match field(fields, "message").map(str::trim) {
        None => None,
        Some(number) if !number.is_empty() && number.chars().all(|digit| digit.is_ascii_digit()) => {
            Some(number.parse::<usize>().ok().filter(|number| *number >= 1).ok_or(Refusal::NotAThread)?)
        }
        Some(_) => return Err(Refusal::NotAThread),
    };
    Ok(Link::Thread { agent: product.key().to_string(), session: session.to_string(), message })
}

/// The link that goes back to a Thread: `cursio://thread?agent=KEY&session=ID` (b3588), what `Copy link to this Thread` puts on the clipboard. None where the agent keeps no sessions or the session is
/// not a plain identifier, for such a link would not be read back (`thread`). What is let through has nothing in it that an address escapes, so both are written as they are.
pub fn thread_link(agent: &str, session: &str) -> Option<String> {
    let product = Product::all().iter().copied().find(|product| product.key() == agent)?;
    (session.len() <= MOST_ID && valid_session_id(session)).then(|| format!("{SCHEME}://thread?agent={}&session={session}", product.key()))
}

/// `cursio://open?folder=PATH` (b2578): the path of a folder of this computer, written in full the way the system writes one (from the root, or on a drive) and as an address writes its characters
/// (`%2F` for `/`, `%20` or `+` for a space). Only the path is read here: that it is whole, so that no link can name "the folder the window happens to be in"; that it is short, on one line and hides
/// nothing; and that it is no share of another computer (a path that begins with two separators), which the system signs in to the moment the window looks at it, so a link never reaches one. A `~` is not
/// worked out: a link is made for one person's computer, with the path as that person has it. That a folder is there is the window's to see, and a link never makes one.
fn open(fields: &[(String, String)]) -> Handed {
    let path = field(fields, "folder").unwrap_or_default().trim();
    if path.chars().any(|ch| hides(ch) || matches!(ch, '\n' | '\t')) {
        return Err(Refusal::Hidden);
    }
    let share = path.starts_with("\\\\") || path.starts_with("//");
    if path.is_empty() || share || path.chars().count() > MOST_FOLDER || !std::path::Path::new(path).is_absolute() {
        return Err(Refusal::NotAFolder);
    }
    Ok(Link::Folder(path.to_string()))
}

/// The fields of a query, each decoded, with the names in lower case. A name that comes twice makes the link unreadable (`Refusal::Malformed`).
fn fields(query: &str) -> Result<Vec<(String, String)>, Refusal> {
    let mut found: Vec<(String, String)> = Vec::new();
    for pair in query.split('&').filter(|pair| !pair.is_empty()) {
        let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
        let name = decode(name)?.to_ascii_lowercase();
        if found.iter().any(|(seen, _)| *seen == name) {
            return Err(Refusal::Malformed);
        }
        found.push((name, decode(value)?));
    }
    Ok(found)
}

fn field<'a>(fields: &'a [(String, String)], name: &str) -> Option<&'a str> {
    fields.iter().find(|(found, _)| found == name).map(|(_, value)| value.as_str())
}

/// A part of a query as the words it stands for: `%XX` is the byte, a `+` is a space (as a form writes one), and the bytes must be UTF-8.
fn decode(part: &str) -> Result<String, Refusal> {
    let bytes = part.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        match bytes[at] {
            b'%' => {
                let digits = bytes.get(at + 1..at + 3).ok_or(Refusal::Malformed)?;
                let digit = |byte: u8| char::from(byte).to_digit(16).ok_or(Refusal::Malformed);
                out.push(u8::try_from(digit(digits[0])? * 16 + digit(digits[1])?).map_err(|_| Refusal::Malformed)?);
                at += 3;
            }
            b'+' => {
                out.push(b' ');
                at += 1;
            }
            byte => {
                out.push(byte);
                at += 1;
            }
        }
    }
    String::from_utf8(out).map_err(|_| Refusal::Malformed)
}

/// Whether a character would hide something from a person who reads the words: a control character other than the line break and the tab; a mark that turns the
/// order of a line round (`U+202A` to `U+202E`, `U+2066` to `U+2069`); a letter with no shape (the zero-width space, the word joiner, the byte order mark); or one
/// of the tag characters (`U+E0000` to `U+E007F`), which an agent reads as a second message that the person never sees.
fn hides(ch: char) -> bool {
    (ch.is_control() && !matches!(ch, '\n' | '\t'))
        || matches!(ch, '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}' | '\u{200B}' | '\u{2060}' | '\u{FEFF}' | '\u{E0000}'..='\u{E007F}')
}
