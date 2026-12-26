use super::groups::{Groups, Target};
use super::*;
use std::collections::{BTreeMap, BTreeSet};
use std::io;

// All local windows share the same presentation. Never read a file per hover.
thread_local! {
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

fn save(before: &Groups, after: Groups) -> io::Result<()> {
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
    LOCAL.with(|local| local.replace(Some(after)));
    Ok(())
}

pub(super) fn label(number: u64) -> String {
    snapshot().name(number).map(str::to_owned).unwrap_or_else(|| format!("{} {number}", tr!("Group")))
}

#[derive(Clone)]
enum Action {
    Toggle(String),
    Move(Target),
    Rename(u64),
}

#[derive(Clone)]
pub(super) struct Selection {
    before: Groups,
    picked: BTreeSet<String>,
    at: gpui_kit::Point<gpui_kit::Pixels>,
}

impl Workspace {
    pub(super) fn assistant_groups(&mut self, selection: Selection, window: &mut Window, cx: &mut Context<Self>) {
        let Selection { before, picked, at } = &selection;
        let lines = self.assistant_lines(cx);
        let mut destinations = BTreeMap::new();
        let mut choices = Vec::new();
        if !picked.is_empty() {
            choices.push((tr!("New group").to_string(), "new".to_string(), false, Action::Move(Target::New)));
            for line in &lines {
                if let Some(number) = before.group(line.id.as_str()) {
                    destinations.entry(number).or_insert(&line.name);
                }
            }
            for (number, name) in destinations {
                if !picked.iter().all(|id| before.group(id) == Some(number)) {
                    choices.push((format!("{} · {name}", label(number)), format!("to-{number}"), false, Action::Move(Target::Existing(number))));
                }
            }
            if let Some(number) = picked.first().and_then(|id| before.group(id)) {
                if picked.iter().all(|id| before.group(id) == Some(number)) {
                    choices.push((tr!("Rename group\u{2026}").to_string(), "rename".to_string(), false, Action::Rename(number)));
                }
            }
            if picked.iter().any(|id| before.group(id).is_some()) {
                choices.push((tr!("Remove from group").to_string(), "out".to_string(), false, Action::Move(Target::Remove)));
            }
        }
        let actions = choices.len();
        for line in lines {
            let id = line.id.as_str();
            let title = if line.twin {
                format!("{} · {}", line.name, super::super::assistants::whose_words(line.reach, &line.place))
            } else {
                line.name
            };
            let slug = probe::slug(&title, || "assistant".to_string());
            let words = match before.group(id) {
                Some(group) => format!("{title} · {}", label(group)),
                None => title,
            };
            choices.push((words, format!("pick-{slug}"), picked.contains(id), Action::Toggle(id.to_string())));
        }
        let position = *at;
        let theme = self.theme;
        let owner = cx.entity().downgrade();
        let popup = controls::build_menu(window, cx, Some(360.0), move |mut menu, _, _| {
            menu = menu.min_w(px(220.0));
            for (index, (words, key, checked, action)) in choices.into_iter().enumerate() {
                if index == actions && actions > 0 {
                    menu = menu.separator();
                }
                let this = owner.clone();
                let state = selection.clone();
                menu = menu.item(controls::menu_item(move |_, _| {
                    let look = controls::MenuLook { icon: Some(if checked { assets::CHECK } else { assets::BLANK }), ..Default::default() };
                    probe::named(controls::menu_line(words.clone(), look, true, theme), || format!("assistant-group-{key}"))
                }).on_click(move |_, window, cx| {
                    this.update(cx, |this, cx| {
                        this.close_tab_menu(window, cx);
                        let mut next = state.clone();
                        match &action {
                            Action::Toggle(id) => {
                                if !next.picked.remove(id) {
                                    next.picked.insert(id.clone());
                                }
                                this.assistant_groups(next, window, cx);
                            }
                            Action::Rename(_) | Action::Move(Target::New) => {
                                let group = if let Action::Rename(n) = &action { Some(*n) } else { None };
                                let preset = group.map(label).unwrap_or_default();
                                if let Ok(state) = serde_json::to_string(&(next.before.encode(), next.picked, group)) {
                                    this.ask_group_name(state, preset, window, cx);
                                }
                            }
                            Action::Move(target) => {
                                let active = this.assistant_lines(cx).iter().map(|line| line.id.as_str().to_string()).collect();
                                let mut groups = next.before.clone();
                                if snapshot() != next.before || !groups.apply(&next.picked, &active, *target) || save(&next.before, groups).is_err() {
                                    LOCAL.with(|local| local.replace(load().ok()));
                                    this.say_here_error(tr!("Assistant groups did not save").to_string(), cx);
                                }
                                cx.notify();
                            }
                        }
                    }).ok();
                }));
            }
            menu
        });
        self.show_tab_menu("assistant-groups", None, position, popup, window, cx);
    }

    pub(super) fn group_from_row(&mut self, id: &AssistantId, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let selection = Selection { before: snapshot(), picked: BTreeSet::from([id.as_str().to_owned()]), at };
        self.assistant_groups(selection, window, cx);
    }
}

const NAME_GROUP: &str = "assistant-group-name";

impl Workspace {
    fn ask_group_name(&mut self, state: String, preset: String, window: &mut Window, cx: &mut Context<Self>) {
        let ask = crate::palette::Ask { what: NAME_GROUP, state, hint: tr!("Name the group").to_string(), preset };
        let theme = self.theme;
        let palette = cx.new(|cx| crate::palette::Palette::asking_name(ask, theme, window, cx));
        self.show_palette(palette, window, cx);
    }

    pub(in crate::workspace) fn assistant_group_answered(&mut self, what: &str, state: &str, text: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if what != NAME_GROUP {
            return false;
        }
        let name = text.trim();
        if !super::groups::valid_name(name) {
            self.ask_group_name(state.to_owned(), name.to_owned(), window, cx);
            return true;
        }
        let active = self.assistant_lines(cx).iter().map(|line| line.id.as_str().to_owned()).collect();
        let change = || {
            let (old, picked, group) = serde_json::from_str::<(String, BTreeSet<String>, Option<u64>)>(state).ok()?;
            let before = snapshot();
            if before.encode() != old || picked.is_empty() || !picked.is_subset(&active) {
                return None;
            }
            let mut next = before.clone();
            let number = match group {
                Some(n) if picked.iter().all(|id| before.group(id) == Some(n)) => n,
                None if next.apply(&picked, &active, Target::New) => next.group(picked.first()?)?,
                _ => return None,
            };
            next.rename(number, name).then_some(())?;
            save(&before, next).ok()
        };
        if change().is_none() {
            LOCAL.with(|local| local.replace(load().ok()));
            self.say_here_error(tr!("Assistant groups did not save").to_string(), cx);
        }
        cx.notify();
        true
    }
}
