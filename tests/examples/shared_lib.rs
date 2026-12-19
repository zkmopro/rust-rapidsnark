//! Links rapidsnark into a shared library, as mopro projects do. `cargo test` builds it on every platform.

#[no_mangle]
pub extern "C" fn rapidsnark_smoke() -> bool {
    rust_rapidsnark::groth16_prover_zkey_file_wrapper("", vec![]).is_ok()
        && rust_rapidsnark::groth16_verify_wrapper("", "", "").is_ok()
}
