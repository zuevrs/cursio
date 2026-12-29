//! What the second hostile pass over the sessions left (b1593): one session that lies in two files. In the cells of that pass (`hostile_night2_tests`, which this is a part of, so that its lab and its lines are the same).

use super::*;

/// The session `twin` in two files of one project, the newer a copy of the older (a backup, or what a sync left): `cp` makes a file with the same
/// lines, and so the same id, under another name.
fn twin_row(product: Product) -> Result<(), String> {
    let lab = Lab::new();
    lab.put_good(product);
    let text = text_of(product, "twin", &asked_of("twin"), &lab.cwd);
    lab.put(product, Lab::name_of(product, "twin").as_ref(), text.as_bytes(), 2 * HOUR);
    let newer_name = Lab::name_of(product, "twin").replace("2026-09-20", "2026-09-21");
    let newer = lab.put(product, newer_name.as_ref(), text.as_bytes(), HOUR / 2);
    for (what, list) in [("the panel's list", earlier_listed(&lab.root, &lab.homes, 50, lab.now)), ("what the spend counts", earlier(&lab.root, &lab.homes, 50, lab.now))] {
        let twins: Vec<&Past> = list.iter().filter(|past| past.product == product && past.id == "twin").collect();
        if twins.len() != 1 {
            return Err(format!("{what} has {} rows for the one session: {:?}", twins.len(), list.iter().map(|past| (past.id.as_str(), past.file.as_deref())).collect::<Vec<_>>()));
        }
        if twins[0].file.as_deref() != Some(newer.as_path()) {
            return Err(format!("{what} has the row of {:?}, and the newer copy is {newer:?}", twins[0].file));
        }
        for id in GOOD {
            if list.iter().filter(|past| past.product == product && past.id == id).count() != 1 {
                return Err(format!("{what} does not have {id} once"));
            }
        }
    }
    Ok(())
}

#[test]
fn one_session_that_is_in_two_files_is_one_row_of_the_list_of_each_agent_and_its_row_is_the_newer_copy() {
    for product in [Product::Codex, Product::Omp, Product::Pi] {
        let mut matrix = Matrix::new(&format!("twin {}", product.key()));
        matrix.cell("a copy under another name", 1 << 10, || twin_row(product));
        matrix.end();
    }
}
