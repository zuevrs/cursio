//! The sidebar of vertical tabs, with no window in it: what a row says, which rows are listed, and under which
//! headings and in what order. The window draws it (`workspace/sidebar.rs`).

use crate::config::{ListSort, TabsSide};
use crate::fold::{order_key, OrderKey};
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
pub const PINNED: &str = tr_const!("Pinned");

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

/// A window under this many points is small: three columns at rest. Its list is at most a third of it (`most_of`), so that the panes keep the rest:
/// a column of 240 left a window of 586 points (a 140 percent window of 820) 41 percent for the list and a head too short for the name of the agent.
/// From here a third is the column at rest, so the rule joins the one for a wide window without a step.
pub const SMALL_WINDOW: f32 = 3.0 * WIDTH;

/// The most of a window `window_width` points wide that the column may take: half of it, and in a small window (`SMALL_WINDOW`) a third, never under
/// the column's own least (`LEAST`: its head and its foot are made for that much, and the windows the app opens from 560 up are the ones this holds for).
fn most_of(window_width: f32) -> f32 {
    if window_width < SMALL_WINDOW {
        (window_width / 3.0).max(LEAST)
    } else {
        window_width * 0.5
    }
}

/// How wide the column is in a window this wide, with the tabs in it (`vertical`) or not, and `chosen` the width its edge was
/// taken to (`None`: it never was): nothing along the top (nor in a window under `WINDOW_LEAST`), else what was chosen, in its
/// bounds, and never more than the window leaves it (`most_of`: half of the window, a third of a small one). The column is there at
/// every width from that and whatever panel is open: a window too narrow for the panes beside it takes the room of the panel at the
/// right first (`fit_docks`), which says so when it is asked for, and never the room of the tabs.
pub fn width(window_width: f32, vertical: bool, chosen: Option<f32>) -> f32 {
    if !vertical || window_width < WINDOW_LEAST {
        return 0.0;
    }
    clamp_width(chosen.unwrap_or(WIDTH)).min(most_of(window_width))
}

/// How much of the column is left clear on each side of a row: 10 points (Rex's own list leaves the same). A tab, a machine and the
/// picture of a tab that was just closed are all made of it, so that they stay one shape.
pub const INSET: f32 = 10.0;

/// Whether the bar over the panes names the tab in front, because the sidebar does not: it is away, or its list leaves that tab out (the eye shows only what is going on).
/// With the tabs along the top it is never asked: the strip has the tabs. `drawn` is whether the sidebar is on screen, and `front_listed` whether its list has the tab in front.
/// The same at either edge (`tabs_side`, build187). Where the Sessions button stands is not this model's any more: it is `chrome_buttons::plan`'s (`build297_sessions_in_the_list`).
pub fn front_in_bar(vertical: bool, drawn: bool, front_listed: bool) -> bool {
    match (vertical, drawn) {
        (false, _) => false,
        (true, true) => !front_listed,
        (true, false) => true,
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

/// Where the past sessions of the project in front stand among the groups of the list (his A1089a): at the end of the group of THAT project's
/// tabs, as the place of its section and of the group in it. The pinned group and a section of the person's own hold tabs of any project, and the group of the tabs that are in none is no
/// project's, so none of them is the place; a project with no tab in the list (all of them pinned, or in a section) has no group, and its past sessions stand after the last group of
/// the computer, where the list ends (`None`).
pub fn past_place(sections: &[Section], root: &std::path::Path) -> Option<(usize, usize)> {
    sections.iter().enumerate().find_map(|(at, section)| {
        section.groups.iter().position(|group| !group.pinned && group.section.is_none() && group.project.as_deref() == Some(root)).map(|group| (at, group))
    })
}

/// How long an agent has been as it is, as the eye's row says it at the end of its second line: a minute at a time and no finer, so that a row that nothing
/// redraws is never wrong (`<1m`, then `elapsed::span`: `5m`, `2h`).
pub fn age(held: u64) -> String {
    if held < 60 { tr!("<1m").to_string() } else { crate::elapsed::span(held) }
}

/// Whether the list has the row: all rows are listed, except that with `activity` only what is going on is.
pub fn is_listed(row: &Row, activity: bool) -> bool {
    !activity || is_active(row)
}

/// What a row carries for the sorts of the list (`ListSort`) and for its sections besides its title: how long nothing happened in the tab, when the tab was first seen and the section of
/// the person's own that it is in. The window fills it for its own rows; a row of another computer keeps when its tab was opened and its section, but not how long it was quiet (`as_far`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Kept {
    /// For how long nothing happened in the tab, in seconds: 0 while an agent works in it, how long the look of its agent has held where it has one, else how long its panes have
    /// printed nothing. None where the window cannot tell.
    pub updated: Option<u64>,
    /// When the tab was first seen, as Unix seconds. None for a tab that has not been noted yet.
    pub opened: Option<u64>,
    /// The section that the person put the tab in (`list_memory`), by its name; a pinned tab stays in the pinned group whatever it says.
    pub section: Option<String>,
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
    /// One mark for each of those panes, in the order of the tab: what the fan of the row draws (`fan`). Empty for a row that was made with no panes to tell of (a tab of another
    /// window's list keeps them, since its row is this one told again).
    pub marks: Vec<PaneMark>,
    /// How many panes of the tab besides the one that speaks for it are at work or ask for the person (`is_going`): the `+2` that the second line ends with (`others_words`).
    pub others: usize,
    /// What a tab with no agent in it has going on, as far as the list of what goes on is told (`activity_idle`, `build117` t1). The window
    /// fills it only while that switch is on and the eye is; with either off every row says `Nothing` and the list is what it always was.
    pub idle: Idle,
    /// The busy panes of the tab, one for each, for the list of what goes on while `activity_each_process` is on (`build117` t2): the window
    /// fills it only then and only for a tab with more than one pane busy, and `each_of` is what a row lists.
    pub each: Vec<Each>,
    /// Whether the tile of the row shows its colour (`tab_icon_colour`, `build117` t3; `mark::colour_shows`): the window answers it for the pane that
    /// speaks for the tab, which is the pane with the keyboard or another.
    pub colour: bool,
    /// The colour the person gave the tab, as a number: the wash that lies over the whole row (`tab_wash`); none for a tab they gave none. The rule of `tab_icon_colour` does not take it away.
    pub wash: Option<u32>,
    /// The agent and the model of the Thread that speaks for the tab, `Claude Code, Sonnet 5.5`, for the row that another window's list draws for it
    /// (`list_rows = "with_model"`, b885). The window of the tab fills it only for the rows it tells another (`Workspace::far_tabs`) and only while that
    /// choice is on, for the list in front cannot ask a Thread that is in another window; a window's own rows are asked at the draw (`side_model_line`)
    /// and carry none.
    pub model: Option<String>,
    /// What the sorts of the list read of the tab (`Kept`).
    pub kept: Kept,
    /// Whether the tab sleeps (`workspace/tab_rest.rs`): the crescent after the name, the name set quieter and the word on the second line. None for an awake tab and for the rows of
    /// another window's list, which cannot be asked.
    pub sleep: Option<crate::mark::Sleep>,
    /// A spoken conversation stands still in a Thread of the tab that is out of sight (`workspace/tab_call.rs`): the row says so after its name, and a fold of its project keeps it listed as it keeps a tab
    /// that asks (`waits`). False for the rows of another window's list, which cannot be asked.
    pub called: bool,
}

/// One pane of a tab as the fan of its row draws it: its card, how the pane stands, and the words that say what it is. A press on the card brings that pane to the keyboard (`fan`).
#[derive(Clone, PartialEq)]
pub struct PaneMark {
    /// The pane, which a press on its card asks the window for.
    pub pane: u32,
    pub face: Face,
    pub tint: crate::widgets::Tint,
    /// How this pane stands, as the one mark of its card: the dot of its own, and never the dot of another pane of the tab.
    pub status: Option<crate::mark::Status>,
    /// What the pane is and how it is, in a line, for the tip of its card.
    pub said: String,
    /// The pane has the keyboard in its tab: its card is the one that is told from the others when the row is the tab in front.
    pub focused: bool,
    /// The pane speaks for the tab (the most pressing of them): the row's own words and dot are its, so its card keeps what the row says.
    pub lead: bool,
    /// Whether the card shows its colour, by the rule for its own pane (`tab_icon_colour`).
    pub colour: bool,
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

/// Whether a pane that looks like `look` is one of the other panes going on in its tab: it is at work, or it asks for the person. A pane that finished, one that failed and one
/// that has said nothing are not going on, and the pane that speaks for the tab is never counted among the others (`Row::others`).
pub fn is_going(look: Look) -> bool {
    matches!(look, Look::Working | Look::Waiting)
}

/// What a row's second line ends with for the other panes going on in its tab: `+2`, and nothing for none. Where the list gives each busy pane a line of its own (`each_of`) the
/// panes are said there, one by one, and the second line does not say them again.
pub fn others_words(row: &Row) -> Option<String> {
    (row.others > 0 && each_of(row).is_empty()).then(|| format!("+{}", row.others))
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
            Idle::Running(name) => Some(tr_f!("Running {name}", name = name)),
            Idle::Ended(name) => Some(tr_f!("Ended {name}", name = name)),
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
            Idle::Running(_) => Some(tr!("Running")),
            Idle::Ended(_) => Some(tr!("Ended")),
        }
    }

    /// The mark at the corner of the tile: a program that ended unseen is the quiet dot of what finished while nobody looked, the one
    /// that an agent's end has (`Status::Unseen`); one that runs says nothing there, since nobody has told what it is at.
    pub fn status(&self) -> Option<crate::mark::Status> {
        matches!(self, Idle::Ended(_)).then_some(crate::mark::Status::Unseen)
    }
}

/// Whether the tab that holds `panes` panes has a fan of cards in its row: it holds more than one pane (a tab with many tabs in it, the owner said), the very count that the strip's stack of
/// cards is made from (`build201_tabs_calm` t1). A tab of one pane is one card and nothing else of this.
pub fn is_pile(panes: usize) -> bool {
    panes >= 2
}

/// The quiet number that a stack's row says after its title (`pi \u{b7} 2`, A1572): how many panes the tab holds, whatever number of cards its pile draws (`fan::cards`). A tab of one pane
/// is no stack and says nothing. It is the one rule for the rows of this computer and of another one.
pub fn count_words(panes: usize) -> Option<String> {
    is_pile(panes).then(|| panes.to_string())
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
    /// The name of the section of the person's own that this group is: its rows are the tabs that were put in it, of any projects. None for the pinned group, a project and the tabs of no project.
    pub section: Option<String>,
}

impl Group {
    /// What tells this group from the others of its computer: whether it is the pinned one, its project, and for a section a name that no folder has (a control letter before it), so that
    /// the picture of a tab that was closed is never drawn among the tabs of no project when it was in a section. It is only ever compared, never opened as a path.
    pub fn key(&self) -> (bool, Option<PathBuf>) {
        (self.pinned, self.project.clone().or_else(|| self.section.as_ref().map(|name| PathBuf::from(format!("\u{1}{name}")))))
    }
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

/// What the heading of this Mac says (`build132_rex_small_parity` t2, b649): the name that the person gave it, as one line (no control character, none of the
/// marks that turn a line round (`wire::is_turning`), which a name from another program may carry, and no space at either end) cut at `THIS_MAC_NAME_MOST`
/// letters by whole clusters; `This Mac` when they gave none, only blanks, or a first cluster too long to keep. Only the start of the text is read (four times
/// what is shown), because the list asks each time it is drawn: a name of 20 MB costs a frame what a short one does.
pub fn this_mac_label(named: &str) -> String {
    let line: String = crate::graphemes::head(named, 4 * THIS_MAC_NAME_MOST).chars().filter(|letter| !letter.is_control()).collect();
    let line = crate::wire::without_turning(&line);
    let cut = crate::graphemes::head(line.trim(), THIS_MAC_NAME_MOST).trim_end();
    if cut.is_empty() { this_mac().to_string() } else { cut.to_string() }
}

/// The rows in the order they are listed: this Mac first, then each of the machines in `others` that has a row, in
/// that order (a machine that is not among them comes after, as it was met); under each, the tabs of a project
/// together, the projects in the order of their first tab and the tabs that are in none last; the tabs of one group in
/// the order of the tabs. With `activity` only the rows of what is going on are listed.
pub fn sections(rows: &[Row], activity: bool, others: &[String]) -> Vec<Section> {
    sections_in(None, rows, activity, others)
}

/// `sections` for a list that has a scope, the strip's (`workspace/strip_scope.rs`, `build_vertical_list_project_chip`): with one, only the tabs of that project are listed, and the
/// pinned ones and the one in front, as the strip keeps them (`tabs::out_of_scope` is the one rule that both read). What is left is the group of one project, which has no
/// heading by the rule that a list of one group has none; a list that also keeps pinned tabs has two groups, and they keep their headings to be told apart. The rows of
/// another computer are not the scope's, as its folders are not: they are left as they were. Without a scope this is `sections`.
pub fn sections_in(scope: Option<&std::path::Path>, rows: &[Row], activity: bool, others: &[String]) -> Vec<Section> {
    sections_named(scope, rows, activity, others, &crate::projects::name_of)
}

/// `sections_in` with the heading of a project given by `name`: what the project is called where it is drawn (`Config::project_label`), where `sections_in` says the name of its folder.
pub fn sections_named(scope: Option<&std::path::Path>, rows: &[Row], activity: bool, others: &[String], name: &dyn Fn(&std::path::Path) -> String) -> Vec<Section> {
    let left_out = |row: &Row| row.machine.is_none() && crate::tabs::out_of_scope(scope, row.project.as_deref(), row.pinned, row.front);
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
        let mut places: std::collections::HashMap<(bool, Option<&std::path::Path>, Option<&str>), usize> = std::collections::HashMap::new();
        for (at, row) in rows.iter().enumerate() {
            if row.machine != machine || !is_listed(row, activity) || left_out(row) {
                continue;
            }
            // A tab that the person put in a section stands with the others of that section, of whatever project; a pinned tab stays pinned.
            let section = row.kept.section.as_deref().filter(|_| !row.pinned);
            let key = (row.pinned, if row.pinned || section.is_some() { None } else { row.project.as_deref() }, section);
            match places.get(&key) {
                Some(&place) => groups[place].rows.push(at),
                None => {
                    places.insert(key, groups.len());
                    groups.push(Group {
                        project: if row.pinned || section.is_some() { None } else { row.project.clone() },
                        name: match (row.pinned, section, row.project.as_deref()) {
                            (true, _, _) => tr!(PINNED).to_string(),
                            (false, Some(section), _) => section.to_string(),
                            (false, None, project) => project.map_or_else(|| tr!(OTHER).to_string(), name),
                        },
                        rows: vec![at],
                        headed: true,
                        pinned: row.pinned,
                        folded: false,
                        hidden: 0,
                        nest: Vec::new(),
                        section: section.map(str::to_string),
                    });
                }
            }
        }
        if groups.is_empty() {
            continue;
        }
        // The pinned tabs are the first of them, then the sections of the person (in the order that `in_section_order` gives them), then the projects; what is in no project is the last.
        groups.sort_by_key(|group| (!group.pinned, if group.section.is_some() { 0_u8 } else if group.project.is_some() { 1 } else { 2 }));
        // One group needs no name, except a section's: that a tab is in a section is news.
        if groups.len() == 1 && !groups[0].pinned && groups[0].section.is_none() {
            groups[0].headed = false;
        }
        sections.push(Section { name: machine_name(machine.as_deref()), machine, groups });
    }
    sections
}

/// The heading of a project that another heading of its computer is called as well says where the project is, after its name (`cursio · cursio-dev` and `cursio · Projects`: `projects::tell_apart`), so
/// that two headings are never the same words. The pinned tabs, the sections of the person and the tabs of no project have names of their own and are left, as is every heading that no other has the name
/// of. `home` is what a folder that is under it says as `~`.
pub fn told_apart(sections: &mut [Section], home: Option<&std::path::Path>) {
    for section in sections {
        let told = crate::projects::told_by(&section.groups, home, |group| Some(crate::projects::Named { label: &group.name, root: group.project.as_deref()?, computer: None }));
        for (group, place) in section.groups.iter_mut().zip(told) {
            if let Some(place) = place {
                group.name = crate::projects::with_place(&group.name, Some(&place));
            }
        }
    }
}

/// The list with what needs the person first (`eye_group = "needs_you"`, `build129` t4, b677): the same machines, projects and rows as `sections`
/// made, with the rows of each group in the one order of agents (`activity::rank`, which `Look::urgency` says for a look: what asks, what failed,
/// what finished unseen, what works, the rest) and the tabs of one state in the order they had. A project whose most pressing row is more pressing
/// than another's stands before it, the pinned group stays first and a machine keeps its place: nothing is added, dropped or renamed. Only the tests ask for it: the window asks
/// `by_need_ranked`, with the ranks that it holds.
#[cfg(test)]
pub fn by_need(rows: &[Row], sections: Vec<Section>) -> Vec<Section> {
    by_need_ranked(rows, sections, urgency)
}

/// The same with the rank of each row given by `rank` where `by_need` reads what the row says now: a list that holds still under the pointer (`workspace::hold_still`, b2855)
/// ranks its rows by what they said when the pointer came, and the rest of the order is as it always is.
pub fn by_need_ranked(rows: &[Row], mut sections: Vec<Section>, rank: impl Fn(&Row) -> u8) -> Vec<Section> {
    for section in &mut sections {
        // `sort_by_key` is stable: what stands alike keeps the order the tabs have, and projects that are alike the order of their first tab.
        for group in &mut section.groups {
            group.rows.sort_by_key(|at| rank(&rows[*at]));
        }
        // The sections of the person stand after the pinned group in the order that they were put in, as they do in every order (`in_section_order`); the rest go by their most pressing row.
        section.groups.sort_by_key(|group| (!group.pinned, group.section.is_none(), if group.section.is_some() { 0 } else { group.rows.first().map_or(u8::MAX, |at| rank(&rows[*at])) }));
    }
    sections
}

/// Where each row stands under the sort the person chose (`list_sort`), from 0: the places of all the rows in the order the sort puts them, where a row that the sort cannot tell from another
/// keeps the place that the tabs give it. `updated` puts what changed last first, a minute being one step so that a row that nothing redraws is never out of its place; `created` puts the
/// tab that was opened last first (a tab that was never noted comes after all that were); `title` goes by the names as a dictionary has them, whatever the case (`fold::order_key`). With `tabs` the rows stand where the tabs do.
/// What the sort has no word for (`updated` or `created` of a row that says none) comes last.
pub fn places_by(rows: &[Row], sort: ListSort) -> Vec<u32> {
    use std::cmp::Reverse;
    let mut order: Vec<usize> = (0..rows.len()).collect();
    match sort {
        ListSort::Tabs => {}
        ListSort::Updated => order.sort_by_key(|at| (rows[*at].kept.updated.map_or((1_u8, 0_u64), |seconds| (0, seconds / 60)), *at)),
        ListSort::Created => order.sort_by_key(|at| (rows[*at].kept.opened.map_or((1_u8, Reverse(0_u64)), |when| (0, Reverse(when))), Reverse(rows[*at].tab))),
        ListSort::Title => order.sort_by_cached_key(|at| (order_key(&rows[*at].title), *at)),
    }
    let mut places = vec![0; rows.len()];
    for (place, at) in order.into_iter().enumerate() {
        places[at] = place as u32;
    }
    places
}

/// The place of a row as the rank that a held list keeps (`workspace::hold_still` holds a `u8`): a place past 255 is the last rank, and rows that share it keep the order of the tabs.
pub fn place_rank(place: u32) -> u8 {
    u8::try_from(place).unwrap_or(u8::MAX)
}

/// The list put in the order of the sort (`list_sort`): inside each group the rows by `rank` (a row's rank is its place from `places_by`, or the place that it had when the pointer came onto
/// the list, `workspace::hold_still`), and the groups by the best of their rows, the pinned group first and what is in no project last, as they always are. With `title` the projects stand by
/// their names. The rows of every computer are put in order the same way, each computer by the places of its own rows (the window asks for the one in front in `sections_counted_with` and for
/// each of the others in `far_of`); `tabs` changes nothing.
pub fn sorted(mut sections: Vec<Section>, sort: ListSort, rank: impl Fn(usize) -> u32) -> Vec<Section> {
    if sort == ListSort::Tabs {
        return sections;
    }
    for section in &mut sections {
        for group in &mut section.groups {
            // `sort_by_key` is stable: rows of one rank keep the order the tabs have.
            group.rows.sort_by_key(|at| rank(*at));
        }
        // The pinned group is the first and the sections of the person come next in the order that they were put in (`in_section_order`); then the projects, and what is in no project is the last.
        let kind = |group: &Group| if group.section.is_some() { 0_u8 } else if group.project.is_some() { 1 } else { 2 };
        if sort == ListSort::Title {
            section.groups.sort_by_cached_key(|group| (!group.pinned, kind(group), if group.section.is_some() { OrderKey::default() } else { order_key(&group.name) }));
        } else {
            section.groups.sort_by_key(|group| (!group.pinned, kind(group), if group.section.is_some() { 0 } else { group.rows.first().map_or(u32::MAX, |at| rank(*at)) }));
        }
    }
    sections
}

/// The sections with the projects of this computer in the order that `rank` gives them (`project_order`): the smallest rank first, and projects that rank alike in the order they came in (the order of their first tab, or of
/// the hand that dragged a heading). The pinned group stays first and what is in no project stays last, and the projects of another computer are left as they were: a rank is made of this computer's folders. Nothing is
/// added, dropped or renamed. The window asks it with the ranks that it holds (`Workspace::order_projects`), held still under the pointer as `by_need_ranked` holds the rows.
pub fn project_order(mut sections: Vec<Section>, rank: impl Fn(&std::path::Path) -> u8) -> Vec<Section> {
    for section in sections.iter_mut().filter(|section| section.machine.is_none()) {
        // `sort_by_key` is stable: what ranks alike keeps the order it had.
        section.groups.sort_by_key(|group| match (group.pinned, group.project.as_deref()) {
            (true, _) => (0, 0),
            (false, Some(project)) => (1, rank(project)),
            (false, None) => (2, 0),
        });
    }
    sections
}

/// Whether a row is what a fold leaves in the list: the tab in front, and a tab that waits for the person (an agent that asks, that failed, or that ended
/// while the person was away: what `activity::Stand::wants_a_look` says, or a conversation that stands still in its Thread, which the person has to come back to). A fold puts away what is quiet and
/// never what is asking.
pub fn waits(row: &Row) -> bool {
    row.front || row.called || stand(row).wants_a_look()
}

/// How a row stands for the purpose of order: what its leading pane says, and a program that ended in a tab with no agent and has not been looked at is a
/// finish that nobody has looked at (`Idle::Ended`, the quiet dot that an agent's own end has too).
fn stand(row: &Row) -> crate::activity::Stand {
    crate::activity::Stand::of(row.look.state(), row.look == Look::Done || matches!(row.idle, Idle::Ended(_)))
}

/// The groups of this computer put in the order of the sections of the person (`list_memory`): the pinned group first, then each section in the order of `names`, then the projects and the
/// rest as `sections_in` made them. With `show_empty` a section that no tab is in has its group too, as a place to let a tab go on and a heading to rename or take away; the list of what goes on
/// has none, as it lists what goes on. A list of several groups names each of them. Without names the sections are as they were made.
pub fn in_section_order(mut sections: Vec<Section>, names: &[String], show_empty: bool) -> Vec<Section> {
    if names.is_empty() {
        return sections;
    }
    let Some(own) = sections.iter_mut().find(|section| section.machine.is_none()) else { return sections };
    let (mut pinned, mut sectioned, mut rest) = (Vec::new(), Vec::new(), Vec::new());
    for group in std::mem::take(&mut own.groups) {
        if group.pinned {
            pinned.push(group);
        } else if group.section.is_some() {
            sectioned.push(group);
        } else {
            rest.push(group);
        }
    }
    let mut ordered = Vec::new();
    for name in names {
        match sectioned.iter().position(|group| group.section.as_deref() == Some(name.as_str())) {
            Some(at) => ordered.push(sectioned.remove(at)),
            None if show_empty => ordered.push(Group {
                project: None,
                name: name.clone(),
                rows: Vec::new(),
                headed: true,
                pinned: false,
                folded: false,
                hidden: 0,
                nest: Vec::new(),
                section: Some(name.clone()),
            }),
            None => {}
        }
    }
    // A mark of a name that is not listed (it was taken away a moment ago) stands after the sections that are.
    ordered.extend(sectioned);
    own.groups = pinned.into_iter().chain(ordered).chain(rest).collect();
    if own.groups.len() > 1 {
        for group in &mut own.groups {
            group.headed = true;
        }
    }
    sections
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
/// busy panes are the one computer's window's own, so the row stands as one. When the tab was opened and the section it is in do not go stale, so they stay as they were told: the list
/// in front sorts and groups the row by them as it does its own (`sorted`, `sections`); a row with no time of its own for `updated` comes after those that have one, in the order of the tabs.
pub fn as_far(mut row: Row) -> Row {
    row.front = false;
    row.held = None;
    row.facts = Default::default();
    row.each = Vec::new();
    row.kept.updated = None;
    row.called = false;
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
        (false, _) => tr!("Not connected"),
        (true, true) => tr!("No agent is running here"),
        (true, false) => tr!("No tabs open"),
    }
}

/// How pressing a row is, from the one order of agents (`activity::rank`, the one `Look::urgency` reads for a look): what its leading pane says, and a
/// program that ended in a tab with no agent and has not been looked at is a finish that nobody has looked at (`Idle::Ended`, the quiet dot that an
/// agent's own end has too).
pub fn urgency(row: &Row) -> u8 {
    stand(row).rank()
}

/// Where the row at place `at` stands in the list: the group it is in (whether the pinned one, and the project) and the
/// tab of the row above it in that group, none when it is the first. A tab that was closed a moment ago is drawn there.
pub fn anchor_of(rows: &[Row], sections: &[Section], at: usize) -> Option<(bool, Option<PathBuf>, Option<u64>)> {
    sections.iter().flat_map(|section| &section.groups).find_map(|group| {
        let found = group.rows.iter().position(|row| rows[*row].place == at)?;
        let above = found.checked_sub(1).map(|above| rows[group.rows[above]].tab);
        let (pinned, project) = group.key();
        Some((pinned, project, above))
    })
}

// The two-finger swipe that shows and hides the list, read from the scroll events (`sidebar_swipe`, build118 t4).
pub mod swipe;
// What a scroll over the list walks, when `tabs_wheel` is on: the tabs a stretch of a wheel or of a trackpad's travel comes to (b1850, B3).
pub mod wheel;
// What is on show while the list hides itself: the drawer's one rule (`tabs_hide`, build124 t3).
pub mod hide;
// The window's top buttons that show only under the pointer while the list is away: the pill's one rule and its glide (`chrome`, design40).
pub mod reveal;
// One key shows what hides at the top for a few seconds: the clock of the span, and what the two rules above are asked.
pub mod glance;
#[cfg(test)]
mod reveal_tests;
// The numbers of Rex's window for the list's zone: one curve and time for the list, the swipe, the top buttons' glide (his A1044a-b, rule 18).
#[cfg(test)]
mod zone_rex_tests;
// The fill of the tab in front as one plate that glides to the row picked, and goes with its row when only the layout moved it (`build289_vertical_list_glide`).
pub mod plate;
#[cfg(test)]
mod plate_tests;
#[cfg(test)]
mod hostile_tests;
// What a tab with no agent in it has going on, for the list of what goes on (`activity_idle`, `build117` t1).
#[cfg(test)]
mod idle_tests;
// How long an agent has been as it is, said in the language of the window.
#[cfg(test)]
mod age_tests;
// The lines of what each busy pane of a tab is doing (`activity_each_process`, `build117` t2).
#[cfg(test)]
mod each_tests;
// The `+2` that the second line ends with for the other panes going on in the tab.
#[cfg(test)]
mod others_tests;
#[cfg(test)]
mod hide_tests;
// The reach of a drawer: the strip of the horizontal tabs has its own band, margin and no wait (`strip_hide.rs`), the list keeps its edge, none and 400 ms.
#[cfg(test)]
mod hide_reach_tests;
// The pin that holds a drawer out (his A1212c): what the pointer, Escape and a press in a pane cannot end.
#[cfg(test)]
mod hide_pin_tests;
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
// The list that has the strip's scope: the tabs of one project, the pinned ones and the front one kept (`build_vertical_list_project_chip`, his A983a).
#[cfg(test)]
mod scope_tests;
#[cfg(test)]
mod hold_tests;
// The list put in the order of the person's choice (`list_sort`): what each sort reads and how the groups follow it.
#[cfg(test)]
mod sort_tests;
// The sections of the person's own in the list (`list_memory`): which tabs a section holds and where its group stands.
#[cfg(test)]
mod section_tests;
// The parts of a tab's row glide when the row changes its form: its height, the line under its name and the lines of its busy panes (b3336).
pub mod morph;
#[cfg(test)]
mod morph_tests;
#[cfg(test)]
mod wheel_tests;
// The clock of a glance, and what the drawer and the pill do with one.
#[cfg(test)]
mod glance_tests;
// The order of the projects (`project_order`): a rank for each, and what ranks alike keeps the order it had.
#[cfg(test)]
mod order_tests;
#[cfg(test)]
mod text_folding_tests;
// A helper that only finished does not take its working Manager out of its place in the list by need.
#[cfg(test)]
mod nest_done_helper_tests;
// A heading of a project that another heading is called as well says where its project is (`told_apart`).
#[cfg(test)]
mod told_apart_tests;
// The marks of a tab as a fan: one card for each pane, overlapping at rest and spread under the pointer or the keyboard.
pub mod fan;
#[cfg(test)]
mod fan_tests;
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
            marks: Vec::new(),
            others: 0,
            idle: Idle::Nothing,
            each: Vec::new(),
            colour: true,
            wash: None,
            model: None,
            kept: Default::default(),
            sleep: None,
            called: false,
        }
    }

    /// Mended to the new fact (`build201_tabs_calm` t1): the count is the PANES of the tab, a shell at its prompt among them, as the strip's cards are. The
    /// numbers are the same; what they count is not.
    #[test]
    fn a_mark_is_a_pile_from_two_panes() {
        assert!(!is_pile(0));
        assert!(!is_pile(1));
        assert!(is_pile(2));
        assert!(is_pile(9));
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
        // What its edge was taken to is kept in the bounds and by half of the window, and in a small window by a third of it. Mended to the new fact (the list is at
        // most a third of a small window, `most_of`): 500 and 480 were held to half of the window (250 and 240) and 700 to 350; a third there is under the column's least
        // for the first two, which is the least, and the third of 700 for the last.
        assert_eq!(width(1280.0, true, Some(300.0)), 300.0);
        assert_eq!(width(1280.0, true, Some(900.0)), MOST);
        assert_eq!(width(1280.0, true, Some(10.0)), LEAST);
        assert_eq!(width(500.0, true, Some(380.0)), LEAST);
        assert_eq!(width(480.0, true, Some(380.0)), LEAST, "in the narrowest window it is drawn in, the pane has more than twice the column");
        assert_eq!(width(700.0, true, Some(380.0)), 700.0 / 3.0);
    }

    /// The numbers, written out: a window of 300 points gave the column 200 and the pane 100 (a name broken letter by letter), one of
    /// 200 gave the pane nothing. From 480 the column is drawn and the pane has as much as the column; under it the tabs go along the top.
    #[test]
    fn a_window_under_480_points_has_no_column_and_one_of_480_has_it() {
        assert_eq!(WINDOW_LEAST, 480.0);
        // Mended to the new fact (the list is at most a third of a small window, `most_of`): the narrowest window is small, and a third of it is under the least.
        assert_eq!(width(480.0, true, None), LEAST);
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
    fn the_row_in_front_is_one_flat_step_over_the_list_that_keeps_its_words_readable_in_every_scheme() {
        use crate::design::{self, Tone, fill};
        use crate::theme::contrast;
        for scheme in crate::theme::schemes::all() {
            let theme = Theme::from_scheme(scheme);
            let id = scheme.id;
            // `build130_tab_list_one_list`: the row in front is the one flat `SELECTED_STEP` of the ground (no gradient, no shadow), the row pointed at the
            // `HOVER_STEP`, and a row is lit by nothing else.
            let ground = fill(&theme, Tone::Ground);
            let lit = crate::theme::over(design::picked_tab(&theme), ground);
            assert!(contrast(theme.text, lit) >= 4.5, "{id}: the title on the row in front is {}", contrast(theme.text, lit));
            assert!(contrast(theme.text_dim, lit) >= 3.0, "{id}: the second line is {}", contrast(theme.text_dim, lit));
            // It stands off the list by its tone alone, and further than the row that is only pointed at.
            let apart = contrast(lit, ground);
            assert!(apart > contrast(design::hover(&theme, Tone::Ground), ground), "{id}: the row in front is {apart} from the list, no further than one pointed at");
            assert!(apart > 1.04 || theme.appearance == Appearance::Light, "{id}: the row in front is {apart} from the list");
        }
    }

    // Mended to the new fact (`build297_sessions_in_the_list`, his A857, rule 8): the Sessions button was a thing this model placed (in the sidebar's first row, else in the bar);
    // the sessions are the list's own group now and the button is in neither (`chrome_buttons::plan`, its tests), so what is left to pin here is the name of the tab in front.
    #[test]
    fn the_bar_names_the_tab_in_front_only_where_the_list_does_not() {
        // Tabs along the top: the strip has the tabs, and the bar names nothing.
        assert!(!front_in_bar(false, true, true));
        assert!(!front_in_bar(false, false, false));
        // A sidebar on screen: the bar names the tab in front only if the list leaves it out.
        assert!(!front_in_bar(true, true, true));
        assert!(front_in_bar(true, true, false));
        // A sidebar that a panel has taken the room of, or that is put away: the bar names the tab in front, whatever the list holds.
        assert!(front_in_bar(true, false, true));
        assert!(front_in_bar(true, false, false));
    }

    #[test]
    fn no_front_tab_is_left_unnamed() {
        for drawn in [false, true] {
            for front_listed in [false, true] {
                assert!((drawn && front_listed) || front_in_bar(true, drawn, front_listed), "nothing names the tab in front: {drawn} {front_listed}");
            }
        }
    }

    /// DELETED with the group `Earlier` (his A1089a, rule 8): the three tests that said the group was ONE row of the key walk, the word, shut or open, and that a project with none to list had
    /// no group. The word is gone, and the past sessions are rows of the project's own group (`past_place`).
    #[test]
    fn the_past_sessions_of_a_project_stand_in_the_group_of_its_own_tabs() {
        let rows = [row(0, Some("/work/api"), None, Look::Idle, 0), row(1, Some("/work/web"), None, Look::Idle, 0), row(2, Some("/work/api"), None, Look::Idle, 0)];
        let sections = sections(&rows, false, &[]);
        let named = |root: &str| past_place(&sections, std::path::Path::new(root)).map(|(at, group)| sections[at].groups[group].name.clone());
        assert_eq!(named("/work/api").as_deref(), Some("api"), "the group of the project's tabs");
        assert_eq!(named("/work/web").as_deref(), Some("web"));
        assert_eq!(named("/work/none"), None, "a project with no tab in the list has no group: its sessions stand after the last one");
    }

    #[test]
    fn the_pinned_group_a_section_of_the_person_and_the_tabs_of_no_project_are_nobodys_place() {
        let mut pinned = row(0, Some("/work/api"), None, Look::Idle, 0);
        pinned.pinned = true;
        let mut kept = row(1, Some("/work/web"), None, Look::Idle, 0);
        kept.kept.section = Some("Mine".to_string());
        let loose = row(2, None, None, Look::Idle, 0);
        let sections = sections(&[pinned, kept, loose], false, &[]);
        assert_eq!(sections[0].groups.len(), 3, "the pinned tab, the section and the tab of no project are three groups");
        for root in ["/work/api", "/work/web"] {
            assert_eq!(past_place(&sections, std::path::Path::new(root)), None, "{root}: its only tab is pinned or in a section");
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
