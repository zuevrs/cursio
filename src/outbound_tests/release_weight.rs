//! What makes the program of a release as light and as quick as its build can make it, and makes it once: the script that bundles it turns incremental compilation off for a
//! release and the workflow that builds one says the same, and the Build step of the workflow asks cargo for the app the way `bundle.sh` does, or cargo would make the
//! program twice. Nothing here builds: the files are read as text (`release/bundle_arch_test.sh` runs the script with stand-in programs).

fn read(rel: &str) -> String {
    std::fs::read_to_string(crate::testkit::tree::root().join(rel)).unwrap_or_else(|why| panic!("{rel} was not read: {why}"))
}

/// The lines of a script that are not only a comment, trimmed.
fn code(text: &str) -> Vec<&str> {
    text.lines().map(str::trim).filter(|line| !line.is_empty() && !line.starts_with('#')).collect()
}

/// A release is built whole: with incremental compilation cargo cuts each crate into 256 pieces and optimises them one by one, the program is bigger,
/// and `[profile.release]` has it on for the sake of every own build. So a release turns it off, in the script (behind the word that makes a release, and before the
/// build) and in the env of the workflow's job, where its Build step and the compile of the script see the same thing: a compile that sees another value is another build.
#[test]
fn a_release_is_built_whole_by_the_script_and_by_the_workflow_alike() {
    let script = read("bundle.sh");
    let lines = code(&script);
    assert_eq!(lines.iter().filter(|line| line.contains("CARGO_INCREMENTAL")).count(), 1, "bundle.sh says it in one place");
    let set = lines.iter().position(|line| *line == "export CARGO_INCREMENTAL=\"${CARGO_INCREMENTAL:-0}\"").expect("bundle.sh turns incremental compilation off, unless the caller said otherwise");
    assert!(lines[set - 1].contains("CURSIO_RELEASE_REPO"), "a release only, the bundle that anyone builds for themselves is built as it was: {}", lines[set - 1]);
    let build = lines.iter().position(|line| line.starts_with("cargo build --release")).expect("bundle.sh builds");
    assert!(set < build, "it is said before the build, not after it");

    let workflow = read(".github/workflows/release.yml");
    let lines = code(&workflow);
    let repo = lines.iter().position(|line| line.starts_with("CURSIO_RELEASE_REPO:")).expect("the job has the repository of the release in its env");
    assert_eq!(lines[repo + 1], "CARGO_INCREMENTAL: \"0\"", "the job's env turns it off beside the repository of the release: {}", lines[repo + 1]);
}

/// The release of Windows is built whole as well. `release/windows/package.ps1`, the twin of `bundle.sh`, builds with `cargo build --locked --release`, and `[profile.release]` has incremental
/// compilation on for the sake of every own build. Measured on a Windows computer, the program with its window is 148,417,024 bytes built whole against 149,833,216 (-0.9%) and the build takes 1,003 s
/// against 1,594 s; the program that has no window is 37,665,280 against 40,924,160 bytes (-8.0%). So the script turns it off for a release (the part for a repository of releases), before the build,
/// and leaves a value that the caller has; a zip that anyone makes for themselves is built as it always was.
#[test]
fn a_release_of_windows_is_built_whole_as_the_release_of_the_mac_is() {
    let script = read("release/windows/package.ps1");
    let lines = code(&script);
    assert_eq!(lines.iter().filter(|line| line.contains("CARGO_INCREMENTAL")).count(), 1, "package.ps1 says it in one place");
    let set = lines
        .iter()
        .position(|line| *line == "if (-not $env:CARGO_INCREMENTAL) { $env:CARGO_INCREMENTAL = '0' }")
        .expect("package.ps1 turns incremental compilation off, unless the caller said otherwise");
    let release = lines.iter().position(|line| *line == "if ($ReleaseRepo) {").expect("package.ps1 has a part for the repository of a release");
    let other = release + lines[release..].iter().position(|line| *line == "} else {").expect("the part for a release has an end");
    assert!(release < set && set < other, "a release only, the zip that anyone makes for themselves is built as it was: lines {release}, {set} and {other} of the code");
    let build = lines.iter().position(|line| line.contains("& cargo build ")).expect("package.ps1 builds");
    assert!(set < build, "it is said before the build, not after it");
}

/// The Build step of the workflow makes the program that `bundle.sh` bundles, and bundle.sh runs `cargo build --release` again behind it, which finds the program fresh
/// only when it asks for the same thing. The feature of the app swaps the whole renderer, so a build without it is another set of crates: the compile of the step would be
/// made for nothing, and the bundle would make the program a second time.
#[test]
fn the_build_step_of_the_workflow_builds_the_features_that_the_script_builds() {
    let script = read("bundle.sh");
    let features = code(&script)
        .into_iter()
        .find_map(|line| line.strip_prefix("features=\"--features ")?.strip_suffix('"'))
        .expect("bundle.sh says which features the app is built with");
    assert!(!features.is_empty() && !features.contains(' '), "one feature, as the script says it: {features:?}");
    let workflow = read(".github/workflows/release.yml");
    let builds: Vec<&str> = code(&workflow).into_iter().filter(|line| line.starts_with("cargo build ")).collect();
    assert_eq!(builds.len(), 1, "the workflow builds the app in one place: {builds:?}");
    assert!(builds[0].contains(&format!("--features {features}")), "the Build step does not ask for the features of bundle.sh ({features}): {}", builds[0]);
    assert!(builds[0].contains("--locked --release"), "{}", builds[0]);
}
