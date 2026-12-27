//! The version of the file as it is now.
//!
//! The pass reads each agent's `--version` once a day and keeps what it read in `update.json`. The person's own work changes the file in between (an update that was run in a Terminal, a copy that
//! Homebrew put ahead of an older one, a start that found the other copy first), and a version read yesterday was the notice's, the card's and the page's word for a program that is no more what
//! stands there. So what is kept of an agent's version is kept FOR a file (`Record::agents_files`: where it is, how big it is and when it changed, the key that `catalogue_versions` keeps a version
//! by), and `reread` looks at the file that the rule names now (`agents::find`) and reads the version again where that is not the file that the kept version was read from.
//!
//! The settings that name an agent's release channel (`channel`) are looked at with the file: a person who leaves the channel that held an offer back, while the window is open, has the offer that the
//! channel hid again before the next day's pass. Going the other way needs the channel's page for its newest, which is the feed's to ask, and is left to that pass.
//!
//! Nothing of the feed is asked here and nothing of the day's look is touched (`Record::agents_answered`, `answered`): what `Checked ...` says is when the feed was looked at, and that does not change when a
//! file does. The window runs this off its own thread (`workspace/update_reread.rs`).

use super::{agents, channel, way, Record};
use crate::vendors::{VendorId, VendorSpec};
use std::path::{Path, PathBuf};
use std::time::{Duration, UNIX_EPOCH};

/// What a copy's file is, as far as a version that was read from it is kept for it: where it is, how big it is and when it was last changed (a link is followed: it is the file that is run). The same key
/// as `catalogue_versions` keeps a version for; like that one it cannot see a shim (mise, volta, pyenv) whose program under it was changed, which the pass of the day reads afresh.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stamp {
    path: PathBuf,
    size: u64,
    changed: u128,
}

impl Stamp {
    /// The stamp of `program` as it is now, none where it cannot be looked at.
    pub fn of(program: &Path) -> Option<Stamp> {
        let meta = std::fs::metadata(program).ok()?;
        let changed = meta.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_nanos();
        Some(Stamp { path: program.to_path_buf(), size: meta.len(), changed })
    }

    /// What the record keeps: `SIZE CHANGED PATH`, the path last because it may have spaces in it.
    pub fn word(&self) -> String {
        format!("{} {} {}", self.size, self.changed, self.path.display())
    }

    /// Whether `word` (as `word` makes it) is of this file: the same size, the same time of change and the same place, by the words of the place as a PC spells them (`os_fs::place_text`: `C:\Ann\npm\codex.cmd` and
    /// `c:/ann/NPM/codex.cmd` are one file), so that a file that is looked at under another spelling of its place is not read again as if it were another. On a Unix the words are the ones that `word` wrote.
    fn is_kept_as(&self, word: &str) -> bool {
        let mut fields = word.splitn(3, ' ');
        matches!(
            (fields.next(), fields.next(), fields.next()),
            (Some(size), Some(changed), Some(place))
                if size == self.size.to_string() && changed == self.changed.to_string() && crate::os_fs::place_text(Path::new(place)) == crate::os_fs::place_text(&self.path)
        )
    }
}

/// The place that a kept word names: the third of its fields.
fn path_of(word: &str) -> Option<&str> {
    word.splitn(3, ' ').nth(2)
}

impl Record {
    /// Only on a scan snapshot. A stable launcher can delegate to a new
    /// package. Keep the original stamps for failure recovery and move detection.
    pub(crate) fn recheck_offers(&mut self) {
        let offers: Vec<_> = self.agents.iter()
            .filter(|look| crate::update_version::is_newer(&look.installed, &look.newest))
            .map(|look| look.key.as_str())
            .collect();
        self.agents_files.retain(|entry| entry.split_once(' ').is_none_or(|(key, _)| !offers.contains(&key)));
    }

    fn forget_attempts(&mut self, key: &str) {
        self.unstick(key);
        self.agents_by_hand.retain(|entry| entry.split_once(' ').map(|(has, _)| has) != Some(key));
    }

    /// The word kept for the file that the version of the agent with this key was read from (`Stamp::word`), none where none is kept (a record of an older build).
    pub fn file_of(&self, key: &str) -> Option<&str> {
        self.agents_files.iter().find_map(|entry| entry.split_once(' ').filter(|(has, _)| *has == key).map(|(_, word)| word))
    }

    /// Whether the version kept for the agent with this key was read from the file that `stamp` is of: the same place, the same size and the same time of change. This is the one rule by which a kept version is
    /// trusted for a program (`reread` reads again where it does not hold, and the look at the copies tells the kept version of a copy only where it does), so a file that was changed in its place, or put
    /// under another name, is not the file that the version was read from.
    pub fn keeps(&self, key: &str, stamp: &Stamp) -> bool {
        self.file_of(key).is_some_and(|word| stamp.is_kept_as(word))
    }

    /// Keeps the file that the version of the agent with this key was read from: one entry for each agent.
    pub fn keep_file(&mut self, key: &str, word: String) {
        self.agents_files.retain(|entry| entry.split_once(' ').map(|(has, _)| has) != Some(key));
        self.agents_files.push(format!("{key} {word}"));
    }

    /// Forgets the newest that the way of the agent with this key was held to (`agents_ways`): the way stays, and no limit is known, which is what the pass keeps for a copy of the agent's own installer
    /// that no channel holds back (no entry at all).
    pub fn drop_limit(&mut self, key: &str) {
        let (came, limit) = self.way_of(key);
        let limited = limit.is_some();
        let Some(at) = self.agents_ways.iter().position(|entry| entry.split(' ').next() == Some(key)).filter(|_| limited) else { return };
        match came.word() {
            Some(word) => self.agents_ways[at] = format!("{key} {word}"),
            None => {
                self.agents_ways.remove(at);
            }
        }
    }
}

/// The record after a pass: the file that each agent's version was read from, for the agents that the pass made a look of (`agents::learn_with`). An agent that has no look, or whose file could not be looked
/// at, keeps none.
pub fn learn_files(mut record: Record, files: &[(VendorId, Option<Stamp>)]) -> Record {
    let previous = std::mem::take(&mut record.agents_files);
    for (vendor, stamp) in files {
        let key = vendor.spec().key;
        if let Some(stamp) = stamp
            && record.agents.iter().any(|look| look.key == key)
        {
            // The daily pass can see a new copy before the local reread does.
            let old = previous.iter().filter_map(|entry| entry.split_once(' ')).find(|(has, _)| *has == key);
            if let Some(was) = old.and_then(|(_, word)| path_of(word))
                && !crate::os_fs::same_place(Path::new(was), &stamp.path)
            {
                record.forget_attempts(key);
            }
            record.keep_file(key, stamp.word());
        }
    }
    record
}

/// What one agent's copy came to when it was read again.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reread {
    pub vendor: VendorId,
    /// The copy that the rule names now.
    pub program: PathBuf,
    /// What its file is (`Stamp::word`).
    pub file: String,
    /// The version that it says.
    pub installed: String,
    /// The agent's own settings no longer name the channel whose newest held its offer back (`channel_left`): that limit goes with this (`Record::drop_limit`). The program was not started for it, and
    /// `installed` is the version that was kept.
    pub channel_left: bool,
}

/// The agents of `record` that have a look, whose version was not read from the file that the rule names now as it is now, read again, in the order of the record, and those whose settings have left the
/// channel that held their offer back (`channel_left`), which are not read. The programs are those of `dirs` (`agents::find`), and an agent in `skip` (its update runs) is left alone. A program that says
/// no version is not taken for one: it is left out, and is read again the next time. One at a time, `agents::PAUSE` apart, each given the time of every read of a version (`agents::read_exactly`); what it
/// starts is bounded by the number of agents that there are.
pub fn reread(record: &Record, dirs: &[PathBuf], skip: &[&str]) -> Vec<Reread> {
    reread_by(record, dirs, skip, agents::PAUSE, |vendor, program| agents::read_exactly(vendor, program))
}

/// `reread` with the pause and the read given, which a test makes its own.
pub(super) fn reread_by(
    record: &Record,
    dirs: &[PathBuf],
    skip: &[&str],
    pause: Duration,
    read: impl Fn(VendorId, &Path) -> Result<String, String>,
) -> Vec<Reread> {
    reread_in(record, dirs, skip, pause, read, channel::home_of)
}

/// `reread_by` with the folder of each agent's own settings given, where a test stages a settings file of its own.
pub(super) fn reread_in(
    record: &Record,
    dirs: &[PathBuf],
    skip: &[&str],
    pause: Duration,
    read: impl Fn(VendorId, &Path) -> Result<String, String>,
    home: impl Fn(&VendorSpec) -> PathBuf,
) -> Vec<Reread> {
    let mut found: Vec<Reread> = Vec::new();
    let mut read_one = false;
    for look in &record.agents {
        let Some(vendor) = crate::vendors::by_key(&look.key) else { continue };
        let spec = vendor.spec();
        if spec.version_args.is_none() || skip.contains(&spec.key) {
            continue;
        }
        let Some(program) = crate::agents::find(spec.tui_binary, dirs) else { continue };
        let Some(stamp) = Stamp::of(&program) else { continue };
        let file = stamp.word();
        let channel_left = has_left_its_channel(record, spec, &home);
        if record.keeps(spec.key, &stamp) {
            if channel_left {
                found.push(Reread { vendor, program, file, installed: look.installed.clone(), channel_left });
            }
            continue;
        }
        if read_one && !pause.is_zero() {
            std::thread::sleep(pause);
        }
        let Ok(installed) = read(vendor, &program) else { continue };
        read_one = true;
        found.push(Reread { vendor, program, file, installed, channel_left });
    }
    found
}

/// Whether the settings in `home` (the agent's own folder) no longer name the channel that held the offer of this agent back: the record keeps a limit for a copy of the agent's own installer, which the
/// pass made while the settings named the channel that trails the feed (`reach_on`), and the settings do not name it now (the key was changed or taken away). The channel's page is not asked: the offer
/// that its newest limited is whole again, and the day's pass says what a channel that was joined holds. Only a read of the settings that is whole and names no such channel says that it was left: a
/// file that could not be read just now (the agent may be writing it) leaves the limit where it is, and the next look reads it again.
fn has_left_its_channel(record: &Record, spec: &VendorSpec, home: &impl Fn(&VendorSpec) -> PathBuf) -> bool {
    let (came, limit) = record.way_of(spec.key);
    if came != way::Came::Own || limit.is_none() {
        return false;
    }
    spec.update_channel().is_some_and(|trailing| channel::standing(&home(spec), &trailing) == channel::Standing::Left)
}

/// The record after `found` was read: for each agent, the version that its copy says and the file that it was read from. A version that is another one is no more the pair that an update line left the agent
/// on (`Record::unstick`). A COPY that is another one than the one the version was kept for (the place that was kept differs from the one read now) is a change of key: what was tried of the old copy
/// (`Record::by_hand`) is not known of this one, and the way that came with it (`agents_ways`) is made again from its place, with no limit known (the feed was not asked). Where no file was kept (a record
/// of an older build) nothing says that the copy changed, so what was tried and the way stay as they are until the pass of the day makes them again. An agent whose settings have left its channel loses
/// the limit that the channel put on its offer. The day's look is not touched.
pub fn apply(mut record: Record, found: &[Reread]) -> Record {
    for read in found {
        // An update can replace the launcher while the result waits for the window.
        if Stamp::of(&read.program).is_none_or(|stamp| !stamp.is_kept_as(&read.file)) {
            continue;
        }
        let key = read.vendor.spec().key;
        let Some(at) = record.agents.iter().position(|look| look.key == key) else { continue };
        let moved = record.file_of(key).and_then(path_of).is_some_and(|was| !crate::os_fs::same_place(Path::new(was), &read.program));
        if record.agents[at].installed != read.installed {
            record.agents[at].installed = read.installed.clone();
            record.unstick(key);
        }
        if read.channel_left {
            record.drop_limit(key);
        }
        if moved {
            record.forget_attempts(key);
            record.agents_ways.retain(|entry| entry.split(' ').next() != Some(key));
            if let Some(word) = way::came_of(&read.program).word() {
                record.agents_ways.push(format!("{key} {word}"));
            }
        }
        record.keep_file(key, read.file.clone());
    }
    record
}
