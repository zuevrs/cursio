//! Every computer's tabs in the one list (`build131_tab_list_computers_and_eye`, b754). With more than one Computer open the list draws a heading for
//! each (`side_machine`) and the rows of each under it, as Rex's does. The window in front knows its own tabs; every other computer has a window of its
//! own that the shell holds live, and that window tells the shared `Machines` what its rows are whenever they change (`Shell::publish_far_tabs`), so
//! drawing them starts nothing and connects nothing: it only reads what is there. A press on one of those rows asks the shell to bring that computer to
//! the front and go to the tab (`MachinesEvent::OpenTab`). A computer whose link dropped keeps its rows, veiled, and a press on one of them brings the
//! computer to the front as its heading does and goes no further: nothing typed there is sent while the link is down. A computer with no row to
//! list says so in one quiet line, and a heading folds (`Machines::toggle_fold`: the fold is the list's, shared by every window, for each computer's window has a fold
//! of its own for its projects, and a computer's fold that went with the window in front would change with it). The folds are kept with the layout of this Mac's window by the
//! computers' names (`State::computers_folded`, b4162), as the folds of the Sessions' groups are, and come back folded when it opens; a computer that is gone leaves no row.
//!
//! The switch `Only online` (`computers_only_online`, his A1046c, off unless the person turns it on) leaves out of the list a computer that is not connected now: its heading is not drawn (it has no rows to draw: one with rows is never left out), and one quiet line after
//! the last computer says how many are left out. Two kinds stay whatever their link says: the computer in front, and a computer whose window has rows in the list (a link that dropped
//! keeps its rows, veiled, and a person must not lose sight of tabs that are open). What is left out is decided by `is_left_out`, one function of four facts, and nothing is closed or disconnected by it. A computer is also left out when the person chose to hide it (`computers_hidden`, his A1065, b3512: Settings, Computers,
//! `Show in the tab list`), on the same two exceptions (`is_chosen_out`), and the quiet line counts it as well.
//!
//! The block `Computers` of the funnel's menu (`computers_shown`, the hosts of Rex's funnel) says which computers over ssh the list names: `All computers`, `Only online` (the same switch) and a line for
//! each computer, ticked while the saved list names it. A computer that the list does not name is left out whatever its link says and whether or not it has tabs here (`is_unticked`), with the same
//! quiet line; This Mac and the computer in front are always listed. What each line writes is `computer_picks`, and nothing is closed or disconnected by it either.

use super::*;
use crate::machines::Status;
use std::sync::Arc;
use crate::design::{Lit, Shaped};

/// How tall the one quiet line of a computer with nothing to list is, and the one under the last computer that says how many were left out.
pub(super) const QUIET: f32 = 28.0;

/// The section `Disconnected` at the foot of the list (`computers_disconnected`, b4147): the gap above its heading, as a computer's heading has one over it, the heading, and a row for each
/// computer when it is open.
pub(super) const DISCONNECTED_GAP: f32 = 14.0;
pub(super) const DISCONNECTED_HEAD: f32 = MACHINE;
pub(super) const DISCONNECTED_ROW: f32 = QUIET;

/// What the section `Disconnected` holds now: the computers of the file that were disconnected and that this window holds nothing of, and whether its heading is open. It is shut at first,
/// with its heading alone; open, it has a row for each computer with a `Connect`. A computer that the window holds has its own heading in the list, so it is never a row here, whatever the file
/// says for a moment.
pub(super) struct Disconnected {
    /// The computers it lists, in the order that Settings, Computers keeps them.
    pub(super) names: Vec<String>,
    /// Whether the heading is open.
    pub(super) open: bool,
}

impl Disconnected {
    pub(super) fn of(config: &crate::config::Config, held: &[String], open: bool) -> Disconnected {
        let listed = crate::machines::presence::listed(&config.computers_disconnected, &config.machines);
        let names = crate::machine_order::sorted(listed, &config.machine_order, |machine| machine.name.trim())
            .into_iter()
            .map(|machine| machine.name.trim().to_string())
            .filter(|name| crate::machine_order::place(held, name).is_none())
            .collect();
        Disconnected { names, open }
    }

    /// How much of the list it takes: nothing with no computer, the heading alone while it is shut, and a row for each computer when it is open.
    pub(super) fn height(&self) -> f32 {
        match (self.names.len(), self.open) {
            (0, _) => 0.0,
            (_, false) => DISCONNECTED_GAP + DISCONNECTED_HEAD,
            (rows, true) => DISCONNECTED_GAP + DISCONNECTED_HEAD + rows as f32 * DISCONNECTED_ROW,
        }
    }
}

/// Whether the list leaves a computer out while the switch `Only online` is on (his A1046c): one that is not connected, unless it is the computer in front or its window has rows in the list. A link that dropped
/// keeps its rows (`Machines::tabs_of`), so a computer that was in use does not vanish from under its tabs; one that is still being reached, or could not be, has no window and no rows, and is left out.
/// With the switch off nothing is left out.
pub(super) fn is_left_out(only_online: bool, status: Status, in_front: bool, has_rows: bool) -> bool {
    only_online && !in_front && !has_rows && !matches!(status, Status::Ready)
}

/// Whether the list leaves a computer out because the person chose to hide it (`computers_hidden`, his A1065, b3512): the computer in front is never left out and neither is one whose window has rows in the list, so
/// that a person does not lose sight of tabs that are open.
pub(super) fn is_chosen_out(chosen: bool, in_front: bool, has_rows: bool) -> bool {
    chosen && !in_front && !has_rows
}

/// Whether the entry of a computer in the list's table is one that is left out: the computer in front has none, and is never left out.
pub(super) fn left_out(far: &Option<Far>) -> bool {
    far.as_ref().is_some_and(Far::left_out)
}

/// How many of the computers the list leaves out, for the quiet line that says so.
pub(super) fn left_out_count(fars: &[Option<Far>]) -> usize {
    fars.iter().filter(|far| left_out(far)).count()
}

/// What the quiet line after the last computer says: how many were left out, without naming them.
pub(super) fn left_out_words(n: usize) -> String {
    tr_n!(n, "{n} computer hidden", "{n} computers hidden")
}

/// Whether the list the file keeps of the ticked computers (`computers_shown`) leaves out the computer called `name`: with nothing named every computer is listed, and with
/// names the ones that are not among them are left out. The name is found as the config finds a computer (the blanks and the capitals round it do not tell two apart). It is asked
/// of a computer over ssh only: This Mac has no line to untick and is always listed. A computer that is not ticked is left out whatever its link says and whether or not it has tabs
/// in this window: whoever took it off the list meant that, and the quiet line at the foot says that some are left out.
pub(super) fn is_unticked(shown: &[String], name: &str) -> bool {
    !shown.is_empty() && crate::machine_order::place(shown, name).is_none()
}

/// What a line of the block `Computers` of the funnel's menu does when it is pressed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum ComputerPress {
    /// Every computer: nothing is ticked and the switch `Only online` is off.
    All,
    /// The switch `Only online`, flipped (`computers_only_online`).
    Online,
    /// One computer, ticked, or taken off the ones that are ticked.
    One(String),
}

/// One line of the block `Computers` of the funnel's menu: the name scripts know it by, its words, what it does, and whether it is in force.
#[derive(Clone, Debug)]
pub(super) struct ComputerLine {
    pub(super) key: String,
    pub(super) label: String,
    pub(super) press: ComputerPress,
    pub(super) ticked: bool,
}

/// The lines of the block `Computers` (the hosts of Rex's funnel: all of them, the ones that are online, the ones that are ticked) for the computers over ssh that are open, in the
/// order the list has them. None while there is none: This Mac alone has nothing to filter. `All computers` is ticked while nothing is named and the switch is off, `Only online` while
/// the switch is on, and a computer while the list names it; the two filters hold together, so both of the first two may be unticked while a computer is.
pub(super) fn computer_lines(names: &[String], shown: &[String], only_online: bool) -> Vec<ComputerLine> {
    if names.is_empty() {
        return Vec::new();
    }
    let mut lines = vec![
        ComputerLine { key: "eye-menu-computers-all".to_string(), label: tr!("All computers").to_string(), press: ComputerPress::All, ticked: shown.is_empty() && !only_online },
        ComputerLine { key: "eye-menu-computers-online".to_string(), label: tr!("Only online").to_string(), press: ComputerPress::Online, ticked: only_online },
    ];
    lines.extend(names.iter().map(|name| ComputerLine {
        key: format!("eye-menu-computer-{}", probe::slug(name, || "computer".to_string())),
        label: name.clone(),
        press: ComputerPress::One(name.clone()),
        ticked: crate::machine_order::place(shown, name).is_some(),
    }));
    lines
}

/// What the shell is asked to write when a line of the block is pressed, in order: nothing when the line is the one in force already (`All computers` with nothing named and the
/// switch off). A computer's line puts its name on the list or takes it off, and a list that names every computer that is open is no list: it is written empty, which is every
/// computer, so that a computer that is opened later is listed as well.
pub(super) fn computer_picks(press: &ComputerPress, names: &[String], shown: &[String], only_online: bool) -> Vec<Pick> {
    match press {
        ComputerPress::All => {
            let mut picks = Vec::new();
            if !shown.is_empty() {
                picks.push(Pick::ComputersShown(Vec::new()));
            }
            if only_online {
                picks.push(Pick::ComputersOnlyOnline(false));
            }
            picks
        }
        ComputerPress::Online => vec![Pick::ComputersOnlyOnline(!only_online)],
        ComputerPress::One(name) => {
            let mut now = shown.to_vec();
            if crate::machine_order::place(&now, name).is_some() {
                now.retain(|one| !one.trim().eq_ignore_ascii_case(name.trim()));
            } else {
                now.push(name.clone());
            }
            if names.iter().all(|each| crate::machine_order::place(&now, each).is_some()) {
                now.clear();
            }
            vec![Pick::ComputersShown(now)]
        }
    }
}

/// What the list in front draws for one computer that is not in front: its rows as that computer's window last told them, in the order the list
/// puts them, and how it stands.
pub(super) struct Far {
    rows: Arc<Vec<Row>>,
    sections: Vec<model::Section>,
    afters: Vec<Option<String>>,
    /// Its heading is folded, and how many rows that put away.
    folded: bool,
    away: usize,
    /// Its link dropped (being picked up again, or no waiting mends it): its rows are drawn veiled.
    veiled: bool,
    /// The window holds a session with it, so its tabs are known; one that is still being reached, or could not be, has none to list.
    reached: bool,
    /// The list leaves it out: the switch `Only online` says so (`is_left_out`, which never leaves out one with rows), the person's own choice (`computers_hidden`, `is_chosen_out`, the same) or the list of the
    /// ticked computers does not name it (`is_unticked`, which leaves out one with rows too). It has no heading and no rows to draw, and the keys of the list have no place there.
    left_out: bool,
    /// The eye is on in the window that draws the list: it is what the agents do, two lines each.
    activity: bool,
    /// The list says the model under a Thread (`list_rows = "with_model"`) and has no eye on, whose second line is the state of the agent: a row that
    /// knows its model (`Row::model`, told by its window) has it as a second line and is as tall as the eye's row (b885).
    with_model: bool,
}

/// One thing the list draws for a computer that is not in front, top to bottom.
pub(super) enum FarItem {
    /// The name of one of its projects, quiet. The number counts its headings, for the names that scripts know them by.
    Heading(usize, String),
    /// The row at this place of `Far::rows`.
    Row(usize),
    /// The one quiet line of a computer with no row to list.
    Quiet,
}

impl Far {
    /// The things to draw, in order: the project headings (a computer with one project has none, and a folded computer has none), the rows, or the
    /// one quiet line when there is no row. A fold that put every row away leaves the number at the heading and nothing under it.
    pub(super) fn items(&self) -> Vec<FarItem> {
        if self.left_out {
            return Vec::new();
        }
        let groups: Vec<&model::Group> = self.sections.iter().flat_map(|section| &section.groups).collect();
        if groups.is_empty() {
            return if self.folded && self.away > 0 { Vec::new() } else { vec![FarItem::Quiet] };
        }
        let mut items = Vec::new();
        let mut headings = 0;
        for group in groups {
            if group.headed && !self.folded {
                items.push(FarItem::Heading(headings, group.name.clone()));
                headings += 1;
            }
            items.extend(group.rows.iter().map(|at| FarItem::Row(*at)));
        }
        items
    }

    /// The line under the title of the row at this place of `rows`: the agent and the model of its Thread, as the window in front says it for its own rows
    /// (`side_model_line`). None while the eye is on (the row says how its agent stands), for the default choice, and for a tab that holds no Thread.
    fn model_line_of(&self, at: usize) -> Option<&str> {
        self.rows[at].model.as_deref().filter(|_| self.with_model)
    }

    /// How tall one thing of `items` is. Rows are what the window in front would give them: a line, or two while the eye is on, or where the row has the line
    /// of its model.
    pub(super) fn height_of(&self, item: &FarItem) -> f32 {
        match item {
            FarItem::Heading(..) => HEADING,
            FarItem::Row(at) => row_height(self.activity || self.model_line_of(*at).is_some(), false),
            FarItem::Quiet => QUIET,
        }
    }

    /// How tall everything under the computer's heading is, each item as the screen lays it (`laid`): what the length of the list counts.
    pub(super) fn height(&self) -> f32 {
        self.items().iter().map(|item| super::laid(self.height_of(item))).sum()
    }

    /// The tab numbers (the number each has in its own window) of the rows it draws, top to bottom: what the keys of the list step through.
    pub(super) fn drawn_tabs(&self) -> Vec<u64> {
        self.items()
            .into_iter()
            .filter_map(|item| match item {
                FarItem::Row(at) => Some(self.rows[at].tab),
                _ => None,
            })
            .collect()
    }

    /// The tab number, in its own window, of the row at this place of `rows`.
    pub(super) fn tab_at(&self, at: usize) -> u64 {
        self.rows[at].tab
    }

    pub(super) fn away(&self) -> usize {
        self.away
    }

    pub(super) fn folded(&self) -> bool {
        self.folded
    }

    pub(super) fn veiled(&self) -> bool {
        self.veiled
    }

    /// Whether the switch `Only online` leaves this computer out of the list.
    pub(super) fn left_out(&self) -> bool {
        self.left_out
    }

    /// What a script reads of what stands under the heading: the headings and rows as the front computer's are written, and the quiet line.
    pub(super) fn describe(&self) -> String {
        let mut out = String::new();
        // The switch `Only online` leaves it out: the list draws nothing of it, and the dump says so in a line of its own (a line that ends in a newline is no text of the window).
        if self.left_out {
            out.push_str("    left out\n");
        }
        for item in self.items() {
            match item {
                FarItem::Heading(_, name) => out.push_str(&format!("    heading {name}\n")),
                FarItem::Quiet => out.push_str(&format!("    quiet: {}\n", model::quiet_line(self.reached, self.activity))),
                FarItem::Row(at) => {
                    let row = &self.rows[at];
                    let after = self.afters[at].as_deref().map(|place| format!(" | after: {place}")).unwrap_or_default();
                    out.push_str(&format!(
                        "      row {} tab {}: {} | {} | {}{}{}\n",
                        row.place,
                        row.tab,
                        row.title,
                        row.second,
                        row.look.word(),
                        if row.unread { " | unread" } else { "" },
                        after,
                    ));
                }
            }
        }
        out
    }
}

impl Workspace {
    /// The rows of this window's tabs as the list of another window draws them under this computer's heading (`model::as_far`). The eye here is this
    /// window's own and the one that draws the list has its own, which is not known: the rows are asked as the eye would see them (a program that
    /// ended, the lines of busy panes), and the list in front leaves out what its own eye leaves out. Nothing is started or asked for: this reads
    /// what the window already knows of its tabs.
    pub fn far_tabs(&mut self, cx: &gpui_kit::App) -> Vec<Row> {
        let eye = std::mem::replace(&mut self.sidebar.activity, true);
        let rows = self.sidebar_rows(cx);
        self.sidebar.activity = eye;
        // The Thread of a tab is this window's, which the list in front cannot ask: the row carries the words that the list says under it (`list_rows`).
        rows.into_iter()
            .map(|row| {
                let model = self.tab_model_line(row.place, row.tab, cx);
                model::as_far(Row { model, ..row })
            })
            .collect()
    }

    /// The tab with this number comes to the front, as a press on its row does. Nothing when the window has no such tab: it was closed since the list that
    /// the person pressed in was drawn.
    pub fn go_to_tab(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(ix) = self.tabs.iter().position(|tab| tab.id == id) else {
            return false;
        };
        self.idle_seen_tab(ix, cx);
        self.select_tab_at(ix, window, cx);
        true
    }

    /// Whether the window has another computer open beside this Mac (the same count as the list's headings: one computer has none): what tells a Thread's
    /// `This Mac` from another place, which a Thread in a Small pane says only then (`ChatView::set_computers_source`).
    pub(in crate::workspace) fn has_other_computer(&self, cx: &gpui_kit::App) -> bool {
        self.machines.read(cx).chips.len() > 1
    }

    /// Whether the heading of this window's own computer is folded: only with more than one computer open is there a heading to fold.
    pub(in crate::workspace) fn computer_folded(&self, cx: &gpui_kit::App) -> bool {
        let machines = self.machines.read(cx);
        if machines.chips.len() < 2 {
            return false;
        }
        let own = match self.machine.as_deref() {
            Some(name) => Some(name),
            None => machines.chips.first().map(|chip| chip.name.as_ref()),
        };
        own.is_some_and(|name| machines.is_folded(name))
    }

    /// The picture at the heading of the computer called `name`: the one that was chosen for it in Settings, Computers (`computer_icons`, `computer_looks.rs`), else the server for a computer over ssh. This Mac
    /// is not one of the computers that a person gives a picture, and has the picture of what it is, a laptop or a computer for a desk (`this_computer::picture`).
    pub(super) fn heading_picture(&self, name: &str, remote: bool) -> &'static str {
        if !remote {
            return crate::this_computer::picture();
        }
        crate::computer_looks::asset_for(crate::computer_looks::icon_of(&self.config.computer_icons, name), true)
    }

    /// The computers over ssh that are open, in the order the list has them: the ones that the block `Computers` of the funnel's menu has a line for.
    pub(super) fn remote_computer_names(&self, cx: &gpui_kit::App) -> Vec<String> {
        self.machines.read(cx).chips.iter().filter(|chip| chip.is_remote()).map(|chip| chip.name.to_string()).collect()
    }

    /// What the list draws for the computer at `ix`, which is not the one in front.
    pub(super) fn far_of(&self, ix: usize, cx: &gpui_kit::App) -> Far {
        let machines = self.machines.read(cx);
        let activity = self.sidebar.activity;
        let chip = &machines.chips[ix];
        let rows = machines.tabs_of(chip.name.as_ref());
        let folded = machines.is_folded(chip.name.as_ref());
        let veiled = matches!(chip.status, Status::Reconnecting(_) | Status::Stuck(_));
        let reached = matches!(chip.status, Status::Ready | Status::Reconnecting(_) | Status::Stuck(_));
        let mut sections = model::sections(&rows, activity, &[]);
        // The folders of that computer are told apart by their own folders: its home is not known here, so none of them is said as `~`.
        model::told_apart(&mut sections, None);
        // Put in order by the sort that the person chose, as the rows of the computer in front are (`sections_counted_with`), by the places of this computer's own rows; held under the pointer as theirs are
        // (`hold_still`, b2855). The list of what goes on has its own order, as it has for them (`list_sort_now`).
        let sort = self.list_sort_now();
        let sections = if sort != crate::config::ListSort::Tabs {
            let places = model::places_by(&rows, sort);
            model::sorted(sections, sort, |at| u32::from(self.sidebar.hold.rank(&(ix, rows[at].tab), model::place_rank(places[at]))))
        } else if activity && self.config.eye_group == crate::config::EyeGroup::NeedsYou {
            // Held under the pointer as the rows of the computer in front are (`hold_still`, b2855).
            model::by_need_ranked(&rows, sections, |row| self.sidebar.hold.rank(&(ix, row.tab), model::urgency(row)))
        } else {
            sections
        };
        // The words typed in the filter of the foot (`foot_filter.rs`) keep only the rows that have every one of them, the name of the computer being a place for them to be found in;
        // and no fold puts a row away while they are typed.
        let typed = self.foot_text(cx);
        let filtering = !typed.is_empty();
        let sections = if filtering { crate::workspace::foot_narrow::narrowed_by(&rows, sections, &typed, chip.name.as_ref()) } else { sections };
        let (sections, away) = if folded && !filtering { model::put_away(&rows, sections) } else { (sections, 0) };
        let with_model = self.config.list_rows.shows_model() && !activity;
        // This is asked only for a computer that is not in front: the one in front has no entry and is never left out. A computer over ssh that the file's list of the ticked computers does
        // not name is left out as well, whatever its link says and whether or not it has tabs here (`is_unticked`).
        // This Mac is not one of the computers that a person leaves out: it is where the window is.
        // While words are typed in the foot, a computer that has no row they ask for is left out as the switch `Only online` leaves one out: no heading and no rows, and the quiet line that counts them.
        let chosen = chip.is_remote() && crate::computer_looks::is_hidden(&self.config.computers_hidden, chip.name.as_ref());
        let unticked = chip.is_remote() && is_unticked(&self.config.computers_shown, chip.name.as_ref());
        let left_out = unticked || is_left_out(self.config.computers_only_online, chip.status, false, !rows.is_empty()) || is_chosen_out(chosen, false, !rows.is_empty()) || (filtering && sections.is_empty());
        Far { afters: Self::sidebar_after_words(&rows, &crate::projects::name_of), rows, sections, folded, away, veiled, reached, left_out, activity, with_model }
    }

    /// The places of the keys down the list as it is drawn when another computer is open beside this one: the rows of each computer under its heading,
    /// in the order of the headings (`model::drawn_order`, b900). None when the list is not what shows the tabs, and none with one computer, whose keys
    /// count `listed_tabs` as they always did.
    pub(in crate::workspace) fn listed_stops(&self, window: &Window, cx: &gpui_kit::App) -> Option<Vec<model::Stop>> {
        let own = self.listed_tabs(window, cx)?;
        let (count, front) = {
            let machines = self.machines.read(cx);
            (machines.chips.len(), machines.active)
        };
        if count < 2 {
            return None;
        }
        let far: Vec<Vec<u64>> = (0..count).map(|ix| if ix == front { Vec::new() } else { self.far_of(ix, cx).drawn_tabs() }).collect();
        Some(model::drawn_order(front, &own, &far))
    }

    /// Whether a computer that is not in front has a row that the list draws, which the keys of the list walk to (`listed_stops`): the same rows asked of what has no window, as the lines of the palette have none.
    pub(in crate::workspace) fn other_computers_have_rows(&self, cx: &gpui_kit::App) -> bool {
        let (count, front) = {
            let machines = self.machines.read(cx);
            (machines.chips.len(), machines.active)
        };
        count > 1 && (0..count).any(|ix| ix != front && !self.far_of(ix, cx).drawn_tabs().is_empty())
    }

    /// A place of the keys is gone to: a tab of this window comes to the front, a row of another computer is pressed as the pointer would press it.
    pub(in crate::workspace) fn go_to_stop(&mut self, stop: model::Stop, window: &mut Window, cx: &mut Context<Self>) {
        match stop {
            model::Stop::Own(ix) => self.select_tab_at(ix, window, cx),
            model::Stop::Far { computer, tab } => self.far_row_pressed(computer, tab, cx),
        }
    }

    /// The heading of the computer at `ix` was pressed: a computer that is not in front is gone to, as it always was, and the one in front folds.
    pub(super) fn machine_heading_pressed(&mut self, ix: usize, cx: &mut Context<Self>) {
        let front = self.machines.read(cx).active == ix;
        self.machines.update(cx, |machines, cx| if front { machines.toggle_fold(ix, cx) } else { machines.select(ix, cx) });
    }

    /// The chevron of the heading of the computer at `ix` was pressed: its rows are put away but what waits, or, pressed again, are all listed.
    pub(super) fn toggle_computer_fold(&mut self, ix: usize, cx: &mut Context<Self>) {
        self.machines.update(cx, |machines, cx| machines.toggle_fold(ix, cx));
    }

    /// The computers told something (the list that every window shares changed): when a heading was folded or unfolded, in whichever window it was, the layout of this Mac's window is written with the
    /// folds as they are now (`State::computers_folded`). A status that came and went, a row, a chip: no fold changed, and nothing is asked of the disk. Another computer's window keeps none of it.
    pub(in crate::workspace) fn computer_folds_changed(&mut self, cx: &mut Context<Self>) {
        if self.machine.is_some() {
            return;
        }
        let now = self.machines.read(cx).folded_names();
        if now != self.computer_folds {
            self.computer_folds = now;
            self.touch(cx);
        }
    }

    /// `New tab on <Computer>` (the plus at the heading of the computer at `ix`): that computer is gone to, and its own window makes the tab that its plus makes
    /// (`WorkspaceEvent::StartOnComputer`, `Shell::start_on`, `Workspace::start_choice`). A computer is a place that a person goes to, and the page of a new tab asks nothing about where.
    pub(super) fn new_tab_on_computer(&mut self, ix: usize, cx: &mut Context<Self>) {
        let Some(chip) = self.machines.read(cx).chips.get(ix).cloned() else { return };
        cx.emit(WorkspaceEvent::StartOnComputer { computer: chip.name.to_string(), id: crate::chat_ui::agent_list::NEW_TAB.to_string(), folder: None, words: String::new() });
    }

    /// A row of the computer at `ix` was pressed: that computer comes to the front and the tab is gone to. While its link is down the press goes no
    /// further than the computer, as the press on its heading does.
    pub(in crate::workspace) fn far_row_pressed(&mut self, ix: usize, tab: u64, cx: &mut Context<Self>) {
        let veiled = self.machines.read(cx).chips.get(ix).is_some_and(|chip| matches!(chip.status, Status::Reconnecting(_) | Status::Stuck(_)));
        self.machines.update(cx, |machines, cx| if veiled { machines.select(ix, cx) } else { machines.open_tab(ix, tab, cx) });
    }

    /// One thing under the heading of the computer at `ix`.
    pub(super) fn side_far_item(
        &self,
        ix: usize,
        far: &Far,
        item: &FarItem,
        numbers: &HashMap<model::Stop, u8>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> gpui_kit::AnyElement {
        match item {
            FarItem::Heading(n, name) => self.side_far_heading(ix, *n, name, far),
            FarItem::Row(at) => self.side_far_row(ix, far, *at, numbers, window, cx),
            FarItem::Quiet => self.side_far_quiet(ix, far, cx),
        }
    }

    /// The one quiet line after the last computer that says how many the list left out (the switch `Only online`, or the person's choice; `left_out_words`): it names none of them and takes no press. It is drawn only while some are left out.
    pub(super) fn side_left_out_note(&self, n: usize) -> gpui_kit::AnyElement {
        let theme = self.theme;
        probe::named(
            div()
                .mx(px(SIDE))
                .px(px(super::card::calm::ROW_INSET))
                .h(px(QUIET))
                .flex_none()
                .flex()
                .items_center()
                .text_size(px(STATE_SIZE))
                .text_color(theme.text_faint)
                .child(SharedString::from(left_out_words(n))),
            || "side-computers-hidden".to_string(),
        )
        .into_any_element()
    }

    /// The section `Disconnected` as it stands now, for the height of the list and for its draw.
    pub(super) fn disconnected_section(&self, cx: &gpui_kit::App) -> Disconnected {
        Disconnected::of(&self.config, &self.remote_computer_names(cx), self.sidebar.disconnected_open)
    }

    /// The section `Disconnected` at the foot of the list: its heading, which opens and shuts it, and, while it is open, a row for each computer with a `Connect` that asks the shell for it
    /// (`WorkspaceEvent::OpenMachine`, which takes the name off the list and connects, as the line `Connect to NAME` of the palette does).
    pub(super) fn side_disconnected(&self, section: &Disconnected, cx: &mut Context<Self>) -> Vec<gpui_kit::AnyElement> {
        if section.names.is_empty() {
            return Vec::new();
        }
        let theme = self.theme;
        let chevron = if section.open { assets::CHEVRON_DOWN } else { assets::CHEVRON_RIGHT };
        let count = section.names.len();
        let heading = probe::named(
            div()
                .id("side-disconnected")
                .mx(px(SIDE))
                .mt(px(DISCONNECTED_GAP))
                .px(px(super::card::calm::ROW_INSET))
                .h(px(DISCONNECTED_HEAD))
                .flex_none()
                .flex()
                .items_center()
                .gap(px(9.0))
                .cursor_pointer()
                .lit(&theme, Lit::Row)
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.sidebar.disconnected_open = !this.sidebar.disconnected_open;
                    cx.notify();
                }))
                .child(glyph(chevron, controls::ICON, theme.text_faint))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(px(13.0))
                        .font_weight(crate::theme::medium())
                        .text_color(theme.text_dim)
                        .child(SharedString::from(tr!("Disconnected"))),
                )
                .child(div().flex_none().text_size(px(11.0)).text_color(theme.text_faint).child(SharedString::from(count.to_string()))),
            || "side-disconnected".to_string(),
        )
        .into_any_element();
        let mut out = vec![heading];
        if section.open {
            for (ix, name) in section.names.iter().enumerate() {
                let asked = name.clone();
                out.push(probe::named(
                    div()
                        .id(("side-disconnected-row", ix))
                        .mx(px(SIDE))
                        .px(px(super::card::calm::ROW_INSET))
                        .h(px(DISCONNECTED_ROW))
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap(px(9.0))
                        .child(div().flex_1().min_w_0().truncate().text_size(px(13.0)).text_color(theme.text_dim).child(SharedString::from(name.clone())))
                        .child(probe::named(
                            controls::chip(("side-disconnected-connect", ix), tr!("Connect"), theme)
                                .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| cx.emit(WorkspaceEvent::OpenMachine(asked.clone())))),
                            move || format!("side-disconnected-connect-{ix}"),
                        )),
                    move || format!("side-disconnected-{ix}"),
                ).into_any_element());
            }
        }
        out
    }

    /// The name of one of the projects of a computer that is not in front, small and quiet as the headings of the list are. It folds nothing and is
    /// carried nowhere: the folds of the projects and their moves are the window's own, on its own computer.
    fn side_far_heading(&self, ix: usize, n: usize, name: &str, far: &Far) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let id = (ix * 1000 + n) as u64;
        probe::named(
            div()
                .id(("side-far-heading", id))
                .mx(px(SIDE))
                .px(px(super::card::calm::ROW_INSET))
                .h(px(HEADING))
                .pt(px(HEADING_TOP))
                .flex_none()
                .flex()
                .items_center()
                .text_size(px(11.0))
                .font_weight(crate::theme::medium())
                .text_color(theme.text_faint)
                .when(far.veiled, |this| this.opacity(controls::DISABLED))
                .child(div().min_w_0().truncate().child(SharedString::from(name.to_string()))),
            move || format!("side-far-heading-{ix}-{n}"),
        )
        .into_any_element()
    }

    /// The one quiet line under the heading of a computer with no row to list: why there is none, in its own words (`model::quiet_line`), and the way out of the emptiness at the end of the line: where the
    /// computer is reached and its link is not down, `New tab`, which does what the plus of the heading does (`new_tab_on_computer`, `b5213`); where it is down or waits for a person, the first row of its menu,
    /// which tries the link again (`computer_menu::ComputerRow::Again`, in the chip's own words for how it stands), so that a person who sees `Not connected` has something to press where the eye is.
    fn side_far_quiet(&self, ix: usize, far: &Far, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let status = self.machines.read(cx).chips.get(ix).map(|chip| chip.status);
        let down = status.filter(|status| matches!(status, Status::Failed | Status::Stuck(_) | Status::Reconnecting(_)));
        let link = match (far.reached && !far.veiled, down) {
            (true, _) => Some(("side-machine-empty-new", tr!("New tab"), None)),
            (false, Some(status)) => Some(("side-machine-empty-again", super::computer_menu::ComputerRow::Again.words(status), Some(()))),
            (false, None) => None,
        }
        .map(|(id, words, again)| {
            probe::named(
                div()
                    .id((id, ix))
                    .flex_none()
                    .cursor_pointer()
                    .text_color(theme.text_dim)
                    .lit_shaped(&theme, Lit::Link)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| match again {
                        Some(()) => this.machines.update(cx, |machines, cx| machines.reconnect(ix, cx)),
                        None => this.new_tab_on_computer(ix, cx),
                    }))
                    .child(SharedString::from(words)),
                move || format!("{id}-{ix}"),
            )
        });
        probe::named(
            div()
                .mx(px(SIDE))
                .px(px(super::card::calm::ROW_INSET))
                .h(px(QUIET))
                .flex_none()
                .flex()
                .items_center()
                .gap(px(controls::SM))
                .text_size(px(STATE_SIZE))
                .text_color(theme.text_faint)
                .child(div().flex_1().min_w_0().truncate().child(SharedString::from(model::quiet_line(far.reached, far.activity))))
                .children(link),
            move || format!("side-machine-empty-{ix}"),
        )
        .into_any_element()
    }

    /// One tab of a computer that is not in front, as a row of the list: its tile, its name at 13 points and, while the eye is on, how its agent
    /// stands under it, as the rows of the window in front are, or, with the eye off and the model asked for (`list_rows`), the agent and model of its
    /// Thread. It has nothing at the right, takes no close, no drag and no menu (those are the
    /// window's own, of its own tabs), and is lit when pointed at. A press goes through the shell (`far_row_pressed`); a veiled row is drawn faint
    /// and says so to a script by a mark of no size (`side-far-veiled-IX-PLACE`).
    fn side_far_row(&self, ix: usize, far: &Far, at: usize, numbers: &HashMap<model::Stop, u8>, window: &mut Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let row = &far.rows[at];
        let (tab, place) = (row.tab, row.place);
        // A tab number is the window's own: the machine and the tab together are what no other row of the list has.
        let unique = ((ix as u64) << 32) | (tab & 0xffff_ffff);
        let status = mark::Status::of(row.look, row.unread).or_else(|| row.idle.status().filter(|_| far.activity));
        let tone = second_line_ink(status, theme);
        // While Cmd is held the row that a number key goes to wears the number, as the rows of this computer do (`listed_stops`, b900).
        let chip = numbers.get(&model::Stop::Far { computer: ix, tab }).map(|number| {
            tab_numbers::chip_named(format!("tab-number-far-{ix}-{place}"), (1 << 62) | unique, *number, self.sidebar.numbers.press(), theme)
        });
        let (title_size, line_size) = self.list_text();
        let title = name_and_rest::name_and_rest(
            title_size,
            controls::SM,
            (SharedString::from(row.title.clone()), title_ink(row, false, theme), gpui_kit::FontWeight::NORMAL),
            far.afters[at].clone().map(|place| (SharedString::from(place), theme.text_faint)),
            ("side-far-title", ix * 1000 + place),
        );
        // The agent and the model of the Thread, for `list_rows = "with_model"` where the eye's own second line is not there (`Far::model_line_of`).
        let model_line = far.model_line_of(at).map(str::to_string);
        // The `+N` for the agents that the pile has no card for (a tab of more than three), quiet at the end of the title's line as the rows of this computer say it (`side_row`,
        // b992): the row draws the same cards (`tab_fan::resting_marks`), so it says the same words by the same rule (`mark::stack::more_words`), in every look (b1004, m2).
        let more = mark::stack::more_words(mark::stack::LIST, row.panes)
            .map(|words| probe::named(super::tab_stack::more_label(words, theme), move || format!("side-far-more-{ix}-{place}")));
        let words = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .justify_center()
            .child(div().flex().items_center().gap(px(controls::XS)).child(div().flex_1().min_w_0().child(title)).children(more))
            .when(far.activity, |this| {
                // The other panes of the tab that are going on end the line as `+2`, as the rows of this computer say it (`side_row`).
                let others = model::others_words(row).map(|more| {
                    probe::named(
                        div().flex_none().text_size(px(line_size)).line_height(px(15.0)).text_color(tone.opacity(0.85)).child(SharedString::from(more)),
                        move || format!("side-far-others-{ix}-{place}"),
                    )
                });
                this.child(
                    div().flex().items_center().gap(px(controls::XS)).child(
                        div().min_w_0().truncate().text_size(px(line_size)).line_height(px(15.0)).text_color(tone).child(SharedString::from(row.second.clone())),
                    )
                    .children(others),
                )
            })
            .when_some(model_line.clone(), |this, line| {
                this.child(probe::named(
                    div().min_w_0().truncate().text_size(px(line_size)).line_height(px(15.0)).text_color(tone).child(SharedString::from(line)),
                    move || format!("side-far-model-{ix}-{place}"),
                ))
            });
        let far_height = row_height(far.activity || model_line.is_some(), false);
        let body = div()
            .id(("side-far-tab", unique))
            .relative()
            .w_full()
            .pl(px(super::card::calm::ROW_INSET))
            .pr(px(super::card::calm::ROW_INSET))
            .h(px(far_height))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(model::fan::GAP))
            .rounded_by(design::row_corner(far_height))
            .cursor_pointer();
        let body = controls::lit_on(body, ElementId::from(("side-far-tab", unique)), false, design::row_corner(far_height), Tone::Ground, &theme, window, cx);
        // The row that the keyboard has picked has the ring, as the rows of this computer do (`rail_ring_on`, b900).
        let ringed = self.rail_far_ring_on(ix, tab, window, cx);
        let body = body
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.far_row_pressed(ix, tab, cx)))
            .when(ringed, |this| {
                this.child(probe::named(
                    div().absolute().top_0().left_0().size_full().rounded_by(design::row_corner(far_height)).shadow(design::focus_ring(&theme)),
                    move || format!("side-far-ring-{ix}-{place}"),
                ))
            })
            .when(far.veiled, |this| {
                this.opacity(controls::DISABLED).child(probe::named(div().absolute().size(px(0.0)), move || format!("side-far-veiled-{ix}-{place}")))
            })
            .child(crate::workspace::tab_fan::resting_marks(&Row { tab: unique, ..row.clone() }, status, chip, theme))
            .child(words);
        div().mx(px(SIDE)).flex_none().child(probe::named(body, move || format!("side-far-tab-{ix}-{place}"))).into_any_element()
    }
}

// The switch `Only online` in the list (his A1046c): who is left out, who stays, the quiet line that says how many, and the command of the palette.
#[cfg(all(test, feature = "offscreen"))]
#[path = "sidebar_only_online_tests.rs"]
mod only_online_tests;

// The picture at the heading of a computer, and the computers that the person left out of the list (his A1065: b3510, b3512).
#[cfg(all(test, feature = "offscreen"))]
#[path = "sidebar_computer_looks_tests.rs"]
mod computer_looks_tests;

// `Open SSH config file` of the palette (b3581): one press, one opening, through the door that Settings has as a button.
#[cfg(all(test, feature = "offscreen"))]
#[path = "ssh_config_command_tests.rs"]
mod ssh_config_command_tests;

// The block `Computers` of the funnel's menu: its lines, what each writes, and the list leaving out the computers that are not ticked.
#[cfg(all(test, feature = "offscreen"))]
#[path = "eye_computers_tests.rs"]
mod eye_computers_tests;

// The section `Disconnected` at the foot of the list: shut with its heading alone, a row and a `Connect` for each computer when it is open, and the length of the list that counts it (b4147).
#[cfg(all(test, feature = "offscreen"))]
#[path = "sidebar_disconnected_tests.rs"]
mod disconnected_tests;
