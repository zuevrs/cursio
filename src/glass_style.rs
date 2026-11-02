//! The numbers of the Glass interface style, in one place (`interface_style = "glass"`, build119). Classic is today's look and has no
//! numbers here: it is every other file of the window with `Theme::glass` off, and a picture of it does not move when a number below does.
//! Glass is `Theme::glassy`, which reads this file and nothing else for how see-through a surface is, so a person who wants the glass
//! calmer or clearer turns one number here and every surface follows (`.par/runs/build119_rex_p3b_two_interface_styles/surfaces.md` lists
//! the surfaces and the number each reads).

/// How much of a pane's card is its own colour, and how much of the window behind shows through it, on a DARK look: 84 per cent.
/// These two numbers are what the first Glass (`translucent window`) always had, and they are held unchanged: the panes are the part of the
/// window that was already glass, and the words on them were measured against the worst desktop at these alphas.
pub const GLASS_DARK: f32 = 0.84;
/// The same on a LIGHT look: 72 per cent. A light card is more see-through than a dark one because the desktop can only be darker than
/// white paper by so much, while behind a dark card it can be white.
pub const GLASS_LIGHT: f32 = 0.72;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_alphas_of_the_pane_are_the_ones_the_glass_has_always_had() {
        assert_eq!(GLASS_DARK, 0.84);
        assert_eq!(GLASS_LIGHT, 0.72);
    }
}
