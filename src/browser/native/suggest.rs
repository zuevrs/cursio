//! The rows under the address field while a person types in it: where Enter could go. The first is what Enter does with the line as it stands (a page, or a search for the words), and the
//! rows after it are pages that the person has been to and that the line is part of (`history`), the pages whose address starts with it first. It is worked out on this Mac from the
//! person's own history and the words typed and nothing else: no word is sent anywhere to be completed, and a search is only made when Enter is pressed on it.

use super::history::{self, History, one_line};
use crate::browser;
use crate::browser::stream;

/// The most rows under the field.
pub const MOST: usize = 6;

/// The longest line that is completed. A paste of a page is not a word being typed, and the history is looked through at every key.
const LONGEST: usize = 200;

/// The longest title or address that a row says (the row cuts what does not fit; this is what it is given).
const MOST_SAID: usize = 160;

/// One row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Row {
    /// Enter opens this address: what the line comes to as one.
    Go(String),
    /// Enter searches for these words.
    Search(String),
    /// A page that the person has been to.
    Visit { url: String, title: String },
}

impl Row {
    /// What the row says first: the address as it is read, the words that are searched for, or the page's title (its address where it has none).
    pub fn title(&self) -> String {
        match self {
            Row::Go(url) => one_line(&plain_address(url), MOST_SAID),
            Row::Search(words) => one_line(words, MOST_SAID),
            Row::Visit { url, title } if title.is_empty() => one_line(&plain_address(url), MOST_SAID),
            Row::Visit { title, .. } => one_line(title, MOST_SAID),
        }
    }

    /// What it says after that, quietly: what Enter does here, or the address of a page whose title took the first place.
    pub fn detail(&self) -> String {
        match self {
            Row::Go(_) => tr!("Open address").to_string(),
            Row::Search(_) => tr!("Search the web").to_string(),
            Row::Visit { title, .. } if title.is_empty() => String::new(),
            Row::Visit { url, .. } => one_line(&plain_address(url), MOST_SAID),
        }
    }

    /// The page that the row opens; a search has none until Enter makes its address.
    pub fn url(&self) -> Option<&str> {
        match self {
            Row::Go(url) | Row::Visit { url, .. } => Some(url),
            Row::Search(_) => None,
        }
    }

    /// Whether the row is what Enter does with the line. That is the field's own to do (it knows which computer the window is on, and what that computer forwards), so a key on this
    /// row goes to the field; the other rows are pages that were seen here, and are opened as they are.
    pub fn is_enter(&self) -> bool {
        !matches!(self, Row::Visit { .. })
    }
}

/// An address as a person reads it: without its scheme, without a leading `www.`, and without the `/` that ends it.
pub fn plain_address(url: &str) -> String {
    let url = url.trim();
    let bare = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://")).unwrap_or(url);
    bare.strip_prefix("www.").unwrap_or(bare).trim_end_matches('/').to_string()
}

/// What Enter does with the line as it stands, as the field reads it (`stream::typed_address`): a page for an address, a search for words, nothing for a line that is neither (a
/// page of the computer's own files, one made of script, a scheme that is no page).
fn enter(typed: &str) -> Option<Row> {
    match stream::typed_address(typed) {
        Ok(page) if browser::address(typed).is_ok_and(|address| address == page) => Some(Row::Go(page)),
        Ok(_) => Some(Row::Search(typed.to_string())),
        Err(_) => None,
    }
}

/// Whether two addresses are the same page, as far as the row's reading goes: the `/` at the end is not a difference.
fn same_page(one: &str, other: &str) -> bool {
    one.trim_end_matches('/') == other.trim_end_matches('/')
}

/// How near a page is to the line: 0 where its address starts with it, 1 where its host has it, 2 anywhere else (the title, the path). The words and the pages are held in the one
/// form that the history's search holds them in (`fold::lower`).
fn nearness(url: &str, typed: &str) -> u8 {
    let said = crate::fold::lower(&plain_address(typed));
    let page = crate::fold::lower(&plain_address(url));
    let host = page.split(['/', '?', '#']).next().unwrap_or_default();
    if page.starts_with(&said) {
        0
    } else if host.contains(&said) {
        1
    } else {
        2
    }
}

/// The rows for a line: what Enter does with it, then the pages of the history that it is part of, at most `MOST` of them all. None for no words and for a paste.
pub fn rows(typed: &str, history: &History) -> Vec<Row> {
    let typed = typed.trim();
    if typed.is_empty() || typed.chars().count() > LONGEST {
        return Vec::new();
    }
    let mut rows: Vec<Row> = enter(typed).into_iter().collect();
    let mut pages = history.list(typed, history::MOST);
    // The sort keeps what the history said (newest first) among the pages that are as near.
    pages.sort_by_key(|visit| nearness(&visit.url, typed));
    for visit in pages {
        if rows.len() >= MOST {
            break;
        }
        if rows.iter().any(|row| row.url().is_some_and(|url| same_page(url, &visit.url))) {
            continue;
        }
        rows.push(Row::Visit { url: visit.url.clone(), title: visit.title.clone() });
    }
    rows
}
