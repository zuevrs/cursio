//! One table of install lines (A1 of `fix164_first_hour_agents`): the card of an agent (`VendorSpec::install`) is the only place that writes its
//! lines. The first screen, the Thread's band of an agent that is not installed and the Agents page all read it, so a line is the same in the
//! three and stands in the same place. The table beside the catalogue (`META`) keeps the agents that have no card.

use super::*;
use crate::vendors::VendorId;

#[test]
fn the_table_beside_the_catalogue_has_no_install_line_for_an_agent_that_has_a_card() {
    for id in VendorId::ALL {
        let name = id.spec().display_name;
        if let Some(meta) = META.iter().find(|meta| meta.name == name) {
            assert!(meta.install.is_empty(), "{name}: its lines are the card's (`VendorSpec::install`), a second table must not hold any");
        }
    }
}
