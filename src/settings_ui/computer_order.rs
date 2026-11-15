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

/// What follows the pointer while a computer is carried: its name in a small card, to the lower right of the pointer so that it never hides the line the
/// pointer is over, which is what has to be read.
struct ComputerGhost {
    name: SharedString,
    theme: Theme,
    /// Where in its line the computer was taken: the card stands at the lower right of the pointer from there.
    grab: (f32, f32),
}

impl Render for ComputerGhost {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let card = div()
            .elevated(&theme, design::POP)
            .max_w(px(220.0))
            .relative()
            .left(px(self.grab.0 + 16.0))
            .top(px(self.grab.1 + 14.0))
            .overflow_hidden()
            .whitespace_nowrap()
            .child(div().truncate().text_size(px(13.0)).text_color(theme.text).child(self.name.clone()));
        probe::named(card, || "computer-ghost".to_string())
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
                cx.new(|_| ComputerGhost { name, theme, grab })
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
        let names: Vec<String> = self.config.machines.iter().map(|machine| machine.name.trim().to_string()).collect();
        if let Some(order) = machine_order::moved(&names, carried, onto) {
            self.config.machines = machine_order::sorted(std::mem::take(&mut self.config.machines), &order, |machine| machine.name.trim());
            self.config.machine_order = order.clone();
            self.pick(Pick::MachineOrder(order), cx);
        }
        cx.notify();
    }
}
