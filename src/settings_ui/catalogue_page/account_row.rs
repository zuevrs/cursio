//! The accounts of an agent on the Agents page (`build32_add_account_row`, the owner's way A of 2026-10-24): `Add account`, which asks for a
//! name in a line of its own, makes the profile (`accounts::add_in_a_click`: an empty folder under Cursio's own store, no copy of any
//! login) and opens the agent's own sign-in in a new tab with the variable that points the agent at that folder; and, where an agent has two
//! accounts or more, the switch that moves to the next one at a limit (`accounts::set_auto_rotate_in_a_click`, which the engine already
//! obeys). The new account is not the one in use: only `Switch account` or a rotation changes that. Nothing here reads a profile's folder,
//! a token or a credentials file; the tab is the person's own terminal and it runs nothing but the agent's sign-in line.
//!
//! Each account of an agent is a line of its own with `Rename` and `Remove` (`accounts::rename_in_a_click`, `accounts::remove_in_a_click`). `Rename` opens the form
//! of the new name with the name that the account has, and says that a login which the agent keeps outside the folder may have to be made again. `Remove` asks once: the first
//! press says what it deletes (the folder of the account and what the agent kept in it, nothing outside it) and the second does it.

use super::*;
use crate::{accounts, firstrun};
use crate::sessions::Product;

/// What the row says under itself, and in which colour it says it.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Said {
    /// A name that was refused, or an account that could not be made: red, under the field.
    Refused(String),
    /// An account that was made: a quiet line.
    Made(String),
    /// A choice of the rotation that could not be saved: red, under the switch.
    Rotation(String),
    /// A press of the account chip that had nowhere to go (no account, or the one): a quiet line that says so and what makes another.
    Nothing(String),
}

/// The form and what the accounts part of the panels has said last, for one agent at a time.
pub(super) struct Accounts {
    /// The agent whose form is open.
    pub(super) open: Option<Product>,
    /// The account whose name the open form changes; none where the form makes a new account.
    pub(super) renaming: Option<String>,
    /// The account whose `Remove` was pressed once, and waits for the second press.
    pub(super) removing: Option<(Product, String)>,
    /// What was said last, and of which agent.
    pub(super) said: Option<(Product, Said)>,
    /// The project that the row of an agent's account for a project is about, once another was chosen in it (`account_project.rs`).
    pub(super) project: Option<(Product, std::path::PathBuf)>,
    pub(super) name: Entity<Field>,
    /// Where the profiles are (`accounts::accounts_dir()`; a test says its own).
    pub(super) base: std::path::PathBuf,
}

/// The agent of an entry when it has accounts: the six that `accounts::PRODUCTS` names (Claude Code, Codex, Cursor Agent, OpenCode, omp, pi).
/// `add_in` would also take Gemini CLI, which has a variable too, but the store, its usage text and the rotation list six, and so does the page.
pub(in crate::settings_ui) fn product_of(entry: &Entry) -> Option<Product> {
    let product = accounts::product_named(&entry.id).or_else(|| accounts::product_named(&entry.name))?;
    (accounts::PRODUCTS.contains(&product) && accounts::env_var(product).is_some()).then_some(product)
}

/// Why a name cannot be an account, in a line, or nothing when it can. `taken` are the accounts the agent has: a folder of the same name
/// in any case is the same folder on a Mac, so the comparison does not mind the case.
pub(in crate::settings_ui) fn refusal(name: &str, taken: &[String]) -> Option<String> {
    let name = name.trim();
    if name.is_empty() {
        return Some(tr!("Give the account a name, like work").to_string());
    }
    if accounts::valid_profile_name(name).is_err() {
        return Some(tr!("A name can have letters, digits, - _ and . only, with no space").to_string());
    }
    taken.iter().any(|one| one.eq_ignore_ascii_case(name)).then(|| tr_f!("There is already an account called {name}", name = name))
}

/// What is typed in the new tab, and what the person does there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::settings_ui) struct SignIn {
    /// The agent's sign-in line, behind the variable that names the folder, in the words of the shell of the new tab (`os_shell::Typed::with_variable`): where
    /// the tab's shell is a POSIX one, `env VARIABLE=folder`, which sets the variable for that one program and for nothing else; PowerShell and `cmd` have no
    /// `env`, so on Windows the variable is set first, `$env:VARIABLE='folder'; ` or `set "VARIABLE=folder" && `, in that tab's shell only.
    pub(in crate::settings_ui) line: String,
    /// Whether the line is run. An agent that has no command for signing in (omp asks on its screen, `/login`) is only typed, so that the
    /// person starts it.
    pub(in crate::settings_ui) runs: bool,
    /// What the person does in the tab.
    pub(in crate::settings_ui) then: &'static str,
}

/// The sign-in of `product` into the folder `dir` (`firstrun::sign_in_line` is the line the first screen uses). None where the agent has no
/// variable for its folder, which is where it has no accounts.
pub(in crate::settings_ui) fn sign_in(product: Product, dir: &std::path::Path) -> Option<SignIn> {
    sign_in_for(crate::os_shell::typed_form(), product, dir)
}

/// `sign_in` in the words of the shell that the new tab starts (`os_shell::typed_form`), which a test names: a Windows tab is PowerShell or `cmd`, and
/// neither has `env`. A folder that has no spelling in that shell (a control character in it) gives no line, as a variable that is not there does.
pub(in crate::settings_ui) fn sign_in_for(form: &dyn crate::os_shell::Typed, product: Product, dir: &std::path::Path) -> Option<SignIn> {
    let var = accounts::env_var(product)?;
    let agent = welcome::Agent::from(product.spec().id);
    let command = firstrun::sign_in_line(agent);
    let runs = command != agent.word();
    let line = form.with_variable(var, &dir.display().to_string(), &command)?;
    let then = if runs { tr!("Sign in as the other account in the new tab.") } else { tr!("In the new tab press Return, then type /login.") };
    Some(SignIn { line, runs, then })
}

/// What the window is asked for a sign-in: the line is run in a new tab where the agent has a command for it, and only typed there where it has none (omp asks on its screen).
/// `Add account` and `Sign in again` on the Accounts page both say it so.
pub(in crate::settings_ui) fn sign_in_event(sign_in: SignIn) -> SettingsEvent {
    if sign_in.runs { SettingsEvent::StartChat(sign_in.line) } else { SettingsEvent::TypeInNewTab(sign_in.line) }
}

/// The line that says an account was made: that it is not the one in use, and what to do in the tab.
pub(in crate::settings_ui) fn made_words(profile: &str, sign_in: &SignIn) -> String {
    tr_f!("Account {profile} is made and not switched to. {}", sign_in.then, profile = profile)
}

/// Whether there is a switch for the rotation: with one account there is nothing to move to.
pub(in crate::settings_ui) fn has_switch(accounts: usize) -> bool {
    accounts >= 2
}

/// A line of what a failed save of the rotation says, begun with a capital as a line of the page is.
pub(in crate::settings_ui) fn rotation_words(why: &str) -> String {
    let said = accounts::could_not_save(why);
    let mut chars = said.chars();
    chars.next().map_or(said.clone(), |first| first.to_uppercase().collect::<String>() + chars.as_str())
}

thread_local! {
    /// The line of the account that was made last. Making one opens a tab, which puts the settings away; the page is made again when they
    /// are next opened, and says it once there, where the person comes back to.
    static MADE: std::cell::RefCell<Option<(Product, String)>> = const { std::cell::RefCell::new(None) };
}

impl Accounts {
    pub(super) fn new(theme: Theme, window: &mut Window, cx: &mut Context<SettingsView>) -> Accounts {
        let said = MADE.with(|made| made.borrow_mut().take()).map(|(product, text)| (product, Said::Made(text)));
        Accounts { open: None, renaming: None, removing: None, said, project: None, name: field(tr!("A name, like work"), theme, window, cx), base: accounts::accounts_dir() }
    }
}

impl SettingsView {
    /// A test's store of accounts: these profiles are what the page reads and writes, and nothing of this computer's.
    #[cfg(all(test, feature = "offscreen"))]
    pub(in crate::settings_ui) fn accounts_stand_in(&mut self, base: std::path::PathBuf) {
        self.catalogue.accounts.base = base;
    }

    /// Where the accounts are: `accounts::accounts_dir()`, or the store of a test. The Accounts page reads from the same place as the rows of the Agents page do.
    pub(in crate::settings_ui) fn accounts_base(&self) -> std::path::PathBuf {
        self.catalogue.accounts.base.clone()
    }

    /// The accounts of `product`, as the store has them.
    pub(super) fn account_names(&self, product: Product) -> Vec<accounts::ProfileInfo> {
        accounts::list_in(&self.catalogue.accounts.base, Some(product), crate::limits::now())
    }

    /// What goes under the buttons of a panel: the form of a new account when it is open for this agent, what was said of it, and the switch
    /// of the rotation.
    pub(super) fn agent_accounts(&self, entry: &Entry, state: &State, window: &Window, cx: &mut Context<Self>) -> Option<Div> {
        let product = product_of(entry).filter(|_| *state != State::NotFound)?;
        let (theme, slug) = (self.theme, accounts::product_slug(product));
        let page = &self.catalogue.accounts;
        let said = page.said.as_ref().filter(|(of, _)| *of == product).map(|(_, said)| said.clone());
        let form = (page.open == Some(product)).then(|| {
            let name = self.text_box("agent-account-name", &page.name, matches!(said, Some(Said::Refused(_))), window, cx).flex_1().min_w(px(140.0));
            let save_label = if page.renaming.is_some() { tr!(RENAME) } else { tr!("Add") };
            let save = named(
                widgets::button("agent-account-save", save_label, Kind::Primary, theme)
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.account_submit(window, cx))),
                || "agent-account-save".to_string(),
            );
            let cancel = named(
                widgets::button("agent-account-cancel", tr!("Cancel"), Kind::Quiet, theme).on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.account_open_form(product, false, window, cx))),
                || "agent-account-cancel".to_string(),
            );
            div().flex().flex_wrap().items_center().gap_x(px(controls::SM)).gap_y(px(controls::SM)).child(name).child(div().flex_none().flex().items_center().gap(px(controls::SM)).child(save).child(cancel))
        });
        let line = |text: String, color: Hsla| {
            let probe = format!("agent-account-said-{slug}");
            named(div().text_size(px(12.0)).line_height(px(17.0)).text_color(color).child(SharedString::from(text)), move || probe).into_any_element()
        };
        let said_line = match &said {
            Some(Said::Refused(text)) => Some(line(text.clone(), theme.danger)),
            Some(Said::Made(text) | Said::Nothing(text)) => Some(line(text.clone(), theme.text_dim)),
            _ => None,
        };
        let switch = has_switch(self.account_names(product).len()).then(|| {
            let (on, name) = (accounts::auto_rotate_in(&page.base, product), format!("agent-account-auto-{slug}"));
            let switched = self.switched(
                SharedString::from(name.clone()).into(),
                name.clone(),
                on,
                move |this: &mut Self, now: bool, cx: &mut Context<Self>| this.account_rotate(product, now, cx),
                cx,
            );
            let flip = switched.flip.clone();
            let label = div()
                .id(SharedString::from(format!("{name}-label")))
                .flex_1()
                .min_w_0()
                .cursor_pointer()
                .text_size(px(12.5))
                .text_color(theme.text)
                .on_click(move |event: &ClickEvent, window, cx| flip(event, window, cx))
                .child(tr!(ROTATE));
            let failed = match &said {
                Some(Said::Rotation(text)) => Some(line(text.clone(), theme.danger)),
                _ => None,
            };
            let words = named(div().text_size(px(12.0)).line_height(px(17.0)).text_color(theme.text_dim).child(SharedString::from(tr!(ROTATE_WORDS))), move || format!("agent-account-auto-words-{slug}"));
            div().flex().flex_col().gap(px(2.0)).child(div().flex().items_center().gap(px(controls::SM)).child(switched).child(label)).child(words).children(failed)
        });
        // The last of the block: what gives a project an account of its own (`account_project.rs`).
        let project = self.project_account_row(product, cx);
        let list = self.account_list(product, cx);
        if list.is_empty() && form.is_none() && said_line.is_none() && switch.is_none() && project.is_none() {
            return None;
        }
        Some(div().flex_none().flex().flex_col().gap(px(controls::SM)).children(list).children(form).children(said_line).children(switch).children(project))
    }

    /// The form of a new account is opened for `product` with the keyboard in it, or put away with its field emptied.
    pub(in crate::settings_ui) fn account_open_form(&mut self, product: Product, open: bool, window: &mut Window, cx: &mut Context<Self>) {
        let page = &mut self.catalogue.accounts;
        page.said = None;
        page.renaming = None;
        page.removing = None;
        page.open = open.then_some(product);
        page.name.update(cx, |field, cx| field.clear(window, cx));
        if open {
            let focus = page.name.read(cx).focus.clone();
            window.focus(&focus, cx);
            // The form stands in the fold of the page of the agent (More): a press on `Add account` in the head opens it, so that the form is where the keyboard is.
            self.expanded_advanced.insert(ADVANCED_AGENT);
        } else {
            window.focus(&self.focus, cx);
        }
        cx.notify();
    }

    /// Add: the name is checked, the account is made, and the agent's sign-in is opened in a new tab for it. The account is not made the one
    /// in use. A name that is refused, or an account that could not be made, is said under the field and nothing is opened.
    pub(super) fn account_submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(product) = self.catalogue.accounts.open else { return };
        let name = self.catalogue.accounts.name.read(cx).text().trim().to_string();
        if let Some(from) = self.catalogue.accounts.renaming.clone() {
            self.account_rename_submit(product, &from, &name, window, cx);
            return;
        }
        let taken: Vec<String> = self.account_names(product).into_iter().map(|info| info.profile).collect();
        if let Some(why) = refusal(&name, &taken) {
            self.catalogue.accounts.said = Some((product, Said::Refused(why)));
            cx.notify();
            return;
        }
        let made = accounts::add_in_a_click(&self.catalogue.accounts.base, product, &name, crate::limits::now());
        let info = match made {
            Ok(info) => info,
            Err(why) => {
                self.catalogue.accounts.said = Some((product, Said::Refused(tr_f!("The account was not made: {why}", why = why))));
                cx.notify();
                return;
            }
        };
        let Some(sign_in) = sign_in(product, &info.dir) else { return };
        self.account_open_form(product, false, window, cx);
        let made = made_words(&info.profile, &sign_in);
        MADE.with(|last| *last.borrow_mut() = Some((product, made.clone())));
        self.catalogue.accounts.said = Some((product, Said::Made(made)));
        cx.emit(sign_in_event(sign_in));
    }

    /// One line for each account of the agent: its name, `in use` where it is the one, and `Rename` and `Remove`. `Remove` asks once: where it was pressed, the line under the
    /// account says what the second press deletes.
    fn account_list(&self, product: Product, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let (theme, slug) = (self.theme, accounts::product_slug(product));
        let page = &self.catalogue.accounts;
        let mut rows: Vec<AnyElement> = Vec::new();
        for info in self.account_names(product) {
            let at = format!("{slug}-{}", probe::slug(&info.profile, || "account".to_string()));
            let sure = page.removing.as_ref().is_some_and(|(of, name)| *of == product && *name == info.profile);
            let label = div()
                .flex_none()
                .min_w(px(120.0))
                .flex()
                .items_center()
                .gap(px(controls::SM))
                .child(div().text_size(px(12.5)).text_color(theme.text).child(SharedString::from(info.profile.clone())))
                .when(info.active, |row| row.child(div().text_size(px(12.0)).text_color(theme.text_dim).child(tr!(IN_USE))));
            let rename = self.catalogue_button("agent-account-rename", &at, tr!(RENAME), Kind::Quiet, cx, {
                let profile = info.profile.clone();
                move |this, _, window, cx| this.account_start_rename(product, &profile, window, cx)
            });
            let remove_name = format!("agent-account-remove-{at}");
            let remove = named(
                controls::destructive_button(SharedString::from(remove_name.clone()), if sure { tr!(SURE_REMOVE) } else { tr!(REMOVE) }, sure, theme).on_click(cx.listener({
                    let profile = info.profile.clone();
                    move |this, _: &ClickEvent, _, cx| this.account_remove(product, &profile, cx)
                })),
                move || remove_name,
            )
            .into_any_element();
            let row = div().flex().flex_wrap().items_center().gap_x(px(controls::MD)).gap_y(px(controls::SM)).child(label).child(rename).child(remove);
            let row_name = format!("agent-account-row-{at}");
            rows.push(named(row, move || row_name).into_any_element());
            if sure {
                rows.push(self.card_line(format!("agent-account-sure-{at}"), sure_words(&info.profile, product.name(), &info.dir), theme.text_dim, card::Fit::Wraps));
            }
        }
        rows
    }

    /// `Rename` was pressed on an account: the form of a name opens with the name it has, and says what a rename does to the folder.
    pub(super) fn account_start_rename(&mut self, product: Product, profile: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.account_open_form(product, true, window, cx);
        let page = &mut self.catalogue.accounts;
        page.renaming = Some(profile.to_string());
        page.said = Some((product, Said::Nothing(tr!(RENAME_NOTE).to_string())));
        page.name.update(cx, |field, cx| field.type_text(profile, window, cx));
        cx.notify();
    }

    /// The form's button while an account is being renamed: the name is checked as a new account's is (the account's own name is not taken, so that its letters can change
    /// alone), the account is renamed, and a name that is refused, or a rename that could not be made, is said under the field. The name it has already is no change.
    fn account_rename_submit(&mut self, product: Product, from: &str, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        if name == from {
            self.account_open_form(product, false, window, cx);
            return;
        }
        let taken: Vec<String> = self.account_names(product).into_iter().map(|info| info.profile).filter(|one| one != from).collect();
        if let Some(why) = refusal(name, &taken) {
            self.catalogue.accounts.said = Some((product, Said::Refused(why)));
            cx.notify();
            return;
        }
        match accounts::rename_in_a_click(&self.catalogue.accounts.base, product, from, name, crate::limits::now()) {
            Ok(info) => {
                self.account_open_form(product, false, window, cx);
                self.catalogue.accounts.said = Some((product, Said::Made(renamed_words(from, &info.profile))));
            }
            Err(why) => self.catalogue.accounts.said = Some((product, Said::Refused(tr_f!("The account was not renamed: {why}", why = why)))),
        }
        cx.notify();
    }

    /// `Remove`: the first press asks (the line under the account says what goes), and the second deletes the account's folder and takes it out of the store. Another press
    /// anywhere in the accounts, a form opened or closed, takes the question back.
    pub(super) fn account_remove(&mut self, product: Product, profile: &str, cx: &mut Context<Self>) {
        let asked = (product, profile.to_string());
        if self.catalogue.accounts.removing.as_ref() != Some(&asked) {
            self.catalogue.accounts.removing = Some(asked);
            self.catalogue.accounts.said = None;
            cx.notify();
            return;
        }
        self.catalogue.accounts.removing = None;
        let was_in_use = self.account_names(product).iter().any(|info| info.profile == profile && info.active);
        self.catalogue.accounts.said = Some((
            product,
            match accounts::remove_in_a_click(&self.catalogue.accounts.base, product, profile) {
                Ok(()) => Said::Made(removed_words(profile, product.name(), was_in_use)),
                Err(why) => Said::Refused(tr_f!("The account was not removed: {why}", why = why)),
            },
        ));
        cx.notify();
    }

    /// The switch: what the agent does at a limit is written for that agent, and a write that fails is said under the switch.
    fn account_rotate(&mut self, product: Product, on: bool, cx: &mut Context<Self>) {
        let wrote = accounts::set_auto_rotate_in_a_click(&self.catalogue.accounts.base, Some(product), on);
        self.catalogue.accounts.said = wrote.err().map(|why| (product, Said::Rotation(rotation_words(&why))));
        cx.notify();
    }

    /// Whether the keyboard is in the field of the form of a new account.
    pub(super) fn account_has_keyboard(&self, window: &Window, cx: &App) -> bool {
        self.catalogue.accounts.open.is_some() && self.catalogue.accounts.name.read(cx).focus.is_focused(window)
    }

    /// Escape in the field: it is emptied, and with nothing in it the form is put away.
    pub(in crate::settings_ui) fn account_escape(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(product) = self.catalogue.accounts.open else { return false };
        if self.catalogue.accounts.name.read(cx).text().is_empty() {
            self.account_open_form(product, false, window, cx);
        } else {
            self.catalogue.accounts.said = None;
            self.catalogue.accounts.name.update(cx, |field, cx| field.clear(window, cx));
        }
        true
    }

    /// What the accounts say, for the scripts and for the tests: the form, what was said, and the switch of each agent that has one.
    pub(super) fn accounts_describe(&self, cx: &App) -> String {
        let page = &self.catalogue.accounts;
        let mut out = String::new();
        if let Some(product) = page.open {
            out.push_str(&format!("  accounts form: {} name {:?}\n", accounts::product_slug(product), page.name.read(cx).text()));
        }
        match &page.said {
            Some((product, Said::Refused(text))) => out.push_str(&format!("  accounts {} refused: {text}\n", accounts::product_slug(*product))),
            Some((product, Said::Made(text))) => out.push_str(&format!("  accounts {} made: {text}\n", accounts::product_slug(*product))),
            Some((product, Said::Rotation(text))) => out.push_str(&format!("  accounts {} rotation: {text}\n", accounts::product_slug(*product))),
            Some((product, Said::Nothing(text))) => out.push_str(&format!("  accounts {} nothing: {text}\n", accounts::product_slug(*product))),
            None => {}
        }
        for entry in self.catalogue_shown() {
            let Some(product) = product_of(entry).filter(|_| self.catalogue_state(&entry.id) != State::NotFound) else { continue };
            let profiles = self.account_names(product);
            for info in &profiles {
                let asked = page.removing.as_ref().is_some_and(|(of, name)| *of == product && *name == info.profile);
                out.push_str(&format!(
                    "  account {}/{}:{}{}\n",
                    accounts::product_slug(product),
                    info.profile,
                    if info.active { " in-use" } else { "" },
                    if asked { " asked to remove" } else { "" }
                ));
            }
            if has_switch(profiles.len()) {
                let (slug, on) = (accounts::product_slug(product), accounts::auto_rotate_in(&page.base, product));
                out.push_str(&format!("  accounts {slug}: {} accounts, moves to the next at a limit {}\n", profiles.len(), if on { "on" } else { "off" }));
            }
            out.push_str(&self.project_accounts_describe(product));
        }
        out
    }
}

/// The words of the switch.
pub(in crate::settings_ui) const ROTATE: &str = tr_const!("Move to the next account at a limit");
/// The sentence under the switch: a company may read logins that take turns at a limit as misuse of an account, so the switch is for a person whose company's terms allow it. The switch is off until it is turned on
/// (`accounts::auto_rotate_in`).
const ROTATE_WORDS: &str = tr_const!("A vendor may read logins that take turns at a limit as misuse. Turn this on only if the terms of the vendor allow it.");

/// The words of the line of an account.
const IN_USE: &str = tr_const!("in use");
const RENAME: &str = tr_const!("Rename");
const REMOVE: &str = tr_const!("Remove");
const SURE_REMOVE: &str = tr_const!("Sure? Delete it");
/// What the form of a new name says while it is open: what a rename does to the folder, and what it cannot promise.
const RENAME_NOTE: &str = tr_const!("The folder is renamed with what is in it. A login that the agent keeps outside that folder may have to be made again.");

/// The line that says what the second press of `Remove` deletes: one folder, named, and nothing else.
pub(in crate::settings_ui) fn sure_words(profile: &str, agent: &str, folder: &std::path::Path) -> String {
    tr_f!("Deletes the folder of {name} and what {agent} kept in it, its login too: {folder}. Nothing outside that folder is touched.", name = profile, agent = agent, folder = folder.display())
}

/// The line that says an account was given another name.
pub(in crate::settings_ui) fn renamed_words(from: &str, to: &str) -> String {
    tr_f!("Account {from} is now called {to}.", from = from, to = to)
}

/// The line that says an account was removed, and where it was the one in use that the agent is on its own login again.
pub(in crate::settings_ui) fn removed_words(profile: &str, agent: &str, was_in_use: bool) -> String {
    let first = tr_f!("Account {name} is removed.", name = profile);
    if was_in_use { format!("{first} {}", tr_f!("{agent} signs in as it does by itself again.", agent = agent)) } else { first }
}
