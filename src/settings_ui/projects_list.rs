//! The list at the head of the Projects page: one line for each project the window lists, with its name, where it is, the branch it has checked out and the agent a new Thread starts with
//! there. A press on a line opens it, and under it stand what is done to that project: its name and logo (`your_projects.rs`), the agent a new Thread starts with there, where it is set up and
//! `Remove` (`your_projects_remove.rs`). One line is open at a time, and every one is shut until a press opens it. A page that lists no project says so in one line.

use super::diagnostics_page::kept;
use super::your_projects::{NO_PROJECT, YOURS_TITLE, YOURS_WORDS};
use super::*;
use std::path::Path;

/// The choice that names no agent in the project's own choice of the agent a new Thread starts with: the general one stands.
const FIRST_READY: &str = tr_const!("First ready");
/// What the row of that choice is called in the open line.
const DEFAULT_AGENT: &str = tr_const!("Default agent");

impl SettingsView {
    /// The list: a card of lines, or, with no project listed, the one line that says so and where to start.
    pub(super) fn projects_list(&self, window: &Window, cx: &mut Context<Self>) -> Item {
        let listed = self.yours_listed();
        if listed.is_empty() {
            let line = div().w_full().px(px(controls::MD)).py(px(controls::SM)).text_size(px(13.0)).text_color(self.theme.text_dim).child(tr!(NO_PROJECT));
            return Item::Block { label: tr!(YOURS_TITLE), #[cfg(test)] words: YOURS_WORDS, body: named(line, || "projects-none".to_string()).into_any_element() };
        }
        let open = self.yours.open.then(|| self.yours_chosen()).flatten();
        let lines = listed.iter().enumerate().map(|(ix, root)| self.project_line(ix, root, open.as_deref() == Some(root.as_path()), window, cx)).collect();
        self.calm_list(tr!(YOURS_TITLE), YOURS_WORDS, lines)
    }

    /// One project: its name over where it is and its branch, the agent that a new Thread starts with there when one is named, and the chevron that says whether the line is open.
    fn project_line(&self, ix: usize, root: &Path, open: bool, window: &Window, cx: &mut Context<Self>) -> calm::ListLine {
        let theme = self.theme;
        let name = kept(&self.config.project_label(root));
        let place = crate::projects::shown(root, roots::home().as_deref());
        let hint = match self.yours.branches.get(root) {
            Some(branch) => format!("{place}  \u{b7}  {branch}"),
            None => place,
        };
        let agent = self.config.for_folder(root).default_chat_agent.filter(|name| !name.is_empty());
        let control = div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(controls::SM))
            .children(agent.map(|name| named(div().text_size(px(12.0)).text_color(theme.text_dim).child(SharedString::from(name)), move || format!("project-agent-{ix}"))))
            .child(glyph(if open { assets::CHEVRON_UP } else { assets::CHEVRON_DOWN }, controls::ICON, theme.text_faint));
        let (this, target) = (cx.entity(), root.to_path_buf());
        let flip: Flip = Rc::new(move |_: &ClickEvent, window: &mut Window, cx: &mut gpui_kit::App| {
            let target = target.clone();
            this.update(cx, |this, cx| this.toggle_project(target, window, cx))
        });
        // A project is where a project's own settings are kept, so where `This project` is chosen its line is not one that is "the same for every project": it is not dimmed and carries no note.
        // Where it is is drawn under the name though it is in the quiet ink: it is what tells two projects of one name apart, and a tip that shows only for a pointer at the name tells nobody.
        let row = match drawn(self.row_told(name, Some((SharedString::from(calm::cut_hint(&hint)), theme.text_dim)), YOURS_WORDS, control)) {
            Item::Row(row) => Item::Row(super::Row { calm: true, flip: Some(flip), differs: project_scope::Differs::May, detail_name: Some("project-place"), ..row }),
            other => other,
        };
        let under = open.then(|| named(self.project_detail(ix, root, window, cx), move || format!("project-detail-{ix}")).into_any_element());
        calm::ListLine::new(row).probe(format!("project-line-{ix}")).under(under)
    }

    /// What stands under an open line: the name of the project, with what it is drawn as (or what is wrong with what was typed) as the line under it and `Reset` and `Use` inside its field, the
    /// logo under that, the agent that a new Thread starts with, where the project is set up and `Remove`.
    fn project_detail(&self, ix: usize, root: &Path, window: &Window, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let (name, logo) = (self.fields.project_name.read(cx).text().trim().to_string(), self.fields.project_logo.read(cx).text().trim().to_string());
        let refused = your_projects::fault_of(&name, &logo);
        let now = self.config.project_about(root);
        // `Use` is for words that are not the ones the project has: a press with nothing to change writes nothing.
        let said = |text: &str| Some(text.to_string()).filter(|text| !text.is_empty());
        let live = refused.is_none() && (said(&name) != now.name || said(&logo) != now.logo);
        let acts = vec![
            self.form_act("your-project-reset", tr!("Reset"), form::Act::Reset, false, Self::reset_project_words, cx),
            self.form_act("your-project-use", tr!("Use"), form::Act::Use, live, Self::use_project_words, cx),
        ];
        let name_well = self.form_well("your-project-name", &self.fields.project_name, refused.is_some(), acts, window, cx);
        let logo_well = self.form_well("your-project-logo", &self.fields.project_logo, refused.is_some(), Vec::new(), window, cx);
        let hint = match refused {
            Some(fault) => (fault.to_string(), theme.danger),
            None => (self.your_project_line(root), theme.text_dim),
        };
        div()
            .flex_none()
            .flex()
            .flex_col()
            .pb(px(controls::MD))
            .child(self.field_line("project-name-row", self.field_row(tr!("Name"), Some(hint), YOURS_WORDS, name_well)))
            .child(self.field_line("project-logo-row", self.field_row(tr!("Logo"), None, YOURS_WORDS, logo_well)))
            .child(div().px(px(controls::MD)).flex().flex_col().gap(px(controls::SM)).child(self.project_agent_row(ix, root, cx)).child(self.more_folders_block(ix, root, cx)).child(self.project_setup_block(root, cx)))
    }

    /// The agent that a new Thread starts with in this project: a choice among the agents that are here and can be a Thread, and `First ready`, which takes the project's own choice away so
    /// that the general one stands. It is written in the project's own table (`config::project`, `default_chat_agent`), the way `This project` of the Agents page writes it.
    fn project_agent_row(&self, ix: usize, root: &Path, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let view = self.config.for_folder(root);
        let named_agent = view.default_chat_agent.as_deref().filter(|name| !name.is_empty());
        let here: Vec<&crate::catalogue::Entry> = self
            .catalogue_entries()
            .iter()
            .filter(|entry| entry.kind == crate::catalogue::Kind::Acp && self.catalogue_state(&entry.id) != crate::catalogue::State::NotFound)
            .collect();
        let mut labels: Vec<SharedString> = vec![SharedString::from(tr!(FIRST_READY))];
        labels.extend(here.iter().map(|entry| SharedString::from(entry.name.clone())));
        let mut names: Vec<String> = vec![String::new()];
        names.extend(here.iter().map(|entry| entry.name.clone()));
        let lit = here.iter().position(|entry| crate::catalogue::is_default(entry, named_agent)).map_or(0, |at| at + 1);
        let (this, folder) = (cx.entity(), self.project_key_of(root));
        let on_pick = move |at: usize, _: &mut Window, cx: &mut gpui_kit::App| {
            if at == lit {
                return;
            }
            let Some(name) = names.get(at).cloned() else { return };
            let event = if name.is_empty() {
                SettingsEvent::ResetForProject { folder: folder.clone(), key: crate::config::project::Key::DefaultChatAgent }
            } else {
                SettingsEvent::PickForProject { folder: folder.clone(), pick: Pick::DefaultChatAgent(name) }
            };
            this.update(cx, |_, cx| cx.emit(event));
        };
        let probe = kept(&format!("project-agent-select-{ix}"));
        let select = controls::select(probe, labels, Some(lit), theme, on_pick).within(self.scroll.bounds()).stop(self.stop(probe, cx));
        div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(controls::MD))
            .child(div().text_size(px(13.0)).text_color(theme.text).child(tr!(DEFAULT_AGENT)))
            .child(named(div().flex_none().child(select), move || format!("project-agent-row-{ix}")))
    }

    /// The projects that were taken out of the list, with the way back, for the foot of the page; nothing while none is.
    pub(super) fn projects_taken_out(&self, cx: &mut Context<Self>) -> Option<Item> {
        let body = self.taken_out_block(cx)?;
        Some(Item::Block { label: "", #[cfg(test)] words: "", body: body.into_any_element() })
    }
}

/// For a script: the project of the open line, with the name it is drawn by, and the agent and branch that its line says.
impl SettingsView {
    pub(super) fn projects_list_describe(&self) -> String {
        let listed = self.yours_listed();
        let given = listed.iter().filter(|root| self.config.project_about(root) != crate::config::project::About::default()).count();
        let mut out = format!("  your projects: {} listed, {given} given words\n", listed.len());
        if self.yours.open
            && let Some(root) = self.yours_chosen()
        {
            out.push_str(&format!("  your project: {:?} drawn as {:?}\n", crate::projects::name_of(&root), self.config.project_label(&root)));
            out.push_str(&self.more_folders_describe());
        }
        for root in &listed {
            let (branch, agent) = (self.yours.branches.get(root), self.config.for_folder(root).default_chat_agent);
            if branch.is_some() || agent.as_deref().is_some_and(|agent| !agent.is_empty()) {
                out.push_str(&format!(
                    "    {}{}{}\n",
                    crate::projects::name_of(root),
                    branch.map_or(String::new(), |branch| format!(" | branch {branch}")),
                    agent.filter(|agent| !agent.is_empty()).map_or(String::new(), |agent| format!(" | agent {agent}")),
                ));
            }
        }
        out.push_str(&self.your_projects_taken_out_describe());
        out
    }
}
