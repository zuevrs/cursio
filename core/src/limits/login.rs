//! Whose a reading of the limits is.
//!
//! What an agent says of how much of its plan is used is the plan of ONE login: the person's own, or a profile of the store of accounts (`accounts`), which a Thread puts the agent on by its own folder
//! (`CLAUDE_CONFIG_DIR`, `CODEX_HOME` and the like). Two logins of one provider may be on one plan and say alike, so the plan can never tell whose a reading is. The login can, and it is the NAME of the profile's
//! folder, or `OWN_LOGIN` for the person's own. Nothing else is kept to tell them apart: no email, no token, no file of an account is opened to find out (where a login lives is what it is called).
//!
//! The feed holds the readings of the login that is in use and of none other (`Feed::settle`): when the login of an agent moves, what the one that was left told is let go of, so that nothing of it is shown
//! under the other's name, however new it is. A person who set the folder of an agent in his own environment is on that one whatever the store says, as a Thread is (`acp::cli`).

use super::OWN_LOGIN;
use crate::sessions::Product;
use std::path::{Path, PathBuf};

/// The login that an agent is on, and what puts a program that is asked on it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct On {
    /// The name of the profile, `OWN_LOGIN` for the person's own.
    pub login: String,
    /// The variable and the folder that a program asked for the limits is given, as a Thread's is: none for the person's own login.
    pub env: Option<(&'static str, PathBuf)>,
}

impl On {
    /// The person's own login, which the program has by itself.
    pub(super) fn own() -> On {
        On { login: OWN_LOGIN.to_string(), env: None }
    }
}

/// Which login `product` is on, by the store in `base`. `own` says whether the person set the folder variable himself, which a profile never replaces.
pub(super) fn on_in(base: &Path, product: Product, own: impl Fn(&str) -> bool) -> On {
    profile_in(base, product, own).unwrap_or_else(On::own)
}

/// The account in use, as a Thread's agent is put on it: only an agent that the accounts have (`accounts::PRODUCTS`) is, so a program that has none (Grok, Antigravity) is never given a folder.
fn profile_in(base: &Path, product: Product, own: impl Fn(&str) -> bool) -> Option<On> {
    if !crate::accounts::PRODUCTS.contains(&product) {
        return None;
    }
    let var = crate::accounts::env_var(product)?;
    if own(var) {
        return None;
    }
    let (var, dir) = crate::accounts::active_env_in(base, product, 0)?;
    let login = dir.file_name()?.to_str()?.to_string();
    Some(On { login, env: Some((var, dir)) })
}

/// Where the store of accounts is that says who is on what: the person's own. A test that has not named one (`accounts_dir_for_test`) has none, and everything is on the person's own login in it.
#[cfg(not(any(test, test_support)))]
pub(super) fn store() -> Option<PathBuf> {
    Some(crate::accounts::accounts_dir())
}

#[cfg(any(test, test_support))]
pub(super) fn store() -> Option<PathBuf> {
    crate::accounts::store_is_named_in_test().then(crate::accounts::accounts_dir)
}

/// Which login `product` is on now, by the store of this computer.
pub(super) fn on(product: Product) -> On {
    match store() {
        Some(base) => on_in(&base, product, is_set),
        None => On::own(),
    }
}

/// Whether the person set `var` in the environment that this runs in: what they set is theirs, and no profile replaces it, as for a Thread's agent.
#[cfg(not(any(test, test_support)))]
fn is_set(var: &str) -> bool {
    std::env::var_os(var).is_some()
}

/// A build for a test reads none, for the computer that runs it may have set any: a test that needs one says it to `on_in`.
#[cfg(any(test, test_support))]
fn is_set(_: &str) -> bool {
    false
}

/// Whether a reading that says it was told on `whose` is of the login `in_use`. A reading that says nothing of it (one that was kept before logins were named) is the person's own login's, since
/// that is all there was; where no login is known, every reading is taken.
pub(super) fn belongs(whose: Option<&str>, in_use: Option<&str>) -> bool {
    match (whose, in_use) {
        (_, None) => true,
        (Some(whose), Some(in_use)) => whose == in_use,
        (None, Some(in_use)) => in_use == OWN_LOGIN,
    }
}

/// Whether the login `login` (the name of a profile's folder, or `OWN_LOGIN`) is the account that the run of a Thread says it is on (`Said::account`): the name of the folder as the run tells it, which is
/// cut short as every name that an agent or a person writes is, and nothing at all for the person's own login.
pub(super) fn is_account(login: &str, account: &str) -> bool {
    if login == OWN_LOGIN {
        return account.is_empty();
    }
    crate::vendors::session_actions::Said::account_name(Path::new(login)) == account
}

/// Whether the sessions that are read in `home` are those of the login in use: a profile's folder is its login's alone, and any other is the person's own.
pub(super) fn home_is_in_use(base: &Path, product: Product, home: &Path, in_use: Option<&str>) -> bool {
    match in_use {
        None => true,
        Some(login) if login == OWN_LOGIN => true,
        Some(login) => home == crate::accounts::profile_dir_in(base, product, login),
    }
}

/// The login of each agent whose limits are read, at one moment.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Logins(Vec<(&'static str, String)>);

impl Logins {
    /// Nothing is known of who is whose: every reading is taken for the login in use, as it was before logins were named.
    pub(super) const fn none() -> Logins {
        Logins(Vec::new())
    }

    /// The logins that the agents are on now, by the store of this computer.
    pub(super) fn now() -> Logins {
        let Some(base) = store() else { return Logins::on_own() };
        Logins::now_in(&base, is_set)
    }

    /// Every agent on the person's own login.
    fn on_own() -> Logins {
        Logins(super::at_hand::TELLERS.iter().map(|teller| (teller.product.name(), OWN_LOGIN.to_string())).collect())
    }

    pub(super) fn now_in(base: &Path, own: impl Fn(&str) -> bool) -> Logins {
        Logins(super::at_hand::TELLERS.iter().map(|teller| (teller.product.name(), on_in(base, teller.product, &own).login)).collect())
    }

    /// The login of the agent of this name, when it is known.
    pub(super) fn of(&self, name: &str) -> Option<&str> {
        let name = Product::named(name)?.name();
        self.0.iter().find(|(known, _)| *known == name).map(|(_, login)| login.as_str())
    }

    /// Whether the agent of this name is on `account`, as a Thread's run tells it (`Said::account`: the name of the folder of its profile, empty for the person's own login). The login of an
    /// agent that is not known is no other's: it is taken as the account's, as is the account of a Thread that told none (`None`), which is taken to be on the one in use, as before.
    pub(super) fn is_on(&self, name: &str, account: Option<&str>) -> bool {
        match (self.of(name), account) {
            (Some(login), Some(account)) => is_account(login, account),
            _ => true,
        }
    }

    /// The logins with one set, for a test that says who is on what.
    #[cfg(any(test, test_support))]
    pub(super) fn with(mut self, name: &str, login: &str) -> Logins {
        let name = Product::named(name).expect("an agent of the catalogue").name();
        self.0.retain(|(known, _)| *known != name);
        self.0.push((name, login.to_string()));
        self
    }

    /// Takes `now` as what is held, and says which agents moved: those whose login was held and is another. An agent that no login was held of did not move: nothing was told under any.
    pub(super) fn settle_to(&mut self, now: &Logins) -> Vec<&'static str> {
        let mut moved = Vec::new();
        for (name, login) in &now.0 {
            match self.0.iter_mut().find(|(known, _)| known == name) {
                Some((_, held)) if *held != *login => {
                    held.clone_from(login);
                    moved.push(*name);
                }
                Some(_) => {}
                None => self.0.push((*name, login.clone())),
            }
        }
        moved
    }
}
