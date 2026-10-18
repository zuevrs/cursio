//! What the card of a new task and the question of an archive look like: one panel that floats, no stroke. The card has a head (its
//! title, the project it is for, and a cross), the prompt first (a large well that has the keyboard), one row of what else is chosen
//! (the agent, a copy or this folder, Start task), one sentence of what Start will do, and "Details" closed under it, which holds
//! everything git. While the copy is made the row keeps its place and Start is the button that says so, with Cancel beside it; what
//! went wrong is one line over the row.

use super::*;
use crate::design::{self, Surface, Tone};
use gpui_kit::component::input::Textarea;
use gpui_kit::{Div, Stateful};

/// How high the well of the prompt is at the least: three lines of it.
const PROMPT_ROOM: f32 = 92.0;

/// The one sentence that Details opens with: where the task goes.
pub(super) fn details_line(name: &str, base: &str, path: &str) -> String {
    format!("A new branch {}{name} from {base}, in {path}.", worktree::BRANCH_PREFIX)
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

impl Workspace {
    /// A line of words, in the colour of what it says.
    pub(super) fn task_line(&self, words: String, how: Line) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let ink = match how {
            Line::Plain => theme.text_dim,
            Line::Good => theme.ok,
            Line::Warning => theme.warn,
            Line::Bad => theme.danger,
        };
        div().text_size(px(12.5)).text_color(ink).child(SharedString::from(words)).into_any_element()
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

    /// The panel the sheet and the question are in: it floats, and has no stroke. It does not clip, so that what opens under a
    /// button is not cut by its edge.
    fn task_panel(&self) -> Div {
        div().flex().flex_col().gap(px(controls::MD)).p(px(controls::LG)).rounded(px(design::R_PANEL)).tone(&self.theme, Tone::Floating)
    }

    /// The mark of an agent and its name, as a row of a list and the button of the list have them.
    fn task_agent_face(&self, agent: &Agent) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let face = mark::auto_logo(&agent.name)
            .or_else(|| mark::auto_logo(&agent.command))
            .map_or(widgets::Face::Glyph(assets::BOT), widgets::Face::Logo);
        widgets::brand_tile(18.0, 5.0, crate::mark::auto_rgb(&agent.name), face, None, theme).into_any_element()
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
                // What goes into it besides the files: the folders that `.worktreeinclude` names, which are cloned, not copied.
                let copies = (!project.carry.is_empty()).then(|| format!("Copies {} into it.", names_shown(&project.carry)));
                let clones = (!project.include_folders.is_empty())
                    .then(|| format!("Clones {} into it, with Copy-on-Write.", names_shown(&project.include_folders)));
                lines.extend(copies.into_iter().chain(clones).map(|line| (line, Line::Plain)));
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
        let head = div()
            .flex()
            .items_center()
            .gap(px(controls::MD))
            .child(div().flex_none().text_size(px(15.0)).font_weight(gpui_kit::FontWeight::SEMIBOLD).text_color(theme.text).child("New task"))
            .child(project_label)
            .child(div().flex_1())
            .child(close);

        // The row: what is chosen, and Start. Only what there is to choose from is in it. While the copy is made it keeps its place,
        // with what cannot be changed any more dimmed and taking no clicks.
        let agent = form.agent.and_then(|ix| form.agents.get(ix));
        let agent_button = match agent {
            Some(agent) => probe::named(
                self.task_menu_button("task-agent", Some(self.task_agent_face(agent)), agent.name.clone(), form.menu == Some(Menu::Agent))
                    .when(busy, |button| button.text_color(theme.text_faint).cursor_default().hover(|style| style).active(|style| style))
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.task_menu(Menu::Agent, cx))),
                || "task-agent".to_string(),
            )
            .into_any_element(),
            None => div().text_size(px(12.5)).text_color(theme.text_dim).child("No agent found: a shell opens").into_any_element(),
        };
        let has_project = matches!(form.project, Some(Ok(_)));
        let choice = has_project.then(|| {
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
                controls::segmented(theme).child(segment("task-copy-copy", "A new worktree", true)).child(segment("task-copy-folder", "This folder", false)),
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
                    .child(widgets::spinner(14.0, primary.ink, "task-spinner"))
                    .child(MAKING),
                || "task-making".to_string(),
            );
            div().flex().flex_none().items_center().gap(px(controls::SM)).child(making).child(probe::named(cancel, || "task-cancel".to_string())).into_any_element()
        } else {
            // The key that does the same is in the button, in the colour of the words a step towards the fill.
            let key = crate::theme::mix(primary.ink, primary.fill, 0.35);
            let start = widgets::button("task-create", self.task_card_button(form), widgets::Kind::Primary, theme)
                .child(div().ml(px(design::XS)).text_size(px(11.5)).text_color(key).child("\u{2318}\u{21b5}"))
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.create_task(window, cx)));
            probe::named(start, || "task-create".to_string()).into_any_element()
        };
        let row = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(controls::SM))
            .child(agent_button)
            .children(choice)
            .child(div().flex_1())
            .child(go);
        let (story_parts, story_how) = self.task_card_story(form, &prompt);
        let sentence = self.task_story(&story_parts, story_how);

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
                            widgets::menu_row(("task-agent-row", ix), name.clone(), None, Some(self.task_agent_face(agent)), true, form.agent == Some(ix), theme)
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
                            widgets::menu_row(("task-base-row", ix), name.clone(), None, Some(glyph(assets::GIT_BRANCH, controls::ICON, theme.text_faint).into_any_element()), true, form.base == ix, theme)
                                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.task_pick_base(ix, cx))),
                            move || format!("task-base-{}", probe::slug(&name, || ix.to_string())),
                        )
                        .into_any_element()
                    })
                    .collect(),
            )),
            None => None,
        };
        // The list of projects opens under the chip that is in the head; the others, under the row.
        let (head_list, row_list) = if form.menu == Some(Menu::Project) { (list, None) } else { (None, list) };

        // Details: closed, a word; open, the one sentence, the name, where it starts from, and what else goes into it.
        let disclosure = probe::named(
            div()
                .id("task-details")
                .flex()
                .flex_none()
                .items_center()
                .gap(px(4.0))
                .h(px(24.0))
                .cursor_pointer()
                .text_size(px(12.0))
                .text_color(theme.text_dim)
                .hover(move |style| style.text_color(theme.text))
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.task_toggle_details(cx)))
                .child(glyph(if form.details { assets::CHEVRON_DOWN } else { assets::CHEVRON_RIGHT }, controls::ICON_SMALL, theme.text_faint))
                .child("Details"),
            || "task-details".to_string(),
        );
        let details = form.details.then(|| {
            let base = form.bases.get(form.base).cloned();
            let name_well = probe::named(
                controls::field_well(&theme, if typed.trim().is_empty() || worktree::tidy_name(&typed).is_ok() { controls::FieldState::Rest } else { controls::FieldState::Refused })
                    .flex_1()
                    .min_w_0()
                    .child(div().flex_1().min_w_0().child(form.name.clone())),
                || "task-name".to_string(),
            );
            let from = (form.copy && has_project).then(|| {
                probe::named(
                    self.task_menu_button("task-base", Some(glyph(assets::GIT_BRANCH, controls::ICON_SMALL, theme.text_faint).into_any_element()), base.unwrap_or_else(|| "HEAD".to_string()), form.menu == Some(Menu::Base))
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.task_menu(Menu::Base, cx))),
                    || "task-base".to_string(),
                )
            });
            div()
                .flex()
                .flex_col()
                .gap(px(controls::SM))
                .children(lines.iter().take(1).map(|(words, how)| self.task_line(words.clone(), *how)))
                .when(form.copy, |details| {
                    details.child(div().flex().items_center().gap(px(controls::SM)).child(name_well).children(from))
                })
                .children(lines.iter().skip(1).map(|(words, how)| self.task_line(words.clone(), *how)))
        });

        self.task_panel()
            .child(head)
            .children(head_list)
            .child(well)
            .children(failed)
            .child(div().flex().flex_col().gap(px(controls::SM)).child(row).children(row_list).child(sentence))
            .child(disclosure)
            .children(details)
            .into_any_element()
    }

    /// What the question says of the task: one sentence of what is lost, and whether something would be.
    pub(super) fn archive_task_lines(&self, ask: &ArchiveTask, cx: &gpui_kit::App) -> (Vec<(String, Line)>, bool) {
        let working = self.task_agent_working(&ask.here.root, cx);
        match &ask.standing {
            None => (vec![("Looking at what is in it\u{2026}".to_string(), Line::Plain)], false),
            Some(Err(problem)) => (vec![(sentence(problem), Line::Bad)], false),
            Some(Ok((state, _))) => (vec![archive_words(state, working)], state.at_risk()),
        }
    }

    /// The question before a task is taken away: its name, one line, and two buttons.
    pub(super) fn archive_task_body(&self, ask: &ArchiveTask, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let (lines, risky) = self.archive_task_lines(ask, cx);
        let ready = matches!(ask.standing, Some(Ok(_))) && !ask.working;
        let cancel = probe::named(
            widgets::button("task-archive-cancel", "Cancel", widgets::Kind::Secondary, theme)
                .when(ask.working, |button| button.opacity(0.5))
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.close_task(window, cx))),
            || "task-archive-cancel".to_string(),
        );
        let go = if risky {
            probe::named(
                widgets::button("task-archive-force", "Archive anyway", widgets::Kind::Secondary, theme)
                    .text_color(theme.danger)
                    .when(!ready, |button| button.opacity(0.5))
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.archive_task_now(true, window, cx))),
                || "task-archive-force".to_string(),
            )
        } else {
            probe::named(
                widgets::button("task-archive-confirm", if ask.working { "Archiving\u{2026}" } else { "Archive" }, widgets::Kind::Primary, theme)
                    .when(!ready, |button| button.opacity(0.5))
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.archive_task_now(false, window, cx))),
                || "task-archive-confirm".to_string(),
            )
        };
        let status = ask.problem.as_ref().map(|problem| self.task_line(problem.clone(), Line::Bad));
        self.task_panel()
            .child(div().text_size(px(15.0)).font_weight(gpui_kit::FontWeight::SEMIBOLD).text_color(theme.text).child(SharedString::from(format!("Archive {}?", ask.here.name))))
            .children(lines.into_iter().map(|(words, how)| self.task_line(words, how)))
            .children(status)
            .child(div().flex().items_center().justify_end().gap(px(controls::SM)).child(cancel).child(go))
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
    fn details_say_where_the_task_goes_in_one_line() {
        assert_eq!(
            details_line("fix-the-parser", "main", "~/projects/alpha-worktrees/fix-the-parser"),
            "A new branch cursio/fix-the-parser from main, in ~/projects/alpha-worktrees/fix-the-parser."
        );
    }
}
