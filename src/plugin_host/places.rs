//! The places of the window that a plugin may fill, said ONCE (b2702, b2703): one row for each place, with how a plugin fills it, the shape of what it gives, the limits that hold it and the
//! permission that it must have declared.
//!
//! A place is somewhere in the window that shows what a plugin GAVE (a chip, a scene) and never what a plugin drew or computed: the data is read and checked by the host or by the window
//! and the plugin's program has no part in how it looks. This table is what the host checks a plugin against at each `ui.place.set` and at each read of a plugin's scenes, the Turn on card
//! and `cursio plugin enable` say the places from it, and the page of Settings that lists the places is written from the same rows, so that no place can be filled without being said,
//! checked and listed (`places_guard_tests` pins that every place the host takes has its row, and that every row is one that the host takes).
//!
//! The permission is the first word of `capabilities` that Cursio keeps and does not only show: a plugin that did not write `capabilities = ["places"]` in its `plugin.toml` is refused
//! with `permission_denied` (`Denied`). The manifest's bytes are what the person approved at the turn-on, so a plugin cannot give itself the word later without being turned on again.
//!
//! The texts here are the window's words (`tr_const!` marks them, and the card and the page ask for them through `tr!`); this module has no window and says them in English.

use super::*;
use crate::plugin_proto::{
    ERR_PERMISSION_DENIED, MAX_BACKGROUNDS, MAX_BACKGROUND_LAYERS, MAX_BACKGROUND_NAME, MAX_LAYER_DEPTH, MAX_PARALLAX, MAX_PICTURE_BYTES, MAX_PICTURE_PATH, MAX_PLACE_NAME, MAX_PLACE_TIP, MAX_PLACE_WORDS, MAX_SCENE_BYTES, PLACE_PANE_CHIP,
    PLACE_THREAD_BACKGROUND, picture,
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

/// A number that a limit holds, and what it counts: the page says it in words (it is a typed number here, so that it cannot differ from the constant that the host holds).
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

/// One limit of a place: what is held (a plain noun phrase) and how much.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Limit {
    pub what: &'static str,
    pub amount: Amount,
}

/// One place of the window that a plugin may fill.
#[derive(Clone, Copy)]
pub struct Place {
    /// Its name in `ui.place.set` and in the page: lower case, with a dot between the part of the window and the thing in it.
    pub id: &'static str,
    /// What it is, as a noun phrase that both a sentence and a title may begin with (`the ground behind an empty Thread`).
    pub what: &'static str,
    pub fill: Fill,
    /// The shape of the data, as a plugin writes it: code, which is said as it is in every language.
    pub shape: &'static str,
    /// What the shape cannot say, in one sentence.
    pub rule: &'static str,
    /// What holds it, from the constants that the host holds.
    pub limits: fn() -> Vec<Limit>,
    /// The word of `capabilities` a plugin must have declared to fill it.
    pub permission: &'static str,
}

/// The ground behind an empty Thread: scenes of the plugin's `[[backgrounds]]` (b2697).
pub const BACKGROUND: Place = Place {
    id: PLACE_THREAD_BACKGROUND,
    what: tr_const!("the ground behind an empty Thread"),
    fill: Fill::Manifest("[[backgrounds]]"),
    shape: "{ id, name, layers = [{ picture, depth }], parallax = { x, y }, reduced_motion }",
    rule: tr_const!("A scene is whole or it is left out, and its pictures are files of the plugin's own folder."),
    limits: background_limits,
    permission: PERMISSION,
};

/// The chip next to the title of a pane's head (b2701).
pub const PANE_CHIP: Place = Place {
    id: PLACE_PANE_CHIP,
    what: tr_const!("a chip by the title of each pane's head"),
    fill: Fill::Call,
    shape: "{ text?, icon?, tone?, command?, tip?, picture? }",
    rule: tr_const!("It has at least one of text, icon and picture, and a picture is a file of the plugin's own folder or its bytes, never an address."),
    limits: chip_limits,
    permission: PERMISSION,
};

/// Every place there is, the first the background and the second the chip; a place that comes later is added at the end.
pub static TABLE: [Place; 2] = [BACKGROUND, PANE_CHIP];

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

impl Place {
    /// The place that has this name, if there is one.
    pub fn by_id(id: &str) -> Option<&'static Place> {
        TABLE.iter().find(|place| place.id == id)
    }

    /// The places that a plugin fills with `ui.place.set`, in the order of the table.
    pub fn by_call() -> impl Iterator<Item = &'static Place> {
        TABLE.iter().filter(|place| place.fill == Fill::Call)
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

/// What the Turn on card and `cursio plugin enable` say of a plugin that declares the word: the places it may then fill, in the order of the table.
pub fn words_of_places() -> Vec<&'static str> {
    TABLE.iter().filter(|place| place.permission == PERMISSION).map(|place| place.what).collect()
}
