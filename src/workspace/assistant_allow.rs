//! The card that asks which Project an assistant may work in, where a person presses one that is allowed in none: the Projects that the window lists, each with its place under its name (two folders
//! of one name are told apart by where they are), one of them chosen by the person, and `Allow & open`. It stands over the line that was pressed. Nothing is allowed until that button is pressed or
//! Return is: the Project that the card begins with is only the one that the person is in, shown ticked, and a card that is put away allows nothing. The assistant's Thread opens as soon as the
//! Project is allowed, with the keyboard in its message field and nothing sent. What was typed in the Thread that the person was in stays where it was.
//!
//! Where the Project cannot be allowed (the folder is gone, or is the home folder) the card says why in ONE line and stays, so that another Project is chosen and nothing is typed again.

use super::*;
use crate::assistants::id::AssistantId;
use crate::assistants::sheet as logic;
use crate::design::{self, Tone, card as anatomy};
use crate::keymap::modes;

/// How wide the card is: kept inside the window by the room of its margins.
const WIDTH: f32 = 340.0;

/// The room that the card leaves at the sides and at the foot of the window.
const INSET: f32 = 12.0;

/// How tall the row of a Project is: its name, and its place under it.
const ROW: f32 = 44.0;

/// How many Projects the card shows before it scrolls.
const SHOWN: f32 = 5.0;

/// The most that the place of a Project is cut to in the row of this card, and in the field of the sheet that is narrower: what the width does not show is cut by the width itself, at the end,
/// and the end is the name that the person looks for, so the cut is made here, in the middle, and keeps both ends.
const PLACE_MOST: usize = 40;
pub(super) const PLACE_MOST_IN_FIELD: usize = 34;

/// Where a folder is, as a row says it: under the home folder it begins with `~`, and what is longer than `most` letters is cut in the middle (`graphemes::middle`).
pub(super) fn place_of(folder: &Path, home: Option<&Path>, most: usize) -> String {
    let place = match home {
        Some(home) => crate::agent_sheet::tilde_in(home, folder),
        None => folder.display().to_string(),
    };
    crate::graphemes::middle(&place, most)
}

/// The card while it is open.
pub(super) struct Card {
    id: AssistantId,
    name: String,
    pub(super) folders: Vec<PathBuf>,
    picked: Option<usize>,
    /// Where the press that asked was, so that the card stands over it; none where the asking was not a press on a line.
    anchor: Option<gpui_kit::Point<gpui_kit::Pixels>>,
    /// Why the last press of the button was refused, in one line; gone with the next pick.
    pub(super) fault: Option<String>,
    focus: FocusHandle,
}

impl Card {
    /// Which of the listed Projects is picked.
    #[cfg(test)]
    pub(super) fn picked_at(&self) -> Option<usize> {
        self.picked
    }

    /// The Project that is picked, as a folder.
    pub(super) fn picked_folder(&self) -> Option<&PathBuf> {
        self.picked.and_then(|at| self.folders.get(at))
    }

    /// Where the card begins: the Project of the folder that the person is in where the window lists it, else the only one that there is, else none: a Project that the person did not name
    /// is never the one that is allowed.
    fn begin_at(folders: &[PathBuf], here: Option<&PathBuf>) -> Option<usize> {
        here.and_then(|here| folders.iter().position(|folder| folder == here)).or_else(|| (folders.len() == 1).then_some(0))
    }
}

impl Workspace {
    /// Opens the card for `id`, over the point `anchor` where there is one. False where the window lists no Project to choose from: a press on the assistant works in a folder of its own then
    /// (`assistant_do`), and the sheet is the way to a folder that the window does not list.
    pub(super) fn open_assistant_allow(
        &mut self,
        id: AssistantId,
        anchor: Option<gpui_kit::Point<gpui_kit::Pixels>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(name) = self.assistants.store.read().get(&id).map(|one| one.name.clone()) else { return false };
        let folders = self.known_projects();
        if folders.is_empty() {
            return false;
        }
        let here = self.memory_key_of(self.current_directory(cx).as_deref());
        let picked = Card::begin_at(&folders, here.as_ref());
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        self.assistants.allow = Some(Card { id, name, folders, picked, anchor, fault: None, focus });
        cx.notify();
        true
    }

    /// The card goes and the keyboard goes back to where it was: the Thread that had it keeps its draft, its selection and its files.
    pub(super) fn leave_assistant_allow(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.assistants.allow.take().is_none() {
            return;
        }
        self.focus_current(window, cx);
        cx.notify();
    }

    /// Picks the Project at `at`, in place of the one that was.
    fn assistant_allow_pick(&mut self, at: usize, cx: &mut Context<Self>) {
        if let Some(card) = self.assistants.allow.as_mut()
            && at < card.folders.len()
        {
            card.picked = Some(at);
            card.fault = None;
            cx.notify();
        }
    }

    /// `Allow & open`: the Project that is picked is allowed to the assistant, and its Thread opens. Without a Project picked the card says so and stays.
    pub(super) fn assistant_allow_confirm(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(card) = self.assistants.allow.as_mut() else { return };
        let Some(folder) = card.picked_folder().cloned() else {
            card.fault = Some(tr!("Choose the Project it works in").to_string());
            cx.notify();
            return;
        };
        let id = card.id.clone();
        match logic::allow(&self.assistants.store, &id, &folder) {
            Ok(_) => {
                self.assistants.forget();
                self.assistants.allow = None;
                self.talk_to_assistant(id.as_str(), window, cx);
                self.focus_current(window, cx);
                cx.notify();
            }
            Err(fault) => {
                if let Some(card) = self.assistants.allow.as_mut() {
                    card.fault = Some(super::assistant_sheet::fault_words(&fault));
                }
                cx.notify();
            }
        }
    }

    fn assistant_allow_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(card) = self.assistants.allow.as_mut() else { return };
        match event.keystroke.key.as_str() {
            "escape" => {
                cx.stop_propagation();
                self.leave_assistant_allow(window, cx);
            }
            "enter" => {
                cx.stop_propagation();
                self.assistant_allow_confirm(window, cx);
            }
            key @ ("up" | "down") => {
                cx.stop_propagation();
                let last = card.folders.len().saturating_sub(1);
                let to = match (card.picked, key) {
                    (None, "down") => 0,
                    (None, _) => last,
                    (Some(at), "down") => (at + 1).min(last),
                    (Some(at), _) => at.saturating_sub(1),
                };
                card.picked = Some(to);
                card.fault = None;
                cx.notify();
            }
            _ => {}
        }
    }

    /// The card, or nothing while none is open: over the line that asked where there is one, else at the top as a sheet is.
    pub(super) fn render_assistant_allow(&self, size: (f32, f32), cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let Some(card) = self.assistants.allow.as_ref() else {
            probe::forget_named("assistant-allow");
            return None;
        };
        let theme = self.theme;
        let (width, height) = size;
        let wide = (width - 2.0 * INSET).clamp(0.0, WIDTH);
        let home = crate::procinfo::home();
        let rows: Vec<gpui_kit::AnyElement> = card
            .folders
            .iter()
            .enumerate()
            .map(|(at, folder)| {
                let id = format!("assistant-allow-folder-{at}");
                let picked = card.picked == Some(at);
                let row = div()
                    .id(SharedString::from(id.clone()))
                    .w_full()
                    .h(px(ROW))
                    .px(px(design::SM))
                    .flex()
                    .items_center()
                    .gap(px(design::SM))
                    .shaped(design::Form::Control)
                    .cursor_pointer()
                    .map(|row| controls::fade_fill(row, design::hover(&theme, Tone::Floating)))
                    .when(picked, |row| row.bg(design::hover(&theme, Tone::Floating)))
                    .child(glyph(assets::FOLDER, controls::ICON, theme.text_dim))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .justify_center()
                            .child(div().truncate().text_size(px(12.5)).text_color(theme.text).child(SharedString::from(self.config.project_label(folder))))
                            .child(div().truncate().text_size(px(11.0)).text_color(theme.text_faint).child(SharedString::from(place_of(folder, home.as_deref(), PLACE_MOST)))),
                    )
                    .child(div().flex_none().w(px(controls::ICON_SMALL)).h(px(controls::ICON_SMALL)).children(picked.then(|| glyph(assets::CHECK, controls::ICON_SMALL, theme.text))))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        this.assistant_allow_pick(at, cx);
                    }));
                probe::named(row, move || id).into_any_element()
            })
            .collect();
        let list = div().id("assistant-allow-rows").flex().flex_col().max_h(px(ROW * SHOWN)).overflow_y_scroll().children(rows);

        let close_id = "assistant-allow-cancel";
        let close = probe::named(
            controls::small_button(close_id, assets::CLOSE, theme).on(Tone::Floating).on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                cx.stop_propagation();
                this.leave_assistant_allow(window, cx);
            })),
            || close_id.to_string(),
        );
        let go_id = "assistant-allow-go";
        let go = probe::named(
            widgets::button(go_id, tr!("Allow & open"), widgets::Kind::Primary, theme).on_click(cx.listener(|this, _: &ClickEvent, window, cx| { // words-allow: the label that the owner chose for this button
                cx.stop_propagation();
                this.assistant_allow_confirm(window, cx);
            })),
            || go_id.to_string(),
        );
        let head = div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(design::SM))
            .child(div().flex_1().min_w_0().child(anatomy::head(&theme, tr_f!("Choose a Project for {name}", name = card.name.as_str()), Vec::<gpui_kit::Div>::new())))
            .child(close);
        let fault = card.fault.clone().map(|words| anatomy::sub(theme.danger).child(SharedString::from(words)));
        let frame = anatomy::sheet_frame(&theme)
            .absolute()
            .w(px(wide))
            .p(px(anatomy::SHEET_PAD))
            .gap(px(design::SM))
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(head)
            .child(list)
            .children(fault)
            .child(anatomy::foot([go.into_any_element()]));
        // Over the line that was pressed where there was a press, with its foot a little above it; else at the top as a sheet stands.
        let frame = match card.anchor {
            Some(at) => {
                let left = (f32::from(at.x) - 24.0).clamp(INSET, (width - wide - INSET).max(INSET));
                let foot = (height - f32::from(at.y) + design::LG + design::SM).max(INSET);
                frame.left(gpui_kit::px(left)).bottom(gpui_kit::px(foot))
            }
            None => frame.top(px(self.bar_height() + design::LG)).left(px(((width - wide) / 2.0).max(0.0))),
        };
        Some(
            div()
                .id("assistant-allow-layer")
                .key_context(modes::ASSISTANT_SHEET)
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .occlude()
                .track_focus(&card.focus)
                .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| this.assistant_allow_key(event, window, cx)))
                // A click away is a no: nothing was allowed. `prevent_default`, as `tasks/click_away_tests.rs` says: the layer tracks a focus handle, and GPUI gives the focus
                // to such an element after its listeners ran, so the keyboard that `leave_assistant_allow` puts back would go into the handle of the card that is gone.
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _: &MouseDownEvent, window, cx| {
                        window.prevent_default();
                        this.leave_assistant_allow(window, cx);
                    }),
                )
                .child(controls::mount(probe::named(frame, || "assistant-allow".to_string()), "assistant-allow"))
                .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_under_the_home_folder_begins_with_a_tilde_and_a_long_one_keeps_its_start_and_its_end() {
        let home = PathBuf::from("/Users/me");
        assert_eq!(place_of(Path::new("/Users/me/Projects/cursio"), Some(&home), PLACE_MOST), "~/Projects/cursio");
        assert_eq!(place_of(Path::new("/srv/cursio"), Some(&home), PLACE_MOST), "/srv/cursio", "a folder outside the home folder is said whole");
        let long = PathBuf::from("/Users/me/one/two/three/four/five/six/seven/eight/nine/ten/the-project");
        for most in [PLACE_MOST, PLACE_MOST_IN_FIELD] {
            let said = place_of(&long, Some(&home), most);
            assert!(said.starts_with("~/one") && said.ends_with("the-project") && said.contains('\u{2026}'), "the name that is looked for is kept: {said}");
            assert!(said.chars().count() <= most);
        }
    }

    #[test]
    fn the_card_begins_at_the_project_of_the_folder_the_person_is_in_or_the_only_one_and_never_at_a_guess() {
        let one = PathBuf::from("/p/cursio");
        let two = PathBuf::from("/q/cursio");
        let both = [one.clone(), two.clone()];
        assert_eq!(Card::begin_at(&both, Some(&two)), Some(1), "the second of two of one name is the one the person is in");
        assert_eq!(Card::begin_at(&both, None), None, "two Projects and no word: the person chooses");
        assert_eq!(Card::begin_at(&both, Some(&PathBuf::from("/r/other"))), None, "a folder that the window does not list is not a Project that it offers");
        assert_eq!(Card::begin_at(&[one], None), Some(0), "the only Project there is");
        assert_eq!(Card::begin_at(&[], None), None);
    }
}
