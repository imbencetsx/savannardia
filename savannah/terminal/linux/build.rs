//! Links Ghostty's library, which savannah/linux/terminal.sh builds first.
fn main() {
    println!("cargo:rerun-if-env-changed=GHOSTTY_VT");
    if let Ok(folder) = std::env::var("GHOSTTY_VT") {
        println!("cargo:rustc-link-search=native={folder}");
        println!("cargo:rustc-link-lib=static=ghostty-vt");
    }
}
