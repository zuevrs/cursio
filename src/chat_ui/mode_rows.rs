//! The rows of the Thread's mode menus as rows of the kit of cards (`controls::card_kit`): a picture of the KIND of each mode before its name (a lock where the agent asks first, a
//! pencil where it only edits, a list for a plan, a sparkle where a judge of its own decides, an open lock where nothing is asked, an eye where it can only read), the agent's
//! own line under the name exactly as it said it, and the same row for the Sandbox and the Approval where an agent has them (`design39_rich_cards_modes_limits_hover`, the owner's
//! words "иконки режимам бы тоже пригодились": MonoCode draws the same four rows with pictures). Which of an agent's modes is which kind is a row of its card
//! (`vendors::mode_look`), so a mode that no card names is a quiet dot and claims nothing; what colours the chip of the bar stays where the words of the mode put it
//! (`cards::risk_of`).
//!
//! The probe names of a row are the ones it always had: `chat-setting-{id}-{value}` for the row and `chat-menu-{id}-{value}-dot`, `-title` and `-note` for its parts (the first
//! is the lead, which is a picture now and was a dot).

use super::cards::{ModeLead, mode_dot, mode_lead};
use super::*;
use crate::controls::card_kit::{self, Lead};
use crate::vendors::{ModeKind, ModeLook, NO_MODE_LOOK};

/// The look of the agent named `who` (the name it told the Thread), from its card; the look that names nothing where no card is its own.
pub(super) fn look_of(who: &str) -> ModeLook {
    crate::vendors::acp_vendor(&[], who, false).map_or(NO_MODE_LOOK, |spec| spec.mode_look)
}

/// The look of the agent of the Thread behind `view`, read when a menu is built, which is when it opens.
pub(super) fn look_for(view: &WeakEntity<ChatView>, cx: &App) -> ModeLook {
    let who = view.upgrade().and_then(|chat| chat.read(cx).terminal.read(cx).chat().map(|log| log.who.clone())).unwrap_or_default();
    look_of(&who)
}

/// The kind that the card names for a value of the mode that the Thread holds, as the setting `setting_id` has it. Most agents word the values of their mode as their card lists them (`ModeLook::modes`); an
/// agent whose mode is an option of its own has its values listed under that option's id (`ModeLook::others`: Hermes Agent's `edit_approval_policy`, whose real values are `ask`, `workspace_session` and `session`,
/// where its older list of modes says `default`, `accept_edits` and `dont_ask`). None where the card names the value in neither.
pub(super) fn kind_of(look: ModeLook, setting_id: &str, value: &str) -> Option<ModeKind> {
    look.mode_kind(value).or_else(|| look.other_kind(setting_id, value))
}

/// The picture of a kind, none for the kind that a card does not name (that one is a dot).
pub(super) fn picture_of(kind: ModeKind) -> Option<&'static str> {
    match kind {
        ModeKind::AsksFirst => Some(assets::LOCK),
        ModeKind::EditsOnly => Some(assets::PENCIL),
        ModeKind::Plan => Some(assets::LIST),
        ModeKind::Auto => Some(assets::SPARKLES),
        ModeKind::FullAccess => Some(assets::LOCK_OPEN),
        ModeKind::ReadOnly => Some(assets::EYE),
        ModeKind::Other => None,
    }
}

/// The ink of a kind's picture: quiet like the words under it, and the colour of a warning for the one kind that asks about nothing, as the chip and the shield have always said it.
pub(super) fn ink_of(kind: ModeKind, theme: Theme) -> gpui_kit::Hsla {
    if kind == ModeKind::FullAccess { theme.warn } else { theme.text_dim }
}

/// What stands before a mode in its menu: the picture of its kind, or a dot where the card names none. The dot has the colour that the chip's lead has always had for the mode's
/// words (`mode_dot`), except that a mode that asks (whose dot was not seen, its place kept) has a dot of the faintest ink, so that the column of the menu is whole.
pub(super) fn lead_of(kind: ModeKind, value: &str, name: &str, theme: Theme) -> Lead {
    match picture_of(kind) {
        Some(path) => Lead::Glyph(path, ink_of(kind, theme)),
        None => {
            let hue = mode_dot(value, name, theme);
            Lead::Dot(if hue.a == 0.0 { theme.text_faint } else { hue })
        }
    }
}

/// How wide a row of a menu that is `menu_max` wide at the most may be: what is left of the menu when its padding is taken, and in a pane under 300 points what is left of the
/// pane's `room` (`model_menu::within`). The words of a row stand in one column after the picture (`menu_row`), so the note has that less, and a note that is longer than the
/// column is cut with an ellipsis on its one line. A line that does not wrap is as wide as its words (the menu cannot squeeze it), so the row is told the room, not left to the menu.
pub(super) fn note_most(menu_max: f32, room: Option<f32>) -> f32 {
    model_menu::within(menu_max, room) - MENU_ROW_AROUND
}

/// A row of any menu of a mode, a level, a sandbox or an approval, said ONCE: the picture of the kind in a box of its own, and beside it ONE column of the name on one line and under
/// it the agent's own words for it on ONE line, cut with an ellipsis where they are longer (`card_kit::Row::note_lines`: the rule of the menus of the reference, a description that is
/// never a second line of the row nor hangs under the picture). `most` is the widest the row may be, which the menu takes from its longest note. The parts are named `chat-menu-{stem}`
/// `-dot` (the lead), `-title` and `-note`. Every menu of this kind builds its rows with this, and `row_height` counts them.
pub(super) fn menu_row(window: &Window, lead: Lead, title: SharedString, note: SharedString, stem: &str, most: f32) -> card_kit::Row {
    // The note that is longer than its room ends at a word (`note_at_a_word`), not in the middle of one: `window` measures it.
    card_kit::Row::new(lead, title).note(note).note_lines(1).note_max(most).note_at_a_word(window).parts(stem).lead_part("dot")
}

/// How tall a row of `menu_row` is, said from its note before the menu opens (`newroom::menus`): the room round the name's line, and a second line where there is a note, which is one
/// line whatever its length, since a long one is cut.
pub(super) fn row_height(note: &str) -> f32 {
    card_kit::row_height(f32::from(u8::from(!note.is_empty())), false)
}

/// The element closure of a row of the mode menu, drawn in `live` on every frame: the picture of the mode's kind (`look` says it; a mode it does not name is a dot), its name on one
/// line and under it, in the same column, where the agent has words for it, what it means on one line. `room` is the pane's room for a menu in a pane under 300 points.
pub(super) fn mode_row_element(id: &str, row: &chat_options::ModeRow, look: ModeLook, room: Option<f32>, live: LiveTheme) -> impl Fn(&mut Window, &mut App) -> Div + 'static {
    let slug = crate::probe::slug(&row.value, || "value".to_string());
    let key = format!("chat-setting-{id}-{slug}");
    let stem = format!("chat-menu-{id}-{slug}");
    let kind = kind_of(look, id, &row.value).unwrap_or(ModeKind::Other);
    let value = row.value.clone();
    let (title, note) = (SharedString::from(row.title.clone()), SharedString::from(row.note.clone()));
    move |window, _| {
        let theme = live.get();
        let body = menu_row(window, lead_of(kind, &value, &title, theme), title.clone(), note.clone(), &stem, note_most(MODE_MENU_MAX, room)).build(&theme);
        named(body, {
            let key = key.clone();
            move || key.clone()
        })
    }
}

/// Whether a setting's values are rows with a picture before them: the sandbox and the approval of an agent that has them as settings of their own, which say how far it
/// may go as the mode does. Any other option keeps the plain rows of its list.
pub(super) fn says_how_far(setting: &str) -> bool {
    let id = setting.to_ascii_lowercase();
    id == "sandbox" || id.starts_with("approval")
}

/// The element closure of a row of the list of the sandbox or the approval: the same row as a mode's, with the kind that the card names for the value (`look`), else a dot.
pub(super) fn value_row_element(id: &str, value: &str, title: &str, note: Option<String>, look: ModeLook, room: Option<f32>, live: LiveTheme) -> impl Fn(&mut Window, &mut App) -> Div + 'static {
    let key = format!("chat-setting-{}-{}", id, crate::probe::slug(value, || "value".to_string()));
    let stem = format!("chat-menu-{}-{}", id, crate::probe::slug(value, || "value".to_string()));
    let kind = look.other_kind(id, value).unwrap_or(ModeKind::Other);
    let (value, title, note) = (value.to_string(), SharedString::from(title.to_string()), note.map(SharedString::from));
    move |window, _| {
        let theme = live.get();
        let row = menu_row(window, lead_of(kind, &value, &title, theme), title.clone(), note.clone().unwrap_or_default(), &stem, note_most(OTHER_MENU_MAX, room));
        named(row.build(&theme), {
            let key = key.clone();
            move || key.clone()
        })
    }
}

/// What the chip of the bar wears before its words for the mode that is on: the picture of its kind where the card names one, drawn at the size of the picture beside words
/// and named `chat-opt-{id}-mark` as the old marker was; where the card names none, what the words say as before (`mode_lead`: nothing, the small marker, or the shield).
pub(super) fn chip_lead(look: ModeLook, setting_id: &str, value: &str, name: &str, ink: gpui_kit::Hsla, theme: Theme) -> Option<AnyElement> {
    match kind_of(look, setting_id, value).and_then(|kind| picture_of(kind).map(|path| (kind, path))) {
        Some((_, path)) => {
            let id = setting_id.to_string();
            Some(named(div().flex_none().child(glyph(path, crate::controls::ICON_SMALL, ink)), move || format!("chat-opt-{id}-mark")).into_any_element())
        }
        None => match mode_lead(value, name) {
            ModeLead::Shield => Some(glyph(SHIELD, crate::controls::ICON_SMALL, ink).into_any_element()),
            ModeLead::Mark => Some(chip_mark(setting_id, theme).into_any_element()),
            ModeLead::Nothing => None,
        },
    }
}
