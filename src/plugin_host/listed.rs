//! What the yes of a window may approve. A window asks a person on the words of the list that the host last gave it, so its turn-on is for the plugin as the host looked at it then: a folder whose
//! manifest, or whose program (the files that its `run` names), was written again since is not approved on that yes, whatever the card said. The host looks again at once, so that every window is told what
//! is there now and the person is asked on that (`refused_for` is how a window reads the refusal, to put its card up again). The command line has no list: it reads the folder itself and holds it to
//! what it read (`plugin_cmd`, `changed_since_read`).

/// The two digests that a look at the folder of a plugin comes to (`DiscoveredPlugin`): of its manifest and of its program, none where there is nothing to hash.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Look<'a> {
    pub manifest: Option<&'a str>,
    pub run: Option<&'a str>,
}

/// The words of a refusal before and after the name of the plugin. A window reads the name back from them (`refused_for`), so they are kept in one place.
const REFUSED_BEFORE: &str = "plugin `";
const REFUSED_AFTER: &str = "` changed since you looked at it, so it was not turned on: look at it again";

/// The words that refuse a window's turn-on of `id` when its folder is not as it was listed (`listed`) and is as `now` finds it, and none when it is.
pub(super) fn refusal(id: &str, listed: Look<'_>, now: Look<'_>) -> Option<String> {
    (listed != now).then(|| format!("{REFUSED_BEFORE}{id}{REFUSED_AFTER}"))
}

/// The plugin that `message` says was not turned on because it changed since the window looked at it (the words of `refusal`), and none for any other message.
pub(super) fn refused_for(message: &str) -> Option<&str> {
    message.strip_prefix(REFUSED_BEFORE)?.strip_suffix(REFUSED_AFTER).filter(|id| !id.is_empty())
}
