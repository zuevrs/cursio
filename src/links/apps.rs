//! Links that open another program (`vscode://`, `slack://`, `ssh://`, `mailto:`): what a press on one does in a terminal pane.
//!
//! A program can mark any text as a link to any address (`OSC 8`), and the system starts the application that owns the address's scheme.
//! That is what makes `vscode://file/...` in a build's output a way into the editor, and it is what lets a hostile page of output start a
//! program that nobody meant to start. So a press has three answers (`Door`): open it, ask, or leave it alone, and which one is a table of
//! three things (`door`): the setting `app_links` (`Ask first`, `Always`, `Never`), the schemes that the person said `Always open this
//! kind` for (`State::trusted_link_schemes`, kept here for every window and pane of the process), and the scheme itself.
//!
//! The web (`http`, `https`) and `file:` are not in the table: a web page is what a link always was, and a file is shown in Finder and never
//! opened (`links::open`). Some schemes are never opened, whatever is set or trusted: `javascript:`, `vbscript:` and `data:` carry what the
//! page says, `cursio` and `cursio-*` are this window's own marks (`cursio-mark:prompt` is not a link at all), and a scheme with a space or a
//! `+` in it, or one of a single letter (a drive), is not one that the system names an application by.

use crate::config::AppLinks;
use std::cell::{Cell, RefCell};

/// What a press on a link does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Door {
    /// Open it now.
    Open,
    /// Name the scheme and the address, and let the person answer.
    Ask,
    /// Do nothing: the setting is `Never`, or the address is one that is never opened.
    Refuse,
}

/// The longest address that is shown in the sheet and handed to the system. A longer one is a paste of something else.
pub const LONGEST: usize = 2048;

/// The most schemes that are kept as trusted: a person says `Always` for a handful of kinds, and a file that holds thousands is not theirs.
const MOST_TRUSTED: usize = 64;

/// The text before the first colon of an address: what the system names the program by.
fn scheme_text(uri: &str) -> Option<&str> {
    let uri = uri.trim_start();
    let end = uri.find(':')?;
    (end > 0).then(|| &uri[..end])
}

/// Whether `text` is a scheme that the system could name a program by: two to forty letters, digits, `-` and `.`, the first a letter. `git+ssh`,
/// `x y`, `c` (a drive) and the like are not, and a link with one is neither asked about nor trusted.
fn is_scheme(text: &str) -> bool {
    let mut chars = text.chars();
    (2..=40).contains(&text.len())
        && chars.next().is_some_and(|first| first.is_ascii_alphabetic())
        && chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '.')
}

fn is_web_or_file(scheme: &str) -> bool {
    matches!(scheme, "http" | "https" | "file")
}

/// Whether a scheme is one that is never opened, whatever is set and whatever is trusted: the ones that run what the address says (`javascript`, `vbscript`), a page that the address holds
/// (`data`), Cursio's own marks, and the four that Windows hands to a program of its own that acts on the address (b2686): `ms-msdt` (the Support Diagnostic Tool, which runs the
/// parameters of the address), `search-ms` (a search window on a folder of a computer that the address names), `ms-appinstaller` (installs the package that the address points to) and
/// `ms-officecmd` (the way that Office is told what to do by an address). A program that printed such a link is not a person who asked for any of them.
pub fn never_opened(scheme: &str) -> bool {
    matches!(scheme, "javascript" | "vbscript" | "data" | "cursio" | "ms-msdt" | "search-ms" | "ms-appinstaller" | "ms-officecmd") || scheme.starts_with("cursio-")
}

/// Whether an address is fit to be shown in the sheet and given to the system: not too long, with no control character in it and none of those
/// that turn the text round it (the sheet says what the address is, and it must not be made to say something else).
fn is_fit(uri: &str) -> bool {
    let turns = |ch: char| matches!(ch, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2064}' | '\u{2066}'..='\u{2069}' | '\u{feff}');
    uri.chars().count() <= LONGEST && !uri.chars().any(|ch| ch.is_control() || turns(ch))
}

/// The scheme of a link to a program, in lower case: what a sheet names and what `Always open this kind` keeps. None for the web and for files,
/// and for an address that is never opened or has no scheme the system could name a program by.
pub fn scheme_of(uri: &str) -> Option<String> {
    let scheme = scheme_text(uri)?.to_ascii_lowercase();
    (is_scheme(&scheme) && !is_web_or_file(&scheme) && !never_opened(&scheme)).then_some(scheme)
}

/// Whether `uri` is a web address by its scheme (`http` or `https`): the one kind of link that the setting `Open web links in` may send to the Browser of the window.
/// Whether a press opens it at all is `door`'s.
pub fn is_web(uri: &str) -> bool {
    scheme_text(uri).is_some_and(|scheme| scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https"))
}

/// Whether a link that a program marked is a link to a program that a press may ask about or open: what `links::link_at` lets through that
/// is not the web or a file. Whether a press then does anything is `door`'s (the setting may say `Never`).
pub fn is_link(uri: &str) -> bool {
    scheme_of(uri).is_some() && is_fit(uri)
}

/// What a press on `uri` does: `setting` is `app_links`, `trusted` the schemes that were said `Always` for.
///
/// | address            | `Ask first`              | `Always` | `Never` |
/// |--------------------|--------------------------|----------|---------|
/// | web page           | opens                    | opens    | opens   |
/// | `file:` that is there | shown in Finder       | same     | same    |
/// | program's scheme   | asks, opens if trusted   | opens    | refused |
/// | never-opened scheme| refused                  | refused  | refused |
pub fn door(setting: AppLinks, trusted: &[String], uri: &str) -> Door {
    let Some(text) = scheme_text(uri) else { return Door::Refuse };
    let scheme = text.to_ascii_lowercase();
    match scheme.as_str() {
        // The web is what a link always was: it is never asked about. Which addresses are one is `links::allowed`'s.
        "http" | "https" => return if super::allowed(uri) { Door::Open } else { Door::Refuse },
        // A file is shown in Finder and never opened, and only while it is there: `open` would otherwise hand a path that is gone to the system.
        "file" => return if super::local_file(uri).is_some() { Door::Open } else { Door::Refuse },
        _ => {}
    }
    if !is_scheme(&scheme) || never_opened(&scheme) || !is_fit(uri) {
        return Door::Refuse;
    }
    match setting {
        AppLinks::Never => Door::Refuse,
        AppLinks::Always => Door::Open,
        AppLinks::Ask if trusted.contains(&scheme) => Door::Open,
        AppLinks::Ask => Door::Ask,
    }
}

/// How much of an address the sheet shows: the whole of a usual one, and the head of a long one with an ellipsis (what is opened is the whole).
pub fn shown(uri: &str) -> String {
    const SHOWN: usize = 120;
    let uri = uri.trim();
    if uri.chars().count() <= SHOWN {
        return uri.to_string();
    }
    format!("{}\u{2026}", crate::graphemes::head(uri, SHOWN))
}

thread_local! {
    /// The schemes that were said `Always open this kind` for. A window is one thread, so this is one list for each app (as `card::viewed` is);
    /// the settings window, every pane and every window of a Computer read and change this one.
    static TRUSTED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    /// Whether a saved list has been taken into `TRUSTED` yet: the first window to open is the source, and a later one does not bring back a kind
    /// that was removed since (a window's saved list may be older than the removal).
    static LOADED: Cell<bool> = const { Cell::new(false) };
}

/// The schemes that are trusted, in the order they were said.
pub fn trusted() -> Vec<String> {
    TRUSTED.with(|list| list.borrow().clone())
}

/// Whether a kind of link is trusted.
#[cfg(test)]
pub fn is_trusted(scheme: &str) -> bool {
    let scheme = scheme.to_ascii_lowercase();
    TRUSTED.with(|list| list.borrow().contains(&scheme))
}

/// Whether this scheme may be kept as trusted: one of a program, that is not never opened.
fn fit_to_trust(scheme: &str) -> bool {
    is_scheme(scheme) && !is_web_or_file(scheme) && !never_opened(scheme)
}

/// Trusts a kind of link: `Always open this kind`. Whether the list changed (a scheme that is already there, or may not be trusted, changes nothing).
pub fn trust(scheme: &str) -> bool {
    let scheme = scheme.trim().to_ascii_lowercase();
    TRUSTED.with(|list| {
        let mut list = list.borrow_mut();
        if !fit_to_trust(&scheme) || list.contains(&scheme) || list.len() >= MOST_TRUSTED {
            return false;
        }
        list.push(scheme);
        true
    })
}

/// Takes a kind of link off the list: the row's `Remove`. Whether it was there.
pub fn forget(scheme: &str) -> bool {
    let scheme = scheme.trim().to_ascii_lowercase();
    TRUSTED.with(|list| {
        let mut list = list.borrow_mut();
        let before = list.len();
        list.retain(|kept| *kept != scheme);
        list.len() != before
    })
}

/// Takes every kind of link off the list: `Forget saved answers` on the Diagnostics page. Whether there was any.
pub fn forget_all() -> bool {
    TRUSTED.with(|list| {
        let mut list = list.borrow_mut();
        let had = !list.is_empty();
        list.clear();
        had
    })
}

/// Takes the list that a saved window carries (`State::trusted_link_schemes`): what is fit, once each, at most `MOST_TRUSTED`. Only the first
/// call of a run does anything (`LOADED`), so the list is the first window's and a later window cannot bring back what was removed.
pub fn restore(saved: &[String]) {
    if LOADED.with(|loaded| loaded.replace(true)) {
        return;
    }
    TRUSTED.with(|list| {
        let mut list = list.borrow_mut();
        list.clear();
        for scheme in saved {
            let scheme = scheme.trim().to_ascii_lowercase();
            if fit_to_trust(&scheme) && !list.contains(&scheme) && list.len() < MOST_TRUSTED {
                list.push(scheme);
            }
        }
    });
}

/// A run that has not taken a saved list yet and has none trusted: what a test begins from (a test thread is its own run).
#[cfg(test)]
pub fn reset() {
    LOADED.with(|loaded| loaded.set(false));
    TRUSTED.with(|list| list.borrow_mut().clear());
}
