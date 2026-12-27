//! The accounts of an agent, as the part of its card that says who it is signed in as (b2756, F19; the card is `agent_page`, the order of its parts `agent_card`): every account in the order the rotation tries
//! them, with a bar for each window it was told where there are two accounts or more, and `Sign in again`, `Sign out`, `Rename` and `Remove` on each. They stood on a page of their own, the Accounts page, and
//! under the head of each agent behind its fold; that page is gone (a door that opened it opens the page of the agents) and the card has them in one place.
//!
//! This file is a LOOK at what is there, plus the doors that the page has always had. The accounts, the switch that moves to the next one at a limit and the rotation itself are the engine's
//! (`catalogue_page::account_row`, `accounts::rotate_on_limit_with_error_in`); nothing is moved, picked or kept here. What an account's row adds is its place in the order: the one in use first,
//! then the one the rotation moves to, then the others as it would try them, those close to a limit after the ready ones and those that are out last (`accounts::standing`). Each has the bars of the
//! windows it was told (`limits_card::meter`, the very bar of the plan's card), when they were told if that was a while ago, and `Sign in again`, which opens the agent's own sign-in for that account in a new
//! tab as `Add account` does (`account_row::sign_in`: the same line behind the variable that names the folder, nothing read out of the folder, no token touched). `Sign out` is the same door the other way
//! (`sign_out`): the agent is asked over its own protocol where it says it can, and it is typed in a new tab where it signs out on its own screen.
//!
//! What was read is kept, and read again out of the way of the window when the card of an agent that has accounts is entered and every `EVERY` seconds while it is open: the files are small and local, a
//! limit moves slowly, and a read on the window's thread at each frame would hold the page behind Codex's sessions. An agent that tells no windows (Cursor Agent, OpenCode, omp) is listed with its status alone
//! and says so.

use super::*;
use super::catalogue_page::{account_order, account_row, card};
use crate::accounts::{self, standing::{Place, Standing}, tried::Skip};
use crate::controls::{card_kit, limits_card};
use crate::limits;
use crate::sessions::Product;
use gpui_kit::component::button::ButtonVariants as _;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use crate::agents::recovery::login::installation::Profile;
use std::time::Duration;

pub(super) mod access;
mod sign_out;
mod reminder;
mod recovery;
pub(super) use recovery::Recovery;
// A read that a test holds on its way back to the window, to see what the card does with a reply that comes late.
#[cfg(all(test, feature = "offscreen"))]
pub(in crate::settings_ui) mod held;

/// How often the page reads the accounts again while it is open.
const EVERY: Duration = Duration::from_secs(15);

/// How long the agent has to answer `logout`, after it has started.
const SIGN_OUT_WITHIN: Duration = Duration::from_secs(25);

/// The place of an account in the order, said at the right end of its row.
const IN_USE: &str = tr_const!("In use");
const NEXT: &str = tr_const!("Next in line");
const SIGN_IN_AGAIN: &str = tr_const!("Sign in again");
/// What the head says where the agent tells no windows.
pub(in crate::settings_ui) const NO_WINDOWS: &str = tr_const!("Does not tell its limits, so the accounts have no bars");
/// Under the bars of an account that the agent has told nothing of yet.
const NOTHING_READ: &str = tr_const!("No limits read for this account yet");
/// What an account's second line says of how it stands against its limits.
const CLOSE: &str = tr_const!("Close to its limit");
/// What the second line of an account says where the rotation passes it over because a ready account goes first: the same fact as `CLOSE`, and what it comes to.
const CLOSE_PASSED: &str = tr_const!("Close to its limit, so a ready account goes first");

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
    /// The read that is made at the second an account that is out comes back or a window resets, when that is before the next timed read.
    returning: Option<Task<()>>,
    /// A change that the read in flight may not show came after it started (the order of the accounts, the account in use, a window that reset), so it is not shown and another read follows it.
    again: bool,
    /// What the reads of a test's window wait for after they have read, while the test holds them (`accounts_hold_reads`).
    #[cfg(all(test, feature = "offscreen"))]
    held: Option<held::Wait>,
    sign_in: HashMap<PathBuf, (Product, reminder::Attempt)>,
    stale: std::collections::HashSet<PathBuf>,
    /// Folder identities from the snapshot that supplied the rows. No stat on each paint.
    identities: HashMap<PathBuf, Profile>,
    selected: HashMap<Product, Profile>,
    sign_outs: HashMap<PathBuf, sign_out::Step>,
}

impl Recovery {
    // The worker can finish before Dismiss but deliver its reply afterwards.
    pub(in crate::settings_ui) fn pending(&self, view: &SettingsView) -> bool {
        view.accounts_page.sign_in.get(&self.folder) == Some(&(self.product, self.attempt))
            && !view.accounts_page.stale.contains(&self.folder)
            && self.attempt.current(&self.folder, Profile::at(Some(&self.folder)))
    }
}

impl Seen {
    pub(super) fn uses_default_login(&self, product: Product) -> bool {
        self.selected.get(&product).copied().unwrap_or_default() == Profile::Default
    }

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

/// The second line of an account as the rotation takes its turn (`Standing::skip`): an account that is close to its limit and is passed over for a ready one says what that comes to; every other line is
/// `status_words`. The skip was worked out when the page was read, so a status that has moved on since (a limit that was lifted) is said as it stands now and nothing more.
pub(super) fn status_words_in_turn(status: accounts::QuotaStatus, skip: Option<Skip>, now: i64) -> Option<(String, Mood)> {
    match (status.effective(now), skip) {
        (accounts::QuotaStatus::Warning, Some(Skip::Close)) => Some((tr!(CLOSE_PASSED).to_string(), Mood::Warn)),
        _ => status_words(status, now),
    }
}

/// What the row of an account knows of the order the accounts stand in: whether it can be moved (two accounts or more), and why the rotation passes it over, if it does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct InOrder {
    pub(super) movable: bool,
    pub(super) skip: Option<Skip>,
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

fn selection(base: &Path, product: Product, project: Option<&Path>) -> Profile {
    let active = accounts::active_env_kept(base, product, project);
    Profile::at(active.as_ref().map(|(_, folder)| folder.as_path()))
}

impl SettingsView {
    /// Reads the accounts again, out of the way of the window, when no read is in flight; what came is shown when it differs from what was shown. A read that a change made after it began (`accounts_read_again`)
    /// is not shown: it may be of the accounts as they stood before the change (an account that was moved to and from again says it is in use while it is not), and the read that follows it is.
    pub(super) fn accounts_read(&mut self, cx: &mut Context<Self>) {
        if self.accounts_page.reading.is_some() {
            return;
        }
        let base = self.accounts_base();
        let project = self.front.as_ref().map(|front| front.root.clone());
        #[cfg(all(test, feature = "offscreen"))]
        let held = self.accounts_page.held.clone();
        self.accounts_page.reading = Some(cx.spawn(async move |this, cx| {
            let (read, pending, stale, identities, selections) = cx
                .background_executor()
                .spawn(async move {
                    let read = read_all(&base);
                    let mut identities = HashMap::new();
                    let mut selections = HashMap::new();
                    let mut pending = HashMap::new();
                    let mut stale = std::collections::HashSet::new();
                    for agent in &read {
                        let selected = selection(&base, agent.product, project.as_deref());
                        selections.insert(agent.product, selected);
                        for row in &agent.rows {
                            let folder = &row.info.dir;
                            identities.insert(folder.clone(), Profile::at(Some(folder)));
                            if let Some(attempt) = reminder::load(&base, accounts::product_slug(agent.product), folder) {
                                if !attempt.current(folder, selected) {
                                    stale.insert(folder.clone());
                                }
                                pending.insert(folder.clone(), (agent.product, attempt));
                            }
                        }
                    }
                    // A test that holds the reads has this one wait, with what it read, before the window hears of it.
                    #[cfg(all(test, feature = "offscreen"))]
                    if let Some(wait) = held {
                        let _ = wait.await;
                    }
                    (read, pending, stale, identities, selections)
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.accounts_page.reading = None;
                if std::mem::take(&mut this.accounts_page.again) {
                    this.accounts_read(cx);
                    return;
                }
                // A catalogue answer is local to the account that was
                // selected when the adapter was asked. Reopening Settings
                // may recover a default answer from the process cache.
                let mut changed_login = false;
                for &product in accounts::PRODUCTS {
                    // Removing the final row removes the product from read_all.
                    let prior = this.accounts_page.selected.get(&product).copied().unwrap_or_default();
                    let selected = selections.get(&product).copied().unwrap_or_default();
                    if prior != selected {
                        this.catalogue.selection_changed(product, selected);
                        changed_login = true;
                    }
                }
                this.accounts_page.selected = selections;
                if changed_login || this.accounts_page.read.as_ref() != Some(&read) || this.accounts_page.sign_in != pending
                    || this.accounts_page.stale != stale || this.accounts_page.identities != identities
                {
                    // A confirmation and the result of a previous logout
                    // belong to the folder that was displayed at the time.
                    let page = &mut this.accounts_page;
                    let old_ids = &page.identities;
                    let old_logins = &page.sign_in;
                    page.sign_outs.retain(|dir, step| {
                        matches!(step, sign_out::Step::Asking { .. })
                            || (old_ids.get(dir) == identities.get(dir) && identities.contains_key(dir)
                                && old_logins.get(dir) == pending.get(dir))
                    });
                    this.accounts_page.identities = identities;
                    this.accounts_page.stale = stale;
                    this.accounts_page.sign_in = pending;
                    this.accounts_page.read = Some(read);
                    cx.notify();
                }
                this.accounts_read_when_it_changes(cx);
            });
        }));
    }

    /// Reads again at the second that what the page says changes by the clock alone, when that is before the next timed read: an account that is out comes back, or a window that an account was told resets
    /// (`accounts::standing::soonest_change`). The account that the rotation moves to next is another from that second, and the page would say the old one for the rest of `EVERY`. A time further off is left to
    /// the timed reads, each of which looks again. A read that is in flight at that second began before it, and what it says is of the time before: it is let go of when it comes (`accounts_read_again`).
    fn accounts_read_when_it_changes(&mut self, cx: &mut Context<Self>) {
        let (now, _) = limits::clock();
        let back = self.accounts_page.read.iter().flatten().filter_map(|agent| accounts::standing::soonest_change(&agent.rows, now)).min();
        let wait = back.map(|secs| Duration::from_secs(secs as u64 + 1)).filter(|wait| *wait < EVERY);
        self.accounts_page.returning = wait.map(|wait| {
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(wait).await;
                let _ = this.update(cx, |this, cx| {
                    if this.accounts_card_open() {
                        this.accounts_read_again(cx);
                    }
                });
            })
        });
    }

    /// A test holds the reads of the accounts: each one reads the files and then waits before the window hears of it, until the hold is told to let them come or is dropped (`held`).
    #[cfg(all(test, feature = "offscreen"))]
    pub(in crate::settings_ui) fn accounts_hold_reads(&mut self) -> held::Held {
        let (hold, wait) = held::Held::new();
        self.accounts_page.held = Some(wait);
        hold
    }

    /// Reads the accounts again for a change that the page has just made (the order, the account in use, an account made, renamed or taken away, the rotation turned on or off) or that the clock has made (a
    /// window reset, `accounts_read_when_it_changes`): a read that is in flight began before it and may not show it, so it is let go of when it comes and one more follows it (`accounts_read`).
    pub(in crate::settings_ui) fn accounts_read_again(&mut self, cx: &mut Context<Self>) {
        if self.accounts_page.reading.is_some() {
            self.accounts_page.again = true;
        } else {
            self.accounts_read(cx);
        }
    }

    /// Whether the card that stands is of an agent that has accounts: the page of the agents with one of the five agents that keep accounts picked (`agent_card`).
    fn accounts_card_open(&self) -> bool {
        self.page == Page::Agents && self.catalogue.agent_page.picked_vendor().is_some_and(|vendor| accounts::PRODUCTS.iter().any(|product| product.spec().id == vendor))
    }

    /// Reads now and again every `EVERY` while the card of an agent that has accounts is the open one; the timer is let go of when the card is left.
    pub(in crate::settings_ui) fn sync_accounts_polling(&mut self, cx: &mut Context<Self>) {
        if !self.accounts_card_open() {
            self.accounts_page.polling = None;
            self.accounts_page.returning = None;
            // What `Sign out` said stands for as long as the person is on the card; a question that was asked is asked again, and a line that said what came of it gives way to the account's own status.
            self.accounts_page.sign_outs.retain(|_, step| matches!(step, sign_out::Step::Asking { .. }));
            return;
        }
        self.accounts_read_again(cx);
        if !self.accounts_page.is_polling() {
            self.accounts_page.polling = Some(cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor().timer(EVERY).await;
                    let keep_going = this.update(cx, |this, cx| {
                        if !this.accounts_card_open() {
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
    fn account_sign_in(
        &mut self, product: Product, dir: &Path, shown: Profile, expected: Option<reminder::Attempt>, cx: &mut Context<Self>,
    ) {
        if matches!(self.accounts_page.sign_outs.get(dir), Some(sign_out::Step::Asking { .. })) {
            return;
        }
        let current = self.catalogue.agent_page.picked_vendor();
        let profiles = self.account_names(product);
        if self.page != Page::Agents
            || !access::target(current, product.spec().id, dir, profiles.iter().map(|info| info.dir.as_path())) {
            self.accounts_read_again(cx);
            cx.notify();
            return;
        }
        if !shown.matches(Some(dir)) {
            self.accounts_page.stale.insert(dir.to_owned());
            self.accounts_read_again(cx);
            cx.notify();
            return;
        }
        let base = self.accounts_base();
        let selected = selection(&base, product, self.front.as_ref().map(|front| front.root.as_path()));
        let slug = accounts::product_slug(product);
        if reminder::load(&base, slug, dir) != expected {
            self.accounts_read_again(cx);
            cx.notify();
            return;
        }
        let Some((sign_in, attempt)) = account_row::sign_in(product, dir, self.catalogue.account_program(product)).and_then(|login| {
            let attempt = reminder::start(&base, slug, dir, login.runs, selected, expected)?;
            Some((login, attempt))
        }) else {
            self.accounts_read_again(cx);
            self.accounts_page.sign_outs.insert(dir.to_path_buf(), sign_out::Step::Said {
                words: tr!("Sign-in did not open. Check the folder and try again.").to_string(),
                failed: true,
            });
            cx.notify();
            return;
        };
        self.account_switch_cancel(cx);
        self.accounts_page.sign_outs.remove(dir);
        self.accounts_page.stale.remove(dir);
        self.catalogue.invalidate_login(product);
        self.accounts_page.sign_in.insert(dir.to_owned(), (product, attempt));
        self.accounts_read_again(cx);
        cx.notify();
        cx.emit(account_row::sign_in_event(sign_in));
    }

    /// `Sign out` on an account. Where the agent signs out on its own screen or with a line of its own program, one press types that in a new tab for the person to run, as `Sign in again` does.
    /// Where Cursio signs out itself, over the agent's own protocol, the first press asks (the line under the account says what the next one does, and `Cancel` takes it back) and the second signs
    /// out. A press while the agent is being asked does nothing.
    fn account_sign_out(&mut self, product: Product, profile: &str, dir: &std::path::Path, shown: Profile, cx: &mut Context<Self>) {
        if self.page != Page::Agents || self.catalogue.agent_page.picked_vendor() != Some(product.spec().id)
            || !self.account_names(product).iter().any(|info| info.profile == profile && info.dir == dir)
        {
            self.accounts_read_again(cx);
            cx.notify();
            return;
        }
        let current = self.accounts_page.identities.get(dir).copied().unwrap_or(shown);
        let expected = self.accounts_page.sign_in.get(dir).map(|(_, attempt)| *attempt);
        if !current.confirmed(shown, dir)
            || reminder::load(&self.accounts_base(), accounts::product_slug(product), dir) != expected
        {
            self.account_sign_out_cancel(dir, cx);
            self.accounts_read_again(cx);
            return;
        }
        let Some(plan) = sign_out::plan_for_program(crate::os_shell::typed_form(), product, dir, self.catalogue.account_program(product)) else { return };
        let asking = matches!(self.accounts_page.sign_outs.get(dir), Some(sign_out::Step::Asking { .. }));
        let sure = matches!(self.accounts_page.sign_outs.get(dir), Some(sign_out::Step::Sure));
        match plan {
            _ if asking => {}
            sign_out::Plan::Type(tab) => {
                self.catalogue.invalidate_login(product);
                self.accounts_page.sign_outs.insert(dir.to_path_buf(), sign_out::Step::Said { words: tab.then.clone(), failed: false });
                cx.emit(SettingsEvent::TypeInNewTab(tab.line));
                cx.notify();
            }
            sign_out::Plan::Ask { typed } if sure => self.account_sign_out_ask(product, profile.to_string(), dir.to_path_buf(), typed, shown, cx),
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
    /// typed in a new tab instead (and the line under the account gives only the next step), so that the press never ends with nothing to do.
    fn account_sign_out_ask(&mut self, product: Product, profile: String, dir: PathBuf, typed: sign_out::Tab, shown: Profile, cx: &mut Context<Self>) {
        use crate::acp::SignedOut;
        let (agent, Some(var)) = (product.name(), accounts::env_var(product)) else { return };
        let before = self.accounts_page.sign_in.get(&dir).copied();
        let launched = self.catalogue.launch_for(product);
        let (key, folder) = (dir.clone(), dir.clone());
        let task = cx.spawn(async move |this, cx| {
            let said = match launched {
                Ok((command, launch)) => {
                    let within = launch.within() + SIGN_OUT_WITHIN;
                    let Some(result) = cx.background_executor().spawn(async move {
                        shown.matches(Some(&folder)).then(|| crate::acp::sign_out_within(&command, &launch, (var, &folder), within))
                    }).await else {
                        let _ = this.update(cx, |this, cx| {
                            this.accounts_page.sign_outs.remove(&dir);
                            this.accounts_read_again(cx);
                            cx.notify();
                        });
                        return;
                    };
                    Ok(result)
                }
                Err(why) => Err(why),
            };
            let _ = this.update(cx, |this, cx| {
                if !shown.matches(Some(&dir)) || this.accounts_page.sign_in.get(&dir).copied() != before {
                    this.accounts_page.sign_outs.remove(&dir);
                    this.accounts_read_again(cx);
                    cx.notify();
                    return;
                }
                if matches!(&said, Ok(SignedOut::Done)) {
                    this.catalogue.invalidate_login(product);
                }
                let step = match said {
                    Ok(SignedOut::Done) => {
                        if let Some((of, attempt)) = before
                            && of == product && this.accounts_page.sign_in.get(&dir).copied() == before
                            && reminder::dismiss(&this.accounts_base(), accounts::product_slug(product), &dir, attempt)
                        {
                            access::finish(&mut this.accounts_page.sign_in, product, &dir);
                        }
                        this.accounts_read_again(cx);
                        sign_out::Step::Said { words: sign_out::signed_out(&profile), failed: false }
                    }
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

    /// What the card says of its accounts, for scripts and tests (`describe`): each account of the agent that is picked, in the order listed, with its place, how it stands and the windows it was told.
    pub(super) fn accounts_page_describe(&self) -> String {
        let Some(picked) = self.catalogue.agent_page.picked_vendor().filter(|_| self.page == Page::Agents) else {
            return String::new();
        };
        let mut out = String::new();
        let now = limits::now();
        for agent in self.accounts_page.read.iter().flatten().filter(|agent| agent.product.spec().id == picked) {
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
                // Why the rotation passes the account over, as the row says it (`agent_card::skip_shown`).
                let passed = match super::agent_card::skip_shown(one.skip, agent.rows.len(), agent.rotates) {
                    Some(Skip::Close) => " passed-over:close",
                    Some(Skip::Out { .. }) => " passed-over:out",
                    None => "",
                };
                out.push_str(&format!("  account: {} {}{place} {status}{windows}{sign_out}{passed}\n", agent.product.name(), one.info.profile));
                if let Some(step) = step {
                    out.push_str(&format!("  sign-out: {} {}: {}\n", agent.product.name(), one.info.profile, sign_out::words(step, agent.product.name(), &one.info.profile).0));
                }
            }
            // The accounts stand in the order a person put them in, not in the order of their names.
            if accounts::order::is_ordered_in(&self.accounts_base(), agent.product) {
                out.push_str(&format!("  accounts-order: {} put\n", agent.product.name()));
            }
        }
        out
    }

    /// One account of an agent as a row of its card: its name and its place, the buttons `Sign in again`, `Sign out`, `Rename` and `Remove`, how it stands under the name (what the last press on `Sign out` or
    /// `Remove` came to while it stands there, else its status against its limits), and the bars of the windows it was told where `bars` says the row has them (two accounts or more, `agent_card::bars_on_accounts`).
    /// The buttons wrap under the name where the card is narrow.
    #[allow(clippy::too_many_arguments)]
    pub(in crate::settings_ui) fn account_standing(
        &self,
        product: Product,
        info: &accounts::ProfileInfo,
        place: Place,
        said: Option<&limits::Said>,
        bars: bool,
        order: InOrder,
        now: i64,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = self.theme;
        let at = format!("{}-{}", accounts::product_slug(product), probe::slug(&info.profile, || "account".to_string()));
        let dir = info.dir.clone();
        let step = self.accounts_page.sign_outs.get(&dir);
        let busy = matches!(step, Some(sign_out::Step::Asking { .. }));
        let returning = self.accounts_page.sign_in.get(&info.dir).filter(|(of, _)| *of == product).map(|(_, attempt)| *attempt);
        let stale = self.accounts_page.stale.contains(&info.dir);
        let shown = self.accounts_page.identities.get(&dir).copied().unwrap_or_else(|| Profile::at(Some(&dir)));
        let sign_name = format!("accounts-sign-in-{at}");
        let sign = named(
            card_kit::row_button(SharedString::from(sign_name.clone()), tr!(SIGN_IN_AGAIN), Kind::Quiet, theme)
                .tab_stop(true)
                .key_context(controls::stop_context(SharedString::from(sign_name.clone())))
                .disabled(busy)
                .on_click({
                    let dir = dir.clone();
                    cx.listener(move |this, _: &ClickEvent, _, cx| this.account_sign_in(product, &dir, shown, returning, cx))
                }),
            move || sign_name,
        );
        // `Sign out` stands beside it where the agent's card knows a way to do it; where Cursio asked and waits for the second press, `Cancel` stands before it and `Sign in again` gives way: the
        // question is only whether to sign out.
        let plan = sign_out::plan_for_program(crate::os_shell::typed_form(), product, &dir, self.catalogue.account_program(product));
        let sure = matches!(step, Some(sign_out::Step::Sure));
        let out = plan.as_ref().map(|_| {
            let out_name = format!("accounts-sign-out-{at}");
            let button = card_kit::row_button(SharedString::from(out_name.clone()), sign_out::button_words(step), if sure { Kind::Secondary } else { Kind::Quiet }, theme)
                .tab_stop(true)
                .key_context(controls::stop_context(SharedString::from(out_name.clone())))
                .disabled(busy)
                .on_click({
                    let (dir, profile) = (dir.clone(), info.profile.clone());
                    cx.listener(move |this, _: &ClickEvent, _, cx| this.account_sign_out(product, &profile, &dir, shown, cx))
                });
            named(if sure { button.danger() } else { button }, move || out_name)
        });
        let cancel = sure.then(|| {
            let cancel_name = format!("accounts-sign-out-cancel-{at}");
            named(
                card_kit::row_button(SharedString::from(cancel_name.clone()), tr!("Cancel"), Kind::Quiet, theme)
                    .tab_stop(true)
                    .key_context(controls::stop_context(SharedString::from(cancel_name.clone())))
                    .on_click({
                        let dir = dir.clone();
                        cx.listener(move |this, _: &ClickEvent, _, cx| this.account_sign_out_cancel(&dir, cx))
                    }),
                move || cancel_name,
            )
        });
        let pick = (!info.active && !sure && !self.account_removing(product, &info.profile)).then(|| {
            let name = format!("accounts-use-{at}");
            let profile = info.profile.clone();
            named(
                card_kit::row_button(SharedString::from(name.clone()), tr!("Use account"), Kind::Secondary, theme)
                    .tab_stop(true)
                    .key_context(controls::stop_context(SharedString::from(name.clone())))
                    .disabled(busy)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        if this.page == Page::Agents && this.catalogue.agent_page.picked_vendor() == Some(product.spec().id)
                            && this.account_names(product).iter().any(|row| row.profile == profile && !row.active)
                        {
                            this.account_switch_ask(product, &profile, cx);
                        } else {
                            this.accounts_read_again(cx);
                            cx.notify();
                        }
                    })),
                move || name,
            )
        });
        let rename_name = format!("agent-account-rename-{at}");
        let rename = named(
            card_kit::row_button(SharedString::from(rename_name.clone()), tr!(account_row::RENAME), Kind::Quiet, theme)
                .tab_stop(true)
                .key_context(controls::stop_context(SharedString::from(rename_name.clone())))
                .disabled(busy || sure)
                .on_click({
                    let profile = info.profile.clone();
                    cx.listener(move |this, _: &ClickEvent, window, cx| this.account_start_rename(product, &profile, window, cx))
                }),
            move || rename_name,
        );
        // `Remove` asks once: where it was pressed, the line under the account says what the second press deletes.
        let removing = self.account_removing(product, &info.profile);
        let remove_name = format!("agent-account-remove-{at}");
        let remove = {
            let button = card_kit::row_button(SharedString::from(remove_name.clone()), if removing { tr!(account_row::SURE_REMOVE) } else { tr!(account_row::REMOVE) }, if removing { Kind::Secondary } else { Kind::Quiet }, theme)
                .tab_stop(true)
                .key_context(controls::stop_context(SharedString::from(remove_name.clone())))
                .disabled(busy || sure)
                .on_click({
                    let profile = info.profile.clone();
                    cx.listener(move |this, _: &ClickEvent, _, cx| this.account_remove(product, &profile, cx))
                });
            named(if removing { button.danger() } else { button }, move || remove_name)
        };
        // Where the rows can be moved the name says how, when it is rested on (`account_order::order_tip`).
        let label = div()
            .id(SharedString::from(format!("accounts-title-{at}")))
            .min_w_0()
            .truncate()
            .text_size(px(card_kit::TITLE))
            .line_height(px(card_kit::TITLE_LINE))
            .font_weight(crate::theme::medium())
            .text_color(theme.text)
            .child(SharedString::from(info.profile.clone()))
            .when(order.movable, |label| label.tooltip(account_order::order_tip(theme)));
        let title = named(label, { let name = format!("accounts-{at}-title"); move || name });
        let origin = access::origin(self.catalogue.agent_page.profile.as_ref(), product.spec().id, &info.profile);
        let computer = origin.then(|| named(card_kit::tail_word(&theme, tr!("This computer")), {
            let name = format!("accounts-computer-{at}");
            move || name
        }));
        let thread = origin.then(|| named(card_kit::tail_word(&theme, tr!("Thread")), {
            let name = format!("accounts-thread-{at}");
            move || name
        }));
        let place = place_words(place).map(|words| named(card_kit::tail_word(&theme, words), { let name = format!("accounts-place-{at}"); move || name }));
        // The buttons keep to the right edge where they stand beside the name and where they wrap under a name too long for the line (the auto margin takes the room that the name leaves).
        // Only the active account can also check its adapter. The Thread
        // that reported the refusal still needs an explicit reconnect.
        let retry = returning.filter(|_| !stale).map(|attempt| {
            let name = format!("accounts-refresh-{at}");
            let folder = info.dir.clone();
            named(
                card_kit::row_button(SharedString::from(name.clone()), tr!("Refresh"), Kind::Quiet, theme)
                    .tab_stop(true)
                    .key_context(controls::stop_context(SharedString::from(name.clone())))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        if this.page != Page::Agents || this.catalogue.agent_page.picked_vendor() != Some(product.spec().id)
                            || this.accounts_page.sign_in.get(&folder) != Some(&(product, attempt)) {
                            this.accounts_read_again(cx);
                            return;
                        }
                        let base = this.accounts_base();
                        let project = this.front.as_ref().map(|front| front.root.as_path());
                        let active = accounts::active_env_kept(&base, product, project);
                        let selected = Profile::at(active.as_ref().map(|(_, dir)| dir.as_path()));
                        if stale || !attempt.current(&folder, selected)
                            || reminder::load(&base, accounts::product_slug(product), &folder) != Some(attempt)
                        {
                            this.accounts_page.stale.insert(folder.clone());
                            this.accounts_read_again(cx);
                            cx.notify();
                            return;
                        }
                        let profiles = this.account_names(product);
                        let entries = this.catalogue_entries().iter().filter_map(|entry| {
                            // A custom entry can share the built-in agent's name.
                            if entry.own {
                                return None;
                            }
                            let of = account_row::product_of(entry)?;
                            Some((of.spec().id, entry.id.as_str()))
                        });
                        let id = access::refresh_id(
                            this.catalogue.agent_page.picked_vendor(), product.spec().id, &folder,
                            profiles.iter().map(|info| info.dir.as_path()), entries,
                        ).map(str::to_owned);
                        if let Some(id) = id
                            && !this.catalogue_busy(&id)
                            && active.is_some_and(|(_, dir)| dir == folder)
                        {
                            this.catalogue_check_account(&id, Recovery { product, folder: folder.clone(), attempt }, cx);
                        }
                        this.accounts_read_again(cx);
                        cx.notify();
                    })),
                move || name,
            )
        });
        let dismiss = returning.map(|attempt| {
            let name = format!("accounts-dismiss-{at}");
            let folder = info.dir.clone();
            named(
                card_kit::row_button(SharedString::from(name.clone()), tr!("Dismiss"), Kind::Quiet, theme)
                    .tab_stop(true)
                    .key_context(controls::stop_context(SharedString::from(name.clone())))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        if this.page == Page::Agents && this.catalogue.agent_page.picked_vendor() == Some(product.spec().id)
                            && this.accounts_page.sign_in.get(&folder) == Some(&(product, attempt))
                        {
                            if reminder::dismiss(&this.accounts_base(), accounts::product_slug(product), &folder, attempt) {
                                access::finish(&mut this.accounts_page.sign_in, product, &folder);
                            }
                            this.accounts_read_again(cx);
                            cx.notify();
                        }
                    })),
                move || name,
            )
        });
        let buttons = div()
            .min_w_0()
            .max_w_full()
            .flex()
            .flex_wrap()
            .items_center()
            .ml_auto()
            .gap_x(px(controls::XS))
            .gap_y(px(controls::XS))
            .children(dismiss)
            .children(retry)
            .children(pick)
            .children((!sure).then_some(sign))
            .children(cancel)
            .children(out)
            .child(rename)
            .child(remove);
        let line = named(
            div()
                .w_full()
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap_x(px(controls::MD))
                .gap_y(px(controls::XS))
                .child(div().min_w_0().flex().items_center().gap(px(controls::SM)).child(title).children(thread).children(computer).children(place))
                .child(buttons),
            { let name = format!("agent-account-row-{at}"); move || name },
        );
        // What `Sign out` has come to is what the account says while it stands there; the line of its status is back when the card is left and entered again.
        let note = |words: String, ink: Hsla, name: String| {
            named(div().w_full().min_w_0().text_size(px(card_kit::NOTE)).line_height(px(card_kit::NOTE_LINE)).text_color(ink).child(SharedString::from(words)), move || name)
        };
        let said_line = if let Some((words, failed)) = step.map(|step| sign_out::words(step, product.name(), &info.profile)) {
            Some(note(words, if failed { theme.danger } else { theme.text_dim }, format!("accounts-sign-out-said-{at}")))
        } else if let Some(attempt) = returning {
            let target = tr_f!("{agent} · {account} · This computer", agent = product.name(), account = &info.profile);
            if stale {
                let why = tr!("The sign-in may have timed out or the account changed. Check the account and choose Sign in again.");
                Some(note(format!("{target} — {why}"), theme.warn, format!("accounts-stale-{at}")))
            } else {
                let instruction = if attempt.runs { tr!("Complete sign-in in the new tab.") } else { tr!("In the new tab press Return, then type /login.") };
                let after = tr!("Refresh checks this account only if it’s active for this project. If sign-in failed, choose Sign in again. Then choose Reconnect now in the original Thread.");
                Some(note(format!("{target} — {instruction} {after}"), theme.text_dim, format!("accounts-return-{at}")))
            }
        } else {
            None
        };
        let quota = if busy || sure {
            None
        } else {
            status_words_in_turn(info.status, order.skip, now).map(|(words, mood)| note(words, if mood == Mood::Danger { theme.danger } else { theme.warn }, format!("accounts-status-{at}")))
        };
        let sure_line = removing.then(|| self.card_line(format!("agent-account-sure-{at}"), account_row::sure_words(&info.profile, product.name(), &info.dir), theme.text_dim, card::Fit::Wraps));
        let bars = bars.then(|| self.account_bars(said, limits::tells_plan_usage(product.name()), &at)).flatten();
        named(
            div().w_full().flex().flex_col().gap(px(2.0)).py(px(controls::SM)).child(line).children(said_line).children(quota).children(sure_line).children(bars),
            move || format!("accounts-row-{at}"),
        )
        .into_any_element()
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
        // The windows that press most first, all of them (a plan has three at the most): the one rule that the figure of the quiet lines is chosen by (`Said::ranked`).
        for (place, share) in said.ranked().into_iter().enumerate() {
            let (label, part) = (limits_card::short(share.period), share.part);
            let window = div()
                .flex_none()
                .flex()
                .items_center()
                .gap(px(controls::SM))
                .child(words(SharedString::from(label), format!("accounts-window-{at}-{place}-label")))
                .child(named(limits_card::meter(part, Some(72.0), 4.0, Tone::Card, &theme), { let name = format!("accounts-window-{at}-{place}-meter"); move || name }))
                .child(words(SharedString::from(limits_card::block_words(part, left)), format!("accounts-window-{at}-{place}-words")));
            line = line.child(window);
        }
        // How long ago it was told, in the words the plan's card has for it (`Updated 2h ago`), and in the language of the window.
        if let Some(updated) = limits_card::updated_line(said) {
            line = line.child(words(SharedString::from(updated), format!("accounts-old-{at}")));
        }
        Some(named(line, || format!("accounts-bars-{at}")).into_any_element())
    }
}
