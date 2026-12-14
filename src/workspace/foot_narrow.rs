//! The words typed in the filter of the foot narrow the list as they are typed (`b3343`).
//!
//! The tabs are kept by their name, the words under it, the folder, the project they stand under and the lines of their panes (`narrowed_by`); the tabs of the other computers the same way, and a
//! computer none of whose tabs is asked for, nor its own name, is left out as `Only online` leaves one out; and the sessions of the group `Earlier` take the words as the words of their own
//! filter (`with_foot_words`). Every word has to be found, in any order and in any case. No fold puts a row away while words are typed. The words are not kept: a window that starts again has an
//! empty filter.

use super::*;
use crate::sidebar::{Row, Section};

/// The words of a filter: what was typed, cut at its blanks and put in the one case that the Sessions' filter reads them in.
pub(super) fn words_of(typed: &str) -> Vec<String> {
    typed.split_whitespace().map(crate::fold::lower).collect()
}

/// The words of a filter in the forms that a row may be found by: as they were typed (the first), and where the query reads so, as the same keys on the other layout (`ыкс` is `src`:
/// `fuzzy::other_layout`), for a person who forgot which one was on. A row is kept when every word of one form is in it (`any_form_found`).
pub(super) fn forms_of(typed: &str) -> Vec<Vec<String>> {
    let mut forms = vec![words_of(typed)];
    forms.extend(crate::fuzzy::other_layout(typed).map(|text| words_of(&text)));
    forms
}

/// Whether the words of one of the `forms` are all in the `places` (`all_found`).
pub(super) fn any_form_found(forms: &[Vec<String>], places: &[&str]) -> bool {
    forms.iter().any(|words| all_found(words, places))
}

/// Whether every one of `words` is in one of the `places` (in any case): a filter with no word lets everything through.
pub(super) fn all_found(words: &[String], places: &[&str]) -> bool {
    if words.is_empty() {
        return true;
    }
    let hay: Vec<String> = places.iter().map(|place| crate::fold::lower(place)).collect();
    words.iter().all(|word| hay.iter().any(|place| place.contains(word.as_str())))
}

/// Whether a row of the list is what the words ask for: its name, what it says under it, its folder, the project it stands under and the lines of its panes, besides `also` (the
/// name of the project's heading, the name of the computer).
fn row_found(row: &Row, forms: &[Vec<String>], also: &[&str]) -> bool {
    let project = row.project.as_deref().and_then(|folder| folder.file_name()).and_then(|name| name.to_str()).unwrap_or_default();
    let mut places: Vec<&str> = vec![row.title.as_str(), row.second.as_str(), row.folder.as_deref().unwrap_or_default(), project];
    for each in &row.each {
        places.push(each.title.as_str());
        places.push(each.words.as_str());
    }
    places.extend_from_slice(also);
    any_form_found(forms, &places)
}

/// The sections with only the rows that the words ask for, and no heading, group or computer that is left with none. `also` is a place for the words to be found in besides the rows' own, the
/// name of a computer.
pub(super) fn narrowed_by(rows: &[Row], mut sections: Vec<Section>, typed: &str, also: &str) -> Vec<Section> {
    let forms = forms_of(typed);
    if forms[0].is_empty() {
        return sections;
    }
    for section in &mut sections {
        for group in &mut section.groups {
            let name = group.name.as_str();
            group.rows.retain(|at| row_found(&rows[*at], &forms, &[name, also]));
        }
        section.groups.retain(|group| !group.rows.is_empty());
    }
    sections.retain(|section| !section.groups.is_empty());
    sections
}

/// The words that the Sessions are asked for when `own` is typed in the field of their panel and `foot` in the foot of the list: both are asked, so both have to be found.
pub(super) fn joined(own: &str, foot: &str) -> String {
    match (own.is_empty(), foot.is_empty()) {
        (_, true) => own.to_string(),
        (true, false) => foot.to_string(),
        (false, false) => format!("{own} {foot}"),
    }
}

impl Workspace {
    /// The words that the Sessions of the list are asked for: what the Sessions panel's own field says and what the foot says (`joined`).
    pub(super) fn with_foot_words(&self, own: String, cx: &gpui_kit::App) -> String {
        joined(&own, &self.foot_text(cx))
    }

    /// The name of the computer in front when more than one is open: its tabs are found by it, as the tabs of another computer are. None with one computer, whose name the list does not say.
    pub(super) fn foot_computer(&self, cx: &gpui_kit::App) -> String {
        let machines = self.machines.read(cx);
        if machines.chips.len() < 2 {
            return String::new();
        }
        machines.chips.get(machines.active).map(|chip| chip.name.to_string()).unwrap_or_default()
    }
}
