//! The history of one file in the foot of the Changes panel (`ship_depth` is the rest of what the foot says beside the commit): the line `File history` of the
//! menu of a file opens the panel on the Changes view with a section that lists the commits that touched the file, the newest first and renames followed
//! (`gitops::file_log`, `cursio git log FILE`), and a press on one shows the file as that commit had it, under the name it had there, in the viewer that
//! `View at HEAD` and the palette's `Open File at Revision` use (`preview_open_at`). It is read once, out of the way of the window, when it is asked for.

use super::ship_depth::{ROW, SHOWN};
use super::*;
use crate::design::{self, Tone};
use crate::gitops::{self, FileCommit};
use crate::workspace::ship::{self, Do, ask, field};
use serde_json::Value;
use crate::design::{Form, Shaped};

/// The history that the foot shows: of which file of which project, and what git said of it once it did.
pub(in crate::workspace) struct History {
    pub root: PathBuf,
    /// The path of the file inside the project as git says it (what the title shows and `file_log` is asked).
    pub rel: String,
    /// What git said; none while it is being asked.
    pub commits: Option<Result<Vec<FileCommit>, gitops::Error>>,
    pub reading: Option<Task<()>>,
}

impl Workspace {
    /// The line `File history` of the menu of a file: the Changes view is shown, and the commits that touched the file are asked for.
    pub(in crate::workspace) fn history_open(&mut self, path: &Path, window: &mut Window, cx: &mut Context<Self>) {
        let Ok((place, root)) = self.ship_target() else { return };
        if !self.files.tree.as_ref().is_some_and(|tree| self.in_repository(tree)) {
            self.say_here(tr!("The history is of a project that git keeps, and this folder is not in one").to_string(), true, cx);
            return;
        }
        let Some(rel) = path.strip_prefix(&root).ok().map(|rel| crate::os_paths::with_slashes(&rel.to_string_lossy()).into_owned()).filter(|rel| !rel.is_empty()) else {
            self.say_here(tr!("That file is not in the project that the Changes panel shows").to_string(), true, cx);
            return;
        };
        self.card_open(View::Changes, window, cx);
        let key = (root.clone(), rel.clone());
        let asked = root.clone();
        let what = Do::FileLog(rel.clone());
        let work = cx.spawn(async move |this, cx| {
            let at = asked.clone();
            let said = cx.background_executor().spawn(async move { ask(&place, &at, &what) }).await;
            let _ = this.update(cx, |this, cx| this.history_read(key, said, cx));
        });
        self.files.card.ship.depth.history = Some(History { root, rel, commits: None, reading: Some(work) });
        cx.notify();
    }

    /// What git said of the file: shown if it is still the file that the section is about.
    fn history_read(&mut self, key: (PathBuf, String), said: Result<Value, gitops::Error>, cx: &mut Context<Self>) {
        let Some(history) = self.files.card.ship.depth.history.as_mut().filter(|history| history.root == key.0 && history.rel == key.1) else { return };
        history.reading = None;
        history.commits = Some(said.map(|value| field::<Vec<FileCommit>>(&value, "commits").unwrap_or_default()));
        cx.notify();
    }

    /// The section: the file's name over its commits, and Close. Nothing while the history was not asked for, or is of another project.
    pub(in crate::workspace) fn history_view(&self, shown: &Path, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let theme = self.theme;
        let history = self.files.card.ship.depth.history.as_ref().filter(|history| history.root == shown)?;
        let name = Path::new(&history.rel).file_name().map_or_else(|| history.rel.clone(), |name| name.to_string_lossy().into_owned());
        let mut column = div().flex_none().flex().flex_col().child(
            div()
                .flex_none()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .px(px(design::SM))
                        .pt(px(design::XS))
                        .text_size(px(11.0))
                        .text_color(theme.text_faint)
                        .child(SharedString::from(tr_f!("History of {name}", name = name))),
                )
                .child(probe::named(
                    small_button("ship-history-close", tr!("Close"), false, theme).on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.history_close(window, cx))),
                    || "ship-history-close".to_string(),
                )),
        );
        match history.commits.as_ref() {
            None => column = column.child(said(tr!("Reading\u{2026}"), theme)),
            Some(Err(error)) => column = column.child(said(tr_f!("The history did not load: {why}", why = ship::explain(error).0), theme)),
            Some(Ok(all)) if all.is_empty() => column = column.child(said(tr!("No commit touches this file yet"), theme)),
            Some(Ok(all)) => {
                let mono = SharedString::from(self.config.font.family.clone());
                let mut rows = div().id("ship-history-rows").flex_none().flex().flex_col().max_h(px(ROW * SHOWN as f32)).overflow_y_scroll();
                for (ix, found) in all.iter().enumerate() {
                    let commit = &found.commit;
                    let renamed = found.path != history.rel;
                    let hint = if renamed { tr_f!("{short} by {author}, as {path}", short = commit.short, author = commit.author, path = found.path) } else { tr_f!("{short} by {author}", short = commit.short, author = commit.author) };
                    rows = rows.child(probe::named(
                        div()
                            .id(("ship-history", ix))
                            .flex_none()
                            .h(px(ROW))
                            .px(px(design::SM))
                            .flex()
                            .items_center()
                            .gap(px(design::SM))
                            .shaped(Form::Chip)
                            .cursor_pointer()
                            .eased_hover_tone(&theme, Tone::Raised)
                            .tooltip(widgets::tip_with(commit.subject.clone(), hint, theme))
                            .child(div().flex_none().font_family(mono.clone()).text_size(px(10.5)).text_color(theme.text_faint).child(SharedString::from(commit.short.clone())))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_size(px(11.5))
                                    .text_color(if ix == 0 { theme.text } else { theme.text_dim })
                                    .child(SharedString::from(commit.subject.clone())),
                            )
                            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.history_show(ix, window, cx))),
                        move || format!("ship-history-{ix}"),
                    ));
                }
                column = column.child(rows);
            }
        }
        Some(column.into_any_element())
    }

    /// A press on a commit of the list: the file as that commit had it, under the name it had there, in the viewer.
    fn history_show(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(history) = self.files.card.ship.depth.history.as_ref() else { return };
        let Some(Ok(all)) = history.commits.as_ref() else { return };
        let Some(found) = all.get(ix) else { return };
        // The name that the commit had the file under is git's, from the top of the working tree, which is not the project's folder when that is a folder inside the tree (b4014).
        let (path, oid) = (gitops::top_asked(&history.root).join(&found.path), found.commit.oid.clone());
        self.preview_open_at(&path, &oid, window, cx);
    }

    /// Close: the section is put away.
    pub(in crate::workspace) fn history_close(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        self.files.card.ship.depth.history = None;
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_command_line_of_a_history_names_the_file_after_two_dashes_whatever_it_begins_with() {
        assert_eq!(Do::FileLog("src/a.rs".to_string()).words(), ["log", "--", "src/a.rs"]);
        assert_eq!(Do::FileLog("-x".to_string()).words(), ["log", "--", "-x"]);
    }

    #[test]
    fn the_menu_of_a_file_of_this_mac_has_its_history_and_a_folder_and_a_file_of_another_computer_have_none() {
        let keys = |dir: bool, far: bool, changed: bool| -> Vec<String> {
            Workspace::files_menu_items(dir, far, changed, &crate::workspace::Who::Nobody, None).into_iter().map(|(_, key, _)| key).collect()
        };
        assert!(keys(false, false, false).contains(&"file-history".to_string()), "a file that has not changed has a history too");
        assert!(keys(false, false, true).contains(&"file-history".to_string()));
        assert!(!keys(true, false, false).contains(&"file-history".to_string()), "a folder is not one file");
        assert!(!keys(false, true, false).contains(&"file-history".to_string()), "the git of another computer is not asked from here");
        let items = Workspace::files_menu_items(false, false, false, &crate::workspace::Who::Nobody, None);
        let line = items.iter().find(|(_, key, _)| key == "file-history").expect("the line");
        assert_eq!((line.0.as_str(), line.2), ("File history", FilesDo::History));
    }
}
