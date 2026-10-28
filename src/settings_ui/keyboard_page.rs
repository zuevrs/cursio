//! The Keyboard page of the settings: every command of the window and the keys that run it. A command is a row, and its keys are caps that a
//! press records over; a key can be added, taken away, or put back as Cursio gives it; one that another command has says which, and offers to take
//! it from there. What the keys are is `keymap::table`, what a person changed is the `[keys]` table of the config, and the rules of an edit are
//! `keymap::edit`: this file draws them and holds the state of a recording, nothing else.
//!
//! A recording hears the keyboard through the app's key interceptor and not through the page's own key listener. A key that has a binding (⌘W, ⌘T,
//! the keys of the palette) would be run by the keymap before any listener of the page heard it, and a key that is being recorded must not run: the
//! interceptor is the one place that is asked first, and it can say that the press is the page's and nobody else's.

use super::*;
use crate::keymap::edit::{self, Heard, Token};
use crate::keymap::presets::{self, Preset};
use gpui_kit::Keystroke;
use crate::keymap::table::{Group, ROWS, Row, row_of};

/// The words that find a command on the page, besides its name.
const KEY_WORDS: &str = "keyboard shortcut shortcuts key keys chord command bind rebind record";

/// What a search is given of the Keyboard page's own rows (`searchable_of`): one for each command of the table, and the line that puts all of them back.
pub(super) fn entries() -> Vec<(&'static str, String, &'static str, Option<&'static str>)> {
    // In the order the page draws them: the presets, group by group the commands, then the line that puts all of them back.
    let mut all: Vec<_> = Group::ALL
        .into_iter()
        .flat_map(|group| ROWS.iter().filter(move |row| row.group == group))
        .map(|row| (row.words, if row.rebindable { String::new() } else { FIXED.to_string() }, KEY_WORDS, None))
        .collect();
    all.insert(0, (PRESET_TITLE, String::new(), PRESET_WORDS, None));
    all.push((RESTORE_TITLE, "Every command has the keys Cursio gives it".to_string(), "keyboard shortcuts reset defaults restore undo all keys", None));
    all
}

/// What a command says under its name when its keys cannot be changed here.
const FIXED: &str = "Fixed: this key is not changed here";

/// The row that puts every command's keys back.
const RESTORE_TITLE: &str = "Restore all defaults";

/// A key that was recorded and is waiting to be put on a command that another one has: the page asks first.
#[derive(Clone, Debug)]
pub(super) struct Pending {
    pub id: &'static str,
    pub at: Option<usize>,
    pub token: Token,
    /// The press as the keymap heard it, for finding which key of the other command it was.
    pub press: crate::keymap::chord::Chord,
    pub other: &'static str,
}

/// Which key of which command is being recorded: `at` is the one that the next press replaces, none for a key that is added.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Recording {
    pub id: &'static str,
    pub at: Option<usize>,
}

/// What the page holds besides the config: the recording, the question of a conflict, the notes under rows, and the keys that were warned of.
#[derive(Default)]
pub(super) struct KeysPage {
    pub recording: Option<Recording>,
    /// Why what was pressed last is not a shortcut, while it is recorded.
    pub refused: Option<&'static str>,
    pub pending: Option<Pending>,
    /// A sentence under a command's row: what its last edit cost, until another recording begins.
    pub notes: std::collections::HashMap<&'static str, String>,
    /// The keys that a person was told once that programs use; each is told once.
    pub warned: std::collections::HashSet<String>,
    /// While a recording hears the keyboard; let go of when it ends.
    pub hearing: Option<Subscription>,
    /// The preset that is looked at and has not been applied: what it would change is shown, and nothing is written yet.
    pub preview: Option<&'static str>,
}

impl SettingsView {
    /// A command's row: its name, its keys as caps, and what can be done to them.
    fn key_row(&self, row: &'static Row, cx: &mut Context<Self>) -> Item {
        let detail = self.key_detail(row);
        self.row_told(row.words, detail, KEY_WORDS, self.key_control(row, cx))
    }

    /// The words under a command's name: what to press while it is recorded, why a press was refused, the question of a conflict, or what the last
    /// edit cost. A command at rest says nothing.
    fn key_detail(&self, row: &'static Row) -> Option<(SharedString, Hsla)> {
        let page = &self.keys_page;
        let theme = &self.theme;
        if let Some(pending) = page.pending.as_ref().filter(|pending| pending.id == row.id) {
            let other = row_of(pending.other).map_or("another command", |other| other.words);
            return Some((SharedString::from(format!("{} is used by {other}", pending.token.glyphs())), theme.warn));
        }
        if let Some(recording) = page.recording.filter(|recording| recording.id == row.id) {
            return Some(match page.refused {
                Some(why) => (SharedString::from(why), theme.danger),
                None if recording.at.is_some() => (SharedString::from("Press the keys you want. Esc leaves it as it is, Backspace takes this key away"), theme.text),
                None => (SharedString::from("Press the keys you want. Esc leaves it as it is"), theme.text),
            });
        }
        if !row.rebindable {
            return Some((SharedString::from(FIXED), theme.text_dim));
        }
        page.notes.get(row.id).map(|note| (SharedString::from(note.clone()), theme.warn))
    }

    /// The keys of a command and the buttons beside them.
    fn key_control(&self, row: &'static Row, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let id = row.id;
        let tokens = edit::tokens_of(row, &self.config.keys);
        let recording = self.keys_page.recording.filter(|recording| recording.id == id);
        let pending = self.keys_page.pending.as_ref().filter(|pending| pending.id == id);
        let mut cluster = div().flex().flex_wrap().items_center().justify_end().gap(px(4.0));
        for (at, token) in tokens.iter().enumerate() {
            let here = recording.is_some_and(|recording| recording.at == Some(at));
            cluster = cluster.child(if here {
                self.key_recording_well(id, cx)
            } else if row.rebindable {
                self.key_chip(id, at, token, cx)
            } else {
                div().flex_none().flex().items_center().h(px(controls::HIT)).child(controls::keys(&token.glyphs(), &theme)).into_any_element()
            });
        }
        if tokens.is_empty() && recording.is_none_or(|recording| recording.at.is_some()) {
            cluster = cluster.child(div().flex_none().text_size(px(12.5)).text_color(theme.text_faint).child("No key"));
        }
        if recording.is_some_and(|recording| recording.at.is_none()) {
            cluster = cluster.child(self.key_recording_well(id, cx));
        }
        if row.rebindable {
            cluster = cluster.child(self.key_add(id, cx));
        }
        if recording.is_some_and(|recording| recording.at.is_some()) {
            cluster = cluster.child(named(
                widgets::button(SharedString::from(format!("key-remove-{id}")), "Remove", Kind::Quiet, theme).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.keys_remove_recorded(cx))),
                move || format!("key-remove-{id}"),
            ));
        }
        if let Some(pending) = pending {
            let can_replace = row_of(pending.other).is_some_and(|other| other.rebindable);
            if can_replace {
                cluster = cluster.child(named(
                    widgets::button(SharedString::from(format!("key-replace-{id}")), "Replace", Kind::Secondary, theme).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.keys_replace(cx))),
                    move || format!("key-replace-{id}"),
                ));
            }
            cluster = cluster.child(named(
                widgets::button(SharedString::from(format!("key-cancel-{id}")), "Cancel", Kind::Quiet, theme).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.keys_cancel(cx))),
                move || format!("key-cancel-{id}"),
            ));
        }
        if edit::is_changed(row, &self.config.keys) && recording.is_none() && pending.is_none() {
            cluster = cluster.child(named(
                widgets::button(SharedString::from(format!("key-reset-{id}")), "Reset", Kind::Quiet, theme).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.keys_reset(id, cx))),
                move || format!("key-reset-{id}"),
            ));
        }
        named(cluster, move || format!("key-row-{id}")).into_any_element()
    }

    /// One key of a command, as the caps a Mac draws it with: a press on it records another key in its place.
    fn key_chip(&self, id: &'static str, at: usize, token: &Token, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let chip = div()
            .id(SharedString::from(format!("key-chord-{id}-{at}")))
            .h(px(controls::HIT))
            .px(px(4.0))
            .flex_none()
            .flex()
            .items_center()
            .rounded(px(controls::RADIUS))
            .cursor_pointer()
            .hover_tone(&theme, Tone::Sunken)
            .pressed_tone(&theme, Tone::Sunken)
            .child(controls::keys(&token.glyphs(), &theme))
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.keys_record(id, Some(at), window, cx)));
        named(chip, move || format!("key-chord-{id}-{at}")).into_any_element()
    }

    /// The box that stands where a key is being recorded: the field's own well, with the ring, saying what it waits for.
    fn key_recording_well(&self, id: &'static str, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let state = if self.keys_page.refused.is_some() { controls::FieldState::Refused } else { controls::FieldState::Focused };
        let well = controls::field_well(&theme, state)
            .id(SharedString::from(format!("key-recording-{id}")))
            .flex_none()
            .h(px(controls::HIT + 4.0))
            .px(px(10.0))
            .text_color(theme.text)
            .cursor_pointer()
            .child("Press the keys\u{2026}")
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.keys_stop(cx)));
        named(well, move || format!("key-recording-{id}")).into_any_element()
    }

    /// The button that adds a key to a command: a stop of the Tab key, so that a hand on the keyboard reaches it; Enter or Space begins recording.
    fn key_add(&self, id: &'static str, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let button = named(
            controls::icon_button(SharedString::from(format!("key-add-{id}")), assets::PLUS, theme)
                .on(Tone::Card)
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.keys_record(id, None, window, cx))),
            move || format!("key-record-{id}"),
        );
        self.stop_of(
            &format!("key-record-{id}"),
            controls::RADIUS,
            move |this, event, window, cx| {
                if !matches!(event.keystroke.key.as_str(), "enter" | "space") {
                    return false;
                }
                this.keys_record(id, None, window, cx);
                true
            },
            button,
            cx,
        )
        .into_any_element()
    }

    /// What the page lists of the commands: a heading and the rows of each group, then the line that puts every key back. With any key that the
    /// file says wrongly told first.
    pub(super) fn keyboard_items(&self, cx: &mut Context<Self>) -> Vec<Item> {
        let mut items: Vec<Item> = Vec::new();
        items.extend(edit::problems(&self.config.keys).into_iter().map(|line| Item::Trouble(SharedString::from(line))));
        items.push(self.key_preset_item(cx));
        for group in Group::ALL {
            items.push(Item::Heading(group.words()));
            for row in ROWS.iter().filter(|row| row.group == group) {
                items.push(self.key_row(row, cx));
            }
        }
        items.push(Item::Break);
        let changed = ROWS.iter().any(|row| edit::is_changed(row, &self.config.keys)) || !self.config.keys.rows.is_empty();
        items.push(self.row(
            RESTORE_TITLE,
            "Every command has the keys Cursio gives it",
            "keyboard shortcuts reset defaults restore undo all keys",
            div().when(changed, |holder| {
                holder.child(named(
                    widgets::button("key-restore-all", "Restore", Kind::Secondary, self.theme)
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.keys_restore_all(cx))),
                    || "key-restore-all".to_string(),
                ))
            }),
        ));
        items
    }

    /// For the scripts: what the page is doing about the keys, in a line each, and nothing while it is at rest and the file says nothing of them.
    pub(super) fn keys_describe(&self) -> String {
        let page = &self.keys_page;
        let mut out = String::new();
        for (id, words) in &self.config.keys.rows {
            out.push_str(&format!("  keys: {id} = {}\n", if words.is_empty() { "none".to_string() } else { words.join(", ") }));
        }
        if let Some(recording) = page.recording {
            let place = recording.at.map_or("adding".to_string(), |at| format!("replacing {at}"));
            out.push_str(&format!("  keys: recording {} ({place}){}\n", recording.id, page.refused.map(|why| format!(" (refused: {why})")).unwrap_or_default()));
        }
        if let Some(preset) = page.preview.and_then(presets::by_id) {
            out.push_str(&format!("  keys: looking at {}: {}\n", preset.id, presets::plan(preset, &self.config.keys).summary()));
        }
        if let Some(pending) = &page.pending {
            out.push_str(&format!("  keys: asking whether {} takes {} from {}\n", pending.id, pending.token.glyphs(), pending.other));
        }
        let mut notes: Vec<_> = page.notes.iter().collect();
        notes.sort();
        for (id, note) in notes {
            out.push_str(&format!("  keys: note under {id}: {note}\n"));
        }
        out
    }

    // ---- recording ------------------------------------------------------------------------------------------------------------------------

    /// Begins to record a key for a command: the next press replaces the key at `at`, or is added when `at` is none. A press on the same place
    /// again leaves it.
    pub(super) fn keys_record(&mut self, id: &'static str, at: Option<usize>, window: &mut Window, cx: &mut Context<Self>) {
        let wanted = Recording { id, at };
        if self.keys_page.recording == Some(wanted) {
            self.keys_stop(cx);
            return;
        }
        // One recording at a time: the one of a key that works from anywhere (the other box of this page) is left.
        if self.recording.is_some() {
            self.stop_recording(cx);
        }
        let begun = self.keys_page.recording.is_none();
        self.keys_page.recording = Some(wanted);
        self.keys_page.refused = None;
        self.keys_page.pending = None;
        self.keys_page.notes.clear();
        let (this, window_handle) = (cx.weak_entity(), window.window_handle());
        // The press is ours before the keymap runs it: ⌘W recorded does not close anything.
        self.keys_page.hearing = Some(cx.intercept_keystrokes(move |event, window, cx| {
            if window.window_handle() != window_handle {
                return;
            }
            let Some(this) = this.upgrade() else { return };
            if this.update(cx, |this, cx| this.keys_heard(&event.keystroke, cx)) {
                cx.stop_propagation();
            }
        }));
        window.focus(&self.focus, cx);
        if begun {
            cx.emit(SettingsEvent::Recording(true));
        }
        cx.notify();
    }

    /// Ends a recording and leaves the keys as they are.
    pub(super) fn keys_stop(&mut self, cx: &mut Context<Self>) {
        if self.keys_page.recording.take().is_some() {
            self.keys_page.refused = None;
            self.keys_page.hearing = None;
            cx.emit(SettingsEvent::Recording(false));
            cx.notify();
        }
    }

    /// A press while a key is recorded. Whether the page took it: a modifier alone is nobody's yet, and everything else is.
    fn keys_heard(&mut self, press: &Keystroke, cx: &mut Context<Self>) -> bool {
        let Some(recording) = self.keys_page.recording else { return false };
        let Some(row) = row_of(recording.id) else { return false };
        let layout = crate::app::keyboard_layout(cx);
        match edit::hear(press, layout.as_ref()) {
            Heard::Waiting => false,
            Heard::Cancel => {
                self.keys_stop(cx);
                true
            }
            Heard::Remove => {
                self.keys_remove_recorded(cx);
                true
            }
            Heard::Refused(why) => {
                self.keys_page.refused = Some(why);
                cx.notify();
                true
            }
            Heard::Chord(chord) => {
                self.keys_chord(row, recording.at, chord, press, cx);
                true
            }
        }
    }

    /// A shortcut was pressed for a command: it is put on it, or the page asks first when another command has it.
    fn keys_chord(&mut self, row: &'static Row, at: Option<usize>, chord: crate::keymap::chord::Chord, press: &Keystroke, cx: &mut Context<Self>) {
        let list = edit::tokens_of(row, &self.config.keys);
        let token = Token::Chord(chord.clone());
        // The key it already has, or one that it has in another place of its list: nothing changes.
        if list.contains(&token) {
            self.keys_stop(cx);
            return;
        }
        if let Some(other) = edit::taken_by(cx, row, press) {
            let press = crate::keymap::chord::Chord::new(edit::mods_of(press), &press.key);
            self.keys_stop(cx);
            self.keys_page.pending = Some(Pending { id: row.id, at, token, press, other: other.id });
            cx.notify();
            return;
        }
        self.keys_stop(cx);
        self.keys_commit(row, edit::with(&list, at, token.clone()), cx);
        self.keys_warn(row.id, &token);
    }

    /// Says once that programs in a pane use this key too.
    fn keys_warn(&mut self, id: &'static str, token: &Token) {
        if let Some(words) = edit::care(token)
            && self.keys_page.warned.insert(token.unparse())
        {
            self.keys_page.notes.insert(id, words);
        }
    }

    /// Writes a command's list of keys: nothing in the file when it is the table's own.
    fn keys_commit(&mut self, row: &'static Row, list: Vec<Token>, cx: &mut Context<Self>) {
        self.pick(Pick::Keys(vec![(row.id, edit::stored(row, &list))]), cx);
    }

    /// Takes away the key that is being recorded over.
    fn keys_remove_recorded(&mut self, cx: &mut Context<Self>) {
        let Some(recording) = self.keys_page.recording else { return };
        self.keys_stop(cx);
        let (Some(row), Some(at)) = (row_of(recording.id), recording.at) else { return };
        let list = edit::tokens_of(row, &self.config.keys);
        self.keys_commit(row, edit::without(&list, at), cx);
    }

    /// The command keeps the key and takes it from the other one, which loses it.
    fn keys_replace(&mut self, cx: &mut Context<Self>) {
        let Some(pending) = self.keys_page.pending.take() else { return };
        let (Some(row), Some(other)) = (row_of(pending.id), row_of(pending.other)) else { return };
        let layout = crate::app::keyboard_layout(cx);
        let theirs: Vec<Token> = edit::tokens_of(other, &self.config.keys)
            .into_iter()
            .filter(|held| !edit::runs_on(held, &pending.token, &pending.press, layout.as_ref()))
            .collect();
        let mine = edit::with(&edit::tokens_of(row, &self.config.keys), pending.at, pending.token.clone());
        let rows = vec![(other.id, edit::stored(other, &theirs)), (row.id, edit::stored(row, &mine))];
        self.keys_warn(row.id, &pending.token);
        self.pick(Pick::Keys(rows), cx);
    }

    /// Leaves the question of a conflict as it is: nothing changes.
    fn keys_cancel(&mut self, cx: &mut Context<Self>) {
        if self.keys_page.pending.take().is_some() {
            cx.notify();
        }
    }

    /// Puts one command's keys back as Cursio gives them.
    fn keys_reset(&mut self, id: &'static str, cx: &mut Context<Self>) {
        self.keys_page.notes.clear();
        self.pick(Pick::Keys(vec![(id, None)]), cx);
    }

    /// Puts every command's keys back: `[keys]` leaves the file.
    fn keys_restore_all(&mut self, cx: &mut Context<Self>) {
        self.keys_page.notes.clear();
        self.keys_page.pending = None;
        self.pick(Pick::KeysRestore, cx);
    }
}

// ---- presets --------------------------------------------------------------------------------------------------------------------------------

/// What the block of presets is called, and the words that find it besides.
const PRESET_TITLE: &str = "Preset";
const PRESET_WORDS: &str = "keyboard shortcuts preset presets ghostty kitty terminal keys another terminal apply back to cursio";

/// How many lines of what changes are drawn before the rest is counted.
const PRESET_LINES: usize = 12;

impl SettingsView {
    /// The presets: the keys of another terminal, looked at before they are applied.
    fn key_preset_item(&self, cx: &mut Context<Self>) -> Item {
        Item::Block { label: PRESET_TITLE, words: PRESET_WORDS, body: self.key_preset_block(cx).into_any_element() }
    }

    /// What is said over the choices: whose keys these are now.
    fn key_preset_about(&self) -> &'static str {
        match presets::current(&self.config.keys) {
            Some(now) if now.id == "cursio" => "Start from the keys of another terminal. What changes is shown before anything is written",
            Some(_) => "These are the keys of the preset that is lit. Another preset adds its keys to them",
            None => "These are your own keys. A preset adds its keys to them, and takes none away",
        }
    }

    /// The row of presets and, under it, what the one that is looked at would change.
    fn key_preset_block(&self, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let looked_at = self.keys_page.preview.and_then(presets::by_id);
        let lit = looked_at.or_else(|| presets::current(&self.config.keys));
        let mut block = div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(controls::SM))
            .child(self.block_title(PRESET_TITLE, self.key_preset_about()))
            .child(self.key_preset_bar(lit.map(|preset| preset.id), cx));
        if let Some(preset) = looked_at {
            block = block.child(self.key_preset_preview(preset, cx));
        }
        block.text_color(theme.text)
    }

    /// The choices, as the library's row of them: one stop of the Tab key, the arrows choose inside it. A choice only looks; nothing is written
    /// until Apply.
    fn key_preset_bar(&self, lit: Option<&'static str>, cx: &mut Context<Self>) -> Stateful<Div> {
        let chosen = lit.and_then(|id| presets::ALL.iter().position(|preset| preset.id == id));
        let tabs = presets::ALL.iter().map(|preset| {
            let id = preset.id;
            named(Tab::new().label(preset.name), move || format!("key-preset-{id}"))
        });
        let bar = TabBar::new("key-preset")
            .segmented()
            .with_size(Size::Small)
            .when_some(chosen, |bar, chosen| bar.selected_index(chosen))
            .on_click(cx.listener(|this, ix: &usize, _, cx| this.keys_preview(*ix, cx)))
            .children(tabs);
        self.stop_of(
            "key-preset",
            controls::RADIUS_CARD,
            move |this, event, _, cx| {
                let Some(to) = keys::choice_key(event.keystroke.key.as_str(), chosen.unwrap_or(0), presets::ALL.len(), event.is_held) else {
                    return false;
                };
                if Some(to) != chosen {
                    this.keys_preview(to, cx);
                }
                true
            },
            bar,
            cx,
        )
    }

    /// What the preset would change, in words, with its source and the two buttons.
    fn key_preset_preview(&self, preset: &'static Preset, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let plan = presets::plan(preset, &self.config.keys);
        let lines = plan.lines();
        let more = lines.len().saturating_sub(PRESET_LINES);
        let text = |line: String| div().text_size(px(12.5)).text_color(theme.text_dim).child(SharedString::from(line));
        let mut card = div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(controls::XS))
            .px(px(controls::MD))
            .child(named(div().text_size(px(13.0)).text_color(theme.text).child(SharedString::from(plan.summary())), || "key-preset-summary".to_string()));
        card = card.children(lines.into_iter().take(PRESET_LINES).map(text));
        if more > 0 {
            card = card.child(text(format!("and {more} more")));
        }
        if !plan.restore {
            card = card.child(text(format!("Keys from {}", preset.source)));
        }
        let apply = if plan.restore { "Back to Cursio" } else { "Apply" };
        let buttons = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(controls::SM))
            .when(!plan.moves.is_empty(), |row| {
                row.child(named(
                    widgets::button("key-preset-apply", apply, Kind::Primary, theme).on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.keys_apply_preset(cx))),
                    || "key-preset-apply".to_string(),
                ))
            })
            .child(named(
                widgets::button("key-preset-cancel", if plan.moves.is_empty() { "Close" } else { "Cancel" }, Kind::Quiet, theme)
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.keys_cancel_preset(cx))),
                || "key-preset-cancel".to_string(),
            ));
        div().flex_none().flex().flex_col().gap(px(controls::SM)).child(card).child(div().px(px(controls::MD)).child(buttons))
    }

    /// A choice of the row was pressed: look at that preset, or at nothing when it is the one the keys already are.
    pub(super) fn keys_preview(&mut self, at: usize, cx: &mut Context<Self>) {
        let Some(preset) = presets::ALL.get(at) else { return };
        let now = presets::current(&self.config.keys).map(|preset| preset.id);
        self.keys_page.preview = (now != Some(preset.id)).then_some(preset.id);
        cx.notify();
    }

    /// Apply: the keys the plan names are written as one pick, and Back to Cursio takes the whole table out.
    pub(super) fn keys_apply_preset(&mut self, cx: &mut Context<Self>) {
        let Some(preset) = self.keys_page.preview.and_then(presets::by_id) else { return };
        let plan = presets::plan(preset, &self.config.keys);
        self.keys_page.preview = None;
        self.keys_stop(cx);
        if plan.restore {
            self.pick(Pick::KeysRestore, cx);
        } else if !plan.rows.is_empty() {
            self.pick(Pick::Keys(plan.rows), cx);
        }
        cx.notify();
    }

    /// Cancel: nothing was written, so nothing is undone.
    pub(super) fn keys_cancel_preset(&mut self, cx: &mut Context<Self>) {
        self.keys_page.preview = None;
        cx.notify();
    }
}
