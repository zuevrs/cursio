//! What the list of tabs at the side remembers about each tab and about the sections a person made in it (`list_sort`, the sections of the list): the names of the sections in the order the
//! person gave them, the section each tab is in, and when each tab was first seen. The model has no window in it: the list reads it (`sidebar::Kept`) and the window writes it
//! (`workspace::list_sections`).
//!
//! A tab is named by its number while the window runs and by the numbers of its panes in the layout file, as the muted tabs are: the number of a tab is made again at every start, and the
//! number of a pane is what the layout names a tab by (`config::ListTab`, `config::LAYOUT_KEYS`).

use crate::config::ListTab;
use std::collections::HashMap;

/// The most letters a section's name has; a longer one is cut at a whole cluster (`graphemes::head`).
pub const NAME_MOST: usize = 40;

/// The sections and the marks of the tabs.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct ListMemory {
    names: Vec<String>,
    section: HashMap<u64, String>,
    opened: HashMap<u64, u64>,
}

/// What a name that was typed becomes: one line with no control letter and no blank at either end, cut at `NAME_MOST` letters by whole clusters. None for a name
/// that has nothing left. Only the start of the text is read (four times what is kept), as the name of this Mac is, so a name of 20 MB costs what a short one does.
pub fn clean(typed: &str) -> Option<String> {
    let line: String = crate::graphemes::head(typed, 4 * NAME_MOST).chars().filter(|letter| !letter.is_control()).collect();
    let cut = crate::graphemes::head(line.trim(), NAME_MOST).trim_end();
    (!cut.is_empty()).then(|| cut.to_string())
}

/// Whether two names are the same section: the list does not tell `Review` from `review`, nor a name from the same letters written the other way (a letter and its mark apart are the
/// letter in one character, and the dotted capital `İ` is the `i` of a keyboard).
fn same(a: &str, b: &str) -> bool {
    crate::fold::lower(a) == crate::fold::lower(b)
}

impl ListMemory {
    /// The sections, in the order they are listed.
    pub fn names(&self) -> &[String] {
        &self.names
    }

    /// The section the tab is in, when it is in one.
    pub fn section_of(&self, tab: u64) -> Option<&str> {
        self.section.get(&tab).map(String::as_str)
    }

    /// When the tab was first seen, if this list knows.
    pub fn opened_of(&self, tab: u64) -> Option<u64> {
        self.opened.get(&tab).copied()
    }

    /// The name that is kept for `typed`: the section that has it already (the list does not tell two of one name apart), else None.
    pub fn named(&self, typed: &str) -> Option<&str> {
        let wanted = clean(typed)?;
        self.names.iter().map(String::as_str).find(|name| same(name, &wanted))
    }

    /// The name a new section is given until the person says another: `base`, then `base 2`, `base 3` ... the first that no section has.
    pub fn fresh_name(&self, base: &str) -> String {
        let mut name = base.to_string();
        let mut n = 2;
        while self.names.iter().any(|have| same(have, &name)) {
            name = format!("{base} {n}");
            n += 1;
        }
        name
    }

    /// Makes the section at the end of the list. The name it is kept under is returned; None when the name has nothing in it or a section has it already.
    pub fn add(&mut self, typed: &str) -> Option<String> {
        let name = clean(typed)?;
        if self.names.iter().any(|have| same(have, &name)) {
            return None;
        }
        self.names.push(name.clone());
        Some(name)
    }

    /// The section `old` is called `typed` from now on, and its tabs stay in it. The name it has now is returned; None when there is no such section, the new name has
    /// nothing in it or another section has it (the section itself may change only the case of its letters).
    pub fn rename(&mut self, old: &str, typed: &str) -> Option<String> {
        let name = clean(typed)?;
        let at = self.names.iter().position(|have| have == old)?;
        if self.names.iter().enumerate().any(|(other, have)| other != at && same(have, &name)) {
            return None;
        }
        for kept in self.section.values_mut().filter(|kept| kept.as_str() == old) {
            *kept = name.clone();
        }
        self.names[at] = name.clone();
        Some(name)
    }

    /// Takes the section away; its tabs go back to the projects they are in. False when there was none by that name.
    pub fn delete(&mut self, name: &str) -> bool {
        let Some(at) = self.names.iter().position(|have| have == name) else { return false };
        self.names.remove(at);
        self.section.retain(|_, kept| kept != name);
        true
    }

    /// Puts the section `name` before the section `before`, or at the end when `before` is None. False when nothing moved.
    pub fn move_before(&mut self, name: &str, before: Option<&str>) -> bool {
        let Some(from) = self.names.iter().position(|have| have == name) else { return false };
        let moved = self.names.remove(from);
        let to = match before {
            Some(before) => match self.names.iter().position(|have| have == before) {
                Some(to) => to,
                None => {
                    self.names.insert(from, moved);
                    return false;
                }
            },
            None => self.names.len(),
        };
        self.names.insert(to, moved);
        to != from
    }

    /// Moves the section one place up (`-1`) or down (`1`) the list. False at the end of the list.
    pub fn shift(&mut self, name: &str, by: i32) -> bool {
        let Some(from) = self.names.iter().position(|have| have == name) else { return false };
        let to = from as i64 + i64::from(by);
        if to < 0 || to >= self.names.len() as i64 {
            return false;
        }
        self.names.swap(from, to as usize);
        true
    }

    /// Puts the tab in the section, or takes it out of the one it is in when `name` is None. False when the tab already stood so, or the section is not one.
    pub fn put(&mut self, tab: u64, name: Option<&str>) -> bool {
        match name {
            Some(name) => {
                if !self.names.iter().any(|have| have == name) || self.section.get(&tab).is_some_and(|kept| kept == name) {
                    return false;
                }
                self.section.insert(tab, name.to_string());
                true
            }
            None => self.section.remove(&tab).is_some(),
        }
    }

    /// Notes when a tab was first seen, once: a tab that was stamped keeps its time. True when this is new.
    pub fn stamp(&mut self, tab: u64, now: u64) -> bool {
        match self.opened.entry(tab) {
            std::collections::hash_map::Entry::Occupied(_) => false,
            std::collections::hash_map::Entry::Vacant(room) => {
                room.insert(now);
                true
            }
        }
    }

    /// Lets go of the tabs that are not there any more (closed, or moved into another tab). True when something went. A tab that was closed and can be brought back takes its section
    /// with it in its own record (`ClosedTab::section`): the tab that comes back is a new one, with a number of its own, so this memory could not name it.
    pub fn forget_gone(&mut self, alive: impl Fn(u64) -> bool) -> bool {
        let (before, stamped) = (self.section.len(), self.opened.len());
        self.section.retain(|tab, _| alive(*tab));
        self.opened.retain(|tab, _| alive(*tab));
        before != self.section.len() || stamped != self.opened.len()
    }

    /// What the layout file keeps: the sections in their order, and the tabs that have a mark, each by the numbers of its panes (`panes_of` says them; a tab with none
    /// is not written, it could not be found again).
    pub fn saved(&self, panes_of: impl Fn(u64) -> Vec<u32>) -> (Vec<String>, Vec<ListTab>) {
        let mut tabs: Vec<u64> = self.section.keys().chain(self.opened.keys()).copied().collect();
        tabs.sort_unstable();
        tabs.dedup();
        let marks = tabs
            .into_iter()
            .filter_map(|tab| {
                let panes = panes_of(tab);
                (!panes.is_empty()).then(|| ListTab { panes, section: self.section.get(&tab).cloned(), opened: self.opened.get(&tab).copied() })
            })
            .collect();
        (self.names.clone(), marks)
    }

    /// Reads the sections back: the names, with the ones that were written twice or with nothing in them left out.
    pub fn restore_names(&mut self, saved: &[String]) {
        self.names.clear();
        for typed in saved {
            if let Some(name) = clean(typed)
                && !self.names.iter().any(|have| same(have, &name))
            {
                self.names.push(name);
            }
        }
    }

    /// Gives a tab that has come back what it had: the marks of the saved tab that has any of `panes`. A section that is no section any more (the file was
    /// written by hand) puts the tab in none.
    pub fn restored(&mut self, tab: u64, panes: &[u32], saved: &[ListTab]) {
        let Some(found) = saved.iter().find(|mark| mark.panes.iter().any(|pane| panes.contains(pane))) else { return };
        if let Some(section) = found.section.as_deref().and_then(|typed| self.named(typed)).map(str::to_string) {
            self.section.insert(tab, section);
        }
        if let Some(opened) = found.opened {
            self.opened.insert(tab, opened);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn memory(names: &[&str]) -> ListMemory {
        let mut memory = ListMemory::default();
        for name in names {
            assert!(memory.add(name).is_some(), "{name}");
        }
        memory
    }

    #[test]
    fn a_name_is_one_clean_line_cut_by_whole_clusters() {
        assert_eq!(clean("  Review  "), Some("Review".to_string()));
        assert_eq!(clean("Wait\u{0}ing\non CI"), Some("Waitingon CI".to_string()), "no control letter stays");
        assert_eq!(clean("   "), None);
        assert_eq!(clean(""), None);
        assert_eq!(clean("\u{7}\u{7}"), None);
        // A family of three is five letters and one cluster: forty letters hold eight of them whole, and a ninth is not cut in two.
        let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";
        let cut = clean(&family.repeat(NAME_MOST)).unwrap();
        assert_eq!(cut, family.repeat(NAME_MOST / 5), "whole clusters, never half of a family");
        let huge = "x".repeat(2_000_000);
        assert_eq!(clean(&huge).unwrap().chars().count(), NAME_MOST, "a long text is cut as a short one is");
    }

    #[test]
    fn the_list_does_not_tell_two_names_of_one_word_apart() {
        let mut memory = memory(&["Review"]);
        assert_eq!(memory.add("review"), None, "the same word in other letters is the same section");
        assert_eq!(memory.add(" Review "), None);
        assert_eq!(memory.add("Later"), Some("Later".to_string()));
        assert_eq!(memory.names(), ["Review", "Later"], "the order is the order they were made in");
        assert_eq!(memory.named(" REVIEW"), Some("Review"));
        assert_eq!(memory.named("nothing"), None);
        assert_eq!(memory.fresh_name("Section"), "Section");
        memory.add("Section").unwrap();
        memory.add("section 2").unwrap();
        assert_eq!(memory.fresh_name("Section"), "Section 3", "the first name that no section has");
    }

    #[test]
    fn a_renamed_section_keeps_its_tabs_and_its_place() {
        let mut memory = memory(&["One", "Two", "Three"]);
        assert!(memory.put(7, Some("Two")));
        assert!(memory.put(8, Some("One")));
        assert_eq!(memory.rename("Two", "  Second  "), Some("Second".to_string()));
        assert_eq!(memory.names(), ["One", "Second", "Three"], "it stands where it stood");
        assert_eq!(memory.section_of(7), Some("Second"), "and its tab goes with the name");
        assert_eq!(memory.section_of(8), Some("One"), "another section's tab is not touched");
        assert_eq!(memory.rename("Second", "three"), None, "another section has that name");
        assert_eq!(memory.rename("Second", "   "), None, "and a name needs a letter");
        assert_eq!(memory.rename("Nothing", "x"), None);
        assert_eq!(memory.rename("Second", "SECOND"), Some("SECOND".to_string()), "a section may change the case of its own name");
        assert_eq!(memory.section_of(7), Some("SECOND"));
    }

    #[test]
    fn a_deleted_section_sends_its_tabs_back_and_moves_nothing_else() {
        let mut memory = memory(&["One", "Two"]);
        memory.put(1, Some("One"));
        memory.put(2, Some("Two"));
        assert!(memory.delete("One"));
        assert!(!memory.delete("One"), "once");
        assert_eq!(memory.names(), ["Two"]);
        assert_eq!(memory.section_of(1), None);
        assert_eq!(memory.section_of(2), Some("Two"));
        assert!(!memory.put(1, Some("One")), "a section that is gone takes no tab");
    }

    #[test]
    fn a_section_is_put_before_another_or_at_the_end_and_a_move_that_changes_nothing_says_so() {
        let mut memory = memory(&["A", "B", "C", "D"]);
        assert!(memory.move_before("D", Some("B")));
        assert_eq!(memory.names(), ["A", "D", "B", "C"]);
        assert!(memory.move_before("A", None));
        assert_eq!(memory.names(), ["D", "B", "C", "A"]);
        assert!(!memory.move_before("C", Some("A")), "it stands before A already");
        assert!(!memory.move_before("C", Some("C")));
        assert!(!memory.move_before("X", Some("A")));
        assert!(!memory.move_before("C", Some("X")), "no such place: nothing moves");
        assert_eq!(memory.names(), ["D", "B", "C", "A"]);
        assert!(memory.shift("B", -1));
        assert_eq!(memory.names(), ["B", "D", "C", "A"]);
        assert!(!memory.shift("B", -1), "the first has no place above");
        assert!(memory.shift("A", -1) && memory.shift("D", 1));
        assert_eq!(memory.names(), ["B", "A", "D", "C"]);
        assert!(!memory.shift("C", 1), "the last has no place below");
        assert!(!memory.shift("X", 1), "and a section that is not one has no place");
        assert_eq!(memory.names(), ["B", "A", "D", "C"], "a shift that cannot be made moves nothing");
    }

    #[test]
    fn a_tab_is_in_one_section_or_none_and_a_stamp_is_kept_from_the_first() {
        let mut memory = memory(&["A", "B"]);
        assert!(memory.put(1, Some("A")));
        assert!(!memory.put(1, Some("A")), "it is there already");
        assert!(memory.put(1, Some("B")), "a tab is in one section: this takes it out of the other");
        assert_eq!(memory.section_of(1), Some("B"));
        assert!(memory.put(1, None));
        assert!(!memory.put(1, None));
        assert_eq!(memory.section_of(1), None);
        assert!(memory.stamp(1, 100));
        assert!(!memory.stamp(1, 900), "a tab keeps the time it was first seen");
        assert_eq!(memory.opened_of(1), Some(100));
        assert_eq!(memory.opened_of(2), None);
    }

    #[test]
    fn the_tabs_that_are_gone_are_let_go_of_and_only_those() {
        let mut memory = memory(&["A"]);
        memory.put(1, Some("A"));
        memory.put(2, Some("A"));
        memory.stamp(1, 10);
        memory.stamp(3, 30);
        assert!(memory.forget_gone(|tab| tab == 1));
        assert_eq!((memory.section_of(1), memory.section_of(2)), (Some("A"), None));
        assert_eq!((memory.opened_of(1), memory.opened_of(3)), (Some(10), None));
        assert!(!memory.forget_gone(|tab| tab == 1), "nothing more to let go of");
        assert_eq!(memory.names(), ["A"], "a section stays when its tabs are gone");
    }

    #[test]
    fn the_layout_keeps_the_tabs_by_their_panes_and_gives_them_back_by_any_of_them() {
        let mut memory = memory(&["Review", "Later"]);
        memory.put(1, Some("Later"));
        memory.stamp(1, 111);
        memory.stamp(2, 222);
        memory.put(3, Some("Review"));
        let (names, marks) = memory.saved(|tab| match tab {
            1 => vec![10, 11],
            2 => vec![20],
            _ => Vec::new(),
        });
        assert_eq!(names, ["Review", "Later"]);
        assert_eq!(marks.len(), 2, "a tab with no pane could not be found again, so it is not written: {marks:?}");
        assert_eq!(marks[0], ListTab { panes: vec![10, 11], section: Some("Later".to_string()), opened: Some(111) });
        assert_eq!(marks[1], ListTab { panes: vec![20], section: None, opened: Some(222) });
        let text = serde_json::to_string(&marks).unwrap();
        assert!(!text.contains("null"), "a mark that is not there is not written: {text}");
        let back: Vec<ListTab> = serde_json::from_str(&text).unwrap();
        assert_eq!(back, marks);

        let mut fresh = ListMemory::default();
        fresh.restore_names(&names);
        fresh.restored(41, &[11, 99], &back);
        fresh.restored(42, &[20], &back);
        fresh.restored(43, &[77], &back);
        assert_eq!(fresh.names(), ["Review", "Later"]);
        assert_eq!((fresh.section_of(41), fresh.opened_of(41)), (Some("Later"), Some(111)), "a tab is found by any of its panes");
        assert_eq!((fresh.section_of(42), fresh.opened_of(42)), (None, Some(222)));
        assert_eq!((fresh.section_of(43), fresh.opened_of(43)), (None, None), "a tab the file does not name has no marks");
    }

    #[test]
    fn a_layout_written_by_hand_cannot_make_a_section_twice_or_put_a_tab_in_one_that_is_not() {
        let mut memory = ListMemory::default();
        memory.restore_names(&["A".to_string(), "a".to_string(), "  ".to_string(), "B".to_string(), "\u{0}".to_string()]);
        assert_eq!(memory.names(), ["A", "B"]);
        let marks = [ListTab { panes: vec![1], section: Some("Ghost".to_string()), opened: Some(5) }];
        memory.restored(9, &[1], &marks);
        assert_eq!(memory.section_of(9), None, "a section that is not listed holds nobody");
        assert_eq!(memory.opened_of(9), Some(5), "its time is kept all the same");
        let marks = [ListTab { panes: vec![1], section: Some(" b ".to_string()), opened: None }];
        memory.restored(10, &[1], &marks);
        assert_eq!(memory.section_of(10), Some("B"), "the name is found as the list finds a name");
    }
}

#[cfg(test)]
mod text_folding_tests;
