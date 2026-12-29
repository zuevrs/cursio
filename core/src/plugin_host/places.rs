//! The places of the window that a plugin may fill, said ONCE (b2702, b2703): one row for each place, with how a plugin fills it, the shape of what it gives, the limits that hold it and the
//! permission that it must have declared.
//!
//! A place is somewhere in the window that shows what a plugin GAVE (a chip, a line, an item of a menu, a scene) and never what a plugin drew or computed: the data is read and checked by the
//! host or by the window and the plugin's program has no part in how it looks. A place that a call fills says which keys of the data it draws and which it needs (`Take`, `Place::fit`), so
//! that a line with a picture or an item with no command is refused where the plugin can read why. This table is what the host checks a plugin against at each `ui.place.set` and at each read of a plugin's scenes, the Turn on card
//! and `cursio plugin enable` say the places from it, and `docs/plugins.md` is written from the same rows (`luau_host/guide_tests.rs` pins the page against them; Settings has no page of its own
//! for them), so that no place can be filled without being said, checked and documented (`places_guard_tests` pins that every place the host takes has its row, and that every row is one that the host takes).
//!
//! The permission is the first word of `capabilities` that Cursio keeps and does not only show: a plugin that did not write `capabilities = ["places"]` in its `plugin.toml` is refused
//! with `permission_denied` (`Denied`). The manifest's bytes are what the person approved at the turn-on, so a plugin cannot give itself the word later without being turned on again.
//!
//! The `what` of a row is the window's words (`tr_const!` marks it, and the card and the page ask for it through `tr!`); this module has no window and says it in English. The shape, the rule and the limits
//! of a row are built for the tests alone, so no translation of them is kept.

use super::*;
use crate::plugin_proto::{ERR_PERMISSION_DENIED, PLACE_COMPOSER_LINE, PLACE_PANE_CHIP, PLACE_PANE_MENU, PLACE_THREAD_BACKGROUND, PlaceSpec};
// What only the limits of a row name: they are built for the tests alone, so these are too.
#[cfg(test)]
use crate::plugin_proto::{
    MAX_BACKGROUNDS, MAX_BACKGROUND_LAYERS, MAX_BACKGROUND_NAME, MAX_LAYER_DEPTH, MAX_PARALLAX, MAX_PICTURE_BYTES, MAX_PICTURE_PATH, MAX_PLACE_NAME, MAX_PLACE_TIP, MAX_PLACE_WORDS, MAX_SCENE_BYTES, picture,
};

/// The word of `capabilities` that lets a plugin fill the places of the table.
pub const PERMISSION: &str = "places";

/// How a plugin fills a place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fill {
    /// With `ui.place.set` from its program.
    Call,
    /// With a table of its manifest (the name is written as it is in `plugin.toml`): the window reads it from the plugin's own folder, and no program of the plugin runs for it.
    Manifest(&'static str),
}

/// A number that a limit holds, and what it counts: the docs say it in words (it is a typed number here, so that it cannot differ from the constant that the host holds). Built for the tests
/// alone, as the limits are: the host checks a plugin against the constants themselves, and no build of the program reads this. The table of limits of `docs/plugins.md` is read from it (`said`).
#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Amount {
    /// So many things.
    Count(u64),
    /// So many in each second.
    PerSecond(u64),
    /// So many letters of a text.
    Letters(u64),
    /// So many bytes (of a path).
    Bytes(u64),
    /// So many mebibytes.
    MiB(u64),
    /// So many megapixels, of 2^20 pixels each as the host counts them (`picture::MOST_PIXELS`).
    Mpx(u64),
    /// From none to this, in steps.
    Steps(f32),
    /// So many points, at the most, on one axis.
    Points(f32),
}

#[cfg(test)]
impl Amount {
    /// The amount as the guide page writes it in a row of its table of limits (`luau_host/guide_tests.rs` builds each row of a place's limits from this): the number, and what it counts where the
    /// row does not say that already.
    pub fn said(self) -> String {
        match self {
            Amount::Count(count) => count.to_string(),
            Amount::PerSecond(count) => format!("{count} a second"),
            Amount::Letters(count) => format!("{count} letters"),
            Amount::Bytes(count) => format!("{count} bytes"),
            Amount::MiB(count) => format!("{count} MiB"),
            Amount::Mpx(count) => format!("{count} megapixels"),
            Amount::Steps(most) => format!("0 to {most}"),
            Amount::Points(most) => format!("{most} points"),
        }
    }
}

/// One limit of a place: what is held (a plain noun phrase) and how much. Built for the tests alone, like `Amount`.
#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Limit {
    pub what: &'static str,
    pub amount: Amount,
}

/// One key of the `data` of `ui.place.set`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Text,
    Icon,
    Tone,
    Command,
    Tip,
    Picture,
}

impl Key {
    /// Every key there is, in the order that a shape lists them.
    pub const ALL: [Key; 6] = [Key::Text, Key::Icon, Key::Tone, Key::Command, Key::Tip, Key::Picture];

    /// The name that a plugin writes.
    pub fn name(self) -> &'static str {
        match self {
            Key::Text => "text",
            Key::Icon => "icon",
            Key::Tone => "tone",
            Key::Command => "command",
            Key::Tip => "tip",
            Key::Picture => "picture",
        }
    }

    /// Whether `spec` gives the key a value: words that are not empty, a tone, a command, a picture.
    pub fn is_given(self, spec: &PlaceSpec) -> bool {
        match self {
            Key::Text => !spec.text.is_empty(),
            Key::Icon => !spec.icon.is_empty(),
            Key::Tone => spec.tone.is_some(),
            Key::Command => spec.command.is_some(),
            Key::Tip => !spec.tip.is_empty(),
            Key::Picture => spec.picture.is_some(),
        }
    }
}

/// What the data of a place must have at the least.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Needs {
    /// Every one of these keys.
    All(&'static [Key]),
    /// At least one of these keys.
    OneOf(&'static [Key]),
}

/// What a place that `ui.place.set` fills takes of `data`: the keys that it draws, the least that it needs, and the sentence that says what is missing. A key that is given and is not
/// among `keys` is refused, so that a plugin is never told that something was shown which the place does not draw (`Place::fit`).
#[derive(Clone, Copy, Debug)]
pub struct Take {
    pub keys: &'static [Key],
    pub needs: Needs,
    /// What the place has, in the words that a plugin's author reads when data lacks it: English, as every answer of the host is.
    pub lacks: &'static str,
}

impl Take {
    /// What a place that no call fills takes: nothing.
    pub const NOTHING: Take = Take { keys: &[], needs: Needs::All(&[]), lacks: "" };
}

/// One place of the window that a plugin may fill. The shape, the rule and the limits are what `docs/plugins.md` says of it and what the guard tests read; the window no longer shows them, so
/// they are built for the tests alone.
#[derive(Clone, Copy)]
pub struct Place {
    /// Its name in `ui.place.set` and in the page: lower case, with a dot between the part of the window and the thing in it.
    pub id: &'static str,
    /// What it is, as a noun phrase that both a sentence and a title may begin with (`the ground behind an empty Thread`).
    pub what: &'static str,
    pub fill: Fill,
    /// The shape of the data, as a plugin writes it: code, which is said as it is in every language.
    #[cfg(test)]
    pub shape: &'static str,
    /// What a call may give it: the keys, the least, and the words for what is missing. The shape is written from it by hand and `places_guard_tests` pins that the two agree.
    pub take: Take,
    /// What the shape cannot say, in one sentence.
    #[cfg(test)]
    pub rule: &'static str,
    /// What holds it, from the constants that the host holds.
    #[cfg(test)]
    pub limits: fn() -> Vec<Limit>,
    /// The word of `capabilities` a plugin must have declared to fill it.
    pub permission: &'static str,
}

/// The ground behind an empty Thread: scenes of the plugin's `[[backgrounds]]` (b2697).
pub const BACKGROUND: Place = Place {
    id: PLACE_THREAD_BACKGROUND,
    what: tr_const!("the ground behind an empty Thread"),
    fill: Fill::Manifest("[[backgrounds]]"),
    #[cfg(test)]
    shape: "{ id, name, layers = [{ picture, depth, opacity?, bleed?, motion? }], parallax = { x, y }, reduced_motion, dark?, twin?, shader? }",
    take: Take::NOTHING,
    #[cfg(test)]
    rule: tr_const!("A scene is whole or it is left out, and its pictures are files of the plugin's own folder."),
    #[cfg(test)]
    limits: background_limits,
    permission: PERMISSION,
};

/// The chip next to the title of a pane's head (b2701).
pub const PANE_CHIP: Place = Place {
    id: PLACE_PANE_CHIP,
    what: tr_const!("a chip by the title of each pane's head"),
    fill: Fill::Call,
    #[cfg(test)]
    shape: "{ text?, icon?, tone?, command?, tip?, picture? }",
    take: Take {
        keys: &[Key::Text, Key::Icon, Key::Tone, Key::Command, Key::Tip, Key::Picture],
        needs: Needs::OneOf(&[Key::Text, Key::Icon, Key::Picture]),
        lacks: "a chip has `text`, an `icon` or a `picture`",
    },
    #[cfg(test)]
    rule: tr_const!("It has at least one of text, icon and picture, and a picture is a file of the plugin's own folder or its bytes, never an address."),
    #[cfg(test)]
    limits: chip_limits,
    permission: PERMISSION,
};

/// The line under the field of a Thread (b2607): one quiet line of words in the strip where the Thread keeps what it says about itself, never a picture.
pub const COMPOSER_LINE: Place = Place {
    id: PLACE_COMPOSER_LINE,
    what: tr_const!("a line under the field of each Thread"),
    fill: Fill::Call,
    #[cfg(test)]
    shape: "{ text, icon?, tone?, command?, tip? }",
    take: Take {
        keys: &[Key::Text, Key::Icon, Key::Tone, Key::Command, Key::Tip],
        needs: Needs::All(&[Key::Text]),
        lacks: "a line has `text`",
    },
    #[cfg(test)]
    rule: tr_const!("It is one line of words with no picture; a press on it runs the plugin's own command for the pane, and a Thread with nothing said in it shows none."),
    #[cfg(test)]
    limits: line_limits,
    permission: PERMISSION,
};

/// An item in the menu of a pane's head (b2607): the words of a row and the command that a press on it runs for the pane.
pub const PANE_MENU: Place = Place {
    id: PLACE_PANE_MENU,
    what: tr_const!("an item in the menu of each pane's head"),
    fill: Fill::Call,
    #[cfg(test)]
    shape: "{ text, command }",
    take: Take { keys: &[Key::Text, Key::Command], needs: Needs::All(&[Key::Text, Key::Command]), lacks: "an item has `text` and a `command`" },
    #[cfg(test)]
    rule: tr_const!("It has words and the plugin's own command, which a press runs for the pane whose menu it is in."),
    #[cfg(test)]
    limits: menu_limits,
    permission: PERMISSION,
};

/// Every place there is, in the order they came: the background, the chip, the line and the menu's item; a place that comes later is added at the end.
pub static TABLE: [Place; 4] = [BACKGROUND, PANE_CHIP, COMPOSER_LINE, PANE_MENU];

// The limits of each row, said with the numbers that the host holds: built for the tests alone, as `Place::limits` is.
#[cfg(test)]
fn background_limits() -> Vec<Limit> {
    let mib = |bytes: u64| bytes >> 20;
    vec![
        Limit { what: tr_const!("Scenes of a plugin"), amount: Amount::Count(MAX_BACKGROUNDS as u64) },
        Limit { what: tr_const!("Name of a scene"), amount: Amount::Letters(MAX_BACKGROUND_NAME as u64) },
        Limit { what: tr_const!("Layers of a scene"), amount: Amount::Count(MAX_BACKGROUND_LAYERS as u64) },
        Limit { what: tr_const!("Path of a picture"), amount: Amount::Bytes(MAX_PICTURE_PATH as u64) },
        Limit { what: tr_const!("Size of a picture"), amount: Amount::MiB(mib(MAX_PICTURE_BYTES)) },
        Limit { what: tr_const!("Size of all the pictures of a scene"), amount: Amount::MiB(mib(MAX_SCENE_BYTES)) },
        Limit { what: tr_const!("Depth of a layer"), amount: Amount::Steps(MAX_LAYER_DEPTH) },
        Limit { what: tr_const!("Parallax of a scene, on each axis"), amount: Amount::Points(MAX_PARALLAX) },
    ]
}

#[cfg(test)]
fn chip_limits() -> Vec<Limit> {
    vec![
        Limit { what: tr_const!("Chips of a plugin"), amount: Amount::Count(1) },
        Limit { what: tr_const!("Changes of the chip"), amount: Amount::PerSecond(1000 / PLACE_HOLD.as_millis() as u64) },
        Limit { what: tr_const!("Words of the chip"), amount: Amount::Letters(MAX_PLACE_WORDS as u64) },
        Limit { what: tr_const!("Tip of the chip"), amount: Amount::Letters(MAX_PLACE_TIP as u64) },
        Limit { what: tr_const!("Name of an icon or a command"), amount: Amount::Letters(MAX_PLACE_NAME as u64) },
        Limit { what: tr_const!("Size of the chip's picture"), amount: Amount::MiB(MAX_PICTURE_BYTES >> 20) },
        Limit { what: tr_const!("Pixels of the chip's picture"), amount: Amount::Mpx(picture::MOST_PIXELS >> 20) },
    ]
}

#[cfg(test)]
fn line_limits() -> Vec<Limit> {
    vec![
        Limit { what: tr_const!("Lines of a plugin"), amount: Amount::Count(1) },
        Limit { what: tr_const!("Changes of the line"), amount: Amount::PerSecond(1000 / PLACE_HOLD.as_millis() as u64) },
        Limit { what: tr_const!("Words of the line"), amount: Amount::Letters(MAX_PLACE_WORDS as u64) },
        Limit { what: tr_const!("Tip of the line"), amount: Amount::Letters(MAX_PLACE_TIP as u64) },
        Limit { what: tr_const!("Name of the line's icon or command"), amount: Amount::Letters(MAX_PLACE_NAME as u64) },
    ]
}

#[cfg(test)]
fn menu_limits() -> Vec<Limit> {
    vec![
        Limit { what: tr_const!("Items of a plugin"), amount: Amount::Count(1) },
        Limit { what: tr_const!("Changes of the item"), amount: Amount::PerSecond(1000 / PLACE_HOLD.as_millis() as u64) },
        Limit { what: tr_const!("Words of the item"), amount: Amount::Letters(MAX_PLACE_WORDS as u64) },
        Limit { what: tr_const!("Name of the item's command"), amount: Amount::Letters(MAX_PLACE_NAME as u64) },
    ]
}

impl Place {
    /// The place that has this name, if there is one.
    pub fn by_id(id: &str) -> Option<&'static Place> {
        TABLE.iter().find(|place| place.id == id)
    }

    /// The places that a plugin fills with `ui.place.set`, in the order of the table.
    pub fn by_call() -> impl Iterator<Item = &'static Place> {
        TABLE.iter().filter(|place| place.fill == Fill::Call)
    }

    /// Whether `spec` is what this place takes (b2607): no key that it does not draw, and what it needs at the least. What a plugin is told says which place and which keys, so that
    /// it is mended by reading it; the sentence of what a place has ends with how the plugin takes it away, because data that says nothing is no data.
    pub fn fit(&self, spec: &PlaceSpec) -> Result<(), String> {
        let take = &self.take;
        if let Some(key) = Key::ALL.into_iter().find(|key| key.is_given(spec) && !take.keys.contains(key)) {
            let names: Vec<String> = take.keys.iter().map(|key| format!("`{}`", key.name())).collect();
            let listed = match names.split_last() {
                Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
                Some((last, _)) => last.clone(),
                None => String::new(),
            };
            return Err(format!("`{}` takes {listed}, and no `{}`", self.id, key.name()));
        }
        let enough = match take.needs {
            Needs::All(keys) => keys.iter().all(|key| key.is_given(spec)),
            Needs::OneOf(keys) => keys.iter().any(|key| key.is_given(spec)),
        };
        if enough { Ok(()) } else { Err(format!("{}; to take it away send `data` as null", take.lacks)) }
    }

    /// What `ui.place.set` is told of a place that it does not take: a name that is none of the places, or one that is filled by a table of the manifest.
    pub fn not_by_call(id: &str) -> String {
        let named: Vec<&str> = Place::by_call().map(|place| place.id).collect();
        match Place::by_id(id).map(|place| place.fill) {
            Some(Fill::Manifest(table)) => format!("`{id}` is not filled with `ui.place.set`: it is filled by `{table}` in plugin.toml; the places to set are {}", named.join(", ")),
            _ => format!("`{id}` is not a place of the window: the places are {}", named.join(", ")),
        }
    }
}

/// A plugin that may not fill a place: it did not declare what the place asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Denied {
    /// The place that was asked for.
    pub place: String,
    /// The word of `capabilities` that the plugin did not declare.
    pub permission: &'static str,
}

impl Denied {
    /// The code of the answer: `permission_denied`.
    pub fn code(&self) -> &'static str {
        ERR_PERMISSION_DENIED
    }

    /// The reason in words that say what to write: it is the plugin's author who reads it, in the answer and in the log.
    pub fn words(&self) -> String {
        format!(
            "this plugin did not declare `{perm}`, so it may not fill `{place}`: add `capabilities = [\"{perm}\"]` to plugin.toml and turn the plugin on again",
            perm = self.permission,
            place = self.place
        )
    }

    /// The same as a reason that a scene is left out for: its code first.
    pub fn reason(&self) -> String {
        format!("{}: {}", self.code(), self.words())
    }
}

/// Whether `manifest` declares the word `permission` in `capabilities`.
pub fn declares(manifest: &PluginManifest, permission: &str) -> bool {
    manifest.capabilities.iter().any(|word| word == permission)
}

/// Whether the plugin may fill `place`: it declared the word that the place asks for.
pub fn check(manifest: &PluginManifest, place: &Place) -> Result<(), Denied> {
    if declares(manifest, place.permission) {
        Ok(())
    } else {
        Err(Denied { place: place.id.to_string(), permission: place.permission })
    }
}

/// Whether a plugin may call `ui.place.set` for `place`, whatever it names: the word of the places is asked first, so that a plugin that did not declare it gets the same answer for
/// any name and learns nothing from the answers. A plugin whose manifest could not be read (`None`) is refused too.
pub fn check_call(manifest: Option<&PluginManifest>, place: &str) -> Result<(), Denied> {
    match manifest {
        Some(manifest) if declares(manifest, PERMISSION) => Ok(()),
        _ => Err(Denied { place: place.to_string(), permission: PERMISSION }),
    }
}

/// What the Turn on card and `cursio plugin enable` say of a plugin that declares the word: the places it may then fill, in the order of the table. A plugin that is `data_only` has no program and no
/// Luau code to call `ui.place.set`, so the only places it fills are the ones that its manifest fills and the window reads itself (`Fill::Manifest`), and the places that only code could fill are not
/// said of it. Any plugin that has code, a package of scenes and code too included, is told every place.
pub fn words_of_places(data_only: bool) -> Vec<&'static str> {
    TABLE
        .iter()
        .filter(|place| place.permission == PERMISSION && (!data_only || matches!(place.fill, Fill::Manifest(_))))
        .map(|place| place.what)
        .collect()
}
