//! Quick Look of the links on the screen (b3544, Command-Y; the Mac's own): the files that the screen of the pane in front
//! names, shown in the system's panel without leaving the window.
//!
//! What this file decides is the text and the disk: which of the lines' words are files that are there (`links::paths`, so a path counts only where a Command-click on it
//! would open the file: in the pane's folder or its project, never one that leaves both), which web addresses were left out, and the one start of the panel. The panel is
//! the system's own (`/usr/bin/qlmanage -p`, a window of its own that steps through what it is given with the arrows), so what it can draw is its business and no reader of a
//! file that anybody may have written is added here. A web address that the screen only names is not fetched for a look: a program's output is not a person who asked for the
//! bytes behind it, so those are counted and said, and the click stays what opens them. The one that the pointer is on is fetched: pointing at it and pressing the key, or choosing
//! `Quick Look` in the menu over it, is the ask (`fetch`, which saves the page for the panel). Where the switch `CURSIO_QUICKLOOK_PANEL=1` is set the same panel is started in the
//! window's own process (`in_window`, `QLPreviewPanel`, which comes in front of the window and goes back to it) and the child program is the way it falls back to; the switch
//! is off until a person has looked at that panel in a window.
//!
//! The pane's own part (which lines are on its screen, and whether its program is the way to another computer) is `view::quick_look`; the window's part (the command, the key,
//! the line that says why nothing was shown) is `workspace::quick_look`.

use crate::links::{self, paths};
use std::path::{Path, PathBuf};

pub mod fetch;

/// The most files that one press shows: the panel steps through them with the arrows, and a screen of paths that are all there is a listing, not a thing to look at.
pub const MOST: usize = 12;

/// What the screen of one pane holds for Quick Look.
#[derive(Debug, PartialEq, Eq)]
pub enum Seen {
    /// Files that are there on this Mac, in the order the screen names them, each once.
    Files(Vec<PathBuf>),
    /// No file, and how many web addresses the screen names (those are the click's, so they are only counted).
    Nothing { web: usize },
    /// What runs in the pane is the way to another computer: the paths on its screen are that computer's, and a file of the same name here is not the one they mean.
    Elsewhere,
}

/// What the pointer rests on that Quick Look can show: a file that is there on this Mac, or the page behind a web address.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    File(PathBuf),
    Web(String),
}

/// What a link of the screen (`TerminalView::link_under`) is to Quick Look: the file that a written path names, or that a `file:` address names, else the page of a web address. A mail address,
/// an FTP address and a link that starts a program have nothing to look at.
pub fn target_of(link: &links::Link) -> Option<Target> {
    if let Some(file) = &link.file {
        return Some(Target::File(file.path.clone()));
    }
    if let Some(path) = links::local_file(&link.uri) {
        return Some(Target::File(path));
    }
    links::apps::is_web(&link.uri).then(|| Target::Web(link.uri.clone()))
}

/// What a line of the menu over a link calls the target of Quick Look (`Quick Look \u{201c}name\u{201d}`): the file's own name, or the host of the address with its port and the end of its path
/// (the one page of a site that it is, where the host alone would be the same word for every page of it; a login in the address is left out), the longest of them cut at twenty-eight letters with
/// an ellipsis.
pub fn name_of(target: &Target) -> String {
    let name = match target {
        Target::File(path) => path.file_name().map_or_else(|| path.to_string_lossy().into_owned(), |name| name.to_string_lossy().into_owned()),
        Target::Web(address) => {
            let rest = address.split_once("://").map_or(address.as_str(), |(_, rest)| rest);
            let ends = rest.find(['/', '?', '#']).unwrap_or(rest.len());
            let host = rest[..ends].rsplit('@').next().unwrap_or(&rest[..ends]);
            let path = rest[ends..].strip_prefix('/').map_or("", |path| path.split(['?', '#']).next().unwrap_or(path));
            let pieces: Vec<&str> = path.split('/').filter(|piece| !piece.is_empty()).collect();
            match pieces.as_slice() {
                [] => host.to_string(),
                [one] => format!("{host}/{one}"),
                [one, two] => format!("{host}/{one}/{two}"),
                [.., last] => format!("{host}/\u{2026}/{last}"),
            }
        }
    };
    if name.chars().count() <= 28 {
        return name;
    }
    format!("{}\u{2026}", crate::graphemes::head(&name, 27))
}

/// The files of a press with the one that the pointer is on first, so that the panel opens on it and the arrows step to the rest: no more than `MOST`, the one that was pointed at kept.
pub fn pointed_first(mut files: Vec<PathBuf>, pointed: Option<&Path>) -> Vec<PathBuf> {
    let Some(pointed) = pointed else { return files };
    files.retain(|file| file != pointed);
    files.insert(0, pointed.to_path_buf());
    files.truncate(MOST);
    files
}

/// What these lines (the logical lines of a screen, as characters) name: the files that are there, each once and in the order they stand, no more than `MOST`, and else how
/// many web addresses they have. `folder` is where the pane's program runs (none when it is not known: nothing is then a file, and the web addresses are still counted) and `project` the root of the repository it is in, as `links::file_at` takes them.
pub fn found_in(lines: &[Vec<char>], folder: Option<&Path>, project: Option<&Path>) -> Seen {
    let mut files: Vec<PathBuf> = Vec::new();
    let mut web = 0;
    for text in lines {
        web += links::find_addresses(text)
            .into_iter()
            .filter(|range| links::apps::is_web(&text[range.clone()].iter().collect::<String>()))
            .count();
        for written in paths::all_written(text) {
            if files.len() == MOST {
                break;
            }
            if let Some(path) = paths::resolve(&written.path, folder, project)
                && !files.contains(&path)
            {
                files.push(path);
            }
        }
    }
    if files.is_empty() { Seen::Nothing { web } } else { Seen::Files(files) }
}

/// Shows these files in Quick Look and says whether a panel is up for them (false: there was nothing to show, or the system has no panel to start). A press while the panel of the
/// one before is still up puts that panel away and shows nothing new, as the key of Finder's own does (that is also how a person closes it with the keyboard still in the window).
pub fn show(files: &[PathBuf]) -> bool {
    !files.is_empty() && present(files)
}

/// Puts away the panel of the press before when it is still up, and says whether there was one. The key over an address does that first, as the key over files does inside `show`, so that one
/// press closes what the last one opened and no page is fetched for it.
pub fn put_away() -> bool {
    #[cfg(all(target_os = "macos", not(test)))]
    {
        put_away_panel()
    }
    #[cfg(not(all(target_os = "macos", not(test))))]
    {
        false
    }
}

/// A test starts no program: it keeps what it was asked to show, for `shown_in_test`.
#[cfg(test)]
fn present(files: &[PathBuf]) -> bool {
    SHOWN.with(|shown| shown.borrow_mut().push(files.to_vec()));
    true
}

/// A scripted run draws no panel of the system's: it writes one line for each file to the file that `CURSIO_OPENED` names (as `links::open` writes the address that it was asked
/// to open), so that a script can read what a press would have shown.
#[cfg(not(test))]
fn present(files: &[PathBuf]) -> bool {
    if std::env::var_os("CURSIO_SCRIPT").is_none() {
        return start(files);
    }
    if let Some(record) = std::env::var_os("CURSIO_OPENED") {
        use std::io::Write as _;
        let Ok(mut log) = std::fs::OpenOptions::new().create(true).append(true).open(record) else { return false };
        for file in files {
            let _ = writeln!(log, "quicklook {}", crate::acp::file_uri(file));
        }
    }
    true
}

/// The name of the switch that starts the system's panel in the window's own process (`in_window`) in place of the child program. It is off until a person has looked at that panel in
/// a window of Cursio's: it is a native panel that no test here can draw.
#[cfg(all(target_os = "macos", feature = "gui", not(test)))]
const PANEL_SWITCH: &str = "CURSIO_QUICKLOOK_PANEL";

/// Whether the switch asks for the panel in the window: it is `1`, and nothing else is.
#[cfg(all(target_os = "macos", feature = "gui"))]
fn wants_the_panel(value: Option<&std::ffi::OsStr>) -> bool {
    value.is_some_and(|value| value == "1")
}

/// The panel of the press that is still up: the child that `start` made, kept so that the next press puts it away.
#[cfg(all(target_os = "macos", not(test)))]
static PANEL: std::sync::Mutex<Option<std::process::Child>> = std::sync::Mutex::new(None);

/// The panel of the child program, put away: true when it was still up.
#[cfg(all(target_os = "macos", not(test)))]
fn put_away_child(panel: &mut Option<std::process::Child>) -> bool {
    let Some(mut up) = panel.take() else { return false };
    let running = matches!(up.try_wait(), Ok(None));
    let _ = up.kill();
    let _ = up.wait();
    running
}

/// The panel of the press before, put away wherever it is up: in this process (the switch) or the child program's.
#[cfg(all(target_os = "macos", not(test)))]
fn put_away_panel() -> bool {
    #[cfg(feature = "gui")]
    {
        if wants_the_panel(std::env::var_os(PANEL_SWITCH).as_deref()) && in_window::put_away() {
            return true;
        }
    }
    let Ok(mut panel) = PANEL.lock() else { return false };
    put_away_child(&mut panel)
}

#[cfg(all(target_os = "macos", not(test)))]
fn start(files: &[PathBuf]) -> bool {
    use std::process::{Command, Stdio};
    // The system's panel in this window's own process, where the switch asks for it and it can be started here; else the child program shows the files, as it always did.
    #[cfg(feature = "gui")]
    {
        if wants_the_panel(std::env::var_os(PANEL_SWITCH).as_deref())
            && let Some(up) = in_window::show(files)
        {
            return up;
        }
    }
    let Ok(mut panel) = PANEL.lock() else { return false };
    if put_away_child(&mut panel) {
        return true;
    }
    match Command::new("/usr/bin/qlmanage").arg("-p").args(files).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() {
        Ok(child) => {
            *panel = Some(child);
            true
        }
        Err(_) => false,
    }
}

/// Another system has no panel of this kind to start.
#[cfg(all(not(target_os = "macos"), not(test)))]
fn start(_files: &[PathBuf]) -> bool {
    false
}

#[cfg(test)]
thread_local! {
    static SHOWN: std::cell::RefCell<Vec<Vec<PathBuf>>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// What `show` was asked to show on this thread so far, in order, and forgets it.
#[cfg(test)]
pub fn shown_in_test() -> Vec<Vec<PathBuf>> {
    SHOWN.with(|shown| std::mem::take(&mut *shown.borrow_mut()))
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod fetch_tests;

#[cfg(test)]
mod target_tests;

#[cfg(all(target_os = "macos", feature = "gui", not(test)))]
mod in_window;

#[cfg(all(test, target_os = "macos", feature = "gui"))]
mod panel_switch_tests;
