//! The scenes of a copy that the window may show before the copy is turned on: the ones that a change of look made new or other than the original's, for a copy that comes to a change of look by data
//! alone (`verdict`). They are read as the window reads the scenes of any plugin, and nothing of the copy runs for it. The card that chooses the background lists them beside the original's, so that
//! the one that was and the one that is stand in the same card; they are looked at and chosen from there, and choosing one does not use it: the copy is still a plugin of its own, and turning it on is the review.

use super::Places;
use super::record;
use super::verdict::{self, Verdict};
use crate::plugin_host;
use crate::plugin_scenes::{self, SceneData};

/// Which of the ids that the settings turn on (`on`) have their scenes in the list of the window already. A plugin that is no copy is as it always was. A copy gives its scenes only as it stands in
/// its folder when the person turned it on (`plugin_scenes::scenes_in_kept` asks for the approval of the files): one that an agent changed afterwards waits for the review again and the list gives
/// none of it, so it is not one of them, and what the agent changed is there to be looked at as it is for a copy that is off.
pub(crate) fn listed(places: &Places, on: &[String]) -> Vec<String> {
    let copies: Vec<String> = record::all(&places.data_dir).into_iter().map(|session| session.copy).collect();
    let approvals = plugin_host::ApprovalStore::load(&places.data_dir);
    on.iter()
        .filter(|id| {
            if !copies.contains(id) {
                return true;
            }
            let plugin = plugin_host::discover_one(id, &places.plugins_dir.join(id));
            approvals.is_approved(id, plugin.manifest_sha256.as_deref(), plugin.run_sha256.as_deref())
        })
        .cloned()
        .collect()
}

/// The scenes to show now, for every copy that has a note, is not listed (`turned_on` are the ids whose scenes the list has already: `listed`) and has changed its look.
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
