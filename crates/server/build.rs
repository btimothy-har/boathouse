//! The web app is built into `web/dist` and embedded from there. Cargo watches that folder, so it has to exist also when
//! nobody has built the web app yet: watching a missing one would build this crate again every time.

fn main() {
    let dist = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../web/dist");
    std::fs::create_dir_all(&dist).expect("make web/dist");
    println!("cargo:rerun-if-changed={}", dist.display());
}
