//! One sentence for each page of the settings: what the page is for, at most ten words, on ONE line under its title in the grey of the words under a row
//! (`design51`, his A835: "everything neatly divided and described, like Cursor's"; the calm shape of the zone cut them from two lines to one). The search reads it
//! too: a person who looks for a page by what it is for finds it by a word of that sentence (`found_by_lead`), so the head and the search have ONE text.
//!
//! Five pages open their body with a line of their own (Agents, Tools, Subscriptions, Cursio plugins and Projects). For Agents, Tools, the Cursio plugins and Projects the lead is the
//! FIRST sentence of that line, which is short; for Usage and limits the first sentence is too long for a lead, so the head says a shorter one of its own and the line goes on from the
//! sentence it replaced (`after_lead`). What follows stays under the head, where the line stood, so that a page never says one thing twice.
//!
//! The words are the window's (`words_test.rs`), and no lead names a thing that only a Mac has (a page that is a Mac's alone says so in its own rows): none is longer than
//! `MOST` letters or `calm::PURPOSE_WORDS_MOST` words, and the Customize sheet has none (it is not a page of the list, and its body opens with a line of its own).

use super::*;

/// The most letters a lead has: one line of the head at the least ordinary width of the card (about 500 points, where a line holds 75 letters of the lead's size), with room to spare.
#[cfg(test)]
pub(super) const MOST: usize = 70;

/// What the page is for, as one sentence with its full stop. The sheet of Customize has none.
pub(super) fn lead_of(page: Page) -> &'static str {
    match page {
        Page::General => tr!("Startup, new tabs and sleep."),
        Page::Appearance => tr!("Theme, tabs, size, icons and style."),
        Page::Notifications => tr!("When an agent finishes or needs you."),
        Page::Shortcuts => tr!("Global keys and the key of each command."),
        Page::Dictation => tr!("Type by voice into the focused pane."),
        Page::Projects => first_sentence(roots::what_it_is()),
        Page::Terminal => tr!("Copy, scrolling, history, colors and font."),
        Page::Agents => tr!(catalogue_page::rows::SENTENCE),
        Page::Rail => tr!("When the rail shows, and where."),
        Page::Subscriptions => tr!("Each agent\u{2019}s plan: what is used and when it resets."),
        Page::Tools => first_sentence(tools_page::WHAT_IT_IS),
        Page::Computers => tr!("Computers you reach over ssh."),
        Page::Schedules => tr!("Agents that start at set times."),
        Page::Plugins => first_sentence(tr!(plugins_page::LEAD)),
        Page::About => tr!("Which Cursio runs, and where to find help."),
        Page::Updates => tr!("Cursio and your agents: what runs and what is newest."),
        Page::Diagnostics => tr!("What Cursio finds on this computer."),
        Page::Customize => "",
        Page::Permissions => tr!("What macOS lets Cursio do."),
        Page::Places => tr!("Where plugins may put things, and their limits."),
        Page::Accounts => tr!("Each agent's accounts, in the order tried."),
        Page::PcSetup => tr!("Check this PC step by step."),
    }
}

/// The pages whose own line opens with a sentence too long to be their lead: the head says a short one, and the line goes on from the sentence it replaces.
const SHORTENED: [Page; 1] = [Page::Subscriptions];

/// The first sentence of a longer line, with its full stop: where a page's own line has more than one, the lead is the first and the rest stays
/// under the head. A line of one sentence is its own first.
fn first_sentence(line: &'static str) -> &'static str {
    match line.find(". ") {
        Some(at) => &line[..=at],
        None => line,
    }
}

/// What of a line that opens a page's body is still to be drawn once the head has said the lead: the line without it where it begins with it, the line without its first
/// sentence where the head's lead replaced that sentence (`SHORTENED`), and the line itself when it does not. A line that was only the lead is nothing.
pub(super) fn after_lead(page: Page, line: &'static str) -> &'static str {
    let lead = lead_of(page);
    match line.strip_prefix(lead) {
        Some(rest) if !lead.is_empty() => rest.trim_start(),
        _ if SHORTENED.contains(&page) => line.find(". ").map_or("", |at| line[at + 2..].trim_start()),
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
