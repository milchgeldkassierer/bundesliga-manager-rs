use std::{env, fs, path::PathBuf};

fn main() {
    println!("cargo:rustc-check-cfg=cfg(bmp_editor)");
    // Only the file catalogue is compiled into bmp.exe.
    let mut index = String::new();
    println!("cargo:rerun-if-changed=hd-files.txt");
    for name in include_str!("hd-files.txt").lines() {
        let path = format!("../../HD/{name}");
        println!("cargo:rerun-if-changed={path}");
        let bytes = fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
        index.push_str(&format!(
            "{:08x} {} {name}\n",
            crc32fast::hash(&bytes),
            bytes.len()
        ));
    }
    fs::write(
        PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("hd-index"),
        index,
    )
    .unwrap();
}
