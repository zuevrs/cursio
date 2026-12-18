//! The scenes of a copy that the window may show before the copy is turned on: the ones that a change of look made new or other than the original's, for a copy that comes to a change of look by data
//! alone (`verdict`). They are read as the window reads the scenes of any plugin, and nothing of the copy runs for it. The card that chooses the background lists them beside the original's, so that
//! the one that was and the one that is stand in the same card; they are looked at and chosen from there, and choosing one does not use it: the copy is still a plugin of its own, and turning it on is the review.

use super::Places;
use super::record;
use super::verdict::{self, Verdict};
use crate::plugin_host;
use crate::plugin_scenes::{self, SceneData};

/// The scenes to show now, for every copy that has a note, is not turned on (`turned_on` are the ids that the settings turn on: their scenes are in the list already) and has changed its look.
pub(crate) fn read(places: &Places, turned_on: &[String]) -> Vec<SceneData> {
    let mut found = Vec::new();
    for session in record::all(&places.data_dir) {
        let dir = places.plugins_dir.join(&session.copy);
        if turned_on.contains(&session.copy) || !dir.is_dir() {
            continue;
        }
        let verdict = if session.from == record::FROM_FILE {
            verdict::judge_imported(&session.copy, &dir)
        } else {
            let original = places.folder_of(&session.from);
            verdict::judge(original.as_deref().map(|folder| (session.from.as_str(), folder)), &session.copy, &dir)
        };
        let Verdict::Visual { scenes } = &verdict else { continue };
        if !verdict.offers_preview() {
            continue;
        }
        let Ok(manifest) = plugin_host::discover_one(&session.copy, &dir).manifest else { continue };
        found.extend(plugin_scenes::read_pack(&manifest, &dir).scenes.into_iter().filter(|scene| scenes.contains(&scene.id)));
    }
    found
}
