//! What a person is shown about a plugin before it is turned on: where it came from, which version it is and what it says it uses, and which plugins still wait for that look.
//!
//! A plugin that was installed is not on. It stays off until the person has seen these words and said yes on the card that asks (`plugins_page::plugin_confirmation`), and a plugin that changed since
//! it was turned on asks again. Every word here is the plugin's own or the record of its install, never Cursio's finding: what a plugin declares is its word and only `places` is kept by the host
//! (`plugin_host::needs`), a place that no record names is said to be unrecorded, and a manifest with no `capabilities` at all is told apart from one that says it uses nothing.

use crate::plugin_proto::{PluginKind, PluginStatus, PluginSummary};

/// What a plugin holds that runs: the three things that the card that turns it on, and the lines of its row, say apart. The warning that code carries is for code, and a plugin that is only scenes has none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Holds {
    /// A program of its own, which is started on the computer that hosts it, with the access of the person's account.
    Program,
    /// Luau code, which runs inside the window and starts no program.
    Luau,
    /// Scenes that the window reads and draws itself: no program and no code, so nothing of it runs.
    Nothing,
}

impl Holds {
    /// What a plugin holds, from what the list says of it. Only a plugin that is said to be data only holds nothing, so a server that does not say (an older one) gets the warning that code gets, and a package
    /// of scenes with code too is the code it has: a plugin of kind Luau is Luau whatever else is claimed of it.
    pub(super) fn of(plugin: &PluginSummary) -> Holds {
        if plugin.kind == PluginKind::Luau {
            Holds::Luau
        } else if plugin.data_only {
            Holds::Nothing
        } else {
            Holds::Program
        }
    }

    /// The card's words that the plugin changed since it was turned on, by what of it a turn-on pins: a program and its manifest, code and its manifest, and for scenes the manifest alone.
    pub(super) fn changed(self) -> &'static str {
        match self {
            Holds::Program => tr!("Its manifest or its program changed since you turned it on."),
            Holds::Luau => tr!("Its manifest or its code changed since you turned it on."),
            Holds::Nothing => tr!("Its manifest changed since you turned it on."),
        }
    }

    /// The same for the detail of a row, which says what to do about it too. Luau code is not built, and nor are scenes, so there is no build to blame for it.
    pub(super) fn changed_in_a_row(self) -> &'static str {
        match self {
            Holds::Program => tr!("Its manifest or its program changed since you turned it on (a new build changes the program). Turn it on again to approve the change."),
            Holds::Luau => tr!("Its manifest or its code changed since you turned it on. Turn it on again to approve the change."),
            Holds::Nothing => tr!("Its manifest changed since you turned it on. Turn it on again to approve the change."),
        }
    }

    /// The places of the window that the plugin may fill once it declares `places`, as the words that say them: every place for code, and for scenes only the ones that its manifest fills, since it
    /// has no code that could fill the others (`places::words_of_places`).
    pub(super) fn places(self) -> Vec<&'static str> {
        crate::plugin_host::places::words_of_places(self == Holds::Nothing)
    }

    /// Where the code of the plugin runs, as the word that a script reads on the page's report (not the card's sentence): none for scenes, the window for Luau, and no word for a program, whose card says what it always did.
    pub(super) fn runs(self) -> Option<&'static str> {
        match self {
            Holds::Program => None,
            Holds::Luau => Some("window"),
            Holds::Nothing => Some("none"),
        }
    }
}

/// Where a plugin came from, as far as anything recorded it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Origin {
    /// Its folder is the app's own.
    Included,
    /// The record that an install writes names the place: `short` is the label of a line under a name, `whole` what the card says (`URL at REV`). Neither carries a password or a token (`plugin_proto`).
    Recorded { short: String, whole: String },
    /// No record names a place: the folder was put there by hand, or by an install that kept none.
    NotRecorded,
}

impl Origin {
    pub(super) fn of(plugin: &PluginSummary) -> Origin {
        if plugin.included {
            return Origin::Included;
        }
        let clean = |text: &Option<String>| text.as_deref().map(str::trim).filter(|text| !text.is_empty()).map(str::to_string);
        match (clean(&plugin.source), clean(&plugin.came_from)) {
            (None, None) => Origin::NotRecorded,
            (short, whole) => {
                let shorter = short.clone().or_else(|| whole.clone()).unwrap_or_default();
                let fuller = whole.or(short).unwrap_or_default();
                Origin::Recorded { short: shorter, whole: fuller }
            }
        }
    }

    /// The words of a line under a name.
    pub(super) fn in_a_row(&self) -> String {
        match self {
            Origin::Included => tr!("Comes with Cursio").to_string(),
            Origin::Recorded { short, .. } => short.clone(),
            Origin::NotRecorded => tr!("Source not recorded").to_string(),
        }
    }

    /// The place that the card says after `From`, where one is recorded.
    pub(super) fn recorded(&self) -> Option<&str> {
        match self {
            Origin::Recorded { whole, .. } => Some(whole),
            Origin::Included | Origin::NotRecorded => None,
        }
    }
}

/// What a plugin says it uses. It is the plugin's word: nothing but `places` is checked by the host.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Access {
    /// The manifest has no `capabilities` at all (or the server does not say): the plugin says nothing.
    NotStated,
    /// `capabilities = []`: the plugin says that it uses nothing.
    Nothing,
    /// The words it declares, each once, in the order it wrote them.
    Declared(Vec<String>),
}

impl Access {
    pub(super) fn of(plugin: &PluginSummary) -> Access {
        if !plugin.capabilities.is_empty() {
            Access::Declared(plugin.capabilities.clone())
        } else if plugin.declares_said {
            Access::Nothing
        } else {
            Access::NotStated
        }
    }

    /// What it declares, as the word that stands after `Declares:`.
    fn said(&self) -> String {
        match self {
            Access::Declared(words) => words.join(", "),
            Access::Nothing => tr!("nothing").to_string(),
            Access::NotStated => tr!("not stated").to_string(),
        }
    }

    /// The line of a row: `Declares: panes.read, ui.panel`, `Declares: nothing` or `Declares: not stated`.
    pub(super) fn in_a_row(&self) -> String {
        tr_f!("Declares: {}", self.said())
    }

    /// The words that stand after a line that says nothing or does not say, in quieter ink: that it is the plugin's word and not kept, or that the manifest has no list.
    pub(super) fn aside(&self) -> Option<&'static str> {
        match self {
            Access::Declared(_) => None,
            Access::Nothing => Some(tr!(crate::plugin_host::needs::NOT_ENFORCED)),
            Access::NotStated => Some(tr!("its manifest does not say")),
        }
    }

    /// The lines of a card for the plugin that declares no word: `declared_lines` says the words that it does, and has nothing for a plugin that does not.
    pub(super) fn bare(&self) -> Option<String> {
        matches!(self, Access::Nothing | Access::NotStated).then(|| self.in_a_row())
    }
}

/// Whether the plugin waits for a look before it can run: it is off and was never approved, or it was on and what it is has changed since (`NeedsApproval`). A plugin that comes with Cursio asks nothing (`plugin_flip`),
/// one that this Cursio will not turn on has no way to ask, and one that cannot be read or is held by safe mode has nothing to look at.
pub(super) fn needs_review(plugin: &PluginSummary) -> bool {
    if plugin.included || plugin.cannot_turn_on.is_some() {
        return false;
    }
    match plugin.status {
        PluginStatus::NeedsApproval => true,
        PluginStatus::Off => !plugin.approved,
        PluginStatus::Running | PluginStatus::Building | PluginStatus::Failed(_) | PluginStatus::Invalid(_) | PluginStatus::SafeMode => false,
    }
}

/// The line under the name of a plugin that waits for a look: that it is not on, where it came from and what it says it uses, so that the two things to know before a yes are in sight without a press.
pub(super) fn row_hint(plugin: &PluginSummary) -> String {
    let parts = [tr!("Not turned on").to_string(), Origin::of(plugin).in_a_row(), Access::of(plugin).in_a_row()];
    parts.join(" \u{b7} ")
}

/// What the card that asks shows of a plugin. The card is for these words: when the list that comes next says other ones, what the person was shown is not what is there, and the card is put away
/// so that the next yes is for what is shown (`SettingsView::set_plugins`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Facts {
    version: String,
    origin: Origin,
    access: Access,
    build: Option<String>,
    holds: Holds,
    checks_turns: bool,
    changed: bool,
}

impl Facts {
    pub(super) fn of(plugin: &PluginSummary) -> Facts {
        Facts {
            version: plugin.version.clone(),
            origin: Origin::of(plugin),
            access: Access::of(plugin),
            build: plugin.build_words.clone(),
            holds: Holds::of(plugin),
            checks_turns: plugin.checks_turns,
            changed: matches!(plugin.status, PluginStatus::NeedsApproval),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plugin(status: PluginStatus, approved: bool) -> PluginSummary {
        PluginSummary { id: "demo".into(), name: "Demo".into(), status, approved, ..Default::default() }
    }

    /// Only a plugin that is off and never approved, or one that changed since it was approved, waits for a look.
    #[test]
    fn a_plugin_waits_for_a_look_only_when_it_is_new_or_changed() {
        assert!(needs_review(&plugin(PluginStatus::Off, false)), "an install that was never turned on");
        assert!(needs_review(&plugin(PluginStatus::NeedsApproval, false)), "a plugin that changed since it was turned on");
        assert!(!needs_review(&plugin(PluginStatus::Off, true)), "one that was approved and turned off asks no more than it did");
        for status in [PluginStatus::Running, PluginStatus::Building, PluginStatus::Failed("exited".into()), PluginStatus::Invalid("no id".into()), PluginStatus::SafeMode] {
            assert!(!needs_review(&plugin(status.clone(), false)), "{status:?}");
        }
        let included = PluginSummary { included: true, ..plugin(PluginStatus::Off, false) };
        assert!(!needs_review(&included), "a plugin that comes with Cursio is turned on at once");
        let refused = PluginSummary { cannot_turn_on: Some("needs a newer Cursio".into()), ..plugin(PluginStatus::Off, false) };
        assert!(!needs_review(&refused), "a plugin that this Cursio will not turn on has nothing to review");
    }

    /// A list that says nothing is not a list that says `[]`.
    #[test]
    fn a_manifest_that_says_nothing_is_told_apart_from_one_that_says_it_uses_nothing() {
        let said_none = PluginSummary { declares_said: true, ..plugin(PluginStatus::Off, false) };
        assert_eq!((Access::of(&plugin(PluginStatus::Off, false)), Access::of(&said_none)), (Access::NotStated, Access::Nothing));
        let words = PluginSummary { capabilities: vec!["panes.read".into(), "places".into()], ..plugin(PluginStatus::Off, false) };
        assert_eq!(Access::of(&words), Access::Declared(vec!["panes.read".into(), "places".into()]), "words that are named say it without the flag");
        // The two that say little get a line of the card; the one that names words has the lines that `declared_lines` makes.
        assert!(Access::of(&said_none).bare().is_some() && Access::of(&plugin(PluginStatus::Off, false)).bare().is_some() && Access::of(&words).bare().is_none());
        assert_eq!(Access::of(&said_none).in_a_row(), "Declares: nothing");
        assert_eq!(Access::of(&plugin(PluginStatus::Off, false)).in_a_row(), "Declares: not stated");
        assert_eq!(Access::of(&words).in_a_row(), "Declares: panes.read, places");
    }

    /// Where a plugin came from is the record of its install, kept short for a row and whole for the card, and never made up where there is none.
    #[test]
    fn the_place_of_a_plugin_is_what_its_install_recorded_and_nothing_where_none_did() {
        assert_eq!(Origin::of(&plugin(PluginStatus::Off, false)), Origin::NotRecorded);
        let blank = PluginSummary { source: Some("  ".into()), came_from: Some(String::new()), ..plugin(PluginStatus::Off, false) };
        assert_eq!(Origin::of(&blank), Origin::NotRecorded, "words with nothing in them name no place");
        let both = PluginSummary { source: Some("acme/tool @ 0123456".into()), came_from: Some("https://github.com/acme/tool.git at 0123456".into()), ..plugin(PluginStatus::Off, false) };
        let origin = Origin::of(&both);
        assert_eq!(origin.in_a_row(), "acme/tool @ 0123456");
        assert_eq!(origin.recorded(), Some("https://github.com/acme/tool.git at 0123456"));
        let only_label = PluginSummary { source: Some("acme/tool".into()), ..plugin(PluginStatus::Off, false) };
        assert_eq!((Origin::of(&only_label).in_a_row(), Origin::of(&only_label).recorded().map(str::to_string)), ("acme/tool".to_string(), Some("acme/tool".to_string())));
        let shipped = PluginSummary { included: true, source: Some("acme/tool".into()), ..plugin(PluginStatus::Off, false) };
        assert_eq!((Origin::of(&shipped), Origin::of(&shipped).recorded()), (Origin::Included, None), "the folder of the app is the place, whatever a record says");
        assert_eq!(Origin::of(&plugin(PluginStatus::Off, false)).in_a_row(), "Source not recorded");
    }

    /// The line of a plugin that waits says that it is not on, where it is from and what it declares, each in its own words and none made up.
    #[test]
    fn the_line_of_a_plugin_that_waits_says_that_it_is_not_on_where_it_is_from_and_what_it_declares() {
        let from_a_place = PluginSummary {
            source: Some("acme/tool @ 0123456".into()),
            capabilities: vec!["panes.read".into()],
            declares_said: true,
            ..plugin(PluginStatus::Off, false)
        };
        assert_eq!(row_hint(&from_a_place), "Not turned on \u{b7} acme/tool @ 0123456 \u{b7} Declares: panes.read");
        assert_eq!(row_hint(&plugin(PluginStatus::Off, false)), "Not turned on \u{b7} Source not recorded \u{b7} Declares: not stated");
    }

    /// What the card shows is the set of words that a change of them puts the card away for: a plugin that only runs differently (its pid, its failures) is not a change.
    #[test]
    fn the_facts_of_a_card_change_with_what_it_shows_and_with_nothing_else() {
        let before = PluginSummary { version: "1.0.0".into(), capabilities: vec!["panes.read".into()], ..plugin(PluginStatus::Off, false) };
        assert_eq!(Facts::of(&before), Facts::of(&PluginSummary { pid: Some(7), failures: 3, description: "other words".into(), ..before.clone() }));
        for changed in [
            PluginSummary { version: "1.0.1".into(), ..before.clone() },
            PluginSummary { capabilities: vec!["panes.read".into(), "places".into()], ..before.clone() },
            PluginSummary { source: Some("elsewhere/tool".into()), ..before.clone() },
            PluginSummary { build_words: Some("make".into()), ..before.clone() },
            PluginSummary { checks_turns: true, ..before.clone() },
            PluginSummary { status: PluginStatus::NeedsApproval, ..before.clone() },
            PluginSummary { kind: crate::plugin_proto::PluginKind::Luau, ..before.clone() },
            PluginSummary { data_only: true, ..before.clone() },
            PluginSummary { capabilities: Vec::new(), declares_said: true, ..before.clone() },
        ] {
            assert_ne!(Facts::of(&before), Facts::of(&changed), "{changed:?}");
        }
    }

    /// What a plugin holds that runs is told from what the list says: only a plugin that is said to be data only holds nothing, a plugin of kind Luau is Luau whatever else is claimed (a package of scenes
    /// with code is told by its code), and one that is said to be neither is a program, which is what a server that does not say gives.
    #[test]
    fn what_a_plugin_holds_is_told_by_what_the_list_says_and_a_plugin_that_is_not_said_to_be_data_only_gets_the_warning_of_code() {
        let program = plugin(PluginStatus::Off, false);
        assert_eq!(Holds::of(&program), Holds::Program, "a plugin that is not said to be anything else, and a server that does not say, give a program");
        assert_eq!(Holds::of(&PluginSummary { data_only: true, ..program.clone() }), Holds::Nothing);
        assert_eq!(Holds::of(&PluginSummary { kind: PluginKind::Luau, ..program.clone() }), Holds::Luau);
        assert_eq!(Holds::of(&PluginSummary { kind: PluginKind::Luau, data_only: true, ..program.clone() }), Holds::Luau, "when a list claims both, the code is what counts");
    }

    /// The words that say a plugin changed are for what it holds: a plugin of scenes has no program and no code to say changed, and a program and code keep the words that each had.
    #[test]
    fn the_words_of_a_change_say_only_what_the_plugin_holds() {
        let kinds = [Holds::Program, Holds::Luau, Holds::Nothing];
        let (card, row): (Vec<&str>, Vec<&str>) = kinds.iter().map(|holds| (holds.changed(), holds.changed_in_a_row())).unzip();
        for words in [&card, &row] {
            assert!(words[0] != words[1] && words[1] != words[2] && words[0] != words[2], "each kind says its own: {words:?}");
        }
        for words in [card[2], row[2]] {
            assert!(!words.contains("program") && !words.contains("code"), "scenes have neither to say changed: {words}");
        }
        assert!(card[0].contains("program") && row[0].contains("program") && card[1].contains("code") && row[1].contains("code"), "{card:?} {row:?}");
    }

    /// Scenes are told only the places that their manifest fills, as they have no code to fill the others with; code, of either kind, is told every place.
    #[test]
    fn scenes_are_told_fewer_places_than_code_and_code_of_either_kind_all_of_them() {
        let all = Holds::Program.places();
        let ground = Holds::Nothing.places();
        assert_eq!(Holds::Luau.places(), all, "Luau code may fill every place that a program may");
        assert!(!ground.is_empty() && ground.len() < all.len() && ground.iter().all(|place| all.contains(place)), "scenes get some of them and no other: {ground:?} of {all:?}");
    }

    /// The word that a script reads for where the code runs: the window for Luau, none for scenes, and none said for a program, whose card is what it always was.
    #[test]
    fn a_script_reads_where_the_code_runs() {
        assert_eq!((Holds::Program.runs(), Holds::Luau.runs(), Holds::Nothing.runs()), (None, Some("window"), Some("none")));
    }

    /// A plugin of scenes asks for a look as any other does: it waits off until it is looked at, and one that changed since it was turned on waits again, so that the file check of a turn-on is kept.
    #[test]
    fn a_plugin_of_scenes_waits_for_a_look_like_any_other_and_asks_again_when_it_changed() {
        let theme = |status, approved| PluginSummary { data_only: true, ..plugin(status, approved) };
        assert!(needs_review(&theme(PluginStatus::Off, false)), "an import that was never turned on");
        assert!(needs_review(&theme(PluginStatus::NeedsApproval, true)), "a manifest that changed since it was turned on");
        assert!(!needs_review(&theme(PluginStatus::Off, true)), "one that was approved asks no more than it did");
        assert_ne!(Facts::of(&theme(PluginStatus::Off, false)), Facts::of(&theme(PluginStatus::NeedsApproval, false)), "the card that was read for an unchanged plugin is put away when it has changed");
    }
}
