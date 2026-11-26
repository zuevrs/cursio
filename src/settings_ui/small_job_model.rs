//! The choice `Model for small jobs` in the panel of an agent on the Agents page (`build138_thread_send_models` t2, `[small_job_model]`). The
//! words of a commit and of a pull request that `Write it for me` asks the agent for are written by the model chosen here, where the agent lists it
//! (`acp::write_within_as`); `Same as the Thread` is the default and is how it always was.
//!
//! The chips are the models that the person starred in a Thread's list of models (`[model_stars]`, `chat_ui::model_stars`), so a list of dozens of
//! models is never put in a row, and the model that the file says even when it is not starred (the file's word stays visible while it is there).
//! Each says the name that the agent gave the model where a Thread of it said (`small_jobs::chip_words`), else the id as it is. A model that is set
//! and is no longer listed (or that the last try could not use) is said under the chips, in the warning's colour; the words that were written are
//! never lost for it, for the agent's own model writes them.

use super::*;
use crate::config_edit::Pick;

/// The title of the choice.
pub(super) const TITLE: &str = tr_const!("Model for small jobs");
/// What it is for, on the tooltip of the title.
const WHAT: &str = tr_const!("Writes the words of a commit and of a pull request");
/// The chip that is how it always was: the model that the Thread started with.
pub(super) const SAME: &str = tr_const!("Same as the Thread");
/// What the row says where there is nothing to choose from yet: ONE line, and the whole sentence is its tooltip.
pub(super) const HOW_TO_STAR: &str = tr_const!("Star a model in a Thread to choose it here");
const HOW_TO_STAR_WHOLE: &str = tr_const!("Star a model in a Thread's list of models to choose it here.");

/// One chip of the choice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Offer {
    /// The model's value as the agent gave it; None is `Same as the Thread`.
    pub value: Option<String>,
    /// Whether it is what the file says now.
    pub chosen: bool,
}

/// The chips for an agent whose models the person starred (`stars`, in the order they were starred) and whose model for small jobs is `set`:
/// `Same as the Thread` first, then each starred model, then the model that is set when it is not one of them.
pub(super) fn offers(stars: &[String], set: Option<&str>) -> Vec<Offer> {
    let mut chips = vec![Offer { value: None, chosen: set.is_none() }];
    chips.extend(stars.iter().map(|star| Offer { value: Some(star.clone()), chosen: set == Some(star.as_str()) }));
    if let Some(set) = set.filter(|set| !stars.iter().any(|star| star == set)) {
        chips.push(Offer { value: Some(set.to_string()), chosen: true });
    }
    chips
}

impl SettingsView {
    /// The choice for the agent that goes by `name` in the Agents page, as one block of its panel. None where the agent is none of the cards (its
    /// models have no key to be starred or chosen under).
    pub(super) fn small_job_choice(&self, name: &str, cx: &mut Context<Self>) -> Option<AnyElement> {
        let theme = self.theme;
        let key = crate::vendors::by_name(name)?.spec().key;
        let set = self.config.small_job_model_of(key);
        let stars = self.config.stars_of(key);
        let chips = offers(stars, set).into_iter().map(|offer| {
            let words = offer.value.as_deref().map_or_else(|| tr!(SAME).to_string(), |value| crate::small_jobs::chip_words(key, value));
            let slug = offer.value.as_deref().map_or_else(|| "same".to_string(), |value| probe::slug(value, || "model".to_string()));
            let pick = Pick::SmallJobModel(key, offer.value.clone());
            #[cfg(all(test, feature = "offscreen"))]
            built(pick.clone());
            let id = format!("settings-small-job-{key}-{slug}");
            let chip = widgets::chip(SharedString::from(id.clone()), words, offer.chosen, theme)
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.pick(pick.clone(), cx)));
            named(chip, move || id)
        });
        let title = div()
            .id(SharedString::from(format!("small-job-title-{key}")))
            .flex_none()
            .h(px(26.0))
            .flex()
            .items_center()
            .text_size(px(12.0))
            .text_color(theme.text_dim)
            .tooltip(widgets::tip(tr!(TITLE), Some(tr!(WHAT)), None, theme))
            .child(tr!(TITLE));
        // A model that is set and not used is a fault and wraps; how to star one is a help text of ONE line (the card's own two shapes of a line).
        let note_name = format!("settings-small-job-note-{key}");
        let note = match set.and_then(|set| crate::small_jobs::not_used_words(key, name, set)) {
            Some(words) => Some(self.card_line(note_name, words, theme.warn, catalogue_page::card::Fit::Wraps)),
            None if stars.is_empty() && set.is_none() => {
                Some(self.card_line(note_name, tr!(HOW_TO_STAR), theme.text_dim, catalogue_page::card::Fit::OneWith(tr!(HOW_TO_STAR_WHOLE))))
            }
            None => None,
        };
        let block = div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(controls::SM))
            .child(
                // The chips go under the title where the card has not the room for them beside it.
                div()
                    .flex()
                    .flex_wrap()
                    .items_start()
                    .gap_x(px(controls::SM))
                    .gap_y(px(4.0))
                    .child(title)
                    .child(div().flex().flex_wrap().gap(px(6.0)).max_w(px(420.0)).children(chips)),
            )
            .children(note);
        Some(named(block, move || format!("settings-small-job-{key}")).into_any_element())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stars(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| value.to_string()).collect()
    }

    #[test]
    fn with_no_stars_and_nothing_set_the_only_chip_is_the_one_that_is_how_it_was() {
        assert_eq!(offers(&[], None), [Offer { value: None, chosen: true }]);
    }

    #[test]
    fn the_starred_models_follow_in_the_order_they_were_starred_and_the_set_one_is_lit() {
        let chips = offers(&stars(&["sonnet", "haiku"]), Some("haiku"));
        assert_eq!(
            chips,
            [
                Offer { value: None, chosen: false },
                Offer { value: Some("sonnet".into()), chosen: false },
                Offer { value: Some("haiku".into()), chosen: true },
            ]
        );
    }

    #[test]
    fn a_model_that_is_set_and_not_starred_is_still_shown_and_lit_until_it_is_changed() {
        let chips = offers(&stars(&["sonnet"]), Some("opus"));
        assert_eq!(chips.len(), 3);
        assert_eq!(chips[2], Offer { value: Some("opus".into()), chosen: true });
        assert!(chips[..2].iter().all(|chip| !chip.chosen));
    }

    #[test]
    fn exactly_one_chip_is_lit() {
        for set in [None, Some("sonnet"), Some("haiku"), Some("gone")] {
            let chips = offers(&stars(&["sonnet", "haiku"]), set);
            assert_eq!(chips.iter().filter(|chip| chip.chosen).count(), 1, "{set:?}");
        }
    }
}
