//! The programs of the scenes that are drawn by the pixel on the graphics card, as the app carries them: each is a table (`prog`) and the text of its passes, both rewritten for this app from the scenes of the theme-examples plugin of Anthropic (Apache License 2.0; `NOTICES.md` says what was changed). A scene of a plugin
//! names one of them (`shader = "name"` in its manifest) and brings the still picture and the colours; the program itself is never a plugin's, so a plugin stays data and nothing a plugin ships runs.

use super::prog::{Table, about};

/// What every program starts with: the table of numbers that a frame gives it, the one triangle that covers the picture and the small helpers that drawing by the pixel keeps needing.
const PRELUDE: &str = include_str!("programs/prelude.metal");

/// One program: the name a scene calls it by, its table and the text of its passes.
pub struct Program {
    pub name: &'static str,
    table: &'static str,
    text: &'static str,
}

impl Program {
    /// The text the graphics card compiles: the shared start, then the scene's own passes.
    pub fn source(&self) -> String {
        format!("{PRELUDE}\n{}", self.text)
    }

    /// The table of the program, read. A program whose table does not read is a fault of the app (a test reads every one), so a scene that names it shows its still picture.
    pub fn table(&self) -> Result<Table, String> {
        Table::parse(self.table).map_err(|why| about(&about("the table of a program", self.name), why))
    }
}

/// Every program the app carries.
pub const PROGRAMS: &[Program] = &[
    Program { name: "field-lines", table: include_str!("programs/field-lines.prog"), text: include_str!("programs/field-lines.metal") },
    Program { name: "semicolony", table: include_str!("programs/semicolony.prog"), text: include_str!("programs/semicolony.metal") },
    Program { name: "duck-pond", table: include_str!("programs/duck-pond.prog"), text: include_str!("programs/duck-pond.metal") },
    Program { name: "falling-sand", table: include_str!("programs/falling-sand.prog"), text: include_str!("programs/falling-sand.metal") },
    Program { name: "garden-beetles", table: include_str!("programs/garden-beetles.prog"), text: include_str!("programs/garden-beetles.metal") },
    Program { name: "sea-sparkle", table: include_str!("programs/sea-sparkle.prog"), text: include_str!("programs/sea-sparkle.metal") },
    Program { name: "ripple-tank", table: include_str!("programs/ripple-tank.prog"), text: include_str!("programs/ripple-tank.metal") },
    Program { name: "star-chart", table: include_str!("programs/star-chart.prog"), text: include_str!("programs/star-chart.metal") },
    Program { name: "koi-pond", table: include_str!("programs/koi-pond.prog"), text: include_str!("programs/koi-pond.metal") },
];

/// The program a scene names, if the app carries it.
pub fn program(name: &str) -> Option<&'static Program> {
    PROGRAMS.iter().find(|program| program.name == name)
}

#[cfg(test)]
mod tests;
