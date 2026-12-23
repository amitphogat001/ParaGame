// The Rust GNU toolchain does not ship an import library for imm32.dll,
// which the windowing library needs, so a copy lives in lib/.
fn main() {
    let root = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    println!("cargo:rustc-link-search=native={root}/lib");
    println!("cargo:rerun-if-changed=lib");
}
