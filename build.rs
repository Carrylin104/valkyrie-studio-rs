use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=assets/valkyrie_studio.ico");
    println!("cargo:rerun-if-changed=assets/app.rc");

    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if target_os != "windows" {
        return;
    }

    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let obj = out_dir.join("app_icon.o");

    // Compile Windows .ico resource with windres (from WinLibs / MinGW) if present on PATH
    let ok_res = Command::new("windres")
        .args([
            "-I",
            "assets",
            "assets/app.rc",
            "-O",
            "coff",
            "-o",
            obj.to_str().unwrap(),
        ])
        .status()
        .map(|s| s.success())
        .unwrap_or(false);

    if ok_res {
        println!("cargo:rustc-link-arg={}", obj.display());
    }
}
