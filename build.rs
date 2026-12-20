#[path = "src/fingerprint.rs"]
mod fingerprint;
fn main() {
    for path in [
        "src",
        "ui",
        "static",
        "bridge",
        "build.rs",
        "Cargo.toml",
        "Cargo.lock",
        "package.json",
        "package-lock.json",
    ] {
        println!("cargo:rerun-if-changed={path}");
    }
    let hash = fingerprint::inputs(std::path::Path::new(".")).expect("Build UI before Rust");
    println!("cargo:rustc-env=AI_HUB_SOURCE={hash}");
}
