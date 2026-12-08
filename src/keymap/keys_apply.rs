//! What bringing the keys of other terminals along comes to for the keys a person has set already, and the one write that does it. It is
//! the window's side (`import_ui` asks it, and `cursio import --keys` is told how to word it: `remarks`): the table of commands that a key can be given
//! to is the keymap's, which the headless build does not have.

use crate::import::keys_cli::Block;
use crate::import::KeyRead;
use crate::config::KeysConfig;
use crate::config_edit::{self, Pick};
use crate::keymap::presets::{self, Brought, Fate, Wanted};
use std::path::Path;

/// What each key of each file comes to, in the order of the files and of their plans (a fate for a key that has a line, none for a key that has
/// not), and what writing would put in `[keys]`.
pub struct Judged {
    pub fates: Vec<Vec<Option<Fate>>>,
    pub brought: Brought,
}

/// The keys of `reads` as they would be brought along to `keys`, the keys as the config has them. Where two files each ask for a key after a
/// prefix, the prefix of the first that has one is Cursio's (it has one), and the keys of the other file's prefix are told.
pub fn judge(reads: &[&KeyRead], keys: &KeysConfig) -> Judged {
    let mut wanted: Vec<Wanted<'_>> = Vec::new();
    for read in reads {
        let prefix = read.prefix.as_ref().and_then(|prefix| prefix.word.as_deref());
        for plan in &read.plans {
            if let (Some(id), Some(word)) = (plan.ours, plan.line.as_deref()) {
                wanted.push(Wanted { id, word, prefix });
            }
        }
    }
    let brought = presets::bring(keys, &wanted);
    let mut fates = brought.fates.iter();
    let fates = reads
        .iter()
        .map(|read| read.plans.iter().map(|plan| if plan.is_mapped() { fates.next().cloned() } else { None }).collect())
        .collect();
    Judged { fates, brought }
}

/// What is written for `brought`: the rows of `[keys]` and, where a key needs a prefix and there was none, `keymap_prefix`.
pub fn changes(brought: &Brought) -> Vec<config_edit::Change> {
    let mut changes = Vec::new();
    if let Some(prefix) = &brought.prefix {
        changes.extend(Pick::KeymapPrefix(Some(prefix.clone())).changes());
    }
    changes.extend(Pick::Keys(brought.rows.iter().map(|(id, list)| (*id, Some(list.clone()))).collect()).changes());
    changes
}

/// Writes `brought` into the config at `path`, whole or not at all (a link to the file is written through, and the file as it was is kept beside
/// it the first time). Nothing is written when there is nothing to add.
pub fn write_in(path: &Path, brought: &Brought) -> Result<crate::install::Wrote, String> {
    if brought.rows.is_empty() && brought.prefix.is_none() {
        return Ok(crate::install::Wrote::Nothing);
    }
    config_edit::save_in(path, &changes(brought))
}

/// What becomes of each key of `cursio import --keys`, in the words of a row: a key that a person has set already is told in the same words
/// as the window tells it. The command line has no table of commands, so `main` hands it this (`keys_cli::set_remarks`).
pub fn remarks(blocks: &[Block]) -> Vec<Vec<Option<String>>> {
    let (config, _) = crate::config::Config::load();
    let reads: Vec<&KeyRead> = blocks.iter().filter_map(|block| block.read.as_ref().ok()).collect();
    let judged = judge(&reads, &config.keys);
    let mut ok = judged.fates.into_iter();
    blocks
        .iter()
        .map(|block| match &block.read {
            Ok(read) => {
                let fates = ok.next().unwrap_or_default();
                read.plans.iter().zip(fates).map(|(_, fate)| fate.and_then(|fate| fate.remark())).collect()
            }
            Err(_) => Vec::new(),
        })
        .collect()
}
