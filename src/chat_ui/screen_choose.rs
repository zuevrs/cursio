//! The list that the screen button opens: what to show to this Thread's agent.
//!
//! The first row is the window that lies behind Cursio (the one the person was last in), so that the usual case is one press; the other windows of the screen are behind `Choose another window`.
//! The whole screen is under them and says so in its words and in its tip: it is not one window, and everything open on it is shown. A press on a row only chooses: the card that says who gets
//! what comes next (`screen_card`), and nothing is given until the person says yes there. The windows are what `attach_window` lists for the `+`: an app's own window, big enough to be one, never
//! Cursio's. Every row names the agent that would be shown it. Where macOS has not let Cursio record the screen, or the system gives no list of windows, the list says so in lines of its own
//! over the rows (`screen_offer`) and still offers what it has: a choice only asks, and the share is refused where it begins if macOS still says no.

pub(super) mod target;

use super::screen_offer::{self, Here, Line};
use super::screen_share::Stand;
use super::*;
use crate::glimpse::Glimpse;
use crate::screen::attended_ui as share;
use crate::screen::{Program, Window as Seen};
pub(super) use target::Picker;

/// How wide the list is at the least: its rows are short, and a list that is no wider than they are looks cut.
const LIST_LEAST: f32 = 220.0;

/// What the row of the window behind Cursio says: `Show Notes to Codex`.
fn show_words(seen: &Seen, agent: &str) -> String {
    let app = target::label(&Glimpse::new(&seen.app, &seen.title, None).label());
    if app.is_empty() { tr_f!("Show a window to {agent}", agent = agent) } else { tr_f!("Show {app} to {agent}", app = app, agent = agent) }
}

/// What the row of a whole screen says: the screen is named when the system supplies a name.
fn display_words(scope: &share::Scope, agent: &str) -> String {
    match scope {
        share::Scope::Display { name, .. } if !name.trim().is_empty() => tr_f!("Show the whole screen ({name}) to {agent}", name = target::label(name), agent = agent),
        _ => tr_f!("Show the whole screen to {agent}", agent = agent),
    }
}

/// What the row of a window in the list of the others says: its app and its title, as the chip is called.
fn choice_words(seen: &Seen) -> String {
    let label = target::label(&Glimpse::new(&seen.app, &seen.title, None).label());
    if label.is_empty() { tr!("A window").to_string() } else { label }
}

/// The window as what a share is of.
fn scope_of(seen: &Seen) -> share::Scope {
    share::Scope::Window { id: seen.id, app: seen.app.clone(), title: seen.title.clone() }
}

/// One row of the list: the words, the name that a script presses it by, what it chooses (nothing for a row that is only there, dimmed; for a window, the program that the list showed behind it and
/// when it began, as the list noted them when it was made, so that the choice is of that window and of none that has the number, or the same pid, by the time it is pressed) and what it says when
/// it is pointed at.
fn row(view: &WeakEntity<ChatView>, words: String, name: String, pick: Option<(share::Scope, Option<Program>, Picker)>, tip: Option<(String, Theme)>) -> PopupMenuItem {
    let pickable = pick.is_some();
    let (shown, view) = (SharedString::from(words), view.clone());
    crate::controls::menu_item(move |_, _| {
        let name = name.clone();
        let mut words = div().id(SharedString::from(name.clone())).w_full().text_size(px(MENU_WORDS)).child(shown.clone());
        if pickable {
            words = words.min_w_0().max_w(px(330.0)).truncate();
        }
        if let Some((tip, theme)) = tip.clone() {
            words = words.tooltip(widgets::tip_of(tip, None, theme));
        }
        named(words, move || name)
    })
    .on_click(move |_, _, cx| {
        if let Some((scope, listed, picker)) = pick.clone() {
            view.update(cx, |this, cx| this.pick_to_show(scope, listed, picker, cx)).ok();
        }
    })
}

/// The line of the list that says another Thread has the share, dimmed: there is one share at a time.
fn taken_row(view: &WeakEntity<ChatView>, name: &str) -> PopupMenuItem {
    row(view, tr!("Another Thread is showing its screen").to_string(), name.to_string(), None, None).disabled(true)
}

/// One of the lines that come first where the list has less than it should (`screen_offer::lines`): a dimmed line with its tip, or the line that asks the window for the page of macOS
/// permissions, where the copy that runs shows how it stands and the way to allow it.
fn line_row(view: &WeakEntity<ChatView>, line: Line, theme: Theme) -> PopupMenuItem {
    match line {
        Line::Says { name, words, tip } => row(view, words, name.to_string(), None, tip.map(|tip| (tip, theme))).disabled(true),
        Line::Permissions { name, words } => {
            let door = view.clone();
            row(view, words, name.to_string(), None, None).on_click(move |_, _, cx| {
                door.update(cx, |_, cx| cx.emit(ChatEvent::OpenPermissions)).ok();
            })
        }
    }
}

/// The rows of the list: the lines that say where there is less than there should be (macOS has said no, or the system gave no list of windows) and the way to the page where that is mended,
/// then the window behind Cursio, `Choose another window` where there is another, and the whole screens under them. The windows and the screens are offered where macOS has said no as well: a
/// choice only asks, and the share is refused where it begins if macOS still says no. Where there is nothing at all to show a dimmed line says so, unless a line above has said why.
///
/// The list is made at once, from what the window's thread can read without waiting. Where macOS said no and what stands behind it is not known yet, the first line says that it is checking, and a
/// program that is started for the purpose tells it off the window's thread (`refreshed`): the list is made again in the place where it stands when it has, with the same windows.
pub(super) fn rows(menu: PopupMenu, view: &WeakEntity<ChatView>, picker: Picker, theme: Theme, window: &mut Window, cx: &mut Context<PopupMenu>) -> PopupMenu {
    let here = screen_offer::here();
    if here.why == Some(screen_offer::Why::Looking) {
        refreshed(view, picker.clone(), theme, here.clone(), window, cx);
    }
    filled(menu, view, picker, theme, here, window, cx)
}

/// What the list is made again with when the program that tells what stands behind the no of macOS has told it: the list is rebuilt in the place where it stands (`PopupMenu::rebuild`), from the
/// windows that were listed when it opened, with the lines that the answer gives. A list that was shut by then is not there to be made again, and the answer is let go.
fn refreshed(view: &WeakEntity<ChatView>, picker: Picker, theme: Theme, here: Here, window: &mut Window, cx: &mut Context<PopupMenu>) {
    let view = view.clone();
    cx.spawn_in(window, async move |menu, cx| {
        let why = cx.background_executor().spawn(async { screen_offer::told() }).await;
        menu.update_in(cx, move |menu, window, cx| {
            let here = Here { why: Some(why), ..here };
            menu.rebuild(window, cx, move |menu, window, cx| filled(menu, &view, picker, theme, here, window, cx));
        })
        .ok();
    })
    .detach();
}

/// The rows of the list for what the system said (`rows` says it, `refreshed` says it again).
fn filled(menu: PopupMenu, view: &WeakEntity<ChatView>, picker: Picker, theme: Theme, here: Here, window: &mut Window, cx: &mut Context<PopupMenu>) -> PopupMenu {
    let agent = picker.agent.as_str();
    let lines = screen_offer::lines(&here);
    let (said, unlisted, windows) = (!lines.is_empty(), here.unlisted.is_some(), here.windows);
    let displays = share::displays();
    let mut menu = menu;
    for line in lines {
        menu = menu.item(line_row(view, line, theme));
    }
    let nothing = windows.is_empty() && displays.is_empty();
    if said && !(nothing && unlisted) {
        menu = menu.separator();
    }
    if nothing {
        return if unlisted { menu } else { menu.item(row(view, tr!("No window to show").to_string(), "chat-screen-none".to_string(), None, None).disabled(true)) };
    }
    if let Some((first, rest)) = windows.split_first() {
        let words = show_words(&first.window, agent);
        menu = menu.item(row(view, words, "chat-screen-window".to_string(), Some((scope_of(&first.window), Some(first.program), picker.clone())), Some((choice_words(&first.window), theme))));
        if !rest.is_empty() {
            let (rest, view, picker) = (rest.to_vec(), view.clone(), picker.clone());
            menu = menu.submenu(tr!("Choose another window"), window, cx, move |sub, _, _| {
                rest.iter().fold(sub, |sub, offered| {
                    let (seen, name) = (&offered.window, format!("chat-screen-window-{}", offered.window.id));
                    sub.item(row(&view, choice_words(seen), name, Some((scope_of(seen), Some(offered.program), picker.clone())), Some((choice_words(seen), theme))))
                })
            });
        }
    }
    if !windows.is_empty() && !displays.is_empty() {
        menu = menu.separator();
    }

    for display in displays {
        let name = match &display {
            share::Scope::Display { id, .. } => format!("chat-screen-display-{id}"),
            share::Scope::Window { .. } => continue,
        };
        let warning = (tr!("Shows everything on that screen, not one window").to_string(), theme);
        menu = menu.item(row(view, display_words(&display, agent), name, Some((display, None, picker.clone())), Some(warning)));
    }
    menu
}

/// What the button opens, as the list of its own state: the choice of what to show where nothing is shared, and the line that says so where another Thread holds the share. (A Thread that
/// holds the share has no list: its button takes the share back.)
pub(super) fn list(view: WeakEntity<ChatView>, picker: Picker, theme: Theme, stand: Stand) -> impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static {
    move |menu, window, cx| {
        let menu = match stand {
            Stand::Free => rows(menu, &view, picker.clone(), theme, window, cx),
            Stand::Taken => menu.item(taken_row(&view, "chat-screen-taken")),
            Stand::Mine => menu,
        };
        menu.min_w(px(LIST_LEAST))
    }
}

/// The button as rows of the overflow's list, for a bar that has no room for it: the same rows, or the one thing to do where this Thread holds the share.
pub(super) fn listed(view: WeakEntity<ChatView>, picker: Picker, theme: Theme, stand: Stand, asking: bool) -> impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static {
    move |menu, window, cx| match stand {
        Stand::Free => rows(menu, &view, picker.clone(), theme, window, cx),
        Stand::Taken => menu.item(taken_row(&view, "chat-more-screen")),
        Stand::Mine => {
            let (words, intent) = if asking { (tr!("Cancel").to_string(), share::Intent::Cancel) } else { (tr!("Stop showing").to_string(), share::Intent::Stop) };
            let view = view.clone();
            let shown = SharedString::from(words);
            let item = crate::controls::menu_item(move |_, _| named(div().w_full().text_size(px(MENU_WORDS)).child(shown.clone()), || "chat-more-screen".to_string()))
                .on_click(move |_, window, cx| {
                    view.update(cx, |this, cx| this.press_share(intent, window, cx)).ok();
                });
            menu.item(item)
        }
    }
}
