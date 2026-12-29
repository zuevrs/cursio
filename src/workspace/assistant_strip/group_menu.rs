use super::groups::{Groups, Target};
use super::*;
use std::collections::BTreeSet;
use std::io;

// All local windows share the same presentation. Never read a file per hover.
thread_local! {
    static UNDO: std::cell::RefCell<Option<(Groups, Groups, BTreeSet<String>)>> = const { std::cell::RefCell::new(None) };
    static LOCAL: std::cell::RefCell<Option<Groups>> = std::cell::RefCell::new(load().ok());
}

fn path() -> std::path::PathBuf {
    crate::config::data_dir().join("assistant-groups.tsv")
}

fn load() -> io::Result<Groups> {
    if cfg!(test) {
        return Ok(Groups::default());
    }
    match std::fs::read_to_string(path()) {
        Ok(text) => Groups::read(&text, |id| AssistantId::parse(id).is_some()).ok_or(io::ErrorKind::InvalidData.into()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Groups::default()),
        Err(error) => Err(error),
    }
}

pub(super) fn snapshot() -> Groups {
    LOCAL.with(|local| local.borrow().clone().unwrap_or_default())
}

fn save(before: &Groups, after: Groups, active: &BTreeSet<String>) -> io::Result<()> {
    if snapshot() != *before || before == &after {
        return Err(io::ErrorKind::AlreadyExists.into());
    }
    if !cfg!(test) {
        let file = path();
        crate::atomic_file::make_private_folders(file.parent().ok_or(io::ErrorKind::InvalidInput)?)?;
        crate::atomic_file::write_checked(&file, after.encode().as_bytes(), crate::atomic_file::PRIVATE, |_| {
            if &load()? != before {
                return Err(io::ErrorKind::AlreadyExists.into());
            }
            Ok(())
        })?;
    }
    UNDO.with(|slot| {
        if before.same_layout(&after) {
            if let Some((old, current, ids)) = slot.borrow_mut().as_mut()
                && current == before && ids == active
            {
                old.copy_folds(before, &after);
                *current = after.clone();
            }
        } else {
            slot.replace(Some((before.clone(), after.clone(), active.clone())));
        }
    });
    LOCAL.with(|local| local.replace(Some(after)));
    Ok(())
}

pub(super) fn label(number: u64) -> String {
    LOCAL.with(|local| {
        local
            .borrow()
            .as_ref()
            .map(|g| g.path(number, tr!("Group")))
            .unwrap_or_else(|| format!("{} {number}", tr!("Group")))
    })
}

enum Action {
    Move(Target),
    Rename(u64),
    Browse(Option<u64>),
    Branch(u64, Option<u64>),
    Dissolve(u64),
    Undo,
    Cancel,
    Pick { id: String, name: String },
}

#[derive(Clone)]
pub(super) struct Selection {
    before: Groups,
    picked: BTreeSet<String>,
    active: BTreeSet<String>,
    branch: Option<u64>,
    at: gpui_kit::Point<gpui_kit::Pixels>,
}

fn undo(before: &Groups, active: &BTreeSet<String>) -> Option<Groups> {
    UNDO.with(|slot| {
        let saved = slot.borrow();
        let (old, current, ids) = saved.as_ref()?;
        (current == before && ids == active).then(|| old.clone())
    })
}

impl Workspace {
    pub(super) fn toggle_assistant_group(&mut self, before: &Groups, n: u64, active: &BTreeSet<String>, cx: &mut Context<Self>) {
        let now = self.assistant_lines(cx).iter().map(|line| line.id.as_str().to_owned()).collect::<BTreeSet<_>>();
        let mut next = before.clone();
        if &now != active || !before.visible(active).contains(&n) || !next.toggle(n) || save(before, next, active).is_err() {
            LOCAL.with(|local| local.replace(load().ok()));
            self.say_here_error(tr!("Bot groups did not save").to_string(), cx);
        }
        cx.notify();
    }

    pub(super) fn assistant_groups(&mut self, selection: Selection, window: &mut Window, cx: &mut Context<Self>) {
        let Selection {
            before,
            picked,
            at,
            active,
            branch,
        } = &selection;
        let lines = self.assistant_lines(cx);
        let destinations = before.visible(active);
        let mut choices = Vec::new();
        if branch.is_none() {
            for line in lines {
                let id = line.id.as_str();
                let title = if line.twin {
                    format!(
                        "{} · {}",
                        line.name,
                        super::super::assistants::whose_words(line.reach, &line.place)
                    )
                } else {
                    line.name.clone()
                };
                let slug = probe::slug(&title, || "assistant".to_string());
                let words = match before.group(id) {
                    Some(group) => format!("{title} · {}", label(group)),
                    None => title,
                };
                let action = Action::Pick { id: id.to_owned(), name: line.name };
                choices.push((words, format!("pick-{slug}"), picked.contains(id), action));
            }
        }
        let members = choices.len();
        let mut add = |title: String, key: String, action| choices.push((title, key, false, action));
        let common = picked
            .first()
            .and_then(|id| before.group(id))
            .filter(|n| picked.iter().all(|id| before.group(id) == Some(*n)));
        if let Some(n) = *branch {
            add(
                format!("{} · {}", tr!("Back"), label(n)),
                "back".into(),
                Action::Browse(None),
            );
            add(
                tr!("Rename group\u{2026}").to_string(),
                "rename".into(),
                Action::Rename(n),
            );
            if let Some(parent) = before.parent(n) {
                add(
                    tr!("Move up one level").to_string(),
                    "branch-up".into(),
                    Action::Branch(n, before.parent(parent)),
                );
                if before.parent(parent).is_some() {
                    add(
                        tr!("Move group to top level").to_string(),
                        "branch-root".into(),
                        Action::Branch(n, None),
                    );
                }
            }
            add(
                tr!("Ungroup members").to_string(),
                "dissolve".into(),
                Action::Dissolve(n),
            );
            for dest in destinations {
                if dest != n && before.parent(n) != Some(dest) {
                    let mut cursor = Some(dest);
                    while let Some(p) = cursor {
                        if p == n {
                            break;
                        }
                        cursor = before.parent(p);
                    }
                    if cursor.is_none() {
                        add(
                            format!("{} · {}", tr!("Move group"), label(dest)),
                            format!("branch-to-{dest}"),
                            Action::Branch(n, Some(dest)),
                        );
                    }
                }
            }
        } else if !picked.is_empty() {
            let title = tr_n!(picked.len(), "New group from {n} bot", "New group from {n} bots");
            add(title, "new".into(), Action::Move(Target::New));
            if undo(before, active).is_some() {
                add(tr!("Undo").to_string(), "undo".into(), Action::Undo);
            }
            if let Some(n) = common {
                add(
                    format!("{} · {}", tr!("New subgroup"), label(n)),
                    "child".into(),
                    Action::Move(Target::Child(n)),
                );
                add(
                    tr!("Rename group\u{2026}").to_string(),
                    "rename".into(),
                    Action::Rename(n),
                );
            }
            if picked
                .iter()
                .any(|id| before.group(id).and_then(|n| before.parent(n)).is_some())
            {
                add(
                    tr!("Move up one level").to_string(),
                    "up".into(),
                    Action::Move(Target::Up),
                );
            }
            if picked.iter().any(|id| before.group(id).is_some()) {
                add(
                    tr!("Remove from group").to_string(),
                    "out".into(),
                    Action::Move(Target::Remove),
                );
            }

            let mut cursor = common;
            while let Some(n) = cursor {
                add(
                    format!("{} · {}", tr!("Move group"), label(n)),
                    format!("manage-{n}"),
                    Action::Browse(Some(n)),
                );
                cursor = before.parent(n);
            }
            for n in destinations {
                if common != Some(n) {
                    add(
                        format!("{} · {}", tr!("Move to group\u{2026}"), label(n)),
                        format!("to-{n}"),
                        Action::Move(Target::Existing(n)),
                    );
                }
            }
        }
        let position = *at;
        let theme = self.theme;
        let owner = cx.entity().downgrade();
        let selection = std::rc::Rc::new(selection);
        let popup = controls::build_menu(window, cx, Some(360.0), move |mut menu, _, cx| {
            let focus = menu.focus_handle(cx);
            menu = menu.min_w(px(220.0)).label(tr!("Group bots"));
            for (index, (words, key, checked, action)) in choices.into_iter().enumerate() {
                if members > 0 && (index == members || index == members + 1) {
                    menu = menu.separator();
                }
                let this = owner.clone();
                let state = std::rc::Rc::clone(&selection);
                let focus = focus.clone();
                let face = match &action {
                    Action::Pick { id, name } => Some((id.clone(), name.clone())),
                    _ => None,
                };
                let icon = match &action {
                    Action::Move(Target::New) => assets::PLUS,
                    Action::Move(Target::Child(_)) => assets::FOLDER_PLUS,
                    Action::Rename(_) => assets::PENCIL,
                    Action::Undo => assets::UNDO,
                    Action::Browse(None) => assets::CHEVRON_LEFT,
                    Action::Move(Target::Up) | Action::Branch(_, _) => assets::CHEVRON_UP,
                    _ => assets::FOLDER,
                };
                menu = menu.item(
                    controls::menu_item(move |_, _| {
                        let row = if let Some((id, name)) = &face {
                            let trailing = if checked { assets::CHECK } else { assets::BLANK };
                            div().w_full().h(px(controls::MENU_ROW)).flex().items_center().gap(px(design::SM))
                                .child(bot_avatar(id, name, theme))
                                .child(div().flex_1().min_w_0().truncate().text_size(px(12.5)).text_color(theme.text).child(words.clone()))
                                .child(glyph(trailing, controls::ICON, theme.text_dim))
                        } else {
                            let look = controls::MenuLook { icon: Some(icon), ..Default::default() };
                            controls::menu_line(words.clone(), look, true, theme)
                        };
                        probe::named(row, || format!("assistant-group-{key}"))
                    })
                    .on_click(move |_, window, cx| {
                        this.update(cx, |this, cx| {
                            // Escape and click-away dismiss the native popup. A queued
                            // Return must not change a group or close a replacement menu.
                            let action = if this.sidebar.menu.is_some() && this.sidebar.menu_focus.as_ref() == Some(&focus) {
                                &action
                            } else {
                                &Action::Cancel
                            };
                            if matches!(action, Action::Cancel) { return }
                            this.close_tab_menu(window, cx);
                            let active = this
                                .assistant_lines(cx)
                                .iter()
                                .map(|line| line.id.as_str().to_owned())
                                .collect();
                            if active != state.active || snapshot() != state.before {
                                this.refresh_groups(&state, window, cx);
                                return;
                            }
                            let mut next = (*state).clone();
                            let mut groups = next.before.clone();
                            let changed = match action {
                                Action::Pick { id, .. } => {
                                    if !next.picked.remove(id) {
                                        next.picked.insert(id.clone());
                                    }
                                    this.assistant_groups(next, window, cx);
                                    return;
                                }
                                Action::Browse(branch) => {
                                    next.branch = *branch;
                                    this.assistant_groups(next, window, cx);
                                    return;
                                }
                                Action::Rename(_) | Action::Move(Target::New | Target::Child(_)) => {
                                    let group = if let Action::Rename(n) = action {
                                        Some(*n)
                                    } else {
                                        None
                                    };
                                    let parent = if let Action::Move(Target::Child(n)) = action {
                                        Some(*n)
                                    } else {
                                        None
                                    };
                                    let preset = group.map(|n| groups.title(n, tr!("Group"))).unwrap_or_default();
                                    if let Ok(state) = serde_json::to_string(&(
                                        next.before.encode(),
                                        next.picked,
                                        group,
                                        parent,
                                        active,
                                    )) {
                                        this.ask_group_name(state, preset, window, cx);
                                    }
                                    return;
                                }
                                Action::Move(target) => groups.apply(&next.picked, &active, *target),
                                Action::Branch(n, to) => groups.move_branch(*n, *to, &active, tr!("Group")),
                                Action::Dissolve(n) => groups.dissolve(*n, &active, tr!("Group")),
                                Action::Undo => {
                                    let Some(old) = undo(&next.before, &active) else { return };
                                    groups = old;
                                    true
                                }
                                Action::Cancel => return,
                            };
                            if !changed {
                                this.say_here_error(tr!("Group name already exists").to_string(), cx);
                                this.assistant_groups(next, window, cx);
                            } else if save(&next.before, groups, &active).is_err() {
                                this.refresh_groups(&next, window, cx);
                            } else if matches!(action, Action::Undo) {
                                UNDO.with(|slot| slot.replace(None));
                            }
                            cx.notify();
                        })
                        .ok();
                    }),
                );
            }
            menu
        });
        self.show_tab_menu("assistant-groups", None, position, popup, window, cx);
    }

    fn refresh_groups(&mut self, state: &Selection, window: &mut Window, cx: &mut Context<Self>) {
        LOCAL.with(|local| local.replace(load().ok()));
        self.say_here_error(tr!("Bot groups did not save").to_string(), cx);
        let active: BTreeSet<_> = self
            .assistant_lines(cx)
            .iter()
            .map(|line| line.id.as_str().to_owned())
            .collect();
        let picked = state.picked.intersection(&active).cloned().collect();
        if !active.is_empty() {
            self.assistant_groups(
                Selection {
                    before: snapshot(),
                    picked,
                    active,
                    branch: None,
                    at: state.at,
                },
                window,
                cx,
            );
        }
        cx.notify();
    }

    pub(super) fn group_from_row(
        &mut self,
        id: &AssistantId,
        at: gpui_kit::Point<gpui_kit::Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let active: BTreeSet<_> = self
            .assistant_lines(cx)
            .iter()
            .map(|line| line.id.as_str().to_owned())
            .collect();
        if !active.contains(id.as_str()) {
            return;
        }
        let selection = Selection {
            before: snapshot(),
            active,
            branch: None,
            picked: BTreeSet::from([id.as_str().to_owned()]),
            at,
        };
        self.assistant_groups(selection, window, cx);
    }
}

const NAME_GROUP: &str = "assistant-group-name";

impl Workspace {
    fn ask_group_name(&mut self, state: String, preset: String, window: &mut Window, cx: &mut Context<Self>) {
        let ask = crate::palette::Ask {
            what: NAME_GROUP,
            state,
            hint: tr!("Name the group").to_string(),
            preset,
        };
        let theme = self.theme;
        let palette = cx.new(|cx| crate::palette::Palette::asking_name(ask, theme, window, cx));
        self.show_palette(palette, window, cx);
    }

    pub(in crate::workspace) fn assistant_group_answered(
        &mut self,
        what: &str,
        state: &str,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if what != NAME_GROUP {
            return false;
        }
        let name = text.trim();
        if !super::groups::valid_name(name) {
            self.ask_group_name(state.to_owned(), name.to_owned(), window, cx);
            return true;
        }
        let active = self
            .assistant_lines(cx)
            .iter()
            .map(|line| line.id.as_str().to_owned())
            .collect();
        let mut change = || {
            type Draft = (String, BTreeSet<String>, Option<u64>, Option<u64>, BTreeSet<String>);
            let (old, picked, group, parent, original) = serde_json::from_str::<Draft>(state).ok()?;
            let before = snapshot();
            if original != active || before.encode() != old || picked.is_empty() || !picked.is_subset(&active) {
                return None;
            }
            let mut next = before.clone();
            let number = match group {
                Some(n) if before.visible(&active).contains(&n) => n,
                None if next.apply(&picked, &active, parent.map_or(Target::New, Target::Child)) => {
                    next.group(picked.first()?)?
                }
                _ => return None,
            };
            if !next.rename(number, name) {
                self.say_here_error(tr!("Group name already exists").to_string(), cx);
                self.ask_group_name(state.to_owned(), name.to_owned(), window, cx);
                return Some(());
            }
            if next == before {
                return Some(());
            }
            save(&before, next, &active).ok()
        };
        if change().is_none() {
            LOCAL.with(|local| local.replace(load().ok()));
            self.say_here_error(tr!("Bot groups did not save").to_string(), cx);
        }
        cx.notify();
        true
    }
}
