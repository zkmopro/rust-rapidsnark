# Rust Rapidsnark

[![Crates.io](https://img.shields.io/crates/v/rust-rapidsnark?label=rust-rapidsnark)](https://crates.io/crates/rust-rapidsnark)

This project provides a Rust adapter for compiling and linking [Rapidsnark](https://github.com/iden3/rapidsnark) into a native library for target platforms (e.g., mobile devices). It includes macros and functions to facilitate the integration of proof generation into Rust codebases.

## Requirements

### Rust toolchain

```
cargo 1.89.0 (c24e10642 2025-06-23)
```

## Usage

Include the crate in your `Cargo.toml`:

```toml
[dependencies]
rust-rapidsnark = "0.2"

[build-dependencies]
rust-rapidsnark = "0.2"
```

It doesn't include the witness generation functions, you need to use one of the following crates to generate the witness:

-   [rust-witness](https://github.com/chancehudson/rust-witness)
-   [witnesscalc-adapter](https://github.com/zkmopro/witnesscalc_adapter)
-   [circom-witnesscalc](https://github.com/iden3/circom-witnesscalc)
-   [wasmer](https://github.com/wasmerio/wasmer)

For example, building witness with `witnesscalc-adapter`:

```rust
witnesscalc_adapter::witness!(multiplier2);
let json_input_string = "{\"a\": [\"2\"], \"b\": [\"3\"]}";;
let wtns_buffer = multiplier2_witness(json_input_string).unwrap();
```

### Calculate the proof

Calculate the proof by using the `groth16_prover_zkey_file_wrapper` function.
It will take a `wtns` bytes array like the output of [witnesscalc](https://github.com/0xPolygonID/witnesscalc) or [snarkjs](https://github.com/iden3/snarkjs).

```rust
let zkey_path = "./test-vectors/multiplier2_final.zkey";
let proof = rust_rapidsnark::groth16_prover_zkey_file_wrapper(zkey_path, wtns_buffer).unwrap();
```

### BLS12-381

Groth16 proofs on BLS12-381 work through the same two functions. The zkey tells rapidsnark which curve to use. `parse_bigints_to_witness` writes the BN254 prime into the `wtns` header, and rapidsnark rejects a witness whose prime differs from the zkey's. For a BLS12-381 circuit, use `parse_bigints_to_witness_with_prime` instead:

```rust
let bls_r = BigInt::from_str(
    "52435875175126190479447740508185965837690552500527637822603658699938581184513",
)?;
let wtns_buffer = rust_rapidsnark::parse_bigints_to_witness_with_prime(witness, &bls_r)?;
```

### Verify the proof

Verify the proof by using the `groth16_verifier_zkey_file_wrapper` function.

```rust
let vkey = std::fs::read_to_string("./test-vectors/keccak256_256_test.vkey.json")?;
let valid = rust_rapidsnark::groth16_verify_wrapper(
    &proof.proof,
    &proof.public_signals,
    &vkey,
)?;
```

Since 0.2.0 (rapidsnark v0.1.0) the verifier is stricter on both curves, BN254 included, to match snarkjs 0.8.0. It returns false for an off-curve or out-of-subgroup point, an unreduced or negative coordinate, a point not written as `[x, y, 1]` or `[0, 1, 0]`, or a public input that is not a reduced number. Only malformed input, such as a non-decimal public input, returns an error. Proofs that verified before can now fail.

## Supported platforms

The static libraries are downloaded at build time from the upstream
[iden3/rapidsnark](https://github.com/iden3/rapidsnark) release, which publishes
prebuilt libraries for:

### Linux

-   x86_64 linux
-   arm64 linux

On x86_64, the crate links `librapidsnark.so`, because upstream's static library can't go into a shared library. `cargo run` and `cargo test` find it in the target folder. If you ship a binary, ship that file too, and point the loader at it with an rpath or `LD_LIBRARY_PATH`. To link a binary statically instead, set `RAPIDSNARK_LIB_DIR` to a folder with upstream's static libraries.

Upstream builds that file with an executable stack. glibc 2.41 and later refuse to load such a library into a running process, so a JVM or Python on a recent Linux can't load a library that uses this crate.

### MacOS

-   aarch64-apple-darwin
-   x86_64-apple-darwin

### iOS

-   aarch64-apple-ios
-   aarch64-apple-ios-sim

### Android

-   aarch64-linux-android
-   x86_64-linux-android

Upstream publishes no x86_64 build of `libfr.a` and `libfq.a` for the iOS
simulator, so `x86_64-apple-ios` needs libraries supplied through
`RAPIDSNARK_LIB_DIR`. A target outside this list falls back to the generic build
for its architecture, which may not link.

## Build configuration

-   `RAPIDSNARK_LIB_DIR` links `librapidsnark.a`, `libfr.a`, `libfq.a`,
    `libgmp.a` and, when present, `libbls12381fr.a` and `libbls12381fq.a` out
    of a directory you provide and skips the download, which is
    what you want for offline builds or locally compiled rapidsnark.
-   `RAPIDSNARK_DOWNLOAD_BASE_URL` fetches the pinned release assets from a
    mirror rather than from GitHub. The assets must be byte identical, since
    each one is checked against a pinned sha256.

## Community

-   Website: [zkmopro.com](https://zkmopro.com)
-   X account: <a href="https://twitter.com/zkmopro"><img src="https://img.shields.io/twitter/follow/zkmopro?style=flat-square&logo=x&label=zkmopro"></a>
-   Telegram group: <a href="https://t.me/zkmopro"><img src="https://img.shields.io/badge/telegram-@zkmopro-blue.svg?style=flat-square&logo=telegram"></a>

## Acknowledgements

-   The project is sponsored by [PSE](https://pse.dev/).
