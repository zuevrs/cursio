//! What the yes of a window may approve. A window asks a person on the words of the list that the host last gave it, so its turn-on is for the plugin as the host looked at it then: a folder whose
//! manifest, or whose program (the files that its `run` names), was written again since is not approved on that yes, whatever the card said. The host looks again at once, so that every window is told what
//! is there now and the person is asked on that (`refused_for` is how a window reads the refusal, to put its card up again). The command line has no list: it reads the folder itself and holds it to
//! what it read (`plugin_cmd`, `changed_since_read`).
//!
//! The last list is the host's own memory, and every look of the host replaces it, the one that a refusal makes too. A yes that is held to it alone is refused once for a folder that was written again and is
//! accepted when it is pressed again, by a person who has read nothing of the new files. So a yes that can say what it was given for says it: the pin of the folder that the person was shown (`Look::pin`,
//! `PluginSummary::pin`) goes back with the yes (`Request::PluginSetEnabled`, `reviewed`), and the host compares it with the folder as it is when the yes comes, whatever it listed in between. The refusal has
//! the same words either way, so that a window puts its card up again from what is there now, and a yes that sends no pin (an older Cursio's) is held to the last list as before.

/// The two digests that a look at the folder of a plugin comes to (`DiscoveredPlugin`): of its manifest and of its program, none where there is nothing to hash.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Look<'a> {
    pub manifest: Option<&'a str>,
    pub run: Option<&'a str>,
}

impl Look<'_> {
    /// The look as one word, which whoever shows the plugin to a person keeps and gives back with the person's yes (`refusal_of_pin`). None where the manifest was not read: nothing is turned on from a folder
    /// that has none, and a word that says nothing of it would hold a yes to nothing. A program that is not there is part of the word (it ends at the colon), so one that comes later is a change.
    pub(super) fn pin(self) -> Option<String> {
        Some(format!("{}:{}", self.manifest?, self.run.unwrap_or_default()))
    }
}

/// The words of a refusal before and after the name of the plugin. A window reads the name back from them (`refused_for`), so they are kept in one place.
const REFUSED_BEFORE: &str = "plugin `";
const REFUSED_AFTER: &str = "` changed since you looked at it, so it was not turned on: look at it again";

fn refused(id: &str) -> String {
    format!("{REFUSED_BEFORE}{id}{REFUSED_AFTER}")
}

/// The words that refuse a window's turn-on of `id` when its folder is not as it was listed (`listed`) and is as `now` finds it, and none when it is.
pub(super) fn refusal(id: &str, listed: Look<'_>, now: Look<'_>) -> Option<String> {
    (listed != now).then(|| refused(id))
}

/// The words that refuse a turn-on of `id` that says what it was given for (`reviewed`, a word that `Look::pin` made when the person was shown the plugin) when the folder is not that one as `now` finds it, and
/// none when it is. They are the words of `refusal`: a window that reads them puts its card up again, from the list that the look the host makes at once gives it.
pub(super) fn refusal_of_pin(id: &str, reviewed: &str, now: Look<'_>) -> Option<String> {
    (now.pin().as_deref() != Some(reviewed)).then(|| refused(id))
}

/// The plugin that `message` says was not turned on because it changed since the window looked at it (the words of `refusal`), and none for any other message.
pub(super) fn refused_for(message: &str) -> Option<&str> {
    message.strip_prefix(REFUSED_BEFORE)?.strip_suffix(REFUSED_AFTER).filter(|id| !id.is_empty())
}
