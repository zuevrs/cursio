//! The sidebar of vertical tabs, with no window in it: what a row says, which rows are listed, and under which
//! headings and in what order. The window draws it (`workspace/sidebar.rs`).

use crate::config::TabsSide;
use crate::rail::Look;
use crate::widgets::Face;
use std::path::PathBuf;

/// How wide the column is until its edge is taken, the least it is made, and the most.
pub const WIDTH: f32 = 240.0;
pub const LEAST: f32 = 200.0;
pub const MOST: f32 = 380.0;

/// What the heading of the tabs that are in no project says, and what the local machine is called in it.
pub const OTHER: &str = crate::projects::NO_PROJECT;
/// What the local machine is called where its owner gave it no name: `This Mac`, and `This PC` on Windows (`this_computer`).
pub fn this_mac() -> &'static str {
    crate::this_computer::in_a_list()
}
/// What the heading of the pinned tabs says: they are listed first, whatever project each is in.
pub const PINNED: &str = "Pinned";

/// How wide the sidebar is made when it was dragged to `width` (or never was).
pub fn clamp_width(width: f32) -> f32 {
    width.clamp(LEAST, MOST)
}

/// The narrowest window the column is drawn in: the column at rest (`WIDTH`) and a pane beside it that is as wide as the column. Under
/// it the column asked for 240 of a window of 300 and left the pane 60 points (nothing at 200), with the name of the tab broken
/// letter by letter down it; the tabs then go along the top, as they do when the setting says so, and the setting is not changed: the
/// column is back when the window is wide enough. The least window the app opens is 560 (`window_min_size`), so this is for a window
/// that something else made small.
pub const WINDOW_LEAST: f32 = 480.0;

/// How wide the column is in a window this wide, with the tabs in it (`vertical`) or not, and `chosen` the width its edge was
/// taken to (`None`: it never was): nothing along the top (nor in a window under `WINDOW_LEAST`), else what was chosen, in its
/// bounds, and never more than half of the window. The column is there at every width from that and whatever panel is open: a
/// window too narrow for the panes beside it takes the room of the panel at the right first (`fit_docks`), which says so when it is
/// asked for, and never the room of the tabs.
pub fn width(window_width: f32, vertical: bool, chosen: Option<f32>) -> f32 {
    if !vertical || window_width < WINDOW_LEAST {
        return 0.0;
    }
    clamp_width(chosen.unwrap_or(WIDTH)).min(window_width * 0.5)
}

/// How much of the column is left clear on each side of a row, and how round a row is when it is lit (the one in front,
/// the one under the mouse, the one a tab is carried over): 8 points and `design::R_CONTROL`. A tab, a machine and the
/// picture of a tab that was just closed are all made of the two, so that they stay one shape.
pub const INSET: f32 = 8.0;
#[cfg(test)]
pub const ROW_RADIUS: f32 = crate::design::R_CONTROL;

/// Where two things stand while the tabs are in the sidebar. With the tabs along the top neither is asked: the strip
/// has the tabs, and the bar keeps the button that opens the sessions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Top {
    /// The button that opens the sessions of the project is in the sidebar's first row, level with the eye, and not
    /// in the bar over the panes, which keeps what is left (the project, the files, the search, the settings).
    pub sessions_in_sidebar: bool,
    /// The bar over the panes names the tab in front, because the sidebar does not: it is away, or its list leaves that tab
    /// out (the eye shows only what is going on).
    pub front_in_bar: bool,
}

/// Where the sessions button and the name of the tab in front stand for a list at the LEFT, as the tests of the rule pin it: the window asks `top_on`,
/// which is told the side (`tabs_side`, build187). `drawn` is whether the sidebar is on screen, and `front_listed` whether its list has the tab in front.
#[cfg(test)]
pub fn top(vertical: bool, drawn: bool, front_listed: bool) -> Top {
    top_on(TabsSide::Left, vertical, drawn, front_listed)
}

/// `top` for a list that stands on `side` (`tabs_side`, build187): the Sessions panel opens at the LEFT of the window, so a list at the right does not
/// have its button; it stays in the bar, in the left group after the traffic lights, where a window with the tabs along the top has it. The name of the
/// tab in front is the bar's by the same rule as at the left.
pub fn top_on(side: TabsSide, vertical: bool, drawn: bool, front_listed: bool) -> Top {
    match (vertical, drawn) {
        (false, _) => Top { sessions_in_sidebar: false, front_in_bar: false },
        (true, true) => Top { sessions_in_sidebar: side == TabsSide::Left, front_in_bar: !front_listed },
        (true, false) => Top { sessions_in_sidebar: false, front_in_bar: true },
    }
}

/// How much of the window's width the list takes at each of its edges (`tabs_side`, build187): the whole of it at the left or at the right, and never
/// at both. Everything that is laid out beside the list (the bar, the panels, the panes, the focus ring, the edges that are dragged) begins at `left` and
/// ends `right` short of the window's other edge, so the window has ONE place that says where the list is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Edges {
    pub left: f32,
    pub right: f32,
}

impl Edges {
    /// The room the list takes, from whichever edge it stands at.
    pub fn list(self) -> f32 {
        self.left + self.right
    }
}

/// The edges for a list `list` wide that stands on `side`: nothing where there is no list (`list` is 0: the tabs are along the top, the list is put
/// away, or it hides in a drawer).
pub fn edges(list: f32, side: TabsSide) -> Edges {
    match side {
        TabsSide::Left => Edges { left: list, right: 0.0 },
        TabsSide::Right => Edges { left: 0.0, right: list },
    }
}

/// How far a point `x` of a window `window_width` wide is from the edge the list stands at: `x` itself at the left, the distance to the right edge at the
/// right. The drawer's rule, the swipe's reader and the drag of the list's own edge are all written for a list at the left, and are fed this, so a
/// list at the right is the same rules seen in a mirror and no rule is written twice.
pub fn from_edge(side: TabsSide, window_width: f32, x: f32) -> f32 {
    match side {
        TabsSide::Left => x,
        TabsSide::Right => window_width - x,
    }
}

/// How many sessions the list's last group, `Earlier`, lists when it is open: the newest ones of the project (`build130_tab_list_one_list`,
/// where the Sessions section that shared the column with the tabs went).
pub const EARLIER_SESSIONS: usize = 5;

/// A row of the list's last group, `Earlier`, in the order the rows stand: the word that opens and closes the group, the sessions it lists, and
/// the way to all of them. A key walks these and a press on each does one thing (`workspace::sidebar_earlier`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EarlierRow {
    /// The word `Earlier`: a press opens the group or closes it.
    Head,
    /// The session at this place among the ones listed (the newest first).
    Session(usize),
    /// `All sessions`: opens the Sessions panel, the door to all of them; a press on it again, with the panel open, puts the keyboard in the panel's filter
    /// (`design26_sessions_door` s1, A682).
    All,
    /// `Archived (N)`: the sessions that were put away, which the group does not list. The last row of the open group: a press goes to where they are listed, the Sessions
    /// panel with its fold of the archived ones open (`build201_tabs_calm` t4, A670).
    Archived,
}

/// The rows of the group `Earlier` when `sessions` of the project's sessions are there to list and `archived` are put away. A project with neither has no group; closed
/// it is ONE row, the word; open it is the word, the newest `EARLIER_SESSIONS` and `All sessions`, which stands under them even when fewer than that are listed (it is
/// the way to the rest, and to the Sessions panel's filter), and then, only when some are archived, `Archived (N)` as the LAST row: the sessions that a person put away are
/// not lost, and this is where to look for them (`build201_tabs_calm` t4). A project whose sessions are all archived has the group still, for that row.
///
/// The group is the Sessions panel's DOOR and not a copy of it (`design26_sessions_door` s1, A668 and A682: the tab list and the panel listed the same five sessions
/// side by side): with the panel open (`panel`) the sessions are in the panel, so the open group lists none and a session is never drawn twice; it keeps the word (which says
/// how many there are), `All sessions` and `Archived (N)`.
pub fn earlier_rows(open: bool, panel: bool, sessions: usize, archived: usize) -> Vec<EarlierRow> {
    if sessions == 0 && archived == 0 {
        return Vec::new();
    }
    let mut rows = vec![EarlierRow::Head];
    if open {
        if !panel {
            rows.extend((0..sessions.min(EARLIER_SESSIONS)).map(EarlierRow::Session));
        }
        rows.push(EarlierRow::All);
        if archived > 0 {
            rows.push(EarlierRow::Archived);
        }
    }
    rows
}

/// How long an agent has been as it is, as the eye's row says it at the end of its second line: a minute at a time and no finer, so that a row that nothing
/// redraws is never wrong (`<1m`, then `elapsed::span`: `5m`, `2h`).
pub fn age(held: u64) -> String {
    if held < 60 { "<1m".to_string() } else { crate::elapsed::span(held) }
}

/// Whether the list has the row: all rows are listed, except that with `activity` only what is going on is.
pub fn is_listed(row: &Row, activity: bool) -> bool {
    !activity || is_active(row)
}

/// One tab, as a row of the sidebar. Rows are compared: a window that is not in front tells the list in front its rows only when they changed
/// (`Machines::set_tabs`, `build131_tab_list_computers_and_eye`).
#[derive(Clone, PartialEq)]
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
    /// That pane's failure is a limit of its plan (`rail::stopped_at_limit`): the row's dot and words are the amber `Limit`, and not the red `Failed`.
    pub limit: bool,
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
    /// The tab and the pane that began a pane of it, when that pane stands in another tab of this computer (`started_by` is its name): the list puts the row under the
    /// row of that tab, where both are in one group (`sidebar_nest`, `design38_helpers_fold`).
    pub parent: Option<Parent>,
    /// How many PANES the tab holds, counted as the strip and the overview count them (one card for each, so a shell at its prompt is a card too, the quiet `>_`
    /// one): from two the mark is a pile (`build201_tabs_calm` t1, A667: a Thread with a Terminal beside it was two cards in the strip and a lone tile here, for
    /// this field counted only the programs among them). A pane that one of them began and that stands in a tab of its own is not counted, it has its own row (with
    /// the branch, `started_by`); the card of the tab does list it, under its parent.
    pub panes: usize,
    /// What a tab with no agent in it has going on, as far as the list of what goes on is told (`activity_idle`, `build117` t1). The window
    /// fills it only while that switch is on and the eye is; with either off every row says `Nothing` and the list is what it always was.
    pub idle: Idle,
    /// The busy panes of the tab, one for each, for the list of what goes on while `activity_each_process` is on (`build117` t2): the window
    /// fills it only then and only for a tab with more than one pane busy, and `each_of` is what a row lists.
    pub each: Vec<Each>,
    /// Whether the tile of the row shows its colour (`tab_icon_colour`, `build117` t3; `mark::colour_shows`): the window answers it for the pane that
    /// speaks for the tab, which is the pane with the keyboard or another.
    pub colour: bool,
    /// The agent and the model of the Thread that speaks for the tab, `Claude Code, Sonnet 5.5`, for the row that another window's list draws for it
    /// (`list_rows = "with_model"`, b885). The window of the tab fills it only for the rows it tells another (`Workspace::far_tabs`) and only while that
    /// choice is on, for the list in front cannot ask a Thread that is in another window; a window's own rows are asked at the draw (`side_model_line`)
    /// and carry none.
    pub model: Option<String>,
}

/// The pane that began a pane of a tab, and the tab that holds it: what the list nests the tab's row by (`Row.parent`, `sidebar_nest`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Parent {
    /// The tab (`Row.tab`) of the pane that began it: the row that its row stands under.
    pub tab: u64,
    /// That pane, which the fold of the helpers under a Manager is remembered by (`sidebar_nest::Key`).
    pub pane: u32,
}

/// One busy pane of a tab, as the line under the tab's name says it: a pane the window knows is busy, what it is, and how it stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Each {
    /// The pane, which a press on its line asks the window for.
    pub pane: u32,
    /// What the pane is: the agent's name, or the program that runs in it, or `Shell` for a shell that rang.
    pub title: String,
    /// How it stands, in the words of the tab's own second line.
    pub words: String,
    /// The one mark of how it stands, the dot or the ring that turns; none for a pane that has said nothing.
    pub status: Option<crate::mark::Status>,
    /// The pane that has the keyboard in its tab.
    pub focused: bool,
}

/// The least number of busy panes for a row to list them one by one: with one the row says what it always said (its second line).
pub const EACH_LEAST: usize = 2;

/// The lines that a row has under its name: the busy panes when there are `EACH_LEAST` of them, and none otherwise.
pub fn each_of(row: &Row) -> &[Each] {
    if row.each.len() >= EACH_LEAST { &row.each } else { &[] }
}

/// What goes on in a tab that has no agent in it, for the list of what goes on (`activity_idle`). The name is the program's, as a person
/// calls it (`cargo`, `dash.py`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Idle {
    /// Nothing that the list would keep the tab for.
    #[default]
    Nothing,
    /// A program has the front of a plain shell in one of its panes and has had it for a few seconds: the tab goes on while it runs,
    /// however quiet the program is.
    Running(String),
    /// A program of it ended and nobody has seen the tab since: it stays in the list until it is seen (in front for a moment, or its row
    /// clicked).
    Ended(String),
}

impl Idle {
    /// What the row says under its title in place of the folder: the state in a word and the program's name.
    pub fn words(&self) -> Option<String> {
        match self {
            Idle::Nothing => None,
            Idle::Running(name) => Some(format!("Running {name}")),
            Idle::Ended(name) => Some(format!("Ended {name}")),
        }
    }

    /// The program's name, for the line of a pane that has one.
    pub fn name(&self) -> Option<&str> {
        match self {
            Idle::Nothing => None,
            Idle::Running(name) | Idle::Ended(name) => Some(name),
        }
    }

    /// How it stands, in one word, for the line of a pane.
    pub fn state_word(&self) -> Option<&'static str> {
        match self {
            Idle::Nothing => None,
            Idle::Running(_) => Some("Running"),
            Idle::Ended(_) => Some("Ended"),
        }
    }

    /// The mark at the corner of the tile: a program that ended unseen is the quiet dot of what finished while nobody looked, the one
    /// that an agent's end has (`Status::Unseen`); one that runs says nothing there, since nobody has told what it is at.
    pub fn status(&self) -> Option<crate::mark::Status> {
        matches!(self, Idle::Ended(_)).then_some(crate::mark::Status::Unseen)
    }
}

/// Whether the mark of a row is drawn as a pile: its tab holds more than one pane (a tab with many tabs in it, the owner said), the very count that the strip's
/// stack of cards is made from (`build201_tabs_calm` t1).
pub fn is_stacked(row: &Row) -> bool {
    is_pile(row.panes)
}

/// The same for a tab that holds `panes` panes, before its row is made.
pub fn is_pile(panes: usize) -> bool {
    panes >= 2
}

/// How many cards stand behind the tile of a row that is a pile: one for a tab of two panes, two for three or more. Two are the most that are
/// drawn, as Rex draws them: a third sliver is no room that a row has above its tile, and the count is on the card that the row opens (`build133`, t1:
/// the one square that stood behind the tile touched it and read as a smear, and a pile of one card cannot tell two panes from nine).
pub fn cards_behind(panes: usize) -> usize {
    panes.saturating_sub(1).min(2)
}

/// How the pane that speaks for a row stands, as the one mark of its tile: what `mark::Status::of` says, with a limit told from a failure.
pub fn status_of(row: &Row) -> Option<crate::mark::Status> {
    crate::mark::Status::of_stop(row.look, row.unread, row.limit)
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
    crate::graphemes::head(&line, 160).to_string()
}

/// Whether the list of what is going on has the row: an agent is in one of its panes, or a pane of it is not idle
/// (a shell whose bell rang). The shells, an editor and the like are left out of it, unless the window has said that a program
/// runs in the tab or ended in it unseen (`Idle`: only with `activity_idle` on).
pub fn is_active(row: &Row) -> bool {
    row.agents > 0 || row.look != Look::Idle || row.idle != Idle::Nothing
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
pub fn step<T: Copy + PartialEq>(order: &[T], from: T, delta: isize) -> Option<T> {
    let last = order.len().checked_sub(1)?;
    let Some(at) = order.iter().position(|place| *place == from) else {
        return Some(if delta < 0 { order[last] } else { order[0] });
    };
    Some(order[(at as isize + delta).rem_euclid(order.len() as isize) as usize])
}

/// One place that the keys go to down the list when another computer is open beside this one: a tab of the window in front (its place among its
/// tabs) or a row of another computer (that computer's place among the chips, and the tab's own number in its window). With one computer the keys
/// count `top_to_bottom` as they always did and none of this is asked (b900).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Stop {
    Own(usize),
    Far { computer: usize, tab: u64 },
}

/// Every place of the keys in the order the list draws them: the computers one after the other as their headings stand, the one in front with
/// `own` (its tabs top to bottom, `top_to_bottom`) and each other with the rows it draws, `far[computer]` (`far[front]` is not read). Arrow keys,
/// the number keys and Next and Previous Tab all walk this one order, so that what a number says on a row is the row it goes to.
pub fn drawn_order(front: usize, own: &[usize], far: &[Vec<u64>]) -> Vec<Stop> {
    let mut order = Vec::new();
    for (computer, rows) in far.iter().enumerate() {
        if computer == front {
            order.extend(own.iter().map(|place| Stop::Own(*place)));
        } else {
            order.extend(rows.iter().map(|tab| Stop::Far { computer, tab: *tab }));
        }
    }
    order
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
    /// A press on its heading folded it (`folded`): the tabs it was holding are put away, but the one in front and the ones that wait for the
    /// person, so `rows` is what is left of them.
    pub folded: bool,
    /// How many tabs a fold put away; the heading says how many.
    pub hidden: usize,
    /// How each of `rows` stands in a family of Managers and their helpers, one for each (`sidebar_nest::nested`). Empty for a group that has no family: every row is alone.
    pub nest: Vec<crate::sidebar_nest::Nest>,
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
    machine.map_or_else(|| this_mac().to_string(), str::to_string)
}

/// The most letters of the name that this Mac was given (`this_mac_name`) that a heading shows; a longer one is cut at a whole cluster. A name is a few
/// words, and the narrowest list is 200 pt wide.
pub const THIS_MAC_NAME_MOST: usize = 40;

/// What the heading of this Mac says (`build132_rex_small_parity` t2, b649): the name that the person gave it, as one line (no control character and no
/// space at either end) cut at `THIS_MAC_NAME_MOST` letters by whole clusters; `This Mac` when they gave none, only blanks, or a first cluster too long to
/// keep. Only the start of the text is read (four times what is shown), because the list asks each time it is drawn: a name of 20 MB costs a frame
/// what a short one does.
pub fn this_mac_label(named: &str) -> String {
    let line: String = named.chars().take(4 * THIS_MAC_NAME_MOST).filter(|letter| !letter.is_control()).collect();
    let cut = crate::graphemes::head(line.trim(), THIS_MAC_NAME_MOST).trim_end();
    if cut.is_empty() { this_mac().to_string() } else { cut.to_string() }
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
        // Where each group is, by what puts a row in it (the pinned group is one for all projects), so that a row finds its group at once and a
        // list of hundreds of tabs in dozens of projects is not read through its groups once for every tab.
        let mut places: std::collections::HashMap<(bool, Option<&std::path::Path>), usize> = std::collections::HashMap::new();
        for (at, row) in rows.iter().enumerate() {
            if row.machine != machine || !is_listed(row, activity) {
                continue;
            }
            let key = (row.pinned, if row.pinned { None } else { row.project.as_deref() });
            match places.get(&key) {
                Some(&place) => groups[place].rows.push(at),
                None => {
                    places.insert(key, groups.len());
                    groups.push(Group {
                        project: if row.pinned { None } else { row.project.clone() },
                        name: match (row.pinned, row.project.as_deref()) {
                            (true, _) => PINNED.to_string(),
                            (false, project) => project.map_or_else(|| OTHER.to_string(), crate::projects::name_of),
                        },
                        rows: vec![at],
                        headed: true,
                        pinned: row.pinned,
                        folded: false,
                        hidden: 0,
                        nest: Vec::new(),
                    });
                }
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

/// The list with what needs the person first (`eye_group = "needs_you"`, `build129` t4, b677): the same machines, projects and rows as `sections`
/// made, with the rows of each group in the one order of agents (`activity::rank`, which `Look::urgency` says for a look: what asks, what failed,
/// what finished unseen, what works, the rest) and the tabs of one state in the order they had. A project whose most pressing row is more pressing
/// than another's stands before it, the pinned group stays first and a machine keeps its place: nothing is added, dropped or renamed.
pub fn by_need(rows: &[Row], mut sections: Vec<Section>) -> Vec<Section> {
    for section in &mut sections {
        // `sort_by_key` is stable: what stands alike keeps the order the tabs have, and projects that are alike the order of their first tab.
        for group in &mut section.groups {
            group.rows.sort_by_key(|at| urgency(&rows[*at]));
        }
        section.groups.sort_by_key(|group| (!group.pinned, group.rows.first().map_or(u8::MAX, |at| urgency(&rows[*at]))));
    }
    sections
}

/// Whether a row is what a fold leaves in the list: the tab in front, and a tab that waits for the person (an agent that asks, that failed, or that ended
/// while the person was away: what `activity::Stand::wants_a_look` says). A fold puts away what is quiet and never what is asking.
pub fn waits(row: &Row) -> bool {
    row.front || stand(row).wants_a_look()
}

/// How a row stands for the purpose of order: what its leading pane says, and a program that ended in a tab with no agent and has not been looked at is a
/// finish that nobody has looked at (`Idle::Ended`, the quiet dot that an agent's own end has too).
fn stand(row: &Row) -> crate::activity::Stand {
    crate::activity::Stand::of(row.look.state(), row.look == Look::Done || matches!(row.idle, Idle::Ended(_)))
}

/// The sections with the projects that `is_folded` says are folded put away (`build130_tab_list_one_list`: a press on a project's heading): the tabs of
/// such a project leave the list but the ones `waits` says stay, and its `Group` says it is folded and how many are away. Only a group that has its heading
/// is folded, because with none there is nothing to press to open it again, and the pinned tabs and the ones of no project have no folder to be folded by.
pub fn folded(rows: &[Row], mut sections: Vec<Section>, is_folded: impl Fn(&std::path::Path) -> bool) -> Vec<Section> {
    for group in sections.iter_mut().flat_map(|section| &mut section.groups) {
        let Some(project) = group.project.as_deref() else { continue };
        if group.pinned || !group.headed || !is_folded(project) {
            continue;
        }
        let before = group.rows.len();
        group.rows.retain(|at| waits(&rows[*at]));
        group.folded = true;
        group.hidden = before - group.rows.len();
    }
    sections
}

/// A row of a tab of another computer (one that is not in front), as the list in front keeps it and draws it under that computer's heading
/// (`build131_tab_list_computers_and_eye`, b754). The tab in front of that computer is not the one in front of the window, so the row is not
/// picked; what the row would say of how long or of what the tab knows of itself would be stale a moment after it was told, and is left out so
/// that a row that is told again is equal to the one before it (`Machines::set_tabs` tells nothing that did not change); and the lines of its
/// busy panes are the one computer's window's own, so the row stands as one.
pub fn as_far(mut row: Row) -> Row {
    row.front = false;
    row.held = None;
    row.facts = Default::default();
    row.each = Vec::new();
    row
}

/// The sections with what a fold of the whole computer puts away taken out, and how many rows that was: the computer's heading was pressed (the
/// computer is folded as a project is, `folded`), so what is quiet goes, and what `waits` stays (the tab in front of the window, and what asks
/// for the person or ended while the person was away). Unlike a project's fold there are no project headings left under a folded computer, so a
/// group with no row left is dropped too.
pub fn put_away(rows: &[Row], mut sections: Vec<Section>) -> (Vec<Section>, usize) {
    let mut away = 0;
    for section in &mut sections {
        for group in &mut section.groups {
            let before = group.rows.len();
            group.rows.retain(|at| waits(&rows[*at]));
            away += before - group.rows.len();
        }
        section.groups.retain(|group| !group.rows.is_empty());
    }
    sections.retain(|section| !section.groups.is_empty());
    (sections, away)
}

/// What the one quiet line under a computer's heading says when the list has no row for it: `reached` is whether the window holds a session with
/// that computer (its tabs are known), `activity` whether the eye is on (the list is only what the agents do). A computer that was never reached
/// is not asked: the heading says why in its own sign.
pub fn quiet_line(reached: bool, activity: bool) -> &'static str {
    match (reached, activity) {
        (false, _) => "Not connected",
        (true, true) => "No agent is running here",
        (true, false) => "No tabs open",
    }
}

/// How pressing a row is, from the one order of agents (`activity::rank`, the one `Look::urgency` reads for a look): what its leading pane says, and a
/// program that ended in a tab with no agent and has not been looked at is a finish that nobody has looked at (`Idle::Ended`, the quiet dot that an
/// agent's own end has too).
fn urgency(row: &Row) -> u8 {
    stand(row).rank()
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

// The two-finger swipe that shows and hides the list, read from the scroll events (`sidebar_swipe`, build118 t4).
pub mod swipe;
// What is on show while the list hides itself: the drawer's one rule (`tabs_hide`, build124 t3).
pub mod hide;
// The window's top buttons that show only under the pointer while the list is away: the pill's one rule and its glide (`chrome_when_list_away`, design40).
pub mod reveal;
#[cfg(test)]
mod reveal_tests;
// The fill of the tab in front as one plate that glides to the row picked, and goes with its row when only the layout moved it (`build289_vertical_list_glide`).
pub mod plate;
#[cfg(test)]
mod plate_tests;
#[cfg(test)]
mod hostile_tests;
// What a tab with no agent in it has going on, for the list of what goes on (`activity_idle`, `build117` t1).
#[cfg(test)]
mod idle_tests;
// The lines of what each busy pane of a tab is doing (`activity_each_process`, `build117` t2).
#[cfg(test)]
mod each_tests;
#[cfg(test)]
mod hide_tests;
// The list of what goes on with what needs the person first (`eye_group`, `build129` t4).
#[cfg(test)]
mod need_tests;
// A project's heading folds (`build130_tab_list_one_list`, group 5): what the fold leaves.
#[cfg(test)]
mod fold_tests;
// The helpers of a Manager nested under its row, and the fold of them (`sidebar_nest`, `design38_helpers_fold`).
#[cfg(test)]
mod nest_tests;
// The rows of a computer that is not in front, and the fold of a whole computer (`build131_tab_list_computers_and_eye`, b754).
#[cfg(test)]
mod far_tests;
// The row in front over the list's ground in each of the sixteen schemes (`build131_tab_list_computers_and_eye`, t4).
#[cfg(test)]
mod steps_tests;
// What the heading of this Mac says when the person named it (`this_mac_name`, `build132_rex_small_parity` t2, b649).
#[cfg(test)]
mod this_mac_tests;
// Which edge the list stands at: the room it takes there, where a point is from that edge, and where Sessions is (`tabs_side`, `build187`, b673).
#[cfg(test)]
mod side_tests;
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
            limit: false,
            agents,
            held: None,
            unread: false,
            machine: machine.map(str::to_string),
            project: project.map(PathBuf::from),
            front: false,
            facts: Default::default(),
            pinned: false,
            started_by: None,
            parent: None,
            panes: 0,
            idle: Idle::Nothing,
            each: Vec::new(),
            colour: true,
            model: None,
        }
    }

    /// Mended to the new fact (`build201_tabs_calm` t1): the count is the PANES of the tab, a shell at its prompt among them, as the strip's cards are. The
    /// numbers are the same; what they count is not.
    #[test]
    fn a_mark_is_a_pile_from_two_panes() {
        let with = |panes| Row { panes, ..row(1, None, None, Look::Idle, 0) };
        assert!(!is_stacked(&with(0)));
        assert!(!is_stacked(&with(1)));
        assert!(is_stacked(&with(2)));
        assert!(is_stacked(&with(9)));
    }

    #[test]
    fn a_pile_has_one_card_behind_its_tile_for_two_panes_and_two_for_more() {
        let drawn: Vec<usize> = [0, 1, 2, 3, 4, 9].iter().map(|&panes| cards_behind(panes)).collect();
        assert_eq!(drawn, [0, 0, 1, 2, 2, 2]);
        // The same fact as `is_stacked`: a card behind the tile exactly where the mark is a pile.
        for panes in 0..12 {
            let row = Row { panes, ..row(1, None, None, Look::Idle, 0) };
            assert_eq!(is_stacked(&row), cards_behind(panes) > 0, "{panes} panes");
        }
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
        assert_eq!(got[0].name, this_mac());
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
    fn the_column_is_there_at_every_width_with_the_tabs_in_it_and_never_without_them() {
        // No panel takes part in what the column is: a window of 900 points has it, with the files open or not, as one of 1280 has.
        for window in [480.0, 760.0, 900.0, 959.0, 960.0, 1280.0, 2560.0] {
            let column = width(window, true, None);
            assert!(column >= LEAST.min(window * 0.5) && column <= MOST, "{window}: {column}");
            assert!(column <= (window * 0.5).max(LEAST), "{window}: {column} is more than half of it");
            assert_eq!(width(window, false, None), 0.0, "{window}: tabs along the top have no column");
            assert_eq!(width(window, false, Some(300.0)), 0.0);
        }
        assert_eq!((width(900.0, true, None), width(1280.0, true, None)), (WIDTH, WIDTH));
        // What its edge was taken to is kept in the bounds and by half of the window.
        assert_eq!(width(1280.0, true, Some(300.0)), 300.0);
        assert_eq!(width(1280.0, true, Some(900.0)), MOST);
        assert_eq!(width(1280.0, true, Some(10.0)), LEAST);
        assert_eq!(width(500.0, true, Some(380.0)), 250.0);
        assert_eq!(width(480.0, true, Some(380.0)), 240.0, "in the narrowest window it is drawn in, the pane is as wide as the column");
        assert_eq!(width(700.0, true, Some(380.0)), 350.0);
    }

    /// The numbers, written out: a window of 300 points gave the column 200 and the pane 100 (a name broken letter by letter), one of
    /// 200 gave the pane nothing. From 480 the column is drawn and the pane has as much as the column; under it the tabs go along the top.
    #[test]
    fn a_window_under_480_points_has_no_column_and_one_of_480_has_it() {
        assert_eq!(WINDOW_LEAST, 480.0);
        assert_eq!(width(480.0, true, None), 240.0);
        for narrow in [479.0, 440.0, 400.0, 300.0, 200.0, 0.0] {
            assert_eq!(width(narrow, true, None), 0.0, "{narrow}");
            assert_eq!(width(narrow, true, Some(380.0)), 0.0, "{narrow}: what was dragged to is kept, not drawn");
        }
        // The pane beside the column has the column's own width at the least, and the real window (560) leaves more.
        assert!(480.0 - width(480.0, true, None) >= WIDTH);
        assert!(560.0 - width(560.0, true, None) >= 320.0, "the real least window keeps the panes' least (PANES_LEAST)");
        // With the tabs along the top there is no column at any width, as before.
        assert_eq!(width(900.0, false, None), 0.0);
    }

    #[test]
    fn rows_are_inset_by_eight_points_and_round_like_a_control() {
        assert_eq!((INSET, ROW_RADIUS), (8.0, crate::design::R_CONTROL));
        // A corner is round, not a capsule: it is less than half of the least a row is tall (a title alone, compact).
        assert!(ROW_RADIUS * 2.0 < crate::config::Density::Compact.row_height(crate::scale::Row::Tab));
    }

    #[test]
    fn the_row_in_front_is_one_flat_step_over_the_list_that_keeps_its_words_readable_in_every_scheme() {
        use crate::design::{self, Tone, fill};
        use crate::theme::contrast;
        for scheme in crate::theme::schemes::all() {
            let theme = Theme::from_scheme(scheme);
            let id = scheme.id;
            // `build130_tab_list_one_list`: the row in front is the one flat `SELECTED_STEP` of the ground (no gradient, no shadow), the row pointed at the
            // `HOVER_STEP`, and a row is lit by nothing else.
            let lit = design::selected(&theme, Tone::Ground);
            assert!(contrast(theme.text, lit) >= 4.5, "{id}: the title on the row in front is {}", contrast(theme.text, lit));
            assert!(contrast(theme.text_dim, lit) >= 3.0, "{id}: the second line is {}", contrast(theme.text_dim, lit));
            // It stands off the list by its tone alone, and further than the row that is only pointed at.
            let ground = fill(&theme, Tone::Ground);
            let apart = contrast(lit, ground);
            assert!(apart > contrast(design::hover(&theme, Tone::Ground), ground), "{id}: the row in front is {apart} from the list, no further than one pointed at");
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

    #[test]
    fn the_group_earlier_is_one_row_closed_and_adds_six_more_when_it_is_open() {
        // Closed: the word and nothing else, however many sessions there are.
        assert_eq!(earlier_rows(false, false, 1, 0), vec![EarlierRow::Head]);
        assert_eq!(earlier_rows(false, false, 40, 0), vec![EarlierRow::Head]);
        // Open with more sessions than it lists: the word, the five newest and `All sessions`, which is six rows more than the word alone.
        let open = earlier_rows(true, false, 40, 0);
        assert_eq!(open.len(), earlier_rows(false, false, 40, 0).len() + 6);
        assert_eq!(open[0], EarlierRow::Head);
        assert_eq!(&open[1..6], &[0, 1, 2, 3, 4].map(EarlierRow::Session));
        assert_eq!(open[6], EarlierRow::All);
    }

    #[test]
    fn a_project_with_few_sessions_lists_them_all_and_one_with_none_has_no_group() {
        assert_eq!(earlier_rows(true, false, 2, 0), vec![EarlierRow::Head, EarlierRow::Session(0), EarlierRow::Session(1), EarlierRow::All]);
        assert_eq!(earlier_rows(true, false, EARLIER_SESSIONS, 0).len(), 2 + EARLIER_SESSIONS);
        for (open, panel) in [(false, false), (true, false), (false, true), (true, true)] {
            assert!(earlier_rows(open, panel, 0, 0).is_empty(), "no session and none archived, no group (open {open}, panel {panel})");
        }
    }

    /// `build201_tabs_calm` t4 (A670): the sessions that were put away have a row, the last of the open group, and only while there are some.
    #[test]
    fn archived_sessions_are_the_last_row_of_the_open_group_and_only_while_there_are_some() {
        assert_eq!(earlier_rows(false, false, 3, 2), vec![EarlierRow::Head], "closed, the group is the word whatever it holds");
        let open = earlier_rows(true, false, 3, 2);
        assert_eq!(open.last(), Some(&EarlierRow::Archived), "{open:?}");
        assert_eq!(open[open.len() - 2], EarlierRow::All, "`All sessions` stands above it");
        assert_eq!(open.len(), earlier_rows(true, false, 3, 0).len() + 1, "one row more, no more");
        assert!(!earlier_rows(true, false, 3, 0).contains(&EarlierRow::Archived), "none archived, no row");
    }

    #[test]
    fn a_project_whose_sessions_are_all_archived_has_the_group_for_the_row_that_leads_to_them() {
        assert_eq!(earlier_rows(false, false, 0, 4), vec![EarlierRow::Head]);
        assert_eq!(earlier_rows(true, false, 0, 4), vec![EarlierRow::Head, EarlierRow::All, EarlierRow::Archived]);
    }

    /// `design26_sessions_door` s1 (A668, A682): with the Sessions panel open the open group is its door and not a copy of it: the word, `All sessions` and, where some are
    /// archived, `Archived (N)`, and no session, so that the five that the panel lists first are not drawn a second time beside it. Closed it is the word whatever the panel does.
    #[test]
    fn with_the_panel_open_the_open_group_lists_no_session_and_keeps_its_two_doors() {
        assert_eq!(earlier_rows(true, true, 40, 0), vec![EarlierRow::Head, EarlierRow::All]);
        assert_eq!(earlier_rows(true, true, 3, 2), vec![EarlierRow::Head, EarlierRow::All, EarlierRow::Archived]);
        assert_eq!(earlier_rows(true, true, 0, 4), earlier_rows(true, false, 0, 4), "all archived: the same rows with or without the panel");
        assert_eq!(earlier_rows(false, true, 40, 2), vec![EarlierRow::Head], "closed is the word, whatever the panel does");
        for sessions in [1, 2, EARLIER_SESSIONS, 40] {
            assert!(!earlier_rows(true, true, sessions, 0).iter().any(|row| matches!(row, EarlierRow::Session(_))), "{sessions} sessions, none drawn twice");
        }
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
