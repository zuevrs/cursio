//! Files belongs to the Thread in front. Only the normal panel follows the
//! Thread. Result files use an explicit tree so a preview never changes cwd.
use super::*;
use super::assistants::Of;
use crate::assistant_tasks::evidence::{Facts, GitWitness, Reach, WorktreeId, assess, saved::Proof};
use crate::assistant_tasks::id::OperationId;
use crate::assistant_tasks::evidence::saved::identity;
use crate::assistant_tasks::record::Operation;
use std::path::Path;
mod path;

#[derive(Clone)]
enum Pick {
    Panel(card::View),
    Result(OperationId, String, String),
}

fn belongs(task: &Operation, tie: &Of) -> bool {
    task.owner == tie.assistant && task.project == tie.project && task.host.is_empty()
        && task.caller.host.is_empty() && task.account == tie.account && task.replaced_by.is_none()
        && task.tree.is_some() && task.report.is_some()
}

impl Workspace {
    // A closed caller can leave a readable result. A revoked caller cannot.
    fn bot_can_read(&self, task: &Operation) -> bool {
        if !self.delegate_may_read(&task.id) {
            return false;
        }
        let Some(id) = &task.caller.binding else { return true };
        let snapshot = self.assistants.store.read();
        let Some(one) = snapshot.get(&task.owner) else { return false };
        one.bindings.iter().any(|binding| {
            binding.id == *id && binding.project == task.project
                && binding.retired.is_none_or(|end| matches!(end.why, crate::assistants::binding::Ended::Closed))
                && binding.who.host.is_empty() && binding.who.agent == task.caller.agent
                && binding.who.account == task.account && binding.conversation.as_deref() == Some(task.caller.thread.as_str())
        })
    }

    fn files_for_bot(&self, pane: PaneId, cx: &gpui_kit::App) -> Option<(Of, PathBuf)> {
        if self.tabs.get(self.active)?.focused != pane {
            return None;
        }
        let tie = self.space_tie(pane, cx)?;
        let people = self.assistants.store.read();
        if !tie.host.is_empty() || self.tie_of_pane(pane, &people, cx)? != tie {
            return None;
        }
        // current_directory can invent a start directory for a terminal with no cwd.
        let cwd = self.panes.get(&pane)?.terminal.read(cx).cwd.clone()?;
        let cleared = people.clear(&tie.assistant, "", &cwd).ok()?;
        if cleared.project != tie.project {
            return None;
        }
        let root = projects::files_root_of(&cwd, self.projects.recents.list(), crate::procinfo::home().as_deref());
        let shown = crate::os_fs::canonical(root).ok()?;
        path::panel_scope(&cleared.root, &shown, &cleared.folder).then_some((tie, cwd))
    }

    fn bot_files_missing(&mut self, cx: &mut Context<Self>) {
        self.say_here(tr!("Check the assistant’s folder and Project access, then reopen Files.").to_string(), true, cx);
    }

    pub(super) fn assistant_files(&mut self, pane: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        let Some((tie, cwd)) = self.files_for_bot(pane, cx) else {
            return self.bot_files_missing(cx);
        };
        let mut rows = vec![
            (tr!("Files").to_string(), "assistant-files-folder".to_string(), Pick::Panel(card::View::Files)),
            (tr!("Changes").to_string(), "assistant-files-changes".to_string(), Pick::Panel(card::View::Changes)),
        ];
        let book = self.delegate.stores.tasks.read();
        let mut results: Vec<_> = book.all().iter().filter(|task| belongs(task, &tie)).collect();
        results.sort_by_key(|task| std::cmp::Reverse(task.changed));
        for task in results {
            let Some(proof) = Proof::read(task).filter(|proof| !proof.partial && !proof.paths.is_empty()) else {
                continue;
            };
            if !self.bot_can_read(task) {
                continue;
            }
            let Some(place) = &task.place else { continue };
            let Some(key_at_press) = identity(task) else { continue };
            for name in proof.paths {
                let key = format!("assistant-files-result-{}", rows.len() - 2);
                let label = format!("{} · {}", crate::report::redact(&place.name), name);
                rows.push((label, key, Pick::Result(task.id.clone(), key_at_press.clone(), name)));
            }
        }
        let (theme, owner) = (self.theme, cx.entity().downgrade());
        let menu = controls::build_menu(window, cx, None, move |mut menu, _, _| {
            menu = menu.min_w(px(246.0));
            for (index, (label, key, pick)) in rows.iter().cloned().enumerate() {
                if index == 2 {
                    menu = menu.separator();
                }
                let (owner, tie, cwd) = (owner.clone(), tie.clone(), cwd.clone());
                menu = menu.item(controls::menu_item(move |_, _| {
                    let row = controls::menu_line(label.clone(), controls::MenuLook::default(), true, theme);
                    probe::named(row, || key.clone())
                }).on_click(move |_, window, cx| {
                    owner.update(cx, |this, cx| {
                        if this.files_for_bot(pane, cx).as_ref() != Some(&(tie.clone(), cwd.clone())) {
                            return this.bot_files_missing(cx);
                        }
                        match &pick {
                            Pick::Panel(view) => {
                                this.turn_panel_to(None, cx);
                                this.card_open(*view, window, cx);
                            }
                            Pick::Result(id, key, name) => this.bot_result_file(pane, &tie, id, key, name, window, cx),
                        }
                    }).ok();
                }));
            }
            menu
        });
        self.show_tab_menu("assistant-files-menu", None, window.mouse_position(), menu, window, cx);
    }

    fn bot_result_file(&mut self, pane: PaneId, tie: &Of, id: &OperationId, key: &str, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        let stores = self.delegate.stores.clone();
        let task = stores.tasks.read().get(id).filter(|task| belongs(task, tie) && identity(task).as_deref() == Some(key)).cloned();
        let Some(task) = task.filter(|held| self.bot_can_read(held)) else {
            return self.bot_files_missing(cx);
        };
        let (tie, name) = (tie.clone(), name.to_owned());
        cx.spawn_in(window, async move |this, cx| {
            let checked = cx.background_executor().spawn(async move {
                let proof = Proof::read(&task)?;
                if stores.people.still(&task).is_err() {
                    return None;
                }
                if !proof.paths.contains(&name) || WorktreeId::of_task(&task) != task.tree {
                    return None;
                }
                let facts = Facts { folder: task.tree, ..Default::default() };
                let result = assess(&task, stores.tasks.now(), &stores.people, &GitWitness::default(), &facts);
                if !proof.matches(&result) {
                    return None;
                }
                let root = crate::os_fs::canonical(Path::new(&task.place.as_ref()?.path)).ok()?;
                let file = path::resolve(&root, &name)?;
                Some((task, root, file))
            }).await;
            let _ = this.update_in(cx, |this, window, cx| {
                let valid = checked.filter(|(task, root, file)| {
                    this.files_for_bot(pane, cx).is_some_and(|(now, _)| now == tie)
                        && this.bot_can_read(task)
                        && this.delegate.stores.tasks.read().get(&task.id).is_some_and(|now| {
                            belongs(now, &tie) && identity(now) == identity(task) && now.tree == WorktreeId::of(root)
                        })
                        && crate::os_fs::canonical(file).ok().as_ref() == Some(file) && file.is_file()
                });
                if let Some((_, root, file)) = valid {
                    this.preview_open_in_tree(&root, &file, None, window, cx);
                } else {
                    this.say_here(tr!("This result is no longer current. Check the task and reopen Files.").to_string(), true, cx);
                }
            });
        }).detach();
    }
}
