//! What the second hostile pass over the sessions left (b1591): a last line that is longer than what is read of the end of a file hid the exchanges
//! before it. In the cells of that pass (`hostile_night2_tests`, which this is a part of, so that its lab and its lines are the same).

use super::*;

const BOTH: [&str; 4] = ["user: q0", "agent: a0", "user: q1", "agent: a1"];

/// A line that no one says, in the words of any agent: a tool's output of `bytes` bytes, with its end.
fn tool_line(bytes: usize) -> Vec<u8> {
    let mut line = format!("{{\"type\":\"tool\",\"output\":\"{}\"}}", "x".repeat(bytes)).into_bytes();
    line.push(b'\n');
    line
}

#[test]
fn a_last_line_longer_than_what_is_read_does_not_hide_the_exchanges_before_it() {
    for product in [Product::Claude, Product::Codex, Product::Omp, Product::Pi] {
        let exchanges = [exchange(product, 0), exchange(product, 1)].concat();
        let answer = |size: usize| agent_line(product, &"y".repeat(size));
        let mut cells: Vec<(&str, Vec<u8>, Vec<&str>)> = Vec::new();
        cells.push(("a last line of 20 MB with no end", [exchanges.clone(), vec![b'x'; 20 << 20]].concat(), BOTH.to_vec()));
        cells.push(("a last line of 20 MB with its end", [exchanges.clone(), vec![b'x'; 20 << 20], b"\n".to_vec()].concat(), BOTH.to_vec()));
        cells.push(("a last line of 9 MB that is one whole answer", [exchanges.clone(), answer(9 << 20).into_bytes(), b"\n".to_vec()].concat(), BOTH.to_vec()));
        cells.push(("9 MB of tool lines of 1 MB after the exchanges", [exchanges.clone(), tool_line((1 << 20) - 64).repeat(9)].concat(), BOTH.to_vec()));
        cells.push((
            "the exchanges between two lines of 9 MB",
            [vec![b'x'; 9 << 20], b"\n".to_vec(), exchanges.clone(), answer(9 << 20).into_bytes()].concat(),
            BOTH.to_vec(),
        ));
        // Nothing is said in the file: no number of windows is read for it, and the answer is none.
        cells.push(("one line of 20 MB and nothing else", vec![b'x'; 20 << 20], Vec::new()));
        let mut matrix = Matrix::new(&format!("tail long end {}", product.key()));
        for (damage, bytes, expected) in cells {
            matrix.cell(damage, bytes.len() as u64, || {
                let (_scratch, path) = written(&bytes);
                let got = said_by(&last_exchanges(product, &path, EXCHANGES));
                if got == expected { Ok(()) } else { Err(format!("read {got:?}, wanted {expected:?}")) }
            });
        }
        matrix.end();
    }
}

#[test]
fn what_is_looked_for_before_a_long_end_is_looked_for_as_far_as_eight_windows_and_no_farther() {
    // 80 MB of lines that say nothing lie after the exchanges: they are farther than the windows that are read, and the file says none.
    let bytes = [exchange(Product::Claude, 0), exchange(Product::Claude, 1), tool_line((1 << 20) - 64).repeat(80)].concat();
    let mut matrix = Matrix::new("tail reach");
    matrix.cell("80 MB of lines that say nothing after the exchanges", bytes.len() as u64, || {
        let (_scratch, path) = written(&bytes);
        let got = said_by(&last_exchanges(Product::Claude, &path, EXCHANGES));
        if got.is_empty() { Ok(()) } else { Err(format!("read {got:?} from farther than the reach")) }
    });
    matrix.end();
}
