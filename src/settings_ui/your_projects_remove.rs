//! The rest of the fold `Your projects` (pack_wv_set_rest_a, row 3 of the survey): where the project of the form is set up (its folder, the config file that its table is kept in, and the folder its Worktrees are made in), `Remove` with the
//! question it asks first, and the projects that were taken out of the list, each with `Put back`. A project is renamed by the name box above (`your_projects.rs`); it is removed by writing
//! `removed = true` in its own table of the config (`[projects."/folder"]`, `Pick::ProjectRemoved`), which takes it out of every list the window makes of projects and does nothing else:
//! the folder, its Worktrees and its sessions are never touched. The question names what stays on the disk, and the way back is on the page: a project that was taken out is listed
//! under the form with `Put back`, which takes the key out of the file again.

use super::*;
use std::path::{Path, PathBuf};

/// What stands over the projects that were taken out.
const TAKEN_OUT: &str = tr_const!("Taken out of the list");

impl SettingsView {
    /// Where the project is set up, in the words of the page: its folder, and where its Worktrees are made (none to say where `worktree_dir` is no whole path). Nothing is read from the disk,
    /// so a folder that is gone is told as well as one that is there.
    pub(super) fn project_places(&self, root: &Path) -> (String, Option<String>) {
        let home = super::roots::home();
        let folder = crate::projects::shown(root, home.as_deref());
        let holder = match self.config.worktree_dir.as_deref().map(|setting| crate::worktree::resolve_dir(setting, home.as_deref())) {
            Some(Err(_)) => None,
            Some(Ok(dir)) => crate::worktree::holder(root, Some(&dir)),
            None => crate::worktree::holder(root, None),
        }
        .map(|holder| crate::worktree::shown(&holder, home.as_deref()));
        (folder, holder)
    }

    /// The rows under the form that say where the project is set up, in the order they are drawn: its folder, the config file that the table of the project (`[projects."/folder"]`) is
    /// written in and read from (the one file of the window, which is the answer to where a project's name, logo, account and the rest are kept), and where its Worktrees are made when that is known.
    pub(super) fn project_setup_lines(&self, root: &Path) -> Vec<String> {
        let (folder, holder) = self.project_places(root);
        let file = crate::projects::shown(&crate::config::config_path(), super::roots::home().as_deref());
        let mut lines = vec![tr_f!("Folder: {}", folder), tr_f!("Config file: {}", file)];
        lines.extend(holder.map(|holder| tr_f!("Worktrees: {}", holder)));
        lines
    }

    /// What is asked before a project is taken out: that it is taken out of the list and of nothing else, and what stays on the disk (the folder and the Worktrees).
    pub(super) fn remove_question(&self, root: &Path) -> String {
        let (folder, holder) = self.project_places(root);
        let label = self.config.project_label(root);
        match holder {
            Some(holder) => tr_f!(
                "Take {label} out of the list? Nothing on the disk is deleted: the folder {folder} and the Worktrees in {holder} stay where they are.",
                label = label,
                folder = folder,
                holder = holder
            ),
            None => tr_f!("Take {label} out of the list? Nothing on the disk is deleted: the folder {folder} stays where it is.", label = label, folder = folder),
        }
    }

    /// Under the form: where the project is set up, and `Remove`, which asks before it does anything.
    pub(super) fn project_setup_block(&self, chosen: &Path, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let asking = self.yours.asking.as_deref() == Some(chosen);
        let dim = |text: String| div().px(px(controls::MD)).text_size(px(12.0)).text_color(theme.text_dim).child(SharedString::from(text));
        let column = div().flex_none().flex().flex_col().gap(px(controls::SM)).children(self.project_setup_lines(chosen).into_iter().map(dim));
        if !asking {
            return column.child(
                div().flex().items_center().px(px(controls::MD)).child(named(
                    controls::destructive_button("your-project-remove", tr!("Remove"), false, theme)
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.remove_ask(cx))),
                    || "your-project-remove".to_string(),
                )),
            );
        }
        column.child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(controls::SM))
                .px(px(controls::MD))
                .child(div().text_size(px(12.5)).line_height(px(18.0)).text_color(theme.text).child(SharedString::from(self.remove_question(chosen))))
                .child(named(
                    controls::destructive_button("your-project-remove-yes", tr!("Take it out"), true, theme)
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.remove_it(cx))),
                    || "your-project-remove-yes".to_string(),
                ))
                .child(named(
                    widgets::button("your-project-remove-no", tr!("Keep it"), Kind::Quiet, theme).on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.remove_keep(cx))),
                    || "your-project-remove-no".to_string(),
                )),
        )
    }

    /// The projects that were taken out, each with the way back; none while the file takes none out.
    pub(super) fn taken_out_block(&self, cx: &mut Context<Self>) -> Option<Div> {
        let removed = self.config.projects_removed();
        if removed.is_empty() {
            return None;
        }
        let theme = self.theme;
        let home = super::roots::home();
        let rows: Vec<Div> = removed
            .into_iter()
            .enumerate()
            .map(|(ix, root)| {
                let name = self.config.project_label(&root);
                let folder = crate::projects::shown(&root, home.as_deref());
                let probe = format!("your-project-back-{}", ix + 1);
                let name_of_probe = probe.clone();
                div()
                    .flex()
                    .items_center()
                    .gap(px(controls::SM))
                    .px(px(controls::MD))
                    .child(div().flex_1().min_w_0().text_size(px(13.0)).text_color(theme.text).child(SharedString::from(format!("{name} \u{b7} {folder}"))))
                    .child(named(
                        widgets::button(SharedString::from(probe), tr!("Put back"), Kind::Quiet, theme)
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.put_project_back(root.clone(), cx))),
                        move || name_of_probe.clone(),
                    ))
            })
            .collect();
        Some(
            div()
                .flex_none()
                .flex()
                .flex_col()
                .gap(px(controls::SM))
                .child(div().px(px(controls::MD)).text_size(px(12.0)).text_color(theme.text_dim).child(tr!(TAKEN_OUT)))
                .children(rows),
        )
    }

    /// The line a script reads: how many projects were taken out of the list.
    pub(super) fn your_projects_taken_out_describe(&self) -> String {
        format!("  taken out: {}\n", self.config.projects_removed().len())
    }

    /// A press on `Remove`: the question is asked about the project of the form, and nothing is picked yet.
    fn remove_ask(&mut self, cx: &mut Context<Self>) {
        self.yours.asking = self.yours_chosen();
        cx.notify();
    }

    /// A press on `Keep it`: the question goes, and the project is as it was.
    fn remove_keep(&mut self, cx: &mut Context<Self>) {
        self.yours.asking = None;
        cx.notify();
    }

    /// A press on `Take it out`: the project that was asked about is taken out of the list, if it is still the one of the form (the question is about that one and no other); the form goes to
    /// the next project the window lists, as it does once the file says it.
    fn remove_it(&mut self, cx: &mut Context<Self>) {
        let Some(root) = self.yours.asking.take() else { return };
        if self.yours_chosen().as_ref() != Some(&root) {
            cx.notify();
            return;
        }
        let key = self.project_key_of(&root);
        self.pick(Pick::ProjectRemoved(key, true), cx);
        self.yours.chosen = None;
        cx.notify();
    }

    /// A press on `Put back`: the key goes out of the file, and the project is listed again.
    fn put_project_back(&mut self, root: PathBuf, cx: &mut Context<Self>) {
        let key = self.project_key_of(&root);
        self.pick(Pick::ProjectRemoved(key, false), cx);
        cx.notify();
    }
}
