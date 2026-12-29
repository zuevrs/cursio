//! The choices that the window answers for a scene itself, besides `parallax` (`plugin_scenes::Follow`): how fast the scene's own motion goes (`Pace`, the setting `motion`) and the effect it wears over its picture (`Effect`,
//! `Strength` and `Density`, the settings `effect`, `effect_strength` and `effect_characters`). Each is a choice that the plugin declares in its own `[[settings]]` and the person's file holds in `[plugin.ID]`; the
//! window reads both itself, so a plugin that is data only has the rows of Settings for them and no program of it is asked (the steps a plugin lists are the ones it offers, in its own order, and the one it
//! names as default is where the setting begins).
//!
//! A word that is no step of the choice is no step: it is never an error of the person's file, the setting begins as it would have.

use crate::plugin_proto::{PluginSettingSpec, SettingKind};

/// One of these choices: the words its steps have in the manifest and in the file.
pub trait Step: Copy + PartialEq + std::fmt::Debug + 'static {
    /// The key of the plugin's setting that says it, in `[[settings]]` of its manifest and in `[plugin.ID]` of the file.
    const SETTING: &'static str;
    /// Every step, in the order the setting lists them.
    const ALL: &'static [Self];
    /// The word the setting has for the step.
    fn word(self) -> &'static str;
    /// The step that a word of the setting says, none for any other word.
    fn from_word(word: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|step| step.word() == word)
    }
}

/// What a plugin's own `[[settings]]` offers for one choice: the steps it lets a person choose from, in its own order, and the one the setting begins as. The row of Settings is made of it, and the step that
/// a file says is read through it (`chosen`).
#[derive(Clone, Debug, PartialEq)]
pub struct Offer<T: Step> {
    /// The steps the plugin offers, each once.
    pub steps: Vec<T>,
    /// Where the setting begins for a person who has said nothing: the plugin's own default where that is one of its steps, else the first it offers.
    pub begins_as: T,
}

impl<T: Step> Offer<T> {
    /// What a `[[settings]]` entry declares, if it is this choice: its key is `T::SETTING` and it is a `choice`. Only a word that is a step is one of the steps, and a choice with none left is no setting.
    pub fn of(spec: &PluginSettingSpec) -> Option<Offer<T>> {
        if spec.key != T::SETTING || spec.kind != SettingKind::Choice {
            return None;
        }
        let mut steps: Vec<T> = Vec::new();
        for step in spec.choices.iter().filter_map(|word| T::from_word(word)) {
            if !steps.contains(&step) {
                steps.push(step);
            }
        }
        let first = *steps.first()?;
        let begins_as = spec.default.as_str().and_then(T::from_word).filter(|step| steps.contains(step)).unwrap_or(first);
        Some(Offer { steps, begins_as })
    }

    /// The offer of a manifest's settings: the first entry that declares the choice.
    pub fn in_settings(settings: &[PluginSettingSpec]) -> Option<Offer<T>> {
        settings.iter().find_map(Offer::of)
    }

    /// The step that a word of the person's file comes to: the word when it is one of the steps, else where the setting begins.
    pub fn chosen(&self, word: Option<&str>) -> T {
        word.and_then(T::from_word).filter(|step| self.steps.contains(step)).unwrap_or(self.begins_as)
    }
}

/// How fast a scene's own motion goes (the plugin's `motion` setting): `normal` is the motion as the scene's author made it, with its own periods, `calm` goes at half that speed and `off` leaves every layer
/// where it lies at rest, as a window that asked for less motion does. Where the plugin declares no such setting, the scene moves as it was made.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Pace {
    Off,
    Calm,
    #[default]
    Normal,
}

impl Step for Pace {
    const SETTING: &'static str = "motion";
    const ALL: &'static [Pace] = &[Pace::Off, Pace::Calm, Pace::Normal];
    fn word(self) -> &'static str {
        match self {
            Pace::Off => "off",
            Pace::Calm => "calm",
            Pace::Normal => "normal",
        }
    }
}

impl Pace {
    /// How many seconds of the scene's clock go by in a second of the window's: the scene's own periods are worked out on that clock, so `calm` makes every loop twice as long.
    pub fn factor(self) -> f32 {
        match self {
            Pace::Off => 0.0,
            Pace::Calm => 0.5,
            Pace::Normal => 1.0,
        }
    }
}

/// What a scene wears over its picture (the plugin's `effect` setting): the four looks of the field of letters, drawn over the picture of the scene as one picture (`chat_ui::scene_effect`), or nothing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Effect {
    #[default]
    None,
    Dither,
    Ascii,
    Halftone,
    Scanlines,
}

impl Step for Effect {
    const SETTING: &'static str = "effect";
    const ALL: &'static [Effect] = &[Effect::None, Effect::Dither, Effect::Ascii, Effect::Halftone, Effect::Scanlines];
    fn word(self) -> &'static str {
        match self {
            Effect::None => "none",
            Effect::Dither => "dither",
            Effect::Ascii => "ascii",
            Effect::Halftone => "halftone",
            Effect::Scanlines => "scanlines",
        }
    }
}

/// How much of the picture the effect takes over (the plugin's `effect_strength` setting): the share of the effect that is mixed into the picture, from a hint of it to nearly all.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Strength {
    Subtle,
    #[default]
    Medium,
    Strong,
}

impl Step for Strength {
    const SETTING: &'static str = "effect_strength";
    const ALL: &'static [Strength] = &[Strength::Subtle, Strength::Medium, Strength::Strong];
    fn word(self) -> &'static str {
        match self {
            Strength::Subtle => "subtle",
            Strength::Medium => "medium",
            Strength::Strong => "strong",
        }
    }
}

/// How many characters the `ascii` effect draws in a room (the plugin's `effect_characters` setting): the size of its cells.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Density {
    Sparse,
    #[default]
    Medium,
    Dense,
}

impl Step for Density {
    const SETTING: &'static str = "effect_characters";
    const ALL: &'static [Density] = &[Density::Sparse, Density::Medium, Density::Dense];
    fn word(self) -> &'static str {
        match self {
            Density::Sparse => "sparse",
            Density::Medium => "medium",
            Density::Dense => "dense",
        }
    }
}

/// What the window answers for a scene besides the follow of the pointer: the step of each choice that the person's file holds (or where it begins), with what the plugin offers for each, none where the
/// plugin declares no such setting (the scene is then drawn as it was made: it moves at its own pace and wears no effect).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Answers {
    pub pace: Pace,
    pub paces: Option<Offer<Pace>>,
    pub effect: Effect,
    pub effects: Option<Offer<Effect>>,
    pub strength: Strength,
    pub strengths: Option<Offer<Strength>>,
    pub density: Density,
    pub densities: Option<Offer<Density>>,
}

impl Answers {
    /// What a manifest's `[[settings]]` and the person's file make of the choices: `word` says, for the key of a setting, the word of it that the file holds, if it holds one.
    pub fn read(settings: &[PluginSettingSpec], word: &dyn Fn(&str) -> Option<String>) -> Answers {
        fn one<T: Step + Default>(settings: &[PluginSettingSpec], word: &dyn Fn(&str) -> Option<String>) -> (T, Option<Offer<T>>) {
            match Offer::<T>::in_settings(settings) {
                Some(offer) => (offer.chosen(word(T::SETTING).as_deref()), Some(offer)),
                None => (T::default(), None),
            }
        }
        let (pace, paces) = one::<Pace>(settings, word);
        let (effect, effects) = one::<Effect>(settings, word);
        let (strength, strengths) = one::<Strength>(settings, word);
        let (density, densities) = one::<Density>(settings, word);
        Answers { pace, paces, effect, effects, strength, strengths, density, densities }
    }

    /// Whether the scene wears an effect: one is chosen and the plugin offers the choice (a file that names an effect for a plugin that does not offer it has no say).
    pub fn wears_effect(&self) -> bool {
        self.effects.is_some() && self.effect != Effect::None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn choice(key: &str, choices: &[&str], default: &str) -> PluginSettingSpec {
        PluginSettingSpec {
            key: key.to_string(),
            kind: SettingKind::Choice,
            title: key.to_string(),
            default: serde_json::json!(default),
            choices: choices.iter().map(|word| word.to_string()).collect(),
            min: None,
            max: None,
            description: None,
        }
    }

    #[test]
    fn a_choice_is_offered_in_the_plugins_own_order_with_its_own_start() {
        let spec = choice("motion", &["normal", "calm", "off", "bogus", "calm"], "calm");
        let offer = Offer::<Pace>::of(&spec).expect("a choice of the setting");
        assert_eq!(offer.steps, vec![Pace::Normal, Pace::Calm, Pace::Off], "a word that is no step is left out, a step is listed once");
        assert_eq!(offer.begins_as, Pace::Calm);
        assert_eq!(offer.chosen(Some("off")), Pace::Off);
        assert_eq!(offer.chosen(Some("deep")), Pace::Calm, "a word that is no step of the choice is where it begins");
        assert_eq!(offer.chosen(None), Pace::Calm);
        let narrow = choice("motion", &["off", "normal"], "calm");
        assert_eq!(Offer::<Pace>::of(&narrow).unwrap().chosen(Some("calm")), Pace::Off, "a step the plugin does not offer is not chosen, and a default that is not offered is the first step");
        assert!(Offer::<Pace>::of(&choice("motion", &["bogus"], "off")).is_none(), "a choice with no step left is no setting");
        assert!(Offer::<Pace>::of(&choice("parallax", &["off"], "off")).is_none(), "another key is another setting");
    }

    #[test]
    fn the_answers_read_every_choice_a_plugin_offers_and_none_it_does_not() {
        let settings = vec![choice("motion", &["off", "calm", "normal"], "normal"), choice("effect", &["none", "ascii", "dither"], "none")];
        let file = |key: &str| match key {
            "motion" => Some("calm".to_string()),
            "effect" => Some("ascii".to_string()),
            "effect_strength" => Some("strong".to_string()),
            _ => None,
        };
        let answers = Answers::read(&settings, &file);
        assert_eq!(answers.pace, Pace::Calm);
        assert_eq!(answers.effect, Effect::Ascii);
        assert!(answers.wears_effect());
        assert_eq!(answers.strength, Strength::Medium, "a plugin that does not offer the strength has the default, whatever the file says");
        assert!(answers.strengths.is_none());
        let bare = Answers::read(&[], &file);
        assert_eq!(bare, Answers::default());
        assert!(!bare.wears_effect());
        assert_eq!(Pace::Normal.factor(), 1.0);
        assert_eq!(Pace::Calm.factor(), 0.5);
        assert_eq!(Pace::Off.factor(), 0.0);
    }

    #[test]
    fn every_step_has_its_own_word_and_the_words_are_read_back() {
        fn round<T: Step>() {
            let mut words: Vec<&str> = T::ALL.iter().map(|step| step.word()).collect();
            for step in T::ALL {
                assert_eq!(T::from_word(step.word()), Some(*step));
            }
            words.sort_unstable();
            words.dedup();
            assert_eq!(words.len(), T::ALL.len(), "no two steps say the same word");
        }
        round::<Pace>();
        round::<Effect>();
        round::<Strength>();
        round::<Density>();
    }
}
