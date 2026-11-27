//! Which plugins of Luau code a window runs now, and the code of each: the plan (b2711).
//!
//! The plugins are the ones that THIS computer's file turns on, looked at in THIS computer's folder, and each is run only when its manifest reads, it is of kind `luau`, this Cursio is
//! new enough for it (`needs::turn_on_refusal`, which the turn-on applies and a file that was edited by hand does not), safe mode is off, and the approval on this computer is for the code
//! that was READ (`Bundle`), not for what a look at the folder said a moment before. A plugin that is on and is not run is left out with the words that say why. A program, a folder that is
//! no plugin's and a manifest that does not read are not this plan's business: the page of Settings and the server say what they are.
//!
//! The plan reads files (the manifests, and the code of each plugin that may run) and writes none.

use std::path::PathBuf;
use std::sync::Arc;

use crate::config::Config;
use crate::plugin_host::luau_files::Bundle;
use crate::plugin_host::{ApprovalStore, DiscoveredPlugin, discover_one, is_valid_plugin_id, needs};

/// What a window is asked to run: this computer's own folders and file, as they say it now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wanted {
    /// This computer's folder of plugins, and its folder of data (where the approvals, the logs and the pictures of plugins are).
    pub plugins_dir: PathBuf,
    pub data_dir: PathBuf,
    /// The ids that this computer's file turns on (`[plugins] enabled`), and the plugins that come with the app unless the file turns them off (`[plugins] disabled`).
    pub enabled: Vec<String>,
    pub safe_mode: bool,
    /// The Cursio that is running, which a plugin may name as the oldest that it needs.
    pub running: String,
}

impl Wanted {
    /// What this computer says: its settings file, its folders, its safe mode and this build. A window that shows another Computer asks this too and never that Computer, so no code of a
    /// foreign machine is read or run.
    pub fn here(config: &Config) -> Wanted {
        Wanted {
            plugins_dir: crate::config::plugins_dir(),
            data_dir: crate::config::data_dir(),
            enabled: crate::plugin_included::on(config, &crate::plugin_included::Roots::here()),
            safe_mode: crate::plugin_host::is_safe_mode(),
            running: needs::RUNNING.to_string(),
        }
    }
}

/// A plugin to run: its folder as it was found, and the code that was read from it.
pub struct Run {
    pub found: DiscoveredPlugin,
    pub bundle: Arc<Bundle>,
}

/// A plugin that is on and is not run, and why not, in words for its log and its card.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LeftOut {
    pub id: String,
    pub why: String,
}

/// What the window runs, and what it left out.
#[derive(Default)]
pub struct Plan {
    pub run: Vec<Run>,
    pub left_out: Vec<LeftOut>,
    /// What this computer's person approved, as it was when the plan was made: the engines behind the calls of the code are given it.
    pub approvals: ApprovalStore,
    pub data_dir: PathBuf,
}

/// The plan for what `wanted` says, judged against `approvals`. The plugins come in the order of their ids.
pub fn plan(wanted: &Wanted, approvals: ApprovalStore) -> Plan {
    let mut plan = Plan { data_dir: wanted.data_dir.clone(), ..Plan::default() };
    let mut ids: Vec<&String> = wanted.enabled.iter().filter(|id| is_valid_plugin_id(id)).collect();
    ids.sort();
    ids.dedup();
    for id in ids {
        let dir = crate::plugin_included::Roots::of(&wanted.plugins_dir).folder(id);
        let found = discover_one(id, &dir);
        let Ok(manifest) = &found.manifest else { continue };
        if !manifest.is_luau() {
            continue;
        }
        let mut leave_out = |why: String| plan.left_out.push(LeftOut { id: id.clone(), why });
        if wanted.safe_mode {
            leave_out("safe mode runs no plugin".to_string());
            continue;
        }
        if let Some(refusal) = needs::turn_on_refusal(manifest, &dir, &wanted.running) {
            leave_out(refusal);
            continue;
        }
        let bundle = match Bundle::read(&dir) {
            Ok(bundle) => bundle,
            Err(why) => {
                leave_out(why);
                continue;
            }
        };
        if !approvals.is_approved(id, found.manifest_sha256.as_deref(), Some(bundle.digest())) {
            leave_out("its manifest or its code is not what was approved on this computer, so it does not run until it is turned on again".to_string());
            continue;
        }
        // The engine that stands behind the code judges its own approval from this digest, so it is the digest of what was read and not of a second look at the folder.
        let found = DiscoveredPlugin { run_sha256: Some(bundle.digest().to_string()), ..found };
        plan.run.push(Run { found, bundle: Arc::new(bundle) });
    }
    plan.approvals = approvals;
    plan
}
