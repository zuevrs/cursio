//! Putting the computers of Settings, Computers in the order a person likes: a line is taken by hand and let go on the line of another computer, which it takes
//! the place of (the projects at the side of the window move the same way, `workspace::project_move`). The list stands so at once, and the order is written
//! as one key, `machine_order` (`machine_order::moved` is the rule), which the config puts the computers in when it is read: the palette and the command
//! line follow when the file is read again. The row of this Mac is the first and is neither taken nor a place to let go on.

use super::*;
use crate::machine_order;

/// The computer that is carried down the list: its name, which is what the list and the file know it by.
#[derive(Clone)]
pub(super) struct DraggedComputer {
    name: String,
}

/// What follows the pointer while a computer (or an account, `catalogue_page/account_order.rs`) is carried: its name in a small card, to the lower right of the
/// pointer so that it never hides the line the pointer is over, which is what has to be read.
pub(super) struct NameGhost {
    name: SharedString,
    theme: Theme,
    /// Where in its line the thing was taken: the card stands at the lower right of the pointer from there.
    grab: (f32, f32),
    /// What a script calls the card.
    probe: &'static str,
}

impl NameGhost {
    pub(super) fn new(name: SharedString, theme: Theme, grab: (f32, f32), probe: &'static str) -> Self {
        Self { name, theme, grab, probe }
    }
}

impl Render for NameGhost {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let probe = self.probe;
        let card = div()
            .elevated(&theme, design::POP)
            .max_w(px(220.0))
            .relative()
            .left(px(self.grab.0 + 16.0))
            .top(px(self.grab.1 + 14.0))
            .overflow_hidden()
            .whitespace_nowrap()
            .child(div().truncate().text_size(px(13.0)).text_color(theme.text).child(self.name.clone()));
        probe::named(card, move || probe.to_string())
    }
}

impl SettingsView {
    /// The line of the computer called `name`, at `ix` of the list, made a thing to take by hand and a place to let go on. The line that the carried computer
    /// would take the place of is lit (`machine-lit-N` to a script); a press that does not move still opens the line.
    pub(super) fn reorderable(&self, name: &str, ix: usize, line: Div, cx: &mut Context<Self>) -> Stateful<Div> {
        let theme = self.theme;
        // Lit only while a computer is carried: a drag that ended outside every line leaves nothing lit behind.
        let lit = self.computers.over.as_deref() == Some(name) && cx.has_active_drag();
        let (taken, here, target) = (DraggedComputer { name: name.to_string() }, name.to_string(), name.to_string());
        line.id(("machine-drag", ix))
            .when(lit, |line| {
                line.relative()
                    .bg(design::selected(&theme, Tone::Card))
                    .child(probe::named(div().absolute().size(px(0.0)), move || format!("machine-lit-{ix}")))
            })
            .on_drag(taken, move |taken, grab, _, cx| {
                let (name, grab) = (SharedString::from(taken.name.clone()), (f32::from(grab.x), f32::from(grab.y)));
                cx.new(|_| NameGhost::new(name, theme, grab, "computer-ghost"))
            })
            // Every line hears every move of the drag: the one that has the pointer is lit and the one that had it is not.
            .on_drag_move::<DraggedComputer>(cx.listener(move |this, event: &gpui_kit::DragMoveEvent<DraggedComputer>, _, cx| {
                let inside = event.bounds.contains(&event.event.position);
                let carried = event.drag(cx).name.clone();
                this.computer_over_moved(&here, &carried, inside, cx);
            }))
            .on_drop(cx.listener(move |this, carried: &DraggedComputer, _, cx| {
                cx.stop_propagation();
                this.computer_drop(&carried.name, &target, cx);
            }))
    }

    /// The pointer moved while the computer `carried` is carried, and `inside` says whether it is on the line of `name`: that line is lit, as the place the
    /// computer would take. A computer is never lit over its own line.
    fn computer_over_moved(&mut self, name: &str, carried: &str, inside: bool, cx: &mut Context<Self>) {
        if inside && name != carried {
            if self.computers.over.as_deref() != Some(name) {
                self.computers.over = Some(name.to_string());
                cx.notify();
            }
        } else if self.computers.over.as_deref() == Some(name) {
            self.computers.over = None;
            cx.notify();
        }
    }

    /// The computer `carried` was let go on the line of `onto`: it takes that place. The list stands so at once, and the order is the pick that is written.
    fn computer_drop(&mut self, carried: &str, onto: &str, cx: &mut Context<Self>) {
        self.computers.over = None;
        if let Some(order) = machine_order::moved(&self.machine_names(), carried, onto) {
            self.write_machine_order(order, cx);
        }
        cx.notify();
    }

    /// The computer `name` was moved one place by the line's menu, up or down: the same order a drop on its neighbour makes. Nothing at an end of the list.
    pub(super) fn computer_step(&mut self, name: &str, up: bool, cx: &mut Context<SettingsView>) {
        self.computers.menu = None;
        if let Some(order) = machine_order::stepped(&self.machine_names(), name, up) {
            self.write_machine_order(order, cx);
        }
        cx.notify();
    }

    /// Whether the menu of the line of `name` has a place to move it to, up or down: the first line has none above and the last none below.
    pub(super) fn computer_can_step(&self, name: &str, up: bool) -> bool {
        machine_order::stepped(&self.machine_names(), name, up).is_some()
    }

    /// The names of the computers as the list stands: the whole of what the order key holds once it is written (a name of a computer that was forgotten is
    /// not among them, so the next write drops it from the file).
    fn machine_names(&self) -> Vec<String> {
        self.config.machines.iter().map(|machine| machine.name.trim().to_string()).collect()
    }

    /// The list stands in `order` at once, and the order is the pick that is written.
    fn write_machine_order(&mut self, order: Vec<String>, cx: &mut Context<SettingsView>) {
        self.config.machines = machine_order::sorted(std::mem::take(&mut self.config.machines), &order, |machine| machine.name.trim());
        self.config.machine_order = order.clone();
        self.pick(Pick::MachineOrder(order), cx);
    }
}
