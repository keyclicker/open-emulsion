//! Rebuild when the embedded data changes.

fn main() {
    println!("cargo:rerun-if-changed=../../data");
}
