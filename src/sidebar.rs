//! The sidebar of vertical tabs, with no window in it: what a row says, which rows are listed, and under which
//! headings and in what order. The window draws it (`workspace/sidebar.rs`).

use crate::rail::Look;
use crate::widgets::Face;
use std::path::PathBuf;

/// How wide the column is until its edge is taken, the least it is made, and the most.
pub const WIDTH: f32 = 240.0;
pub const LEAST: f32 = 200.0;
pub const MOST: f32 = 380.0;

/// A window narrower than this has no room for the sidebar and the files and changes at the right at once: the panel is given the
/// room (see `crowded`; the sessions are a section of the sidebar and ask for none).
pub const NARROW: f32 = 960.0;

/// What the heading of the tabs that are in no project says, and what the local machine is called in it.
pub const OTHER: &str = crate::projects::NO_PROJECT;
pub const THIS_MAC: &str = "This Mac";
/// What the heading of the pinned tabs says: they are listed first, whatever project each is in.
pub const PINNED: &str = "Pinned";

/// How wide the sidebar is made when it was dragged to `width` (or never was).
pub fn clamp_width(width: f32) -> f32 {
    width.clamp(LEAST, MOST)
}

/// Whether the sidebar is drawn in a window of this width: always, except that a panel takes its room while one is
/// open in a window that is narrow (`panel_open` is what `crowded` says of the panels that are open).
pub fn drawn(window_width: f32, panel_open: bool) -> bool {
    !(panel_open && window_width < NARROW)
}

/// Whether the panels that are open take the sidebar's room in a narrow window: the `panel_open` that `drawn` is asked with.
/// The files and changes at the right do. The sessions do only as a panel of their own at the left of the panes, which they are
/// with the tabs along the top: with the tabs in the sidebar they are a section of its column and take none of the room beside
/// the panes, so a window of 900 points draws the column with them open.
pub fn crowded(files_open: bool, sessions_open: bool, tabs_vertical: bool) -> bool {
    files_open || (sessions_open && !tabs_vertical)
}

/// How much of the column is left clear on each side of a row, and how round a row is when it is lit (the one in front,
/// the one under the mouse, the one a tab is carried over): 8 points and `design::R_CONTROL`. A tab, a machine and the
/// picture of a tab that was just closed are all made of the two, so that they stay one shape.
pub const INSET: f32 = 8.0;
#[allow(dead_code)]
pub const ROW_RADIUS: f32 = crate::design::R_CONTROL;

/// Where two things stand while the tabs are in the sidebar. With the tabs along the top neither is asked: the strip
/// has the tabs, and the bar keeps the button that opens the sessions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Top {
    /// The button that opens the sessions of the project is in the sidebar's first row, level with the eye, and not
    /// in the bar over the panes, which keeps what is left (the project, the files, the search, the settings).
    pub sessions_in_sidebar: bool,
    /// The bar over the panes names the tab in front, because the sidebar does not: it is away (a panel took its
    /// room), or its list leaves that tab out (the eye shows only what is going on).
    pub front_in_bar: bool,
}

/// Where the sessions button and the name of the tab in front stand. `drawn` is whether the sidebar is on screen, and
/// `front_listed` whether its list has the tab in front.
pub fn top(vertical: bool, drawn: bool, front_listed: bool) -> Top {
    match (vertical, drawn) {
        (false, _) => Top { sessions_in_sidebar: false, front_in_bar: false },
        (true, true) => Top { sessions_in_sidebar: true, front_in_bar: !front_listed },
        (true, false) => Top { sessions_in_sidebar: false, front_in_bar: true },
    }
}

/// How tall the head of the Sessions section is: a row of the column's own height (the fold arrow, the word, the project, the
/// search and the plus).
pub const SECTION_HEAD: f32 = 36.0;
/// The least the section is given while it is open and the tabs leave room for it: its head, three rows of its list and the
/// gap under them.
pub const SECTION_LEAST: f32 = SECTION_HEAD + 3.0 * 36.0 + 8.0;
/// The most of the column the tabs take while the section is open, as a share of it.
pub const TABS_SHARE: f32 = 0.6;
/// The tabs are cut no lower than three rows of one line for the section's sake (when they want that many).
pub const TABS_LEAST: f32 = 3.0 * 36.0;
/// How tall the place is that takes the divider between the list of the tabs and the Sessions section: a hairline in the middle
/// of it, and a thicker bar while the pointer is on it or has it.
pub const SPLIT_HIT: f32 = 6.0;

/// What is wanted of the height of the list of the tabs while the Sessions section is under it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Want {
    /// What its rows take to show all of them: the tabs are held to `TABS_SHARE` of the column for the section's sake.
    Rows(f32),
    /// The share of the column that the person gave it by the divider (see `share_at`): that is theirs to give, so it is not held
    /// to `TABS_SHARE`, only to the least of each part.
    Share(f32),
}

/// How the part of the column between the first row and the foot (`total` points) is shared by the list of the tabs and the
/// Sessions section under it, as the heights of each. `want` is what the list is asked to be. The two always add up to `total`.
///
/// Shut, the tabs have it all; folded, the section is its head. Open, the tabs take what they want (`Want`: all their rows, at
/// most `TABS_SHARE` of the column, or what the person made them with the divider, which is not held to that), and the section
/// the rest, which is never under `SECTION_LEAST`: the tabs give up the difference, but are not cut under three rows (or what
/// they want, when that is less), and the section is cut instead. A column too small for both keeps the section's head: it says
/// that the section is there and it is what folds it.
pub fn split(total: f32, want: Want, open: bool, folded: bool) -> (f32, f32) {
    let total = total.max(0.0);
    if !open {
        return (total, 0.0);
    }
    let head = SECTION_HEAD.min(total);
    if folded {
        return (total - head, head);
    }
    let (want, mut tabs) = match want {
        Want::Rows(rows) => {
            let rows = rows.max(0.0);
            (rows, rows.min(total * TABS_SHARE))
        }
        // `max` then `min` and not `clamp`: a share that is not a number comes out as none of the column, not as itself.
        Want::Share(share) => {
            let tabs = (share.max(0.0).min(1.0) * total).max(TABS_LEAST);
            (tabs, tabs)
        }
    };
    if total - tabs < SECTION_LEAST {
        let floor = want.min(TABS_LEAST).min(total);
        tabs = (total - SECTION_LEAST).max(floor).min(total - head);
    }
    (tabs, total - tabs)
}

/// Whether the Sessions section draws the row under its head that holds the filter and the scope: the glyph of the head opened
/// it, or something typed in the well is still narrowing the list. A row cannot be put away over a filter that is at work:
/// nothing would then say why the list is short.
pub fn filter_row_shown(opened: bool, typed: bool) -> bool {
    opened || typed
}

/// What the search glyph of the head does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Glyph {
    /// The row was away: it is opened and the keyboard goes to its well.
    Open,
    /// The row is open and the well is empty: it is put away.
    Close,
    /// The row is open and something is typed in the well: the keyboard goes back to it, and nothing typed is lost.
    Focus,
}

/// What the glyph does, with `shown` (`filter_row_shown`) and whether something is typed in the well.
pub fn glyph_does(shown: bool, typed: bool) -> Glyph {
    match (shown, typed) {
        (false, _) => Glyph::Open,
        (true, false) => Glyph::Close,
        (true, true) => Glyph::Focus,
    }
}

/// What Esc does in the well of the section.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Esc {
    /// The keyboard goes back to the pane; the row stays, and so does what is typed in it.
    Leave,
    /// The well is empty: the row is put away.
    Close,
}

/// What Esc does, with whether something is typed in the well: it never clears what was typed (the well's own clear button does
/// that), and it puts the row away only when there is nothing in the well.
pub fn esc_does(typed: bool) -> Esc {
    if typed { Esc::Leave } else { Esc::Close }
}

/// The share of the column to keep when the divider is dragged to make the list of the tabs `tabs` tall in a column of `column`
/// points: a share and not a height, so that a window that is made taller or shorter does not break what was chosen. It is held
/// to what `split` would give, so that the divider is never drawn where the pointer is and the list is somewhere else.
pub fn share_at(column: f32, tabs: f32) -> f32 {
    if !(column > 0.0) {
        return 0.5;
    }
    // A column that cannot hold both parts at their least has no least to hold: all that is left is the share.
    let (low, high) = if column >= TABS_LEAST + SECTION_LEAST {
        (TABS_LEAST / column, (column - SECTION_LEAST) / column)
    } else {
        (0.0, 1.0)
    };
    (tabs / column).max(low).min(high)
}

/// Whether the list has the row: all rows are listed, except that with `activity` only what is going on is.
pub fn is_listed(row: &Row, activity: bool) -> bool {
    !activity || is_active(row)
}

/// One tab, as a row of the sidebar.
#[derive(Clone)]
pub struct Row {
    /// What a click picks and a drag carries.
    pub tab: u64,
    /// Where the tab is among the tabs: what the functions of the strip take.
    pub place: usize,
    pub title: String,
    /// What it says under the title: what the agent does now, or how it is in a word; for a tab with no agent, its folder.
    pub second: String,
    /// Where a tab with no agent is, which the one-line list says after the title as the strip does.
    pub folder: Option<String>,
    pub face: Face,
    pub tint: crate::widgets::Tint,
    /// How the most pressing of its panes is.
    pub look: Look,
    /// How many of its panes run an agent.
    pub agents: usize,
    /// For how long the look has held, in seconds; nothing for a tab with no agent.
    pub held: Option<u64>,
    /// A pane of it asks for the user, or an agent in it finished while the user was elsewhere.
    pub unread: bool,
    /// The machine it runs on; none is this Mac.
    pub machine: Option<String>,
    /// The folder of the project it is grouped under.
    pub project: Option<PathBuf>,
    /// It is the tab in front.
    pub front: bool,
    /// What it knows about itself: the branch, the ports, the last thing its agent said (see `facts`).
    pub facts: crate::facts::Facts,
    /// It is pinned to the start of the row: the list has it with the other pinned tabs, over the projects.
    pub pinned: bool,
    /// What the pane that began a pane of it is called, when another pane began one (`cursio agent start`): the row has a branch for it.
    pub started_by: Option<String>,
    /// How many programs its card lists (`facts::programs`: its panes that are no shell at a prompt, and the panes those began): from
    /// two the mark is a pile.
    pub programs: usize,
}

/// Whether the mark of a row is drawn as a pile: its tab has more than one program in it, or under it.
pub fn is_stacked(row: &Row) -> bool {
    row.programs >= 2
}

/// A while as the corner of a row says it: `now` for less than a minute, then `3m`, `2h`, `4d`.
pub fn ago(secs: u64) -> String {
    match secs {
        0..=59 => "now".to_string(),
        60..=3599 => format!("{}m", secs / 60),
        3600..=86399 => format!("{}h", secs / 3600),
        _ => format!("{}d", secs / 86400),
    }
}

/// What an agent says under its title: the words every place has for it (`activity::View::line`: what it does while it works, what it
/// asks, what failed, how it ended). When those say no more than how it stands in a word, a working agent says what it was asked to do
/// (the title of a tab that has no name of its own is that), and else it is the word.
pub fn second_line(look: Look, line: &str, task: Option<&str>) -> String {
    let word = look.word();
    let line = one_line(line);
    if !line.is_empty() && line != word {
        return line;
    }
    match look {
        Look::Working => task.map(one_line).filter(|task| !task.is_empty()).unwrap_or_else(|| word.to_string()),
        _ => word.to_string(),
    }
}

/// The first line of what was said, with the blanks in it made single.
fn one_line(text: &str) -> String {
    let line = text.lines().map(str::trim).find(|line| !line.is_empty()).unwrap_or("");
    let line = line.split_whitespace().collect::<Vec<_>>().join(" ");
    line.chars().take(160).collect()
}

/// Whether the list of what is going on has the row: an agent is in one of its panes, or a pane of it is not idle
/// (a shell whose bell rang). The shells, an editor and the like are left out of it.
pub fn is_active(row: &Row) -> bool {
    row.agents > 0 || row.look != Look::Idle
}

/// How many of the rows are unread.
pub fn unread(rows: &[Row]) -> usize {
    rows.iter().filter(|row| row.unread).count()
}

/// The tabs as the list draws them, top to bottom: each row's place among the tabs. A key steps along this order and a
/// number counts along it, so that "next" is the row below the one that is picked, and not the next tab of a list that
/// the projects have regrouped.
pub fn top_to_bottom(rows: &[Row], sections: &[Section]) -> Vec<usize> {
    sections.iter().flat_map(|section| &section.groups).flat_map(|group| &group.rows).map(|at| rows[*at].place).collect()
}

/// The tab `delta` rows down the list from the tab `from` (up when it is negative), round the ends. A tab that is not
/// in the list (the eye leaves the shells out) steps to the first row, or to the last when going up.
pub fn step(order: &[usize], from: usize, delta: isize) -> Option<usize> {
    let last = order.len().checked_sub(1)?;
    let Some(at) = order.iter().position(|place| *place == from) else {
        return Some(if delta < 0 { order[last] } else { order[0] });
    };
    Some(order[(at as isize + delta).rem_euclid(order.len() as isize) as usize])
}

/// The tabs of one project (or the ones in none) on one machine.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Group {
    pub project: Option<PathBuf>,
    pub name: String,
    /// Its rows, as places in the list that was grouped, in the order of the tabs.
    pub rows: Vec<usize>,
    /// Whether its name is said: with one group there is nothing to tell apart, so the tabs need no name (the pinned
    /// group alone keeps it: that it is pinned is news).
    pub headed: bool,
    /// The tabs that are pinned to the start of the row, of any projects: the first group of a machine.
    pub pinned: bool,
}

/// What one machine has: its tabs, by project.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Section {
    pub machine: Option<String>,
    pub name: String,
    pub groups: Vec<Group>,
}

/// What a machine is called in a heading.
pub fn machine_name(machine: Option<&str>) -> String {
    machine.map_or_else(|| THIS_MAC.to_string(), str::to_string)
}

/// The rows in the order they are listed: this Mac first, then each of the machines in `others` that has a row, in
/// that order (a machine that is not among them comes after, as it was met); under each, the tabs of a project
/// together, the projects in the order of their first tab and the tabs that are in none last; the tabs of one group in
/// the order of the tabs. With `activity` only the rows of what is going on are listed.
pub fn sections(rows: &[Row], activity: bool, others: &[String]) -> Vec<Section> {
    let mut machines: Vec<Option<String>> = vec![None];
    machines.extend(others.iter().cloned().map(Some));
    for row in rows {
        if !machines.contains(&row.machine) {
            machines.push(row.machine.clone());
        }
    }
    let mut sections = Vec::new();
    for machine in machines {
        let mut groups: Vec<Group> = Vec::new();
        for (at, row) in rows.iter().enumerate() {
            if row.machine != machine || !is_listed(row, activity) {
                continue;
            }
            match groups.iter_mut().find(|group| group.pinned == row.pinned && (row.pinned || group.project == row.project)) {
                Some(group) => group.rows.push(at),
                None => groups.push(Group {
                    project: if row.pinned { None } else { row.project.clone() },
                    name: match (row.pinned, row.project.as_deref()) {
                        (true, _) => PINNED.to_string(),
                        (false, project) => project.map_or_else(|| OTHER.to_string(), crate::projects::name_of),
                    },
                    rows: vec![at],
                    headed: true,
                    pinned: row.pinned,
                }),
            }
        }
        if groups.is_empty() {
            continue;
        }
        // The pinned tabs are the first of them; what is in no project is the last.
        groups.sort_by_key(|group| (!group.pinned, group.project.is_none()));
        if groups.len() == 1 && !groups[0].pinned {
            groups[0].headed = false;
        }
        sections.push(Section { name: machine_name(machine.as_deref()), machine, groups });
    }
    sections
}

/// Where the row at place `at` stands in the list: the group it is in (whether the pinned one, and the project) and the
/// tab of the row above it in that group, none when it is the first. A tab that was closed a moment ago is drawn there.
pub fn anchor_of(rows: &[Row], sections: &[Section], at: usize) -> Option<(bool, Option<PathBuf>, Option<u64>)> {
    sections.iter().flat_map(|section| &section.groups).find_map(|group| {
        let found = group.rows.iter().position(|row| rows[*row].place == at)?;
        let above = found.checked_sub(1).map(|above| rows[group.rows[above]].tab);
        Some((group.pinned, group.project.clone(), above))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{Appearance, Theme};

    /// The places of the rows in the order they are listed, which is not the order of the tabs.
    fn listed(sections: &[Section]) -> Vec<usize> {
        sections.iter().flat_map(|section| section.groups.iter().flat_map(|group| group.rows.iter().copied())).collect()
    }

    fn row(tab: u64, project: Option<&str>, machine: Option<&str>, look: Look, agents: usize) -> Row {
        Row {
            tab,
            place: tab as usize,
            title: format!("tab {tab}"),
            second: look.word().to_string(),
            folder: None,
            face: Face::Initials("X".to_string()),
            tint: 0x888888.into(),
            look,
            agents,
            held: None,
            unread: false,
            machine: machine.map(str::to_string),
            project: project.map(PathBuf::from),
            front: false,
            facts: Default::default(),
            pinned: false,
            started_by: None,
            programs: 0,
        }
    }

    #[test]
    fn a_mark_is_a_pile_from_two_programs() {
        let with = |programs| Row { programs, ..row(1, None, None, Look::Idle, 0) };
        assert!(!is_stacked(&with(0)));
        assert!(!is_stacked(&with(1)));
        assert!(is_stacked(&with(2)));
        assert!(is_stacked(&with(9)));
    }

    /// Each machine's name with its groups: the name of the project and the places of its rows.
    type Named = Vec<(String, Vec<(String, Vec<usize>)>)>;

    fn names(sections: &[Section]) -> Named {
        sections
            .iter()
            .map(|s| (s.name.clone(), s.groups.iter().map(|g| (g.name.clone(), g.rows.clone())).collect()))
            .collect()
    }

    #[test]
    fn a_while_is_said_in_one_short_word() {
        assert_eq!(ago(0), "now");
        assert_eq!(ago(59), "now");
        assert_eq!(ago(60), "1m");
        assert_eq!(ago(3 * 60 + 59), "3m");
        assert_eq!(ago(3599), "59m");
        assert_eq!(ago(3600), "1h");
        assert_eq!(ago(2 * 3600 + 1800), "2h");
        assert_eq!(ago(86399), "23h");
        assert_eq!(ago(86400), "1d");
        assert_eq!(ago(4 * 86400 + 5), "4d");
    }

    #[test]
    fn what_an_agent_says_under_its_title_is_the_words_of_the_model_or_what_it_was_asked_or_how_it_is() {
        // At work it says what it does; with no more than "Working", what it was asked; with neither, the word.
        let working = |line, task| second_line(Look::Working, line, task);
        assert_eq!(working("Reading src/main.rs", Some("Fix the build")), "Reading src/main.rs");
        assert_eq!(working("Working", Some("Fix the\n build")), "Fix the");
        assert_eq!(working("  ", Some("Fix the build")), "Fix the build");
        assert_eq!(working("Working", None), "Working");
        // It asks, or failed: the model says it with the question, and a line of it is cut as the model cut it.
        assert_eq!(second_line(Look::Waiting, "Needs you: Run `ls`?\nyes / no", None), "Needs you: Run `ls`?");
        assert_eq!(second_line(Look::Error, "Failed:   build   failed ", None), "Failed: build failed");
        assert_eq!(second_line(Look::Waiting, "Needs you", Some("task")), "Needs you");
        assert_eq!(second_line(Look::Error, "  \n ", None), "Failed");
        // Done says how it ended; idle is a word; neither says what it was asked.
        assert_eq!(second_line(Look::Done, "Done \u{b7} +18 -3 in 2 files", None), "Done \u{b7} +18 -3 in 2 files");
        assert_eq!(second_line(Look::Done, "Done", Some("task")), "Done");
        assert_eq!(second_line(Look::Idle, "Idle", None), "Idle");
    }

    #[test]
    fn the_list_of_what_goes_on_has_the_agents_and_what_is_not_idle() {
        assert!(!is_active(&row(1, None, None, Look::Idle, 0)));
        // An agent that has said nothing is still an agent.
        assert!(is_active(&row(2, None, None, Look::Idle, 1)));
        // A shell whose bell rang asks for a look.
        assert!(is_active(&row(3, None, None, Look::Waiting, 0)));
        assert!(is_active(&row(4, None, None, Look::Working, 2)));
        let rows = [
            row(1, Some("/p/alpha"), None, Look::Idle, 0),
            row(2, Some("/p/alpha"), None, Look::Working, 1),
            row(3, None, None, Look::Idle, 0),
            row(4, Some("/p/beta"), None, Look::Done, 1),
        ];
        let kept = names(&sections(&rows, true, &[]));
        assert_eq!(
            kept,
            [("This Mac".to_string(), vec![("alpha".to_string(), vec![1]), ("beta".to_string(), vec![3])])]
        );
        // With it off every tab is there.
        let all = names(&sections(&rows, false, &[]));
        assert_eq!(all[0].1.iter().map(|group| group.1.len()).sum::<usize>(), 4);
    }

    #[test]
    fn the_tabs_of_a_project_are_together_in_the_order_of_the_tabs() {
        let rows = [
            row(0, Some("/p/alpha"), None, Look::Idle, 0),
            row(1, Some("/p/beta"), None, Look::Idle, 0),
            row(2, Some("/p/alpha"), None, Look::Working, 1),
            row(3, Some("/p/beta"), None, Look::Idle, 0),
            row(4, Some("/p/alpha"), None, Look::Idle, 0),
        ];
        let got = names(&sections(&rows, false, &[]));
        assert_eq!(
            got,
            [(
                "This Mac".to_string(),
                vec![("alpha".to_string(), vec![0, 2, 4]), ("beta".to_string(), vec![1, 3])]
            )]
        );
        // The places a key steps through are the places the list has them in, not the tabs'.
        assert_eq!(listed(&sections(&rows, false, &[])), [0, 2, 4, 1, 3]);
    }

    #[test]
    fn the_tabs_that_are_in_no_project_come_last_under_other() {
        let rows = [
            row(0, None, None, Look::Idle, 0),
            row(1, Some("/p/alpha"), None, Look::Idle, 0),
            row(2, None, None, Look::Idle, 0),
        ];
        let sections = sections(&rows, false, &[]);
        assert_eq!(sections[0].groups.len(), 2);
        assert_eq!(sections[0].groups[0].name, "alpha");
        assert!(sections[0].groups[0].headed);
        assert_eq!(sections[0].groups[1].name, OTHER);
        assert_eq!(sections[0].groups[1].rows, [0, 2]);
        assert!(sections[0].groups[1].headed);
    }

    #[test]
    fn the_pinned_tabs_are_the_first_group_whatever_their_projects_and_the_rest_keeps_its_projects() {
        let mut rows = [
            row(0, Some("/p/alpha"), None, Look::Idle, 0),
            row(1, Some("/p/beta"), None, Look::Idle, 0),
            row(2, None, None, Look::Idle, 0),
            row(3, Some("/p/alpha"), None, Look::Idle, 0),
        ];
        rows[1].pinned = true;
        rows[2].pinned = true;
        let got = names(&sections(&rows, false, &[]));
        // Two pinned tabs of two projects (and none) are one group, in the order of the tabs; alpha is not mixed with it.
        assert_eq!(
            got[0].1,
            [("Pinned".to_string(), vec![1, 2]), ("alpha".to_string(), vec![0, 3])]
        );
        // The keys step through the pinned first, as the list shows them.
        assert_eq!(top_to_bottom(&rows, &sections(&rows, false, &[])), [1, 2, 0, 3]);
        // With only tabs that are in no project, and one pinned, the rest still says what it is: it is not the pinned.
        let mut rows = [row(0, None, None, Look::Idle, 0), row(1, None, None, Look::Idle, 0)];
        rows[0].pinned = true;
        let got = sections(&rows, false, &[]);
        assert_eq!(got[0].groups.len(), 2);
        assert!(got[0].groups[0].pinned && got[0].groups[0].headed);
        assert!(!got[0].groups[1].pinned && got[0].groups[1].headed);
        // All pinned: the one group, with its heading.
        rows[1].pinned = true;
        let got = sections(&rows, false, &[]);
        assert_eq!(got[0].groups.len(), 1);
        assert!(got[0].groups[0].headed);
        // The eye leaves the pinned shells out like any other.
        assert!(sections(&rows, true, &[]).is_empty());
    }

    #[test]
    fn a_row_knows_its_group_and_the_row_above_it_for_the_picture_of_its_closing() {
        let mut rows = [
            row(0, Some("/p/alpha"), None, Look::Idle, 0),
            row(1, Some("/p/beta"), None, Look::Idle, 0),
            row(2, Some("/p/alpha"), None, Look::Idle, 0),
            row(3, None, None, Look::Idle, 0),
        ];
        rows[3].pinned = true;
        let all = sections(&rows, false, &[]);
        // The first of its group has nothing above it; the second of alpha has the first.
        assert_eq!(anchor_of(&rows, &all, 0), Some((false, Some(PathBuf::from("/p/alpha")), None)));
        assert_eq!(anchor_of(&rows, &all, 2), Some((false, Some(PathBuf::from("/p/alpha")), Some(0))));
        // A pinned row is in the pinned group, whatever its project.
        assert_eq!(anchor_of(&rows, &all, 3), Some((true, None, None)));
        // A row the list leaves out has no place in it.
        let busy = sections(&rows, true, &[]);
        assert_eq!(anchor_of(&rows, &busy, 1), None);
    }

    #[test]
    fn tabs_that_are_all_in_one_group_need_no_heading() {
        let rows = [row(0, None, None, Look::Idle, 0), row(1, None, None, Look::Idle, 0)];
        let sections = sections(&rows, false, &[]);
        assert_eq!(sections.len(), 1);
        assert_eq!(sections[0].groups.len(), 1);
        assert!(!sections[0].groups[0].headed);
        // One project alone is no heading either: the list is grouped by project when there is more than one.
        let rows = [row(0, Some("/p/alpha"), None, Look::Idle, 0)];
        assert!(!super::sections(&rows, false, &[])[0].groups[0].headed);
        // A second project brings both their names.
        let rows = [row(0, Some("/p/alpha"), None, Look::Idle, 0), row(1, Some("/p/beta"), None, Look::Idle, 0)];
        assert!(super::sections(&rows, false, &[])[0].groups.iter().all(|group| group.headed));
    }

    #[test]
    fn this_mac_is_first_and_each_machine_that_has_tabs_follows_in_its_order() {
        let rows = [
            row(0, Some("/r/api"), Some("studio"), Look::Idle, 0),
            row(1, Some("/p/alpha"), None, Look::Idle, 0),
            row(2, None, Some("devbox"), Look::Idle, 0),
            row(3, Some("/p/beta"), None, Look::Idle, 0),
        ];
        let others = ["devbox".to_string(), "studio".to_string(), "idle-box".to_string()];
        let got = names(&sections(&rows, false, &others));
        let heads: Vec<&str> = got.iter().map(|(name, _)| name.as_str()).collect();
        // The machine with no tab is not there; the others are in the order the machines are in.
        assert_eq!(heads, ["This Mac", "devbox", "studio"]);
        assert_eq!(got[0].1, [("alpha".to_string(), vec![1]), ("beta".to_string(), vec![3])]);
        assert_eq!(got[2].1, [("api".to_string(), vec![0])]);
        // A machine that was not named is not lost.
        let rows = [row(0, None, Some("stray"), Look::Idle, 0)];
        let got = sections(&rows, false, &[]);
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].machine.as_deref(), Some("stray"));
        // Nothing at all: nothing listed, not a heading with nothing under it.
        assert!(sections(&[], false, &[]).is_empty());
    }

    #[test]
    fn a_machine_whose_tabs_are_all_shells_has_no_section_in_the_list_of_what_goes_on() {
        let rows = [row(0, None, Some("studio"), Look::Idle, 0), row(1, None, None, Look::Working, 1)];
        let got = sections(&rows, true, &["studio".to_string()]);
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].name, THIS_MAC);
    }

    #[test]
    fn a_key_steps_down_the_list_as_it_is_drawn_and_not_along_the_tabs() {
        // Tabs 0 and 2 are of alpha and tab 1 of beta: the list is 0, 2, 1.
        let rows = [
            row(0, Some("/p/alpha"), None, Look::Idle, 0),
            row(1, Some("/p/beta"), None, Look::Idle, 0),
            row(2, Some("/p/alpha"), None, Look::Idle, 0),
        ];
        let order = top_to_bottom(&rows, &sections(&rows, false, &[]));
        assert_eq!(order, [0, 2, 1]);
        assert_eq!(step(&order, 0, 1), Some(2));
        assert_eq!(step(&order, 2, 1), Some(1));
        assert_eq!(step(&order, 1, -1), Some(2));
        // Round the ends, both ways.
        assert_eq!(step(&order, 1, 1), Some(0));
        assert_eq!(step(&order, 0, -1), Some(1));
        // A tab that the list leaves out steps to the first row, or the last when going up; an empty list goes nowhere.
        assert_eq!(step(&[2, 1], 0, 1), Some(2));
        assert_eq!(step(&[2, 1], 0, -1), Some(1));
        assert_eq!(step(&[], 0, 1), None);
        // With the eye on, only what the agents do is in the order.
        let rows = [row(0, None, None, Look::Idle, 0), row(1, None, None, Look::Working, 1)];
        assert_eq!(top_to_bottom(&rows, &sections(&rows, true, &[])), [1]);
    }

    #[test]
    fn unread_rows_are_counted() {
        let mut rows = [row(0, None, None, Look::Idle, 0), row(1, None, None, Look::Done, 1)];
        assert_eq!(unread(&rows), 0);
        rows[1].unread = true;
        assert_eq!(unread(&rows), 1);
    }

    #[test]
    fn the_column_is_never_made_narrower_or_wider_than_it_may_be() {
        assert_eq!(clamp_width(100.0), LEAST);
        assert_eq!(clamp_width(240.0), 240.0);
        assert_eq!(clamp_width(900.0), MOST);
        assert!((LEAST..=MOST).contains(&WIDTH));
    }

    #[test]
    fn the_card_takes_the_room_of_the_sidebar_in_a_narrow_window_only() {
        assert!(drawn(800.0, false));
        assert!(!drawn(800.0, true));
        assert!(!drawn(NARROW - 1.0, true));
        assert!(drawn(NARROW, true));
        assert!(drawn(1400.0, true));
    }

    #[test]
    fn only_the_files_crowd_the_column_while_the_sessions_are_a_section_of_it() {
        // (files open, sessions open, tabs vertical) -> whether a narrow window gives the column's room to a panel.
        let table = [
            ((false, false, true), false),
            ((true, false, true), true),
            // The sessions are in the column: they have no panel beside the panes to take its room.
            ((false, true, true), false),
            ((true, true, true), true),
            // Tabs along the top have no column to crowd, and the sessions are a panel there as they always were.
            ((false, true, false), true),
            ((true, false, false), true),
            ((false, false, false), false),
        ];
        for ((files, sessions, vertical), want) in table {
            assert_eq!(crowded(files, sessions, vertical), want, "files {files}, sessions {sessions}, vertical {vertical}");
        }
        // At 900 points the column is drawn with the sessions open; with the files open it gives way as before; wide enough, it stays.
        assert!(drawn(900.0, crowded(false, true, true)));
        assert!(!drawn(900.0, crowded(true, false, true)));
        assert!(!drawn(900.0, crowded(true, true, true)));
        assert!(drawn(NARROW, crowded(true, true, true)));
        assert!(drawn(NARROW - 1.0, crowded(false, false, true)));
    }

    #[test]
    fn rows_are_inset_by_eight_points_and_round_like_a_control() {
        assert_eq!((INSET, ROW_RADIUS), (8.0, crate::design::R_CONTROL));
        // A corner is round, not a capsule: it is less than half of the least a row is tall (a title alone, compact).
        assert!(ROW_RADIUS * 2.0 < crate::config::Density::Compact.row_height(crate::scale::Row::Tab));
    }

    #[test]
    fn the_row_in_front_is_a_raised_pill_that_keeps_its_words_readable_in_every_scheme() {
        use crate::design::{Tone, fill};
        use crate::theme::contrast;
        for scheme in crate::theme::schemes::all() {
            let theme = Theme::from_scheme(scheme);
            let id = scheme.id;
            let lit = fill(&theme, Tone::Raised);
            assert!(contrast(theme.text, lit) >= 4.5, "{id}: the title on the row in front is {}", contrast(theme.text, lit));
            assert!(contrast(theme.text_dim, lit) >= 3.0, "{id}: the second line is {}", contrast(theme.text_dim, lit));
            // The pill stands off the list by its tone alone (a light scheme adds its soft shadow).
            let apart = contrast(lit, fill(&theme, Tone::Ground));
            assert!(apart > 1.04 || theme.appearance == Appearance::Light, "{id}: the row in front is {apart} from the list");
        }
    }

    #[test]
    fn the_sessions_button_moves_into_the_sidebar_while_it_is_drawn() {
        // Tabs along the top: the bar keeps everything and the strip has the tabs.
        assert_eq!(top(false, true, true), Top { sessions_in_sidebar: false, front_in_bar: false });
        assert_eq!(top(false, false, false), Top { sessions_in_sidebar: false, front_in_bar: false });
        // A sidebar on screen: the button goes into its first row; the bar names the tab in front only if the list leaves it out.
        assert_eq!(top(true, true, true), Top { sessions_in_sidebar: true, front_in_bar: false });
        assert_eq!(top(true, true, false), Top { sessions_in_sidebar: true, front_in_bar: true });
        // A sidebar that a panel has taken the room of: the bar has the button and the tab in front, whatever the list holds.
        assert_eq!(top(true, false, true), Top { sessions_in_sidebar: false, front_in_bar: true });
        assert_eq!(top(true, false, false), Top { sessions_in_sidebar: false, front_in_bar: true });
    }

    #[test]
    fn no_button_is_left_in_a_sidebar_that_is_not_there_and_no_front_tab_is_left_unnamed() {
        for vertical in [false, true] {
            for drawn in [false, true] {
                for front_listed in [false, true] {
                    let at = top(vertical, drawn, front_listed);
                    if at.sessions_in_sidebar {
                        assert!(vertical && drawn, "the button is in a sidebar that is not on screen");
                    }
                    if vertical {
                        assert!((drawn && front_listed) || at.front_in_bar, "nothing names the tab in front");
                    }
                }
            }
        }
    }

    /// Two heights are the same to a hundredth of a point (three fifths of a column is not exact in f32).
    fn is(got: (f32, f32), want: (f32, f32)) {
        assert!((got.0 - want.0).abs() < 0.01 && (got.1 - want.1).abs() < 0.01, "{got:?} is not {want:?}");
    }

    /// One case of the split: what the column is, what the tabs want, and the two heights that are given.
    fn shared(total: f32, tabs_want: f32, open: bool, folded: bool) -> (f32, f32) {
        let (tabs, section) = split(total, Want::Rows(tabs_want), open, folded);
        assert!((tabs + section - total.max(0.0)).abs() < 0.001, "{total} {tabs_want}: {tabs} + {section} is not the column");
        (tabs, section)
    }

    /// One case of the split when the person has put the divider: the column, the share they gave the tabs, and the two heights.
    fn given(total: f32, share: f32, open: bool, folded: bool) -> (f32, f32) {
        let (tabs, section) = split(total, Want::Share(share), open, folded);
        assert!((tabs + section - total.max(0.0)).abs() < 0.001, "{total} {share}: {tabs} + {section} is not the column");
        (tabs, section)
    }

    #[test]
    fn with_the_sessions_shut_the_tabs_have_the_whole_column() {
        is(shared(710.0, 317.0, false, false), (710.0, 0.0));
        is(shared(710.0, 2000.0, false, false), (710.0, 0.0));
        // Whether it was folded is nothing while it is shut.
        is(shared(710.0, 317.0, false, true), (710.0, 0.0));
        is(shared(0.0, 317.0, false, false), (0.0, 0.0));
    }

    #[test]
    fn a_few_tabs_take_what_they_want_and_the_section_has_the_rest() {
        // Five tabs of two projects in a window 800 high: 710 between the first row and the foot.
        is(shared(710.0, 317.0, true, false), (317.0, 393.0));
        // One tab alone.
        is(shared(710.0, 52.0, true, false), (52.0, 658.0));
        // No tab at all (the eye on, nothing going on): the section has it all.
        is(shared(710.0, 0.0, true, false), (0.0, 710.0));
    }

    #[test]
    fn many_tabs_are_held_to_three_fifths_of_the_column() {
        is(shared(710.0, 2000.0, true, false), (426.0, 284.0));
        is(shared(500.0, 1000.0, true, false), (300.0, 200.0));
        // They want exactly their share: the same.
        is(shared(500.0, 300.0, true, false), (300.0, 200.0));
        // At the column where the section is just its least by that, nothing is moved.
        is(shared(380.0, 1000.0, true, false), (228.0, SECTION_LEAST));
        assert_eq!(SECTION_LEAST, 152.0);
    }

    #[test]
    fn a_folded_section_is_its_head_and_the_tabs_have_the_rest() {
        is(shared(710.0, 317.0, true, true), (674.0, SECTION_HEAD));
        // However many tabs there are: the head is what the section is, and a list of tabs is not held to its share.
        is(shared(710.0, 2000.0, true, true), (674.0, SECTION_HEAD));
        is(shared(710.0, 0.0, true, true), (674.0, SECTION_HEAD));
    }

    #[test]
    fn a_short_column_gives_the_section_its_least_out_of_the_tabs_share() {
        // Three fifths of 360 would leave the section 144, which is under its least: the tabs give up the difference.
        is(shared(360.0, 1000.0, true, false), (208.0, SECTION_LEAST));
        // The tabs want less than that, so it has more than its least and nothing is cut.
        is(shared(360.0, 150.0, true, false), (150.0, 210.0));
    }

    #[test]
    fn the_tabs_are_not_cut_under_three_rows_for_the_section_and_the_section_is_cut_instead() {
        // Its least would leave the tabs 88: they keep three rows (108) and the section is what is left.
        is(shared(240.0, 355.0, true, false), (TABS_LEAST, 132.0));
        // The tabs that want less than three rows keep what they want: the cut is the section's.
        is(shared(200.0, 52.0, true, false), (52.0, 148.0));
        assert!(shared(200.0, 52.0, true, false).1 < SECTION_LEAST);
        assert_eq!(TABS_LEAST, 108.0);
    }

    #[test]
    fn a_column_too_small_for_both_keeps_the_head_of_the_section_and_gives_the_tabs_the_rest() {
        // It cannot be three rows of tabs and a head: the head, which says the section is there and folds it, stays.
        is(shared(100.0, 200.0, true, false), (64.0, SECTION_HEAD));
        is(shared(144.0, 200.0, true, false), (108.0, SECTION_HEAD));
        // Less than a head: the section has all of it, as a folded one would.
        is(shared(20.0, 100.0, true, true), (0.0, 20.0));
        is(shared(20.0, 100.0, true, false), (0.0, 20.0));
        // Nothing at all, whatever is asked, and a negative column is none.
        for (open, folded) in [(false, false), (true, false), (true, true)] {
            is(shared(0.0, 100.0, open, folded), (0.0, 0.0));
            assert_eq!(split(-30.0, Want::Rows(100.0), open, folded), (0.0, 0.0));
            assert_eq!(split(-30.0, Want::Share(0.5), open, folded), (0.0, 0.0));
        }
    }

    #[test]
    fn whatever_the_column_and_the_tabs_the_split_keeps_its_promises() {
        for total in (0..1600).step_by(13).map(|n| n as f32) {
            for want in (0..2400).step_by(37).map(|n| n as f32) {
                let (tabs, section) = shared(total, want, true, false);
                assert!(tabs >= 0.0 && section >= 0.0, "{total} {want}: {tabs} {section}");
                // The section always has its head, if the column has room for one.
                assert!(section >= SECTION_HEAD.min(total) - 0.001, "{total} {want}: the section is {section}");
                // The tabs are never given more than they want.
                assert!(tabs <= want + 0.001, "{total} {want}: the tabs have {tabs}");
                // Where the column has room for both, the section has its least and the tabs three fifths at most, or three rows.
                if total >= TABS_LEAST + SECTION_LEAST {
                    assert!(section >= SECTION_LEAST - 0.001, "{total} {want}: the section is {section}");
                    assert!(tabs <= (total * TABS_SHARE).max(TABS_LEAST) + 0.001, "{total} {want}: the tabs have {tabs}");
                    // And the tabs are not made to give more than the section's least needs: none is wasted.
                    if want <= total * TABS_SHARE && total - want >= SECTION_LEAST {
                        assert_eq!(tabs, want, "{total} {want}");
                    }
                }
                // Folded, it is its head whatever else; shut, it is nothing.
                let (_, folded) = shared(total, want, true, true);
                assert_eq!(folded, SECTION_HEAD.min(total), "{total} {want}");
                assert_eq!(shared(total, want, false, false).1, 0.0, "{total} {want}");
            }
        }
    }

    #[test]
    fn a_share_the_person_gave_is_not_held_to_three_fifths_but_to_the_least_of_each_part() {
        // (column, share) -> (the tabs, the section).
        let table = [
            (710.0, 0.40, (284.0, 426.0)),
            // More than three fifths: that is theirs to give, as far as the section keeps its least.
            (710.0, 0.70, (497.0, 213.0)),
            (710.0, 0.90, (558.0, SECTION_LEAST)),
            (710.0, 1.00, (558.0, SECTION_LEAST)),
            // Less than three rows of tabs: the tabs are given three.
            (710.0, 0.05, (TABS_LEAST, 602.0)),
            (710.0, 0.00, (TABS_LEAST, 602.0)),
            // A share that is no share is the nearest one that is: the whole column, or none of it.
            (710.0, 7.00, (558.0, SECTION_LEAST)),
            (710.0, -3.0, (TABS_LEAST, 602.0)),
            (710.0, f32::NAN, (TABS_LEAST, 602.0)),
            // A taller or a shorter window keeps the share: it is a share of the column, not a number of points.
            (1000.0, 0.40, (400.0, 600.0)),
            (400.0, 0.40, (160.0, 240.0)),
            // A column that cannot hold both parts at their least keeps the rows of the tabs and cuts the section ...
            (200.0, 0.50, (TABS_LEAST, 92.0)),
            // ... and one that cannot hold the rows of the tabs either keeps the head of the section.
            (100.0, 0.50, (64.0, SECTION_HEAD)),
        ];
        for (column, share, want) in table {
            is(given(column, share, true, false), want);
        }
        // Folded, the section is its head, whatever share was given; shut, the tabs have it all.
        is(given(710.0, 0.40, true, true), (674.0, SECTION_HEAD));
        is(given(710.0, 0.40, false, false), (710.0, 0.0));
        // Asked for as rows, three fifths is still the most: the share is the only way past it.
        is(shared(710.0, 497.0, true, false), (426.0, 284.0));
    }

    #[test]
    fn whatever_the_column_and_the_share_the_divider_keeps_both_parts_at_their_least_where_there_is_room() {
        for total in (0..1600).step_by(11).map(|n| n as f32) {
            let mut last = 0.0;
            for share in (0..=100).map(|n| n as f32 / 100.0) {
                let (tabs, section) = given(total, share, true, false);
                assert!(tabs >= 0.0 && section >= SECTION_HEAD.min(total) - 0.001, "{total} {share}: {tabs} {section}");
                if total >= TABS_LEAST + SECTION_LEAST {
                    assert!(tabs >= TABS_LEAST - 0.001 && section >= SECTION_LEAST - 0.001, "{total} {share}: {tabs} {section}");
                }
                // A larger share is never a smaller list.
                assert!(tabs >= last - 0.001, "{total} {share}: {tabs} is under {last}");
                last = tabs;
            }
        }
    }

    #[test]
    fn the_divider_hands_on_a_share_that_gives_back_the_height_it_was_dragged_to() {
        let near = |got: f32, want: f32| assert!((got - want).abs() < 0.0005, "{got} is not {want}");
        near(share_at(710.0, 284.0), 0.40);
        // Dragged above the least the tabs have, or past the least the section has: the share that is the nearest.
        near(share_at(710.0, 0.0), TABS_LEAST / 710.0);
        near(share_at(710.0, -50.0), TABS_LEAST / 710.0);
        near(share_at(710.0, 5000.0), (710.0 - SECTION_LEAST) / 710.0);
        // A column too small for both has no least to hold: the plain share of what there is.
        near(share_at(200.0, 100.0), 0.5);
        near(share_at(200.0, 900.0), 1.0);
        // No column, no share to speak of, and never one that is not a number.
        for column in [0.0, -10.0, f32::NAN] {
            assert!(share_at(column, 40.0).is_finite(), "{column}");
        }
        assert!(share_at(710.0, f32::NAN).is_finite());
        // What is dragged to is what the list is, as far as the least of each part lets it be, at any column.
        for column in [300.0, 710.0, 1200.0_f32] {
            for tabs in [120.0, 200.0, 284.0, 400.0_f32] {
                let share = share_at(column, tabs);
                let (got, _) = given(column, share, true, false);
                let held = tabs.clamp(TABS_LEAST, column - SECTION_LEAST);
                assert!((got - held).abs() < 0.01, "{column}: dragged to {tabs}, the list is {got} and not {held}");
            }
        }
    }

    #[test]
    fn the_row_of_the_filter_is_shown_when_it_was_opened_and_while_what_is_typed_in_it_narrows_the_list() {
        assert!(!filter_row_shown(false, false));
        assert!(filter_row_shown(true, false));
        // A filter that is at work is not hidden: closed, the row would leave a short list and nothing to say why.
        assert!(filter_row_shown(false, true));
        assert!(filter_row_shown(true, true));
    }

    #[test]
    fn the_glyph_opens_the_row_and_puts_it_away_only_when_nothing_typed_would_be_lost() {
        assert_eq!(glyph_does(false, false), Glyph::Open);
        assert_eq!(glyph_does(true, false), Glyph::Close);
        assert_eq!(glyph_does(true, true), Glyph::Focus);
    }

    #[test]
    fn esc_in_the_well_clears_nothing_and_puts_the_row_away_only_when_the_well_is_empty() {
        assert_eq!(esc_does(false), Esc::Close);
        assert_eq!(esc_does(true), Esc::Leave);
    }

    #[test]
    fn the_eye_lists_only_what_is_going_on() {
        let (idle, busy) = (row(0, None, None, Look::Idle, 0), row(1, None, None, Look::Done, 1));
        assert!(is_listed(&idle, false) && is_listed(&busy, false));
        assert!(!is_listed(&idle, true) && is_listed(&busy, true));
        let rows = [idle, busy];
        assert_eq!(listed(&sections(&rows, true, &[])), vec![1]);
        assert_eq!(listed(&sections(&rows, false, &[])), vec![0, 1]);
    }
}
