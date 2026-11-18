//! What the page for people who write code for Windows says of the numbers of the file of the check, `.github/windows-errors.txt`.

const PAGE: &str = include_str!("../../docs/WINDOWS.md");

#[test]
fn the_page_for_windows_does_not_quote_the_numbers_of_the_file_of_the_check() {
    // The line of `.github/windows-errors.txt` goes down in the rounds that mend, so a page that quotes it is wrong at the next one: it names the file and what its numbers are.
    for line in PAGE.lines().filter(|line| line.contains(".github/windows-errors.txt")) {
        let quoted: Vec<&str> = line.split('`').skip(1).step_by(2).filter(|code| code.split(' ').count() == 3 && code.split(' ').all(|word| !word.is_empty() && word.bytes().all(|b| b.is_ascii_digit()))).collect();
        assert!(quoted.is_empty(), "docs/WINDOWS.md quotes the numbers {quoted:?} of the file that only goes down: {line}");
    }
}
