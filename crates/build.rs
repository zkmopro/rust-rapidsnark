use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const RAPIDSNARK_DOWNLOAD_SCRIPT: &str = include_str!("./download_rapidsnark.sh");

const LIB_DIR_ENV: &str = "RAPIDSNARK_LIB_DIR";
const BASE_URL_ENV: &str = "RAPIDSNARK_DOWNLOAD_BASE_URL";

const BLS_LIBS: [&str; 2] = ["bls12381fr", "bls12381fq"];

fn main() {
    println!("cargo:rerun-if-env-changed={LIB_DIR_ENV}");
    println!("cargo:rerun-if-env-changed={BASE_URL_ENV}");

    let target = env::var("TARGET").unwrap();
    let out_dir = env::var("OUT_DIR").expect("OUT_DIR not set");

    // See: https://github.com/zkmopro/chkstk_stub
    chkstk_stub::build();

    let lib_path = match env::var_os(LIB_DIR_ENV) {
        Some(dir) => PathBuf::from(dir),
        None => download_prebuilt(&out_dir, &target),
    };

    let compiler = cc::Build::new().get_compiler();
    let cpp_stdlib = if compiler.is_like_clang() {
        "c++"
    } else {
        "stdc++"
    };

    println!("cargo:rustc-link-search=native={}", lib_path.display());
    if env::var_os(LIB_DIR_ENV).is_some() {
        // Rerun when the user's libraries change, so the BLS check below stays current.
        println!("cargo:rerun-if-changed={}", lib_path.display());
    }

    // The x86_64 Linux static library is not position-independent, so a shared library can't
    // include it. librapidsnark.so holds everything the static libraries do.
    let cfg = |name: &str| env::var(format!("CARGO_CFG_TARGET_{name}")).unwrap_or_default();
    let downloaded = env::var_os(LIB_DIR_ENV).is_none();
    if downloaded && cfg("OS") == "linux" && cfg("ARCH") == "x86_64" {
        println!("cargo:rustc-link-lib=dylib=rapidsnark");
        return;
    }

    println!("cargo:rustc-link-lib=static=rapidsnark");
    println!("cargo:rustc-link-lib={cpp_stdlib}");
    if target.contains("android") {
        // pthread is included in libc in android
        println!("cargo:rustc-link-lib=c");
    } else {
        println!("cargo:rustc-link-lib=pthread");
    }
    println!("cargo:rustc-link-lib=static=fr");
    println!("cargo:rustc-link-lib=static=fq");
    // rapidsnark builds before v0.1.0 lack the BLS12-381 libraries, so link them only when present.
    let bls_libs: Vec<&str> = BLS_LIBS
        .iter()
        .copied()
        .filter(|lib| lib_path.join(format!("lib{lib}.a")).exists())
        .collect();
    for lib in &bls_libs {
        println!("cargo:rustc-link-lib=static={lib}");
    }
    println!("cargo:rustc-link-lib=static=gmp");

    if !(env::var("CARGO_CFG_TARGET_OS").unwrap().contains("ios")
        || env::var("CARGO_CFG_TARGET_OS").unwrap().contains("android"))
    {
        println!("cargo:rustc-link-lib=dylib=fr");
        println!("cargo:rustc-link-lib=dylib=fq");
        for lib in &bls_libs {
            println!("cargo:rustc-link-lib=dylib={lib}");
        }
        println!("cargo:rustc-link-lib=dylib=gmp");
    }
}

fn download_prebuilt(out_dir: &str, target: &str) -> PathBuf {
    let lib_path = Path::new(out_dir).join("rapidsnark").join(target);

    let script_path = Path::new(out_dir).join("download_rapidsnark.sh");
    fs::write(&script_path, RAPIDSNARK_DOWNLOAD_SCRIPT).expect("Failed to write build script");

    let status = Command::new("sh")
        .arg(&script_path)
        .status()
        .unwrap_or_else(|e| panic!("Failed to run the rapidsnark download script: {e}"));

    if !status.success() {
        panic!(
            "Failed to fetch the rapidsnark prebuilt for {target}. Set {BASE_URL_ENV} to fetch \
             from a mirror, or {LIB_DIR_ENV} to link libraries you already have."
        );
    }

    lib_path
}
