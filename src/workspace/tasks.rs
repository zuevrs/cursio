//! Tasks, in the window: an agent with a job, in a copy of the project of its own (New task, in the palette and on the Board),
//! and the copy taken away in one step when the work is over (Archive task). What a task is, and what it takes to make one or
//! to take one away without losing work, is `worktree`; this file is the sheet that asks for one, the question that asks before
//! one goes, and what happens to the tabs on the way. The sheet begins with what the person wants done: the name, the branch
//! and the folder are made from it and sit behind "Details". Nothing is run on the window's thread that waits for git or for
//! the project's setup: the sheet says what is being done while that runs, and what goes wrong is said in one line, in the
//! sheet, so that what was typed is not lost.

use super::*;
use crate::gitops;
use crate::worktree::{self, Mode};
use gpui_kit::base::FocusTrapElement as _;
use gpui_kit::Focusable as _;
use gpui_kit::component::input::{InputEvent, TextareaState};

mod sheet;
#[cfg(all(test, feature = "offscreen"))]
mod stay_tests;
#[cfg(all(test, feature = "offscreen"))]
mod archive_button_tests;
#[cfg(all(test, feature = "offscreen"))]
mod merge_sheet_tests;
#[cfg(all(test, feature = "offscreen"))]
mod cleanup_sheet_tests;
#[cfg(all(test, feature = "offscreen"))]
mod sheet_look_tests;
#[cfg(all(test, feature = "offscreen"))]
mod keys_tests;
#[cfg(all(test, feature = "offscreen"))]
mod click_away_tests;
#[cfg(all(test, feature = "offscreen"))]
mod dsh_screen_tests;
#[cfg(all(test, feature = "offscreen"))]
mod merge_poll_tests;
#[cfg(all(test, feature = "offscreen"))]
mod archive_order_tests;
#[cfg(all(test, feature = "offscreen"))]
mod origin_base_words_tests;
// The room a Worktree takes and `Clear build output` (build99, t7 and t8).
mod clear_build;
pub(in crate::workspace) use clear_build::Build;
#[cfg(all(test, feature = "offscreen"))]
mod clear_build_tests;

/// How long Archive Task waits, when the panes of a task are closed, for what they ran to end before it asks git for the folder. The server
/// hangs a pane's programs up and kills what ignores that after 2 s (`close_one`), so 3 s is the time to let them end and a little over.
const PANES_END_WITHIN: std::time::Duration = std::time::Duration::from_secs(3);

/// The branches that the sheet offers to make a task from: the rest are a word away on the command line.
const MOST_BASES: usize = 12;

/// What is said when a task was cancelled after its worktree was made: the worktree is there, and that is all that changed.
pub(super) const CANCELLED: &str = "Task cancelled. Its worktree is still there";

/// How wide the sheet and the question are. The busy row (agent, "A new worktree | This folder", "Making the worktree", Cancel) is about 580
/// points of words and must stay on the one line the form has before it starts, or the card grows by a row at the press of Start.
const TASK_WIDTH: f32 = 640.0;

/// How much of the card is kept at the least, whatever the window: the head and the first lines of the body.
const CARD_LEAST: f32 = 160.0;

/// How far under the top of the window the card begins: a small step of the window's height, and not less than 40 points.
fn card_top(window_height: f32) -> f32 {
    (window_height * 0.12).max(40.0)
}

/// How tall the card may be: what the window has under the card's top, less the margin the card keeps at its foot. A card that has
/// more in it than that scrolls inside this (its head stays), so that at the smallest window the card ends inside the window and
/// Start is still one scroll away.
fn card_room(window_height: f32) -> f32 {
    (window_height - card_top(window_height) - controls::LG).max(CARD_LEAST)
}

/// What is asked of the person over the window: one thing at a time.
pub(super) enum Dialog {
    New(Box<NewTask>),
    Archive(Box<ArchiveTask>),
    Merge(Box<MergeTask>),
    /// The branches of the project that are merged or whose upstream is gone, to delete the ticked ones (`sheet/cleanup.rs`).
    Cleanup(Box<sheet::CleanSheet>),
}

/// How far the making of a task has come, which is what Cancel does.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Step {
    /// Git makes the copy (or has not begun): Cancel lets that step end and goes no further.
    Git,
    /// The project's setup runs: Cancel ends it.
    Setup,
}

/// Which list is open under its button, if one is: the agent, the project, or the branch to start from.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Menu {
    Agent,
    Project,
    Base,
}

impl Menu {
    /// What the rows of the list are called to a script (`controls`), before the name of the row itself.
    fn rows(self) -> &'static str {
        match self {
            Menu::Agent => "task-agent-",
            Menu::Project => "task-repo-",
            Menu::Base => "task-base-",
        }
    }
}

/// Where the keyboard is on the card, in the order that Tab goes in: Start is the last of them, whatever its place on the card.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Stop {
    Prompt,
    Agent,
    Place,
    Details,
    Name,
    Base,
    Start,
}

impl Stop {
    /// The part of the card's scroll that the stop is in (`new_task_body` makes the parts in this order): the prompt and what is
    /// over it; the row of the agent, the choice and Start, with its list and the sentence; Details; what Details holds.
    fn part(self) -> usize {
        match self {
            Stop::Prompt => 0,
            Stop::Agent | Stop::Place | Stop::Start => 1,
            Stop::Details => 2,
            Stop::Name | Stop::Base => 3,
        }
    }
}

/// What the keyboard stops at on the card besides its two text boxes and Start: the agent's button, the choice of a worktree or this
/// folder, Details, and the button of the branch that Details holds. Each has a handle of its own for as long as the card is open, so
/// that the card can tell where the keyboard is.
struct Stops {
    agent: FocusHandle,
    place: FocusHandle,
    details: FocusHandle,
    base: FocusHandle,
    /// The whole sheet: the one that holds Tab in it (`render_task`), so that its stops go round and the ones of the window behind it are
    /// never reached. It is not a stop itself.
    sheet: FocusHandle,
}

impl Stops {
    fn new(cx: &mut Context<Workspace>) -> Self {
        Self {
            agent: cx.focus_handle().tab_stop(true),
            place: cx.focus_handle().tab_stop(true),
            details: cx.focus_handle().tab_stop(true),
            base: cx.focus_handle().tab_stop(true),
            sheet: cx.focus_handle(),
        }
    }
}

/// The sheet of a new task.
pub(super) struct NewTask {
    /// What the agent is to do: typed first, with the keyboard from the start.
    prompt: Entity<TextareaState>,
    /// The name of the task when the person chose one (in Details); empty, it is made from the prompt.
    name: Entity<Field>,
    /// The places the person can make the task in: the folder of the tab first (its project, or the folder itself), then the projects
    /// that were worked in lately (repositories and folders that were opened) and the repositories that were found (`task_places`).
    repos: Vec<PathBuf>,
    repo: Option<usize>,
    /// The folder the project was looked at from: where the agent starts when no copy is made.
    folder: PathBuf,
    /// What the project is, once git has said (it is asked away from the window); why it is none, if it is none.
    project: Option<Result<worktree::Project, String>>,
    /// The folder of the config that holds the tasks of every project, or what is wrong with it.
    dir: Result<Option<PathBuf>, String>,
    agents: Vec<Agent>,
    agent: Option<usize>,
    /// The branches to make it from, the one that is checked out first, and the one that is chosen.
    bases: Vec<String>,
    base: usize,
    /// "A new worktree" is chosen: a worktree of the project is made for it; "This folder" starts the agent in the project's own folder.
    copy: bool,
    /// The person chose between them themselves: a project that is looked at later does not choose again.
    copy_chosen: bool,
    /// Details (the branch, the folder, the name, what is carried over) are open.
    details: bool,
    menu: Option<Menu>,
    /// What is being done, in words, while the task is made.
    making: Option<String>,
    /// How far it has come, and the request to stop it that Cancel makes (a new one for each try).
    step: Step,
    stop: worktree::Stop,
    problem: Option<String>,
    work: Option<Task<()>>,
    _typing: Vec<Subscription>,
    /// The project the form was opened in, which is what its words are kept by when it is put away (`Drafts`). It does not change when
    /// another project is picked in the list.
    key: PathBuf,
    /// The branch that a form put away had chosen, to be chosen again once git has said which there are.
    want_base: Option<String>,
    /// What scrolls when the card is taller than the window has room for: everything under the head (`card_room`).
    scroll: ScrollHandle,
    stops: Stops,
    /// The row of the open list that the keyboard is on.
    cursor: usize,
    /// What the card last scrolled for (where the keyboard was, which list was open): it scrolls when one of them changes, and not at
    /// every frame, so that a wheel is not undone.
    scrolled_for: std::cell::Cell<(Option<Stop>, Option<Menu>)>,
}

impl NewTask {
    /// The list that is open is put away. Its rows are not drawn any more, and a script's `controls` would still have them where they
    /// were drawn last.
    fn put_away_menu(&mut self) {
        if let Some(menu) = self.menu.take() {
            probe::forget_named(menu.rows());
        }
    }
}

/// What a form of a new task had in it when it was put away without making the task: what was typed, and what was chosen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Draft {
    prompt: String,
    name: String,
    /// The agent by its name, and the project by its folder: the lists they were picked from may be in another order the next time.
    agent: Option<String>,
    repo: Option<PathBuf>,
    base: Option<String>,
    copy: bool,
    copy_chosen: bool,
    details: bool,
}

/// How many projects a window keeps a form for: the one that was put away last of each, and the newest first.
const DRAFTS_KEPT: usize = 8;

/// The forms of new tasks that were put away without making the task, one for each project. They are in memory and nowhere else: a
/// window that is closed has none, and no file holds what was typed in them. A form that is opened takes its own back, so that one that
/// is started (and so makes a task) leaves nothing behind to come up again.
#[derive(Default)]
pub(super) struct Drafts(Vec<(PathBuf, Draft)>);

impl Drafts {
    /// A form was put away: what it had is kept for the project, in the place of what was kept before. A form with nothing typed in it
    /// has nothing worth keeping, and that is what a person who cleared it and put it away meant.
    fn keep(&mut self, project: PathBuf, draft: Draft) {
        self.0.retain(|(kept, _)| *kept != project);
        if draft.prompt.trim().is_empty() && draft.name.trim().is_empty() {
            return;
        }
        self.0.insert(0, (project, draft));
        self.0.truncate(DRAFTS_KEPT);
    }

    /// A form is opened in the project: what was kept for it comes back, once.
    fn take(&mut self, project: &Path) -> Option<Draft> {
        let at = self.0.iter().position(|(kept, _)| kept == project)?;
        Some(self.0.remove(at).1)
    }
}

/// What a form has in it, as it would be kept.
fn draft_of(form: &NewTask, cx: &gpui_kit::App) -> Draft {
    Draft {
        prompt: form.prompt.read(cx).value().to_string(),
        name: form.name.read(cx).text().to_string(),
        agent: form.agent.and_then(|ix| form.agents.get(ix)).map(|agent| agent.name.clone()),
        repo: form.repo.and_then(|ix| form.repos.get(ix)).cloned(),
        // A form that is put away before git has said which branches there are still has the one it was to choose.
        base: form.bases.get(form.base).cloned().or_else(|| form.want_base.clone()),
        copy: form.copy,
        copy_chosen: form.copy_chosen,
        details: form.details,
    }
}

/// The question that comes before a task is taken away.
pub(super) struct ArchiveTask {
    here: worktree::Here,
    /// How it stands and where the project is, once git has said; why not, if it could not.
    standing: Option<Result<(worktree::State, Option<PathBuf>), String>>,
    working: bool,
    problem: Option<String>,
    focus: FocusHandle,
    work: Option<Task<()>>,
    /// The number of the task's pull request when the Board has read that GitHub merged it. A squash merge never makes the branch an ancestor
    /// of its base, so git alone cannot say that its work is in; what GitHub said can, and the question is calm for it (`sheet::archive_words_for`).
    merged_pr: Option<u64>,
}

/// What the question that comes before a merge looked at, away from the window: the pull request of the task's branch (none when it has
/// none) and how the worktree stands, which says what is not in the pull request.
pub(super) struct MergeFacts {
    pr: Option<gitops::Pr>,
    state: worktree::State,
}

/// The question that comes before the pull request of a task is merged on GitHub: the one place it is done.
pub(super) struct MergeTask {
    here: worktree::Here,
    /// What was looked at once it has been; why not, if it could not.
    facts: Option<Result<MergeFacts, String>>,
    /// The merge was asked of GitHub and its answer is waited for: nothing on the sheet works meanwhile, and it is not put away.
    working: bool,
    /// What GitHub, or `gh`, said when it would not, in its own words.
    problem: Option<String>,
    focus: FocusHandle,
    work: Option<Task<()>>,
}

/// The program a command line starts: the name of the file, without its folder.
fn program_of(command: &str) -> &str {
    let first = command.split_whitespace().next().unwrap_or("");
    crate::os_paths::last_part(first)
}

/// How the words of a new task reach the agent: on its command line, said to its chat once it is up, or copied.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Delivery {
    Typed,
    WhenUp,
    Copied,
}

fn how_words_go(command: &str) -> Delivery {
    if agents::form_of(command) == Form::Chat {
        Delivery::WhenUp
    } else if agents::first_words_flag(program_of(command)).is_some() {
        Delivery::Typed
    } else {
        Delivery::Copied
    }
}

/// What is typed into the shell of a new tab to start an agent on what it was asked: its command, and the words as the one
/// argument it takes for them. The agents that are known to take their first words so are given them; any other is started
/// as it is (the second part is whether the words went). The words are one line, quoted for the shell, and a text with a
/// control character in it is not typed at all.
fn start_line(command: &str, prompt: &str) -> (String, bool) {
    let plain = format!("{command}\r");
    let words = prompt.split_whitespace().collect::<Vec<_>>().join(" ");
    // Words that begin with a dash would be read as options by the agent's own command line.
    if words.is_empty() || words.starts_with('-') {
        return (plain, false);
    }
    let Some(flag) = agents::first_words_flag(program_of(command)) else {
        return (plain, false);
    };
    match crate::view::shell_quote(&words) {
        Some(quoted) => (format!("{command} {flag}{quoted}\r"), true),
        None => (plain, false),
    }
}

/// `start_line`, except that words that make a line too long to be typed into a fresh shell (`handoff::MOST_TYPED_LINE`) go to the agent by a file
/// written in `dir` that the shell reads and removes in the same word (`handoff::typed_or_from_file`): measured with a shell that is slow to start,
/// a line over about 1,000 bytes was cut by the terminal and the agent never started, with the words in a line of the shell that was never run. The
/// words in the file are the words that would have been typed, one line. No `dir` (a Computer's window: a file of this Mac is not there for its shell)
/// types them whole, as does a file that cannot be written, and a `shell` that has no line to read a file with (`handoff::reads_from_file`).
fn start_line_by_file(command: &str, prompt: &str, dir: Option<&Path>, now: u64, shell: &str) -> (String, bool) {
    let (typed, sent) = start_line(command, prompt);
    let Some(dir) = dir.filter(|_| sent) else {
        return (typed, sent);
    };
    let words = prompt.split_whitespace().collect::<Vec<_>>().join(" ");
    let line = crate::handoff::typed_or_from_file(command, typed.trim_end_matches('\r').to_string(), &words, "new task", dir, now, shell);
    (format!("{line}\r"), true)
}

/// A sentence that begins with a capital letter, for what `worktree` says in lower case.
pub(super) fn sentence(words: &str) -> String {
    let mut letters = words.chars();
    match letters.next() {
        Some(first) => first.to_uppercase().chain(letters).collect::<String>() + ".",
        None => String::new(),
    }
}

/// Names for a line of the form: the first few, and how many more there are (`.worktreeinclude` can name a hundred files).
fn names_shown(names: &[String]) -> String {
    const SHOWN: usize = 6;
    match names.split_at_checked(SHOWN) {
        Some((first, more)) if !more.is_empty() => format!("{} and {} more", first.join(", "), more.len()),
        _ => names.join(", "),
    }
}

/// Where the keyboard is in a list of `rows` after `step` rows down (up when it is negative): it stops at the ends.
fn moved(cursor: usize, step: isize, rows: usize) -> usize {
    (cursor as isize + step).clamp(0, rows.saturating_sub(1) as isize) as usize
}

/// Whether the card is for a new worktree once git has looked at the project: yes when nothing else was chosen and the project can make
/// one. A project that has no commit to make one from cannot, whatever was chosen before (a form that was put away comes back with its
/// choice). `chosen` is what the person chose themselves, if they did.
fn copy_after_look(project: &Result<worktree::Project, String>, chosen: Option<bool>) -> bool {
    match project {
        Ok(project) if project.without_commits() => false,
        Ok(_) => chosen.unwrap_or(true),
        Err(_) => chosen.unwrap_or(false),
    }
}

/// The branches the card offers to make a task from: the one that is checked out first, then the others. A branch that nothing was
/// committed to has nothing to make a task from, so it is not offered.
pub(super) fn bases_of(project: &worktree::Project) -> Vec<String> {
    let mut bases: Vec<String> = project.branch.iter().filter(|_| !project.unborn).cloned().collect();
    for branch in &project.branches {
        if !bases.contains(branch) {
            bases.push(branch.clone());
        }
    }
    bases.truncate(MOST_BASES);
    bases
}

/// Why the card offers no worktree, in a sentence, when the reason is that the project has no commit to make one from.
fn no_worktree_why(project: &Option<Result<worktree::Project, String>>) -> Option<String> {
    match project {
        Some(Ok(project)) if project.without_commits() => Some(sentence(worktree::NO_COMMITS)),
        _ => None,
    }
}

/// What the button of the card says while the worktree is being made.
const MAKING: &str = "Making the worktree";

/// What the card's one button says: what it starts, and after a failure that it tries again. A task started with nothing asked
/// is a normal start (the sentence under the row says so), so there is no word for an empty one.
fn start_words(failed: bool) -> &'static str {
    if failed { controls::RETRY } else { "Start task" }
}

/// The sentence under the row of the card: what Start will do, as parts, so that the card can draw the names in it in the text's
/// own tone and the rest dim (`true` is a name). `project` is where the agent opens: the project a worktree is made of, or the folder
/// itself when there is no worktree. An `agent` with no name is no agent found: a shell opens. A worktree that is being made (`busy`) says
/// where the agent will be; whether anything was `asked` matters only for a worktree that has not begun.
fn story(copy: bool, project: &str, base: &str, agent: &str, asked: bool, busy: bool) -> Vec<(String, bool)> {
    let plain = |words: &str| (words.to_string(), false);
    let name = |words: &str| (words.to_string(), true);
    let who = (!agent.is_empty()).then(|| name(agent));
    match (copy, busy, who) {
        (true, true, Some(who)) => vec![who, plain(" opens in a new tab as soon as the worktree of "), name(project), plain(" is ready")],
        (true, true, None) => vec![plain("A shell opens in a new tab as soon as the worktree of "), name(project), plain(" is ready")],
        (true, false, Some(who)) => {
            let tail = if asked { " in it" } else { ", with nothing asked yet" };
            vec![plain("Makes a worktree of "), name(project), plain(" from "), name(base), plain(" and opens "), who, plain(tail)]
        }
        (true, false, None) => {
            vec![plain("Makes a worktree of "), name(project), plain(" from "), name(base), plain(" and opens a shell in it")]
        }
        (false, _, Some(who)) => vec![plain("Opens "), who, plain(" in "), name(project), plain(NO_COPY)],
        (false, _, None) => vec![plain("Opens a shell in "), name(project), plain(NO_COPY)],
    }
}

/// The parts of a sentence as one string, and where in it the names are: byte ranges, which is what a text is given to draw some of
/// its words in another tone.
fn spans(parts: &[(String, bool)]) -> (String, Vec<std::ops::Range<usize>>) {
    let mut words = String::new();
    let mut names = Vec::new();
    for (part, name) in parts {
        if *name {
            names.push(words.len()..words.len() + part.len());
        }
        words.push_str(part);
    }
    (words, names)
}

/// What a start in the folder itself says after where: that nothing is copied, and so where what the agent does ends up.
const NO_COPY: &str = " itself, with no worktree: what it changes lands in your folder";

/// How many places the project list of the sheet holds.
const MOST_PLACES: usize = 8;

/// The places a new task can be made in, the one the person is in first: the project of the folder (the repository it is in, or the
/// folder that was opened or started in that holds it), or else the folder itself. Then the projects that were worked in lately
/// (repositories, and folders that were opened) and the repositories that were found in the folders the config names. What is gone is
/// left out, and each place is there once. A folder with no git is a place of its own and never turns into another repository.
fn task_places(from: &Path, recents: &[PathBuf], scanned: &[PathBuf], home: Option<&Path>) -> Vec<PathBuf> {
    let current = projects::find_among(from, recents, home).map_or_else(|| from.to_path_buf(), |found| found.root);
    let mut places = vec![current];
    for place in projects::listed(recents, scanned) {
        if !places.contains(&place) {
            places.push(place);
        }
    }
    places.truncate(MOST_PLACES);
    places
}

/// What the card calls the project: its main folder once git has said where that is, else the repository it was asked about, else
/// the folder it was opened in.
fn project_name(main: Option<&Path>, repos: &[PathBuf], repo: Option<usize>, folder: &Path) -> String {
    let chosen = repo.and_then(|ix| repos.get(ix)).map(PathBuf::as_path);
    crate::projects::name_of(main.or(chosen).unwrap_or(folder))
}

impl Workspace {
    // ---- what is asked ------------------------------------------------------

    /// The task that the tab in front is in, when Cursio made it: found from the files alone, so that the palette can ask
    /// each time it is opened. A tab on another computer is in none that this Mac could take away.
    pub(super) fn task_here(&self, cx: &gpui_kit::App) -> Option<worktree::Here> {
        if self.machine.is_some() {
            return None;
        }
        worktree::made_in(&self.current_directory(cx)?)
    }

    /// Types into the prompt of a new task, for a script that types: the prompt has the keyboard from the start.
    pub(super) fn task_type(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(Dialog::New(form)) = &self.task else { return false };
        let (prompt, name) = (form.prompt.clone(), form.name.clone());
        if name.read(cx).focus.is_focused(window) {
            name.update(cx, |name, cx| name.type_text(text, window, cx));
        } else {
            prompt.update(cx, |prompt, cx| prompt.replace(text, window, cx));
        }
        true
    }

    /// Whether something is being done that cannot be taken back: the question is not to be closed over it.
    fn task_busy(&self) -> bool {
        match &self.task {
            Some(Dialog::New(form)) => form.making.is_some(),
            Some(Dialog::Archive(ask)) => ask.working,
            Some(Dialog::Merge(ask)) => ask.working,
            Some(Dialog::Cleanup(sheet)) => sheet.works(),
            None => false,
        }
    }

    /// A form of a new task that goes without a task being made (put away, or ended by a Cancel) keeps what it had for the next one of
    /// its project: what was typed in it is not thrown away by an Esc or a click beside it.
    fn keep_draft(&mut self, cx: &gpui_kit::App) {
        if let Some(Dialog::New(form)) = &self.task {
            self.projects.drafts.keep(form.key.clone(), draft_of(form, cx));
        }
    }

    /// Puts the form away (not while a task is being made).
    pub(super) fn close_task(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.task_busy() || self.task.is_none() {
            return;
        }
        self.keep_draft(cx);
        self.task = None;
        probe::forget_named("task-");
        self.keyboard_after_form(window, cx);
        cx.notify();
    }

    /// Where the keyboard goes when the form is put away: back into the overview that it came up over (the Board, say), so that its keys
    /// work at once and it is not taken for left; else into the pane in front. The settling of the overview asks before each frame, so
    /// this is done in the same step that clears the form.
    fn keyboard_after_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.focus_overview(window, cx) {
            self.focus_current(window, cx);
        }
    }

    /// Cancel and Escape. Over a task that is being made they stop it: the setup is ended, or, while git is making the worktree,
    /// git is let finish and the setup is not run; the form goes when that is done, and the worktree is kept. Anywhere else
    /// they put the form away.
    pub(super) fn cancel_task(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(Dialog::New(form)) = &mut self.task
            && form.making.is_some()
        {
            if !form.stop.asked() {
                form.stop.ask();
                let words = match form.step {
                    Step::Git => "Stopping: git is let finish first\u{2026}",
                    Step::Setup => "Stopping the setup\u{2026}",
                };
                form.making = Some(words.to_string());
                cx.notify();
            }
            return;
        }
        self.close_task(window, cx);
    }

    // ---- a new task ---------------------------------------------------------

    /// Opens the sheet: what the agent is to do, with the keyboard in it, and one row of what else is chosen. The project is
    /// looked at away from the window, and the sheet is there while that is done. When a sheet of this project was put away without
    /// making the task, what it had comes back.
    pub(super) fn open_new_task(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_new_task_as(true, window, cx);
    }

    /// The sheet, with what a sheet of this project had when it was put away if `restore` (a sheet that is opened for words that were
    /// handed over starts clean, and leaves what was kept as it was).
    fn open_new_task_as(&mut self, restore: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.machine.is_some() {
            cx.emit(WorkspaceEvent::Tell("A task is made on this Mac, from a tab of this Mac: this tab is on another computer.".to_string()));
            return;
        }
        let Some(from) = self.current_directory(cx) else {
            cx.emit(WorkspaceEvent::Tell("There is no folder to make a task from.".to_string()));
            return;
        };
        // A sheet that is open is put away first: asking again for a new task must not throw away what was typed (it comes back in
        // the sheet that takes its place, when that is for the same project).
        self.keep_draft(cx);
        let theme = self.theme;
        let prompt = cx.new(|cx| TextareaState::new(window, cx).scroll_bounce(false).auto_grow(3, 9).placeholder("What should the agent do?"));
        let name = cx.new(|cx| Field::new("Named from the prompt", theme, 13.0, window, cx));
        let stops = Stops::new(cx);
        let typing = vec![
            cx.subscribe_in(&prompt, window, |this, _, event: &InputEvent, window, cx| match event {
                InputEvent::PressEnter { secondary: true, .. } => this.create_task(window, cx),
                InputEvent::Change => this.task_typed(cx),
                _ => {}
            }),
            cx.subscribe_in(&name, window, |this, _, _: &FieldEvent, _, cx| this.task_typed(cx)),
            // A list that is open is closed when the keyboard goes on to something else: its arrows are no longer the keys' to use.
            cx.on_blur(&stops.agent, window, |this, _, cx| this.task_menu_left(Menu::Agent, cx)),
            cx.on_blur(&stops.base, window, |this, _, cx| this.task_menu_left(Menu::Base, cx)),
        ];
        let focus = prompt.focus_handle(cx);
        window.focus(&focus, cx);
        let home = crate::procinfo::home();
        let dir = match self.config.worktree_dir.as_deref() {
            Some(setting) => worktree::resolve_dir(setting, home.as_deref()).map(Some),
            None => Ok(None),
        };
        let agents = agents::available(&self.candidates, &self.found, self.machine.is_none());
        let agent = if agents.is_empty() { None } else { Some(0) };
        // The sheet is for where the person is, git or not: the first of the places is the folder of the tab (its project, or the folder
        // itself) and the sheet starts in it. It never jumps to another project: a task for `~/Notes` that opened in the latest
        // repository was one that nobody asked for.
        let repos = task_places(&from, self.projects.recents.list(), &self.projects.scanned, home.as_deref());
        // What a sheet had when it was put away is kept by the project it was opened in: the repository or the folder of the tab. The
        // project it had picked in the list is picked again when it is still there.
        let key = repos[0].clone();
        let draft = if restore { self.projects.drafts.take(&key) } else { None };
        let (look_from, repo) = match draft.as_ref().and_then(|draft| draft.repo.as_ref()).and_then(|picked| repos.iter().position(|known| known == picked)) {
            Some(ix) if ix != 0 => (repos[ix].clone(), Some(ix)),
            _ => (from, Some(0)),
        };
        let folder = look_from.clone();
        let work = cx.spawn(async move |this, cx| {
            let project = cx.background_executor().spawn(async move { worktree::look(&look_from) }).await;
            let _ = this.update(cx, |this, cx| this.task_looked(project, cx));
        });
        self.task = Some(Dialog::New(Box::new(NewTask {
            prompt,
            name,
            repos,
            repo,
            folder,
            project: None,
            dir,
            agents,
            agent,
            bases: Vec::new(),
            base: 0,
            copy: true,
            copy_chosen: false,
            details: false,
            menu: None,
            making: None,
            step: Step::Git,
            stop: worktree::Stop::default(),
            problem: None,
            work: Some(work),
            _typing: typing,
            key,
            want_base: draft.as_ref().and_then(|draft| draft.base.clone()),
            scroll: ScrollHandle::new(),
            stops,
            cursor: 0,
            scrolled_for: std::cell::Cell::default(),
        })));
        if let Some(draft) = draft {
            self.task_restore(&draft, window, cx);
        }
        cx.notify();
    }

    /// The sheet has what a sheet of its project had when it was put away: the words, the agent, "A new worktree" or "This folder",
    /// and Details open when the name is typed there. The branch is chosen once git has said which there are (`task_looked`).
    fn task_restore(&mut self, draft: &Draft, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Dialog::New(form)) = &mut self.task else { return };
        form.agent = draft.agent.as_ref().and_then(|name| form.agents.iter().position(|agent| agent.name == *name)).or(form.agent);
        form.copy_chosen = draft.copy_chosen;
        if draft.copy_chosen {
            form.copy = draft.copy;
        }
        form.details = draft.details || !draft.name.trim().is_empty();
        let (prompt, name) = (form.prompt.clone(), form.name.clone());
        prompt.update(cx, |prompt, cx| prompt.set_value(draft.prompt.as_str(), window, cx));
        name.update(cx, |name, cx| name.preset(&draft.name, window, cx));
    }

    /// The sheet of a new task, with these words already as what the agent is to do (the quick-entry bar): the person reads them there and
    /// presses the button. Whether it could be opened (a tab on another computer makes no task: the line says so).
    pub fn open_new_task_with(&mut self, words: &str, window: &mut Window, cx: &mut Context<Self>) -> Result<(), String> {
        if self.machine.is_some() {
            return Err("A task is made on this Mac, from a tab of this Mac: this tab is on another computer".to_string());
        }
        self.open_new_task_as(false, window, cx);
        match &self.task {
            Some(Dialog::New(form)) => {
                let prompt = form.prompt.clone();
                prompt.update(cx, |prompt, cx| prompt.set_value(words.trim(), window, cx));
                Ok(())
            }
            _ => Err("There is no folder to make a task from".to_string()),
        }
    }

    /// The same, for an issue or a pull request that was handed over (`git_asks`): the name of the task, which is the name of its branch,
    /// is filled in too, and Details is open so that the person sees it and can change it before the button is pressed.
    pub(super) fn open_new_task_named(&mut self, words: &str, name: &str, window: &mut Window, cx: &mut Context<Self>) -> Result<(), String> {
        self.open_new_task_with(words, window, cx)?;
        if let Some(Dialog::New(form)) = &mut self.task {
            form.details = true;
            let field = form.name.clone();
            field.update(cx, |field, cx| field.preset(name, window, cx));
        }
        Ok(())
    }

    fn task_pick_repo(&mut self, ix: usize, cx: &mut Context<Self>) {
        let Some(Dialog::New(form)) = &mut self.task else {
            return;
        };
        form.put_away_menu();
        if form.making.is_some() || ix >= form.repos.len() || form.repo == Some(ix) {
            cx.notify();
            return;
        }
        let from = form.repos[ix].clone();
        form.repo = Some(ix);
        form.folder = from.clone();
        form.project = None;
        form.bases.clear();
        form.base = 0;
        // The branch that a form put away had chosen was a branch of the project it had then.
        form.want_base = None;
        form.problem = None;
        probe::forget_named("task-base-");
        form.work = Some(cx.spawn(async move |this, cx| {
            let project = cx.background_executor().spawn(async move { worktree::look(&from) }).await;
            let _ = this.update(cx, |this, cx| this.task_looked(project, cx));
        }));
        cx.notify();
    }

    /// Git has said what the project is.
    fn task_looked(&mut self, project: Result<worktree::Project, String>, cx: &mut Context<Self>) {
        let Some(Dialog::New(form)) = &mut self.task else {
            return;
        };
        if let Ok(project) = &project {
            // The branch that is checked out is the one to start from, unless another is chosen.
            form.bases = bases_of(project);
            // The branch that a form put away had chosen is chosen again when it is still one of them.
            form.base = form.want_base.take().and_then(|wanted| form.bases.iter().position(|base| *base == wanted)).unwrap_or(0);
        }
        // A folder that is no repository, or has no commit, has nothing to make a worktree of: the agent starts in the folder. A person's
        // own choice stays, unless it cannot be had.
        form.copy = copy_after_look(&project, form.copy_chosen.then_some(form.copy));
        form.project = Some(project);
        form.work = None;
        cx.notify();
    }

    /// What was typed is different: what was said to be wrong with the last try is not said of this one.
    fn task_typed(&mut self, cx: &mut Context<Self>) {
        if let Some(Dialog::New(form)) = &mut self.task {
            form.problem = None;
        }
        cx.notify();
    }

    fn task_pick_agent(&mut self, ix: usize, cx: &mut Context<Self>) {
        if let Some(Dialog::New(form)) = &mut self.task {
            form.put_away_menu();
            if form.making.is_none() && ix < form.agents.len() {
                form.agent = Some(ix);
            }
            cx.notify();
        }
    }

    fn task_pick_base(&mut self, ix: usize, cx: &mut Context<Self>) {
        if let Some(Dialog::New(form)) = &mut self.task {
            form.put_away_menu();
            if form.making.is_none() && ix < form.bases.len() {
                form.base = ix;
                form.problem = None;
            }
            cx.notify();
        }
    }

    /// A list under its button opens, or closes when it was the one that was open. The keyboard is on the row that is chosen.
    fn task_menu(&mut self, menu: Menu, cx: &mut Context<Self>) {
        if let Some(Dialog::New(form)) = &mut self.task
            && form.making.is_none()
        {
            let closing = form.menu == Some(menu);
            form.put_away_menu();
            if !closing {
                form.menu = Some(menu);
            }
            form.cursor = match menu {
                Menu::Agent => form.agent,
                Menu::Project => form.repo,
                Menu::Base => Some(form.base),
            }
            .unwrap_or(0);
            cx.notify();
        }
    }

    /// The button of a list is pressed. A click of the mouse opens the list or closes it; a key opens it, and takes the row that the
    /// keyboard is on once it is open.
    fn task_press_menu(&mut self, menu: Menu, by_key: bool, cx: &mut Context<Self>) {
        let open = matches!(&self.task, Some(Dialog::New(form)) if form.menu == Some(menu));
        if by_key && open { self.task_pick_cursor(cx) } else { self.task_menu(menu, cx) }
    }

    /// The row that the keyboard is on is picked, in the list that is open.
    fn task_pick_cursor(&mut self, cx: &mut Context<Self>) {
        let Some(Dialog::New(form)) = &self.task else { return };
        let (menu, at) = (form.menu, form.cursor);
        match menu {
            Some(Menu::Agent) => self.task_pick_agent(at, cx),
            Some(Menu::Project) => self.task_pick_repo(at, cx),
            Some(Menu::Base) => self.task_pick_base(at, cx),
            None => {}
        }
    }

    /// The keyboard goes `step` rows down (up when it is negative) in the list that is open.
    fn task_cursor_by(&mut self, step: isize, cx: &mut Context<Self>) {
        if let Some(Dialog::New(form)) = &mut self.task
            && let Some(menu) = form.menu
        {
            let rows = match menu {
                Menu::Agent => form.agents.len(),
                Menu::Project => form.repos.len(),
                Menu::Base => form.bases.len(),
            };
            form.cursor = moved(form.cursor, step, rows);
            cx.notify();
        }
    }

    /// The list that is open is put away (Esc: the card stays).
    fn task_close_menu(&mut self, cx: &mut Context<Self>) {
        if let Some(Dialog::New(form)) = &mut self.task {
            form.put_away_menu();
            cx.notify();
        }
    }

    /// The keyboard left the button of this list: the list closes with it, if it is the one that is open.
    fn task_menu_left(&mut self, menu: Menu, cx: &mut Context<Self>) {
        if let Some(Dialog::New(form)) = &mut self.task
            && form.menu == Some(menu)
        {
            form.put_away_menu();
            cx.notify();
        }
    }

    /// A new worktree or this folder is chosen. A project that has no commit has no worktree to choose.
    fn task_set_copy(&mut self, on: bool, cx: &mut Context<Self>) {
        if let Some(Dialog::New(form)) = &mut self.task
            && form.making.is_none()
            && !(on && no_worktree_why(&form.project).is_some())
        {
            form.copy = on;
            form.copy_chosen = true;
            form.problem = None;
            form.put_away_menu();
            cx.notify();
        }
    }

    /// Details open or close. What was in them cannot keep the keyboard once they are shut: it goes back to the prompt.
    fn task_toggle_details(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(Dialog::New(form)) = &mut self.task {
            form.details = !form.details;
            form.put_away_menu();
            probe::forget_named("task-base-");
            if !form.details && (form.name.read(cx).focus.is_focused(window) || form.stops.base.is_focused(window)) {
                let prompt = form.prompt.focus_handle(cx);
                window.focus(&prompt, cx);
            }
            cx.notify();
        }
    }

    /// A key was pressed while the keyboard is on a stop of the card. Enter and Space press what is under it (as keys that are
    /// pressed, which is also what a script's key is: the library's own buttons act when the key is let go); the arrows move in the
    /// choice of a worktree or this folder, and in a list that is open.
    fn task_stop_key(&mut self, stop: Stop, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if event.keystroke.modifiers.modified() || self.task_busy() {
            return;
        }
        let key = event.keystroke.key.as_str();
        let pressed = matches!(key, "enter" | "space") && !event.is_held;
        let open = matches!(&self.task, Some(Dialog::New(form)) if form.menu.is_some());
        let handled = match (stop, key) {
            (Stop::Agent, _) if pressed => {
                self.task_press_menu(Menu::Agent, true, cx);
                true
            }
            (Stop::Base, _) if pressed => {
                self.task_press_menu(Menu::Base, true, cx);
                true
            }
            (Stop::Details, _) if pressed => {
                self.task_toggle_details(window, cx);
                true
            }
            (Stop::Agent | Stop::Base, "up" | "down") if open => {
                self.task_cursor_by(if key == "down" { 1 } else { -1 }, cx);
                true
            }
            (Stop::Place, "left" | "up") => {
                self.task_set_copy(true, cx);
                true
            }
            (Stop::Place, "right" | "down") => {
                self.task_set_copy(false, cx);
                true
            }
            _ => false,
        };
        if handled {
            cx.stop_propagation();
        }
    }

    /// Where the keyboard is on the card: the stop that has it, and Start when it is on something else that the card has (the button
    /// is the library's, and its handle is not kept here).
    fn task_stop_of(&self, form: &NewTask, window: &Window, cx: &gpui_kit::App) -> Option<Stop> {
        if form.prompt.focus_handle(cx).is_focused(window) {
            Some(Stop::Prompt)
        } else if form.stops.agent.is_focused(window) {
            Some(Stop::Agent)
        } else if form.stops.place.is_focused(window) {
            Some(Stop::Place)
        } else if form.stops.details.is_focused(window) {
            Some(Stop::Details)
        } else if form.name.read(cx).focus.is_focused(window) {
            Some(Stop::Name)
        } else if form.stops.base.is_focused(window) {
            Some(Stop::Base)
        } else {
            window.focused(cx).map(|_| Stop::Start)
        }
    }

    /// The name a new task gets: the one typed in Details, else the one its prompt makes, with a number after it when that is in
    /// use (a branch of that name is there, or its folder).
    fn task_name_for(&self, form: &NewTask, prompt: &str, typed: &str) -> String {
        let typed = typed.trim();
        if !typed.is_empty() {
            return typed.to_string();
        }
        let taken = |name: &str| match &form.project {
            Some(Ok(project)) => {
                let branch = format!("{}{name}", worktree::BRANCH_PREFIX);
                let dir = form.dir.as_ref().ok().and_then(Option::as_deref);
                project.branches.contains(&branch)
                    || worktree::place(&project.main, name, dir).is_some_and(|path| std::fs::symlink_metadata(path).is_ok())
            }
            _ => false,
        };
        worktree::name_for(prompt, taken)
    }

    /// Makes the task: the copy and the files away from the window, then the project's setup if it has one (which can take
    /// minutes, and the sheet says so), and then the tab with the agent started on what it was asked. With no copy it only
    /// opens the tab, in the project's own folder.
    pub(super) fn create_task(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Dialog::New(form)) = &mut self.task else {
            return;
        };
        if form.making.is_some() {
            return;
        }
        let prompt = form.prompt.read(cx).value().to_string();
        let typed_name = form.name.read(cx).text().to_string();
        let agent = form.agent.and_then(|ix| form.agents.get(ix).cloned());
        if !form.copy {
            let folder = form.folder.clone();
            self.task = None;
            probe::forget_named("task-");
            self.task_started(None, folder, agent, &prompt, window, cx);
            return;
        }
        let project = match &form.project {
            Some(Ok(project)) => project.clone(),
            Some(Err(problem)) => {
                form.problem = Some(sentence(problem));
                cx.notify();
                return;
            }
            None => {
                form.problem = Some("The project is still being looked at: a moment.".to_string());
                cx.notify();
                return;
            }
        };
        let dir = match &form.dir {
            Ok(dir) => dir.clone(),
            Err(problem) => {
                form.problem = Some(problem.clone());
                cx.notify();
                return;
            }
        };
        let chosen = !typed_name.trim().is_empty();
        let derived = {
            let Some(Dialog::New(form)) = &self.task else { return };
            self.task_name_for(form, &prompt, &typed_name)
        };
        if let Err(problem) = worktree::tidy_name(&derived) {
            if let Some(Dialog::New(form)) = &mut self.task {
                form.problem = Some(sentence(&problem));
                form.details |= chosen;
            }
            cx.notify();
            return;
        }
        let Some(Dialog::New(form)) = &mut self.task else { return };
        let base = form.bases.get(form.base).cloned();
        let cow_cfg = self.config.worktree_cow;
        form.making = Some("Making a worktree\u{2026}".to_string());
        form.put_away_menu();
        form.step = Step::Git;
        form.stop = worktree::Stop::default();
        let stop = form.stop.clone();
        form.problem = None;
        form.work = Some(cx.spawn_in(window, async move |this, cx| {
            let first = cx
                .background_executor()
                .spawn({
                    let stop = stop.clone();
                    async move {
                        let cow = if !cow_cfg { Some(false) } else { project.cow.or(Some(cow_cfg)) };
                        let options = worktree::Options { branch: None, dir, cow };
                        // A name that was made from the prompt may meet one that is taken in a way the sheet could not see (more
                        // branches than it knows, or one the remote has): the next number is tried. A name that was typed is not.
                        let mut tried: Vec<String> = Vec::new();
                        let mut name = derived.clone();
                        let plan = loop {
                            match worktree::plan(&project, &name, base.as_deref(), &options) {
                                Err(why) if !chosen && why.contains("is there already") && tried.len() < 20 => {
                                    tried.push(name.clone());
                                    name = worktree::unique_name(&derived, |candidate| tried.iter().any(|known| known == candidate));
                                }
                                other => break other?,
                            }
                        };
                        let made = worktree::make_files_unless(&plan, &stop)?;
                        Ok::<_, String>((plan, made))
                    }
                })
                .await;
            let (plan, made) = match first {
                Ok(done) => done,
                Err(problem) => {
                    let _ = this.update_in(cx, |this, window, cx| this.task_failed(sentence(&problem), window, cx));
                    return;
                }
            };
            // The setup is what can take a while: it is said, and the sheet stays up. A Cancel that came while git worked
            // is the last word: the setup is not started.
            let made = match plan.project.setup.clone() {
                Some(command) if !stop.asked() => {
                    let _ = this.update(cx, |this, cx| this.task_says(format!("Running the setup: {command}"), cx));
                    let (again, stop) = (plan.clone(), stop.clone());
                    cx.background_executor().spawn(async move { worktree::make_setup_unless(&again, made, &stop) }).await
                }
                _ => made,
            };
            let _ = this.update_in(cx, |this, window, cx| this.task_made(&plan, made, agent, prompt, window, cx));
        }));
        cx.notify();
    }

    /// What is being done now: the setup runs (and what Cancel does is another thing from now on). A Cancel that has come
    /// keeps its own words.
    fn task_says(&mut self, words: String, cx: &mut Context<Self>) {
        if let Some(Dialog::New(form)) = &mut self.task {
            form.step = Step::Setup;
            if !form.stop.asked() {
                form.making = Some(words);
            }
            cx.notify();
        }
    }

    /// The task could not be made: the form stays, with the name that was typed, and says why. After a Cancel it does not
    /// stay (the person asked to be out of it): the reason is said in a note.
    fn task_failed(&mut self, problem: String, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(&self.task, Some(Dialog::New(form)) if form.stop.asked()) {
            self.keep_draft(cx);
            self.task = None;
            probe::forget_named("task-");
            self.keyboard_after_form(window, cx);
            let said = if problem == sentence(worktree::STOPPED_FIRST) { "Stopped: nothing was made.".to_string() } else { format!("Stopped. {problem}") };
            cx.emit(WorkspaceEvent::Tell(said));
            cx.notify();
            return;
        }
        if let Some(Dialog::New(form)) = &mut self.task {
            form.making = None;
            form.problem = Some(problem);
            form.work = None;
            cx.notify();
        }
    }

    /// The person cancelled and git had made the worktree, or the setup was ended: no tab is opened and no agent started. What
    /// is made is kept (nothing of a person's is taken away by a Cancel), and the line at the foot of the window says so, with the
    /// button that takes it away under the guard of Archive Task: Archive Task asks from a tab in the worktree, and a Cancel
    /// opened none. The line stays until the person answers it. The banner says the same words, which the window takes for the
    /// line it has (a Tell of other words would replace it).
    fn task_stopped(&mut self, made: &worktree::Made, window: &mut Window, cx: &mut Context<Self>) {
        self.keyboard_after_form(window, cx);
        self.notice_asking(CANCELLED, notice::Action::RemoveWorktree(made.path.clone()), window, cx);
        cx.emit(WorkspaceEvent::Tell(CANCELLED.to_string()));
        cx.notify();
    }

    /// The task is made: a tab in its folder with the agent started on what it was asked, named after the task.
    fn task_made(&mut self, plan: &worktree::Plan, made: worktree::Made, agent: Option<Agent>, prompt: String, window: &mut Window, cx: &mut Context<Self>) {
        // A Cancel that came before the tab was opened is the last word, also when the setup had just ended.
        let stopped = matches!(&self.task, Some(Dialog::New(form)) if form.stop.asked());
        if stopped {
            self.keep_draft(cx);
        }
        self.task = None;
        probe::forget_named("task-");
        if stopped {
            self.task_stopped(&made, window, cx);
            return;
        }
        self.task_started(Some(&plan.name), made.path.clone(), agent, &prompt, window, cx);
        // A setup that did not end well is no reason to undo the task: it is there, and what the setup said is kept.
        if let worktree::Setup::Failed { command, why, log } = &made.setup {
            cx.emit(WorkspaceEvent::Tell(format!(
                "The setup of {} did not end well ({command}: {why}). What it said is in {}.",
                plan.name,
                log.display()
            )));
        } else if let Some(note) = made.notes.first() {
            cx.emit(WorkspaceEvent::Tell(note.clone()));
        }
        cx.notify();
    }

    /// A tab in `folder`, named after the task when there is one, with the agent started in it on what it was asked. An agent
    /// that cannot be given the words at its start has them copied instead, and the note says so.
    fn task_started(&mut self, name: Option<&str>, folder: PathBuf, agent: Option<Agent>, prompt: &str, window: &mut Window, cx: &mut Context<Self>) {
        let trimmed = prompt.trim();
        let mut whole = None;
        let (input, kept, when_up) = match &agent {
            Some(agent) => match how_words_go(&agent.command) {
                Delivery::WhenUp => (Some(format!("{}\r", agent.command)), false, !trimmed.is_empty()),
                Delivery::Typed => {
                    // Long words go by a file that this Mac writes, so only where the shell is on this Mac, and only to a shell that has a line to read it
                    // with: the others are typed them whole, and the person is told so (b913).
                    let briefs = self.machine.is_none().then(|| crate::config::data_dir().join("briefs"));
                    let shell = crate::pty::shell_name();
                    let (line, sent) = start_line_by_file(&agent.command, prompt, briefs.as_deref(), crate::asked::unix_now(), &shell);
                    let words = prompt.split_whitespace().collect::<Vec<_>>().join(" ");
                    if sent && briefs.is_some() && crate::handoff::went_whole_for_the_shell(line.len(), &shell, &words) {
                        whole = Some(crate::handoff::typed_whole_words(&shell, &agent.name));
                    }
                    (Some(line), !sent && !trimmed.is_empty(), false)
                }
                Delivery::Copied => (Some(format!("{}\r", agent.command)), !trimmed.is_empty(), false),
            },
            None => (None, false, false),
        };
        // A form that came up over the overview (the Board) leaves the person in it: the tab of the task opens behind, as one that something
        // else started does, and its card is there with the keys on it. Anywhere else the new tab is in front, as it always was.
        let over = self.overview_front();
        // The folder of a task that is started in it (no worktree) is one that the person chose to work in: a project from now on.
        self.remember_started_in(&folder, cx);
        self.open_tab(Some(folder), input, window, cx);
        if let (Some(name), Some(tab)) = (name, self.tabs.get_mut(self.active)) {
            tab.name = tabs::clean_name(name);
        }
        if when_up
            && let Some(pane) = self.tabs.get(self.active).map(|tab| tab.focused)
        {
            self.say_when_up(pane, trimmed.to_string(), "The first message could not be sent in time".to_string(), window, cx);
        }
        if let Some(front) = over {
            self.stay_in_overview(front, window, cx);
        }
        self.touch(cx);
        if kept {
            Self::copy_prompt_to_clipboard(trimmed, cx);
            let who = agent.as_ref().map_or_else(|| "The agent".to_string(), |agent| agent.name.clone());
            cx.emit(WorkspaceEvent::Tell(format!("{who} takes no words at its start: what it is to do is copied")));
        }
        if let Some(words) = whole {
            cx.emit(WorkspaceEvent::Tell(words));
        }
        cx.notify();
    }

    // ---- taking a task away -------------------------------------------------

    /// Opens the question for the task that the tab in front is in: how it stands is looked at first, away from the window.
    pub(super) fn open_archive_task(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(here) = self.task_here(cx) else {
            cx.emit(WorkspaceEvent::Tell("This tab is not in a task that Cursio made.".to_string()));
            return;
        };
        // The question takes the place of a sheet that is open: what was typed in the sheet is kept for the next one.
        self.keep_draft(cx);
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let root = here.root.clone();
        let work = cx.spawn(async move |this, cx| {
            let standing = cx
                .background_executor()
                .spawn(async move {
                    let looked = worktree::archive(&root, &root, Mode::Check)?;
                    let main = worktree::list(&root)?.into_iter().next().map(|entry| entry.path);
                    Ok::<_, String>((looked.state, main))
                })
                .await;
            let _ = this.update(cx, |this, cx| this.task_standing(standing, cx));
        });
        // What the Board read of the task's pull request is what the question goes by when git alone would be alarmed by a squash merge.
        let merged_pr = self.board_merged_pull(&here.root, here.branch.as_deref());
        // How much room the Worktree takes is measured away from the window, for this sheet (`clear_build.rs`).
        let sized = here.root.clone();
        self.task =
            Some(Dialog::Archive(Box::new(ArchiveTask { here, standing: None, working: false, problem: None, focus, work: Some(work), merged_pr })));
        self.build_for_sheet(&sized, cx);
        cx.notify();
    }

    /// Git has said how the task stands.
    fn task_standing(&mut self, standing: Result<(worktree::State, Option<PathBuf>), String>, cx: &mut Context<Self>) {
        if let Some(Dialog::Archive(ask)) = &mut self.task {
            ask.standing = Some(standing);
            ask.work = None;
            // The button that fits what was found is Archive or Archive Anyway: the name of the other is not to be
            // left behind, where a script (or a click by name) would take it for a button that is there.
            probe::forget_named("task-archive-");
            cx.notify();
        }
    }

    /// Takes the task away. When something would be lost it is only done with `force`, which is a button of its own.
    ///
    /// The panes that work in the folder go FIRST, and git is asked for the folder after, away from the window and once what the panes ran
    /// has ended (`PANES_END_WITHIN`): the question says that an agent that works in the task "will be stopped", and an agent that is alive
    /// writes into a folder that git is taking away (`git worktree remove` fails on one that is not empty, or leaves one half done). Where git
    /// then refuses, the question stays with its words and its button, and the tabs that were closed are not brought back: the task is
    /// still there as a folder and a branch, and a tab opened in its folder asks again.
    pub(super) fn archive_task_now(&mut self, force: bool, window: &mut Window, cx: &mut Context<Self>) {
        // The build output is being taken out of the Worktree: it is not taken away from under that (the button is dim, and so is the key).
        if self.build.busy() {
            return;
        }
        let Some(Dialog::Archive(ask)) = &mut self.task else {
            return;
        };
        let (state, main) = match &ask.standing {
            Some(Ok((state, main))) if !ask.working => (state.clone(), main.clone()),
            _ => return,
        };
        if sheet::archive_risky(&state, ask.merged_pr) && !force {
            return;
        }
        let (root, name) = (ask.here.root.clone(), ask.here.name.clone());
        let mode = sheet::archive_mode(force, &state, ask.merged_pr);
        // Without `force` and with commits that no remote has, the pull request is merged (else the question would have been the red one), and
        // `Mode::Force` is what lets the worktree go. It takes what is not committed too, so it is looked at again at the moment of the removal.
        let looked_again = !force && mode == Mode::Force;
        ask.working = true;
        ask.problem = None;
        let held = ask.focus.clone();
        let running = self.close_tabs_in(&root, main, window, cx);
        // Closing a pane gives the keyboard to the pane in front: the question keeps it, for the Escape and the Enter after a refusal.
        window.focus(&held, cx);
        let work = cx.spawn_in(window, async move |this, cx| {
            let from = root.clone();
            let done = cx
                .background_executor()
                .spawn(async move {
                    // The programs of the panes were told to end when the panes were closed: git is asked when they have, or when they will not.
                    worktree::wait_gone(&running, PANES_END_WITHIN);
                    if looked_again && worktree::archive(&from, &from, Mode::Check)?.state.changed > 0 {
                        return Err("files in it changed since the question was asked: look at it again".to_string());
                    }
                    worktree::archive(&from, &from, mode)
                })
                .await;
            let _ = this.update_in(cx, |this, window, cx| this.task_archived(done, &name, window, cx));
        });
        if let Some(Dialog::Archive(ask)) = &mut self.task {
            ask.work = Some(work);
        }
        cx.notify();
    }

    /// The task is gone, or git would not: then the question stays, and says why. The panes were closed before git was asked.
    fn task_archived(&mut self, done: Result<worktree::Archived, String>, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        let problem = match done {
            Ok(done) if done.removed => {
                self.task = None;
                probe::forget_named("task-");
                // The keyboard goes to the pane in front, as it did when the tabs were closed after the removal: an overview that was up is
                // left, as it was, and not given the keyboard back as Escape does (`keyboard_after_form`).
                self.focus_current(window, cx);
                let told = match (&done.state.branch, done.branch_deleted) {
                    (Some(branch), true) => format!("{name} was archived, and its branch {branch} with it: it was merged."),
                    (Some(branch), false) => format!("{name} was archived. Its branch {branch} is kept, with its commits."),
                    (None, _) => format!("{name} was archived."),
                };
                cx.emit(WorkspaceEvent::Tell(told));
                cx.notify();
                return;
            }
            Ok(done) => done.kept.unwrap_or_else(|| "it was not taken away".to_string()),
            Err(problem) => problem,
        };
        if let Some(Dialog::Archive(ask)) = &mut self.task {
            ask.working = false;
            ask.work = None;
            ask.problem = Some(sentence(&problem));
        }
        cx.notify();
    }

    // ---- the worktree that a cancelled task leaves --------------------------

    /// Remove worktree, on the line that says a cancelled task left one: the removal that Archive Task makes, with the same guard (the
    /// backend looks first, and what would be lost is not taken away), made away from the window. The line says that it is being done,
    /// and then what came of it.
    pub(super) fn remove_kept_worktree(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        self.notice("Removing the worktree\u{2026}", false, cx);
        cx.spawn(async move |this, cx| {
            let done = cx.background_executor().spawn(async move { worktree::archive(&path, &path, Mode::Remove) }).await;
            let _ = this.update(cx, |this, cx| this.kept_worktree_removed(done, cx));
        })
        .detach();
    }

    /// The removal is over: the worktree is gone, or it stays and the line says why.
    fn kept_worktree_removed(&mut self, done: Result<worktree::Archived, String>, cx: &mut Context<Self>) {
        match done {
            Ok(done) if done.removed => self.notice("Worktree removed", false, cx),
            Ok(done) => self.notice(kept_words(&done.state, done.kept.as_deref()), true, cx),
            Err(problem) => self.notice(format!("The worktree was not removed: {problem}"), true, cx),
        }
    }

    /// The panes that have their shell in the folder of a task that is being taken away are closed, and a tab goes when none of its panes is
    /// left: a split keeps the panes that are somewhere else, and a pinned tab that would be left with none asks, as it
    /// does when it is closed by hand. When every tab goes, a tab in the project is opened first, so that the window is not
    /// left with none. Gives the programs that the closed panes ran, as they were when they were closed (`programs_of`), for the removal
    /// to wait for.
    fn close_tabs_in(&mut self, root: &Path, main: Option<PathBuf>, window: &mut Window, cx: &mut Context<Self>) -> Vec<u32> {
        let inside: HashSet<PaneId> = self
            .panes
            .iter()
            .filter(|(_, pane)| pane.terminal.read(cx).cwd.as_deref().is_some_and(|cwd| cwd.starts_with(root)))
            .map(|(id, _)| *id)
            .collect();
        let tabs: Vec<(u64, bool, Vec<PaneId>)> = self.tabs.iter().map(|tab| (tab.id, tab.pinned, self.float.panes(tab))).collect();
        let closing = closing_in(&tabs, &inside);
        if closing.tabs_gone >= self.tabs.len() {
            let project = main.filter(|folder| folder.is_dir()).or_else(|| root.parent().map(Path::to_path_buf));
            self.open_tab(project, None, window, cx);
        }
        let running = self.programs_of(&closing.panes, cx);
        for pane in closing.panes {
            self.close_pane_by_id(pane, window, cx);
        }
        for id in closing.asked {
            if let Some(ix) = self.tabs.iter().position(|tab| tab.id == id) {
                self.request_close_tab(ix, window, cx);
            }
        }
        running
    }

    /// What the panes `ids` run, as it is now: each pane's own program (its shell, which the server named when this window looked at the
    /// pane) and what that started. A pane that has ended has none, and a number from another computer is no process here, so a pane on
    /// another computer has none either. It is read BEFORE the panes are closed: closing one makes the server forget it.
    fn programs_of(&self, ids: &[PaneId], cx: &gpui_kit::App) -> Vec<u32> {
        if self.machine.is_some() {
            return Vec::new();
        }
        let mut programs = Vec::new();
        for id in ids {
            let Some(pane) = self.panes.get(id) else { continue };
            let terminal = pane.terminal.read(cx);
            if terminal.exited.is_some() || terminal.lost {
                continue;
            }
            let shell = self.session.shell_pid(*id).or_else(|| self.session.panes().iter().find(|info| info.id == *id).map(|info| info.pid));
            let Some(shell) = shell.filter(|pid| *pid > 1) else { continue };
            programs.push(shell);
            if let Ok(shell) = crate::os_process::Pid::try_from(shell) {
                programs.extend(crate::procinfo::child_tree(shell));
            }
        }
        programs
    }

    /// Whether an agent is at work in a pane that has its shell in the folder of a task: what taking the task away cuts
    /// short. The same as the badges of the panes say: a conversation that has a turn going, an agent that says it is working
    /// or waiting, or one whose screen shows it.
    fn task_agent_working(&self, root: &Path, cx: &gpui_kit::App) -> bool {
        self.panes.values().any(|pane| {
            let terminal = pane.terminal.read(cx);
            terminal.exited.is_none()
                && !terminal.lost
                && terminal.cwd.as_deref().is_some_and(|cwd| cwd.starts_with(root))
                && (terminal.chat().is_some_and(|chat| chat.working.is_some())
                    || terminal.status.as_ref().is_some_and(|status| matches!(status.state, AgentState::Working | AgentState::Waiting))
                    || pane.seen.is_some())
        })
    }

    /// The scheme changed while the form is open, as the system's light and dark can do by themselves: the field of
    /// the name is the one part of it that holds its colours.
    pub(super) fn task_dress(&mut self, cx: &mut Context<Self>) {
        let theme = self.theme;
        if let Some(Dialog::New(form)) = &self.task {
            form.name.update(cx, |field, cx| field.set_theme(theme, cx));
        }
    }

    // ---- for a script ---------------------------------------------------------

    /// What the form says, for a script: what is typed and chosen, the words of the card, the lines under it, and what is being done.
    pub(super) fn task_report(&self, cx: &gpui_kit::App) -> String {
        let said = |lines: Vec<(String, Line)>| lines.into_iter().map(|(words, _)| format!("    {words}\n")).collect::<String>();
        match &self.task {
            None => String::new(),
            Some(Dialog::New(form)) => {
                let prompt = form.prompt.read(cx).value().to_string();
                let typed = form.name.read(cx).text().to_string();
                // The card's own words, read from what the card draws: its title, its button, and the sentence under its row.
                let (story_parts, _) = self.task_card_story(form, &prompt);
                // Why the card offers no worktree, when it says so under its sentence.
                let why = no_worktree_why(&form.project).map(|words| format!("    why no worktree: {words}\n")).unwrap_or_default();
                format!(
                    "task form: prompt {prompt:?}, name {:?}, agent {}, from {}, {}{}{}\n    title: New task, {}\n    button: {}\n    sentence: {}\n{why}{}",
                    self.task_name_for(form, &prompt, &typed),
                    form.agent.and_then(|ix| form.agents.get(ix)).map_or("none", |agent| agent.name.as_str()),
                    form.bases.get(form.base).map_or("(not known yet)", String::as_str),
                    if form.copy { "in a copy" } else { "in the folder itself" },
                    form.making.as_ref().map(|words| format!(", doing: {words}")).unwrap_or_default(),
                    form.problem.as_ref().map(|problem| format!(", problem: {problem}")).unwrap_or_default(),
                    self.task_card_project(form),
                    self.task_card_button(form),
                    spans(&story_parts).0,
                    said(self.new_task_lines(form, &prompt, &typed)),
                )
            }
            Some(Dialog::Archive(ask)) => {
                let (lines, risky) = self.archive_task_lines(ask, cx);
                format!(
                    "task archive: {}{}{}{}\n{}{}    button: {}\n",
                    ask.here.name,
                    if risky { ", something would be lost" } else { "" },
                    ask.merged_pr.map(|number| format!(", merged as #{number}")).unwrap_or_default(),
                    ask.problem.as_ref().map(|problem| format!(", problem: {problem}")).unwrap_or_default(),
                    said(lines),
                    self.build_report(&ask.here.root),
                    sheet::archive_button(risky, ask.working),
                )
            }
            Some(Dialog::Merge(ask)) => {
                let sheet = self.merge_task_view(ask);
                format!(
                    "task merge: {}, {}{}{}\n    title: {}\n{}    button: {}\n",
                    ask.here.name,
                    if sheet.ready { "ready" } else { "held" },
                    if ask.working { ", merging" } else { "" },
                    ask.problem.as_ref().map(|problem| format!(", problem: {problem}")).unwrap_or_default(),
                    sheet.title,
                    said(sheet.lines),
                    sheet.button,
                )
            }
            Some(Dialog::Cleanup(sheet)) => self.cleanup_report(sheet),
        }
    }

    // ---- keys ---------------------------------------------------------------

    /// Enter does what the form is for, and Escape puts it away. A task that would lose work is not archived by Enter: it
    /// has a button that says so.
    fn task_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        match (&self.task, event.keystroke.key.as_str()) {
            // A list that is open is put away first: the card stays, as it would for a menu.
            (Some(Dialog::New(form)), "escape") if form.menu.is_some() => {
                cx.stop_propagation();
                self.task_close_menu(cx);
            }
            // The second question of the branches goes back to the list, and the list is what puts the sheet away.
            (Some(Dialog::Cleanup(sheet)), "escape") if sheet.asks_again() => {
                cx.stop_propagation();
                self.cleanup_back(window, cx);
            }
            (Some(_), "escape") => {
                cx.stop_propagation();
                self.cancel_task(window, cx);
            }
            // The prompt takes Return as a line break: the sheet is sent by Command-Return (the prompt says so itself) or by Return
            // in the name that Details has.
            (Some(Dialog::New(form)), "enter")
                if event.keystroke.modifiers.secondary(cx) || form.name.read(cx).focus.is_focused(window) =>
            {
                cx.stop_propagation();
                self.create_task(window, cx);
            }
            (Some(Dialog::Archive(_)), "enter") => {
                cx.stop_propagation();
                self.archive_task_now(false, window, cx);
            }
            // Enter is the sheet's own `Merge into main` and no more: `merge_now` does nothing while the sheet is still looking, holds the
            // merge back, or waits for GitHub.
            (Some(Dialog::Merge(_)), "enter") => {
                cx.stop_propagation();
                self.merge_now(window, cx);
            }
            // The list of branches: Enter is the sheet's own button (the second question comes first where a ticked branch needs it), the
            // arrows walk the rows and the space bar ticks the row they are on.
            (Some(Dialog::Cleanup(_)), "enter") => {
                cx.stop_propagation();
                self.cleanup_press(window, cx);
            }
            (Some(Dialog::Cleanup(_)), "up" | "down") => {
                cx.stop_propagation();
                self.cleanup_step(event.keystroke.key == "down", cx);
            }
            (Some(Dialog::Cleanup(_)), "space") => {
                cx.stop_propagation();
                self.cleanup_toggle_at_cursor(cx);
            }
            _ => {}
        }
    }

    // ---- what is drawn ------------------------------------------------------

    /// The form or the question, over the whole window, when there is one.
    pub(super) fn render_task(&self, window: &mut Window, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let theme = self.theme;
        // The sheet holds Tab (`focus_trap`): its stops go round, and the stops of the window behind it, which nobody can see, are never reached.
        let (body, held) = match self.task.as_ref()? {
            Dialog::New(form) => (self.new_task_body(form, window, cx), form.stops.sheet.clone()),
            Dialog::Archive(ask) => (self.archive_task_body(ask, cx), ask.focus.clone()),
            Dialog::Merge(ask) => (self.merge_task_body(ask, cx), ask.focus.clone()),
            Dialog::Cleanup(sheet) => (self.cleanup_task_body(sheet, window, cx), sheet.focus.clone()),
        };
        let viewport = crate::scale::viewport(window);
        Some(
            div()
                .id("task-dialog")
                .focus_trap("task-trap", &held)
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .occlude()
                .flex()
                .justify_center()
                .items_start()
                .pt(px(card_top(f32::from(viewport.height))))
                .bg(theme.scrim)
                .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| this.task_key(event, window, cx)))
                // A click beside the card puts it away, as it does the palette (and not while something is being done). The root of the sheet
                // tracks a focus handle (`focus_trap`), and GPUI gives the focus to such an element after the element's own listeners have
                // run: without `prevent_default` the keyboard that `close_task` has put back into the window would go into the handle of the
                // sheet that is gone, and no shortcut would work until the next click on a pane.
                .on_mouse_down(MouseButton::Left, cx.listener(|this, _: &MouseDownEvent, window, cx| {
                    window.prevent_default();
                    this.close_task(window, cx);
                }))
                .child(widgets::arrive(
                    div()
                        .w(px(TASK_WIDTH))
                        .max_w(gpui_kit::relative(0.94))
                        .on_mouse_down(MouseButton::Left, |_: &MouseDownEvent, _, cx| cx.stop_propagation())
                        .child(body),
                    "task-card",
                ))
                .into_any_element(),
        )
    }
}

/// What taking the folder of a task away does to the tabs: the panes that go, the pinned tabs that are asked about
/// instead, and how many tabs go whole.
#[derive(Debug, Default, PartialEq, Eq)]
struct Closing {
    panes: Vec<PaneId>,
    asked: Vec<u64>,
    tabs_gone: usize,
}

/// Of the tabs (id, whether pinned, its panes) and the panes that have their shell in the folder: the panes of the folder
/// go and no others; a tab whose every pane is one of them goes with the last (and counts as gone), unless it is pinned,
/// which is asked about and stays.
fn closing_in(tabs: &[(u64, bool, Vec<PaneId>)], inside: &HashSet<PaneId>) -> Closing {
    let mut closing = Closing::default();
    for (id, pinned, leaves) in tabs {
        let here: Vec<PaneId> = leaves.iter().copied().filter(|pane| inside.contains(pane)).collect();
        if here.is_empty() {
            continue;
        }
        let whole = here.len() == leaves.len();
        if whole && *pinned {
            closing.asked.push(*id);
            continue;
        }
        if whole {
            closing.tabs_gone += 1;
        }
        closing.panes.extend(here);
    }
    closing
}

/// What stays of a worktree that was not taken away, and why, in one line: the files that are not committed are named (the first few,
/// the rest counted), and the commits that only the worktree has are counted. When neither is the reason (a worktree that is locked),
/// what the backend said is said as it was.
fn kept_words(state: &worktree::State, why: Option<&str>) -> String {
    let mut reasons: Vec<String> = Vec::new();
    if state.changed > 0 {
        let shown: Vec<&str> = state.files.iter().take(3).map(String::as_str).collect();
        let more = state.changed.saturating_sub(shown.len());
        let names = match (shown.as_slice(), more) {
            ([], _) => format!("{} files", crate::diff::thousands(state.changed)),
            ([one], 0) => (*one).to_string(),
            ([first, last], 0) => format!("{first} and {last}"),
            ([first, second, last], 0) => format!("{first}, {second} and {last}"),
            (shown, more) => format!("{} and {} more", shown.join(", "), crate::diff::thousands(more)),
        };
        reasons.push(format!("{names} {} not committed", if state.changed == 1 { "is" } else { "are" }));
    }
    if state.alone > 0 {
        let commits = if state.alone == 1 { "1 commit".to_string() } else { format!("{} commits", state.alone) };
        reasons.push(format!("it has {commits} that no other branch has"));
    }
    if reasons.is_empty() {
        reasons.push(why.unwrap_or("it was not taken away").to_string());
    }
    format!("Worktree kept: {}", reasons.join(", and "))
}

/// How a line of a dialog is to be read.
#[derive(Clone, Copy)]
enum Line {
    Plain,
    Good,
    Warning,
    Bad,
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn taking_a_task_away_closes_its_panes_and_not_the_other_panes_of_a_split() {
        let inside: HashSet<PaneId> = [1, 3, 4, 5].into_iter().collect();
        let tabs = vec![
            (10, false, vec![1, 2]),
            (11, false, vec![3]),
            (12, true, vec![4]),
            (13, true, vec![5, 6]),
            (14, false, vec![7]),
        ];
        let closing = closing_in(&tabs, &inside);
        assert_eq!(closing.panes, vec![1, 3, 5], "pane 2 and pane 6 are somewhere else, and pane 7 is in a tab of its own");
        assert_eq!(closing.asked, vec![12], "the pinned tab that would be left with no pane is asked about, and stays");
        assert_eq!(closing.tabs_gone, 1, "only the tab whose every pane is in the folder goes whole");
        assert_eq!(closing_in(&tabs, &HashSet::new()), Closing::default(), "a folder with no pane in it closes nothing");
        // Every tab in the folder: all go, and the window is not left with none (the caller opens a tab first).
        let alone = closing_in(&[(1, false, vec![1]), (2, false, vec![2, 3])], &[1, 2, 3].into_iter().collect());
        assert_eq!((alone.tabs_gone, alone.panes), (2, vec![1, 2, 3]));
    }

    #[test]
    fn an_agent_that_takes_its_first_words_on_its_command_line_is_started_with_them_and_the_rest_as_they_are() {
        let sent = |command: &str, prompt: &str| start_line(command, prompt);
        // The words are quoted as the shell of the new tab quotes them (`view::shell_quote`): what the Unix column says is the single quotes of `sh`, and a Windows shell has its own
        // (PowerShell's are single too, `cmd`'s are double), so there the line is read with the spelling that `start_line` types.
        let said = |posix: &str, words: &str| if cfg!(unix) { posix.to_string() } else { crate::view::shell_quote(words).expect("words with no control character have a spelling") };
        assert_eq!(sent("claude", "fix the parser"), (format!("claude {}\r", said("'fix the parser'", "fix the parser")), true));
        assert_eq!(sent("/opt/bin/codex --model x", "add tests"), (format!("/opt/bin/codex --model x {}\r", said("'add tests'", "add tests")), true));
        assert_eq!(sent("omp", "fix it"), (format!("omp {}\r", said("'fix it'", "fix it")), true));
        assert_eq!(sent("pi", "fix it"), (format!("pi {}\r", said("'fix it'", "fix it")), true));
        assert_eq!(sent("opencode", "rename it"), (format!("opencode --prompt {}\r", said("'rename it'", "rename it")), true));
        assert_eq!(sent("gemini", "explain"), ("gemini -i explain\r".to_string(), true));
        // The words are one line: a line break is a blank, and a quote is quoted, in the way of the shell of the system (`'\''` for `sh`, `''` for PowerShell).
        let quoted = format!("claude {}\r", said("'fix the parser'\\''s tests'", "fix the parser's tests"));
        assert_eq!(sent("claude", "fix\n  the parser's tests"), (quoted, true));
        // An agent that is not known to take them, nothing to say, a dash in front and a control character are started as they are.
        assert_eq!(sent("aider", "fix it"), ("aider\r".to_string(), false));
        assert_eq!(sent("claude", "  \n "), ("claude\r".to_string(), false));
        assert_eq!(sent("claude", "-rf everything"), ("claude\r".to_string(), false));
        assert_eq!(sent("claude", "bell \u{7} rings"), ("claude\r".to_string(), false));
        assert_eq!(program_of("/usr/local/bin/claude --x"), "claude");
        assert_eq!(program_of(""), "");
    }

    #[cfg(unix)]
    #[test]
    fn long_words_go_by_a_file_that_the_shell_removes_and_short_ones_are_typed_as_they_were() {
        use std::os::unix::fs::PermissionsExt;
        let home = crate::testkit::scratch::Scratch::new("task_words_file");
        let dir = home.path().join("briefs");
        let files = |dir: &Path| -> Vec<PathBuf> { std::fs::read_dir(dir).map(|rows| rows.flatten().map(|row| row.path()).collect()).unwrap_or_default() };
        assert_eq!(start_line_by_file("claude", "fix the parser", Some(&dir), 1, "zsh"), start_line("claude", "fix the parser"));
        let nearly = "word ".repeat(190);
        assert_eq!(start_line_by_file("claude", &nearly, Some(&dir), 1, "zsh"), start_line("claude", &nearly), "{} bytes are typed", start_line("claude", &nearly).0.len());
        assert!(!dir.exists(), "words that are typed as they are write nothing");

        // The words of the dialog's own size (2.7 KB, with line breaks): a short line and the words whole in a file only its owner reads.
        let long = "fix the parser,\n  then the lexer, then the tests that were left\n".repeat(50);
        let words = long.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(start_line("claude", &long).0.len() > crate::handoff::MOST_TYPED_LINE, "the line that was typed before is too long");
        let (line, sent) = start_line_by_file("claude", &long, Some(&dir), 1_793_000_000, "zsh");
        let kept = files(&dir);
        assert_eq!(kept.len(), 1, "{kept:?}");
        assert!(sent, "the words went");
        assert_eq!(line, format!("{}\r", crate::handoff::start_line_from_file("claude", &kept[0], crate::handoff::FileReader::Posix).unwrap()));
        assert!(line.len() < 512 && !line.contains('\n') && line.ends_with('\r'), "one short line that is run: {} bytes", line.len());
        assert_eq!(std::fs::read_to_string(&kept[0]).unwrap(), words, "the words that were typed before, whole");
        assert_eq!(std::fs::metadata(&kept[0]).unwrap().permissions().mode() & 0o777, 0o600);
        assert!(kept[0].file_name().unwrap().to_string_lossy().ends_with("-new-task-to-claude.md"), "{kept:?}");

        // A window of a Computer (no folder) types them whole; words that are not sent, and an agent that takes none, write nothing.
        assert_eq!(start_line_by_file("claude", &long, None, 1, "zsh"), start_line("claude", &long));
        let other = home.path().join("other");
        assert_eq!(start_line_by_file("aider", &long, Some(&other), 1, "zsh"), ("aider\r".to_string(), false));
        assert_eq!(start_line_by_file("claude", &format!("-{long}"), Some(&other), 1, "zsh"), ("claude\r".to_string(), false));
        assert_eq!(start_line_by_file("claude", &format!("{long}\u{7}"), Some(&other), 1, "zsh"), ("claude\r".to_string(), false));
        assert!(!other.exists());
        // A shell that has no line to read a file with is typed the words whole, and no file is written for it (b913).
        assert_eq!(start_line_by_file("claude", &long, Some(&other), 1, "nu"), start_line("claude", &long));
        assert!(!other.exists());
    }

    #[test]
    fn words_are_typed_on_the_command_line_said_when_a_chat_is_up_or_copied() {
        let all = agents::candidates(&Config::default());
        let by = |name: &str| all.iter().find(|agent| agent.name == name).unwrap_or_else(|| panic!("{name}"));
        let omp_screen = by("omp").twin.as_deref().expect("omp terminal twin");
        assert_eq!(how_words_go(&by("Claude Code").command), Delivery::Typed);
        assert_eq!(how_words_go(omp_screen), Delivery::Typed);
        assert_eq!(agents::form_of(&by("omp").command), Form::Chat);
        assert_eq!(how_words_go(&by("omp").command), Delivery::WhenUp);
        assert_eq!(agents::form_of(&by("dsh").command), Form::Chat);
        assert_eq!(how_words_go(&by("dsh").command), Delivery::WhenUp);
        for command in all.iter().flat_map(|agent| [Some(agent.command.as_str()), agent.twin.as_deref()]).flatten() {
            if agents::form_of(command) == Form::Chat {
                assert_eq!(how_words_go(command), Delivery::WhenUp, "{command}");
            }
        }
        assert_eq!(how_words_go(&by("Aider").command), Delivery::Copied);
    }

    #[test]
    fn what_the_backend_says_in_lower_case_is_said_as_a_sentence() {
        assert_eq!(sentence("a task needs a name"), "A task needs a name.");
        assert_eq!(sentence("é"), "É.");
        assert_eq!(sentence(""), "");
    }

    /// How a worktree stands that has this much in it: the files not committed (named as the backend names them) and the commits that
    /// no other branch has.
    fn left(changed: usize, files: &[&str], alone: usize) -> worktree::State {
        worktree::State { changed, files: files.iter().map(|name| name.to_string()).collect(), alone, ..Default::default() }
    }

    /// A form with these words in it, and nothing else chosen.
    fn draft(prompt: &str, name: &str) -> Draft {
        Draft {
            prompt: prompt.to_string(),
            name: name.to_string(),
            agent: None,
            repo: None,
            base: None,
            copy: true,
            copy_chosen: false,
            details: false,
        }
    }

    #[test]
    fn a_form_that_was_put_away_comes_back_once_in_the_project_it_was_opened_in_and_not_in_another() {
        let mut drafts = Drafts::default();
        let (alpha, beta) = (PathBuf::from("/p/alpha"), PathBuf::from("/p/beta"));
        let typed = Draft { agent: Some("Codex".to_string()), base: Some("dev".to_string()), details: true, ..draft("Implement the retry state machine", "retry") };
        drafts.keep(alpha.clone(), typed.clone());
        assert_eq!(drafts.take(&beta), None, "another project has none of it");
        assert_eq!(drafts.take(&alpha), Some(typed), "the words and what was chosen come back as they were");
        assert_eq!(drafts.take(&alpha), None, "it was taken: a form that is opened and started leaves nothing behind to come up again");
    }

    #[test]
    fn each_project_keeps_its_own_form_and_the_last_one_put_away_is_the_one_kept() {
        let mut drafts = Drafts::default();
        let (alpha, beta) = (PathBuf::from("/p/alpha"), PathBuf::from("/p/beta"));
        drafts.keep(alpha.clone(), draft("first words", ""));
        drafts.keep(beta.clone(), draft("words for beta", "beta-name"));
        drafts.keep(alpha.clone(), draft("second words", ""));
        assert_eq!(drafts.take(&alpha).map(|kept| kept.prompt), Some("second words".to_string()));
        assert_eq!(drafts.take(&beta).map(|kept| (kept.prompt, kept.name)), Some(("words for beta".to_string(), "beta-name".to_string())));
    }

    #[test]
    fn a_form_with_nothing_typed_keeps_nothing_and_clears_what_was_kept() {
        let mut drafts = Drafts::default();
        let alpha = PathBuf::from("/p/alpha");
        drafts.keep(alpha.clone(), draft("   \n ", " "));
        assert_eq!(drafts.take(&alpha), None, "blanks are nothing typed");
        // A person who cleared the words and put the form away meant to have none: what was kept before is not brought back.
        drafts.keep(alpha.clone(), draft("words", ""));
        drafts.keep(alpha.clone(), draft("", ""));
        assert_eq!(drafts.take(&alpha), None);
        // A name alone is something typed.
        drafts.keep(alpha.clone(), draft("", "only-a-name"));
        assert_eq!(drafts.take(&alpha).map(|kept| kept.name), Some("only-a-name".to_string()));
    }

    #[test]
    fn a_window_keeps_the_forms_of_the_last_few_projects_and_lets_the_oldest_go() {
        let mut drafts = Drafts::default();
        let project = |n: usize| PathBuf::from(format!("/p/{n}"));
        for n in 0..DRAFTS_KEPT + 3 {
            drafts.keep(project(n), draft(&format!("words {n}"), ""));
        }
        assert_eq!(drafts.0.len(), DRAFTS_KEPT);
        assert_eq!(drafts.take(&project(0)), None, "the oldest went");
        assert_eq!(drafts.take(&project(2)), None);
        assert_eq!(drafts.take(&project(3)).map(|kept| kept.prompt), Some("words 3".to_string()));
        assert_eq!(drafts.take(&project(DRAFTS_KEPT + 2)).map(|kept| kept.prompt), Some(format!("words {}", DRAFTS_KEPT + 2)));
    }

    #[test]
    fn a_worktree_that_stays_says_what_is_in_the_way_by_name_in_one_line() {
        assert_eq!(kept_words(&left(1, &["notes.txt"], 0), None), "Worktree kept: notes.txt is not committed");
        assert_eq!(kept_words(&left(2, &["a.txt", "b.txt"], 0), None), "Worktree kept: a.txt and b.txt are not committed");
        assert_eq!(kept_words(&left(3, &["a", "b", "c"], 0), None), "Worktree kept: a, b and c are not committed");
        // More than three: the first three are named and the rest counted, whatever the backend kept by name.
        let many: Vec<String> = (0..8).map(|n| format!("f{n}.rs")).collect();
        let names: Vec<&str> = many.iter().map(String::as_str).collect();
        assert_eq!(kept_words(&left(4, &names[..4], 0), None), "Worktree kept: f0.rs, f1.rs, f2.rs and 1 more are not committed");
        assert_eq!(kept_words(&left(11, &names, 0), None), "Worktree kept: f0.rs, f1.rs, f2.rs and 8 more are not committed");
        // A folder that is all new is one name, as git says it.
        assert_eq!(kept_words(&left(1, &["scratch/"], 0), None), "Worktree kept: scratch/ is not committed");
        // b205: the files that are counted, because none is named or because they are the rest, have their thousands told apart from 1,000.
        assert_eq!(kept_words(&left(1432, &[], 0), None), "Worktree kept: 1,432 files are not committed");
        assert_eq!(kept_words(&left(1432, &names, 0), None), "Worktree kept: f0.rs, f1.rs, f2.rs and 1,429 more are not committed");
        assert_eq!(kept_words(&left(999, &[], 0), None), "Worktree kept: 999 files are not committed");
        // Commits that only the worktree has, with or without files.
        assert_eq!(kept_words(&left(0, &[], 1), None), "Worktree kept: it has 1 commit that no other branch has");
        assert_eq!(kept_words(&left(0, &[], 3), None), "Worktree kept: it has 3 commits that no other branch has");
        assert_eq!(
            kept_words(&left(1, &["notes.txt"], 2), None),
            "Worktree kept: notes.txt is not committed, and it has 2 commits that no other branch has"
        );
    }

    #[test]
    fn what_the_backend_said_is_said_when_no_file_or_commit_is_the_reason() {
        let locked = "it is locked: unlock it with git first";
        assert_eq!(kept_words(&left(0, &[], 0), Some(locked)), format!("Worktree kept: {locked}"));
        assert_eq!(kept_words(&left(0, &[], 0), None), "Worktree kept: it was not taken away");
        // With a file in the way, that is the reason, and not what git added to it.
        assert_eq!(kept_words(&left(1, &["a"], 0), Some(locked)), "Worktree kept: a is not committed");
    }

    #[test]
    fn a_list_of_names_in_the_form_is_short_and_says_how_many_more_there_are() {
        let names = |count: usize| (0..count).map(|n| format!("f{n}")).collect::<Vec<_>>();
        assert_eq!(names_shown(&names(0)), "");
        assert_eq!(names_shown(&[".env".to_string()]), ".env", "the line a script looks for does not change");
        assert_eq!(names_shown(&names(6)), "f0, f1, f2, f3, f4, f5");
        assert_eq!(names_shown(&names(7)), "f0, f1, f2, f3, f4, f5 and 1 more");
        assert_eq!(names_shown(&names(128)), "f0, f1, f2, f3, f4, f5 and 122 more");
    }

    /// A sentence of the card as the one line a person reads.
    fn said(parts: &[(String, bool)]) -> String {
        parts.iter().map(|(words, _)| words.as_str()).collect()
    }

    /// The sentence in each of the states it can be in (a copy or the folder, asked or not, busy or not), for the tests that
    /// look at all of them.
    fn every_story(project: &str, base: &str, agent: &str) -> Vec<Vec<(String, bool)>> {
        let mut all = Vec::new();
        for copy in [true, false] {
            for asked in [true, false] {
                for busy in [true, false] {
                    all.push(story(copy, project, base, agent, asked, busy));
                }
            }
        }
        all
    }

    #[test]
    fn the_sentence_says_what_start_will_do_in_each_state() {
        let say = |copy: bool, agent: &str, asked: bool, busy: bool| said(&story(copy, "alpha", "main", agent, asked, busy));
        assert_eq!(say(true, "Codex", true, false), "Makes a worktree of alpha from main and opens Codex in it");
        assert_eq!(
            say(true, "Claude Code", false, false),
            "Makes a worktree of alpha from main and opens Claude Code, with nothing asked yet"
        );
        let folder = "Opens Codex in alpha itself, with no worktree: what it changes lands in your folder";
        assert_eq!(say(false, "Codex", true, false), folder);
        assert_eq!(say(false, "Codex", false, false), folder, "no worktree says the same with or without words");
        let busy = "Codex opens in a new tab as soon as the worktree of alpha is ready";
        assert_eq!(say(true, "Codex", true, true), busy);
        assert_eq!(say(true, "Codex", false, true), busy, "once it is made, what was asked does not matter");
    }

    #[test]
    fn with_no_agent_found_the_sentence_says_a_shell_opens() {
        let say = |copy: bool, asked: bool, busy: bool| said(&story(copy, "alpha", "main", "", asked, busy));
        assert_eq!(say(true, true, false), "Makes a worktree of alpha from main and opens a shell in it");
        assert_eq!(say(true, false, false), "Makes a worktree of alpha from main and opens a shell in it", "a shell is asked nothing");
        assert_eq!(say(false, false, false), "Opens a shell in alpha itself, with no worktree: what it changes lands in your folder");
        assert_eq!(say(true, true, true), "A shell opens in a new tab as soon as the worktree of alpha is ready");
    }

    #[test]
    fn the_names_in_the_sentence_are_the_project_the_branch_and_the_agent_as_they_were_given() {
        let parts = story(true, "alpha", "main", "Codex", true, false);
        let names: Vec<&str> = parts.iter().filter(|(_, name)| *name).map(|(words, _)| words.as_str()).collect();
        assert_eq!(names, ["alpha", "main", "Codex"]);
        let folder = story(false, "alpha", "main", "Codex", true, false);
        let names: Vec<&str> = folder.iter().filter(|(_, name)| *name).map(|(words, _)| words.as_str()).collect();
        assert_eq!(names, ["Codex", "alpha"], "no copy has no branch in it");
        // A quote, letters that are not Latin and a blank are kept as they were, and each stays one name.
        let (project, base, agent) = ("it's \"mine\" проект", "feature/日本語", "Cursor Agent");
        for parts in every_story(project, base, agent) {
            let line = said(&parts);
            for (words, name) in &parts {
                assert!(!words.is_empty(), "no empty part: {line}");
                if *name {
                    assert!([project, base, agent].contains(&words.as_str()), "{words:?} in {line}");
                } else {
                    assert!(![project, base, agent].iter().any(|given| words.contains(given)), "{words:?} in {line}");
                }
            }
        }
        let line = said(&story(true, project, base, agent, true, false));
        assert_eq!(line, format!("Makes a worktree of {project} from {base} and opens {agent} in it"));
    }

    #[test]
    fn the_names_are_found_in_the_sentence_by_bytes_not_by_letters() {
        let (project, base, agent) = ("проект «ё»", "feature/日本語", "Cursor Agent");
        for parts in every_story(project, base, agent) {
            let (line, names) = spans(&parts);
            assert_eq!(line, said(&parts));
            let found: Vec<&str> = names.iter().map(|range| &line[range.clone()]).collect();
            let given: Vec<&str> = parts.iter().filter(|(_, name)| *name).map(|(words, _)| words.as_str()).collect();
            assert_eq!(found, given, "{line}");
            assert!(names.windows(2).all(|pair| pair[0].end <= pair[1].start), "in order, and apart: {names:?}");
        }
        assert_eq!(spans(&[]), (String::new(), Vec::new()));
    }

    #[test]
    fn no_sentence_ends_in_a_full_stop_or_says_a_word_the_window_does_not() {
        let banned = ["hook", "hooks", "acp", "cow", "pty", "stand-in", "stand-ins"];
        for agent in ["Claude Code", ""] {
            for parts in every_story("alpha", "main", agent) {
                let line = said(&parts);
                assert!(!line.ends_with('.'), "a line of its own has no full stop: {line}");
                assert!(!line.contains(". "), "one sentence, not two: {line}");
                assert_eq!(line.chars().next().map(char::is_uppercase), Some(true), "sentence case: {line}");
                let lower = line.to_lowercase();
                for piece in lower.split(|ch: char| !(ch.is_alphanumeric() || ch == '-')) {
                    assert!(!banned.contains(&piece), "{piece:?} is not said to a person: {line}");
                }
            }
        }
    }

    #[test]
    fn at_the_longest_plausible_names_the_sentence_is_two_lines_at_most() {
        // 90 characters a line is what 528 points (the card, less its padding) hold at 12.5 points.
        let (project, base, agent) = ("cursio-desktop-client-ui", "feature/retry-backoff-v2", "GitHub Copilot");
        assert_eq!((project.chars().count(), base.chars().count()), (24, 24));
        for parts in every_story(project, base, agent) {
            let line = said(&parts);
            assert!(line.chars().count() <= 2 * 90, "{} characters: {line}", line.chars().count());
        }
    }

    #[test]
    fn the_button_says_start_task_and_after_a_failure_that_it_tries_again() {
        assert_eq!(start_words(false), "Start task");
        assert_eq!(start_words(true), controls::RETRY);
        assert_eq!(controls::RETRY, "Try again");
    }

    #[test]
    fn the_project_is_called_by_its_main_folder_then_its_repository_then_the_folder_it_was_opened_in() {
        let repos = vec![PathBuf::from("/home/me/alpha"), PathBuf::from("/srv/git/beta.git")];
        let (main, folder) = (Path::new("/home/me/proj"), Path::new("/home/me/proj/src"));
        assert_eq!(project_name(Some(main), &repos, Some(0), folder), "proj", "git says where the project is");
        assert_eq!(project_name(None, &repos, Some(1), folder), "beta", "a bare repository is called by its name, not its suffix");
        assert_eq!(project_name(None, &repos, Some(0), folder), "alpha");
        assert_eq!(project_name(None, &repos, None, folder), "src", "no repository: the folder it was opened in");
        assert_eq!(project_name(None, &repos, Some(9), folder), "src", "a choice that is gone is not a name");
        assert_eq!(project_name(None, &[], None, Path::new("/")), "/");
    }

    #[test]
    fn the_card_ends_inside_the_window_and_one_that_fits_is_left_alone() {
        for height in [360.0, 400.0, 600.0, 836.0, 1400.0] {
            assert!(card_top(height) + card_room(height) <= height, "at {height} the card ends inside the window");
            assert!(card_room(height) >= CARD_LEAST);
        }
        // The smallest window: 12 per cent of 360 is 43.2 under the top, and the margin at the foot is 16.
        assert!((card_room(360.0) - 300.8).abs() < 0.01, "{}", card_room(360.0));
        // A window of an ordinary size has room for a card with everything open, so nothing is cut or scrolled there.
        assert!(card_room(836.0) > 600.0);
        assert_eq!(card_room(100.0), CARD_LEAST, "a window too small for it still keeps the head and a few lines");
    }

    #[test]
    fn the_arrows_move_in_a_list_and_stop_at_its_ends() {
        assert_eq!(moved(0, 1, 3), 1);
        assert_eq!(moved(2, 1, 3), 2, "the last row stays the last");
        assert_eq!(moved(0, -1, 3), 0, "the first row stays the first");
        assert_eq!(moved(1, -1, 3), 0);
        assert_eq!(moved(0, 1, 0), 0, "a list with no row has none to go to");
        assert_eq!(moved(5, 1, 3), 2, "a place that is past the end is brought back to it");
    }

    #[test]
    fn each_stop_of_the_keyboard_is_in_the_part_of_the_card_that_is_scrolled_to_for_it() {
        let table = [
            (Stop::Prompt, 0),
            (Stop::Agent, 1),
            (Stop::Place, 1),
            (Stop::Details, 2),
            (Stop::Name, 3),
            (Stop::Base, 3),
            (Stop::Start, 1),
        ];
        for (stop, part) in table {
            assert_eq!(stop.part(), part, "{stop:?}");
        }
    }

    fn project(unborn: bool, branches: &[&str]) -> worktree::Project {
        worktree::Project {
            top: PathBuf::from("/p"),
            main: PathBuf::from("/p"),
            branch: Some("main".to_string()),
            branches: branches.iter().map(|branch| branch.to_string()).collect(),
            carry: Vec::new(),
            caches: Vec::new(),
            include_folders: Vec::new(),
            cow: None,
            setup: None,
            trouble: None,
            unborn,
        }
    }

    #[test]
    fn a_project_with_no_commit_starts_in_this_folder_whatever_was_chosen_before() {
        let with: Result<worktree::Project, String> = Ok(project(false, &["main"]));
        let none: Result<worktree::Project, String> = Ok(project(true, &[]));
        let not_git: Result<worktree::Project, String> = Err("not a repository".to_string());
        assert!(copy_after_look(&with, None), "a project is for a worktree unless the person chose the folder");
        assert!(!copy_after_look(&with, Some(false)), "the person's own choice stays");
        assert!(copy_after_look(&with, Some(true)));
        assert!(!copy_after_look(&not_git, None), "no repository: the folder itself");
        assert!(!copy_after_look(&none, None), "no commit: the folder itself");
        assert!(!copy_after_look(&none, Some(true)), "a form that was put away with a worktree chosen has none to have now");
        assert_eq!(
            no_worktree_why(&Some(none.clone())).as_deref(),
            Some("This folder has no commits yet, so a worktree cannot be made."),
            "the one line the card says"
        );
        assert_eq!(no_worktree_why(&Some(with)), None, "a project that can make one says nothing");
        assert_eq!(no_worktree_why(&Some(not_git)), None, "a folder that is no repository has its own words");
        assert_eq!(no_worktree_why(&None), None, "nothing is said before git has looked");
    }

    #[test]
    fn a_branch_that_has_no_commit_is_not_offered_to_make_a_task_from() {
        let mut one = project(false, &["main", "feature-x"]);
        one.branch = Some("feature-x".to_string());
        assert_eq!(bases_of(&one), ["feature-x", "main"], "the branch that is checked out comes first");
        let mut begun = project(true, &["main"]);
        begun.branch = Some("new".to_string());
        assert_eq!(bases_of(&begun), ["main"], "a branch that was begun with nothing committed has nothing to start from");
        assert!(bases_of(&project(true, &[])).is_empty());
    }

    #[test]
    fn a_list_that_is_put_away_forgets_its_rows_and_never_its_button() {
        // `forget_named` takes every name that begins with what it is given: the rows of a list go from a script's `controls`, and the
        // button that opened it is still drawn there.
        let table = [
            (Menu::Agent, "task-agent", "task-agent-claude-code"),
            (Menu::Project, "task-project", "task-repo-cursio"),
            (Menu::Base, "task-base", "task-base-feature-x"),
        ];
        for (menu, button, row) in table {
            assert!(row.starts_with(menu.rows()), "{row} is a row of the list that {button} opens");
            assert!(!button.starts_with(menu.rows()), "{button} would go with the rows of its list");
        }
    }
}
