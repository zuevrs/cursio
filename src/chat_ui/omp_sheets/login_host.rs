//! The Thread's side of the window of the providers that omp can sign in to (`/login`): it opens the window, asks omp for the providers, makes the rows from
//! what the log was told (`Event::LoginProviders`) and does what a pick asks. The rows are plain data made by `login`; the sheet (`view`) draws them.

use super::host::LOGIN;
use super::login::{self, Facts};
use super::picker::Props;
use super::resume::Scope;
use super::view::{Load, LoginOpen, Open, PickerSheet, SheetEvent};
use crate::chat;
use crate::chat_ui::ChatView;
use gpui_kit::{App, AppContext as _, Context, Window};
use std::time::Duration;

/// How long the window waits for omp's list before it says that omp has not answered: omp takes no other command while a sign-in waits for its browser,
/// so the list that is asked for then comes after it.
const LOGIN_WITHIN: Duration = Duration::from_secs(8);

impl ChatView {
    /// Opens the window of the providers, at once, and asks omp for them. A Thread on another computer is not signed in from here: the page would open on
    /// THIS computer, and a flow that calls back to the computer where omp runs could not be reached from it. `words` go into the search.
    pub(in crate::chat_ui) fn open_login_sheet(&mut self, words: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.picker_sheet.is_some() {
            self.close_picker_sheet(window, cx);
            return;
        }
        if !self.is_omp_thread(cx) {
            return;
        }
        if !self.local {
            self.quiet(tr!("Sign in on the computer where omp runs: use /login in omp's own screen there."), cx);
            return;
        }
        if !self.terminal.read(cx).chat().is_some_and(|log| log.ready) {
            self.quiet(tr!("omp is not ready yet. Open the sign-in again in a moment."), cx);
            return;
        }
        self.close_settings(window, cx);
        self.offering = None;
        let start = self.terminal.read(cx).chat().and_then(|log| log.login_providers.as_ref().map(|told| told.seq)).unwrap_or(0);
        let (theme, mono) = (self.theme, self.mono.clone());
        let words = words.to_string();
        let empty = login::props(&Facts::default());
        let sheet = cx.new(|cx| PickerSheet::new(theme, mono, LOGIN, empty, Load::Reading, Scope::Folder, &words, window, cx));
        let events = cx.subscribe_in(&sheet, window, |this, _, event: &SheetEvent, window, cx| this.picker_event(event, window, cx));
        let focus = sheet.read(cx).search_focus(cx);
        window.focus(&focus, cx);
        let mut open = Open::new(sheet, events, None);
        open.login = LoginOpen { start, seen: start, said: None };
        open.reading = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(LOGIN_WITHIN).await;
            this.update(cx, |this, cx| this.login_unheard(cx)).ok();
        }));
        self.picker_sheet = Some(open);
        self.tell_quietly(&chat::Input::ReadLoginProviders, cx);
        cx.notify();
    }

    /// What the log says of the providers, and what the window keeps, as the rows. None where the window is not open.
    fn login_props(&self, cx: &App) -> Option<Props> {
        let open = self.picker_sheet.as_ref().filter(|open| open.sheet.read(cx).name() == LOGIN)?;
        let told = self.terminal.read(cx).chat().and_then(|log| log.login_providers.as_ref()).filter(|told| told.seq > open.login.start);
        let providers = told.map(|told| told.providers.as_slice());
        Some(login::props(&Facts { providers, said: open.login.said.as_deref() }))
    }

    /// The log has been told the providers again: the rows are made from them, and the light stays on its row where the row is still there. A reading that
    /// gave nothing and said why is the sheet's failure, in the place of the list.
    pub(in crate::chat_ui) fn login_sheet_follows(&mut self, cx: &mut Context<Self>) {
        let Some(open) = self.picker_sheet.as_ref().filter(|open| open.sheet.read(cx).name() == LOGIN) else { return };
        let (start, seen) = (open.login.start, open.login.seen);
        let now = self.terminal.read(cx).chat().and_then(|log| log.login_providers.as_ref().map(|told| told.seq)).filter(|seq| *seq > start);
        let Some(seq) = now.filter(|seq| *seq != seen) else { return };
        let Some(props) = self.login_props(cx) else { return };
        let nothing = self
            .terminal
            .read(cx)
            .chat()
            .and_then(|log| log.login_providers.as_ref())
            .filter(|told| told.providers.is_empty())
            .and_then(|told| told.error.clone());
        let Some(open) = &mut self.picker_sheet else { return };
        open.login.seen = seq;
        let sheet = open.sheet.clone();
        match nothing {
            Some(why) => sheet.update(cx, |sheet, cx| sheet.fail(tr_f!("omp could not list its providers: {why}", why = why), cx)),
            None => sheet.update(cx, |sheet, cx| sheet.set_props(props, Scope::Folder, cx)),
        }
    }

    /// The wait for the list ended and omp had said nothing: the window says so, and a list that comes later takes its place.
    fn login_unheard(&mut self, cx: &mut Context<Self>) {
        let Some(open) = self.picker_sheet.as_ref().filter(|open| open.sheet.read(cx).name() == LOGIN) else { return };
        let (start, sheet) = (open.login.start, open.sheet.clone());
        let heard = self.terminal.read(cx).chat().and_then(|log| log.login_providers.as_ref()).is_some_and(|told| told.seq > start);
        if !heard {
            sheet.update(cx, |sheet, cx| sheet.fail(tr!(login::NO_ANSWER).to_string(), cx));
        }
    }

    /// A provider was picked: the window goes away and omp is told to sign in to it, and the Thread says so at once and goes on with what omp does next (the
    /// page, the code, the end). A provider that the list no longer has is said in the line under the head.
    pub(in crate::chat_ui) fn sign_in_to(&mut self, id: String, window: &mut Window, cx: &mut Context<Self>) {
        let start = self.picker_sheet.as_ref().map_or(0, |open| open.login.start);
        let providers: Vec<chat::LoginProvider> = self
            .terminal
            .read(cx)
            .chat()
            .and_then(|log| log.login_providers.as_ref())
            .filter(|told| told.seq > start)
            .map(|told| told.providers.clone())
            .unwrap_or_default();
        if !providers.iter().any(|provider| provider.id == id) {
            let Some(open) = &mut self.picker_sheet else { return };
            open.login.said = Some(tr!(login::GONE).to_string());
            let sheet = open.sheet.clone();
            if let Some(props) = self.login_props(cx) {
                sheet.update(cx, |sheet, cx| sheet.set_props(props, Scope::Folder, cx));
            }
            return;
        }
        let name = login::name_of(&providers, &id);
        self.close_picker_sheet(window, cx);
        self.tell(&chat::Input::SignIn { provider: id, name }, cx);
    }
}
