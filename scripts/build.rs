use std::{env, path::{Path, PathBuf}, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=src/shim/main.rs");
    println!("cargo:rerun-if-changed=src/shim/format.rs");

    let target_os = env::var("CARGO_CFG_TARGET_OS").expect("CARGO_CFG_TARGET_OS is not set.");

    // Unix does not use the Windows shim.
    if target_os != "windows" {
        return;
    }

    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());

    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());

    let target = env::var("TARGET").unwrap();
    let rustc = env::var("RUSTC").unwrap();

    let source = manifest_dir.join("src/shim/main.rs");
    let output = out_dir.join("binage-shim.exe");
    let gui_output = out_dir.join("binage-shim-gui.exe");

    compile_shim(&rustc, &target, &source, &output, false);
    compile_shim(&rustc, &target, &source, &gui_output, true);

    println!("cargo:rerun-if-env-changed=RUSTC");
    println!("cargo:rerun-if-env-changed=TARGET");
    println!("cargo:rustc-env=BINAGE_SHIM_PATH={}", output.display());
    println!(
        "cargo:rustc-env=BINAGE_GUI_SHIM_PATH={}",
        gui_output.display()
    );
}

fn compile_shim(rustc: &str, target: &str, source: &Path, output: &Path, gui: bool) {
    let mut command = Command::new(rustc);

    command
        .arg("--crate-name")
        .arg("binage_shim")
        .arg("--crate-type")
        .arg("bin")
        .args([
            "-C",
            "panic=abort",
            "-C",
            "codegen-units=1",
            "-C",
            "strip=symbols",
            "-C",
            "lto=fat",
        ])
        .arg("--edition=2021")
        .arg("--target")
        .arg(target)
        .arg("-o")
        .arg(output);

    if gui {
        command.arg("--cfg").arg("binage_gui_shim");
    }

    // Match the Cargo build profile.
    if env::var("PROFILE").as_deref() == Ok("release") {
        command.arg("-C").arg("opt-level=3");
    } else {
        command.arg("-C").arg("opt-level=0");
    }

    command.arg(source);

    let status = command
        .status()
        .expect("Executing rustc for the shim failed.");

    if !status.success() {
        panic!("The binage shim failed to compile.");
    }
}
