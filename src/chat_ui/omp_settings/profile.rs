//! A Thread can be running on the account of its project or on the previous account after a switch.
//! Use the name the engine gave us at launch. Only the computer running omp can resolve it to a folder.
use crate::accounts;
use crate::config::MachineConfig;
use crate::omp_config::{Error, Out, Remote, Runner};
use crate::sessions::Product;
use crate::vendors::session_actions::Said;
use std::path::PathBuf;
use std::sync::OnceLock;

pub(super) fn unavailable() -> Error {
    Error::Failed(format!("{} · {}", tr!("Account"), tr!("Unavailable")))
}

fn checked(name: &str) -> Result<&str, Error> {
    accounts::valid_profile_name(name).ok().filter(|valid| *valid == name && Said::full_account_name(valid)).ok_or_else(unavailable)
}

/// An empty name explicitly means omp's own account. No declaration (older programs and Terminal) keeps
/// the former choice. An environment override remains the person's own.
pub(super) fn local(account: Option<&str>, given: bool) -> Result<Option<PathBuf>, Error> {
    match account {
        None if given => Ok(None),
        None => Ok(accounts::active_env(Product::Omp).map(|(_, dir)| dir)),
        Some("") => Ok(None),
        Some(name) => Ok(Some(accounts::profile_dir_in(&accounts::accounts_dir(), Product::Omp, checked(name)?))),
    }
}

/// Read the profile directory from the other computer, never the active flag or the paths on this Mac.
/// The two simultaneous reads of a settings sheet share the lookup on their background threads.
pub(super) struct NamedRemote {
    machine: MachineConfig,
    name: String,
    folder: Option<String>,
    runner: OnceLock<Result<Remote, Error>>,
}

impl NamedRemote {
    pub(super) fn new(machine: MachineConfig, name: &str, folder: Option<&str>) -> Self {
        Self { machine, name: name.into(), folder: folder.map(str::to_owned), runner: OnceLock::new() }
    }

    fn resolve(&self) -> Result<Remote, Error> {
        let name = checked(&self.name)?;
        let args = ["account", "list", "omp", "--json"].map(String::from);
        let got = crate::remote::exec(&self.machine, &args, false).map_err(|why| Error::Ssh(crate::remote::told(&why)))?;
        if got.code != 0 {
            return Err(unavailable());
        }
        let dir = remote_folder(&got.stdout, name)?;
        let variable = accounts::env_var(Product::Omp).ok_or_else(unavailable)?;
        Ok(Remote { machine: self.machine.clone(), env: vec![(variable.into(), dir)], folder: self.folder.clone() })
    }
}

impl Runner for NamedRemote {
    fn run(&self, args: &[String]) -> Result<Out, Error> {
        self.runner.get_or_init(|| self.resolve()).as_ref().map_err(Clone::clone)?.run(args)
    }
}

fn remote_folder(answer: &str, name: &str) -> Result<String, Error> {
    #[derive(serde::Deserialize)]
    struct Row {
        product: String,
        profile: String,
        dir: String,
    }
    let rows = serde_json::from_str::<Vec<Row>>(answer).map_err(|_| unavailable())?;
    let mut matching = rows.into_iter().filter(|row| row.product == "omp" && row.profile == name);
    let row = matching.next().ok_or_else(unavailable)?;
    if matching.next().is_some() || !row.dir.starts_with('/') || row.dir.contains(['\n', '\r', '\0']) || !row.dir.ends_with(&format!("/omp/{name}")) {
        return Err(unavailable());
    }
    Ok(row.dir)
}

#[cfg(test)]
#[path = "profile_tests.rs"]
mod tests;
