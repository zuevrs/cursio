//! Putting the accounts of an agent in the order a person likes (`accounts::order`): the rotation tries them in it, `Next in line` follows it and the card lists them so. A row is taken by hand and let go on the row of
//! another account of the same agent, which it takes the place of (`computer_order.rs` does the same for the computers); with the keyboard on a row, the secondary key and the up or down arrow move it one place.
//! An account is known by its name, which is the name of its folder, so the order stays with the account whatever the rows show while they are drawn again, and the keyboard stays on the row that was moved.
//! A move is written at once and out of the way of the disk (`accounts::order::moved_in_a_click`); the page is read again to say who is next. Nothing of an account goes with its place: no login, no folder, no Thread.

use super::account_row::Said;
use super::*;
use crate::accounts;
use crate::sessions::Product;
use std::rc::Rc;

/// What the tooltip of an account's name says of the order under the two keys: the way of the hand.
const ORDER_HINT: &str = tr_const!("Drag to change the order");

/// The account that is carried down the list: its name, which is what the store and the rows know it by. Only the card of one agent is open at a time, so it is the card's own accounts it can be let go on.
#[derive(Clone)]
pub(in crate::settings_ui) struct DraggedAccount {
    pub(in crate::settings_ui) name: String,
}

/// The stop of the Tab key that the row of an account is, as a script knows it: named by the account and never by its place, so that the keyboard stays on the account when it is moved.
pub(in crate::settings_ui) fn stop_name(product: Product, name: &str) -> String {
    format!("agent-account-stop-{}-{}", accounts::product_slug(product), name)
}

/// What the name of an account says when it is rested on, where the rows can be moved: the two keys, and under them the way of the hand.
pub(in crate::settings_ui) fn order_tip(theme: Theme) -> impl Fn(&mut Window, &mut gpui_kit::App) -> gpui_kit::AnyView + 'static {
    use crate::keymap::live::chord_or;
    let rows = vec![
        (SharedString::from(tr!("Move up")), Some(SharedString::from(chord_or("\u{2318}\u{2191}", "ctrl-up")))),
        (SharedString::from(tr!("Move down")), Some(SharedString::from(chord_or("\u{2318}\u{2193}", "ctrl-down")))),
    ];
    widgets::tip_rows_of(rows, Some(SharedString::from(tr!(ORDER_HINT))), theme)
}

impl SettingsView {
    /// The accounts of `product` by name in the order the card draws them: the order a person put them in where there is one (the store lists them so), else the order of the last read (the one in use, the ready
    /// ones, those close to a limit and those that are out), and the accounts that the read does not have yet after them.
    pub(in crate::settings_ui) fn accounts_shown(&self, product: Product, infos: &[accounts::ProfileInfo]) -> Vec<String> {
        if accounts::order::is_ordered_in(&self.catalogue.accounts.base, product) {
            return infos.iter().map(|info| info.profile.clone()).collect();
        }
        let read = self.accounts_page.read.iter().flatten().find(|agent| agent.product == product);
        let mut order: Vec<String> = read
            .map(|agent| agent.rows.iter().map(|one| one.info.profile.clone()).filter(|profile| infos.iter().any(|info| info.profile == *profile)).collect())
            .unwrap_or_default();
        let rest: Vec<String> = infos.iter().map(|info| info.profile.clone()).filter(|profile| !order.contains(profile)).collect();
        order.extend(rest);
        order
    }

    /// The row of the account `name` of `product` made a thing to take by hand, a place to let go on and a stop of the Tab key and the arrows (`row_stop_in`) whose keys move it one place. `list` is the names of the
    /// stops of the agent's rows in the order they are drawn and whether this is where the Tab key stops. The row that the carried account would take the place of is lit (`agent-account-lit-…` to a script); what is
    /// in the row (its buttons) takes its own presses.
    pub(in crate::settings_ui) fn account_reorderable(&self, product: Product, name: &str, list: (Rc<Vec<String>>, bool), row: AnyElement, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let at = format!("{}-{}", accounts::product_slug(product), probe::slug(name, || "account".to_string()));
        // Lit only while an account is carried: a drag that ended outside every row leaves nothing lit behind.
        let lit = self.catalogue.accounts.over.as_ref().is_some_and(|(of, over)| *of == product && over == name) && cx.has_active_drag();
        let (taken, here, target, keyed) = (DraggedAccount { name: name.to_string() }, name.to_string(), name.to_string(), name.to_string());
        let (lit_name, drag_name) = (format!("agent-account-lit-{at}"), format!("agent-account-drag-{at}"));
        let press = div().id(SharedString::from(drag_name.clone())).w_full().child(row);
        let line = self
            .row_stop_in(press, &stop_name(product, name), Some(list), cx)
            .when(lit, |line| line.bg(design::selected(&theme, Tone::Card)).child(named(div().absolute().size(px(0.0)), move || lit_name)))
            .on_drag(taken, move |taken, grab, _, cx| {
                let (name, grab) = (SharedString::from(taken.name.clone()), (f32::from(grab.x), f32::from(grab.y)));
                cx.new(|_| crate::settings_ui::computer_order::NameGhost::new(name, theme, grab, "account-ghost"))
            })
            // Every row hears every move of the drag: the one that has the pointer is lit and the one that had it is not.
            .on_drag_move::<DraggedAccount>(cx.listener(move |this, event: &gpui_kit::DragMoveEvent<DraggedAccount>, _, cx| {
                let inside = event.bounds.contains(&event.event.position);
                let carried = event.drag(cx).name.clone();
                this.account_over_moved(product, &here, &carried, inside, cx);
            }))
            .on_drop(cx.listener(move |this, carried: &DraggedAccount, _, cx| {
                cx.stop_propagation();
                this.account_drop(product, &carried.name, &target, cx);
            }))
            .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                if this.account_key(product, &keyed, event, window, cx) {
                    cx.stop_propagation();
                }
            }));
        named(line, move || drag_name).into_any_element()
    }

    /// The pointer moved while the account `carried` is carried, and `inside` says whether it is on the row of `name`: that row is lit, as the place the account would take. An account is never lit over its own row.
    fn account_over_moved(&mut self, product: Product, name: &str, carried: &str, inside: bool, cx: &mut Context<Self>) {
        let here = (product, name.to_string());
        if inside && carried != name {
            if self.catalogue.accounts.over.as_ref() != Some(&here) {
                self.catalogue.accounts.over = Some(here);
                cx.notify();
            }
        } else if self.catalogue.accounts.over.as_ref() == Some(&here) {
            self.catalogue.accounts.over = None;
            cx.notify();
        }
    }

    /// The account `carried` was let go on the row of `onto`: it takes that place. The rows stand so at once, from the store that was written.
    fn account_drop(&mut self, product: Product, carried: &str, onto: &str, cx: &mut Context<Self>) {
        self.catalogue.accounts.over = None;
        let shown = self.accounts_shown(product, &self.account_names(product));
        let written = accounts::order::moved_in_a_click(&self.catalogue.accounts.base, product, carried, onto, &shown);
        self.account_order_written(product, written, cx);
    }

    /// The account `name` moved one place, up or down: the same order that a drop on its neighbour makes. Nothing at an end of the list.
    pub(in crate::settings_ui) fn account_step(&mut self, product: Product, name: &str, up: bool, cx: &mut Context<Self>) {
        let shown = self.accounts_shown(product, &self.account_names(product));
        let written = accounts::order::stepped_in_a_click(&self.catalogue.accounts.base, product, name, up, &shown);
        self.account_order_written(product, written, cx);
    }

    /// `Usual order`: the order a person put the accounts in is let go, and they stand as the rotation finds them again.
    pub(in crate::settings_ui) fn account_order_reset(&mut self, product: Product, cx: &mut Context<Self>) {
        let written = accounts::order::reset_in_a_click(&self.catalogue.accounts.base, product).map(|_| Some(Vec::new()));
        self.account_order_written(product, written, cx);
    }

    /// What came of a write of the order: the rows are drawn from the store, so they stand in it already; the page is read again to say who is next; a disk that refused is said under the accounts, in red.
    fn account_order_written(&mut self, product: Product, written: Result<Option<Vec<String>>, String>, cx: &mut Context<Self>) {
        match written {
            Ok(Some(_)) => {
                self.catalogue.accounts.said = None;
                self.accounts_read_again(cx);
            }
            Ok(None) => {}
            Err(why) => self.catalogue.accounts.said = Some((product, Said::Refused(tr_f!("The order was not saved: {why}", why = why)))),
        }
        cx.notify();
    }

    /// The secondary key (Command on a Mac, Control on a PC) and the up or down arrow on the row of an account that has the keyboard move it one place; the keyboard stays on it, for its stop is named by the account.
    /// Whether the key was taken. The keys of a row that something inside it has (a button) are that control's own.
    fn account_key(&mut self, product: Product, name: &str, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let held = &event.keystroke.modifiers;
        let up = match event.keystroke.key.as_str() {
            "up" => true,
            "down" => false,
            _ => return false,
        };
        let only_secondary = held.secondary(cx) && held.control != held.platform && !held.alt && !held.shift && !held.function;
        if !only_secondary || !self.stop(&stop_name(product, name), cx).is_focused(window) {
            return false;
        }
        self.account_step(product, name, up, cx);
        true
    }
}
