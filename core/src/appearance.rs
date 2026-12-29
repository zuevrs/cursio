//! Which family of looks the window is in, light or dark. It is a word that the engine and the window both use (the system says it, the
//! config file says what to do with it), so it is the engine's; `theme` says it again for the window's own callers, and what a look is
//! made of (`Scheme`, `Theme`) stays with the window.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Appearance {
    Light,
    Dark,
}

impl Appearance {
    pub fn toggled(self) -> Self {
        match self {
            Appearance::Light => Appearance::Dark,
            Appearance::Dark => Appearance::Light,
        }
    }

    /// As the picker says it.
    pub fn name(self) -> &'static str {
        match self {
            Appearance::Light => tr!("Light"),
            Appearance::Dark => tr!("Dark"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_two_families_are_each_others_other_and_the_picker_names_them() {
        assert_eq!(Appearance::Light.toggled(), Appearance::Dark);
        assert_eq!(Appearance::Dark.toggled(), Appearance::Light);
        assert_ne!(Appearance::Light.name(), Appearance::Dark.name());
    }
}
