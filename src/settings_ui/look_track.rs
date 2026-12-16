//! The track of words under the miniature: the choices that the picture above them shows at once (the theme, where the tabs stand, the interface style). It is the track of every other row of the
//! settings (`controls::segmented`, the words of `controls::segment`, one stop of the Tab key for the whole row with the arrows choosing inside it), with the three things that these rows add: a
//! track may have four words (where the tabs stand is four places, and a place is seen best beside the others), a word of the theme shows its look on the window while the pointer is on it
//! (`try_look`), and each word is known to a script by the name the picture it replaced had (`theme-dark`, `tabs-side-left`, `style-card-glass`).

use super::*;

impl SettingsView {
    /// A row of choices as one track: `group` is each word and what choosing it does, `chosen` the place of the one that is chosen (none where the file says what no word does). A press on a word
    /// chooses it, and so does an arrow key where the row has the keyboard.
    ///
    /// The track is known between two frames by the line that called this (`controls::segmented`), so each row has its own call, and this is `track_caller` as `controls::words_track` is.
    #[track_caller]
    pub(super) fn look_track(&self, id: &'static str, group: &[(&'static str, Pick)], chosen: Option<usize>, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let picks: Vec<Pick> = group.iter().map(|(_, pick)| pick.clone()).collect();
        let this = cx.entity();
        let choices: Vec<_> = group
            .iter()
            .enumerate()
            .map(|(at, (label, pick))| {
                // The name is made of the English of the label: in a Russian window the word is another (`i18n::source`).
                let name = format!("{id}-{}", probe::slug(crate::i18n::source(label), || at.to_string()));
                let (press, entity) = (pick.clone(), this.clone());
                // A word of the theme shows its look on the window while the pointer is on it: the look is only tried, and a press keeps it.
                let try_as = match pick {
                    Pick::Theme(choice) => Some(*choice),
                    _ => None,
                };
                let hover = try_as.map(|look| cx.listener(move |this, on: &bool, _, cx| if *on { this.try_look(Some(look), cx) } else { this.leave_look(look, cx) }));
                let choice = controls::segment((SharedString::from(id), at), *label, chosen == Some(at), theme)
                    .on_click(move |_: &ClickEvent, _, cx| entity.update(cx, |this, cx| this.pick(press.clone(), cx)))
                    .when_some(hover, |choice, hover| choice.on_hover(hover));
                named(choice, move || name)
            })
            .collect();
        let keyed = picks;
        let track = controls::segmented(theme).children(choices);
        div().flex_none().child(self.stop_of(
            id,
            Form::Control.corner(),
            move |this, event, _, cx| {
                let Some(to) = keys::choice_key(event.keystroke.key.as_str(), chosen.unwrap_or(0), keyed.len(), event.is_held) else {
                    return false;
                };
                if let Some(pick) = keyed.get(to).filter(|_| Some(to) != chosen) {
                    this.pick(pick.clone(), cx);
                }
                true
            },
            track,
            cx,
        ))
    }

    /// The row `Theme`: Dark, Light or Auto, as the words of a track. A word shows its look on the window while the pointer is on it.
    pub(super) fn theme_presets(&self, cx: &mut Context<Self>) -> Div {
        let group = [(tr!("Dark"), Pick::Theme(ThemeChoice::Dark)), (tr!("Light"), Pick::Theme(ThemeChoice::Light)), (tr!("Auto"), Pick::Theme(ThemeChoice::Auto))];
        let at = [ThemeChoice::Dark, ThemeChoice::Light, ThemeChoice::Auto].iter().position(|choice| *choice == self.chosen);
        self.look_track("theme", &group, at, cx)
    }

    /// Where the tabs stand: along the top or the bottom, or down the left side or the right (`TabsPlace`), as the four words of a track. The words keep the names the old list had
    /// (`tabs-side-top` ...). The small Reset that a row of choices has when it is not at its default (`row_reset`) takes out every key that any place writes, so a strip at the bottom goes with its edge.
    pub(super) fn tab_position_presets(&self, cx: &mut Context<Self>) -> Div {
        use config::TabsPlace::{Bottom, Left, Right, Top};
        let chosen = config::TabsPlace::of(&self.config);
        let group = [(tr!("Top"), Pick::TabsPlace(Top)), (tr!("Bottom"), Pick::TabsPlace(Bottom)), (tr!("Left"), Pick::TabsPlace(Left)), (tr!("Right"), Pick::TabsPlace(Right))];
        let at = [Top, Bottom, Left, Right].iter().position(|place| *place == chosen);
        let track = self.look_track("tabs-side", &group, at, cx);
        let reset = row_reset::of_choice(&[Top, Bottom, Left, Right], &chosen, Pick::TabsPlace);
        self.with_reset("tabs-side", track, reset, cx).max_w_full().min_w_0()
    }
}
