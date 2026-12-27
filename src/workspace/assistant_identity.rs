//! Local picture preferences. One file per stable id keeps independent edits independent.
use super::*;
use crate::assistants::id::AssistantId;
use choices::Choice;
use std::cell::RefCell;
use std::collections::HashMap;

mod choices;

thread_local! {
    // All GPUI windows share the UI thread. Avoid reading from disk on every rail frame.
    static PICKS: RefCell<HashMap<String, Choice>> = RefCell::default();
}

fn file(id: &AssistantId) -> std::path::PathBuf {
    crate::config::data_dir().join("assistant-avatars").join(id.as_str())
}

fn picked(id: &str) -> Choice {
    PICKS.with_borrow_mut(|cache| {
        if let Some(choice) = cache.get(id) {
            return *choice;
        }
        let Some(valid) = AssistantId::parse(id) else { return Choice::Initials };
        let Ok(choice) = choices::stored(&file(&valid)) else { return Choice::Initials };
        cache.insert(id.to_owned(), choice);
        choice
    })
}

impl Choice {
    fn icon(self) -> Option<&'static str> {
        match self {
            Self::Initials => None,
            Self::Star => Some(assets::STAR),
            Self::Bot => Some(assets::BOT),
            Self::Book => Some(assets::BOOK),
            Self::Shield => Some(assets::SHIELD),
            Self::Bolt => Some(assets::ZAP),
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Initials => tr!("Use initials"),
            Self::Star => tr!("Star"),
            Self::Bot => tr!("Robot"),
            Self::Book => tr!("Book"),
            Self::Shield => tr!("Shield"),
            Self::Bolt => tr!("Lightning"),
        }
    }
}

pub(crate) fn picture_label(path: &str) -> &'static str {
    Choice::ALL.into_iter().find(|choice| choice.icon() == Some(path))
        .unwrap_or(Choice::Initials).label()
}

pub(crate) fn avatar(id: &str) -> Option<&'static str> {
    picked(id).icon()
}

/// Page and addressee carry a static asset slot. An empty slot follows the current name.
pub(crate) fn face(path: &'static str, name: &str) -> widgets::Face {
    if !path.is_empty() {
        return widgets::Face::Glyph(path);
    }
    let mut words = name.split_whitespace();
    let first = words.next().unwrap_or("?");
    let last = words.next_back().unwrap_or("");
    let letters = format!("{}{}", crate::graphemes::head(first, 1), crate::graphemes::head(last, 1));
    widgets::Face::Initials(crate::graphemes::head(&letters.to_uppercase(), 2).to_owned())
}

impl Workspace {
    pub(super) fn assistant_identity_menu(&mut self, pane: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tie) = self.space_tie(pane, cx) else {
            self.say_here(tr!("That assistant is not there any more").to_string(), true, cx);
            return;
        };
        let snapshot = self.assistants.store.read();
        if let Some(one) = snapshot.get(&tie.assistant).filter(|one| one.is_active()) {
            self.pick_avatar(tie.assistant, one.revision, window, cx);
        } else {
            self.say_here(tr!("That assistant is not there any more").to_string(), true, cx);
        }
    }

    pub(super) fn pick_avatar(&mut self, id: AssistantId, revision: u64, window: &mut Window, cx: &mut Context<Self>) {
        if self.machine.is_some() { return }
        let snapshot = self.assistants.store.read();
        let Some(one) = snapshot.get(&id).filter(|one| one.is_active() && one.revision == revision) else {
            self.say_here(tr!("Reopen the avatar menu for this assistant").to_string(), true, cx);
            return;
        };
        let profile = std::rc::Rc::new(one.clone());
        let theme = self.theme;
        let owner = cx.entity().downgrade();
        let Ok(opened) = choices::record(&file(&id)) else {
            self.say_here(tr!("The avatar was not saved").to_string(), true, cx);
            return;
        };
        let current = Choice::read(opened.as_deref().unwrap_or_default());
        // Another window may have saved a new picture even if this menu is cancelled.
        let previous = PICKS.with_borrow_mut(|cache| cache.insert(id.as_str().to_owned(), current));
        if previous != Some(current) {
            self.assistants.pages.borrow_mut().clear();
            cx.refresh_windows();
        }
        let popup = controls::build_menu(window, cx, None, move |menu, _, _| {
            let mut menu = menu.min_w(px(174.0));
            for choice in Choice::ALL {
                let owner = owner.clone();
                let profile = profile.clone();
                let opened = opened.clone();
                menu = menu.item(controls::menu_item(move |_, _| {
                    let look = controls::MenuLook {
                        icon: choice.icon(),
                        note: (choice == current).then(|| tr!("Selected").into()),
                        ..Default::default()
                    };
                    probe::named(controls::menu_line(choice.label(), look, true, theme), || format!("assistant-avatar-{}", choice.key()))
                }).on_click(move |_, window, cx| {
                    owner.update(cx, |this, cx| {
                        this.close_tab_menu(window, cx);
                        this.save_avatar(&profile, opened.as_deref(), choice, cx);
                    }).ok();
                }));
            }
            menu
        });
        self.show_tab_menu("assistant-avatar", None, window.mouse_position(), popup, window, cx);
    }

    fn save_avatar(&mut self, profile: &crate::assistants::record::Assistant, opened: Option<&[u8]>, choice: Choice, cx: &mut Context<Self>) {
        let id = &profile.id;
        let target = file(id);
        if self.machine.is_some() || crate::atomic_file::make_private_folders(target.parent().unwrap()).is_err() {
            self.say_here(tr!("The avatar was not saved").to_string(), true, cx);
            return;
        }
        let turn = crate::install::hold(&target);
        let snapshot = self.assistants.store.read();
        let active = snapshot.get(id).filter(|one| one.is_active() && crate::assistants::persona_save::same_owner(profile, one)).map(|one| one.revision);
        let Ok(record) = choices::record(&target) else {
            self.say_here(tr!("The avatar was not saved").to_string(), true, cx);
            return;
        };
        let latest = Choice::read(record.as_deref().unwrap_or_default());
        if turn.gave_up() || !choices::can_apply(active, profile.revision, record.as_deref(), opened) {
            PICKS.with_borrow_mut(|cache| {
                cache.insert(id.as_str().to_owned(), latest);
            });
            self.assistants.pages.borrow_mut().clear();
            cx.refresh_windows();
            self.say_here(tr!("Reopen the avatar menu for this assistant").to_string(), true, cx);
            return;
        }
        if crate::atomic_file::write_quick(&target, choice.key().as_bytes(), crate::atomic_file::PRIVATE).is_err() {
            self.say_here(tr!("The avatar was not saved").to_string(), true, cx);
            return;
        }
        PICKS.with_borrow_mut(|cache| {
            cache.insert(id.as_str().to_owned(), choice);
        });
        self.assistants.pages.borrow_mut().clear();
        cx.refresh_windows();
        cx.notify();
    }
}
