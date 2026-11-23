//! The picture of a tab's marks under the heading `Icons` of the Appearance page (b3327; Rex Beta draws one between its section of tab icons and the rows that choose them, and it follows
//! those rows as they change). It is a stack of three cards made as the strip makes one (`mark::stack`, `widgets::brand_card_in`): an agent in front, a pane with no agent in it behind it
//! and another agent behind that, so that every row of the group has something to move. `Agent icons` is the paint of the agents' cards (the look in use, which the window keeps in
//! `widgets::agent_icons`), `Tab icon colour` is which of them show their colour (the one rule of the strip, `mark::colour_shows`, asked for a tab in front whose first card is the pane that
//! has the keyboard) and `Shell icons` is the card of the pane with no agent. It takes no press and says no word, so a search has nothing to find in it.

use super::*;
use crate::config::TabIconColour;
use crate::mark::stack;

/// The probe name of the picture; each of its cards is this and `-N`, N the number of cards in front of it (`-0` is the front one).
pub(super) const NAME: &str = "tab-icons-preview";

/// What a card of the picture is: an agent by the name that the marks know it by, or a pane with no agent in it by the program in front of it.
#[derive(Clone, Copy)]
enum Sample {
    Agent(&'static str),
    Program(&'static str),
}

/// The three cards, the one in front first. The program is one that has a picture of its own, so that `Shell icons` has a drawn card, a plain prompt and a themed card to tell apart.
const SAMPLES: [Sample; 3] = [Sample::Agent(crate::vendors::claude::SPEC.key), Sample::Program("node"), Sample::Agent(crate::vendors::codex::SPEC.key)];

/// Whether each card of the picture shows its colour where the rule of `Tab icon colour` is `rule`, the card in front first.
pub(super) fn colours(rule: TabIconColour) -> [bool; SAMPLES.len()] {
    std::array::from_fn(|depth| crate::mark::colour_shows(rule, true, depth == 0))
}

impl SettingsView {
    /// The picture, for the rows around it as they stand now and in the paint that the window has now.
    pub(super) fn tab_icons_preview(&self) -> AnyElement {
        let theme = self.theme;
        let colours = colours(self.config.tab_icon_colour);
        let cards = stack::stack(stack::STRIP, SAMPLES.len(), |slot| {
            let (face, tint) = match SAMPLES[slot.depth] {
                Sample::Agent(name) => (crate::chat_ui::agent_list::face_of(name), widgets::Tint::from(crate::mark::auto_rgb(name))),
                Sample::Program(program) => {
                    let tile = crate::mark::head_tile(None, Some(program));
                    (tile.face, tile.tint)
                }
            };
            let card = widgets::brand_card_in(slot.place, tint, face, None, colours[slot.depth], theme);
            named(card, move || format!("{NAME}-{}", slot.depth)).into_any_element()
        });
        named(controls::settings_card(&theme).items_center().py(px(controls::LG)).child(cards), || NAME.to_string()).into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cards_show_their_colour_by_the_one_rule_of_the_strip_for_a_tab_in_front() {
        assert_eq!(colours(TabIconColour::Always), [true, true, true]);
        assert_eq!(colours(TabIconColour::ActiveTabs), [true, true, true], "every icon of the tab in front");
        assert_eq!(colours(TabIconColour::ActivePanes), [true, false, false], "only the pane that has the keyboard, which is the card in front");
        assert_eq!(colours(TabIconColour::Never), [false, false, false]);
    }

    #[test]
    fn the_cards_are_an_agent_a_program_and_another_agent_whose_marks_are_known() {
        for sample in SAMPLES {
            match sample {
                Sample::Agent(name) => assert!(crate::mark::auto_logo(name).is_some(), "{name} has a logo of its own"),
                Sample::Program(program) => assert_ne!(crate::mark::program_glyph(Some(program)).path(), crate::assets::PROMPT, "{program} has a picture that is not the prompt"),
            }
        }
    }
}
