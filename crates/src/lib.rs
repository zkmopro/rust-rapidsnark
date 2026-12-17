//! Rust bindings for rapidsnark proving.
//!
//! The static libraries are downloaded at build time from the upstream
//! [iden3/rapidsnark] GitHub release. Prebuilt libraries cover:
//! - aarch64-apple-ios
//! - aarch64-apple-ios-sim
//! - aarch64-apple-darwin
//! - x86_64-apple-darwin
//! - aarch64-linux-android
//! - x86_64-linux-android
//! - x86_64 linux
//! - arm64 linux
//!
//! Upstream publishes no x86_64 build of `libfr.a` and `libfq.a` for the iOS
//! simulator, so `x86_64-apple-ios` requires libraries supplied through
//! `RAPIDSNARK_LIB_DIR`.
//!
//! A target outside that list falls back to the generic build for its
//! architecture, which may not link. Compiling for aarch64-linux-generic, for
//! instance, falls back to the arm64 Linux build.
//!
//! Two environment variables control where the libraries come from:
//! - `RAPIDSNARK_LIB_DIR` links `librapidsnark.a`, `libfr.a`, `libfq.a`, `libgmp.a` and
//!   the BLS12-381 libraries `libbls12381fr.a` and `libbls12381fq.a` (when present)
//!   out of a directory you provide, skipping the download.
//! - `RAPIDSNARK_DOWNLOAD_BASE_URL` fetches the pinned assets from a mirror
//!   rather than from GitHub.
//!
//! [iden3/rapidsnark]: https://github.com/iden3/rapidsnark
//!

use std::collections::HashMap;
use std::str::FromStr;

use anyhow::Result;
use num_bigint::{BigInt, Sign};

/// A function that converts named inputs to a full witness. This should be generated using e.g.
/// [rust-witness](https://crates.io/crates/rust-witness).
pub type WtnsFn = fn(HashMap<String, Vec<BigInt>>) -> Vec<BigInt>;

/// A structure representing a proof and public signals.
#[derive(Debug)]
pub struct ProofResult {
    pub proof: String,
    pub public_signals: String,
}

#[link(name = "rapidsnark", kind = "static")]
extern "C" {
    pub fn groth16_prover_zkey_file(
        zkey_file_path: *const std::os::raw::c_char,
        wtns_buffer: *const std::os::raw::c_void,
        wtns_size: std::ffi::c_ulonglong,
        proof_buffer: *mut std::os::raw::c_char,
        proof_size: *mut std::ffi::c_ulonglong,
        public_buffer: *mut std::os::raw::c_char,
        public_size: *mut std::ffi::c_ulonglong,
        error_msg: *mut std::os::raw::c_char,
        error_msg_maxsize: std::ffi::c_ulonglong,
    ) -> i32;

    pub fn groth16_verify(
        proof: *const std::os::raw::c_char,
        inputs: *const std::os::raw::c_char,
        verification_key: *const std::os::raw::c_char,
        error_msg: *mut std::os::raw::c_char,
        error_msg_maxsize: std::ffi::c_ulong,
    ) -> i32;
}

use num_traits::ops::bytes::ToBytes;
use std::io::{self};

/// Parse bigints to `wtns` format over the BN254 scalar field.<br/>
/// Use [`parse_bigints_to_witness_with_prime`] for any other curve.
pub fn parse_bigints_to_witness(bigints: Vec<BigInt>) -> io::Result<Vec<u8>> {
    let q = BigInt::from_str(
        "21888242871839275222246405745257275088548364400416034343698204186575808495617",
    )
    .unwrap();
    parse_bigints_to_witness_with_prime(bigints, &q)
}

/// Parse bigints to `wtns` format over the field with the given prime, e.g. the BLS12-381
/// scalar field. rapidsnark rejects a witness whose prime differs from the zkey's.<br/>
/// Reference: [witnesscalc/src/witnesscalc.cpp](https://github.com/0xPolygonID/witnesscalc/blob/4a789880727aa0df50f1c4ef78ec295f5a30a15e/src/witnesscalc.cpp)
pub fn parse_bigints_to_witness_with_prime(
    bigints: Vec<BigInt>,
    prime: &BigInt,
) -> io::Result<Vec<u8>> {
    if prime.sign() != Sign::Plus {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "prime must be positive",
        ));
    }
    let mut buffer = Vec::new();
    let version: u32 = 2;
    let n_sections: u32 = 2;
    let n8: u32 = prime.bits().div_ceil(64) as u32 * 8;
    let n_witness_values: u32 = bigints.len() as u32;

    // Write the format bytes (4 bytes)
    let wtns_format = "wtns".as_bytes();
    buffer.extend_from_slice(wtns_format);

    // Write version (4 bytes)
    buffer.extend_from_slice(&version.to_le_bytes());

    // Write number of sections (4 bytes)
    buffer.extend_from_slice(&n_sections.to_le_bytes());

    // Iterate through sections to write the data
    // Section 1 (Field parameters)
    let section_id_1: u32 = 1;
    let section_length_1: u64 = 8 + n8 as u64;
    buffer.extend_from_slice(&section_id_1.to_le_bytes());
    buffer.extend_from_slice(&section_length_1.to_le_bytes());

    // Write n8 (4 bytes), the prime (n8 bytes), and n_witness_values (4 bytes)
    buffer.extend_from_slice(&n8.to_le_bytes());
    let mut prime_bytes = prime.to_bytes_le().1;
    prime_bytes.resize(n8 as usize, 0);
    buffer.extend_from_slice(&prime_bytes);
    buffer.extend_from_slice(&n_witness_values.to_le_bytes());

    // Section 2 (Witness data)
    let section_id_2: u32 = 2;
    let section_length_2: u64 = bigints.len() as u64 * n8 as u64; // Witness data size
    buffer.extend_from_slice(&section_id_2.to_le_bytes());
    buffer.extend_from_slice(&section_length_2.to_le_bytes());

    // Write the witness data (each BigInt to n8 bytes)
    for bigint in bigints {
        let mut bytes = bigint.to_le_bytes();
        bytes.resize(n8 as usize, 0); // Ensure each BigInt is padded to n8 bytes
        buffer.extend_from_slice(&bytes);
    }

    // Return the buffer containing the complete witness data
    Ok(buffer)
}

/// The upstream verifier copies error text with `strncpy`, which leaves no NUL when the message
/// fills the buffer. Callers pass `len - 1` as the limit so the last byte stays zero, and this still
/// never reads past the slice.
fn error_message(buf: &[u8]) -> String {
    std::ffi::CStr::from_bytes_until_nul(buf)
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|_| "unterminated error message".to_string())
}

/// Wrapper for `groth16_prover_zkey_file`
pub fn groth16_prover_zkey_file_wrapper(
    zkey_path: &str,
    wtns_buffer: Vec<u8>,
) -> Result<ProofResult> {
    let formatted_zkey_path = std::ffi::CString::new(zkey_path).unwrap();
    let wtns_size = wtns_buffer.len() as std::ffi::c_ulonglong;

    let mut proof_buffer = vec![0u8; 4 * 1024 * 1024]; // Adjust size as needed
    let mut proof_size: std::ffi::c_ulonglong = 4 * 1024 * 1024;
    let proof_ptr = proof_buffer.as_mut_ptr() as *mut std::ffi::c_char;

    let mut public_buffer = vec![0u8; 4 * 1024 * 1024]; // Adjust size as needed
    let mut public_size: std::ffi::c_ulonglong = 4 * 1024 * 1024;
    let public_ptr = public_buffer.as_mut_ptr() as *mut std::ffi::c_char;

    let mut error_msg = vec![0u8; 256]; // Error message buffer
    let error_msg_ptr = error_msg.as_mut_ptr() as *mut std::ffi::c_char;

    unsafe {
        let result = groth16_prover_zkey_file(
            formatted_zkey_path.as_ptr() as *const std::ffi::c_char,
            wtns_buffer.as_ptr() as *const std::os::raw::c_void, // Witness buffer
            wtns_size,
            proof_ptr,
            &mut proof_size,
            public_ptr,
            &mut public_size,
            error_msg_ptr,
            (error_msg.len() - 1) as std::ffi::c_ulonglong,
        );
        if result != 0 {
            return Err(anyhow::anyhow!(
                "Proof generation failed: {}",
                error_message(&error_msg)
            ));
        }
        // Convert both strings
        let proof = std::ffi::CStr::from_ptr(proof_ptr)
            .to_string_lossy()
            .into_owned();
        let public_signals = std::ffi::CStr::from_ptr(public_ptr)
            .to_string_lossy()
            .into_owned();
        Ok(ProofResult {
            proof,
            public_signals,
        })
    }
}

/// Wrapper for `groth16_verify`
pub fn groth16_verify_wrapper(proof: &str, inputs: &str, verification_key: &str) -> Result<bool> {
    let proof_cstr = std::ffi::CString::new(proof).unwrap();
    let inputs_cstr = std::ffi::CString::new(inputs).unwrap();
    let verification_key_cstr = std::ffi::CString::new(verification_key).unwrap();

    let mut error_msg = vec![0u8; 256]; // Error message buffer
    let error_msg_ptr = error_msg.as_mut_ptr() as *mut std::ffi::c_char;
    unsafe {
        let result = groth16_verify(
            proof_cstr.as_ptr() as *const std::ffi::c_char,
            inputs_cstr.as_ptr() as *const std::ffi::c_char,
            verification_key_cstr.as_ptr() as *const std::ffi::c_char,
            error_msg_ptr,
            (error_msg.len() - 1) as std::ffi::c_ulong,
        );
        if result == 2 {
            return Err(anyhow::anyhow!(
                "Proof verification failed: {}",
                error_message(&error_msg)
            ));
        }
        Ok(result == 0)
    }
}
