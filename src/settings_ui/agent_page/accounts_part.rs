//! The part of the card of one agent that says who it is signed in as (`agent_page`, `agent_card::Part::Accounts`): its sign-in and the way to sign in as another account, every account of the agent in the
//! order the rotation tries them (`accounts_page::account_standing`: its place, the bars of its windows where there are two or more, `Sign in again`, `Sign out`, `Rename`, `Remove`), the door that adds
//! one, the switch that moves to the next at a limit and the row that gives a project an account of its own (`account_row::accounts_after`).
//!
//! It is what stood in three places: the door `Sign in` at the top of the page of an agent, the accounts behind its fold, and the Accounts page. An agent that has no accounts of its own to keep (Gemini CLI,
//! Droid and the others that sign in on their own screen) has the sign-in line alone, under the heading `Sign in`.

use super::*;
use crate::accounts::standing::Place;
use crate::controls::card_kit;
use crate::limits;
use crate::settings_ui::accounts_page;
use crate::settings_ui::catalogue_page::account_order;
use crate::settings_ui::catalogue_page::account_row::product_of;
use std::rc::Rc;

/// The words that find the part: its name, and the words of what the Accounts page was found by.
pub(in crate::settings_ui) const FRAME_ACCOUNTS: (&str, &str) = (
    tr_const!("Accounts"),
    "accounts account profile profiles default access recover sign in again out login logout limits limit bar five hour week month used left rotation next order quota switch move add rename remove project",
);

impl SettingsView {
    /// The part `Accounts` of the card of an agent that is here: its sign-in line where the agent has one to say, and, for an agent that keeps accounts, every account with what can be done to it. None
    /// where the agent has neither (it takes the person's own keys, or its command has not answered yet), and for an agent that is not here.
    pub(super) fn frame_accounts(&self, row: &Listed<'_>, stand: Stand, window: &Window, cx: &mut Context<Self>) -> Option<Item> {
        if stand == Stand::NotInstalled {
            return None;
        }
        let product = product_of(row.entry).filter(|_| row.state != State::NotFound);
        let mut lines: Vec<AnyElement> = Vec::new();
        lines.extend(self.accounts_sign_in_line(row, stand, cx));
        if let Some(product) = product {
            lines.extend(self.accounts_lines(product, row, window, cx));
        }
        lines.extend(self.cursio_account_note(row.agent.id()));
        if lines.is_empty() {
            return None;
        }
        // An agent that keeps accounts has the part under the heading `Accounts`, one that signs in on its own screen under `Sign in`; a search finds both by the one name. The menu of the account
        // in use stands beside the title, where the accounts are.
        let heading = if product.is_some() { tr!(FRAME_ACCOUNTS.0) } else { tr!("Sign in") };
        let menu = self.agent_page_account(row, cx);
        Some(self.agent_page_frame_beside(heading.to_string(), tr!(FRAME_ACCOUNTS.0), FRAME_ACCOUNTS.1, if product.is_some() { "accounts" } else { "sign-in" }, menu, lines))
    }

    /// One line of the part with the words under its title and, at its right, a control: the same line as `cursio_line`, but each quiet line is named by the caller (the names that scripts read of the
    /// sign-in: `agent-page-says-signed`, `agent-page-says-not-signed`, `agent-page-says-unseen`, `agent-page-says-sign-in`).
    fn accounts_line(&self, name: &str, title: &'static str, says: Vec<(&'static str, String)>, control: Option<AnyElement>) -> AnyElement {
        let theme = self.theme;
        let lines: Vec<AnyElement> = says
            .into_iter()
            .map(|(probe, text)| named(div().text_size(px(12.0)).line_height(px(17.0)).text_color(theme.text_dim).child(SharedString::from(text)), move || probe.to_string()).into_any_element())
            .collect();
        let own = name.to_string();
        named(
            div()
                .flex_none()
                .min_h(px(crate::scale::row_height(crate::scale::Row::Listed)))
                .px(px(controls::MD))
                .py(px(crate::scale::row_pad(crate::scale::Row::Listed)))
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(controls::MD))
                .child(div().flex_1().min_w_0().flex().flex_col().gap(px(2.0)).child(div().text_size(px(13.0)).text_color(theme.text).child(title)).children(lines))
                .children(control.map(|control| div().flex_none().ml_auto().child(control))),
            move || own,
        )
        .into_any_element()
    }

    /// The line that says whether the agent is signed in and offers the way to sign in. Where the agent NEEDS a sign-in (it said so, or its own command said that it is signed out) it says so with the
    /// sentence of where `Sign in` goes, and the button is the head's own where the head has one (it is not drawn twice). For an agent that is signed in, or that Cursio cannot see, it is one quiet line:
    /// `Signed in` and `Use another account`, which opens the agent's own screen in a tab as the head's button does, and Cursio reads nothing of what is typed there. None for an agent that takes the
    /// person's own provider keys, and for one whose command has not answered yet.
    fn accounts_sign_in_line(&self, row: &Listed<'_>, stand: Stand, cx: &mut Context<Self>) -> Option<AnyElement> {
        let theme = self.theme;
        let working = self.row_working(row.entry, &row.line);
        // The door where a sign-in is wanted and the quiet row where the agent has an account are named as they were, one for each, so that a script that waits for either finds what it always found.
        let (title, says, label, name): (&'static str, Vec<(&'static str, String)>, Option<&'static str>, &'static str) = match self.agent_page_sign_in_place(row, stand) {
            SignInPlace::Nowhere => return None,
            SignInPlace::Top => {
                let step = self.row_step(row.entry, &row.line, stand, working.is_some());
                let own = !matches!(step, Some(Step::SignIn | Step::OpenInTab)) && working.is_none();
                let says = self
                    .agent_page_sign_in_first(row, stand)
                    .map(|(kind, words)| (kind.probe(), words))
                    .into_iter()
                    .chain([("agent-page-says-sign-in", Self::agent_page_sign_in_text(row.agent))])
                    .collect();
                (tr!("Sign in"), says, own.then(|| tr!("Sign in")), "agent-page-sign-in-door")
            }
            SignInPlace::Fold(kind, words) => {
                let label = working.is_none().then(|| if kind == SignInSaid::Signed { tr!("Use another account") } else { tr!("Sign in") });
                (tr!("Account"), vec![(kind.probe(), words)], label, "agent-page-sign-in-row")
            }
        };
        let button = label.map(|label| {
            let id = row.entry.id.clone();
            named(
                widgets::button("agent-page-sign-in", label, Kind::Secondary, theme)
                    .tab_stop(true)
                    .key_context(controls::stop_context("agent-page-sign-in"))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.catalogue_sign_in(&id, cx))),
                || "agent-page-sign-in".to_string(),
            )
            .into_any_element()
        });
        Some(self.accounts_line(name, title, says, button))
    }

    /// Every account of `product` in the order the person put them in, or else in the order the rotation tries them, a hairline between two, and what follows them (`account_row::accounts_after`). The accounts are
    /// the store's own (so that one just made is there at once); the place, the reason for being passed over and the windows each was told are what the last read brought (`accounts_page`), which is made again when
    /// a change is made and every few seconds while the card is open. With two accounts or more each row is a stop of the Tab key that moves (`account_order`).
    fn accounts_lines(&self, product: crate::sessions::Product, row: &Listed<'_>, window: &Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let theme = self.theme;
        let now = limits::now();
        let infos = self.account_names(product);
        let read = self.accounts_page.read.iter().flatten().find(|agent| agent.product == product);
        let active = infos.iter().filter(|info| info.active).map(|info| info.profile.as_str());
        let read = read.filter(|agent| accounts_page::access::prediction_current(
            active, agent.rows.iter().filter(|one| one.info.active).map(|one| one.info.profile.as_str()),
        ));
        let rotates = crate::accounts::auto_rotate_in(&self.catalogue.accounts.base, product);
        // In the order the person put them in, else the one the rotation tries them in where that was read, and the accounts the read does not have yet after them.
        let order = self.accounts_shown(product, &infos);
        let bars = crate::settings_ui::agent_card::bars_on_accounts(infos.len());
        // With two accounts or more a row can be moved: each is a stop of the keys (named by the account, so that the keyboard stays on a row that was moved), and the one that has the keyboard, else the first, is where Tab stops.
        let movable = infos.len() >= 2;
        let stops: Rc<Vec<String>> = Rc::new(order.iter().map(|name| account_order::stop_name(product, name)).collect());
        let current = stops.iter().position(|name| self.stop(name, cx).is_focused(window)).unwrap_or(0);
        let rows: Vec<AnyElement> = order
            .iter()
            .enumerate()
            .filter_map(|(at, profile)| {
                let info = infos.iter().find(|info| info.profile == *profile)?;
                let standing = read.and_then(|agent| agent.rows.iter().find(|one| one.info.profile == *profile));
                let place = standing.map_or(if info.active { Place::InUse } else { Place::Later }, |one| one.place);
                let place = crate::settings_ui::agent_card::place_shown(place, infos.len(), rotates);
                let skip = crate::settings_ui::agent_card::skip_shown(standing.and_then(|one| one.skip), infos.len(), rotates);
                let said = standing.and_then(|one| one.said.as_ref());
                let line = self.account_standing(product, info, place, said, bars, accounts_page::InOrder { movable, skip }, now, cx);
                Some(if movable { self.account_reorderable(product, profile, (stops.clone(), at == current), line, cx) } else { line })
            })
            .collect();
        let tells = limits::tells_plan_usage(product.name());
        let mut lines: Vec<AnyElement> = card_kit::between(
            rows.into_iter().map(|one| div().w_full().flex_none().px(px(controls::MD)).child(one).into_any_element()).collect(),
            |_| card_kit::hairline(&theme, Tone::Card, controls::MD).into_any_element(),
        );
        let scope = if infos.iter().any(|info| info.active) {
            tr!("New Threads use the account marked In use unless the project has its own account. Running Threads keep their account.")
        } else {
            tr!("New Threads use the agent’s own login unless the project has its own account.")
        };
        lines.insert(0, self.more_note("accounts-scope", scope));
        if matches!(row.state, State::Failed(_)) {
            lines.insert(1, self.more_note("accounts-check-failed", tr!("Account selection is saved locally. Check your connection and retry the agent check.")));
        } else if row.state == State::NeedsSignIn && !infos.is_empty() {
            lines.insert(1, self.more_note("accounts-recovery", tr!("Use Sign in again on the affected account. Finish in the agent’s tab, then return here.")));
        }
        // Where the agent tells no windows the accounts have no bars, and a line says so once, where there are two of them to be told apart.
        if infos.len() >= 2 && !tells {
            lines.push(self.more_note("agent-page-accounts-no-bars", tr!(accounts_page::NO_WINDOWS)));
        }
        lines.extend(self.accounts_after(row.entry, &row.state, window, cx));
        lines
    }
}
