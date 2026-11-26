//! One sentence for each page of the settings: what the page is for (`design51`, his A835: "everything neatly divided and described, like
//! Cursor's"). It stands under the page's title, in the grey of the words under a row, and the search reads it too: a person who looks for
//! a page by what it is for finds it by a word of that sentence (`found_by_lead`), so the head and the search have ONE text.
//!
//! Five pages already opened their body with a line of their own (Agents, Tools, Subscriptions, Cursio plugins and Projects). Those keep what they
//! said: the lead of each is the FIRST sentence of that line, and what follows it stays under the head, where the line stood (`after_lead`), so
//! that a page never says one thing twice and the head and the line do not stand one over the other with two sentences about the same page.
//!
//! The words are the window's (`words_test.rs`), and no lead names a thing that only a Mac has (a page that is a Mac's alone says so in its own
//! rows): none is longer than `MOST` letters, which is two lines of the head at the width of an ordinary window, and the Customize sheet has none
//! (it is not a page of the list, and its body opens with a line of its own).

use super::*;

/// The most letters a lead has. The head gives it the width of the card less the arrows' room and the card's margin (about 500 points at the
/// least ordinary width of the card), which holds 75 letters of the lead's size on a line, so two lines hold 110 with room to spare.
#[cfg(test)]
pub(super) const MOST: usize = 110;

/// What the page is for, as one sentence with its full stop. The sheet of Customize has none.
pub(super) fn lead_of(page: Page) -> &'static str {
    match page {
        Page::General => tr!("What a new tab opens, what Cursio does when it starts, and whether the computer sleeps while agents work."),
        Page::Appearance => tr!("How the window looks: theme and colours, tabs, size, icons and style."),
        Page::Notifications => tr!("When Cursio tells you that an agent has finished or needs you."),
        Page::Shortcuts => tr!("The keys that work from any app and the key of each command in the window."),
        Page::Dictation => tr!("Dictation types what you say into the pane that has the keyboard."),
        Page::Projects => first_sentence(roots::what_it_is()),
        Page::Terminal => tr!("How a Terminal pane works: copy and paste, scrolling, commands, history, the cursor, colours and the font."),
        Page::Agents => tr!(catalogue_page::rows::SENTENCE),
        Page::Rail => tr!("The rail of agents at the edge of the window: when it shows, where it sits, and how tabs show activity."),
        Page::Subscriptions => first_sentence(subscriptions_page::WHAT_IT_IS),
        Page::Tools => first_sentence(tools_page::WHAT_IT_IS),
        Page::Computers => tr!("Computers you reach over ssh: add one, check that Cursio is there, and open tabs and agents on it."),
        Page::Schedules => tr!("Automations start an agent for you at set times, and keep a record of what each run did."),
        Page::Plugins => first_sentence(tr!(plugins_page::LEAD)),
        Page::About => tr!("The version of Cursio you run, how it looks for and gets updates, and where its settings file is."),
        Page::Diagnostics => tr!("What Cursio finds on this computer: agents, session server, logs and plugins, and a report to copy."),
        Page::Customize => "",
        Page::Permissions => tr!("What macOS lets Cursio do, and what stops working where it does not."),
        Page::Places => tr!("Where a plugin may put something in the window, what it may put there, and the limits that hold it."),
        Page::Accounts => tr!("Each agent's accounts in the order they are tried, with how much of its limits each has used."),
        Page::PcSetup => tr!("Check this PC step by step and copy what is missing, so that a Mac can open tabs and agents on it."),
    }
}

/// The first sentence of a longer line, with its full stop: where a page's own line has more than one, the lead is the first and the rest stays
/// under the head. A line of one sentence is its own first.
fn first_sentence(line: &'static str) -> &'static str {
    match line.find(". ") {
        Some(at) => &line[..=at],
        None => line,
    }
}

/// What of a line that opens a page's body is still to be drawn once the head has said the lead: the line without it where it begins with it, and
/// the line itself when it does not. A line that was only the lead is nothing.
pub(super) fn after_lead(page: Page, line: &'static str) -> &'static str {
    let lead = lead_of(page);
    match line.strip_prefix(lead) {
        Some(rest) if !lead.is_empty() => rest.trim_start(),
        _ => line,
    }
}

/// The pages that go with what was typed because of what their lead says, as lines of the results: one for each page that none of its rows was
/// found for (`has_rows` says which), best first. A page that a row of its own is found on is not told a second time, so that no result that
/// stood before is moved or counted twice by a sentence. The line is the page's name and its lead; going to it opens the page.
pub(super) fn found_by_lead(query: &str, has_rows: impl Fn(Page) -> bool) -> Vec<Found> {
    let pages: Vec<Page> = Page::listed_pages().into_iter().filter(|page| !has_rows(*page)).collect();
    let entries: Vec<settings_search::Entry> = pages
        .iter()
        .map(|page| settings_search::Entry { page: page.title(), label: page.title(), detail: lead_of(*page), keywords: "" })
        .collect();
    settings_search::rank(query, &entries)
        .into_iter()
        .map(|hit| {
            let page = pages[hit.index];
            Found { page, title: page.title(), detail: SharedString::from(lead_of(page)), marks: hit.marks, group: None, card: None }
        })
        .collect()
}
