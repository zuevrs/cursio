//! `ui`: the builders of the nodes of a plugin's document, which the sandbox puts in every VM as a table that the plugin cannot change.
//!
//! There is one builder for each kind of node that the window draws from a plugin's document (`tsp::KINDS`, and `image`, `chart` and `diagram`, which only such a document draws): `ui.col`, `ui.text`,
//! `ui.button` and the rest. They are written in Luau (`ui.luau`) and not as functions of the program, for two reasons: the tables they make are allocated in the VM, so
//! the memory cap holds a document as it holds anything else the plugin makes, and a mistake in a call (`ui.col{ 3 }`) is raised at the line of the plugin that made it,
//! which a function of the program, whose errors carry no place, could not do. What the nodes add up to (ids, how many nodes, how much text) is checked where the document
//! is handed over to the host (`document`), because that is where the budget is.
//!
//! Calls to the host are `cursio.NAME` (`api`) and nodes are `ui.KIND`: the two tables never share a name, so a call that is named like a kind (`input`) has its place.

use mlua::chunk::ChunkMode;
use mlua::{Lua, Table};

use crate::tsp::KINDS;

/// The builders, in Luau. The chunk is given the list of kinds and the faces, and gives back the table `ui`.
const BUILDERS: &str = include_str!("ui.luau");

/// For each kind that shows words as its face, the property that a plain string stands for: `ui.text("Hi")` is a node of kind `text` whose `text` is `Hi`, and
/// `ui.button("Run")` one whose `label` is `Run`. A kind that is not here takes a table.
pub(super) const FACES: &[(&str, &str)] = &[
    ("text", "text"),
    ("md", "text"),
    ("code", "text"),
    ("diff", "text"),
    ("ansi", "text"),
    ("badge", "text"),
    ("toast", "text"),
    ("button", "label"),
    ("item", "label"),
    ("spinner", "label"),
    ("icon", "name"),
];

/// The kinds that have a builder. `image`, `chart` and `diagram` are kinds that only a plugin's document draws (the hello does not claim them): a picture, bars or a line of numbers, and boxes with arrows.
pub(super) fn kinds() -> impl Iterator<Item = &'static str> {
    KINDS.iter().copied().chain(["image", "chart", "diagram"])
}

/// Makes the table `ui` and puts it in the globals, read-only. It runs before the sandbox closes, with the names the builders use bound as locals of their own, so what the
/// plugin does to its globals later does not reach them.
pub(super) fn install(lua: &Lua) -> mlua::Result<()> {
    let list = lua.create_table()?;
    for (at, kind) in kinds().enumerate() {
        list.raw_set(at + 1, kind)?;
    }
    let faces = lua.create_table()?;
    for (kind, face) in FACES {
        faces.raw_set(*kind, *face)?;
    }
    let ui: Table = lua.load(BUILDERS).set_name("=ui").set_mode(ChunkMode::Text).call((list, faces))?;
    ui.set_readonly(true);
    lua.globals().raw_set("ui", ui)
}
