//! `cursio screen`: the screen, for an agent to see and work like a person does.
//!
//! The windows that are on it, a picture of one of them, and the mouse and
//! the keyboard, for real: what terminals and browsers cannot reach, an app
//! of macOS can. That is a lot of power, so it is held back in these ways:
//!
//! - macOS asks the user for it, once for each of Screen Recording (pictures
//!   of the windows of other apps) and Accessibility (the mouse and the
//!   keyboard), and until he says yes nothing here works. `cursio screen check`
//!   says how it stands; with `--ask` it has macOS ask.
//! - A picture is of one window, never of the whole screen.
//! - `--only APP` keeps a command to the windows (and the app in front) of
//!   those apps, and refuses anything else.
//! - What is done with the mouse and the keyboard is written to `screen.log`
//!   (not the words that were typed), for the user to see: `cursio screen log`.

use crate::control::Args;
use std::path::{Path, PathBuf};

mod tree;
pub mod ocr;
// The adapter of window control for Windows (`screen/attended_win.rs`). A PC runs it for the list of the windows that a person may choose from and for the one window that it lends to be looked
// at; what it has no backend for, and what is not reached from the program yet (`attended_win::OFFERED`), is only read by its tests. Everywhere else it is built for the tests alone.
#[cfg(any(test, windows))]
#[cfg_attr(not(test), allow(dead_code, unused_imports))]
pub mod attended_win;
use tree::{AxNode, MOST_TREE_DEPTH, TreeSnapshot};
// The deny-by-default policy for every action an agent takes on a person's screen (`screen/attended_guard.rs`). The host asks it through `attended_host`; what that does not reach yet is only read by its tests.
#[cfg_attr(not(test), allow(dead_code, unused_imports))]
pub mod attended_guard;
pub mod attended_visual;
pub mod attended_trace;
pub mod doctor;

// Attended window control: the one lease of the desktop, its controller, and the version-1 boundary that every adapter speaks (`screen/attended.rs`).
// Nothing is lent until the host installs the one controller, so until then every door of it is closed.
pub mod attended;
/// What the agent of a Thread may ask of a window that a person has given it, and what it
/// is told back: with no core connected every ask is refused, and the host (`attended_host`)
/// connects the controller to it.
#[cfg_attr(not(test), allow(dead_code, unused_imports))]
pub mod attended_agent;
/// The joins of the core's assembly (`attended::Live`) to the adapters of the agent and of this system, and to the Thread's own strip (`attended_ui`). Nothing opens the assembly
/// until a person has switched window control on.
#[cfg_attr(not(test), allow(dead_code, unused_imports))]
pub mod attended_host;

// The proof of it against an app that is not Cursio: a fixture in two builds, a stand-in for the agent, and that controller as it is (`screen/attended_proof.rs`).
#[cfg(test)]
mod attended_proof;

// What the Thread shows and asks while an agent is shown the screen: plain data, no window and no capture in it.
pub mod attended_ui;

/// What `cursio screen --help` says. It is one text for every system: it names `attended`, which only a Unix has (`dispatch`), and the commands that only a Mac can do (anywhere else they answer `MACOS_ONLY`).
/// A program of Windows is not asked at all: `main` ends the verb with 3 before this module is read (`windows_not_yet`), and the help of Windows leaves the verb out (`win_help`).
pub const USAGE: &str = "\
usage: cursio screen windows [--app NAME] [--all] [--json]
                              the windows on the screen, front to back
       cursio screen doctor [--json]
                              check screen access and readiness
       cursio screen trace list|show <id>|clean [--json]
                              inspect or remove saved session traces
       cursio screen front    the app that is in front
       cursio screen shot (--window ID | --app NAME) [-o FILE | --out FILE] [--native]
                              a picture of one window (never of the whole screen)
       cursio screen tree (--window ID | --app NAME) [--depth N]
                              the elements of one window with [ref] numbers
       cursio screen press REF [--window ID]
                              press element [ref] from the last `screen tree`
       cursio screen click (X Y | --ref REF) [--window ID] [--right] [--double] [--hid]
       cursio screen move X Y [--window ID] [--hid]
       cursio screen drag X1 Y1 X2 Y2 [--window ID] [--hid]
       cursio screen scroll X Y LINES [--window ID] [--hid]
                              the mouse: X and Y are points of the screen, or with
                              --window of that window (as in its picture); LINES
                              to scroll down (negative: up)
       cursio screen type [--window ID] [--hid] [--] TEXT...
                              type text, to a window or to whatever has the keyboard
                              (TEXT of - is read from standard input)
       cursio screen key [--window ID] [--hid] KEY...
                              press keys: cmd-s, enter, esc, tab, up, down, f5, ...
       cursio screen check [--ask]
                              whether macOS lets this read the screen and work the
                              mouse and keyboard; --ask has it ask the user
       cursio screen log [-n LINES]
                              what was done with the mouse and keyboard
       cursio screen attended [--help]
                              one call of window control, from the pane of the Thread that was
                              lent a window: the arguments of the tool as one JSON object on
                              standard input, the answer as one line. It works only while the
                              person has said Go in that Thread; --help says what the tool
                              is and what it takes, and calls nothing
       --only APP[,APP]       with any of them: only the windows of these apps, and
                              only while one of them is in front, or it is refused
       --hid                  post to the global HID stream (moves the mouse cursor)
                              instead of directly to the target window's process
";

/// Said when what is wanted is not for this computer.
#[cfg(not(target_os = "macos"))]
const MACOS_ONLY: &str = "the screen tools are for macOS only";

/// The most that is typed in one go.
const MOST_TYPED: usize = 20_000;

/// What a person says to the Thread, or types, read as a word for the screen or not. It asks and never does: the Thread's ears (`attended::Ears`) put the words to it through the one controller
/// (`Controller::hear`), and the voice of a conversation, a dictation and the keyboard all reach it the same way.
pub mod attended_voice;

/// Said when a mouse or keyboard command would land in a window of Cursio itself.
pub const OWN_WINDOW_REFUSAL: &str =
    "Cursio will not click or type into its own window: say what you want in the Thread";

/// The bundle identifier of the Cursio app on macOS.
const CURSIO_BUNDLE_ID: &str = "dev.cursio.terminal";

// ---- what is on the screen -----------------------------------------------------------------

/// A window, as the system lists it; the points are those of the screen, with
/// the corner of the main display at 0,0 and y going down.
#[derive(Clone, Debug, PartialEq)]
pub struct Window {
    pub id: u32,
    pub pid: i32,
    pub app: String,
    pub title: String,
    pub layer: i32,
    pub alpha: f64,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Window {
    fn holds(&self, x: f64, y: f64) -> bool {
        x >= self.x && x < self.x + self.width && y >= self.y && y < self.y + self.height
    }

    /// Whether a person could see it: not clear glass, not a speck.
    fn visible(&self) -> bool {
        self.alpha > 0.05 && self.width >= 4.0 && self.height >= 4.0
    }

    /// What the window server itself keeps on the screen (the cursor, the
    /// backdrop): nobody's windows. The menu bar is its, but is one.
    fn is_the_systems(&self) -> bool {
        self.app == "Window Server" && self.title != "Menubar"
    }
}

/// A program as a list of windows knew it when the list was made: its number and when it began, in microseconds since 1970 (none where the system would not say). A number is given to another
/// program when one ends, so the number alone does not name a program, and a list that is older than the program behind a window by the time a person presses it would show the wrong one.
/// A list keeps this beside each window and never in `Window`, which is what `cursio screen windows` prints.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Program {
    pub pid: i32,
    pub started: Option<u64>,
}

/// The window that is at a point, in front: the first of the list (which is
/// front to back) that has it.
fn at(windows: &[Window], x: f64, y: f64) -> Option<&Window> {
    windows.iter().find(|window| window.visible() && window.holds(x, y) && !window.is_the_systems())
}

/// The app that has the keyboard.
#[derive(Clone, Debug, PartialEq)]
pub struct Front {
    pub name: String,
    pub bundle: Option<String>,
    pub pid: Option<i32>,
}

/// Whether an app is one of those that a command is kept to. Names are not
/// told apart by case; the bundle identifier (com.example.app) does as well.
fn is_among(only: &[String], name: &str, bundle: Option<&str>) -> bool {
    only.iter().any(|one| one.eq_ignore_ascii_case(name) || bundle.is_some_and(|bundle| one.eq_ignore_ascii_case(bundle)))
}

fn is_cursio_name_or_bundle(name: &str, bundle: Option<&str>) -> bool {
    name.trim().eq_ignore_ascii_case("cursio")
        || bundle.is_some_and(|bundle| bundle.trim().eq_ignore_ascii_case(CURSIO_BUNDLE_ID))
}

/// Whether a window on the screen belongs to Cursio itself (this process, or a
/// Cursio window process).
fn is_cursio_window(window: &Window, own_pid: i32) -> bool {
    (own_pid > 0 && window.pid == own_pid) || is_cursio_name_or_bundle(&window.app, None)
}

/// Whether the app that has the keyboard is Cursio itself.
fn is_cursio_front(front: &Front, own_pid: i32) -> bool {
    (own_pid > 0 && front.pid == Some(own_pid))
        || is_cursio_name_or_bundle(&front.name, front.bundle.as_deref())
}

/// The apps `--only` names.
fn only_of(args: &Args) -> Vec<String> {
    args.option(&["--only"])
        .map(|list| list.split(',').map(|one| one.trim().to_string()).filter(|one| !one.is_empty()).collect())
        .unwrap_or_default()
}

/// What `lsappinfo info` says of the app in front.
#[cfg(any(target_os = "macos", any(test, test_support)))]
fn parse_front(told: &str) -> Option<Front> {
    let mut front = Front { name: String::new(), bundle: None, pid: None };
    for line in told.lines() {
        let Some((key, value)) = line.trim().split_once('=') else { continue };
        let key = key.trim_matches('"');
        let value = value.trim().trim_matches('"');
        match key {
            "LSDisplayName" => front.name = value.to_string(),
            "CFBundleIdentifier" => front.bundle = Some(value.to_string()).filter(|bundle| !bundle.is_empty()),
            "pid" => front.pid = value.parse().ok(),
            _ => {}
        }
    }
    (!front.name.is_empty()).then_some(front)
}

// ---- where the mouse goes ----------------------------------------------------------------------

/// A point of the screen, and the window it was said to be a point of.
#[derive(Debug, PartialEq)]
struct Aim {
    x: f64,
    y: f64,
    window: Option<Window>,
}

/// The point on the screen that is meant; with a window, it is a point of
/// that window, as in its picture.
fn aim(windows: &[Window], window: Option<u32>, x: f64, y: f64) -> Result<Aim, String> {
    let Some(id) = window else { return Ok(Aim { x, y, window: None }) };
    let window = windows
        .iter()
        .find(|window| window.id == id)
        .ok_or_else(|| format!("there is no window {id} on the screen (`cursio screen windows`)"))?;
    if x < 0.0 || y < 0.0 || x >= window.width || y >= window.height {
        return Err(format!(
            "{},{} is outside window {id}, which is {}x{} points",
            points(x),
            points(y),
            points(window.width),
            points(window.height)
        ));
    }
    Ok(Aim { x: window.x + x, y: window.y + y, window: Some(window.clone()) })
}

/// Says no, if the point is not where the command may act: where it would land
/// in Cursio's own window, where the window that was named is covered by
/// another, or where no app of `only` is.
#[cfg(any(test, test_support))]
fn allow_point(windows: &[Window], only: &[String], aim: &Aim) -> Result<(), String> {
    allow_point_for(windows, only, aim, std::process::id() as i32)
}

fn allow_point_for(windows: &[Window], only: &[String], aim: &Aim, own_pid: i32) -> Result<(), String> {
    if let Some(wanted) = &aim.window
        && is_cursio_window(wanted, own_pid)
    {
        return Err(OWN_WINDOW_REFUSAL.to_string());
    }
    let top = at(windows, aim.x, aim.y);
    if top.is_some_and(|top| is_cursio_window(top, own_pid)) {
        return Err(OWN_WINDOW_REFUSAL.to_string());
    }
    if let Some(wanted) = &aim.window {
        match top {
            Some(top) if top.id == wanted.id => {}
            Some(top) => {
                return Err(format!(
                    "that place in window {} ({}) is covered by a window of {}; bring it to the front first",
                    wanted.id, wanted.app, top.app
                ));
            }
            None => return Err(format!("window {} cannot be seen there", wanted.id)),
        }
    }
    if !only.is_empty() {
        match top {
            Some(top) if is_among(only, &top.app, None) => {}
            Some(top) => {
                return Err(format!(
                    "that place is of a window of {}, and this is kept to {}",
                    top.app,
                    only.join(", ")
                ));
            }
            None => return Err(format!("no window of {} is at that place", only.join(", "))),
        }
    }
    Ok(())
}

/// How an event is delivered to macOS: posted directly to the target window's
/// process (`CGEventPostToPid`) so the person's hardware mouse cursor does not
/// move, or posted to the global HID event tap (`CGEventTapLocation::HID`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Delivery {
    Process(i32),
    Hid,
}

/// What a mouse, scroll or keyboard command aims at when choosing whether it
/// can post directly to a process.
#[derive(Clone, Copy, Debug)]
enum Target<'a> {
    Window(&'a Window),
    Point(f64, f64),
    Front(Option<&'a Front>),
}

/// Chooses `Delivery::Process(pid)` when the target window or process is known
/// and `--hid` was not asked for, or `Delivery::Hid` when `--hid` is set or no
/// target process is known.
fn choose_delivery(windows: &[Window], target: Target<'_>, hid: bool) -> Delivery {
    if hid {
        return Delivery::Hid;
    }
    let window = match target {
        Target::Window(window) => Some(window),
        Target::Point(x, y) => at(windows, x, y),
        Target::Front(front) => {
            if let Some(front) = front {
                if let Some(pid) = front.pid.filter(|pid| *pid > 0) {
                    return Delivery::Process(pid);
                }
                windows
                    .iter()
                    .find(|window| window.visible() && window.layer == 0 && window.app.eq_ignore_ascii_case(&front.name))
            } else {
                None
            }
        }
    };
    match window {
        Some(window) if window.pid > 0 && window.app != "Window Server" => Delivery::Process(window.pid),
        _ => Delivery::Hid,
    }
}

fn aim_delivery(windows: &[Window], aim: &Aim, hid: bool) -> Delivery {
    match &aim.window {
        Some(window) => choose_delivery(windows, Target::Window(window), hid),
        None => choose_delivery(windows, Target::Point(aim.x, aim.y), hid),
    }
}

// ---- what is typed -----------------------------------------------------------------------------

/// A key with the keys that are held while it is pressed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Key {
    pub code: u16,
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
    pub cmd: bool,
}

/// The keys by name, with the code of the physical key of an ANSI keyboard (a
/// code is of the key, not of the letter it has in a layout).
const KEYS: &[(&str, u16)] = &[
    ("a", 0),
    ("s", 1),
    ("d", 2),
    ("f", 3),
    ("h", 4),
    ("g", 5),
    ("z", 6),
    ("x", 7),
    ("c", 8),
    ("v", 9),
    ("b", 11),
    ("q", 12),
    ("w", 13),
    ("e", 14),
    ("r", 15),
    ("y", 16),
    ("t", 17),
    ("1", 18),
    ("2", 19),
    ("3", 20),
    ("4", 21),
    ("6", 22),
    ("5", 23),
    ("=", 24),
    ("9", 25),
    ("7", 26),
    ("-", 27),
    ("8", 28),
    ("0", 29),
    ("]", 30),
    ("o", 31),
    ("u", 32),
    ("[", 33),
    ("i", 34),
    ("p", 35),
    ("enter", 36),
    ("l", 37),
    ("j", 38),
    ("'", 39),
    ("k", 40),
    (";", 41),
    ("\\", 42),
    (",", 43),
    ("/", 44),
    ("n", 45),
    ("m", 46),
    (".", 47),
    ("tab", 48),
    ("space", 49),
    ("`", 50),
    ("backspace", 51),
    ("esc", 53),
    ("f17", 64),
    ("f18", 79),
    ("f19", 80),
    ("f20", 90),
    ("f5", 96),
    ("f6", 97),
    ("f7", 98),
    ("f3", 99),
    ("f8", 100),
    ("f9", 101),
    ("f11", 103),
    ("f13", 105),
    ("f16", 106),
    ("f14", 107),
    ("f10", 109),
    ("f12", 111),
    ("f15", 113),
    ("help", 114),
    ("home", 115),
    ("pageup", 116),
    ("delete", 117),
    ("f4", 118),
    ("end", 119),
    ("f2", 120),
    ("pagedown", 121),
    ("f1", 122),
    ("left", 123),
    ("right", 124),
    ("down", 125),
    ("up", 126),
];

/// Other names the keys are called.
const ALIASES: &[(&str, &str)] = &[
    ("return", "enter"),
    ("escape", "esc"),
    ("bs", "backspace"),
    ("del", "delete"),
    ("forwarddelete", "delete"),
    ("pgup", "pageup"),
    ("pgdn", "pagedown"),
    ("equal", "="),
    ("equals", "="),
    ("plus", "="),
    ("+", "="),
    ("minus", "-"),
    ("dash", "-"),
    ("quote", "'"),
    ("semicolon", ";"),
    ("backslash", "\\"),
    ("comma", ","),
    ("slash", "/"),
    ("period", "."),
    ("dot", "."),
    ("grave", "`"),
    ("backtick", "`"),
];

fn code_of(name: &str) -> Option<u16> {
    let name = ALIASES.iter().find(|(alias, _)| *alias == name).map_or(name, |(_, key)| *key);
    KEYS.iter().find(|(key, _)| *key == name).map(|(_, code)| *code)
}

/// Whether a key types a character (and might be a part of a password).
fn is_character(code: u16) -> bool {
    matches!(code, 0..=35 | 37..=47 | 49 | 50)
}

/// A key as it is said: `enter`, `cmd-s`, `ctrl-alt-delete`, `shift-tab`,
/// `cmd--` (the minus key).
pub fn parse_key(spec: &str) -> Result<Key, String> {
    let mut key = Key { code: 0, shift: false, ctrl: false, alt: false, cmd: false };
    let lower = spec.trim().to_lowercase();
    let mut rest = lower.as_str();
    while let Some((word, after)) = rest.split_once(['-', '+']) {
        // What follows must be there: `cmd--` is cmd and the minus key, and
        // `cmd-` is nothing.
        match word {
            "cmd" | "command" | "super" | "meta" => key.cmd = true,
            "shift" => key.shift = true,
            "ctrl" | "control" => key.ctrl = true,
            "alt" | "opt" | "option" => key.alt = true,
            _ => break,
        }
        rest = after;
    }
    key.code = code_of(rest).ok_or_else(|| {
        format!(
            "{spec} is not a key: say enter, esc, tab, space, backspace, up, down, left, right, f1 ... f12, \
             a letter or a digit, with cmd-, shift-, alt- or ctrl- before"
        )
    })?;
    Ok(key)
}

/// What a key is called in the log: its name, unless it is a plain character
/// (those may be what a password is made of), which are only counted.
fn describe_keys(keys: &[Key]) -> String {
    let mut told: Vec<String> = Vec::new();
    let mut plains = 0;
    for key in keys {
        if is_character(key.code) && !(key.cmd || key.ctrl || key.alt) {
            plains += 1;
        } else {
            told.push(name_of(key));
        }
    }
    if plains > 0 {
        told.push(format!("{plains} plain keys"));
    }
    told.join(" ")
}

fn name_of(key: &Key) -> String {
    let mut name = String::new();
    for (held, word) in [(key.cmd, "cmd-"), (key.shift, "shift-"), (key.alt, "alt-"), (key.ctrl, "ctrl-")] {
        if held {
            name.push_str(word);
        }
    }
    match KEYS.iter().find(|(_, code)| *code == key.code) {
        Some((word, _)) => name.push_str(word),
        None => name.push_str(&format!("key {}", key.code)),
    }
    name
}

/// What typing a text is: runs of characters that are given as they are, and
/// the Return and Tab that a line break and a tab stand for.
#[cfg(any(not(windows), any(test, test_support)))]
#[derive(Debug, PartialEq, Eq)]
enum Typed {
    Chars(String),
    Return,
    Tab,
}

/// The text as it is typed. A character event holds a few characters at most,
/// and all of one character: runs are cut to `most` characters.
#[cfg(any(not(windows), any(test, test_support)))]
fn typing(text: &str, most: usize) -> Vec<Typed> {
    let mut parts = Vec::new();
    let mut run = String::new();
    let mut length = 0;
    for ch in text.chars() {
        match ch {
            '\r' => {}
            '\n' | '\t' => {
                if !run.is_empty() {
                    parts.push(Typed::Chars(std::mem::take(&mut run)));
                    length = 0;
                }
                parts.push(if ch == '\n' { Typed::Return } else { Typed::Tab });
            }
            ch => {
                // A character that is two units of UTF-16 counts for two.
                if length + ch.len_utf16() > most && !run.is_empty() {
                    parts.push(Typed::Chars(std::mem::take(&mut run)));
                    length = 0;
                }
                run.push(ch);
                length += ch.len_utf16();
            }
        }
    }
    if !run.is_empty() {
        parts.push(Typed::Chars(run));
    }
    parts
}

// ---- pictures ------------------------------------------------------------------------------------

/// The size in pixels of a PNG, from its header.
fn png_size(bytes: &[u8]) -> Option<(u32, u32)> {
    const SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";
    if bytes.len() < 24 || !bytes.starts_with(SIGNATURE) || &bytes[12..16] != b"IHDR" {
        return None;
    }
    let word = |at: usize| u32::from_be_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]);
    Some((word(16), word(20)))
}

/// The pixels a window of these points is, taken at the scale of the screen:
/// a whole number, at least 1.
fn scale_of(pixels: u32, points: f64) -> u32 {
    if points < 1.0 { 1 } else { ((pixels as f64 / points).round() as u32).max(1) }
}

// ---- the mouse in steps ----------------------------------------------------------------------------

/// The way a scroll is done: a few lines at a time, so that none is lost.
#[cfg(any(not(windows), any(test, test_support)))]
fn scroll_steps(lines: i32) -> Vec<i32> {
    const AT_A_TIME: i32 = 3;
    let mut steps = Vec::new();
    let mut left = lines;
    while left != 0 {
        let step = left.clamp(-AT_A_TIME, AT_A_TIME);
        steps.push(step);
        left -= step;
    }
    steps
}

/// The points a drag goes through, from where it starts to where it ends.
#[cfg(any(not(windows), any(test, test_support)))]
fn drag_path(from: (f64, f64), to: (f64, f64)) -> Vec<(f64, f64)> {
    let distance = ((to.0 - from.0).powi(2) + (to.1 - from.1).powi(2)).sqrt();
    let steps = ((distance / 15.0).ceil() as usize).clamp(4, 60);
    (1..=steps)
        .map(|step| {
            let part = step as f64 / steps as f64;
            (from.0 + (to.0 - from.0) * part, from.1 + (to.1 - from.1) * part)
        })
        .collect()
}

// ---- what is told ----------------------------------------------------------------------------

/// The words of `text` in one line of at most `most` letters and at most `most` cells of a terminal (a han takes two, a mark that goes on its
/// letter none), cut with an ellipsis.
fn one_line(text: &str, most: usize) -> String {
    let cells = |text: &str| unicode_width::UnicodeWidthStr::width(text);
    let text: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.chars().count() <= most && cells(&text) <= most {
        return text;
    }
    // The ellipsis is one letter and one cell. `head` counts `char`s, so the count goes down until what is kept and the ellipsis are within the cells.
    let mut keep = most.saturating_sub(1);
    while keep > 0 && cells(crate::graphemes::head(&text, keep)) + 1 > most {
        keep -= 1;
    }
    let mut clipped = crate::graphemes::head(&text, keep).to_string();
    clipped.push('\u{2026}');
    clipped
}

/// Points as people say them: whole when they are.
fn points(number: f64) -> String {
    if number.fract().abs() < 0.005 { format!("{}", number.round() as i64) } else { format!("{number:.1}") }
}

fn table(windows: &[Window]) -> String {
    let mut text = format!("{:>7}  {:<18} {:<34} {:>11}  SIZE\n", "ID", "APP", "TITLE", "AT");
    // Padded by cells by hand: `{:<18}` counts `char`s.
    let padded = |text: String, cells: usize| {
        let room = cells.saturating_sub(unicode_width::UnicodeWidthStr::width(text.as_str()));
        format!("{text}{}", " ".repeat(room))
    };
    for window in windows {
        let title = if window.title.is_empty() { "-".to_string() } else { one_line(&window.title, 34) };
        text.push_str(&format!(
            "{:>7}  {} {} {:>11}  {}x{}\n",
            window.id,
            padded(one_line(&window.app, 18), 18),
            padded(title, 34),
            format!("{},{}", points(window.x), points(window.y)),
            points(window.width),
            points(window.height),
        ));
    }
    text
}

fn windows_json(windows: &[Window]) -> String {
    let list: Vec<serde_json::Value> = windows
        .iter()
        .map(|window| {
            serde_json::json!({
                "id": window.id,
                "app": window.app,
                "title": window.title,
                "x": window.x,
                "y": window.y,
                "width": window.width,
                "height": window.height,
                "layer": window.layer,
            })
        })
        .collect();
    serde_json::to_string_pretty(&list).unwrap_or_else(|_| "[]".to_string())
}

// ---- what was done ---------------------------------------------------------------------------------

/// Where what was done with the mouse and the keyboard is written.
fn log_path() -> PathBuf {
    crate::config::data_dir().join("screen.log")
}

/// The log is kept to the last of what it said, when it has grown.
const LOG_GROWS_TO: u64 = 256 * 1024;
const LOG_KEEPS: usize = 600;

#[cfg(unix)]
fn stamp() -> String {
    // Bytes, not `c_char`: that is a signed byte on Intel and on Apple silicon and an unsigned one on arm64 Linux, where a cast to `u8` says nothing.
    let mut text = [0u8; 32];
    // SAFETY: plain calls of the C library, on memory of ours.
    unsafe {
        let now = libc::time(std::ptr::null_mut());
        let mut local: libc::tm = std::mem::zeroed();
        libc::localtime_r(&now, &mut local);
        let length = libc::strftime(text.as_mut_ptr().cast(), text.len(), c"%Y-%m-%d %H:%M:%S".as_ptr(), &local);
        text[..length].iter().map(|&byte| char::from(byte)).collect()
    }
}

/// Windows: the C library's local time is not there to ask, and `cursio screen` is a Mac's (it is refused on Windows, `windows_not_yet` in
/// `main.rs`), so this is only what lets the file be built, and it says UTC where the Unix one says nothing because it is the local time.
#[cfg(windows)]
fn stamp() -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_secs() as i64);
    let civil = crate::zone::Zone::utc().civil(now);
    format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02} UTC", civil.year, civil.month, civil.day, civil.hour, civil.minute, civil.second)
}

/// The log, cut to the last of what it said when it has grown. Whole or not at all: a plain write cuts the file to nothing first, and a
/// disk that is full then leaves the person no record of what an agent did on their screen, which is what the log is for.
fn trim_log(path: &Path) {
    if std::fs::metadata(path).is_ok_and(|meta| meta.len() > LOG_GROWS_TO)
        && let Ok(old) = std::fs::read_to_string(path)
    {
        let lines: Vec<&str> = old.lines().collect();
        let kept = lines[lines.len().saturating_sub(LOG_KEEPS)..].join("\n");
        let _ = crate::atomic_file::write_quick(path, format!("{kept}\n").as_bytes(), crate::atomic_file::PRIVATE);
    }
}

/// Writes down what is about to be done (and what was refused), where the
/// user can look: `cursio screen log`.
fn note(what: &str) {
    let path = log_path();
    if let Some(folder) = path.parent() {
        let _ = std::fs::create_dir_all(folder);
    }
    trim_log(&path);
    use std::io::Write as _;
    // What an agent did on the screen, and to which app: for the person alone.
    if let Ok(mut file) = crate::atomic_file::append_private(&path) {
        let _ = writeln!(file, "{}  {what}", stamp());
    }
}

// ---- the commands --------------------------------------------------------------------------

type Done = Result<(i32, String), String>;

trait Desktop {
    fn own_pid(&self) -> i32;
    fn can_record(&self) -> bool;
    fn can_control(&self) -> bool;
    fn ask(&mut self);
    fn windows(&self) -> Result<Vec<Window>, String>;
    fn front(&self) -> Option<Front>;
    fn note(&mut self, what: &str);
    fn read_log(&self) -> Result<String, std::io::Error>;
    fn capture(&mut self, id: u32, out: &Path) -> Result<(), String>;
    fn resize(&mut self, path: &Path, width: u32, height: u32) -> Result<(), String>;
    fn tree(&self, window: &Window, depth: usize) -> Result<Vec<AxNode>, String>;
    fn save_tree(&mut self, snapshot: &TreeSnapshot) -> Result<(), String>;
    fn load_tree(&self, window_id: Option<u32>) -> Option<TreeSnapshot>;
    fn press_ax(&mut self, window: &Window, path: &[usize]) -> Result<(), String>;
    fn move_to(&mut self, x: f64, y: f64, delivery: Delivery) -> Result<(), String>;
    fn click(&mut self, x: f64, y: f64, right: bool, clicks: u32, delivery: Delivery) -> Result<(), String>;
    fn drag(&mut self, from: (f64, f64), to: (f64, f64), delivery: Delivery) -> Result<(), String>;
    fn scroll(&mut self, x: f64, y: f64, lines: i32, delivery: Delivery) -> Result<(), String>;
    fn type_text(&mut self, text: &str, delivery: Delivery) -> Result<(), String>;
    fn press(&mut self, keys: &[Key], delivery: Delivery) -> Result<(), String>;
}

struct RealDesktop;

impl Desktop for RealDesktop {
    fn own_pid(&self) -> i32 {
        std::process::id() as i32
    }
    fn can_record(&self) -> bool {
        platform::can_record()
    }
    fn can_control(&self) -> bool {
        platform::can_control()
    }
    fn ask(&mut self) {
        platform::ask();
    }
    fn windows(&self) -> Result<Vec<Window>, String> {
        platform::windows()
    }
    fn front(&self) -> Option<Front> {
        platform::front()
    }
    fn note(&mut self, what: &str) {
        note(what);
    }
    fn read_log(&self) -> Result<String, std::io::Error> {
        std::fs::read_to_string(log_path())
    }
    fn capture(&mut self, id: u32, out: &Path) -> Result<(), String> {
        platform::capture(id, out)
    }
    fn resize(&mut self, path: &Path, width: u32, height: u32) -> Result<(), String> {
        platform::resize(path, width, height)
    }
    fn tree(&self, window: &Window, depth: usize) -> Result<Vec<AxNode>, String> {
        platform::tree(window, depth)
    }
    fn save_tree(&mut self, snapshot: &TreeSnapshot) -> Result<(), String> {
        tree::save_snapshot(snapshot)
    }
    fn load_tree(&self, window_id: Option<u32>) -> Option<TreeSnapshot> {
        tree::load_snapshot(window_id)
    }
    fn press_ax(&mut self, window: &Window, path: &[usize]) -> Result<(), String> {
        platform::press_element(window, path)
    }
    fn move_to(&mut self, x: f64, y: f64, delivery: Delivery) -> Result<(), String> {
        platform::move_to(x, y, delivery)
    }
    fn click(&mut self, x: f64, y: f64, right: bool, clicks: u32, delivery: Delivery) -> Result<(), String> {
        platform::click(x, y, right, clicks, delivery)
    }
    fn drag(&mut self, from: (f64, f64), to: (f64, f64), delivery: Delivery) -> Result<(), String> {
        platform::drag(from, to, delivery)
    }
    fn scroll(&mut self, x: f64, y: f64, lines: i32, delivery: Delivery) -> Result<(), String> {
        platform::scroll(x, y, lines, delivery)
    }
    fn type_text(&mut self, text: &str, delivery: Delivery) -> Result<(), String> {
        platform::type_text(text, delivery)
    }
    fn press(&mut self, keys: &[Key], delivery: Delivery) -> Result<(), String> {
        platform::press(keys, delivery)
    }
}

pub fn command(rest: &[String]) -> i32 {
    let Some((verb, rest)) = rest.split_first() else {
        eprint!("cursio: screen what?\n{USAGE}");
        return 2;
    };
    let mut sys = RealDesktop;
    match dispatch(&mut sys, verb, rest) {
        Ok((code, out)) => {
            if !out.is_empty() {
                print!("{out}");
            }
            code
        }
        Err(message) => {
            eprintln!("cursio: {message}");
            2
        }
    }
}

fn dispatch(sys: &mut impl Desktop, verb: &str, rest: &[String]) -> Done {
    match verb {
        "doctor" => doctor::command(rest),
        "trace" => attended_trace::cli::command(rest),
        "windows" | "ls" => windows_command(sys, rest),
        "front" => front_command(sys, rest),
        "shot" => shot_command(sys, rest),
        "tree" => tree_command(sys, rest),
        "press" => press_command(sys, rest),
        "click" => click_command(sys, rest),
        "move" => move_command(sys, rest),
        "drag" => drag_command(sys, rest),
        "scroll" => scroll_command(sys, rest),
        "type" => type_command(sys, rest),
        "key" | "keys" => key_command(sys, rest),
        "check" => check_command(sys, rest),
        "log" => log_command(sys, rest),
        #[cfg(unix)]
        "attended" => attended_command(rest),
        // The usage names it on every system: where there is no such command it answers as the other commands do, and not as for a word that no command has.
        #[cfg(not(unix))]
        "attended" => Err(MACOS_ONLY.to_string()),
        "--help" | "-h" | "help" => Ok((0, USAGE.to_string())),
        other => Err(format!("{other} is not a screen command (`cursio screen --help`)")),
    }
}

fn need_to_record(sys: &impl Desktop) -> Result<(), String> {
    if sys.can_record() {
        return Ok(());
    }
    Err("macOS has not let this read the screen (Screen Recording): `cursio screen check --ask` has it ask, and the user says yes"
        .to_string())
}

fn need_to_control(sys: &impl Desktop) -> Result<(), String> {
    if sys.can_control() {
        return Ok(());
    }
    Err("macOS has not let this work the mouse and keyboard (Accessibility): `cursio screen check --ask` has it ask, and the user says yes"
        .to_string())
}

/// A word after those that a command takes is refused, not dropped: `click 10 20 double` clicked once where a double click was meant and said nothing of `double`.
fn only_words(args: &Args, most: usize, verb: &str) -> Result<(), String> {
    let Some(extra) = args.words.get(most) else { return Ok(()) };
    let taken: String = args.words[..most].iter().map(|word| format!(" {word}")).collect();
    Err(format!("{extra} is not wanted after `screen {verb}{taken}` (`cursio screen --help`)"))
}

fn windows_command(sys: &impl Desktop, rest: &[String]) -> Done {
    let args = Args::read(rest, &["--json", "--all"], &["--app", "--only"])?;
    only_words(&args, 0, "windows")?;
    let only = only_of(&args);
    let wanted = args.option(&["--app"]);
    let mut windows = sys.windows()?;
    windows.retain(|window| {
        window.visible()
            && !window.is_the_systems()
            && (args.flag(&["--all"]) || window.layer == 0)
            && wanted.is_none_or(|name| window.app.eq_ignore_ascii_case(name))
            && (only.is_empty() || is_among(&only, &window.app, None))
    });
    let out = if args.flag(&["--json"]) {
        format!("{}\n", windows_json(&windows))
    } else if windows.is_empty() {
        "no windows\n".to_string()
    } else {
        table(&windows)
    };
    Ok((0, out))
}

fn front_command(sys: &impl Desktop, rest: &[String]) -> Done {
    only_words(&Args::read(rest, &[], &[])?, 0, "front")?;
    match sys.front() {
        Some(front) => Ok((0, format!("{}\n", front.name))),
        None => Err("no app is in front".into()),
    }
}

fn check_command(sys: &mut impl Desktop, rest: &[String]) -> Done {
    let args = Args::read(rest, &["--ask"], &[])?;
    only_words(&args, 0, "check")?;
    if args.flag(&["--ask"]) {
        sys.ask();
    }
    let (record, control) = (sys.can_record(), sys.can_control());
    let mut out = check_says(record, control);
    if !(record && control) {
        out.push_str("\nmacOS gives these to an app, and the app is the one that started this: a terminal, or Cursio.\n");
        out.push_str("System Settings > Privacy & Security > Screen & System Audio Recording, and Accessibility.\n");
        out.push_str("`cursio screen check --ask` has macOS ask; the user says yes.\n");
    }
    Ok((if record && control { 0 } else { 1 }, out))
}

/// The two lines that `cursio screen check` begins with: what the system says to this program of the screen and of the mouse. `leave::recording_word` reads the first back from a program
/// that is started to ask (a new program is let where the one that runs is not, the leave that was given since), so the words of that line are its contract.
fn check_says(record: bool, control: bool) -> String {
    let say = |yes: bool| if yes { "yes" } else { "NO" };
    format!(
        "screen recording  {}   pictures of windows\naccessibility     {}   the mouse and the keyboard\n",
        say(record),
        say(control)
    )
}

/// What `cursio screen attended --help` says: the tool as it is offered to an agent (`attended_agent::mcp::tool`, its own words as it gives them) and how it is called here, so that an agent that was
/// told of the command in its Thread (`briefing::Fact::Window`) reads the contract from the command itself. It is the one place besides the tool's list that says it, and it speaks to nobody: no door is
/// looked for, nothing is asked of a window and nothing is lent by it.
#[cfg(unix)]
fn attended_help() -> String {
    let tool = attended_agent::mcp::tool();
    let said = |key: &str| tool[key].as_str().unwrap_or_default().to_string();
    let input = serde_json::to_string_pretty(&tool["inputSchema"]).unwrap_or_default();
    format!(
        "cursio screen attended: {title}\n\n{description}\n\n\
         The call is one JSON object on standard input: the arguments of the tool `{name}`, below. The answer is one JSON object on standard output.\n\
         It says nothing of who you are, which Thread you are in or which window is lent: the window's own process knows that from the pane this command runs in, and a call that names them is not believed.\n\
         Nothing is lent until the person says Go in your Thread, and what is lent is one window. A call before the Go, after a Stop, after the person has taken the window back, while they hold it, \
         and from the pane of another Thread is refused, and nothing is done. A step that works the window waits for the person's yes on their screen.\n\
         Exit 0 when the tool did what was asked, 1 when it answered that it did not (its answer says why), 2 when window control does not answer here. \
         A call that was said and not answered (2, and the message says so) may have been carried out all the same: look at the window before you make it again, \
         and the next answer says what a step came to whose answer you did not get.\n\n\
         The input of the call:\n{input}\n",
        title = said("title"),
        description = said("description"),
        name = said("name"),
    )
}

/// `cursio screen attended`: one call of window control, from the pane of the Thread that was lent a window. It speaks to the window's own process, which tells who is calling from the
/// connection and not from anything said here. Exit 0 when the tool did what was asked, 1 when it answered that it did not. With `--help` it says what the tool takes and calls nothing.
#[cfg(unix)]
fn attended_command(rest: &[String]) -> Done {
    use attended_host::relay_system;
    use std::io::Read as _;
    if matches!(rest, [word] if matches!(word.as_str(), "--help" | "-h" | "help")) {
        return Ok((0, attended_help()));
    }
    if !rest.is_empty() {
        return Err("attended takes no words but --help: the call is one JSON object on standard input (`cursio screen attended --help`)".to_string());
    }
    let mut call = String::new();
    std::io::stdin()
        .take(relay_system::MOST_CALL)
        .read_to_string(&mut call)
        .map_err(|error| format!("could not read the call: {}", crate::io_words::why(&error)))?;
    let answer = relay_system::speak_for(&relay_system::socket_path(), &call).map_err(|spoke| match spoke {
        relay_system::Spoke::NotSent(error) => format!("window control does not answer here: {}", crate::io_words::why(&error)),
        // Said, and not answered: the step may have been carried out all the same, and a second one of it must not be made on a guess.
        relay_system::Spoke::Unanswered(error) => format!(
            "window control did not answer the call ({}): it may have been carried out all the same. Look at the window before you make it again",
            crate::io_words::why(&error)
        ),
    })?;
    let failed = match serde_json::from_str::<serde_json::Value>(&answer) {
        Ok(told) => told.get("isError").and_then(serde_json::Value::as_bool).unwrap_or(false),
        Err(_) => true,
    };
    Ok((i32::from(failed), format!("{answer}\n")))
}

fn log_command(sys: &impl Desktop, rest: &[String]) -> Done {
    let args = Args::read(rest, &[], &["-n"])?;
    only_words(&args, 0, "log")?;
    let most = match args.option(&["-n"]) {
        Some(raw) => raw.trim().parse::<usize>().map_err(|_| format!("{raw} is not a number of lines (`cursio screen log -n LINES`)"))?,
        None => 40,
    };
    Ok((0, log_text(sys.read_log(), &log_path(), most)?))
}

/// The last `most` lines of the log. A log that is not there says that nothing was done; one that is there and cannot be read says why, and does not say that.
fn log_text(read: Result<String, std::io::Error>, path: &Path, most: usize) -> Result<String, String> {
    match read {
        Ok(text) => {
            let lines: Vec<&str> = text.lines().collect();
            Ok(lines[lines.len().saturating_sub(most)..].iter().map(|line| format!("{line}\n")).collect())
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok("nothing was done with the mouse or the keyboard\n".to_string()),
        Err(error) => Err(format!("what was done could not be read from {}: {}", path.display(), crate::io_words::why_at(path, &error))),
    }
}

/// The window a picture is of: the one named, or the front one of an app.
fn window_for_picture(windows: &[Window], args: &Args, only: &[String]) -> Result<Window, String> {
    let found = match (args.option(&["--window"]), args.option(&["--app"])) {
        (Some(id), _) => {
            let id: u32 = id.parse().map_err(|_| format!("{id} is not the number of a window (`cursio screen windows`)"))?;
            windows
                .iter()
                .find(|window| window.id == id)
                .ok_or_else(|| format!("there is no window {id} on the screen (`cursio screen windows`)"))?
        }
        (None, Some(app)) => windows
            .iter()
            .find(|window| window.visible() && window.layer == 0 && window.app.eq_ignore_ascii_case(app))
            .ok_or_else(|| format!("{app} has no window on the screen (`cursio screen windows`)"))?,
        (None, None) => return Err("of which window? (--window ID from `cursio screen windows`, or --app NAME)".into()),
    };
    if !only.is_empty() && !is_among(only, &found.app, None) {
        return Err(format!("window {} is of {}, and this is kept to {}", found.id, found.app, only.join(", ")));
    }
    Ok(found.clone())
}

fn shot_command(sys: &mut impl Desktop, rest: &[String]) -> Done {
    let args = Args::read(rest, &["--native"], &["--window", "--app", "-o", "--out", "--only"])?;
    only_words(&args, 0, "shot")?;
    need_to_record(sys)?;
    let only = only_of(&args);
    let windows = sys.windows()?;
    let window = window_for_picture(&windows, &args, &only)?;
    let out = args
        .option(&["-o", "--out"])
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir().join(format!("cursio-screen-{}.png", window.id)));
    sys.capture(window.id, &out)?;
    let bytes = std::fs::read(&out).map_err(|error| format!("the picture was not made: {}", crate::io_words::why_at(&out, &error)))?;
    let (mut width, mut height) = png_size(&bytes).ok_or("the picture is not a PNG")?;
    let scale = scale_of(width, window.width);
    // One pixel to a point, so that a place in the picture is a place of the
    // window, for the mouse; unless the sharper one is wanted.
    if scale > 1 && !args.flag(&["--native"]) {
        let (wide, high) = ((window.width.round() as u32).max(1), (window.height.round() as u32).max(1));
        if sys.resize(&out, wide, high).is_ok() {
            (width, height) = (wide, high);
        }
    }
    let sharp = width != window.width.round() as u32;
    let note = if sharp {
        format!(" (the window is {}x{} points)", points(window.width), points(window.height))
    } else {
        String::new()
    };
    Ok((0, format!("{} {width}x{height}{note}\n", out.display())))
}

fn coordinate(word: Option<&String>, what: &str) -> Result<f64, String> {
    let word = word.ok_or_else(|| format!("{what} is needed"))?;
    word.trim().parse::<f64>().ok().filter(|number| number.is_finite()).ok_or_else(|| format!("{word} is not a number ({what})"))
}

/// A point asked for on the command line: checked, and written down.
fn target(
    sys: &mut impl Desktop,
    args: &Args,
    at_word: usize,
    what: &str,
    only: &[String],
    windows: &[Window],
) -> Result<Aim, String> {
    let x = coordinate(args.words.get(at_word), "x")?;
    let y = coordinate(args.words.get(at_word + 1), "y")?;
    let window = match (args.option(&["--window"]), args.option(&["--app"])) {
        (Some(id), _) => Some(id.parse::<u32>().map_err(|_| format!("{id} is not the number of a window (`cursio screen windows`)"))?),
        (None, Some(app)) => Some(
            windows
                .iter()
                .find(|window| window.visible() && window.layer == 0 && window.app.eq_ignore_ascii_case(app))
                .ok_or_else(|| format!("{app} has no window on the screen (`cursio screen windows`)"))?
                .id,
        ),
        (None, None) => None,
    };
    let own_pid = sys.own_pid();
    match aim(windows, window, x, y).and_then(|aim| allow_point_for(windows, only, &aim, own_pid).map(|()| aim)) {
        Ok(aim) => Ok(aim),
        Err(why) => {
            sys.note(&format!("refused: {what} {},{}: {why}", points(x), points(y)));
            Err(why)
        }
    }
}

/// Where a place is, in what the log says: the app whose window it is, and
/// the window.
fn where_is(windows: &[Window], aim: &Aim) -> String {
    let there = at(windows, aim.x, aim.y);
    format!(
        "{},{} ({})",
        points(aim.x),
        points(aim.y),
        there.map_or("no window".to_string(), |window| format!("{} window {}", window.app, window.id))
    )
}

fn tree_command(sys: &mut impl Desktop, rest: &[String]) -> Done {
    let args = Args::read(rest, &[], &["--window", "--app", "--depth", "--only"])?;
    only_words(&args, 0, "tree")?;
    need_to_control(sys)?;
    let only = only_of(&args);
    let depth = match args.option(&["--depth"]) {
        Some(raw) => {
            let parsed = raw
                .trim()
                .parse::<usize>()
                .map_err(|_| format!("{raw} is not a depth (1 to {MOST_TREE_DEPTH})"))?;
            if parsed == 0 {
                return Err(format!("depth must be between 1 and {MOST_TREE_DEPTH}"));
            }
            parsed.min(MOST_TREE_DEPTH)
        }
        None => MOST_TREE_DEPTH,
    };
    let windows = sys.windows()?;
    let window = window_for_picture(&windows, &args, &only)?;
    let roots = sys.tree(&window, depth)?;
    let (outline, snapshot) = tree::build_outline(&window, &roots, depth);
    // The elements are told in any case; numbers that could not be kept are told after them, as `press` and `click --ref` would not find them.
    Ok(match sys.save_tree(&snapshot) {
        Ok(()) => (0, outline),
        Err(why) => (1, format!("{outline}the [ref] numbers above could not be kept, so `press` and `click --ref` will not find them: {why}\n")),
    })
}

fn act_on_ref(
    sys: &mut impl Desktop,
    args: &Args,
    ref_raw: &str,
    what_verb: &str,
    right: bool,
    clicks: u32,
    hid: bool,
) -> Done {
    need_to_control(sys)?;
    let only = only_of(args);
    let windows = sys.windows()?;
    let own_pid = sys.own_pid();
    let wanted_window = match args.option(&["--window"]) {
        Some(id) => Some(id.parse::<u32>().map_err(|_| format!("{id} is not the number of a window (`cursio screen windows`)"))?),
        None => None,
    };
    let cleaned = ref_raw.trim().trim_start_matches('[').trim_end_matches(']');
    let ref_num: usize = cleaned
        .parse()
        .map_err(|_| format!("{ref_raw} is not an element [ref] number (`cursio screen tree`)"))?;

    if let Some(id) = wanted_window
        && let Some(win) = windows.iter().find(|window| window.id == id)
    {
        if is_cursio_window(win, own_pid) {
            sys.note(&format!("refused: {what_verb} [{ref_num}]: {OWN_WINDOW_REFUSAL}"));
            return Err(OWN_WINDOW_REFUSAL.to_string());
        }
        if !only.is_empty() && !is_among(&only, &win.app, None) {
            let why = format!("window {} is of {}, and this is kept to {}", win.id, win.app, only.join(", "));
            sys.note(&format!("refused: {what_verb} [{ref_num}]: {why}"));
            return Err(why);
        }
    }

    let Some(snapshot) = sys.load_tree(wanted_window) else {
        let why = format!("ref [{ref_num}] is stale: run `cursio screen tree` on the window first");
        sys.note(&format!("refused: {what_verb} [{ref_num}]: {why}"));
        return Err(why);
    };
    let Some(window) = windows.iter().find(|window| window.id == snapshot.window_id) else {
        let why = format!(
            "ref [{ref_num}] is stale: window {} is no longer on the screen (`cursio screen tree`)",
            snapshot.window_id
        );
        sys.note(&format!("refused: {what_verb} [{ref_num}]: {why}"));
        return Err(why);
    };

    if is_cursio_window(window, own_pid) {
        sys.note(&format!("refused: {what_verb} [{ref_num}]: {OWN_WINDOW_REFUSAL}"));
        return Err(OWN_WINDOW_REFUSAL.to_string());
    }
    if !only.is_empty() && !is_among(&only, &window.app, None) {
        let why = format!("window {} is of {}, and this is kept to {}", window.id, window.app, only.join(", "));
        sys.note(&format!("refused: {what_verb} [{ref_num}]: {why}"));
        return Err(why);
    }

    let live_roots = sys.tree(window, snapshot.depth)?;
    let (entry, live) = match tree::resolve_ref(&snapshot, window, &live_roots, ref_num) {
        Ok(found) => found,
        Err(why) => {
            sys.note(&format!("refused: {what_verb} [{ref_num}]: {why}"));
            return Err(why);
        }
    };

    if !right && clicks == 1 && live.can_press {
        let desc = if entry.label.is_empty() {
            entry.role.clone()
        } else {
            format!("{} \"{}\"", entry.role, entry.label)
        };
        let place = format!("[{ref_num}] {desc} ({} window {})", window.app, window.id);
        sys.note(&format!("press {place}"));
        sys.press_ax(window, &entry.path)?;
        return Ok((0, format!("pressed {place}\n")));
    }

    let Some((fx, fy, fw, fh)) = live.frame.or(entry.frame) else {
        return Err(format!(
            "element [{ref_num}] ({}) does not support AXPress and has no bounding box",
            entry.role
        ));
    };
    let (cx, cy) = (fx + fw / 2.0, fy + fh / 2.0);
    let aim = Aim { x: cx, y: cy, window: Some(window.clone()) };
    if let Err(why) = allow_point_for(&windows, &only, &aim, own_pid) {
        sys.note(&format!("refused: {what_verb} [{ref_num}] {},{}: {why}", points(cx), points(cy)));
        return Err(why);
    }
    let delivery = choose_delivery(&windows, Target::Window(window), hid);
    let place = where_is(&windows, &aim);
    let what = format!("{}{}", if right { "right-" } else { "" }, if clicks > 1 { "double-click" } else { "click" });
    sys.note(&format!("{what} [{ref_num}] {place}"));
    sys.click(cx, cy, right, clicks, delivery)?;
    Ok((0, format!("{what}ed [{ref_num}] {place}\n")))
}

fn press_command(sys: &mut impl Desktop, rest: &[String]) -> Done {
    let args = Args::read(rest, &["--hid"], &["--window", "--only", "--ref"])?;
    // The element is the one word, or the one that --ref names.
    only_words(&args, usize::from(args.option(&["--ref"]).is_none()), "press")?;
    let ref_word = args
        .option(&["--ref"])
        .map(String::from)
        .or_else(|| args.words.first().cloned())
        .ok_or_else(|| "press which [ref]? (`cursio screen press REF`, from `cursio screen tree`)".to_string())?;
    act_on_ref(sys, &args, &ref_word, "press", false, 1, args.flag(&["--hid"]))
}

fn click_command(sys: &mut impl Desktop, rest: &[String]) -> Done {
    let args = Args::read(rest, &["--right", "--double", "--hid"], &["--window", "--app", "--only", "--ref"])?;
    let (right, double, hid) = (args.flag(&["--right"]), args.flag(&["--double"]), args.flag(&["--hid"]));
    only_words(&args, if args.option(&["--ref"]).is_some() { 0 } else { 2 }, "click")?;
    if let Some(ref_word) = args.option(&["--ref"]).map(String::from) {
        return act_on_ref(sys, &args, &ref_word, "click", right, if double { 2 } else { 1 }, hid);
    }
    need_to_control(sys)?;
    let only = only_of(&args);
    let windows = sys.windows()?;
    let aim = target(sys, &args, 0, "click", &only, &windows)?;
    let delivery = aim_delivery(&windows, &aim, hid);
    let place = where_is(&windows, &aim);
    let what = format!("{}{}", if right { "right-" } else { "" }, if double { "double-click" } else { "click" });
    sys.note(&format!("{what} {place}"));
    sys.click(aim.x, aim.y, right, if double { 2 } else { 1 }, delivery)?;
    Ok((0, format!("{what}ed {place}\n")))
}

fn move_command(sys: &mut impl Desktop, rest: &[String]) -> Done {
    let args = Args::read(rest, &["--hid"], &["--window", "--app", "--only"])?;
    only_words(&args, 2, "move")?;
    need_to_control(sys)?;
    let only = only_of(&args);
    let windows = sys.windows()?;
    let aim = target(sys, &args, 0, "move", &only, &windows)?;
    let delivery = aim_delivery(&windows, &aim, args.flag(&["--hid"]));
    let place = where_is(&windows, &aim);
    sys.note(&format!("move {place}"));
    sys.move_to(aim.x, aim.y, delivery)?;
    Ok((0, format!("moved to {place}\n")))
}

fn drag_command(sys: &mut impl Desktop, rest: &[String]) -> Done {
    let args = Args::read(rest, &["--hid"], &["--window", "--app", "--only"])?;
    only_words(&args, 4, "drag")?;
    need_to_control(sys)?;
    let only = only_of(&args);
    let windows = sys.windows()?;
    let from = target(sys, &args, 0, "drag from", &only, &windows)?;
    let to = target(sys, &args, 2, "drag to", &only, &windows)?;
    let hid = args.flag(&["--hid"]);
    let from_delivery = aim_delivery(&windows, &from, hid);
    let to_delivery = aim_delivery(&windows, &to, hid);
    let delivery = if from_delivery == to_delivery || from.window.is_some() {
        from_delivery
    } else {
        Delivery::Hid
    };
    let (start, end) = (where_is(&windows, &from), where_is(&windows, &to));
    sys.note(&format!("drag {start} to {end}"));
    sys.drag((from.x, from.y), (to.x, to.y), delivery)?;
    Ok((0, format!("dragged from {start} to {end}\n")))
}

fn scroll_command(sys: &mut impl Desktop, rest: &[String]) -> Done {
    let args = Args::read(rest, &["--hid"], &["--window", "--app", "--only"])?;
    only_words(&args, 3, "scroll")?;
    need_to_control(sys)?;
    let only = only_of(&args);
    let windows = sys.windows()?;
    let aim = target(sys, &args, 0, "scroll", &only, &windows)?;
    let lines = coordinate(args.words.get(2), "the lines to scroll")?.round() as i32;
    if lines == 0 || lines.abs() > 500 {
        return Err("scroll by between 1 and 500 lines (negative to go up)".into());
    }
    let delivery = aim_delivery(&windows, &aim, args.flag(&["--hid"]));
    let place = where_is(&windows, &aim);
    sys.note(&format!("scroll {lines} lines {place}"));
    sys.scroll(aim.x, aim.y, lines, delivery)?;
    Ok((0, format!("scrolled {lines} lines at {place}\n")))
}

/// Checks whether the app that has the keyboard may receive typed text or keys:
/// Cursio itself is never typed into, and when `--only` is given the front app
/// must be on the list.
fn allow_keyboard_for(front: Option<&Front>, only: &[String], own_pid: i32) -> Result<(), String> {
    if let Some(front) = front
        && is_cursio_front(front, own_pid)
    {
        return Err(OWN_WINDOW_REFUSAL.to_string());
    }
    if only.is_empty() {
        return Ok(());
    }
    let front = front.ok_or("no app is in front")?;
    if is_among(only, &front.name, front.bundle.as_deref()) {
        return Ok(());
    }
    Err(format!("{} has the keyboard, and this is kept to {}", front.name, only.join(", ")))
}

fn keyboard_target(
    sys: &mut impl Desktop,
    args: &Args,
    only: &[String],
    what: &str,
) -> Result<(String, Delivery), String> {
    let hid = args.flag(&["--hid"]);
    let own_pid = sys.own_pid();
    if args.option(&["--window"]).is_some() || args.option(&["--app"]).is_some() {
        let windows = sys.windows()?;
        let window = match window_for_picture(&windows, args, only) {
            Ok(window) => window,
            Err(why) => {
                sys.note(&format!("refused: {what}: {why}"));
                return Err(why);
            }
        };
        if is_cursio_window(&window, own_pid) {
            sys.note(&format!("refused: {what}: {OWN_WINDOW_REFUSAL}"));
            return Err(OWN_WINDOW_REFUSAL.to_string());
        }
        let delivery = choose_delivery(&windows, Target::Window(&window), hid);
        return Ok((format!("{} window {}", window.app, window.id), delivery));
    }
    let front = sys.front();
    if let Err(why) = allow_keyboard_for(front.as_ref(), only, own_pid) {
        sys.note(&format!("refused: {what}: {why}"));
        return Err(why);
    }
    let windows = sys.windows().unwrap_or_default();
    let delivery = choose_delivery(&windows, Target::Front(front.as_ref()), hid);
    let app = front.map_or("?".to_string(), |front| front.name);
    Ok((app, delivery))
}

fn type_command(sys: &mut impl Desktop, rest: &[String]) -> Done {
    let args = Args::read(rest, &["--hid"], &["--window", "--app", "--only"])?;
    need_to_control(sys)?;
    let only = only_of(&args);
    // What is piped in is typed as it is: its last line break is a Return.
    let text = if args.words.len() == 1 && args.words[0] == "-" {
        crate::os_fs::read_piped(&mut std::io::stdin()).map_err(|error| crate::io_words::why(&error))?
    } else {
        args.words.join(" ")
    };
    if text.is_empty() {
        return Err("type what? (cursio screen type TEXT...)".into());
    }
    if text.chars().count() > MOST_TYPED {
        return Err(format!("that is more than {MOST_TYPED} characters; type it in parts"));
    }
    let (app, delivery) = keyboard_target(sys, &args, &only, "type")?;
    let count = text.chars().count();
    let characters = crate::figures::counted_en(count, "character", "characters");
    sys.note(&format!("type {characters}, to {app}"));
    sys.type_text(&text, delivery)?;
    Ok((0, format!("typed {characters}, to {app}\n")))
}

fn key_command(sys: &mut impl Desktop, rest: &[String]) -> Done {
    let args = Args::read(rest, &["--hid"], &["--window", "--app", "--only"])?;
    need_to_control(sys)?;
    let only = only_of(&args);
    if args.words.is_empty() {
        return Err("which keys? (cursio screen key cmd-s, enter, esc, ...)".into());
    }
    let keys = args.words.iter().map(|word| parse_key(word)).collect::<Result<Vec<_>, _>>()?;
    let (app, delivery) = keyboard_target(sys, &args, &only, "key")?;
    sys.note(&format!("key {}, to {app}", describe_keys(&keys)));
    sys.press(&keys, delivery)?;
    Ok((0, format!("pressed {}, to {app}\n", args.words.join(" "))))
}

/// What macOS lets this do: read the screen, and work the mouse and keyboard.
/// `None` where there is nothing to ask (not a Mac).
pub fn permissions() -> Option<(bool, bool)> {
    cfg!(target_os = "macos").then(|| (platform::can_record(), platform::can_control()))
}

// ---- what macOS has let Cursio do: the Tools page says it ---------------------------------------

/// What macOS has let Cursio do of the two things the screen tools need: read the screen (Screen Recording) and work the mouse
/// and the keyboard (Accessibility). The row `Also the screen` of the Tools page reads it when the page opens and when the window
/// is brought back to the front, and says in one sentence what is missing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Access {
    pub recording: bool,
    pub accessibility: bool,
}

/// One of the two things, as a pane of System Settings: where the button goes first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Need {
    Recording,
    Accessibility,
}

impl Need {
    /// The address that has System Settings open at the pane where this is switched on.
    pub fn pane_address(self) -> &'static str {
        match self {
            Need::Recording => "x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture",
            Need::Accessibility => "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility",
        }
    }
}

/// The panes of System Settings, besides the two of `Need`, that the page of macOS permissions opens (the microphone, Speech Recognition and the banners of every app).
/// They are addresses that the system gives its own panes, names and no words of the window, so they stand here beside the two that the screen tools open.
pub const MICROPHONE_PANE: &str = "x-apple.systempreferences:com.apple.preference.security?Privacy_Microphone";
/// The pane where Speech Recognition is switched on: Dictation needs it as well as the microphone.
pub const SPEECH_PANE: &str = "x-apple.systempreferences:com.apple.preference.security?Privacy_SpeechRecognition";
/// The pane of Files & Folders, where the person lets an app into Desktop, Documents, Downloads and the drives: the note of a Thread whose folder macOS keeps from the app opens it.
pub const FILES_AND_FOLDERS_PANE: &str = "x-apple.systempreferences:com.apple.preference.security?Privacy_FilesAndFolders";
/// The pane of the notifications of every app.
pub const NOTIFICATIONS_PANE: &str = "x-apple.systempreferences:com.apple.Notifications-Settings.extension";
/// The pane of the Sound settings, where the Mac chooses the input that Dictation listens to (the row `Input device` of Dictation opens it).
pub const SOUND_PANE: &str = "x-apple.systempreferences:com.apple.Sound-Settings.extension";
/// The pane of the Keyboard settings, where Dictation is switched on and off (the test of Dictation opens it when the Mac says that Siri and Dictation are disabled).
pub const KEYBOARD_PANE: &str = "x-apple.systempreferences:com.apple.Keyboard-Settings.extension";

impl Access {
    /// Nothing is missing.
    pub const ALL: Access = Access { recording: true, accessibility: true };

    /// What a test run says of macOS's leave, by the name of what IS allowed: `none`, `recording` (only the screen can be read),
    /// `accessibility` (only the mouse and the keyboard can be worked) or `both`. Any other word says nothing. Only a run that
    /// can be told (`said_by_the_run`, the offscreen shape) and a test read it, so the shipped build never asks.
    pub fn named(word: &str) -> Option<Access> {
        Some(match word.trim().to_ascii_lowercase().as_str() {
            "none" => Access::default(),
            "recording" => Access { recording: true, accessibility: false },
            "accessibility" => Access { recording: false, accessibility: true },
            "both" => Access::ALL,
            _ => return None,
        })
    }

    /// The first thing that is missing, which is where the button goes: the screen before the mouse and the keyboard, because the
    /// agent's first need is to see.
    pub fn first_missing(self) -> Option<Need> {
        match (self.recording, self.accessibility) {
            (false, _) => Some(Need::Recording),
            (true, false) => Some(Need::Accessibility),
            (true, true) => None,
        }
    }

    /// What is missing, in one plain sentence that names it and says who cannot do it (the app is Cursio: the screen tools run
    /// as Cursio's own program, which macOS knows by the app's name). None when nothing is missing.
    pub fn sentence(self) -> Option<&'static str> {
        match (self.recording, self.accessibility) {
            (false, false) => Some("Cursio cannot see the screen or use the mouse and keyboard until macOS allows Screen Recording and Accessibility."),
            (false, true) => Some("Cursio cannot see the screen until macOS allows Screen Recording."),
            (true, false) => Some("Cursio cannot use the mouse and keyboard until macOS allows Accessibility."),
            (true, true) => None,
        }
    }
}

#[cfg(any(test, test_support))]
std::thread_local! {
    /// What a test says macOS has let Cursio do (for the thread of that test); nothing while it does not say.
    static SAID: std::cell::Cell<Option<Access>> = const { std::cell::Cell::new(None) };
    /// The panes that the button asked for, in order: a test never asks the system.
    static ASKED: std::cell::RefCell<Vec<Need>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// A test says what macOS has let Cursio do, or (None) that the system is asked again.
#[cfg(any(test, test_support))]
pub fn pretend_access(access: Option<Access>) {
    SAID.with(|said| said.set(access));
}

/// The panes that the button of the Tools page has asked for since the test began.
#[cfg(any(test, test_support))]
pub fn asked() -> Vec<Need> {
    ASKED.with(|asked| asked.borrow().clone())
}

/// What a scripted run says with `CURSIO_SCREEN_ACCESS` (see `Access::named`). Only the offscreen build looks: the app never reads it,
/// so nothing in the environment of a person's Mac can change what the page tells.
fn said_by_the_run() -> Option<Access> {
    if !crate::flavour::offscreen() {
        return None;
    }
    std::env::var("CURSIO_SCREEN_ACCESS").ok().and_then(|word| Access::named(&word))
}

/// What macOS has let Cursio do now. The app asks the system the two questions that `cursio screen check` asks (nothing is shown
/// to the person by asking); a test says it by hand, and an offscreen run says it with `CURSIO_SCREEN_ACCESS` and, when that says
/// nothing, has everything allowed, so that a script that is not about this sees no row. Where there is no macOS to ask, nothing
/// is missing: the tools say that themselves.
pub fn access() -> Access {
    #[cfg(any(test, test_support))]
    if let Some(said) = SAID.with(std::cell::Cell::get) {
        return said;
    }
    if let Some(said) = said_by_the_run() {
        return said;
    }
    if crate::flavour::offscreen() || !cfg!(target_os = "macos") {
        return Access::ALL;
    }
    Access { recording: platform::can_record(), accessibility: platform::can_control() }
}

/// Whether macOS lets this program record the screen, as it says without a wait: the one question that every way back from a no asks (`leave_now`, `leave_after_a_refusal`, the list of the screen
/// button). Nothing is asked of Accessibility, which recording the screen does not need, so that neither the answer nor the time it takes can depend on it. A test and a scripted run say it as
/// `access` does.
#[cfg(any(not(windows), any(test, test_support)))]
pub fn recording() -> bool {
    #[cfg(any(test, test_support))]
    if let Some(said) = SAID.with(std::cell::Cell::get) {
        return said.recording;
    }
    if let Some(said) = said_by_the_run() {
        return said.recording;
    }
    if crate::flavour::offscreen() || !cfg!(target_os = "macos") {
        return Access::ALL.recording;
    }
    platform::can_record()
}

/// What the button `Allow in System Settings` does about what is missing: has macOS ask for it (its own question, shown the first
/// time, as `cursio screen check --ask` does) and says the pane of System Settings to open. Nothing is asked in a test or in an
/// offscreen run: the pane is still said, so that a script finds the address that would have been opened.
pub fn ask_access(missing: Access) -> Option<Need> {
    let pane = missing.first_missing()?;
    #[cfg(any(test, test_support))]
    ASKED.with(|asked| asked.borrow_mut().push(pane));
    if !crate::flavour::scripted() {
        platform::ask();
    }
    Some(pane)
}

/// What a button of the page of the permissions does about ONE of the two things: has macOS ask for it (its own question, shown the first time) and says the pane of
/// System Settings to open. Nothing is asked in a test or in an offscreen run: the test reads what was asked from `asked`.
pub fn ask_for(need: Need) -> Need {
    #[cfg(any(test, test_support))]
    ASKED.with(|asked| asked.borrow_mut().push(need));
    if !crate::flavour::scripted() {
        platform::ask_one(need);
    }
    need
}

// ---- may Cursio record the screen, and if it may not, why (`leave.rs`) ------------------------------------------------

// What the capture asks for is a `Leave`. What `Leave::OtherCopy` carries (`Build`, `Signature`) is named by the path `screen::leave`, by the window that says what a no means.
#[cfg(any(not(windows), test))]
pub mod leave;
#[cfg(any(not(windows), any(test, test_support)))]
pub use leave::Leave;
#[cfg(any(test, test_support))]
pub use leave::{pretend_build, pretend_second};

#[cfg(any(test, test_support))]
std::thread_local! {
    /// Why a test says the system gives no list of windows (for the thread of that test); none while it says nothing.
    static NO_LIST: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

/// A test says why the system gives no list of windows, or (None) that it gives one: a test never asks the screen for its windows.
#[cfg(any(test, test_support))]
pub fn pretend_no_list(why: Option<&str>) {
    NO_LIST.with(|said| *said.borrow_mut() = why.map(str::to_string));
}

/// Why the system gives no list of windows now; none where it gives one.
#[cfg(all(not(windows), not(any(test, test_support))))]
fn no_list_now() -> Option<String> {
    platform::windows().err()
}

#[cfg(any(test, test_support))]
fn no_list_now() -> Option<String> {
    NO_LIST.with(|said| said.borrow().clone())
}

/// What macOS lets this copy of Cursio do about recording the screen, asked afresh at every call (`leave.rs` says what stands behind a no, and the one thing that is kept from a call to the next).
/// Where the system says yes to this program nothing more is asked, and where a run does not ask the system at all it says `Unasked` (see `asks_the_system`). Where it has to look it WAITS for the
/// look to be done (a few seconds at most, `leave::SECOND_WAIT`), so that a program that is slow to answer is not taken for one that said no: a caller asks on a thread that is not the window's, and
/// the window's own thread asks `no_kept`.
#[cfg(any(not(windows), any(test, test_support)))]
pub fn leave_now() -> Leave {
    let recording = recording();
    if !asks_the_system() {
        return leave::unasked(recording);
    }
    leave::judge(recording, no_list_now, || Some(leave::second_waiting()), || Some(leave::build_waiting())).unwrap_or(Leave::Unknown)
}

/// What macOS lets this copy of Cursio do after it refused a picture that the leave said would be made, asked afresh, and with no yes of the system believed: the question is put to a new program
/// whatever the passive answer says, since that answer can say yes to a program whose leave was taken away while it ran. It says whether the leave is gone (`Refused`, `OtherCopy`) or the window is
/// (anything else: the picture is the system's to explain). It waits as `leave_now` does, so it is asked on a thread that is not the window's. Nothing that was kept of a yes is read.
#[cfg(any(not(windows), any(test, test_support)))]
pub fn leave_after_a_refusal() -> Leave {
    leave::forget_second();
    let recording = recording();
    if !asks_the_system() {
        return leave::unasked(recording);
    }
    leave::judge(false, no_list_now, || Some(leave::second_waiting()), || Some(leave::build_waiting())).unwrap_or(Leave::Unknown)
}

/// What stands behind a no of macOS to this program (`access` said no), as far as what is kept says it: none where it is not known yet, which is where the first look of the new program, or the read of
/// how the app is signed, is still to be made. Nothing is asked and nothing is waited for, so the window's thread may call it; the look itself is made by `no_told`, which is for a thread that is not
/// the window's. A run that does not ask the system has a plain refusal.
#[cfg(any(not(windows), any(test, test_support)))]
pub fn no_kept() -> Option<Leave> {
    if !asks_the_system() {
        return Some(leave::unasked(false));
    }
    leave::judge(false, || None, leave::second_kept, leave::build_kept)
}

/// What stands behind a no of macOS to this program (`access` said no), asked of a new program that is started for the purpose and waited for. The list of windows is not asked here: the list says
/// what the system gave of it in a line of its own. For a thread that has a moment to spare, never the window's (`no_kept` is the window's).
#[cfg(any(not(windows), any(test, test_support)))]
pub fn no_told() -> Leave {
    if !asks_the_system() {
        return leave::unasked(false);
    }
    leave::judge(false, || None, || Some(leave::second_waiting()), || Some(leave::build_waiting())).unwrap_or(Leave::Unknown)
}

/// Whether `access()` is the system's own answer. The shipped app on macOS asks the system, and a test that says it by hand stands in for it so that the reasons can be told apart; an offscreen
/// run (`Access::ALL`, or what `CURSIO_SCREEN_ACCESS` says) and a system that is not macOS do not ask it, and nothing is asked of the system on their behalf.
#[cfg(any(not(windows), any(test, test_support)))]
fn asks_the_system() -> bool {
    cfg!(any(test, test_support)) || leave::asks_the_system(crate::flavour::offscreen(), cfg!(target_os = "macos"))
}

/// What was kept of the answer of a new program is not to be trusted: the next `leave_now`, `no_kept` and `no_told` ask anew. Said where a picture was refused and where the window comes back to the
/// front (the person may have been in System Settings, switching the screen on or off), and a look that is under way then is not kept when it is done.
#[cfg(any(not(windows), any(test, test_support)))]
pub fn forget_leave() {
    leave::forget_second();
}

// ---- the window in front, for the key that takes a picture of it (`window_capture`, b2604) ------------------------------

/// Every window on the screen, front to back, as `cursio screen windows` lists them.
#[cfg(any(not(windows), any(test, test_support)))]
pub fn windows_on_screen() -> Result<Vec<Window>, String> {
    platform::windows()
}

/// The app that has the keyboard.
#[cfg(any(not(windows), any(test, test_support)))]
pub fn app_in_front() -> Option<Front> {
    platform::front()
}

/// A picture of one window, in the file `out`: the window alone, with no shadow and no sound.
#[cfg(any(not(windows), any(test, test_support)))]
pub fn picture_of_window(window: &Window, out: &Path) -> Result<(), String> {
    platform::capture(window.id, out)
}

/// The elements whose own words are what a window says: its texts, fields, headings and links. A button, a menu and the rest of what the app draws round them are not.
#[cfg(any(not(windows), any(test, test_support)))]
const SPOKEN: [&str; 6] = ["AXStaticText", "AXTextField", "AXTextArea", "AXComboBox", "AXHeading", "AXLink"];

/// How long an app is given to tell the words of a window: one that does not answer is left, and the picture goes without them.
#[cfg(any(not(windows), any(test, test_support)))]
const WORDS_DEADLINE: std::time::Duration = std::time::Duration::from_secs(4);

/// What one element says: a heading or a link, its name (its value where it has no name); a text, its value (its name where it has none); a field, an area or a combo box, its
/// value alone, since what a field is called is no word of the window. A field for a password says nothing.
#[cfg(any(not(windows), any(test, test_support)))]
fn spoken(node: &AxNode) -> Option<String> {
    let role = node.role.trim();
    if node.is_secure() || !SPOKEN.contains(&role) {
        return None;
    }
    let value = node.value.as_deref().map(str::trim).filter(|value| !value.is_empty());
    let name = [node.title.trim(), node.description.trim()].into_iter().find(|name| !name.is_empty());
    let said = match role {
        "AXHeading" | "AXLink" => name.or(value),
        "AXStaticText" => value.or(name),
        _ => value,
    };
    said.map(str::to_string)
}

/// The words that the elements of a window show, one line for each, in the order that the app gave them: what `spoken` says of each, an element's own before those under it. A field for
/// a password and everything under it is never read, a line that is the same as the one before it is said once, a line is cut at `most` characters, and the words stop when they have
/// reached `most`.
#[cfg(any(not(windows), any(test, test_support)))]
pub fn words_of(nodes: &[AxNode], most: usize) -> String {
    fn walk(node: &AxNode, lines: &mut Vec<String>, chars: &mut usize, most: usize) {
        if node.is_secure() || *chars >= most {
            return;
        }
        if let Some(said) = spoken(node) {
            let said = crate::graphemes::head(&said, most).to_string();
            if lines.last() != Some(&said) {
                *chars += said.chars().count() + 1;
                lines.push(said);
            }
        }
        for child in &node.children {
            walk(child, lines, chars, most);
        }
    }
    let (mut lines, mut chars) = (Vec::new(), 0);
    for node in nodes {
        walk(node, &mut lines, &mut chars, most);
    }
    lines.join("\n")
}

/// The words of one window, asked of Accessibility under `WORDS_DEADLINE`: none where the app does not answer in time, shows no words, or macOS has not let Cursio read it. The ask is
/// made on a thread of its own, so that an app that hangs holds that thread and not the capture.
#[cfg(any(not(windows), any(test, test_support)))]
pub fn words_of_window(window: &Window, most: usize) -> Option<String> {
    let window = window.clone();
    let (send, receive) = std::sync::mpsc::channel();
    std::thread::Builder::new()
        .name("window-words".to_string())
        .spawn(move || {
            let _ = send.send(platform::tree(&window, MOST_TREE_DEPTH));
        })
        .ok()?;
    let nodes = receive.recv_timeout(WORDS_DEADLINE).ok()?.ok()?;
    let words = words_of(&nodes, most);
    (!words.is_empty()).then_some(words)
}

#[cfg(any(not(windows), any(test, test_support)))]
impl Window {
    /// Whether a person would call it the window of an app: on the ordinary layer (a menu bar, a Dock and a pop-up are on others), not clear glass, not a
    /// speck, and not what the window server keeps on the screen itself.
    pub fn is_app_window(&self) -> bool {
        self.layer == 0 && self.visible() && !self.is_the_systems() && !self.app.trim().is_empty()
    }

    /// Whether it is Cursio's own window.
    pub fn is_cursios(&self) -> bool {
        is_cursio_window(self, std::process::id() as i32)
    }
}

#[cfg(any(not(windows), any(test, test_support)))]
impl Front {
    /// Whether the app that has the keyboard is Cursio itself.
    pub fn is_cursio(&self) -> bool {
        is_cursio_front(self, std::process::id() as i32)
    }

    /// Whether a window is one of this app's: by the process when the system said it, else by the name.
    pub fn owns(&self, window: &Window) -> bool {
        match self.pid {
            Some(pid) if pid > 0 => window.pid == pid,
            _ => window.app.trim().eq_ignore_ascii_case(self.name.trim()),
        }
    }
}

#[cfg(test)]
mod hostile_tests;
#[cfg(test)]
mod kept_tests;
#[cfg(test)]
mod front_tests;
#[cfg(test)]
mod leave_tests;
#[cfg(test)]
mod access_tests {
    use super::*;

    const NONE: Access = Access { recording: false, accessibility: false };
    const SCREEN_ONLY: Access = Access { recording: true, accessibility: false };
    const MOUSE_ONLY: Access = Access { recording: false, accessibility: true };

    /// A test begins with nothing said and nothing asked: a thread of the test run may have had another test before it.
    fn fresh() {
        pretend_access(None);
        ASKED.with(|asked| asked.borrow_mut().clear());
    }

    /// One sentence: it ends at its one full stop and says nothing after it.
    fn is_one_sentence(text: &str) -> bool {
        text.ends_with('.') && text.matches('.').count() == 1 && text.starts_with(|c: char| c.is_uppercase())
    }

    #[test]
    fn a_run_names_what_macos_allows_in_four_words_and_no_other_word_says_anything() {
        assert_eq!(Access::named("none"), Some(NONE));
        assert_eq!(Access::named("recording"), Some(SCREEN_ONLY));
        assert_eq!(Access::named("accessibility"), Some(MOUSE_ONLY));
        assert_eq!(Access::named("both"), Some(Access::ALL));
        assert_eq!(Access::named(" Both\n"), Some(Access::ALL), "a word is read with no regard for its case and its spaces");
        for word in ["", "all", "yes", "screen", "recording,accessibility"] {
            assert_eq!(Access::named(word), None, "{word:?} says nothing");
        }
    }

    #[test]
    fn nothing_is_said_and_nothing_is_asked_when_macos_has_allowed_both() {
        fresh();
        assert_eq!(Access::ALL.sentence(), None);
        assert_eq!(Access::ALL.first_missing(), None);
        assert_eq!(ask_access(Access::ALL), None, "the button has nothing to ask");
        assert!(asked().is_empty());
    }

    #[test]
    fn with_nothing_allowed_one_sentence_names_the_screen_and_the_mouse_and_the_keyboard() {
        let said = NONE.sentence().expect("a sentence");
        assert!(is_one_sentence(said), "{said}");
        assert!(said.contains("Screen Recording") && said.contains("Accessibility"), "it names both: {said}");
        assert!(said.contains("see the screen") && said.contains("mouse and keyboard"), "and what each is for: {said}");
        assert!(said.starts_with("Cursio "), "and who cannot: {said}");
        assert_eq!(NONE.first_missing(), Some(Need::Recording), "the screen is the first need: the agent has to see");
    }

    #[test]
    fn with_only_the_screen_allowed_the_sentence_names_accessibility_and_not_the_screen() {
        let said = SCREEN_ONLY.sentence().expect("a sentence");
        assert!(is_one_sentence(said), "{said}");
        assert!(said.contains("Accessibility") && said.contains("mouse and keyboard"), "{said}");
        assert!(!said.contains("Screen Recording") && !said.contains("see the screen"), "what is allowed is not said: {said}");
        assert_eq!(SCREEN_ONLY.first_missing(), Some(Need::Accessibility));
    }

    #[test]
    fn with_only_the_mouse_allowed_the_sentence_names_screen_recording_and_not_accessibility() {
        let said = MOUSE_ONLY.sentence().expect("a sentence");
        assert!(is_one_sentence(said), "{said}");
        assert!(said.contains("Screen Recording") && said.contains("see the screen"), "{said}");
        assert!(!said.contains("Accessibility") && !said.contains("mouse and keyboard"), "what is allowed is not said: {said}");
        assert_eq!(MOUSE_ONLY.first_missing(), Some(Need::Recording));
    }

    #[test]
    fn the_two_panes_are_the_two_of_privacy_and_security_that_the_system_opens_by_address() {
        assert!(Need::Recording.pane_address().ends_with("Privacy_ScreenCapture"));
        assert!(Need::Accessibility.pane_address().ends_with("Privacy_Accessibility"));
        for need in [Need::Recording, Need::Accessibility] {
            assert!(need.pane_address().starts_with("x-apple.systempreferences:com.apple.preference.security?"), "{need:?}");
        }
        assert_eq!(
            Need::Recording.pane_address(),
            "x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture",
            "the pointer's card opens the very same one (`region::ask_to_record`)"
        );
    }

    #[test]
    fn what_a_test_says_is_what_the_page_reads_until_it_says_nothing_again() {
        fresh();
        for said in [NONE, SCREEN_ONLY, MOUSE_ONLY, Access::ALL] {
            pretend_access(Some(said));
            assert_eq!(access(), said);
        }
        pretend_access(None);
        // An offscreen run asks no system: what its environment says, or all.
        #[cfg(feature = "offscreen")]
        assert_eq!(access(), said_by_the_run().unwrap_or(Access::ALL));
        // Off a Mac there is nothing to ask either.
        #[cfg(not(target_os = "macos"))]
        assert_eq!(access(), said_by_the_run().unwrap_or(Access::ALL));
    }

    #[test]
    fn the_button_asks_for_the_first_thing_missing_and_a_test_never_asks_the_system() {
        fresh();
        assert_eq!(ask_access(NONE), Some(Need::Recording));
        assert_eq!(ask_access(MOUSE_ONLY), Some(Need::Recording));
        assert_eq!(ask_access(SCREEN_ONLY), Some(Need::Accessibility));
        assert_eq!(ask_access(Access::ALL), None);
        assert_eq!(asked(), vec![Need::Recording, Need::Recording, Need::Accessibility], "each press was counted and none reached macOS");
    }
}

// ---- the platform ------------------------------------------------------------------------------

#[cfg(target_os = "macos")]
use mac as platform;
#[cfg(not(target_os = "macos"))]
use other as platform;

#[cfg(not(target_os = "macos"))]
mod other {
    use super::*;

    pub fn windows() -> Result<Vec<Window>, String> {
        Err(MACOS_ONLY.into())
    }
    pub fn front() -> Option<Front> {
        None
    }
    pub fn can_record() -> bool {
        false
    }
    pub fn can_control() -> bool {
        false
    }
    pub fn ask() {}
    pub fn ask_one(_: Need) {}
    pub fn capture(_: u32, _: &Path) -> Result<(), String> {
        Err(MACOS_ONLY.into())
    }
    pub fn resize(_: &Path, _: u32, _: u32) -> Result<(), String> {
        Err(MACOS_ONLY.into())
    }
    pub fn tree(_: &Window, _: usize) -> Result<Vec<AxNode>, String> {
        Err(MACOS_ONLY.into())
    }
    pub fn press_element(_: &Window, _: &[usize]) -> Result<(), String> {
        Err(MACOS_ONLY.into())
    }
    pub fn move_to(_: f64, _: f64, _: Delivery) -> Result<(), String> {
        Err(MACOS_ONLY.into())
    }
    pub fn click(_: f64, _: f64, _: bool, _: u32, _: Delivery) -> Result<(), String> {
        Err(MACOS_ONLY.into())
    }
    pub fn drag(_: (f64, f64), _: (f64, f64), _: Delivery) -> Result<(), String> {
        Err(MACOS_ONLY.into())
    }
    pub fn scroll(_: f64, _: f64, _: i32, _: Delivery) -> Result<(), String> {
        Err(MACOS_ONLY.into())
    }
    pub fn type_text(_: &str, _: Delivery) -> Result<(), String> {
        Err(MACOS_ONLY.into())
    }
    pub fn press(_: &[Key], _: Delivery) -> Result<(), String> {
        Err(MACOS_ONLY.into())
    }
}

#[cfg(target_os = "macos")]
mod mac {
    use super::*;
    use core_foundation::base::{CFType, TCFType};
    use core_foundation::dictionary::{CFDictionary, CFDictionaryRef};
    use core_foundation::number::CFNumber;
    use core_foundation::string::CFString;
    use core_graphics::access::ScreenCaptureAccess;
    use core_graphics::event::{
        CGEvent, CGEventFlags, CGEventTapLocation, CGEventType, CGMouseButton, EventField, ScrollEventUnit,
    };
    use core_graphics::event_source::{CGEventSource, CGEventSourceStateID};
    use core_graphics::geometry::CGPoint;
    use core_graphics::window::{
        copy_window_info, kCGNullWindowID, kCGWindowAlpha, kCGWindowBounds, kCGWindowLayer,
        kCGWindowListExcludeDesktopElements, kCGWindowListOptionOnScreenOnly, kCGWindowName, kCGWindowNumber,
        kCGWindowOwnerName, kCGWindowOwnerPID,
    };

    /// The windows on the screen, front to back.
    pub fn windows() -> Result<Vec<Window>, String> {
        let info =
            copy_window_info(kCGWindowListOptionOnScreenOnly | kCGWindowListExcludeDesktopElements, kCGNullWindowID)
                .ok_or("the system does not give the list of windows")?;
        let mut windows = Vec::new();
        for item in info.iter() {
            let dictionary: CFDictionary<CFString, CFType> =
                unsafe { CFDictionary::wrap_under_get_rule(*item as CFDictionaryRef) };
            let number = |key| -> Option<f64> {
                let key = unsafe { CFString::wrap_under_get_rule(key) };
                dictionary.find(&key)?.downcast::<CFNumber>()?.to_f64()
            };
            let text = |key| -> Option<String> {
                let key = unsafe { CFString::wrap_under_get_rule(key) };
                Some(dictionary.find(&key)?.downcast::<CFString>()?.to_string())
            };
            let bounds = {
                let key = unsafe { CFString::wrap_under_get_rule(kCGWindowBounds) };
                dictionary.find(&key).and_then(|value| value.downcast::<CFDictionary>())
            };
            let side = |name: &'static str| -> Option<f64> {
                let key = CFString::from_static_string(name);
                let value = bounds.as_ref()?.find(key.as_concrete_TypeRef() as *const _)?;
                unsafe { CFType::wrap_under_get_rule(*value as _) }.downcast::<CFNumber>()?.to_f64()
            };
            let (Some(id), Some(width), Some(height)) =
                (number(unsafe { kCGWindowNumber }), side("Width"), side("Height"))
            else {
                continue;
            };
            windows.push(Window {
                id: id as u32,
                pid: number(unsafe { kCGWindowOwnerPID }).unwrap_or(0.0) as i32,
                app: text(unsafe { kCGWindowOwnerName }).unwrap_or_default(),
                title: text(unsafe { kCGWindowName }).unwrap_or_default(),
                layer: number(unsafe { kCGWindowLayer }).unwrap_or(0.0) as i32,
                alpha: number(unsafe { kCGWindowAlpha }).unwrap_or(1.0),
                x: side("X").unwrap_or(0.0),
                y: side("Y").unwrap_or(0.0),
                width,
                height,
            });
        }
        Ok(windows)
    }

    /// The app that has the keyboard, as Launch Services says (System Events
    /// does not know the apps that have no Dock icon).
    pub fn front() -> Option<Front> {
        let run = |args: &[&str]| -> Option<String> {
            let out = std::process::Command::new("/usr/bin/lsappinfo").args(args).output().ok()?;
            out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
        };
        let asn = run(&["front"])?;
        let asn = asn.trim();
        if !asn.starts_with("ASN:") {
            return None;
        }
        let told = run(&["info", "-only", "name", "-only", "bundleid", "-only", "pid", asn])?;
        parse_front(&told)
    }

    pub fn can_record() -> bool {
        ScreenCaptureAccess.preflight()
    }

    pub fn can_control() -> bool {
        unsafe { AXIsProcessTrusted() != 0 }
    }

    /// Has macOS ask the user, for what is not yet allowed.
    pub fn ask() {
        ask_one(Need::Recording);
        ask_one(Need::Accessibility);
    }

    /// Has macOS ask the user for one thing, when it is not yet allowed: the page of the permissions has a button for each.
    pub fn ask_one(need: Need) {
        match need {
            Need::Recording if !can_record() => {
                ScreenCaptureAccess.request();
            }
            Need::Accessibility if !can_control() => {
                use core_foundation::boolean::CFBoolean;
                let key = unsafe { CFString::wrap_under_get_rule(kAXTrustedCheckOptionPrompt) };
                let options = CFDictionary::from_CFType_pairs(&[(key.as_CFType(), CFBoolean::true_value().as_CFType())]);
                unsafe { AXIsProcessTrustedWithOptions(options.as_concrete_TypeRef()) };
            }
            _ => {}
        }
    }

    #[link(name = "ApplicationServices", kind = "framework")]
    unsafe extern "C" {
        static kAXTrustedCheckOptionPrompt: core_foundation::string::CFStringRef;
        fn AXIsProcessTrusted() -> u8;
        fn AXIsProcessTrustedWithOptions(options: CFDictionaryRef) -> u8;
    }

    /// A picture of a window, in a file. (Without the shadow, and without a
    /// sound.)
    pub fn capture(id: u32, out: &Path) -> Result<(), String> {
        let _ = std::fs::remove_file(out);
        let done = std::process::Command::new("/usr/sbin/screencapture")
            .args(["-x", "-o", "-t", "png", "-l", &id.to_string()])
            .arg(out)
            .output()
            .map_err(|error| format!("screencapture could not be run: {}", crate::io_words::why(&error)))?;
        if !done.status.success() || !out.exists() {
            let said = String::from_utf8_lossy(&done.stderr);
            let said = said.trim();
            return Err(format!(
                "the window {id} could not be pictured{} (is it minimised, or on another desktop?)",
                if said.is_empty() { String::new() } else { format!(": {said}") }
            ));
        }
        Ok(())
    }

    /// A picture made smaller (or as it is: the system's tool does it).
    pub fn resize(path: &Path, width: u32, height: u32) -> Result<(), String> {
        let done = std::process::Command::new("/usr/bin/sips")
            .args(["-z", &height.to_string(), &width.to_string()])
            .arg(path)
            .output()
            .map_err(|error| format!("sips could not be run: {}", crate::io_words::why(&error)))?;
        if done.status.success() { Ok(()) } else { Err("the picture could not be made smaller".to_string()) }
    }

    pub fn tree(window: &Window, depth: usize) -> Result<Vec<AxNode>, String> {
        tree::mac::read_tree(window, depth)
    }

    pub fn press_element(window: &Window, path: &[usize]) -> Result<(), String> {
        tree::mac::press_element(window, path)
    }

    pub use tree::mac::window_focused;

    /// Asks for the app of the window, and no other, to come in front (see `tree::mac::bring_forward`).
    pub fn bring_forward(window: &Window, wanted: &dyn Fn() -> bool) -> Result<impl Fn() -> bool, String> {
        tree::mac::bring_forward(window, wanted)
    }

    pub fn press_element_if(
        window: &Window,
        path: &[usize],
        meant: &dyn Fn(&tree::mac::Found) -> bool,
    ) -> Result<tree::mac::Pressed, String> {
        tree::mac::press_element_if(window, path, meant)
    }

    fn source() -> Result<CGEventSource, String> {
        CGEventSource::new(CGEventSourceStateID::HIDSystemState).map_err(|()| "the system gives no source of events".to_string())
    }

    fn pause(millis: u64) {
        std::thread::sleep(std::time::Duration::from_millis(millis));
    }

    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGEventPostToPid(pid: libc::pid_t, event: core_graphics::sys::CGEventRef);
    }

    fn post(event: &CGEvent, delivery: Delivery) {
        match delivery {
            Delivery::Process(pid) => unsafe {
                let raw = (&**event as *const core_graphics::event::CGEventRef) as core_graphics::sys::CGEventRef;
                CGEventPostToPid(pid as libc::pid_t, raw);
            },
            Delivery::Hid => event.post(CGEventTapLocation::HID),
        }
    }

    fn mouse(
        source: &CGEventSource,
        kind: CGEventType,
        place: (f64, f64),
        button: CGMouseButton,
        clicks: i64,
        delivery: Delivery,
    ) -> Result<(), String> {
        let event = CGEvent::new_mouse_event(source.clone(), kind, CGPoint::new(place.0, place.1), button)
            .map_err(|()| "a mouse event could not be made".to_string())?;
        if clicks > 0 {
            event.set_integer_value_field(EventField::MOUSE_EVENT_CLICK_STATE, clicks);
        }
        post(&event, delivery);
        Ok(())
    }

    pub fn move_to(x: f64, y: f64, delivery: Delivery) -> Result<(), String> {
        mouse(&source()?, CGEventType::MouseMoved, (x, y), CGMouseButton::Left, 0, delivery)?;
        pause(30);
        Ok(())
    }

    pub fn click(x: f64, y: f64, right: bool, clicks: u32, delivery: Delivery) -> Result<(), String> {
        let source = source()?;
        let (down, up, button) = if right {
            (CGEventType::RightMouseDown, CGEventType::RightMouseUp, CGMouseButton::Right)
        } else {
            (CGEventType::LeftMouseDown, CGEventType::LeftMouseUp, CGMouseButton::Left)
        };
        mouse(&source, CGEventType::MouseMoved, (x, y), CGMouseButton::Left, 0, delivery)?;
        pause(60);
        for count in 1..=i64::from(clicks) {
            mouse(&source, down, (x, y), button, count, delivery)?;
            pause(40);
            mouse(&source, up, (x, y), button, count, delivery)?;
            pause(60);
        }
        Ok(())
    }

    pub fn drag(from: (f64, f64), to: (f64, f64), delivery: Delivery) -> Result<(), String> {
        let source = source()?;
        let button = CGMouseButton::Left;
        mouse(&source, CGEventType::MouseMoved, from, button, 0, delivery)?;
        pause(60);
        mouse(&source, CGEventType::LeftMouseDown, from, button, 1, delivery)?;
        pause(80);
        for place in drag_path(from, to) {
            mouse(&source, CGEventType::LeftMouseDragged, place, button, 1, delivery)?;
            pause(15);
        }
        pause(60);
        mouse(&source, CGEventType::LeftMouseUp, to, button, 1, delivery)?;
        pause(60);
        Ok(())
    }

    pub fn scroll(x: f64, y: f64, lines: i32, delivery: Delivery) -> Result<(), String> {
        let source = source()?;
        mouse(&source, CGEventType::MouseMoved, (x, y), CGMouseButton::Left, 0, delivery)?;
        pause(60);
        for step in scroll_steps(lines) {
            // The system counts what goes up as positive.
            let event = CGEvent::new_scroll_event(source.clone(), ScrollEventUnit::LINE, 1, -step, 0, 0)
                .map_err(|()| "a scroll event could not be made".to_string())?;
            post(&event, delivery);
            pause(25);
        }
        Ok(())
    }

    fn flags_of(key: &Key) -> CGEventFlags {
        let mut flags = CGEventFlags::empty();
        for (held, flag) in [
            (key.shift, CGEventFlags::CGEventFlagShift),
            (key.ctrl, CGEventFlags::CGEventFlagControl),
            (key.alt, CGEventFlags::CGEventFlagAlternate),
            (key.cmd, CGEventFlags::CGEventFlagCommand),
        ] {
            if held {
                flags |= flag;
            }
        }
        flags
    }

    fn key_event(
        source: &CGEventSource,
        code: u16,
        down: bool,
        flags: CGEventFlags,
        delivery: Delivery,
    ) -> Result<(), String> {
        let event = CGEvent::new_keyboard_event(source.clone(), code, down)
            .map_err(|()| "a key event could not be made".to_string())?;
        event.set_flags(flags);
        post(&event, delivery);
        Ok(())
    }

    /// The keys of the modifiers, in the order they are pressed.
    fn modifiers(key: &Key) -> Vec<(u16, CGEventFlags)> {
        let mut held = Vec::new();
        for (wanted, code, flag) in [
            (key.ctrl, 59, CGEventFlags::CGEventFlagControl),
            (key.alt, 58, CGEventFlags::CGEventFlagAlternate),
            (key.shift, 56, CGEventFlags::CGEventFlagShift),
            (key.cmd, 55, CGEventFlags::CGEventFlagCommand),
        ] {
            if wanted {
                held.push((code, flag));
            }
        }
        held
    }

    pub fn press(keys: &[Key], delivery: Delivery) -> Result<(), String> {
        let source = source()?;
        for key in keys {
            let held = modifiers(key);
            let mut flags = CGEventFlags::empty();
            for (code, flag) in &held {
                flags |= *flag;
                key_event(&source, *code, true, flags, delivery)?;
                pause(8);
            }
            let flags = flags_of(key);
            key_event(&source, key.code, true, flags, delivery)?;
            pause(25);
            key_event(&source, key.code, false, flags, delivery)?;
            pause(8);
            let mut left = flags;
            for (code, flag) in held.iter().rev() {
                left.remove(*flag);
                key_event(&source, *code, false, left, delivery)?;
                pause(8);
            }
            pause(40);
        }
        Ok(())
    }

    /// Types a text as characters, not as the keys of a layout: what the
    /// layout is makes no difference.
    pub fn type_text(text: &str, delivery: Delivery) -> Result<(), String> {
        let source = source()?;
        for part in typing(text, 12) {
            match part {
                Typed::Return => press(&[Key { code: 36, shift: false, ctrl: false, alt: false, cmd: false }], delivery)?,
                Typed::Tab => press(&[Key { code: 48, shift: false, ctrl: false, alt: false, cmd: false }], delivery)?,
                Typed::Chars(chars) => {
                    for down in [true, false] {
                        let event = CGEvent::new_keyboard_event(source.clone(), 0, down)
                            .map_err(|()| "a key event could not be made".to_string())?;
                        event.set_string(&chars);
                        post(&event, delivery);
                        pause(6);
                    }
                    pause(10);
                }
            }
        }
        Ok(())
    }
}

/// The adapter for one approved Mac window (boundary v1: a JSON object in, a JSON object out). It answers "not armed" to everything until the host
/// (`attended_host::MacPlatform`) arms a lease for a window that a person has lent.
#[cfg(target_os = "macos")]
#[cfg_attr(not(test), allow(dead_code, unused_imports))]
pub mod attended_mac;
#[cfg(all(any(test, test_support), target_os = "macos"))]
pub use attended_mac::handle as attended_mac_handle;

#[cfg(test)]
mod tests {
    use super::*;
    use tree::{MOST_ELEMENT_TEXT, MOST_TREE_ELEMENTS};

    fn window(id: u32, app: &str, title: &str, at: (f64, f64), size: (f64, f64)) -> Window {
        Window {
            id,
            pid: id as i32,
            app: app.to_string(),
            title: title.to_string(),
            layer: 0,
            alpha: 1.0,
            x: at.0,
            y: at.1,
            width: size.0,
            height: size.1,
        }
    }

    fn words(list: &[&str]) -> Vec<String> {
        list.iter().map(|word| word.to_string()).collect()
    }

    #[test]
    fn the_app_in_front_is_read_from_what_launch_services_says() {
        let told = "\"LSDisplayName\"=\"Cursor\"\n\"CFBundleIdentifier\"=\"com.todesktop.230313mzl4w4u92\"\n\"pid\"=19033\n";
        let front = parse_front(told).expect("an app");
        assert_eq!(front.name, "Cursor");
        assert_eq!(front.bundle.as_deref(), Some("com.todesktop.230313mzl4w4u92"));
        assert_eq!(front.pid, Some(19033));
        assert_eq!(parse_front("\"pid\"=5\n"), None);
        assert_eq!(parse_front(""), None);
    }

    #[test]
    fn a_point_is_in_the_window_that_is_in_front_of_those_that_have_it() {
        let windows = vec![
            window(1, "Window Server", "Cursor", (0.0, 0.0), (1000.0, 1000.0)),
            window(2, "Cursio", "", (100.0, 100.0), (300.0, 200.0)),
            window(3, "Editor", "notes", (0.0, 0.0), (800.0, 600.0)),
        ];
        assert_eq!(at(&windows, 150.0, 150.0).map(|window| window.id), Some(2));
        assert_eq!(at(&windows, 50.0, 50.0).map(|window| window.id), Some(3));
        // The edge is in the window; the far edge is not.
        assert_eq!(at(&windows, 100.0, 100.0).map(|window| window.id), Some(2));
        assert_eq!(at(&windows, 400.0, 150.0).map(|window| window.id), Some(3));
        assert_eq!(at(&windows, 900.0, 900.0), None, "the system's own is nobody's");

        let mut glass = windows.clone();
        glass[1].alpha = 0.0;
        assert_eq!(at(&glass, 150.0, 150.0).map(|window| window.id), Some(3), "clear glass is not in front");
        let menubar = vec![window(9, "Window Server", "Menubar", (0.0, 0.0), (1000.0, 30.0))];
        assert_eq!(at(&menubar, 10.0, 10.0).map(|window| window.id), Some(9));
    }

    #[test]
    fn apps_are_named_by_name_or_bundle_without_regard_to_case() {
        let only = words(&["cursio", "com.apple.Safari"]);
        assert!(is_among(&only, "Cursio", None));
        assert!(is_among(&only, "Safari", Some("com.apple.safari")));
        assert!(!is_among(&only, "Cursor", Some("com.todesktop.x")));
        assert!(!is_among(&[], "Cursio", None), "nothing named is not everything");
        let args = Args::read(&words(&["--only", " Cursio, Safari ,,"]), &[], &["--only"]).unwrap();
        assert_eq!(only_of(&args), words(&["Cursio", "Safari"]));
        assert!(only_of(&Args::read(&[], &[], &["--only"]).unwrap()).is_empty());
    }

    #[test]
    fn a_place_of_a_window_is_a_place_of_the_screen() {
        let windows = vec![window(2, "Cursio", "", (100.0, 50.0), (300.0, 200.0))];
        let aimed = aim(&windows, Some(2), 10.0, 20.0).unwrap();
        assert_eq!((aimed.x, aimed.y), (110.0, 70.0));
        assert_eq!(aimed.window.as_ref().map(|window| window.id), Some(2));
        // Without a window the point is the screen's.
        let free = aim(&windows, None, 5.0, 6.0).unwrap();
        assert_eq!((free.x, free.y, free.window), (5.0, 6.0, None));
        // Outside the window is not the window.
        assert!(aim(&windows, Some(2), 300.0, 0.0).unwrap_err().contains("outside window 2"));
        assert!(aim(&windows, Some(2), -1.0, 0.0).is_err());
        assert!(aim(&windows, Some(7), 0.0, 0.0).unwrap_err().contains("no window 7"));
    }

    #[test]
    fn a_command_kept_to_apps_is_refused_where_they_are_not() {
        let windows = vec![
            window(5, "Notes", "", (150.0, 150.0), (100.0, 100.0)),
            window(2, "Safari", "", (100.0, 100.0), (300.0, 200.0)),
        ];
        let only = words(&["Safari"]);
        let inside = |x, y| aim(&windows, None, x, y).unwrap();
        assert_eq!(allow_point(&windows, &only, &inside(110.0, 110.0)), Ok(()));
        let over = allow_point(&windows, &only, &inside(160.0, 160.0)).unwrap_err();
        assert!(over.contains("Notes") && over.contains("kept to Safari"), "{over}");
        let nowhere = allow_point(&windows, &only, &inside(900.0, 900.0)).unwrap_err();
        assert!(nowhere.contains("no window of Safari"), "{nowhere}");
        // Where nothing is asked, anything other than Cursio goes.
        assert_eq!(allow_point(&windows, &[], &inside(900.0, 900.0)), Ok(()));

        // A window that was named must be the one that the click would reach.
        let named = aim(&windows, Some(2), 60.0, 60.0).unwrap();
        let covered = allow_point(&windows, &[], &named).unwrap_err();
        assert!(covered.contains("covered by a window of Notes"), "{covered}");
        let clear = aim(&windows, Some(2), 10.0, 10.0).unwrap();
        assert_eq!(allow_point(&windows, &only, &clear), Ok(()));
    }

    #[test]
    fn keys_are_said_with_what_is_held() {
        let key = |spec: &str| parse_key(spec).unwrap();
        assert_eq!(key("enter"), Key { code: 36, shift: false, ctrl: false, alt: false, cmd: false });
        assert_eq!(key("ESC").code, 53);
        assert_eq!(key("cmd-s"), Key { code: 1, shift: false, ctrl: false, alt: false, cmd: true });
        assert_eq!(key("Command+Shift+4"), Key { code: 21, shift: true, ctrl: false, alt: false, cmd: true });
        assert_eq!(key("ctrl-alt-delete"), Key { code: 117, shift: false, ctrl: true, alt: true, cmd: false });
        assert_eq!(key("shift-tab"), Key { code: 48, shift: true, ctrl: false, alt: false, cmd: false });
        assert_eq!(key("f5").code, 96);
        assert_eq!(key("up").code, 126);
        // A dash is a key too.
        assert_eq!(key("-").code, 27);
        assert_eq!(key("cmd--"), Key { code: 27, shift: false, ctrl: false, alt: false, cmd: true });
        assert_eq!(key("cmd-+").code, 24);
        assert!(parse_key("hyper-x").unwrap_err().contains("not a key"));
        assert!(parse_key("").is_err());
        assert!(parse_key("cmd-").is_err());
    }

    #[test]
    fn the_log_says_what_keys_not_what_was_typed() {
        let keys = |specs: &[&str]| specs.iter().map(|spec| parse_key(spec).unwrap()).collect::<Vec<_>>();
        assert_eq!(describe_keys(&keys(&["cmd-s"])), "cmd-s");
        assert_eq!(describe_keys(&keys(&["enter", "esc"])), "enter esc");
        assert_eq!(describe_keys(&keys(&["shift-tab", "ctrl-c", "f5"])), "shift-tab ctrl-c f5");
        let password = describe_keys(&keys(&["h", "u", "n", "t", "e", "r", "2"]));
        assert_eq!(password, "7 plain keys");
        assert_eq!(describe_keys(&keys(&["tab", "x", "enter"])), "tab enter 1 plain keys");
    }

    #[test]
    fn a_text_is_typed_in_runs_with_return_and_tab_between() {
        assert_eq!(typing("hello", 12), vec![Typed::Chars("hello".into())]);
        assert_eq!(
            typing("a\nb\tc", 12),
            vec![Typed::Chars("a".into()), Typed::Return, Typed::Chars("b".into()), Typed::Tab, Typed::Chars("c".into())]
        );
        assert_eq!(typing("a\r\nb", 12), vec![Typed::Chars("a".into()), Typed::Return, Typed::Chars("b".into())]);
        assert_eq!(typing("\n", 12), vec![Typed::Return]);
        assert!(typing("", 12).is_empty());
        // Cut to what an event holds, never in the middle of a character.
        let runs = typing("abcdefghij", 4);
        assert_eq!(runs, vec![Typed::Chars("abcd".into()), Typed::Chars("efgh".into()), Typed::Chars("ij".into())]);
        let emoji = typing("a\u{1F600}\u{1F600}b", 4);
        assert_eq!(emoji, vec![Typed::Chars("a\u{1F600}".into()), Typed::Chars("\u{1F600}b".into())]);
        let russian = typing("\u{43f}\u{440}\u{438}\u{432}\u{435}\u{442}", 4);
        assert_eq!(russian.len(), 2);
    }

    #[test]
    fn a_picture_is_measured_from_its_header() {
        let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
        png.extend_from_slice(&1800u32.to_be_bytes());
        png.extend_from_slice(&1200u32.to_be_bytes());
        png.extend_from_slice(&[8, 6, 0, 0, 0]);
        assert_eq!(png_size(&png), Some((1800, 1200)));
        assert_eq!(png_size(b"not a png at all, nothing like it"), None);
        assert_eq!(png_size(b""), None);
        assert_eq!(scale_of(1800, 900.0), 2);
        assert_eq!(scale_of(900, 900.0), 1);
        assert_eq!(scale_of(2701, 900.0), 3);
        assert_eq!(scale_of(10, 0.0), 1);
    }

    #[test]
    fn a_scroll_and_a_drag_go_in_steps() {
        assert_eq!(scroll_steps(7), vec![3, 3, 1]);
        assert_eq!(scroll_steps(-4), vec![-3, -1]);
        assert_eq!(scroll_steps(2), vec![2]);
        assert!(scroll_steps(0).is_empty());
        assert_eq!(scroll_steps(500).iter().sum::<i32>(), 500);

        let path = drag_path((0.0, 0.0), (300.0, 0.0));
        assert_eq!(path.len(), 20);
        assert_eq!(path.last(), Some(&(300.0, 0.0)));
        assert!(path.windows(2).all(|pair| pair[1].0 > pair[0].0));
        assert_eq!(drag_path((5.0, 5.0), (5.0, 5.0)).len(), 4, "even a short one takes a few steps");
        assert_eq!(drag_path((0.0, 0.0), (5000.0, 5000.0)).len(), 60);
    }

    #[test]
    fn the_windows_are_told_in_a_table_and_in_json() {
        let windows = vec![window(7, "Cursio", "A very long title that goes on and on and on", (10.0, 20.5), (900.0, 600.0))];
        let text = table(&windows);
        assert!(text.contains("ID"), "{text}");
        assert!(text.contains("Cursio"), "{text}");
        assert!(text.contains("10,20.5"), "{text}");
        assert!(text.contains("900x600"), "{text}");
        assert!(text.contains('\u{2026}'), "a long title is cut: {text}");
        let json: serde_json::Value = serde_json::from_str(&windows_json(&windows)).unwrap();
        assert_eq!(json[0]["id"], 7);
        assert_eq!(json[0]["width"], 900.0);
        assert_eq!(windows_json(&[]), "[]");
    }

    #[test]
    fn what_a_command_needs_is_told_when_it_is_missing() {
        let run = |words: &[&str]| command(&words.iter().map(|word| word.to_string()).collect::<Vec<_>>());
        assert_eq!(run(&[]), 2);
        assert_eq!(run(&["nonsense"]), 2);
        assert_eq!(run(&["--help"]), 0);
        // These are told before anything is touched.
        assert_eq!(run(&["shot"]), 2);
        assert_eq!(run(&["key"]), 2);
        assert_eq!(run(&["click", "x", "y"]), 2);
    }

    #[test]
    fn a_word_that_a_command_does_not_take_is_refused_before_anything_is_done() {
        let mut desk = FakeDesktop::new(vec![window(1, "Safari", "page", (0.0, 0.0), (800.0, 600.0))], None);
        for (line, extra) in [
            ("click 10 20 double", "double"),
            ("click --ref 3 double", "double"),
            ("move 10 20 30", "30"),
            ("drag 1 2 3 4 5", "5"),
            ("scroll 10 20 3 4", "4"),
            ("press 1 2", "2"),
            ("press --ref 1 2", "2"),
            ("windows all", "all"),
            ("front now", "now"),
            ("check yes", "yes"),
            ("log 20", "20"),
            ("shot Safari", "Safari"),
            ("tree Safari", "Safari"),
        ] {
            let words: Vec<&str> = line.split(' ').collect();
            let refused = desk.run(&words).expect_err(line);
            assert!(refused.starts_with(&format!("{extra} is not wanted after `screen {}", words[0])), "{line}: {refused}");
        }
        assert!(desk.events.is_empty(), "something was done for a refused command: {:?}", desk.events);
        assert!(desk.log.is_empty(), "something was written for a refused command: {:?}", desk.log);
    }

    #[test]
    fn the_log_says_why_it_cannot_be_read_and_a_number_of_lines_that_is_no_number_is_refused() {
        let path = Path::new("/data/screen.log");
        let nothing = "nothing was done with the mouse or the keyboard\n";
        assert_eq!(log_text(Err(std::io::ErrorKind::NotFound.into()), path, 40).as_deref(), Ok(nothing));
        let refused = log_text(Err(std::io::ErrorKind::PermissionDenied.into()), path, 40).expect_err("a log that cannot be read is not one that is empty");
        assert!(refused.starts_with("what was done could not be read from /data/screen.log: "), "{refused}");
        assert!(!refused.contains("nothing was done"), "{refused}");
        assert_eq!(log_text(Ok("a\nb\nc\n".into()), path, 2).as_deref(), Ok("b\nc\n"));
        assert_eq!(log_text(Ok("a\nb\nc\n".into()), path, 0).as_deref(), Ok(""));

        let mut desk = FakeDesktop::new(Vec::new(), None);
        desk.log = vec!["one".into(), "two".into(), "three".into()];
        assert_eq!(desk.run(&["log", "-n", "2"]).expect("two lines").1, "two\nthree\n");
        for bad in ["abc", "-5", "2.5", ""] {
            let refused = desk.run(&["log", "-n", bad]).expect_err("a number of lines that is no number");
            assert!(refused.contains("is not a number of lines"), "{bad}: {refused}");
        }
    }

    #[test]
    fn a_tree_whose_numbers_could_not_be_kept_says_so_after_its_elements_and_ends_with_1() {
        let mut desk = FakeDesktop::new(vec![window(5, "Safari", "page", (0.0, 0.0), (800.0, 600.0))], None);
        let button = AxNode { role: "AXButton".into(), title: "Send".into(), enabled: Some(true), frame: Some((10.0, 10.0, 60.0, 28.0)), can_press: true, ..AxNode::default() };
        desk.trees.insert(5, vec![button]);

        let (code, out) = desk.run(&["tree", "--window", "5"]).expect("the elements are told");
        assert_eq!(code, 0, "{out}");
        assert!(!out.contains("could not be kept"), "{out}");

        desk.keep_fails = Some("the disk is full".into());
        let (code, out) = desk.run(&["tree", "--window", "5"]).expect("the elements are told as well");
        assert_eq!(code, 1, "{out}");
        assert!(out.starts_with("[1] AXButton \"Send\""), "{out}");
        assert!(out.trim_end().ends_with("will not find them: the disk is full"), "{out}");
    }

    #[derive(Clone, Debug, PartialEq)]
    enum Posted {
        Move(f64, f64, Delivery),
        Click(f64, f64, bool, u32, Delivery),
        Drag((f64, f64), (f64, f64), Delivery),
        Scroll(f64, f64, i32, Delivery),
        Type(String, Delivery),
        Keys(Vec<Key>, Delivery),
        AxPress(u32, Vec<usize>),
    }

    struct FakeDesktop {
        own_pid: i32,
        can_record: bool,
        can_control: bool,
        windows: Vec<Window>,
        front: Option<Front>,
        trees: std::collections::HashMap<u32, Vec<AxNode>>,
        snapshots: Vec<TreeSnapshot>,
        last_tree_window: Option<u32>,
        log: Vec<String>,
        events: Vec<Posted>,
        /// What a save of the [ref] numbers fails with, where a test has it fail.
        keep_fails: Option<String>,
    }

    impl FakeDesktop {
        fn new(windows: Vec<Window>, front: Option<Front>) -> Self {
            Self {
                own_pid: 4242,
                can_record: true,
                can_control: true,
                windows,
                front,
                trees: std::collections::HashMap::new(),
                snapshots: Vec::new(),
                last_tree_window: None,
                log: Vec::new(),
                events: Vec::new(),
                keep_fails: None,
            }
        }

        fn run(&mut self, cmd: &[&str]) -> Done {
            let (verb, rest) = cmd.split_first().expect("a command verb");
            dispatch(self, verb, &words(rest))
        }
    }

    impl Desktop for FakeDesktop {
        fn own_pid(&self) -> i32 {
            self.own_pid
        }
        fn can_record(&self) -> bool {
            self.can_record
        }
        fn can_control(&self) -> bool {
            self.can_control
        }
        fn ask(&mut self) {}
        fn windows(&self) -> Result<Vec<Window>, String> {
            Ok(self.windows.clone())
        }
        fn front(&self) -> Option<Front> {
            self.front.clone()
        }
        fn note(&mut self, what: &str) {
            self.log.push(what.to_string());
        }
        fn read_log(&self) -> Result<String, std::io::Error> {
            Ok(self.log.join("\n"))
        }
        fn capture(&mut self, _id: u32, out: &Path) -> Result<(), String> {
            let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
            png.extend_from_slice(&300u32.to_be_bytes());
            png.extend_from_slice(&200u32.to_be_bytes());
            png.extend_from_slice(&[8, 6, 0, 0, 0]);
            std::fs::write(out, png).map_err(|error| error.to_string())
        }
        fn resize(&mut self, _path: &Path, _width: u32, _height: u32) -> Result<(), String> {
            Ok(())
        }
        fn tree(&self, window: &Window, _depth: usize) -> Result<Vec<AxNode>, String> {
            Ok(self.trees.get(&window.id).cloned().unwrap_or_default())
        }
        fn save_tree(&mut self, snapshot: &TreeSnapshot) -> Result<(), String> {
            if let Some(why) = &self.keep_fails {
                return Err(why.clone());
            }
            self.last_tree_window = Some(snapshot.window_id);
            self.snapshots.retain(|old| old.window_id != snapshot.window_id);
            self.snapshots.push(snapshot.clone());
            Ok(())
        }
        fn load_tree(&self, window_id: Option<u32>) -> Option<TreeSnapshot> {
            let wanted = window_id.or(self.last_tree_window)?;
            self.snapshots.iter().find(|snap| snap.window_id == wanted).cloned()
        }
        fn press_ax(&mut self, window: &Window, path: &[usize]) -> Result<(), String> {
            self.events.push(Posted::AxPress(window.id, path.to_vec()));
            Ok(())
        }
        fn move_to(&mut self, x: f64, y: f64, delivery: Delivery) -> Result<(), String> {
            self.events.push(Posted::Move(x, y, delivery));
            Ok(())
        }
        fn click(&mut self, x: f64, y: f64, right: bool, clicks: u32, delivery: Delivery) -> Result<(), String> {
            self.events.push(Posted::Click(x, y, right, clicks, delivery));
            Ok(())
        }
        fn drag(&mut self, from: (f64, f64), to: (f64, f64), delivery: Delivery) -> Result<(), String> {
            self.events.push(Posted::Drag(from, to, delivery));
            Ok(())
        }
        fn scroll(&mut self, x: f64, y: f64, lines: i32, delivery: Delivery) -> Result<(), String> {
            self.events.push(Posted::Scroll(x, y, lines, delivery));
            Ok(())
        }
        fn type_text(&mut self, text: &str, delivery: Delivery) -> Result<(), String> {
            self.events.push(Posted::Type(text.to_string(), delivery));
            Ok(())
        }
        fn press(&mut self, keys: &[Key], delivery: Delivery) -> Result<(), String> {
            self.events.push(Posted::Keys(keys.to_vec(), delivery));
            Ok(())
        }
    }

    #[test]
    fn clicking_moving_dragging_or_scrolling_on_cursios_own_window_is_refused_and_logged() {
        let mut own_pid_window = window(9, "helper-window", "Cockpit", (600.0, 100.0), (200.0, 200.0));
        own_pid_window.pid = 4242;
        let windows = vec![
            window(2, "Cursio", "Thread", (100.0, 100.0), (300.0, 200.0)),
            window(5, "Safari", "Docs", (450.0, 100.0), (120.0, 200.0)),
            own_pid_window,
        ];
        let mut desk = FakeDesktop::new(windows, Some(Front { name: "Safari".into(), bundle: None, pid: Some(5) }));

        // Top visible window at (150, 150) is Cursio: click, move, scroll, and drag are all refused.
        for cmd in [
            &["click", "150", "150"][..],
            &["click", "150", "150", "--only", "Cursio"][..],
            &["click", "10", "10", "--window", "2"][..],
            &["move", "150", "150"][..],
            &["scroll", "150", "150", "3"][..],
            &["drag", "150", "150", "500", "150"][..],
            &["drag", "500", "150", "150", "150"][..],
            &["click", "650", "150"][..],
            &["click", "10", "10", "--window", "9"][..],
        ] {
            let before = desk.log.len();
            let err = desk.run(cmd).expect_err("own window must be refused");
            assert_eq!(err, OWN_WINDOW_REFUSAL, "for {cmd:?}");
            assert!(desk.events.is_empty(), "no event may be posted for {cmd:?}");
            assert_eq!(desk.log.len(), before + 1, "refusal must be written to screen.log for {cmd:?}");
            let logged = desk.log.last().unwrap();
            assert!(logged.starts_with("refused: ") && logged.ends_with(OWN_WINDOW_REFUSAL), "{logged}");
        }

        // Clicking a non-Cursio window (Safari at 500, 150) still works.
        let (_, out) = desk.run(&["click", "500", "150"]).expect("other window is allowed");
        assert!(out.contains("Safari window 5"), "{out}");
        assert_eq!(desk.events, vec![Posted::Click(500.0, 150.0, false, 1, Delivery::Process(5))]);
    }

    #[test]
    fn typing_or_pressing_keys_when_cursio_is_in_front_is_refused_and_logged() {
        for front in [
            Front { name: "Cursio".into(), bundle: None, pid: Some(777) },
            Front { name: "cursio".into(), bundle: Some("dev.cursio.terminal".into()), pid: Some(777) },
            Front { name: "Terminal Host".into(), bundle: Some("dev.cursio.terminal".into()), pid: Some(777) },
            Front { name: "Renamed".into(), bundle: None, pid: Some(4242) },
        ] {
            let mut desk = FakeDesktop::new(Vec::new(), Some(front.clone()));
            for cmd in [
                &["type", "--", "rm", "-rf"][..],
                &["type", "--only", "Cursio", "hello"][..],
                &["type", "--only", "Safari", "hello"][..],
                &["key", "cmd-w"][..],
                &["key", "--only", "Cursio", "enter"][..],
            ] {
                let before = desk.log.len();
                let err = desk.run(cmd).expect_err("typing into Cursio must be refused");
                assert_eq!(err, OWN_WINDOW_REFUSAL, "for {front:?} {cmd:?}");
                assert!(desk.events.is_empty());
                assert_eq!(desk.log.len(), before + 1);
                let logged = desk.log.last().unwrap();
                assert!(logged.starts_with("refused: ") && logged.ends_with(OWN_WINDOW_REFUSAL), "{logged}");
            }
        }
    }

    #[test]
    fn looking_at_cursios_own_window_with_windows_or_shot_stays_allowed() {
        let windows = vec![window(2, "Cursio", "Main Thread", (100.0, 100.0), (300.0, 200.0))];
        let mut desk = FakeDesktop::new(windows, Some(Front { name: "Cursio".into(), bundle: None, pid: Some(4242) }));
        desk.trees.insert(
            2,
            vec![AxNode {
                role: "AXButton".into(),
                title: "Send".into(),
                enabled: Some(true),
                frame: Some((120.0, 140.0, 60.0, 28.0)),
                can_press: true,
                ..AxNode::default()
            }],
        );

        let (_, list) = desk.run(&["windows"]).expect("listing windows is allowed");
        assert!(list.contains("Cursio") && list.contains("Main Thread"), "{list}");

        let out_file = std::env::temp_dir().join(format!("cursio-guard-shot-{}.png", std::process::id()));
        let out_str = out_file.to_string_lossy().into_owned();
        let (_, shot) = desk.run(&["shot", "--window", "2", "-o", &out_str]).expect("screenshot of own window is allowed");
        let _ = std::fs::remove_file(&out_file);
        assert!(shot.contains("300x200"), "{shot}");

        let (_, tree_out) = desk.run(&["tree", "--window", "2"]).expect("reading tree of own window is allowed");
        assert!(tree_out.contains("[1] AXButton \"Send\" enabled at 20,40 60x28"), "{tree_out}");
    }

    #[test]
    fn the_window_tree_prints_numbered_refs_in_window_points_and_never_prints_secure_values() {
        let win = window(5, "Safari", "Sign in", (100.0, 50.0), (800.0, 600.0));
        let roots = vec![AxNode {
            role: "AXGroup".into(),
            description: "Login form".into(),
            frame: Some((110.0, 70.0, 400.0, 300.0)),
            children: vec![
                AxNode {
                    role: "AXTextField".into(),
                    title: "Email".into(),
                    value: Some("roman@example.com".into()),
                    enabled: Some(true),
                    focused: true,
                    frame: Some((120.0, 90.0, 200.0, 24.0)),
                    ..AxNode::default()
                },
                AxNode {
                    role: "AXSecureTextField".into(),
                    title: "Password".into(),
                    value: Some("super-secret-password-1".into()),
                    enabled: Some(true),
                    frame: Some((120.0, 130.0, 200.0, 24.0)),
                    ..AxNode::default()
                },
                AxNode {
                    role: "AXTextField".into(),
                    subrole: Some("AXSecureTextField".into()),
                    description: "Token".into(),
                    value: Some("super-secret-token-2".into()),
                    enabled: Some(false),
                    frame: Some((120.0, 170.0, 200.0, 24.0)),
                    ..AxNode::default()
                },
                AxNode {
                    role: "AXButton".into(),
                    title: "Continue".into(),
                    enabled: Some(true),
                    can_press: true,
                    frame: Some((120.0, 210.0, 100.0, 32.0)),
                    ..AxNode::default()
                },
            ],
            ..AxNode::default()
        }];

        let mut desk = FakeDesktop::new(vec![win], None);
        desk.trees.insert(5, roots);
        let (_, out) = desk.run(&["tree", "--app", "Safari"]).expect("tree succeeds");
        let lines: Vec<&str> = out.lines().collect();
        assert_eq!(
            lines,
            vec![
                "[1] AXGroup \"Login form\" at 10,20 400x300",
                "  [2] AXTextField \"Email\" = \"roman@example.com\" enabled focused at 20,40 200x24",
                "  [3] AXSecureTextField \"Password\" enabled at 20,80 200x24",
                "  [4] AXTextField \"Token\" disabled at 20,120 200x24",
                "  [5] AXButton \"Continue\" enabled at 20,160 100x32",
            ]
        );
        assert!(!out.contains("super-secret"), "secure text field values must never appear: {out}");
    }

    #[test]
    fn the_window_tree_is_bounded_in_depth_element_count_and_text_length() {
        let win = window(5, "Notes", "Note", (0.0, 0.0), (500.0, 500.0));

        // 1. Depth bound: build a chain of 10 nested groups.
        let mut deep = AxNode { role: "AXStaticText".into(), title: "leaf".into(), ..AxNode::default() };
        for level in (0..9).rev() {
            deep = AxNode {
                role: "AXGroup".into(),
                title: format!("level-{level}"),
                children: vec![deep],
                ..AxNode::default()
            };
        }
        let (out_d3, snap_d3) = tree::build_outline(&win, std::slice::from_ref(&deep), 3);
        assert_eq!(snap_d3.refs.len(), 3);
        assert!(out_d3.ends_with("... (7 more elements left out)\n"), "{out_d3}");

        // Even if depth > 8 is asked for, it is clamped to MOST_TREE_DEPTH (8).
        let (out_d99, snap_d99) = tree::build_outline(&win, &[deep], 99);
        assert_eq!(snap_d99.depth, MOST_TREE_DEPTH);
        assert_eq!(snap_d99.refs.len(), 8);
        assert!(out_d99.ends_with("... (2 more elements left out)\n"), "{out_d99}");

        // 2. Element count bound (MOST_TREE_ELEMENTS = 400) and text length bound (MOST_ELEMENT_TEXT = 200).
        let long_title = "a".repeat(260);
        let long_value = "v".repeat(260);
        let many: Vec<AxNode> = (0..412)
            .map(|i| AxNode {
                role: "AXStaticText".into(),
                title: if i == 0 { long_title.clone() } else { format!("row-{i}") },
                value: if i == 0 { Some(long_value.clone()) } else { None },
                ..AxNode::default()
            })
            .collect();
        let (out_many, snap_many) = tree::build_outline(&win, &many, 8);
        assert_eq!(snap_many.refs.len(), MOST_TREE_ELEMENTS);
        assert!(out_many.ends_with("... (12 more elements left out)\n"), "{out_many}");
        let first_line = out_many.lines().next().unwrap();
        assert_eq!(snap_many.refs[0].label.chars().count(), MOST_ELEMENT_TEXT);
        assert!(first_line.contains('\u{2026}'), "{first_line}");
        assert!(!first_line.contains(&"a".repeat(201)), "{first_line}");
        assert!(!first_line.contains(&"v".repeat(201)), "{first_line}");
    }

    #[test]
    fn pressing_or_clicking_a_ref_uses_ax_press_or_box_centre_and_refuses_own_window_or_stale_refs() {
        let windows = vec![
            window(5, "Safari", "Form", (100.0, 50.0), (500.0, 400.0)),
            window(2, "Cursio", "Thread", (700.0, 50.0), (400.0, 400.0)),
        ];
        let mut desk = FakeDesktop::new(windows, Some(Front { name: "Safari".into(), bundle: None, pid: Some(5) }));
        desk.trees.insert(
            5,
            vec![
                AxNode {
                    role: "AXButton".into(),
                    title: "Submit".into(),
                    enabled: Some(true),
                    can_press: true,
                    frame: Some((120.0, 90.0, 80.0, 30.0)),
                    ..AxNode::default()
                },
                AxNode {
                    role: "AXStaticText".into(),
                    title: "Plain row".into(),
                    can_press: false,
                    frame: Some((140.0, 150.0, 100.0, 20.0)),
                    ..AxNode::default()
                },
            ],
        );
        desk.trees.insert(
            2,
            vec![AxNode {
                role: "AXButton".into(),
                title: "Own button".into(),
                can_press: true,
                frame: Some((720.0, 70.0, 80.0, 30.0)),
                ..AxNode::default()
            }],
        );

        // Before `screen tree` is run, pressing a ref is refused as stale.
        let before_tree = desk.run(&["press", "1"]).expect_err("no tree yet");
        assert!(before_tree.contains("stale"), "{before_tree}");

        // Take the tree of Safari window 5.
        desk.run(&["tree", "--window", "5"]).expect("tree");

        // [1] supports AXPress -> invokes AXPress directly.
        let (_, pressed) = desk.run(&["press", "1"]).expect("press 1");
        assert!(pressed.contains("pressed [1] AXButton \"Submit\" (Safari window 5)"), "{pressed}");
        assert_eq!(desk.events, vec![Posted::AxPress(5, vec![0])]);
        desk.events.clear();

        // [2] does not support AXPress -> clicks the centre of its box (140 + 50, 150 + 10) = (190, 160).
        let (_, clicked) = desk.run(&["click", "--ref", "2"]).expect("click --ref 2");
        assert!(clicked.contains("clicked [2] 190,160 (Safari window 5)"), "{clicked}");
        assert_eq!(desk.events, vec![Posted::Click(190.0, 160.0, false, 1, Delivery::Process(5))]);
        desk.events.clear();

        // Out-of-range ref is refused with "stale".
        let out_of_range = desk.run(&["press", "99"]).expect_err("out of range");
        assert!(out_of_range.contains("stale"), "{out_of_range}");

        // Mutate the live element's label -> [1] is now stale and refused.
        desk.trees.get_mut(&5).unwrap()[0].title = "Delete Everything".into();
        let changed = desk.run(&["press", "1"]).expect_err("tree changed");
        assert!(changed.contains("stale"), "{changed}");
        assert!(desk.events.is_empty());

        // Reading Cursio's own tree works, but pressing its ref is refused by the Group 1 guard.
        desk.run(&["tree", "--window", "2"]).expect("tree of own window is allowed");
        let own_err = desk.run(&["press", "1"]).expect_err("pressing own window ref must be refused");
        assert_eq!(own_err, OWN_WINDOW_REFUSAL);
        let own_click_err = desk.run(&["click", "--ref", "1", "--window", "2"]).expect_err("clicking own window ref must be refused");
        assert_eq!(own_click_err, OWN_WINDOW_REFUSAL);
        assert!(desk.events.is_empty());
    }

    #[test]
    fn events_are_posted_to_the_target_process_unless_hid_is_asked_for_or_no_process_is_known() {
        let mut safari = window(5, "Safari", "Docs", (100.0, 100.0), (400.0, 300.0));
        safari.pid = 5050;
        let menubar = window(9, "Window Server", "Menubar", (0.0, 0.0), (1000.0, 24.0));
        let windows = vec![menubar, safari.clone()];

        // 1. Pure delivery choice: known window -> Process(pid), --hid -> Hid, unknown target -> Hid.
        assert_eq!(choose_delivery(&windows, Target::Window(&safari), false), Delivery::Process(5050));
        assert_eq!(choose_delivery(&windows, Target::Window(&safari), true), Delivery::Hid);
        assert_eq!(choose_delivery(&windows, Target::Point(200.0, 200.0), false), Delivery::Process(5050));
        assert_eq!(choose_delivery(&windows, Target::Point(200.0, 200.0), true), Delivery::Hid);
        assert_eq!(choose_delivery(&windows, Target::Point(900.0, 900.0), false), Delivery::Hid);
        assert_eq!(choose_delivery(&windows, Target::Point(10.0, 10.0), false), Delivery::Hid);
        assert_eq!(
            choose_delivery(&windows, Target::Front(Some(&Front { name: "Safari".into(), bundle: None, pid: Some(5050) })), false),
            Delivery::Process(5050)
        );
        assert_eq!(
            choose_delivery(&windows, Target::Front(Some(&Front { name: "Safari".into(), bundle: None, pid: Some(5050) })), true),
            Delivery::Hid
        );
        assert_eq!(choose_delivery(&windows, Target::Front(None), false), Delivery::Hid);

        // 2. End-to-end command delivery through Desktop.
        let mut desk = FakeDesktop::new(windows, Some(Front { name: "Safari".into(), bundle: None, pid: Some(5050) }));
        desk.run(&["click", "50", "50", "--window", "5"]).expect("click --window");
        desk.run(&["click", "50", "50", "--window", "5", "--hid"]).expect("click --window --hid");
        desk.run(&["click", "900", "900"]).expect("click empty desktop");
        desk.run(&["move", "200", "200"]).expect("move over Safari");
        desk.run(&["scroll", "200", "200", "4"]).expect("scroll over Safari");
        desk.run(&["drag", "150", "150", "250", "250"]).expect("drag inside Safari");
        desk.run(&["type", "hello"]).expect("type to front app");
        desk.run(&["type", "--hid", "hello"]).expect("type --hid");
        desk.run(&["key", "--window", "5", "enter"]).expect("key --window 5");
        desk.run(&["key", "--hid", "enter"]).expect("key --hid");

        assert_eq!(
            desk.events,
            vec![
                Posted::Click(150.0, 150.0, false, 1, Delivery::Process(5050)),
                Posted::Click(150.0, 150.0, false, 1, Delivery::Hid),
                Posted::Click(900.0, 900.0, false, 1, Delivery::Hid),
                Posted::Move(200.0, 200.0, Delivery::Process(5050)),
                Posted::Scroll(200.0, 200.0, 4, Delivery::Process(5050)),
                Posted::Drag((150.0, 150.0), (250.0, 250.0), Delivery::Process(5050)),
                Posted::Type("hello".into(), Delivery::Process(5050)),
                Posted::Type("hello".into(), Delivery::Hid),
                Posted::Keys(
                    vec![Key { code: 36, shift: false, ctrl: false, alt: false, cmd: false }],
                    Delivery::Process(5050)
                ),
                Posted::Keys(
                    vec![Key { code: 36, shift: false, ctrl: false, alt: false, cmd: false }],
                    Delivery::Hid
                ),
            ]
        );
    }
}

#[cfg(test)]
mod cluster_cut_tests;
#[cfg(test)]
mod disk_failure_tests;
#[cfg(test)]
mod text_folding_tests;
#[cfg(test)]
mod words_tests;
// The command's own contract, `cursio screen attended --help`: unix only, as the command is.
#[cfg(all(test, unix))]
mod attended_help_tests;
// What a system without the command answers for it: the usage names it there too.
#[cfg(all(test, not(unix)))]
mod attended_not_here_tests;
