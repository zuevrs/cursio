//! What the card of a new task and the question of an archive look like: one panel that floats (the frame of a card of the calm way,
//! `design::card`: its corner, its tone and its one ring, no stroke of its own; the padding of a sheet). The card has a head (its
//! title, the project it is for, and a cross), the prompt first (a large well that has the keyboard), one row of what else is chosen
//! (the agent, a copy or this folder) with the card's foot at its right end (Start task), one sentence of what Start will do, and
//! "Details" closed under it, which holds everything git. While the copy is made the foot keeps its place and holds what says so, with
//! Cancel beside it; what went wrong is one line over the row.

use super::*;
// The anatomy of a card (its numbers, its frame, its head and its foot). `card` is already a module of `workspace`, the two panels.
use crate::design::card as anatomy;
use crate::design::{self, Surface, Tone};
use gpui_kit::component::input::Textarea;
use gpui_kit::{Div, Stateful};

mod cleanup;
mod merge;

pub(in crate::workspace) use cleanup::CleanSheet;

/// How high the well of the prompt is at the least: three lines of it.
const PROMPT_ROOM: f32 = 92.0;

/// The panel that the sheet and the question are in: the frame of a sheet (`design::card::sheet_frame`: the corner of a card, the fill of what
/// floats with the far shadow of a sheet, and the one ring that is its edge) with the padding of a sheet all round and `MD` between its parts. It does not
/// clip: what opens under a button in the sheet is in the flow of the body that scrolls, and is reached by scrolling and not cut by an edge.
pub(super) fn panel(theme: &Theme) -> Div {
    anatomy::sheet_frame(theme).gap(px(controls::MD)).p(px(anatomy::SHEET_PAD))
}

/// The one sentence that Details opens with: where the task goes.
pub(super) fn details_line(name: &str, base: &str, path: &str) -> String {
    format!("A new branch {}{name} from {base}, in {path}.", worktree::BRANCH_PREFIX)
}

/// The line that says what comes into the task besides what git has: the files and the folders that were asked for (`.worktreeinclude`,
/// the project's file), all with the one verb. None when nothing was asked for.
pub(super) fn carried_line(files: &[String], folders: &[String]) -> Option<String> {
    let names: Vec<String> = files.iter().chain(folders).cloned().collect();
    (!names.is_empty()).then(|| format!("Copies {} into it.", names_shown(&names)))
}

/// A line of words as the pieces it may be broken between: after a space and after a slash, never before a slash, so that a path
/// that does not fit goes on from the slash that ends a folder and not from the one that comes before the next. Put together, the
/// pieces are the line.
fn wrap_units(words: &str) -> Vec<&str> {
    words.split_inclusive(' ').flat_map(|word| word.split_inclusive('/')).collect()
}

/// What the question of an archive says of what is lost: one sentence, and how it is told. Taking a task away loses what is not
/// committed and leaves the commits on the branch; the words say what is true of this task and nothing more.
pub(super) fn archive_words(state: &worktree::State, agent_working: bool) -> (String, Line) {
    let many = |count: usize, one: &str, more: &str| format!("{count} {}", if count == 1 { one } else { more });
    let exist = |count: usize| if count == 1 { "exists" } else { "exist" };
    let branch = state.branch.as_deref().unwrap_or("its branch");
    let (mut words, how) = match (state.changed, state.alone) {
        (0, 0) if state.merged => (format!("All of it is in {}: the branch goes too.", state.base), Line::Good),
        (0, 0) => (format!("Nothing is lost: {branch} keeps its commits."), Line::Plain),
        (changed, 0) => (format!("{} will be lost.", many(changed, "uncommitted file", "uncommitted files")), Line::Bad),
        (0, alone) => (
            format!("{} {} only here; {branch} keeps {}.", many(alone, "commit", "commits"), exist(alone), if alone == 1 { "it" } else { "them" }),
            Line::Warning,
        ),
        (changed, alone) => (
            format!(
                "{} will be lost, and {} {} only here.",
                many(changed, "uncommitted file", "uncommitted files"),
                many(alone, "commit", "commits"),
                exist(alone)
            ),
            Line::Bad,
        ),
    };
    if agent_working {
        words.push_str(" An agent is working in it and will be stopped.");
    }
    (words, how)
}

/// What the question says when the Board has read that GitHub merged the task's pull request. A squash merge puts the branch's work into the
/// base as a commit that the branch does not have, so git alone says that the branch is not merged, and, once GitHub has deleted the branch
/// there and git has forgotten it, that its commits are only here: words that read as a loss for a task whose work is in. The branch is
/// kept with its commits either way, which is what the line says. Files that are not committed are still what they were (a loss), and a
/// branch that git itself finds merged says its own words.
pub(super) fn archive_words_for(state: &worktree::State, agent_working: bool, merged_pr: Option<u64>) -> (String, Line) {
    let Some(number) = merged_pr.filter(|_| state.changed == 0 && !state.merged) else { return archive_words(state, agent_working) };
    let branch = state.branch.as_deref().unwrap_or("its branch");
    let kept = match state.alone {
        0 => format!("Nothing is lost: {branch} keeps its commits."),
        1 => format!("1 commit of {branch} is only here, and it keeps it."),
        alone => format!("{alone} commits of {branch} are only here, and it keeps them."),
    };
    let mut words = format!("Merged into {} as #{number}. {kept}", state.base);
    if agent_working {
        words.push_str(" An agent is working in it and will be stopped.");
    }
    (words, Line::Good)
}

/// Whether taking the task away would lose work, as the question puts it: what is not committed, and commits that no remote has, unless
/// GitHub merged the pull request (then those are the branch that was deleted over there, and the branch here keeps them).
pub(super) fn archive_risky(state: &worktree::State, merged_pr: Option<u64>) -> bool {
    state.changed > 0 || (state.alone > 0 && merged_pr.is_none())
}

/// How the task is taken away. `Mode::Remove` is the one that never loses work, and it refuses commits that no remote has; for a merged pull
/// request they are not a loss, and the removal that passes them is `Mode::Force`, which is only given when nothing is uncommitted (the caller
/// looks again at the moment of the removal). The branch is kept either way unless git finds it merged.
pub(super) fn archive_mode(force: bool, state: &worktree::State, merged_pr: Option<u64>) -> Mode {
    if force || (state.alone > 0 && state.changed == 0 && merged_pr.is_some()) { Mode::Force } else { Mode::Remove }
}

/// The words on the way on of the question (S3-9 of the third audit, the owner's call): taking a task away removes its Worktree, which the
/// word Archive alone does not say (for a session it only folds the row away). The line above the button tells the rest, whether the branch
/// goes too (all of it is in the base) or is kept with its commits, so the button names what the question is about and no more. When
/// something would be lost the way on is the other button and says so with "anyway", and while the removal runs it says what is being done.
/// The question opens only from a tab that is in a Worktree and git looks in that folder, so there is always a Worktree to remove: no state
/// of the card says a plain "Archive".
pub(super) fn archive_button(risky: bool, working: bool) -> &'static str {
    match (working, risky) {
        (true, _) => "Removing Worktree\u{2026}",
        (false, false) => "Archive and remove Worktree",
        (false, true) => "Archive and remove Worktree anyway",
    }
}

impl Workspace {
    /// The colour of a line of words: what it says is plain, good, a warning, or bad.
    fn task_ink(&self, how: Line) -> gpui_kit::Hsla {
        let theme = self.theme;
        match how {
            Line::Plain => theme.text_dim,
            Line::Good => theme.ok,
            Line::Warning => theme.warn,
            Line::Bad => theme.danger,
        }
    }

    /// A line of words, in the colour of what it says.
    pub(super) fn task_line(&self, words: String, how: Line) -> gpui_kit::AnyElement {
        div().text_size(px(12.5)).text_color(self.task_ink(how)).child(SharedString::from(words)).into_any_element()
    }

    /// A line of Details. One with a path in it (a slash) is a row of pieces that wraps between them (`wrap_units`), so that the path
    /// breaks after a slash and the next line does not begin with one; the others are plain lines.
    fn task_detail_line(&self, words: String, how: Line) -> gpui_kit::AnyElement {
        if !words.contains('/') {
            return self.task_line(words, how);
        }
        div()
            .flex()
            .flex_wrap()
            .text_size(px(12.5))
            .text_color(self.task_ink(how))
            .children(wrap_units(&words).into_iter().map(|piece| div().child(SharedString::from(piece.to_string()))))
            .into_any_element()
    }

    /// The sentence under the row of the card: dim, with the names in it (the project, the branch, the agent) in the text's own tone.
    /// What is not a plain sentence (a project that cannot be copied) is a line in the colour of what it says.
    fn task_story(&self, parts: &[(String, bool)], how: Line) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let (words, names) = spans(parts);
        let strong = gpui_kit::HighlightStyle { color: Some(theme.text), font_weight: Some(gpui_kit::FontWeight::MEDIUM), ..Default::default() };
        match how {
            Line::Plain if !names.is_empty() => div()
                .text_size(px(12.5))
                .text_color(theme.text_dim)
                .child(gpui_kit::StyledText::new(SharedString::from(words)).with_highlights(names.into_iter().map(|range| (range, strong))))
                .into_any_element(),
            _ => self.task_line(words, how),
        }
    }

    /// What the card calls the project it is for: the one the project's own files say, once git has looked.
    pub(super) fn task_card_project(&self, form: &NewTask) -> String {
        let main = match &form.project {
            Some(Ok(project)) => Some(project.main.as_path()),
            _ => None,
        };
        project_name(main, &form.repos, form.repo, &form.folder)
    }

    /// What the card says under its row, as the parts that `story` makes, and how to read them. A project that is still being looked
    /// at, or that cannot be copied, says so where what Start would do would be; so does a copy that is being stopped.
    pub(super) fn task_card_story(&self, form: &NewTask, prompt: &str) -> (Vec<(String, bool)>, Line) {
        let said = |words: String, how: Line| (vec![(words, false)], how);
        if form.copy {
            match &form.project {
                None => return said("Looking at the project\u{2026}".to_string(), Line::Plain),
                Some(Err(problem)) => return said(sentence(problem), Line::Bad),
                Some(Ok(_)) => {}
            }
        }
        if let Some(words) = form.making.as_ref().filter(|_| form.stop.asked()) {
            return said(words.clone(), Line::Plain);
        }
        // Where the agent opens: the project the copy is made of, or the folder the card was opened in, which may be a task's own.
        let place = if form.copy { self.task_card_project(form) } else { crate::projects::name_of(&form.folder) };
        let base = form.bases.get(form.base).map_or("HEAD", String::as_str);
        let agent = form.agent.and_then(|ix| form.agents.get(ix)).map_or("", |agent| agent.name.as_str());
        (story(form.copy, &place, base, agent, !prompt.trim().is_empty(), form.making.is_some()), Line::Plain)
    }

    /// What the one button of the card says: Start task, or Try again after a failure, or what is being done while the copy is made.
    pub(super) fn task_card_button(&self, form: &NewTask) -> &'static str {
        if form.making.is_some() { MAKING } else { start_words(form.problem.is_some()) }
    }

    /// The mark of an agent and its name, as a row of a list and the button of the list have them.
    fn task_agent_face(&self, agent: &Agent) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let face = mark::auto_logo(&agent.name)
            .or_else(|| mark::auto_logo(&agent.command))
            .map_or(widgets::Face::Glyph(assets::BOT), widgets::Face::Logo);
        let size = 18.0;
        widgets::brand_tile(size, widgets::tile_corner(size), crate::mark::auto_rgb(&agent.name), face, None, theme).into_any_element()
    }

    /// A button that opens a list under it: a quiet fill, the words, a chevron.
    fn task_menu_button(&self, id: &'static str, lead: Option<gpui_kit::AnyElement>, words: String, open: bool) -> Stateful<Div> {
        let theme = self.theme;
        let quiet = design::quiet(&theme);
        div()
            .id(id)
            .h(px(controls::CONTROL))
            .pl(px(if lead.is_some() { 5.0 } else { controls::SM }))
            .pr(px(controls::SM))
            .flex()
            .flex_none()
            .items_center()
            .gap(px(6.0))
            .rounded(px(design::R_CONTROL))
            .cursor_pointer()
            .text_size(px(12.5))
            .font_weight(gpui_kit::FontWeight::MEDIUM)
            .text_color(theme.text)
            .bg(if open { quiet.hover } else { quiet.fill })
            .hover(move |style| style.bg(quiet.hover))
            .active(move |style| style.bg(quiet.pressed))
            .children(lead)
            .child(div().max_w(px(150.0)).truncate().child(SharedString::from(words)))
            .child(glyph(assets::CHEVRON_DOWN, controls::ICON_SMALL, theme.text_faint))
    }

    /// What makes a part of the card a stop of the keyboard: the handle it has, the ring that is drawn while the keyboard (and not the
    /// mouse) is on it, a press of the mouse that leaves the keyboard where it was (in the prompt, so that what is typed goes on), and
    /// the keys of the stop.
    fn task_stop_on(&self, element: Stateful<Div>, stop: Stop, handle: &FocusHandle, cx: &mut Context<Self>) -> Stateful<Div> {
        let theme = self.theme;
        element
            .track_focus(handle)
            .focus_visible(move |style| style.shadow(design::focus_ring(&theme)))
            .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
            .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| this.task_stop_key(stop, event, window, cx)))
    }

    /// Where it all goes, as far as it is known before anything is made: the lines Details has, and a script reads.
    pub(super) fn new_task_lines(&self, form: &NewTask, prompt: &str, typed: &str) -> Vec<(String, Line)> {
        let home = crate::procinfo::home();
        let mut lines: Vec<(String, Line)> = Vec::new();
        if !form.copy {
            lines.push((format!("No worktree: the agent starts in {}.", worktree::shown(&form.folder, home.as_deref())), Line::Plain));
            return lines;
        }
        match &form.project {
            None => lines.push(("Looking at the project\u{2026}".to_string(), Line::Plain)),
            Some(Err(problem)) => lines.push((sentence(problem), Line::Bad)),
            Some(Ok(project)) => {
                let name = self.task_name_for(form, prompt, typed);
                match worktree::tidy_name(&name) {
                    Err(problem) => lines.push((sentence(&problem), Line::Warning)),
                    Ok(name) => match &form.dir {
                        Err(problem) => lines.push((problem.clone(), Line::Bad)),
                        Ok(dir) => {
                            if let Some(path) = worktree::place(&project.main, &name, dir.as_deref()) {
                                let base = form.bases.get(form.base).map_or("HEAD", String::as_str);
                                lines.push((details_line(&name, base, &worktree::shown(&path, home.as_deref())), Line::Plain));
                            }
                        }
                    },
                }
                // What goes into it besides what git has: the files and the folders that were asked for, as one thing.
                lines.extend(carried_line(&project.carry, &project.include_folders).map(|line| (line, Line::Plain)));
                if let Some(setup) = &project.setup {
                    lines.push((format!("Then runs {setup} in it, once."), Line::Plain));
                }
                if let Some(trouble) = &project.trouble {
                    lines.push((sentence(trouble), Line::Warning));
                }
            }
        }
        lines
    }

    /// A list that opens under its button, in a well: a row for each, the one that is chosen lit.
    fn task_list(&self, rows: Vec<gpui_kit::AnyElement>) -> Div {
        div().flex().flex_col().p(px(6.0)).rounded(px(design::R_CONTROL)).tone(&self.theme, Tone::Sunken).children(rows)
    }

    /// The sheet of a new task.
    pub(super) fn new_task_body(&self, form: &NewTask, window: &Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let prompt = form.prompt.read(cx).value().to_string();
        let typed = form.name.read(cx).text().to_string();
        let busy = form.making.is_some();
        let lines = self.new_task_lines(form, &prompt, &typed);
        // When the keyboard goes to a stop, or a list opens, the part of the card that has it is brought into view (the card scrolls
        // only for a change, and not at every frame, so that a wheel is not undone).
        let stop = self.task_stop_of(form, window, cx);
        let name_focused = stop == Some(Stop::Name) && !busy;
        let before = form.scrolled_for.replace((stop, form.menu));
        if before.0 != stop && let Some(stop) = stop {
            form.scroll.scroll_to_item(stop.part());
        } else if before.1 != form.menu && let Some(menu) = form.menu {
            form.scroll.scroll_to_item(match menu {
                Menu::Project => 0,
                Menu::Agent => 1,
                Menu::Base => 3,
            });
        }
        let state = if !busy && form.prompt.focus_handle(cx).is_focused(window) { controls::FieldState::Focused } else { controls::FieldState::Rest };
        let well = probe::named(
            controls::field_well(&theme, state)
                .h_auto()
                .min_h(px(PROMPT_ROOM))
                .items_start()
                .py(px(controls::MD))
                .child(div().w_full().child(Textarea::new(&form.prompt).appearance(false).bordered(false).disabled(busy).text_size(px(14.0)))),
            || "task-prompt".to_string(),
        );

        // The head: the title, the project the task is for (a chip that opens the list of them when there is more than one) and a
        // cross, which does what Escape does.
        let project = self.task_card_project(form);
        let project_label = if form.repos.len() > 1 {
            probe::named(
                self.task_menu_button(
                    "task-project",
                    Some(glyph(assets::FOLDER, controls::ICON, theme.text_faint).into_any_element()),
                    project.clone(),
                    form.menu == Some(Menu::Project),
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.task_menu(Menu::Project, cx))),
                || "task-project".to_string(),
            )
            .into_any_element()
        } else {
            div()
                .min_w_0()
                .flex()
                .items_center()
                .gap(px(6.0))
                .text_size(px(12.5))
                .text_color(theme.text_dim)
                .child(glyph(assets::FOLDER, controls::ICON, theme.text_faint))
                .child(div().min_w_0().truncate().child(SharedString::from(project.clone())))
                .into_any_element()
        };
        let close = probe::named(
            controls::icon_button("task-close", assets::CLOSE, theme)
                .tip("Close", Some("Esc"))
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.cancel_task(window, cx))),
            || "task-close".to_string(),
        );
        // The name of the card is the one head of every card (`design::card::head`: the first size, medium); it stands one padding of a
        // sheet in from the top and the left.
        let title = probe::named(anatomy::head(&theme, "New task", std::iter::empty()).flex_none(), || "task-title".to_string());
        let head = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(controls::MD))
            .px(px(anatomy::SHEET_PAD))
            .pt(px(anatomy::SHEET_PAD))
            .pb(px(controls::MD))
            .child(title)
            .child(project_label)
            .child(div().flex_1())
            .child(close);

        // The row: what is chosen, and Start. Only what there is to choose from is in it. While the copy is made it keeps its place,
        // with what cannot be changed any more dimmed and taking no clicks.
        let agent = form.agent.and_then(|ix| form.agents.get(ix));
        let agent_button = match agent {
            Some(agent) => probe::named(
                self.task_stop_on(
                    self.task_menu_button("task-agent", Some(self.task_agent_face(agent)), agent.name.clone(), form.menu == Some(Menu::Agent)),
                    Stop::Agent,
                    &form.stops.agent,
                    cx,
                )
                .when(busy, |button| button.text_color(theme.text_faint).cursor_default().hover(|style| style).active(|style| style))
                .on_click(cx.listener(|this, event: &ClickEvent, _, cx| {
                    if !event.is_keyboard() {
                        this.task_menu(Menu::Agent, cx)
                    }
                })),
                || "task-agent".to_string(),
            )
            .into_any_element(),
            None => div().text_size(px(12.5)).text_color(theme.text_dim).child("No agent found: a shell opens").into_any_element(),
        };
        let has_project = matches!(form.project, Some(Ok(_)));
        // A project with no commit has no worktree to choose: the choice is not there, and one line says why.
        let no_worktree = no_worktree_why(&form.project);
        let track = self.task_stop_on(controls::segmented(theme).id("task-copy"), Stop::Place, &form.stops.place, cx);
        let choice = (has_project && no_worktree.is_none()).then(|| {
            let segment = |id: &'static str, label: &'static str, copy: bool| {
                let one = controls::segment(id, label, form.copy == copy, theme);
                let one = if busy {
                    one.text_color(theme.text_faint).cursor_default().hover(|style| style).active(|style| style)
                } else {
                    one.on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.task_set_copy(copy, cx)))
                };
                probe::named(one, move || id.to_string())
            };
            probe::named(
                track.child(segment("task-copy-copy", "A new worktree", true)).child(segment("task-copy-folder", "This folder", false)),
                || "task-copy".to_string(),
            )
        });
        let primary = design::primary(&theme);
        let go = if busy {
            // Not a control: what is being done, where Start was (a step towards the panel, so that it does not ask to be pressed), and
            // Cancel beside it.
            let (label, hint) = match form.step {
                Step::Git => ("Waits for git, then stops", "The worktree git is making is kept, and the setup is not run"),
                Step::Setup => ("Stops the setup", "The worktree is kept; Archive Task removes it"),
            };
            let mut cancel = widgets::button("task-cancel", "Cancel", widgets::Kind::Quiet, theme)
                .when(form.stop.asked(), |button| button.opacity(0.5))
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.cancel_task(window, cx)));
            cancel.interactivity().tooltip(widgets::tip(label, Some(hint), None, theme));
            let making = probe::named(
                div()
                    .h(px(controls::CONTROL))
                    .px(px(14.0))
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(controls::SM))
                    .rounded(px(design::R_CONTROL))
                    .bg(crate::theme::mix(primary.fill, design::fill(&theme, Tone::Floating), 0.15))
                    .text_size(px(12.5))
                    .font_weight(gpui_kit::FontWeight::MEDIUM)
                    .text_color(primary.ink)
                    .child(widgets::spinner(controls::ICON_SMALL, primary.ink, "task-spinner"))
                    .child(MAKING),
                || "task-making".to_string(),
            );
            anatomy::foot([making.into_any_element(), probe::named(cancel, || "task-cancel".to_string()).into_any_element()])
        } else {
            // The key that does the same is in the button, in the colour of the words a step towards the fill.
            let key = crate::theme::mix(primary.ink, primary.fill, 0.35);
            let start = widgets::button("task-create", self.task_card_button(form), widgets::Kind::Primary, theme)
                .tab_index(1)
                .child(div().ml(px(design::XS)).text_size(px(11.5)).text_color(key).child(crate::keymap::live::chord_or("\u{2318}\u{21b5}", "ctrl-enter")))
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.create_task(window, cx)));
            anatomy::foot([probe::named(start, || "task-create".to_string()).into_any_element()])
        };
        // The card's own actions are its one foot, at the right end of this row, the main one last: Start, or what says it is being done
        // and Cancel beside it. The choices stay at the left of the row, as they were.
        let foot = probe::named(go.flex_none(), || "task-foot".to_string());
        let row = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(controls::SM))
            .child(agent_button)
            .children(choice)
            .child(div().flex_1())
            .child(foot);
        let (story_parts, story_how) = self.task_card_story(form, &prompt);
        let sentence = self.task_story(&story_parts, story_how);
        let reason = no_worktree.map(|words| self.task_line(words, Line::Plain));

        // A failure keeps its line, over the row that tries again.
        let failed = form.problem.as_ref().filter(|_| !busy).map(|problem| self.task_line(problem.clone(), Line::Bad));

        // The list that is open: in the flow, under what opened it.
        let list = match form.menu {
            Some(Menu::Agent) => Some(self.task_list(
                form.agents
                    .iter()
                    .enumerate()
                    .map(|(ix, agent)| {
                        let name = agent.name.clone();
                        probe::named(
                            widgets::menu_row(("task-agent-row", ix), name.clone(), None, Some(self.task_agent_face(agent)), true, form.cursor == ix, theme)
                                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.task_pick_agent(ix, cx))),
                            move || format!("task-agent-{}", probe::slug(&name, || ix.to_string())),
                        )
                        .into_any_element()
                    })
                    .collect(),
            )),
            Some(Menu::Project) => Some(self.task_list(
                form.repos
                    .iter()
                    .enumerate()
                    .map(|(ix, root)| {
                        let label = root.file_name().and_then(|n| n.to_str()).unwrap_or("project").to_string();
                        probe::named(
                            widgets::menu_row(("task-repo-row", ix), label.clone(), None, Some(glyph(assets::FOLDER, controls::ICON, theme.text_faint).into_any_element()), true, form.repo == Some(ix), theme)
                                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.task_pick_repo(ix, cx))),
                            move || format!("task-repo-{}", probe::slug(&label, || ix.to_string())),
                        )
                        .into_any_element()
                    })
                    .collect(),
            )),
            Some(Menu::Base) => Some(self.task_list(
                form.bases
                    .iter()
                    .enumerate()
                    .map(|(ix, branch)| {
                        let name = branch.clone();
                        probe::named(
                            widgets::menu_row(("task-base-row", ix), name.clone(), None, Some(glyph(assets::GIT_BRANCH, controls::ICON, theme.text_faint).into_any_element()), true, form.cursor == ix, theme)
                                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.task_pick_base(ix, cx))),
                            move || format!("task-base-{}", probe::slug(&name, || ix.to_string())),
                        )
                        .into_any_element()
                    })
                    .collect(),
            )),
            None => None,
        };
        // The list of projects opens under the chip that is in the head, the one of branches under the button that is in Details, and the
        // agent's, under the row.
        let (head_list, row_list, base_list) = match form.menu {
            Some(Menu::Project) => (list, None, None),
            Some(Menu::Base) => (None, None, list),
            _ => (None, list, None),
        };

        // Details: closed, a word; open, the one sentence, the name, where it starts from, and what else goes into it.
        let disclosure = probe::named(
            self.task_stop_on(div().id("task-details"), Stop::Details, &form.stops.details, cx)
                .flex()
                .flex_none()
                .items_center()
                .gap(px(4.0))
                .h(px(24.0))
                // Room for the ring, taken back from the left so that the word stays where it was.
                .px(px(6.0))
                .ml(px(-6.0))
                .rounded(px(design::R_CONTROL))
                .cursor_pointer()
                .text_size(px(12.0))
                .text_color(theme.text_dim)
                .hover(move |style| style.text_color(theme.text))
                .on_click(cx.listener(|this, event: &ClickEvent, window, cx| {
                    if !event.is_keyboard() {
                        this.task_toggle_details(window, cx)
                    }
                }))
                .child(glyph(if form.details { assets::CHEVRON_DOWN } else { assets::CHEVRON_RIGHT }, controls::ICON_SMALL, theme.text_faint))
                .child("Details"),
            || "task-details".to_string(),
        );
        let details = form.details.then(|| {
            let base = form.bases.get(form.base).cloned();
            // A name that git would not take is red; a name that has the keyboard has the ring that the prompt has.
            let name_state = if !typed.trim().is_empty() && worktree::tidy_name(&typed).is_err() {
                controls::FieldState::Refused
            } else if name_focused {
                controls::FieldState::Focused
            } else {
                controls::FieldState::Rest
            };
            let name_well = probe::named(
                controls::field_well(&theme, name_state)
                    .flex_1()
                    .min_w_0()
                    .child(div().flex_1().min_w_0().child(form.name.clone())),
                || "task-name".to_string(),
            );
            let from = (form.copy && has_project).then(|| {
                probe::named(
                    self.task_stop_on(
                        self.task_menu_button("task-base", Some(glyph(assets::GIT_BRANCH, controls::ICON_SMALL, theme.text_faint).into_any_element()), base.unwrap_or_else(|| "HEAD".to_string()), form.menu == Some(Menu::Base)),
                        Stop::Base,
                        &form.stops.base,
                        cx,
                    )
                    .on_click(cx.listener(|this, event: &ClickEvent, _, cx| {
                        if !event.is_keyboard() {
                            this.task_menu(Menu::Base, cx)
                        }
                    })),
                    || "task-base".to_string(),
                )
            });
            div()
                .flex()
                .flex_col()
                .gap(px(controls::SM))
                .children(lines.iter().take(1).map(|(words, how)| self.task_detail_line(words.clone(), *how)))
                .when(form.copy, |details| {
                    details.child(div().flex().items_center().gap(px(controls::SM)).child(name_well).children(from)).children(base_list)
                })
                .children(lines.iter().skip(1).map(|(words, how)| self.task_detail_line(words.clone(), *how)))
        });

        // The head stays where it is and what is under it scrolls when the window has no room for all of it (at 560 x 360 it has
        // not): its parts are the children of the scroll, which is how a key that moves the keyboard can bring one into view.
        let room = card_room(f32::from(crate::scale::viewport(window).height));
        let top = div().flex().flex_col().gap(px(controls::MD)).children(head_list).child(well).children(failed);
        let block = div().flex().flex_col().gap(px(controls::SM)).child(row).children(row_list).child(sentence).children(reason);
        let body = div()
            .id("task-scroll")
            .track_scroll(&form.scroll)
            .flex()
            .flex_col()
            .gap(px(controls::MD))
            .px(px(anatomy::SHEET_PAD))
            .pb(px(anatomy::SHEET_PAD))
            .overflow_y_scroll()
            .child(top)
            .child(block)
            .child(disclosure)
            .children(details);
        // What is known by its name is the place the body is shown in, which does not move when the body does.
        let shown = probe::named(widgets::scrolling(body, &form.scroll), || "task-body".to_string());
        probe::named(panel(&theme).p_0().max_h(px(room)).child(head).child(shown), || "task-sheet".to_string()).into_any_element()
    }

    /// What the question says of the task: one sentence of what is lost, and whether something would be.
    pub(super) fn archive_task_lines(&self, ask: &ArchiveTask, cx: &gpui_kit::App) -> (Vec<(String, Line)>, bool) {
        let working = self.task_agent_working(&ask.here.root, cx);
        match &ask.standing {
            None => (vec![("Looking at what is in it\u{2026}".to_string(), Line::Plain)], false),
            Some(Err(problem)) => (vec![(sentence(problem), Line::Bad)], false),
            Some(Ok((state, _))) => (vec![archive_words_for(state, working, ask.merged_pr)], archive_risky(state, ask.merged_pr)),
        }
    }

    /// The question before a task is taken away: its name, one line, and two buttons.
    pub(super) fn archive_task_body(&self, ask: &ArchiveTask, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let (lines, risky) = self.archive_task_lines(ask, cx);
        let ready = matches!(ask.standing, Some(Ok(_))) && !ask.working && !self.build.busy();
        let build_rows = self.archive_build_rows(ask, cx);
        let cancel = probe::named(
            widgets::button("task-archive-cancel", "Cancel", widgets::Kind::Secondary, theme)
                .when(ask.working, |button| button.opacity(0.5))
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.close_task(window, cx))),
            || "task-archive-cancel".to_string(),
        );
        let go = if risky {
            probe::named(
                widgets::button("task-archive-force", archive_button(true, ask.working), widgets::Kind::Secondary, theme)
                    .text_color(theme.danger)
                    .when(!ready, |button| button.opacity(0.5))
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.archive_task_now(true, window, cx))),
                || "task-archive-force".to_string(),
            )
        } else {
            probe::named(
                widgets::button("task-archive-confirm", archive_button(false, ask.working), widgets::Kind::Primary, theme)
                    .when(!ready, |button| button.opacity(0.5))
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.archive_task_now(false, window, cx))),
                || "task-archive-confirm".to_string(),
            )
        };
        let status = ask.problem.as_ref().map(|problem| self.task_line(problem.clone(), Line::Bad));
        // The same card as the sheet: its name is the one head of a card, and its two actions are the one foot, the main one last.
        let title = probe::named(anatomy::head(&theme, format!("Archive {}?", ask.here.name), std::iter::empty()), || "task-archive-title".to_string());
        let foot = probe::named(anatomy::foot([cancel.into_any_element(), go.into_any_element()]), || "task-archive-foot".to_string());
        probe::named(
            panel(&theme)
                .child(title)
                .children(lines.into_iter().map(|(words, how)| self.task_line(words, how)))
                .children(build_rows)
                .children(status)
                .child(foot),
            || "task-archive-card".to_string(),
        )
        .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(changed: usize, alone: usize, ahead: usize, merged: bool) -> worktree::State {
        worktree::State { branch: Some("cursio/fix".to_string()), base: "main".to_string(), changed, ahead, alone, merged, ..Default::default() }
    }

    #[test]
    fn archiving_says_in_one_sentence_what_is_lost() {
        let (words, how) = archive_words(&state(3, 0, 0, false), false);
        assert_eq!(words, "3 uncommitted files will be lost.");
        assert!(matches!(how, Line::Bad));
        assert_eq!(archive_words(&state(1, 0, 0, false), false).0, "1 uncommitted file will be lost.");
        let (words, how) = archive_words(&state(0, 2, 2, false), false);
        assert_eq!(words, "2 commits exist only here; cursio/fix keeps them.");
        assert!(matches!(how, Line::Warning));
        assert_eq!(archive_words(&state(0, 1, 1, false), false).0, "1 commit exists only here; cursio/fix keeps it.");
        let (words, _) = archive_words(&state(2, 1, 1, false), false);
        assert_eq!(words, "2 uncommitted files will be lost, and 1 commit exists only here.");
    }

    #[test]
    fn archiving_what_is_safe_says_so_and_what_has_an_agent_working_says_that_too() {
        let (words, how) = archive_words(&state(0, 0, 0, true), false);
        assert_eq!(words, "All of it is in main: the branch goes too.");
        assert!(matches!(how, Line::Good));
        let (words, how) = archive_words(&state(0, 0, 3, false), false);
        assert_eq!(words, "Nothing is lost: cursio/fix keeps its commits.");
        assert!(matches!(how, Line::Plain));
        assert!(archive_words(&state(0, 0, 0, true), true).0.ends_with("An agent is working in it and will be stopped."));
    }

    #[test]
    fn details_name_the_files_and_the_folders_with_the_one_verb() {
        let names = |list: &[&str]| list.iter().map(|name| name.to_string()).collect::<Vec<_>>();
        assert_eq!(carried_line(&names(&[".env"]), &[]).as_deref(), Some("Copies .env into it."), "the line a script looks for does not change");
        assert_eq!(carried_line(&names(&[".env"]), &names(&["certs"])).as_deref(), Some("Copies .env, certs into it."));
        assert_eq!(carried_line(&[], &names(&["certs"])).as_deref(), Some("Copies certs into it."), "a folder is copied as a file is");
        assert_eq!(carried_line(&[], &[]), None);
        let both = carried_line(&names(&[".env"]), &names(&["certs"])).unwrap();
        assert!(!both.contains("Clones") && !both.contains("Copy-on-Write"), "{both}");
    }

    #[test]
    fn a_path_breaks_after_a_slash_and_never_before_one() {
        let line = "A new branch cursio/check-the-include-list from main, in ~/projects/alpha-worktrees/check-the-include-list.";
        let pieces = wrap_units(line);
        assert_eq!(pieces.concat(), line, "the pieces are the line");
        // A break comes between two pieces, so no piece but the first may begin with a slash, or a line would begin with one.
        for (at, piece) in pieces.iter().enumerate().skip(1) {
            assert!(!piece.starts_with('/'), "piece {at} ({piece:?}) would begin a line with a slash");
        }
        assert!(pieces.contains(&"alpha-worktrees/") && pieces.contains(&"check-the-include-list."));
        // The pieces that can end a line end in a space or a slash: a word is never cut in the middle.
        for piece in &pieces[..pieces.len() - 1] {
            assert!(piece.ends_with('/') || piece.ends_with(' '), "{piece:?} may be followed by a break");
        }
        assert_eq!(wrap_units("no path here"), ["no ", "path ", "here"]);
    }

    #[test]
    fn details_say_where_the_task_goes_in_one_line() {
        assert_eq!(
            details_line("fix-the-parser", "main", "~/projects/alpha-worktrees/fix-the-parser"),
            "A new branch cursio/fix-the-parser from main, in ~/projects/alpha-worktrees/fix-the-parser."
        );
    }
}
