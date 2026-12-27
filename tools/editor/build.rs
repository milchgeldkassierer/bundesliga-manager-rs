fn main() {
    println!("cargo:rustc-check-cfg=cfg(bmp_editor)");
    println!("cargo:rustc-cfg=bmp_editor");
}
