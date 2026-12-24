use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=assets/tob_icon.ico");
    println!("cargo:rerun-if-changed=assets/tob_icon.png");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let ico_path = manifest_dir.join("assets").join("tob_icon.ico");
    if !ico_path.exists() {
        println!("cargo:warning=assets/tob_icon.ico not found; skipping exe icon embedding");
        return;
    }

    let rc_path = out_dir.join("tob_icon.rc");
    fs::write(&rc_path, "1 ICON \"assets/tob_icon.ico\"\n")
        .expect("failed to write tob_icon.rc");

    let target_env = env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    if target_env == "msvc" {
        if let Some(rc_exe) = find_rc_exe() {
            let res_path = out_dir.join("tob_icon.res");
            let status = Command::new(&rc_exe)
                .current_dir(&manifest_dir)
                .arg("/nologo")
                .arg("/fo")
                .arg(&res_path)
                .arg(&rc_path)
                .status()
                .expect("failed to invoke rc.exe");
            assert!(status.success(), "rc.exe failed to compile tob_icon.rc");
            println!("cargo:rustc-link-arg-bins={}", res_path.display());
        } else {
            println!("cargo:warning=rc.exe not found; exe icon was not embedded");
        }
    } else if let Some(windres) = find_windres() {
        let obj_path = out_dir.join("tob_icon.o");
        let status = Command::new(&windres)
            .current_dir(&manifest_dir)
            .arg(&rc_path)
            .arg("-O")
            .arg("coff")
            .arg("-o")
            .arg(&obj_path)
            .status()
            .expect("failed to invoke windres");
        assert!(status.success(), "windres failed to compile tob_icon.rc");
        println!("cargo:rustc-link-arg-bins={}", obj_path.display());
    } else {
        println!("cargo:warning=No Windows resource compiler found; exe icon was not embedded");
    }
}

fn find_rc_exe() -> Option<PathBuf> {
    if Command::new("rc.exe").arg("/?").output().is_ok() {
        return Some(PathBuf::from("rc.exe"));
    }

    let kits_root = Path::new(r"C:\Program Files (x86)\Windows Kits\10\bin");
    if let Ok(entries) = fs::read_dir(kits_root) {
        let mut versions: Vec<PathBuf> = entries
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.is_dir())
            .collect();
        versions.sort();
        versions.reverse();
        for ver in versions {
            let candidate = ver.join("x64").join("rc.exe");
            if candidate.exists() {
                return Some(candidate);
            }
        }
    }
    None
}

fn find_windres() -> Option<PathBuf> {
    for bin in ["x86_64-w64-mingw32-windres", "windres"] {
        if Command::new(bin).arg("--version").output().is_ok() {
            return Some(PathBuf::from(bin));
        }
    }
    None
}
