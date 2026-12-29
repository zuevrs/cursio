//! What the window keeps of a plugin's scenes between two looks (b4916). The window reads the scenes of every plugin that is on whenever the list of plugins changes, and the list changes for a chip as
//! well: a pass read 512 pictures whole and made 599 paths real for a plugin whose pictures had not been touched (33 to 95 ms on the window's own thread, at every change of a chip). What `read_pack`
//! made of a plugin is kept with what it was made from, the digest of the manifest and the stamp of every picture it names (`run_files::Stamp`: device, inode, size and the times of writing and of
//! change), and is given again while all of that stands. A picture that was left alone for less than two seconds is never trusted to its stamp, and where the system names no file the stamp stands for
//! nothing (`Stamp::names_a_file`): those plugins are read at every look, as they were.

use super::{Found, read_pack};
use crate::plugin_host::run_files::Stamp;
use crate::plugin_host::{DiscoveredPlugin, PluginManifest};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::SystemTime;

/// What a reading of a plugin's scenes was made from: where its folder is, the digest of its manifest and the stamp of each picture that the manifest names, in the order of the manifest.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Made {
    dir: PathBuf,
    manifest: Option<String>,
    pictures: Vec<Stamp>,
}

/// The readings of the plugins that give scenes, one for each plugin, and how many times a reading was made (for the tests that say that a look was not).
#[derive(Default)]
pub struct Kept {
    readings: Mutex<BTreeMap<String, (Made, Found)>>,
    reads: AtomicUsize,
}

impl Made {
    /// What a reading of `manifest`'s scenes from `plugin`'s folder would be made from at `now`, or `None` when nothing can be trusted to be kept by it: a picture that cannot be looked at, that the system
    /// gives no stamp that names a file for, or that was written within the last two seconds.
    fn of(plugin: &DiscoveredPlugin, manifest: &PluginManifest, now: SystemTime) -> Option<Made> {
        let mut pictures = Vec::new();
        for layer in manifest.backgrounds.iter().flat_map(|scene| scene.layers.iter()) {
            if layer.picture.is_empty() {
                continue;
            }
            // The file as the folder names it: a link is followed, as the reading follows it.
            let stamp = Stamp::of(&std::fs::metadata(plugin.dir.join(&layer.picture)).ok()?);
            if !stamp.names_a_file() || !stamp.at_rest(now) {
                return None;
            }
            pictures.push(stamp);
        }
        Some(Made { dir: plugin.dir.clone(), manifest: plugin.manifest_sha256.clone(), pictures })
    }
}

impl Kept {
    pub const fn new() -> Self {
        Kept { readings: Mutex::new(BTreeMap::new()), reads: AtomicUsize::new(0) }
    }

    /// The scenes of `plugin` as `read_pack` makes them from `manifest`: what was kept of the last reading when everything that it was made from stands, and a new reading, which is kept, when it does not.
    pub fn pack(&self, plugin: &DiscoveredPlugin, manifest: &PluginManifest, now: SystemTime) -> Found {
        let made = Made::of(plugin, manifest, now);
        if let Some(made) = &made
            && let Some((then, found)) = self.held().get(&plugin.id)
            && then == made
        {
            return found.clone();
        }
        self.reads.fetch_add(1, Ordering::Relaxed);
        let found = read_pack(manifest, &plugin.dir);
        match made {
            Some(made) => {
                self.held().insert(plugin.id.clone(), (made, found.clone()));
            }
            // What cannot be kept is not left as an older reading would be: it is another look at the plugin's folder.
            None => {
                self.held().remove(&plugin.id);
            }
        }
        found
    }

    /// Lets go of the readings of the plugins that are not among `ids`: a plugin that was turned off or removed leaves nothing kept.
    pub fn keep_only(&self, ids: &[String]) {
        self.held().retain(|id, _| ids.contains(id));
    }

    /// How many readings were made from the folders (and not given from what was kept).
    #[cfg(test)]
    pub fn reads(&self) -> usize {
        self.reads.load(Ordering::Relaxed)
    }

    /// How many plugins have a reading kept.
    #[cfg(test)]
    pub fn plugins_kept(&self) -> usize {
        self.held().len()
    }

    fn held(&self) -> std::sync::MutexGuard<'_, BTreeMap<String, (Made, Found)>> {
        self.readings.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}
