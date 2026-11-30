// Rebuild the binary when the web UI changes, so the embedded assets are never stale.
fn main() {
    println!("cargo:rerun-if-changed=../frontend/dist");
    println!("cargo:rerun-if-changed=build.rs");
}
