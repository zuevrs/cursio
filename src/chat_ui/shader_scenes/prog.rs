//! The table of a scene program: how fast it draws, the textures it keeps from one frame to the next and the passes that make a frame, in a few plain lines. The table is the same kind of
//! thing for every program, so the runner holds nothing of any one scene.
//!
//! ```text
//! fps 30                                   frames a second, 1 to 60
//! pixels 2600000                           the most pixels of a frame: a larger window is drawn smaller and enlarged
//! state flock rgba32f fixed 8 3            a texture the passes keep: its name, its colours and its size in texels
//! state pond rg16f cells 6                 `cells N`: one texel for each N by N points of the window
//! pass fs_flock target flock reads flock   a pass: the function that draws it, where it draws, and the textures it reads as they stood after the last pass that wrote them
//! pass fs_view target screen reads pond
//! ```
//!
//! A line may end in a `#` comment. A pass reads at most four textures, which it finds as textures 1 to 4 (texture 0 is always the still picture of the scene). A texture that a pass reads and writes is
//! read as it was before the pass. The last pass is the only one that draws the picture itself.

/// A fault with the thing it is about after it, `what: detail`. The words of `what` are plain lower case, as every fault of a table or of the card is: they reach the log and no person's window.
pub fn about(what: &str, detail: impl std::fmt::Display) -> String {
    format!("{what}: {detail}")
}

/// How many textures a program may keep, how many passes it may have and how many textures one pass may read: what the runner is built for.
pub const MOST_STATES: usize = 16;
pub const MOST_PASSES: usize = 32;
pub const MOST_READS: usize = 4;

/// What a program may draw in a frame when its table says nothing: about a 1920 by 1350 picture.
pub const DEFAULT_PIXELS: u32 = 2_600_000;
const FEWEST_PIXELS: u32 = 100_000;
const MOST_PIXELS: u32 = 8_300_000;

/// The colours a kept texture holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Rgba8,
    Rgba16f,
    Rgba32f,
    R16f,
    Rg16f,
    R32f,
}

impl Format {
    /// The word the table has for it.
    pub fn from_word(word: &str) -> Option<Format> {
        Some(match word {
            "rgba8" => Format::Rgba8,
            "rgba16f" => Format::Rgba16f,
            "rgba32f" => Format::Rgba32f,
            "r16f" => Format::R16f,
            "rg16f" => Format::Rg16f,
            "r32f" => Format::R32f,
            _ => return None,
        })
    }

}

/// How large a kept texture is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Size {
    /// One texel for each `side` by `side` points of the picture: it grows and shrinks with the window.
    Cells(f32),
    /// So many texels across and down, whatever the window.
    Fixed(u32, u32),
}

impl Size {
    /// How many texels across and down for a picture of `width` by `height` points (never less than one of each).
    pub fn texels(self, width: f32, height: f32) -> (u32, u32) {
        match self {
            Size::Cells(side) => (((width / side).ceil() as u32).max(1), ((height / side).ceil() as u32).max(1)),
            Size::Fixed(across, down) => (across, down),
        }
    }
}

/// A texture the passes keep from one frame to the next.
#[derive(Clone, Debug, PartialEq)]
pub struct Kept {
    pub name: String,
    pub format: Format,
    pub size: Size,
}

/// Where a pass draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    /// The picture itself.
    Screen,
    /// A kept texture, by its place in `Table::kept`.
    Kept(usize),
}

/// One pass of a frame: the function of the program that draws it, where it draws and the kept textures it reads (by their place in `Table::kept`, in the order the pass finds them).
#[derive(Clone, Debug, PartialEq)]
pub struct Pass {
    pub fragment: String,
    pub target: Target,
    pub reads: Vec<usize>,
}

/// A program's table, read and checked.
#[derive(Clone, Debug, PartialEq)]
pub struct Table {
    pub fps: f32,
    pub max_pixels: u32,
    pub kept: Vec<Kept>,
    pub passes: Vec<Pass>,
}

fn is_word(text: &str) -> bool {
    let mut chars = text.chars();
    chars.next().is_some_and(|first| first.is_ascii_alphabetic() || first == '_') && chars.all(|next| next.is_ascii_alphanumeric() || next == '_')
}

impl Table {
    /// Reads a table, or says which line is wrong and why.
    pub fn parse(text: &str) -> Result<Table, String> {
        let mut table = Table { fps: 30.0, max_pixels: DEFAULT_PIXELS, kept: Vec::new(), passes: Vec::new() };
        for (index, raw) in text.lines().enumerate() {
            let line = raw.split('#').next().unwrap_or("").trim();
            if line.is_empty() {
                continue;
            }
            let words: Vec<&str> = line.split_whitespace().collect();
            table.read_line(&words).map_err(|why| about(&about("line", index + 1), why))?;
        }
        if table.passes.is_empty() {
            return Err("it has no pass".to_string());
        }
        if let Some(early) = table.passes[..table.passes.len() - 1].iter().find(|pass| pass.target == Target::Screen) {
            return Err(about("a pass draws the picture before the last pass does", &early.fragment));
        }
        if table.passes.last().is_some_and(|pass| pass.target != Target::Screen) {
            return Err("the last pass does not draw the picture".to_string());
        }
        Ok(table)
    }

    fn read_line(&mut self, words: &[&str]) -> Result<(), String> {
        match words[0] {
            "fps" => {
                let [_, number] = words else { return Err("fps takes one number".to_string()) };
                self.fps = number.parse::<f32>().ok().filter(|fps| (1.0..=60.0).contains(fps)).ok_or("fps is a number from 1 to 60")?;
            }
            "pixels" => {
                let [_, number] = words else { return Err("pixels takes one number".to_string()) };
                self.max_pixels = number.parse::<u32>().ok().filter(|pixels| (FEWEST_PIXELS..=MOST_PIXELS).contains(pixels)).ok_or("pixels is a number from 100000 to 8300000")?;
            }
            "state" => self.read_state(words)?,
            "pass" => self.read_pass(words)?,
            other => return Err(about("not a line of a table", other)),
        }
        Ok(())
    }

    fn read_state(&mut self, words: &[&str]) -> Result<(), String> {
        let (name, format, rest) = match words {
            [_, name, format, rest @ ..] => (*name, *format, rest),
            _ => return Err("a state line says its name its colours and its size".to_string()),
        };
        if !is_word(name) || self.kept.iter().any(|kept| kept.name == name) {
            return Err(about("not a new plain name", name));
        }
        if self.kept.len() >= MOST_STATES {
            return Err("a program keeps at most as many textures as the runner has room for".to_string());
        }
        let format = Format::from_word(format).ok_or_else(|| about("not a colour format of rgba8 rgba16f rgba32f r16f rg16f r32f", format))?;
        let size = match rest {
            ["cells", side] => Size::Cells(side.parse::<f32>().ok().filter(|side| (1.0..=64.0).contains(side)).ok_or("cells takes a number of points from 1 to 64")?),
            ["fixed", across, down] => {
                let texels = |word: &str| word.parse::<u32>().ok().filter(|count| (1..=4096).contains(count));
                match (texels(across), texels(down)) {
                    (Some(across), Some(down)) => Size::Fixed(across, down),
                    _ => return Err("fixed takes a width and a height in texels each from 1 to 4096".to_string()),
                }
            }
            _ => return Err("a size is cells or fixed".to_string()),
        };
        self.kept.push(Kept { name: name.to_string(), format, size });
        Ok(())
    }

    fn read_pass(&mut self, words: &[&str]) -> Result<(), String> {
        let (fragment, target, rest) = match words {
            [_, fragment, "target", target, rest @ ..] => (*fragment, *target, rest),
            _ => return Err("a pass line says its function and target and where it draws".to_string()),
        };
        if !is_word(fragment) {
            return Err(about("not a plain function name", fragment));
        }
        if self.passes.len() >= MOST_PASSES {
            return Err("a program has at most as many passes as the runner has room for".to_string());
        }
        let place = |name: &str| self.kept.iter().position(|kept| kept.name == name).ok_or_else(|| about("no texture is kept under that name declare it before the pass", name));
        let target = if target == "screen" { Target::Screen } else { Target::Kept(place(target)?) };
        let reads = match rest {
            [] => Vec::new(),
            ["reads", names @ ..] if !names.is_empty() && names.len() <= MOST_READS => names.iter().map(|name| place(name)).collect::<Result<Vec<usize>, String>>()?,
            _ => return Err("after the target only reads and from one to four names may follow".to_string()),
        };
        self.passes.push(Pass { fragment: fragment.to_string(), target, reads });
        Ok(())
    }
}

#[cfg(test)]
mod tests;
