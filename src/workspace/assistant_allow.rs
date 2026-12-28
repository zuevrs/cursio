//! The card that asks which Project an assistant may work in, where a person presses one that is allowed in none: the Projects that the window lists, each with its place under its name (two folders
//! of one name are told apart by where they are), one of them chosen by the person, and `Allow & open`. It stands over the line that was pressed. Nothing is allowed until that button is pressed or
//! Return is: the Project that the card begins with is only the one that the person is in, shown ticked, and a card that is put away allows nothing. The assistant's Thread opens as soon as the
//! Project is allowed, with the keyboard in its message field and nothing sent. What was typed in the Thread that the person was in stays where it was.
//!
//! A personal assistant that is allowed nowhere may also work in none of them: `No Project` stands first, as it does in the sheet, and chosen with `Allow & open` it gives the assistant a folder of its own
//! that reaches none of the person's Projects (`assistants::sheet::settle_home`). The folder is made then and not before, no Project that was taken back from the assistant comes back with it, and its
//! Thread opens at once, with no detour by the sheet.
//!
//! Where the Project cannot be allowed (the folder is gone, or is the home folder) the card says why in ONE line and stays, so that another Project is chosen and nothing is typed again. A folder of its own
//! that cannot be made says why the same way.
//!
//! A folder that the window does not list is one more row, `Choose another folder…`, which asks the system's own dialog for it as the sheet does (`assistant_sheet_choose_folder`). What the dialog
//! answers is only a row of this card that is picked: it allows nothing, a dialog that is closed with no folder changes nothing, and the answer of a dialog that was asked for another card is dropped.
//! A folder of the dialog that cannot be allowed any more (it is gone) goes from the card with the line that says why, and another is asked for.
//!
//! The keys walk the rows as they stand, and that row is the last stop: Down from the last Project rests on it, and Return there asks the dialog where Return anywhere else is `Allow & open`. The pick that
//! there was stays ticked while the keys rest on it, so that the dialog being closed (Esc or Cancel of the system's own) gives the keys back to that pick and the card has the keyboard again; only the button, or
//! Return on a pick, allows anything.

use super::*;
use super::assistant_access::Anchor;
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

/// Which row of the card a press is on.
#[derive(Clone, Copy)]
enum Chosen {
    /// The folder of its own: no Project.
    Own,
    /// The Project at this place in the list.
    Project(usize),
    /// The system's own dialog for a folder that the window does not list.
    Another,
}

/// The card while it is open.
pub(super) struct Card {
    id: AssistantId,
    // Settings adds a Project without opening a new Thread. Keep the original pane and assistant revision.
    origin: Option<(PaneId, u64, Anchor)>,
    binding: Option<super::assistants::Of>,
    name: String,
    pub(super) folders: Vec<PathBuf>,
    picked: Option<usize>,
    /// Where the press that asked was, so that the card stands over it; none where the asking was not a press on a line.
    anchor: Option<gpui_kit::Point<gpui_kit::Pixels>>,
    /// Why the last press of the button was refused, in one line; gone with the next pick.
    pub(super) fault: Option<String>,
    focus: FocusHandle,
    /// Whether the assistant may work in a folder of its own and in no Project (`logic::may_settle_home`): the row that says so stands first in the card.
    pub(super) own: bool,
    /// Whether that row is the pick: it and a Project are never both.
    pub(super) own_picked: bool,
    /// The folder that the system's dialog gave, where it is none of the listed Projects: the last of `folders`, a row of this card alone that goes with it. At most one stands there.
    asked: Option<PathBuf>,
    /// Whether the keys rest on `Choose another folder…`, the last stop of the walk, and not on a pick. The pick that there was is kept while they do: Up, a pick, a folder from the dialog and a dialog that
    /// was closed with none all take the keys off that row.
    on_another: bool,
    /// Whether the system's dialog is open for this card: a key that is held down asks it once.
    asking: bool,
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

    /// Whether the keys rest on the way to another folder.
    #[cfg(test)]
    pub(super) fn rests_on_another(&self) -> bool {
        self.on_another
    }

    /// Whether the card has the keyboard.
    #[cfg(test)]
    pub(super) fn has_the_keys(&self, window: &Window) -> bool {
        self.focus.is_focused(window)
    }

    /// Where the card begins: the Project of the folder that the person is in where the window lists it, else the only one that there is, else none: a Project that the person did not name
    /// is never the one that is allowed.
    fn begin_at(folders: &[PathBuf], here: Option<&PathBuf>) -> Option<usize> {
        here.and_then(|here| folders.iter().position(|folder| folder == here)).or_else(|| (folders.len() == 1).then_some(0))
    }
}

impl Workspace {
    /// Opens the card for `id`, over the point `anchor` where there is one. False where the window lists no Project to choose from: a press on the assistant works in a folder of its own then
    /// (`assistant_do`), and the sheet is the way to a folder that the window does not list. Where there are Projects to choose from, a personal assistant is offered its folder of its own as well, as the
    /// first row, and none of the two is picked for the person.
    pub(super) fn open_assistant_allow(
        &mut self,
        id: AssistantId,
        anchor: Option<gpui_kit::Point<gpui_kit::Pixels>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        self.project_card(id, anchor, None, window, cx)
    }

    pub(super) fn add_access_project(&mut self, id: AssistantId, pane: PaneId, seen: u64, at: Anchor, window: &mut Window, cx: &mut Context<Self>) -> bool {
        self.project_card(id, None, Some((pane, seen, at)), window, cx)
    }

    fn project_card(
        &mut self,
        id: AssistantId,
        anchor: Option<gpui_kit::Point<gpui_kit::Pixels>>,
        origin: Option<(PaneId, u64, Anchor)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let people = self.assistants.store.read();
        let Some(one) = people.get(&id).filter(|a| a.is_active()) else { return false };
        let (name, own) = (one.name.clone(), logic::may_settle_home(one));
        let adding = origin.is_some();
        if let Some((_, seen, _)) = origin
            && (one.revision != seen || one.allowed.is_empty() || self.machine.is_some() || one.scope.project().is_some() || !one.host.is_empty()
                || !people.unread().is_empty() || people.found().forbids_writing().is_some()) {
            return false;
        }
        let binding = origin.and_then(|(pane, _, _)| self.tie_of_pane(pane, &people, cx));
        if adding && !binding.as_ref().is_some_and(|tie| tie.assistant == id && tie.host.is_empty()
            && one.allowed.iter().any(|grant| grant.project == tie.project)) {
            return false;
        }
        let mut folders = self.known_projects();
        if adding {
            folders.retain(|path| !one.allowed.iter().any(|place| std::path::Path::new(&place.root) == path.as_path()));
        }
        if folders.is_empty() && !adding {
            return false;
        }
        let here = self.memory_key_of(self.current_directory(cx).as_deref());
        let picked = if adding { None } else { Card::begin_at(&folders, here.as_ref()) };
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        self.assistants.allow = Some(Card { id, origin, binding, name, folders, picked, anchor, fault: None, focus, own, own_picked: false, asked: None, on_another: false, asking: false });
        cx.notify();
        true
    }

    /// The card goes and the keyboard goes back to where it was: the Thread that had it keeps its draft, its selection and its files.
    pub(super) fn leave_assistant_allow(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(card) = self.assistants.allow.take() else { return };
        if let Some((pane, _, at)) = card.origin {
            self.return_to_access(pane, at, &card.id, window, cx);
            return;
        }
        self.focus_current(window, cx);
        cx.notify();
    }

    fn return_to_access(&mut self, pane: PaneId, at: Anchor, id: &AssistantId, window: &mut Window, cx: &mut Context<Self>) {
        self.focus_current(window, cx);
        if self.tabs.get(self.active).is_some_and(|tab| tab.focused == pane)
            && let Some(tie) = self.space_tie(pane, cx).filter(|tie| tie.assistant == *id) {
            self.access_back(pane, at, tie.project, window, cx);
        }
        cx.notify();
    }

    /// Picks the Project at `at`, in place of the one that was.
    fn assistant_allow_pick(&mut self, at: usize, cx: &mut Context<Self>) {
        if let Some(card) = self.assistants.allow.as_mut()
            && at < card.folders.len()
        {
            card.picked = Some(at);
            card.own_picked = false;
            card.on_another = false;
            card.fault = None;
            cx.notify();
        }
    }

    /// Picks the folder of its own, in place of the Project that was. It is only picked: nothing is made or allowed until `Allow & open`.
    fn assistant_allow_pick_own(&mut self, cx: &mut Context<Self>) {
        if let Some(card) = self.assistants.allow.as_mut()
            && card.own
        {
            card.picked = None;
            card.own_picked = true;
            card.on_another = false;
            card.fault = None;
            cx.notify();
        }
    }

    /// `Choose another folder…`, by a press or by Return where the keys rest on it: the system's own dialog asks for one folder, as the one of the sheet does (`assistant_sheet_choose_folder`), for a
    /// Project that the window does not list. The pick that there was is left as it is. What the dialog answers goes to `assistant_allow_take_folder` and allows nothing by itself; a dialog that is closed
    /// with no folder goes to `assistant_allow_dialog_closed`, and changes nothing.
    fn assistant_allow_choose_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.machine.is_some() {
            return;
        }
        let Some(card) = self.assistants.allow.as_mut() else { return };
        if card.asking {
            return;
        }
        card.asking = true;
        card.on_another = true;
        let id = card.id.clone();
        let focus = card.focus.clone();
        let asked = cx.prompt_for_paths(gpui_kit::PathPromptOptions { files: false, directories: true, multiple: false, prompt: Some(tr!("Choose").into()) });
        cx.spawn_in(window, async move |this, cx| {
            let folder = match asked.await {
                Ok(Ok(Some(paths))) => paths.into_iter().next(),
                _ => None,
            };
            let _ = this.update_in(cx, |this, window, cx| {
                // Reopening the same assistant creates another card even when its id is identical.
                if !this.assistants.allow.as_ref().is_some_and(|card| card.asking && card.focus == focus) {
                    return;
                }
                match folder {
                    Some(folder) => this.assistant_allow_take_folder(&id, folder, window, cx),
                    None => this.assistant_allow_dialog_closed(&id, window, cx),
                }
            });
        })
        .detach();
        cx.notify();
    }

    /// The dialog was closed with no folder (Esc or Cancel of the system's own, or it could not be shown): nothing is picked, allowed or said, the keys go back to the pick that there was, and the card has
    /// the keyboard again. An answer for a card that is gone, or for another assistant's, changes nothing.
    pub(super) fn assistant_allow_dialog_closed(&mut self, id: &AssistantId, window: &mut Window, cx: &mut Context<Self>) {
        let Some(card) = self.assistants.allow.as_mut() else { return };
        if card.id != *id {
            return;
        }
        card.asking = false;
        card.on_another = false;
        window.focus(&card.focus, cx);
        cx.notify();
    }

    /// The folder that the dialog gave: a row of the card from now on (the one that the listed Projects already have where it is one of them), and the pick. Nothing is allowed by it: the button is the
    /// approval. The one place that the answer of the dialog goes to, and where the tests of the window come. An answer for a card that is gone, or for another assistant's, changes nothing: what was
    /// chosen for one assistant is never allowed to another.
    pub(super) fn assistant_allow_take_folder(&mut self, id: &AssistantId, folder: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let Some(card) = self.assistants.allow.as_mut() else { return };
        if card.id != *id {
            return;
        }
        card.asking = false;
        let at = match card.folders.iter().position(|have| *have == folder) {
            Some(at) => at,
            None => {
                // One row of the dialog at most: a later answer takes the place of the earlier one.
                if let Some(before) = card.asked.take() {
                    card.folders.retain(|have| *have != before);
                }
                card.asked = Some(folder.clone());
                card.folders.push(folder);
                card.folders.len() - 1
            }
        };
        card.picked = Some(at);
        card.own_picked = false;
        card.on_another = false;
        card.fault = None;
        window.focus(&card.focus, cx);
        cx.notify();
    }

    /// `Allow & open`: the Project that is picked is allowed to the assistant, or, where the folder of its own is picked, that folder is made and allowed to it and to it alone, and its Thread opens.
    /// Without a pick the card says so and stays, and so it does where the folder or the Project cannot be had.
    pub(super) fn assistant_allow_confirm(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(card) = self.assistants.allow.as_ref() else { return };
        if card.asking { return; }
        let (id, own, folder) = (card.id.clone(), card.own_picked, card.picked_folder().cloned());
        let origin = card.origin;
        let allowed = if let Some((pane, seen, _)) = origin {
            let Some(path) = folder.as_ref() else {
                if let Some(card) = self.assistants.allow.as_mut() {
                    card.fault = Some(tr!("Choose the Project it works in").to_string());
                }
                cx.notify();
                return;
            };
            if self.machine.is_some() || !self.tabs.get(self.active).is_some_and(|tab| tab.focused == pane)
                || !card.binding.as_ref().is_some_and(|tie| tie.assistant == id)
                || self.space_tie(pane, cx) != card.binding {
                return self.leave_assistant_allow(window, cx);
            }
            // Recheck the assistant under the write lock. Never renew a prior grant by picking an alias.
            use crate::assistants::{Fault, boundary};
            self.assistants.store.change(|people, now| {
                let one = people.get(&id).ok_or_else(|| Fault::Unknown(id.clone()))?;
                if people.found().forbids_writing().is_some() || !people.unread().is_empty()
                    || !one.is_active() || one.scope.project().is_some() || one.revision != seen {
                    return Err(Fault::Stale { revision: one.revision });
                }
                let place = boundary::grant(&one.host, path, now).map_err(Fault::Place)?;
                if one.allowed.iter().any(|p| p.project == place.project) {
                    return Ok(false);
                }
                people.grant(&id, seen, place, now)?;
                Ok(true)
            })
        } else if own {
            logic::settle_home(&self.assistants.store, &id)
        } else if let Some(folder) = folder {
            logic::allow(&self.assistants.store, &id, &folder).map(|_| true)
        } else {
            if let Some(card) = self.assistants.allow.as_mut() {
                card.fault = Some(tr!("Choose the Project it works in").to_string());
            }
            cx.notify();
            return;
        };
        match allowed {
            Ok(false) if origin.is_some() => {
                if let Some(card) = self.assistants.allow.as_mut() {
                    card.fault = Some(tr!("This Project is already allowed.").to_string());
                    card.picked = None;
                }
                cx.notify();
            }
            Ok(_) => {
                self.assistants.forget();
                self.assistants.allow = None;
                if let Some((pane, _, at)) = origin {
                    return self.return_to_access(pane, at, &id, window, cx);
                }
                self.talk_to_assistant(id.as_str(), window, cx);
                self.focus_current(window, cx);
                cx.notify();
            }
            Err(fault) => {
                if let Some(card) = self.assistants.allow.as_mut() {
                    card.fault = Some(super::assistant_sheet::fault_words(&fault));
                    // A folder of the dialog that cannot be allowed (it is gone) is not left as a row to press again: the line says why, and another folder is asked for.
                    if matches!(fault, crate::assistants::Fault::Place(_))
                        && let Some(gone) = card.asked.clone().filter(|asked| card.picked_folder() == Some(asked))
                    {
                        card.folders.retain(|have| *have != gone);
                        card.asked = None;
                        card.picked = None;
                    }
                }
                cx.notify();
            }
        }
    }

    fn assistant_allow_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        // A window of another Computer has no system dialog for that Computer's folders, so the walk has no last stop there.
        let another = self.machine.is_none();
        let Some(card) = self.assistants.allow.as_mut() else { return };
        match event.keystroke.key.as_str() {
            "escape" => {
                cx.stop_propagation();
                self.leave_assistant_allow(window, cx);
            }
            "enter" => {
                cx.stop_propagation();
                // Where the keys rest on the way to another folder Return asks the dialog, and allows nothing: the button, or Return on a pick, is the approval.
                if card.on_another {
                    self.assistant_allow_choose_folder(window, cx);
                } else {
                    self.assistant_allow_confirm(window, cx);
                }
            }
            key @ ("up" | "down") => {
                cx.stop_propagation();
                // The stops as they stand: the folder of its own first where it is offered, then the Projects, and last the way to another folder where there is one. The first two are picks. The last is none:
                // the pick that there was stays what it is while the keys rest on it, and Up goes back to the Project above it.
                let lead = usize::from(card.own);
                let picks = lead + card.folders.len();
                let Some(end) = (picks + usize::from(another)).checked_sub(1) else { return };
                let at = if card.on_another {
                    Some(picks)
                } else if card.own_picked {
                    Some(0)
                } else {
                    card.picked.map(|at| at + lead)
                };
                let to = match (at, key) {
                    (None, "down") => 0,
                    (None, _) => end,
                    (Some(at), "down") => (at + 1).min(end),
                    (Some(at), _) => at.saturating_sub(1),
                };
                if to >= picks {
                    card.on_another = true;
                } else {
                    card.on_another = false;
                    card.own_picked = to < lead;
                    card.picked = to.checked_sub(lead);
                }
                card.fault = None;
                cx.notify();
            }
            _ => {}
        }
    }

    /// One row of the card, drawn the same for a Project and for the folder of its own: the glyph of a folder, a name with a line under it, and the tick of the one that is picked. `lit` is the row that
    /// the keys rest on: the pick, or the way to another folder, which is never ticked.
    fn assistant_allow_row(&self, which: Chosen, words: (String, String), (picked, lit): (bool, bool), cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let (id, ink) = match which {
            Chosen::Own => ("assistant-allow-own".to_string(), theme.text_faint),
            Chosen::Project(at) => (format!("assistant-allow-folder-{at}"), theme.text_dim),
            Chosen::Another => ("assistant-allow-another".to_string(), theme.text_dim),
        };
        let glyph_of = if matches!(which, Chosen::Another) { assets::FOLDER_PLUS } else { assets::FOLDER };
        let (title, under) = words;
        let shown = div()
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
            .when(lit, |row| row.bg(design::hover(&theme, Tone::Floating)))
            .child(glyph(glyph_of, controls::ICON, ink))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .justify_center()
                    .child(div().truncate().text_size(px(12.5)).text_color(theme.text).child(SharedString::from(title)))
                    .children((!under.is_empty()).then(|| div().truncate().text_size(px(11.0)).text_color(theme.text_faint).child(SharedString::from(under)))),
            )
            .child(div().flex_none().w(px(controls::ICON_SMALL)).h(px(controls::ICON_SMALL)).children(picked.then(|| glyph(assets::CHECK, controls::ICON_SMALL, theme.text))))
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                cx.stop_propagation();
                match which {
                    Chosen::Own => this.assistant_allow_pick_own(cx),
                    Chosen::Project(at) => this.assistant_allow_pick(at, cx),
                    Chosen::Another => this.assistant_allow_choose_folder(window, cx),
                }
            }));
        probe::named(shown, move || id).into_any_element()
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
        // The folder of its own stands first where it is offered, as `No Project` does in the sheet; the Projects follow in the order the window lists them.
        let own = card.own.then(|| {
            let words = (tr!("No Project").to_string(), tr!("It works in a folder of its own").to_string());
            self.assistant_allow_row(Chosen::Own, words, (card.own_picked, card.own_picked && !card.on_another), cx)
        });
        // The system's own dialog for a folder that none of the rows is stands last, as it does in the sheet; a window of another Computer has no such dialog for that Computer's folders. It is lit where the keys
        // rest on it, and the pick that there was keeps its tick.
        let another = self
            .machine
            .is_none()
            .then(|| self.assistant_allow_row(Chosen::Another, (tr!("Choose another folder\u{2026}").to_string(), String::new()), (false, card.on_another), cx));
        let rows: Vec<gpui_kit::AnyElement> = own
            .into_iter()
            .chain(card.folders.iter().enumerate().map(|(at, folder)| {
                let words = (self.config.project_label(folder), place_of(folder, home.as_deref(), PLACE_MOST));
                let picked = card.picked == Some(at);
                self.assistant_allow_row(Chosen::Project(at), words, (picked, picked && !card.on_another), cx)
            }))
            .chain(another)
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
            widgets::button(go_id, if card.origin.is_some() { tr!("Allow Project") } else { tr!("Allow & open") }, widgets::Kind::Primary, theme).on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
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
