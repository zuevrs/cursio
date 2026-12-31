//! Local picture preferences. One file per stable id keeps independent edits independent.
use super::*;
use crate::assistants::id::AssistantId;
use crate::design::{Lit, Surface};
use choices::{Choice, Picker};
use std::cell::RefCell;
use std::collections::HashMap;

mod bloub;
mod choices;
pub(crate) use bloub::{BloubState, Preset, stagger};

thread_local! {
    // All GPUI windows share the UI thread. Avoid reading from disk on every rail frame.
    static PICKS: RefCell<HashMap<String, Choice>> = RefCell::default();
}

fn file(id: &AssistantId) -> std::path::PathBuf {
    crate::config::data_dir().join("assistant-avatars").join(id.as_str())
}

fn picked(id: &str) -> Choice {
    PICKS.with_borrow_mut(|cache| {
        if let Some(choice) = cache.get(id) { return *choice }
        let Some(valid) = AssistantId::parse(id) else { return Choice::Initials };
        let choice = match choices::record(&file(&valid)) {
            Ok(Some(bytes)) => Choice::read(&bytes),
            Err(_) => Choice::Initials,
            Ok(None) => {
                // Allocate in creation order, even if a Room draws the newest bot first.
                // Reserve manual picks first. Browsing and cancelling never create files.
                let snapshot = crate::assistants::store::Store::here().inspect();
                let mut missing = Vec::new();
                for one in snapshot.active() {
                    if cache.contains_key(one.id.as_str()) { continue }
                    let saved = match choices::record(&file(&one.id)) {
                        Ok(Some(bytes)) => Choice::read(&bytes),
                        Err(_) => Choice::Initials,
                        Ok(None) => { missing.push(one.id.as_str()); continue }
                    };
                    cache.insert(one.id.as_str().to_owned(), saved);
                }
                for name in missing {
                    let taken = cache.values().map(|choice| choice.preset());
                    let choice = Preset::unused(taken).map_or(Choice::Initials, Choice::Bloub);
                    cache.insert(name.to_owned(), choice);
                }
                return cache.get(id).copied().unwrap_or(Choice::Initials);
            }
        };
        cache.insert(id.to_owned(), choice);
        choice
    })
}

pub(crate) fn avatar(id: &str) -> Option<&'static str> {
    Some(picked(id).preset().key())
}

pub(super) fn live_avatar(id: &AssistantId, state: BloubState, size: f32, theme: Theme) -> gpui_kit::Div {
    let place = widgets::Place { corner: crate::design::Form::Round.corner(), ..widgets::Place::square(size) };
    let preset = picked(id.as_str()).preset();
    widgets::bloub_tile(place, preset, Some((state, stagger(id.as_str()))), theme)
}

fn poster(preset: Preset, size: f32, theme: Theme) -> gpui_kit::Div {
    widgets::bloub_tile(widgets::Place::square(size), preset, None, theme).bg(gpui_kit::transparent_black())
}

pub(crate) fn still_avatar(id: &AssistantId, size: f32, theme: Theme) -> gpui_kit::Div {
    poster(picked(id.as_str()).preset(), size, theme)
}

/// Only the stack animates. A turn in the transcript keeps its poster, even for the current speaker.
#[derive(IntoElement)]
pub(crate) struct RoomFace {
    pub id: AssistantId,
    pub speaking: bool,
    pub size: f32,
    pub theme: Theme,
}

impl gpui_kit::RenderOnce for RoomFace {
    fn render(self, window: &mut Window, cx: &mut gpui_kit::App) -> impl IntoElement {
        let Self { id, speaking, size, theme } = self;
        let mut face = div().relative().size(px(size));
        let target = if speaking { 1.0 } else { 0.0 };
        let mut speech = target;
        if widgets::moves() && !crate::flavour::scripted() {
            let now = widgets::now();
            let saved = window.use_state(cx, |_, _| (target, target, now));
            let (from, to, start) = *saved.read(cx);
            let elapsed = now.saturating_duration_since(start).as_secs_f32();
            let t = (elapsed / crate::design::motion::NORMAL.as_secs_f32()).min(1.0);
            speech = from + (to - from) * t;
            if to != target {
                // A short interruption reverses the fade from the currently visible mix.
                saved.update(cx, |saved, _| *saved = (speech, target, now));
            }
            if speech != target { window.request_animation_frame(); }
        }
        // Separate state keys keep each live clip's wake timer independent during a crossfade.
        for (state, opacity) in [(BloubState::Idle, 1.0 - speech), (BloubState::Speak, speech)] {
            if opacity > 0.0 {
                let tile = live_avatar(&id, state, size, theme).bg(gpui_kit::transparent_black());
                face = face.child(tile.id(("room-clip", state as usize)).absolute().inset_0().opacity(opacity));
            }
        }
        face
    }
}

/// Page and addressee carry a static asset slot. An empty slot follows the current name.
pub(crate) fn face(path: &'static str, name: &str) -> widgets::Face {
    if Preset::read(path).is_some() || (!path.is_empty() && !path.starts_with("bloub:")) {
        return widgets::Face::Glyph(path);
    }
    let mut words = name.split_whitespace();
    let first = words.next().unwrap_or("?");
    let last = words.next_back().unwrap_or("");
    let letters = format!("{}{}", crate::graphemes::head(first, 1), crate::graphemes::head(last, 1));
    widgets::Face::Initials(crate::graphemes::head(&letters.to_uppercase(), 2).to_owned())
}

type Save = Rc<dyn Fn(Choice, &mut Window, &mut gpui_kit::App)>;

fn grid(picker: &Rc<Cell<Picker>>, current: Choice, theme: Theme, save: &Save, window: &Window) -> gpui_kit::Div {
    let cursor = picker.get();
    let by_key = window.last_input_was_keyboard();
    let mut finishes = controls::segmented(theme);
    for index in 0..bloub::FINISHES {
        let label = bloub::finish_name(index);
        let picker = picker.clone();
        let focused = cursor.row == 0 && cursor.column == index;
        let title = if index == bloub::MONO { tr!("Mono") } else { label };
        let item = controls::segment(("assistant-avatar-finish", index), title, index == cursor.finish, theme)
            .px(px(crate::design::SM))
            .when(controls::ring_shown(focused, by_key), |item| item.shadow(controls::focus_ring(&theme)))
            .on_click(move |_, window, cx| {
                cx.stop_propagation();
                picker.set(Picker { finish: index, row: 0, column: index });
                window.refresh();
            });
        finishes = finishes.child(probe::named(item, || format!("assistant-avatar-finish-{label}")));
    }
    let mut grid = div().flex_1().flex().flex_col().items_center().gap(px(crate::design::SM)).py(px(crate::design::SM)).child(finishes);
    for row in 1..=2 {
        let mut line = div().flex().items_center().gap(px(crate::design::SM));
        for column in 0..(Picker { row, ..cursor }).width() {
            let choice = Picker { row, column, ..cursor }.choice();
            let preset = choice.preset();
            let selected = choice == current;
            let focused = cursor.row == row && cursor.column == column;
            let save = save.clone();
            let label = preset.label();
            let picture = poster(preset, 32.0, theme);
            let item = div().id(("assistant-avatar-choice", row * 7 + column))
                .flex().items_center().justify_center().size(px(40.0)).shaped(crate::design::Form::Control)
                .cursor_pointer()
                .when(selected, |item| item.bg(crate::design::chosen(&theme)))
                .lit_shaped(&theme, Lit::Row)
                .when(controls::ring_shown(focused, by_key), |item| item.shadow(controls::focus_ring(&theme)))
                .child(picture).tooltip(widgets::tip(label, None, None, theme))
                .on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    save(choice, window, cx);
                });
            let item = controls::announce_choice(item, label, selected);
            line = line.child(probe::named(item, || format!("assistant-avatar-{}", choice.key())));
        }
        grid = grid.child(line);
    }
    grid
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
        let profile = one.clone();
        let theme = self.theme;
        let workspace = cx.entity().downgrade();
        let owner = workspace.clone();
        let Ok(opened) = choices::record(&file(&id)) else {
            self.say_here(tr!("The avatar was not saved").to_string(), true, cx);
            return;
        };
        let current = opened.as_deref().map_or_else(|| picked(id.as_str()), Choice::read);
        // Another window may have saved a new picture even if this menu is cancelled.
        let previous = PICKS.with_borrow_mut(|cache| cache.insert(id.as_str().to_owned(), current));
        if previous != Some(current) {
            self.assistants.pages.borrow_mut().clear();
            cx.refresh_windows();
        }
        let picker = Rc::new(Cell::new(Picker::new(current)));
        let save: Save = Rc::new(move |choice, window, cx| {
            owner.update(cx, |this, cx| {
                this.close_tab_menu(window, cx);
                this.save_avatar(&profile, opened.as_deref(), choice, cx);
            }).ok();
        });
        let popup = controls::build_menu(window, cx, None, move |menu, window, cx| {
            let focus = menu.focus_handle(cx);
            let mine = window.window_handle();
            let cursor = picker.clone();
            let choose = save.clone();
            let keys = cx.intercept_keystrokes(move |event, window, cx| {
                let key = &event.keystroke;
                if window.window_handle() != mine || !focus.is_focused(window)
                    || key.modifiers.control || key.modifiers.alt || key.modifiers.platform
                    || !matches!(key.key.as_str(), "tab" | "left" | "right" | "up" | "down" | "space" | "enter") {
                    return;
                }
                cx.stop_propagation();
                let mut next = cursor.get();
                if let Some(choice) = next.key(&key.key, key.modifiers.shift) {
                    choose(choice, window, cx);
                } else {
                    cursor.set(next);
                    window.refresh();
                }
            });
            // Only the children handle clicks. The menu row itself has no selection or hover fill.
            menu.min_w(px(362.0)).max_w(px(362.0)).item(controls::menu_item(move |window, cx| {
                // Dropping the popup also drops the keyboard subscription.
                let _keep = &keys;
                let theme = workspace.read_with(cx, |view, _| view.theme).unwrap_or(theme);
                grid(&picker, current, theme, &save, window)
            }).disabled(true))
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
