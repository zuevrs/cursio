//! The engine reports the application's release version. A commit or a GUI edit must not rebuild it.
fn main() {
    // A dependency of an application test is a normal library, so rustc does not set cfg(test) for it.
    println!("cargo:rustc-check-cfg=cfg(test_support)");
    if cfg!(feature = "test-support") {
        println!("cargo:rustc-cfg=test_support");
    }
    // Standalone engine tests have no application build script to stamp the binary.
    println!("cargo:rerun-if-env-changed=CURSIO_BUILD");
    let build = std::env::var("CURSIO_BUILD").unwrap_or_default();
    let build = build.trim();
    println!("cargo:rustc-env=CURSIO_BUILD={}", if build.is_empty() { "dev" } else { build });
    println!("cargo:rerun-if-changed=../Cargo.toml");
    let manifest = std::fs::read_to_string("../Cargo.toml").expect("application manifest");
    let version = manifest.lines().find_map(|line| line.strip_prefix("version = \"")?.strip_suffix('"'))
        .expect("application version");
    println!("cargo:rustc-env=CURSIO_VERSION={version}");
    println!("cargo:rerun-if-env-changed=CURSIO_RELEASE_REPO");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") && std::env::var_os("CURSIO_RELEASE_REPO").is_none() {
        let root = std::env::current_dir().expect("core directory");
        println!("cargo:rustc-env=CURSIO_DEV_ROOT={}", root.parent().expect("workspace").display());
    }
}
