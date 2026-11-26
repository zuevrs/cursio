//! The Thread's side of the window of the accounts that omp can sign out of (`/logout`): it opens the window, asks omp for the accounts, makes the rows from what the
//! log was told (`Event::LogoutAccounts`) and does what a pick asks. The rows are plain data made by `logout`; the sheet (`view`) draws them. The state that the Thread
//! keeps for the open window is the one of the window of the providers (`LoginOpen`): the two are never open together.

use super::host::LOGOUT;
use super::logout::{self, Facts};
use super::picker::Props;
use super::resume::Scope;
use super::view::{Load, LoginOpen, Open, PickerSheet, SheetEvent};
use crate::chat;
use crate::chat_ui::ChatView;
use gpui_kit::{App, AppContext as _, Context, Window};
use std::time::Duration;

/// How long the window waits for omp's list before it says that omp has not answered: omp takes no other command while a sign-in waits for its browser, so the
/// list that is asked for then comes after it.
const LOGOUT_WITHIN: Duration = Duration::from_secs(8);

impl ChatView {
    /// Opens the window of the accounts, at once, and asks omp for them. A Thread on another computer is not signed out from here: the accounts are those of the
    /// computer where omp runs. `words` go into the search.
    pub(in crate::chat_ui) fn open_logout_sheet(&mut self, words: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.picker_sheet.is_some() {
            self.close_picker_sheet(window, cx);
            return;
        }
        if !self.is_omp_thread(cx) {
            return;
        }
        if !self.local {
            self.quiet(tr!("Sign out on the computer where omp runs: use /logout in omp's own screen there."), cx);
            return;
        }
        if !self.terminal.read(cx).chat().is_some_and(|log| log.ready) {
            self.quiet(tr!("omp is not ready yet. Open the sign-out again in a moment."), cx);
            return;
        }
        self.close_settings(window, cx);
        self.offering = None;
        let start = self.terminal.read(cx).chat().and_then(|log| log.logout_accounts.as_ref().map(|told| told.seq)).unwrap_or(0);
        let (theme, mono) = (self.theme, self.mono.clone());
        let words = words.to_string();
        let empty = logout::props(&Facts::default());
        let sheet = cx.new(|cx| PickerSheet::new(theme, mono, LOGOUT, empty, Load::Reading, Scope::Folder, &words, window, cx));
        let events = cx.subscribe_in(&sheet, window, |this, _, event: &SheetEvent, window, cx| this.picker_event(event, window, cx));
        let focus = sheet.read(cx).search_focus(cx);
        window.focus(&focus, cx);
        let mut open = Open::new(sheet, events, None);
        open.login = LoginOpen { start, seen: start, said: None };
        open.reading = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(LOGOUT_WITHIN).await;
            this.update(cx, |this, cx| this.logout_unheard(cx)).ok();
        }));
        self.picker_sheet = Some(open);
        self.tell_quietly(&chat::Input::ReadLogoutAccounts, cx);
        cx.notify();
    }

    /// What the log says of the accounts, and what the window keeps, as the rows. None where the window is not open.
    fn logout_props(&self, cx: &App) -> Option<Props> {
        let open = self.picker_sheet.as_ref().filter(|open| open.sheet.read(cx).name() == LOGOUT)?;
        let told = self.terminal.read(cx).chat().and_then(|log| log.logout_accounts.as_ref()).filter(|told| told.seq > open.login.start);
        let accounts = told.map(|told| told.accounts.as_slice());
        Some(logout::props(&Facts { accounts, said: open.login.said.as_deref() }))
    }

    /// The log has been told the accounts again: the rows are made from them. A reading that gave nothing and said why is the sheet's failure, in the place of the
    /// list.
    pub(in crate::chat_ui) fn logout_sheet_follows(&mut self, cx: &mut Context<Self>) {
        let Some(open) = self.picker_sheet.as_ref().filter(|open| open.sheet.read(cx).name() == LOGOUT) else { return };
        let (start, seen) = (open.login.start, open.login.seen);
        let now = self.terminal.read(cx).chat().and_then(|log| log.logout_accounts.as_ref().map(|told| told.seq)).filter(|seq| *seq > start);
        let Some(seq) = now.filter(|seq| *seq != seen) else { return };
        let Some(props) = self.logout_props(cx) else { return };
        let nothing = self
            .terminal
            .read(cx)
            .chat()
            .and_then(|log| log.logout_accounts.as_ref())
            .filter(|told| told.accounts.is_empty())
            .and_then(|told| told.error.clone());
        let Some(open) = &mut self.picker_sheet else { return };
        open.login.seen = seq;
        let sheet = open.sheet.clone();
        match nothing {
            Some(why) => sheet.update(cx, |sheet, cx| sheet.fail(tr_f!("omp could not list its accounts: {why}", why = why), cx)),
            None => sheet.update(cx, |sheet, cx| sheet.set_props(props, Scope::Folder, cx)),
        }
    }

    /// The wait for the list ended and omp had said nothing: the window says so, and a list that comes later takes its place.
    fn logout_unheard(&mut self, cx: &mut Context<Self>) {
        let Some(open) = self.picker_sheet.as_ref().filter(|open| open.sheet.read(cx).name() == LOGOUT) else { return };
        let (start, sheet) = (open.login.start, open.sheet.clone());
        let heard = self.terminal.read(cx).chat().and_then(|log| log.logout_accounts.as_ref()).is_some_and(|told| told.seq > start);
        if !heard {
            sheet.update(cx, |sheet, cx| sheet.fail(tr!(logout::NO_ANSWER).to_string(), cx));
        }
    }

    /// An account was picked: the window goes away and omp is told to forget it, and the Thread says how it went when omp has answered. An account that the list no
    /// longer has is said in the line under the head.
    pub(in crate::chat_ui) fn sign_out_of(&mut self, id: String, window: &mut Window, cx: &mut Context<Self>) {
        let start = self.picker_sheet.as_ref().map_or(0, |open| open.login.start);
        let account = self
            .terminal
            .read(cx)
            .chat()
            .and_then(|log| log.logout_accounts.as_ref())
            .filter(|told| told.seq > start)
            .and_then(|told| logout::find(&told.accounts, &id).cloned());
        let Some(account) = account else {
            let Some(open) = &mut self.picker_sheet else { return };
            open.login.said = Some(tr!(logout::GONE).to_string());
            let sheet = open.sheet.clone();
            if let Some(props) = self.logout_props(cx) {
                sheet.update(cx, |sheet, cx| sheet.set_props(props, Scope::Folder, cx));
            }
            return;
        };
        self.close_picker_sheet(window, cx);
        let name = logout::provider_of(&account);
        self.tell(&chat::Input::SignOut { provider: account.provider, credential: account.id, label: account.label, name }, cx);
    }
}
