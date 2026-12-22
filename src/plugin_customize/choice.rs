//! What the person's choice of a Thread background becomes while a copy is tried, kept, left or goes bad. The choice that stood before the copy was made is in the copy's note, and it is
//! written back only when the scene that the choice points at is of a copy that cannot give it any more. Looking at a copy, and leaving it, write nothing.

use super::Places;
use super::record::Session;
use crate::config::ThreadBackground;
use crate::{plugin_host, plugin_scenes};

/// Whether `background` is a scene of the plugin `copy`.
pub(crate) fn points_at(background: &ThreadBackground, copy: &str) -> bool {
    matches!(background, ThreadBackground::Scene(key) if plugin_scenes::parse_key(key).is_some_and(|(plugin, _)| plugin == copy))
}

/// The choice that Return to original gives back: what the person had when the copy was made (the plain default where the note's word is no setting that is known).
pub(crate) fn original(session: &Session) -> ThreadBackground {
    ThreadBackground::from_word(&session.background).unwrap_or_default()
}

/// What the choice `now` becomes when the copy is no good as it stands (it does not read, a scene is left out, it is gone): the choice from before, so that the Thread is not left on a scene that
/// nothing draws. None where nothing is to be done: the choice does not point at the copy, or the copy is good.
pub(crate) fn after_failure(session: &Session, now: &ThreadBackground, good: bool) -> Option<ThreadBackground> {
    (!good && points_at(now, &session.copy)).then(|| original(session))
}

/// Whether the copy gives the scene `scene` as it stands in its folder: its manifest reads and the window reads the scene. A scene of the copy that is broken beside this one does not matter to it.
fn serves(places: &Places, session: &Session, scene: &str) -> bool {
    let dir = places.plugins_dir.join(&session.copy);
    let Ok(manifest) = plugin_host::discover_one(&session.copy, &dir).manifest else { return false };
    plugin_scenes::read_pack(&manifest, &dir).scenes.iter().any(|one| one.id == scene)
}

/// What the choice `now` becomes where it is on a scene of the copy and the copy no longer gives that scene (it does not read, the scene is left out or cannot be drawn, or the copy is gone): the choice
/// from before. None for any other choice, which is the person's, and for a copy that still gives the scene.
pub(crate) fn mend(places: &Places, session: &Session, now: &ThreadBackground) -> Option<ThreadBackground> {
    let ThreadBackground::Scene(key) = now else { return None };
    let (plugin, scene) = plugin_scenes::parse_key(key)?;
    if plugin != session.copy {
        return None;
    }
    after_failure(session, now, serves(places, session, scene))
}

/// Where the choice `now` ends up once every copy that it was left on has been let go of: the choice from before (`mend`), and, where that is a scene of another copy that cannot give it either (two
/// copies were made one after the other, the second while the first one's scene was the choice), the choice from before that one, and so on. The ids of the copies that were left, the one the person
/// saw first being first. Each copy is looked at once, so notes that point at one another cannot go round: where they lead back to the choice that began it there is nothing to write. None where
/// nothing is to be done.
pub(crate) fn settle(places: &Places, sessions: &[Session], now: &ThreadBackground) -> Option<(ThreadBackground, Vec<String>)> {
    let mut choice = now.clone();
    let mut left: Vec<String> = Vec::new();
    loop {
        let next = sessions
            .iter()
            .filter(|session| !left.contains(&session.copy))
            .find_map(|session| mend(places, session, &choice).map(|back| (session.copy.clone(), back)));
        let Some((copy, back)) = next else { break };
        left.push(copy);
        choice = back;
    }
    (!left.is_empty() && choice != *now).then_some((choice, left))
}
