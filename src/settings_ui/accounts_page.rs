//! The Accounts page (b2756, F19): every account of each agent in the order the rotation tries them, with a bar for each window it was told and a way to sign in to it again or out of it.
//! After the accounts stand what the plans leave to Settings (`plan_foot`): the three settings of the plans and what the agents used. The plans themselves are not on this page: what an agent's plan says,
//! its refresh and its sign-in are at the foot of the tab list and under the field of a Thread (`controls::limits_card`), where a person looks.
//!
//! The page is a LOOK at what is there. The accounts, the switch that moves to the next one at a limit and the rotation itself are the Agents page's and the engine's
//! (`catalogue_page::account_row`, `accounts::rotate_on_limit_with_error_in`); nothing is moved, picked or kept here. What the page adds is the one place where the accounts of an agent stand side by side:
//! the one in use first, then the one the rotation moves to, then the others as it would try them, those close to a limit after the ready ones and those that are out last (`accounts::standing`). Each has the bars
//! of the windows it was told (`limits_card::meter`, the very bar of the plan's card), when they were told if that was a while ago, and `Sign in again`, which opens the agent's own sign-in for that account in a new
//! tab as `Add account` does (`account_row::sign_in`: the same line behind the variable that names the folder, nothing read out of the folder, no token touched). `Sign out` is the same door the other way
//! (`sign_out`): the agent is asked over its own protocol where it says it can, and it is typed in a new tab where it signs out on its own screen. Where no agent has an account yet, each agent that is here and can
//! have one has an `Add account` of its own (`account_doors`), which opens the form of its page with the keyboard in it.
//!
//! What was read is kept, and read again out of the way of the window when the page is entered and every `EVERY` seconds while it is open: the files are small and local, a limit moves slowly, and a read on the
//! window's thread at each frame would hold the page behind Codex's sessions. An agent that tells no windows (Cursor Agent, OpenCode, omp) is listed with its status alone and says so.

use super::*;
use super::catalogue_page::account_row;
use crate::accounts::{self, standing::{Place, Standing}};
use crate::controls::{card_kit, limits_card};
use crate::limits;
use crate::sessions::Product;
use gpui_kit::component::button::ButtonVariants as _;
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

mod sign_out;

/// How often the page reads the accounts again while it is open.
const EVERY: Duration = Duration::from_secs(15);

/// How long the agent has to answer `logout`, after it has started.
const SIGN_OUT_WITHIN: Duration = Duration::from_secs(25);

/// What the page says while the first read has not come, and when no agent has an account.
const READING: &str = tr_const!("Reading the accounts.");
const NONE_YET: &str = tr_const!("No accounts yet.");
/// The door of an agent that has no account: it makes one.
const ADD_ACCOUNT: &str = tr_const!("Add account");
/// The words that find the cards of the agents.
const ACCOUNT_WORDS: &str = "accounts account profile profiles sign in again out login logout limits limit bar five hour week month used left rotation next order quota switch move";
/// The place of an account in the order, said at the right end of its row.
const IN_USE: &str = tr_const!("In use");
const NEXT: &str = tr_const!("Next in line");
const SIGN_IN_AGAIN: &str = tr_const!("Sign in again");
/// What the head of a card says of the rotation, where the agent has two accounts or more.
const MOVES_ON: &str = tr_const!("Moves to the next account at a limit");
const STAYS: &str = tr_const!("Stays on this account at a limit");
/// What the head says where the agent tells no windows.
const NO_WINDOWS: &str = tr_const!("Does not tell its limits, so the accounts have no bars");
/// Under the bars of an account that the agent has told nothing of yet.
const NOTHING_READ: &str = tr_const!("No limits read for this account yet");
/// What an account's second line says of how it stands against its limits.
const CLOSE: &str = tr_const!("Close to its limit");

/// One agent's accounts as read: in the order the page lists them, and whether the rotation moves at a limit.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Agent {
    pub(super) product: Product,
    pub(super) rows: Vec<Standing>,
    pub(super) rotates: bool,
}

/// What the page keeps: what was read (none until the first read), the read in flight and the timer that reads again, and where the `Sign out` of each account stands, by the account's folder.
#[derive(Default)]
pub(super) struct Seen {
    pub(super) read: Option<Vec<Agent>>,
    reading: Option<Task<()>>,
    polling: Option<Task<()>>,
    sign_outs: HashMap<PathBuf, sign_out::Step>,
}

impl Seen {
    /// Whether the timer that reads again is running, which it does while the page is the open one.
    pub(super) fn is_polling(&self) -> bool {
        self.polling.is_some()
    }
}

/// How an account's second line is inked: quiet, as a warning, or as a limit that is reached.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Mood {
    Warn,
    Danger,
}

/// What the second line of an account says of its status at `now`, and in what mood: nothing for one that is ready, `Close to its limit`, and `At its limit` with when it is back where the limit says
/// when. An exhausted status whose time has passed is ready again (`QuotaStatus::effective`).
pub(super) fn status_words(status: accounts::QuotaStatus, now: i64) -> Option<(String, Mood)> {
    match status.effective(now) {
        accounts::QuotaStatus::Ok => None,
        accounts::QuotaStatus::Warning => Some((tr!(CLOSE).to_string(), Mood::Warn)),
        accounts::QuotaStatus::Exhausted { reset_at } => {
            let words = match reset_at {
                Some(at) => tr_f!("At its limit, back in {time}", time = crate::elapsed::span_fine((at - now).max(60) as u64 / 60 * 60)),
                None => tr!("At its limit").to_string(),
            };
            Some((words, Mood::Danger))
        }
    }
}

/// The place of an account as a word, where it has one worth saying: the one in use and the one the rotation moves to next.
pub(super) fn place_words(place: Place) -> Option<&'static str> {
    match place {
        Place::InUse => Some(tr!(IN_USE)),
        Place::Next => Some(tr!(NEXT)),
        Place::Later => None,
    }
}

/// Every agent that has an account, as the files say now, and whether its rotation moves at a limit. Run off the window's thread.
fn read_all(base: &std::path::Path) -> Vec<Agent> {
    let (now, offset) = limits::clock();
    accounts::PRODUCTS
        .iter()
        .filter_map(|&product| {
            let rows = accounts::standing::standings_in(base, product, now, offset);
            (!rows.is_empty()).then(|| Agent { product, rotates: accounts::auto_rotate_in(base, product), rows })
        })
        .collect()
}

impl SettingsView {
    /// Reads the accounts again, out of the way of the window, when no read is in flight; what came is shown when it differs from what was shown.
    pub(super) fn accounts_read(&mut self, cx: &mut Context<Self>) {
        if self.accounts_page.reading.is_some() {
            return;
        }
        let base = self.accounts_base();
        self.accounts_page.reading = Some(cx.spawn(async move |this, cx| {
            let read = cx.background_executor().spawn(async move { read_all(&base) }).await;
            let _ = this.update(cx, |this, cx| {
                this.accounts_page.reading = None;
                if this.accounts_page.read.as_ref() != Some(&read) {
                    this.accounts_page.read = Some(read);
                    cx.notify();
                }
            });
        }));
    }

    /// Reads now and again every `EVERY` while the Accounts page is the open one; the timer is let go of when the page is left.
    pub(super) fn sync_accounts_polling(&mut self, cx: &mut Context<Self>) {
        if self.page != Page::Accounts {
            self.accounts_page.polling = None;
            // What `Sign out` said stands for as long as the person is on the page; a question that was asked is asked again, and a line that said what came of it gives way to the account's own status.
            self.accounts_page.sign_outs.retain(|_, step| matches!(step, sign_out::Step::Asking { .. }));
            return;
        }
        self.accounts_read(cx);
        if !self.accounts_page.is_polling() {
            self.accounts_page.polling = Some(cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor().timer(EVERY).await;
                    let keep_going = this.update(cx, |this, cx| {
                        if this.page != Page::Accounts {
                            this.accounts_page.polling = None;
                            return false;
                        }
                        this.accounts_read(cx);
                        true
                    });
                    if !keep_going.unwrap_or(false) {
                        break;
                    }
                }
            }));
        }
    }

    /// `Sign in again` on an account: the agent's own sign-in for that account's folder is opened in a new tab, as `Add account` opens it.
    fn account_sign_in(&mut self, product: Product, dir: &std::path::Path, cx: &mut Context<Self>) {
        let Some(sign_in) = account_row::sign_in(product, dir) else { return };
        self.accounts_page.sign_outs.remove(dir);
        cx.emit(account_row::sign_in_event(sign_in));
    }

    /// `Sign out` on an account. Where the agent signs out on its own screen or with a line of its own program, one press types that in a new tab for the person to run, as `Sign in again` does.
    /// Where Cursio signs out itself, over the agent's own protocol, the first press asks (the line under the account says what the next one does, and `Cancel` takes it back) and the second signs
    /// out. A press while the agent is being asked does nothing.
    fn account_sign_out(&mut self, product: Product, profile: &str, dir: &std::path::Path, cx: &mut Context<Self>) {
        let Some(plan) = sign_out::plan_for(crate::os_shell::typed_form(), product, dir) else { return };
        let asking = matches!(self.accounts_page.sign_outs.get(dir), Some(sign_out::Step::Asking { .. }));
        let sure = matches!(self.accounts_page.sign_outs.get(dir), Some(sign_out::Step::Sure));
        match plan {
            _ if asking => {}
            sign_out::Plan::Type(tab) => {
                self.accounts_page.sign_outs.insert(dir.to_path_buf(), sign_out::Step::Said { words: tab.then.clone(), failed: false });
                cx.emit(SettingsEvent::TypeInNewTab(tab.line));
                cx.notify();
            }
            sign_out::Plan::Ask { typed } if sure => self.account_sign_out_ask(product, profile.to_string(), dir.to_path_buf(), typed, cx),
            sign_out::Plan::Ask { .. } => {
                self.accounts_page.sign_outs.insert(dir.to_path_buf(), sign_out::Step::Sure);
                cx.notify();
            }
        }
    }

    /// `Cancel` on the question that `Sign out` asked: the account stands as it did, with the line of its status.
    fn account_sign_out_cancel(&mut self, dir: &std::path::Path, cx: &mut Context<Self>) {
        if matches!(self.accounts_page.sign_outs.get(dir), Some(sign_out::Step::Sure)) {
            self.accounts_page.sign_outs.remove(dir);
            cx.notify();
        }
    }

    /// Asks the agent to sign out of the account whose folder is `dir`, out of the way of the window, and says what came of it. Where the agent cannot be run, does not say it can or says no, the line is
    /// typed in a new tab instead (and the line under the account keeps the agent's own words), so that the press never ends with nothing to do.
    fn account_sign_out_ask(&mut self, product: Product, profile: String, dir: PathBuf, typed: sign_out::Tab, cx: &mut Context<Self>) {
        use crate::acp::SignedOut;
        let (agent, Some(var)) = (product.name(), accounts::env_var(product)) else { return };
        let launched = self.catalogue.launch_for(product);
        let (key, folder) = (dir.clone(), dir.clone());
        let task = cx.spawn(async move |this, cx| {
            let said = match launched {
                Ok((command, launch)) => {
                    let within = launch.within() + SIGN_OUT_WITHIN;
                    Ok(cx.background_executor().spawn(async move { crate::acp::sign_out_within(&command, &launch, (var, &folder), within) }).await)
                }
                Err(why) => Err(why),
            };
            let _ = this.update(cx, |this, cx| {
                let step = match said {
                    Ok(SignedOut::Done) => sign_out::Step::Said { words: sign_out::signed_out(&profile), failed: false },
                    Ok(SignedOut::Failed(why)) => {
                        cx.emit(SettingsEvent::TypeInNewTab(typed.line.clone()));
                        sign_out::Step::Said { words: sign_out::failed(agent, &profile, &why, &typed), failed: true }
                    }
                    Ok(SignedOut::NotOffered) => {
                        cx.emit(SettingsEvent::TypeInNewTab(typed.line.clone()));
                        sign_out::Step::Said { words: sign_out::not_offered(agent, &typed), failed: false }
                    }
                    Err(why) => {
                        cx.emit(SettingsEvent::TypeInNewTab(typed.line.clone()));
                        sign_out::Step::Said { words: sign_out::not_asked(&why, &typed), failed: false }
                    }
                };
                this.accounts_page.sign_outs.insert(dir, step);
                cx.notify();
            });
        });
        self.accounts_page.sign_outs.insert(key, sign_out::Step::Asking { _task: task });
        cx.notify();
    }

    /// The items of the Accounts page: the card of each agent's accounts in the order the rotation tries them (`Sign in again`, `Sign out`), then what the plans leave to Settings (`plan_foot`: the three
    /// settings and what was used). Where no agent has an account yet, a door for each agent that can have one stands in the place of the cards (`account_doors`).
    pub(super) fn accounts_items(&self, cx: &mut Context<Self>) -> Vec<Item> {
        let mut items = Vec::new();
        for agent in self.accounts_page.read.iter().flatten() {
            items.push(Item::Card { label: agent.product.name(), #[cfg(test)] words: ACCOUNT_WORDS, body: self.accounts_card(agent, cx).into_any_element() });
        }
        match &self.accounts_page.read {
            None => items.push(Item::About(tr!(READING))),
            Some(read) if read.is_empty() => items.extend(self.account_doors(cx)),
            Some(_) => {}
        }
        items.extend(self.plan_foot(cx));
        items
    }

    /// Where no agent has an account yet: one row for each agent that is here and can have one, with the door that makes it. The press opens the page of that agent with the form of a new account open
    /// and the keyboard in its field (`Add account`, as the head of the agent's page has it). The rows are no setting, so a search does not list them.
    fn account_doors(&self, cx: &mut Context<Self>) -> Vec<Item> {
        let can: Vec<Product> = self
            .catalogue_entries()
            .iter()
            .filter(|entry| !entry.own && !crate::catalogue::is_folded(entry) && self.catalogue_state(&entry.id) != crate::catalogue::State::NotFound)
            .filter_map(account_row::product_of)
            .collect();
        let mut items = vec![Item::About(tr!(NONE_YET))];
        for product in can {
            let name = format!("accounts-add-{}", accounts::product_slug(product));
            let door = named(
                widgets::button(SharedString::from(name.clone()), tr!(ADD_ACCOUNT), Kind::Quiet, self.theme)
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.account_add_from_here(product, window, cx))),
                move || name,
            );
            if let Item::Row(row) = self.calm_says(product.name(), None, ACCOUNT_WORDS, door) {
                items.push(Item::Pointer(row));
            }
        }
        // The doors are a card of their own: the rows that follow are settings, and one card for both read as one list.
        if items.len() > 1 {
            items.push(Item::Break);
        }
        items
    }

    /// `Add account` on the Accounts page: the page of the agent opens, with the form of a new account in front.
    fn account_add_from_here(&mut self, product: Product, window: &mut Window, cx: &mut Context<Self>) {
        self.show_agent(product.spec().id, window, cx);
        self.account_open_form(product, true, window, cx);
    }

    /// What a search looks through on this page, which must be what `searchable(items)` makes of the page's items: the card of each agent's accounts in the order they are drawn, the three settings and the
    /// Used card (the lines that say nothing was read or none is there, and the doors of an empty page, are not looked through).
    pub(super) fn accounts_searchable(&self) -> Vec<(&'static str, String, &'static str, Option<&'static str>)> {
        let mut found: Vec<(&'static str, String, &'static str, Option<&'static str>)> =
            self.accounts_page.read.iter().flatten().map(|agent| (agent.product.name(), String::new(), ACCOUNT_WORDS, None)).collect();
        found.extend(self.plan_foot_searchable());
        found
    }

    /// What the page says, for scripts and tests (`describe`): each account in the order listed, with its place, how it stands and the windows it was told.
    pub(super) fn accounts_page_describe(&self) -> String {
        if self.page != Page::Accounts {
            return String::new();
        }
        let mut out = String::new();
        let now = limits::now();
        for agent in self.accounts_page.read.iter().flatten() {
            for one in &agent.rows {
                let place = match one.place {
                    Place::InUse => " in-use",
                    Place::Next => " next",
                    Place::Later => "",
                };
                let status = one.info.status.effective(now).word();
                let windows = one.said.as_ref().map_or(String::new(), |said| format!(" {}", said.brief()));
                let step = self.accounts_page.sign_outs.get(&one.info.dir);
                let sign_out = step.map_or(String::new(), |step| format!(" sign-out:{}", step.word()));
                out.push_str(&format!("  account: {} {}{place} {status}{windows}{sign_out}\n", agent.product.name(), one.info.profile));
                if let Some(step) = step {
                    out.push_str(&format!("  sign-out: {} {}: {}\n", agent.product.name(), one.info.profile, sign_out::words(step, agent.product.name(), &one.info.profile).0));
                }
            }
        }
        out
    }

    /// The card of one agent: its mark and name with what the rotation does, then an account for each with a hairline between them.
    fn accounts_card(&self, agent: &Agent, cx: &mut Context<Self>) -> gpui_kit::Div {
        let (theme, product) = (self.theme, agent.product);
        let stem = format!("card-accounts-{}", accounts::product_slug(product));
        let mark = crate::welcome_ui::agent_tile(theme, product.name(), card_kit::TILE, None).into_any_element();
        let mut head = card_kit::Row::new(card_kit::Lead::Mark(mark), tr_f!("{name} accounts", name = product.name())).parts(format!("{stem}-head"));
        let tells = limits::tells_plan_usage(product.name());
        if !tells {
            head = head.note(tr!(NO_WINDOWS)).note_lines(1);
        } else if agent.rows.len() >= 2 {
            // One line, cut with an ellipsis where the card is too narrow: how the rotation goes is set on the agent's own page (`ROTATE`), and the head only says where it stands.
            head = head.note(if agent.rotates { tr!(MOVES_ON) } else { tr!(STAYS) }).note_lines(1);
        }
        let now = limits::now();
        let rows: Vec<AnyElement> = agent.rows.iter().map(|one| self.account_standing(product, one, tells, now, cx)).collect();
        let between = card_kit::between(rows, |_| card_kit::hairline(&theme, Tone::Card, controls::MD).into_any_element());
        controls::settings_card(&theme)
            .p(px(controls::MD))
            .child(named(
                div().w_full().flex().flex_col().child(head.build(&theme)).child(card_kit::hairline(&theme, Tone::Card, 0.0)).children(between),
                move || stem,
            ))
    }

    /// One account: its name with its place and `Sign in again`, how it stands under the name, and the bars of the windows it was told.
    fn account_standing(&self, product: Product, one: &Standing, tells: bool, now: i64, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let at = format!("{}-{}", accounts::product_slug(product), probe::slug(&one.info.profile, || "account".to_string()));
        let dir = one.info.dir.clone();
        let sign_name = format!("accounts-sign-in-{at}");
        let sign = named(
            card_kit::row_button(SharedString::from(sign_name.clone()), tr!(SIGN_IN_AGAIN), Kind::Quiet, theme).on_click({
                let dir = dir.clone();
                cx.listener(move |this, _: &ClickEvent, _, cx| this.account_sign_in(product, &dir, cx))
            }),
            move || sign_name,
        );
        // `Sign out` stands beside it where the agent's card knows a way to do it; where Cursio asked and waits for the second press, `Cancel` stands before it and `Sign in again` gives way: the
        // question is only whether to sign out.
        let plan = sign_out::plan_for(crate::os_shell::typed_form(), product, &dir);
        let step = self.accounts_page.sign_outs.get(&dir);
        let sure = matches!(step, Some(sign_out::Step::Sure));
        let out = plan.as_ref().map(|_| {
            let out_name = format!("accounts-sign-out-{at}");
            let button = card_kit::row_button(SharedString::from(out_name.clone()), sign_out::button_words(step), if sure { Kind::Secondary } else { Kind::Quiet }, theme)
                .disabled(matches!(step, Some(sign_out::Step::Asking { .. })))
                .on_click({
                    let (dir, profile) = (dir.clone(), one.info.profile.clone());
                    cx.listener(move |this, _: &ClickEvent, _, cx| this.account_sign_out(product, &profile, &dir, cx))
                });
            named(if sure { button.danger() } else { button }, move || out_name)
        });
        let cancel = sure.then(|| {
            let cancel_name = format!("accounts-sign-out-cancel-{at}");
            named(
                card_kit::row_button(SharedString::from(cancel_name.clone()), tr!("Cancel"), Kind::Quiet, theme).on_click({
                    let dir = dir.clone();
                    cx.listener(move |this, _: &ClickEvent, _, cx| this.account_sign_out_cancel(&dir, cx))
                }),
                move || cancel_name,
            )
        });
        let place = place_words(one.place).map(|words| named(card_kit::tail_word(&theme, words), { let name = format!("accounts-place-{at}"); move || name }));
        let tail = div().flex().items_center().gap(px(controls::SM)).children(place).children((!sure).then_some(sign)).children(cancel).children(out);
        let mut row = card_kit::Row::new(card_kit::Lead::Nothing, one.info.profile.clone()).tail(tail).parts(format!("accounts-{at}"));
        // What `Sign out` has come to is what the account says while it stands there; the line of its status is back when the page is left and entered again.
        if let Some((words, failed)) = step.map(|step| sign_out::words(step, product.name(), &one.info.profile)) {
            row = row.note(words).note_ink(if failed { theme.danger } else { theme.text_dim }).note_name(format!("accounts-sign-out-said-{at}"));
        } else if let Some((words, mood)) = status_words(one.info.status, now) {
            row = row.note(words).note_lines(1).note_ink(if mood == Mood::Danger { theme.danger } else { theme.warn }).note_name(format!("accounts-status-{at}"));
        }
        let bars = self.account_bars(one.said.as_ref(), tells, &at);
        named(div().w_full().flex().flex_col().child(row.build(&theme)).children(bars), move || format!("accounts-row-{at}")).into_any_element()
    }

    /// The bars of the windows an account was told, the most used first: the window's short name, a thin bar and the figure as the plan's card says it, and how long ago it was told where that is a while.
    /// Nothing for an agent that tells no windows; a quiet line for an account of one that does and has told nothing yet.
    fn account_bars(&self, said: Option<&limits::Said>, tells: bool, at: &str) -> Option<AnyElement> {
        if !tells {
            return None;
        }
        let theme = self.theme;
        let words = |text: SharedString, name: String| named(div().flex_none().text_size(px(card_kit::NOTE)).line_height(px(card_kit::NOTE_LINE)).text_color(theme.text_faint).child(text), move || name);
        let Some(said) = said else {
            return Some(named(div().w_full().pb(px(controls::SM)).child(words(SharedString::from(tr!(NOTHING_READ)), format!("accounts-nothing-{at}"))), || format!("accounts-bars-{at}")).into_any_element());
        };
        let left = limits::showing_left();
        let mut line = div().w_full().pb(px(controls::SM)).flex().flex_wrap().items_center().gap_x(px(controls::MD)).gap_y(px(controls::XS));
        for (place, (label, part)) in limits_card::pressing(said, 3).into_iter().enumerate() {
            let window = div()
                .flex_none()
                .flex()
                .items_center()
                .gap(px(controls::SM))
                .child(words(SharedString::from(label), format!("accounts-window-{at}-{place}-label")))
                .child(named(limits_card::meter(part, Some(72.0), 4.0, Tone::Card, &theme), { let name = format!("accounts-window-{at}-{place}-meter"); move || name }))
                .child(words(SharedString::from(limits_card::block_words(part, left).0), format!("accounts-window-{at}-{place}-words")));
            line = line.child(window);
        }
        if let Some(old) = &said.old {
            line = line.child(words(SharedString::from(old.clone()), format!("accounts-old-{at}")));
        }
        Some(named(line, || format!("accounts-bars-{at}")).into_any_element())
    }
}
