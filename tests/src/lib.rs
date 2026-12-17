#[cfg(test)]
mod tests {
    use anyhow::Result;
    use num_bigint::BigInt;
    use std::{collections::HashMap, str::FromStr};

    use rust_rapidsnark::{
        groth16_prover_zkey_file_wrapper, groth16_verify_wrapper, parse_bigints_to_witness,
        parse_bigints_to_witness_with_prime, ProofResult, WtnsFn,
    };
    use serde_json::{json, Value};

    rust_witness::witness!(multiplier2);
    rust_witness::witness!(keccak256256test);
    rust_witness::witness!(multiplier2bls);

    fn bytes_to_bits(bytes: &[u8]) -> Vec<bool> {
        let mut bits = Vec::new();
        for &byte in bytes {
            for j in 0..8 {
                let bit = (byte >> j) & 1;
                bits.push(bit == 1);
            }
        }
        bits
    }

    fn bytes_to_circuit_inputs(input_vec: &[u8]) -> HashMap<String, Vec<String>> {
        let bits = bytes_to_bits(input_vec);
        let converted_vec: Vec<String> = bits
            .into_iter()
            .map(|bit| (bit as i32).to_string())
            .collect();
        let mut inputs = HashMap::new();
        inputs.insert("in".to_string(), converted_vec);
        inputs
    }

    fn compute_witness(
        inputs: HashMap<String, Vec<String>>,
        witness_fn: WtnsFn,
    ) -> Result<Vec<u8>> {
        // Form the inputs
        let bigint_inputs = inputs
            .into_iter()
            .map(|(k, v)| {
                (
                    k,
                    v.into_iter()
                        .map(|i| BigInt::from_str(&i).unwrap())
                        .collect(),
                )
            })
            .collect();

        let wtns: Vec<BigInt> = witness_fn(bigint_inputs);
        let witnesscalc_wtns = parse_bigints_to_witness(wtns)?;
        Ok(witnesscalc_wtns)
    }

    #[test]
    fn test_prove_rapidsnark() -> Result<()> {
        // Create a new MoproCircom instance
        let zkey_path = "./test-vectors/multiplier2_final.zkey";

        let mut inputs = HashMap::new();
        let a = BigInt::from_str(
            "21888242871839275222246405745257275088548364400416034343698204186575808495616",
        )
        .unwrap();
        let b = BigInt::from(1u8);
        inputs.insert("a".to_string(), vec![a.to_string()]);
        inputs.insert("b".to_string(), vec![b.to_string()]);

        // Generate Witness Buffer
        let wtns_buffer = compute_witness(inputs, multiplier2_witness)?;

        // Generate Proof
        let proof_result =
            rust_rapidsnark::groth16_prover_zkey_file_wrapper(zkey_path, wtns_buffer)?;

        // a = r - 1 and b = 1, so c and a are the same value
        let expected = json!([a.to_string(), a.to_string()]);
        let signals: Value = serde_json::from_str(&proof_result.public_signals)?;
        assert_eq!(signals, expected);

        let vkey = std::fs::read_to_string("./test-vectors/multiplier2.vkey.json")?;
        let valid = rust_rapidsnark::groth16_verify_wrapper(
            &proof_result.proof,
            &proof_result.public_signals,
            &vkey,
        )?;
        assert!(valid);
        Ok(())
    }

    #[test]
    fn test_prove_rapidsnark_keccak() -> Result<()> {
        // Create a new MoproCircom instance
        let zkey_path = "./test-vectors/keccak256_256_test_final.zkey";
        // Prepare inputs
        let input_vec = vec![
            116, 101, 115, 116, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            0, 0, 0, 0, 0, 0,
        ];

        let inputs = bytes_to_circuit_inputs(&input_vec);

        // Generate Witness Buffer
        let wtns_buffer = compute_witness(inputs, keccak256256test_witness)?;
        let wtns_data = std::fs::read("./test-vectors/keccak256_256_test.wtns")?;
        assert_eq!(wtns_buffer, wtns_data);

        // Generate Proof
        let proof_result =
            rust_rapidsnark::groth16_prover_zkey_file_wrapper(zkey_path, wtns_buffer)?;

        let vkey = std::fs::read_to_string("./test-vectors/keccak256_256_test.vkey.json")?;
        let valid = rust_rapidsnark::groth16_verify_wrapper(
            &proof_result.proof,
            &proof_result.public_signals,
            &vkey,
        )?;
        assert!(valid);
        Ok(())
    }

    const BN254_R: &str =
        "21888242871839275222246405745257275088548364400416034343698204186575808495617";
    const BN254_Q: &str =
        "21888242871839275222246405745257275088696311157297823662689037894645226208583";
    const BLS_R: &str =
        "52435875175126190479447740508185965837690552500527637822603658699938581184513";
    const BLS_Q: &str = "4002409555221667393417789825735904156556882819939007885332058136124031650490837864442687629129015664037894272559787";

    const BN_ZKEY: &str = "./test-vectors/multiplier2_final.zkey";
    const BN_VKEY: &str = "./test-vectors/multiplier2.vkey.json";
    const BLS_ZKEY: &str = "./test-vectors/multiplier2_bls_final.zkey";
    const BLS_VKEY: &str = "./test-vectors/multiplier2_bls.vkey.json";

    fn big(s: &str) -> BigInt {
        BigInt::from_str(s).unwrap()
    }

    fn ab_inputs(a: u32, b: u32) -> HashMap<String, Vec<BigInt>> {
        HashMap::from([
            ("a".to_string(), vec![BigInt::from(a)]),
            ("b".to_string(), vec![BigInt::from(b)]),
        ])
    }

    fn prove_bn254(a: u32, b: u32) -> Result<ProofResult> {
        let wtns = multiplier2_witness(ab_inputs(a, b));
        let buffer = parse_bigints_to_witness(wtns)?;
        groth16_prover_zkey_file_wrapper(BN_ZKEY, buffer)
    }

    fn prove_bls(a: u32, b: u32) -> Result<ProofResult> {
        let wtns = multiplier2bls_witness(ab_inputs(a, b));
        let buffer = parse_bigints_to_witness_with_prime(wtns, &big(BLS_R))?;
        groth16_prover_zkey_file_wrapper(BLS_ZKEY, buffer)
    }

    fn verify_json(proof: &Value, signals: &Value, vkey_path: &str) -> Result<bool> {
        let vkey = std::fs::read_to_string(vkey_path)?;
        groth16_verify_wrapper(&proof.to_string(), &signals.to_string(), &vkey)
    }

    fn add(decimal: &Value, n: &str) -> Value {
        json!((big(decimal.as_str().unwrap()) + big(n)).to_string())
    }

    #[test]
    fn test_prove_rapidsnark_bls12_381() -> Result<()> {
        let proof_result = prove_bls(3, 5)?;

        let signals: Value = serde_json::from_str(&proof_result.public_signals)?;
        println!("BLS12-381 public signals: {signals}");
        assert_eq!(signals, json!(["15"]));

        let vkey = std::fs::read_to_string(BLS_VKEY)?;
        let valid =
            groth16_verify_wrapper(&proof_result.proof, &proof_result.public_signals, &vkey)?;
        assert!(valid);
        Ok(())
    }

    #[test]
    fn test_bls_proof_shape_fits_min_buffer() -> Result<()> {
        // rapidsnark v0.1.0 raised the minimum groth16 proof buffer from 810 to 1120 bytes.
        let proof_result = prove_bls(3, 5)?;
        assert!(proof_result.proof.len() < 1120);

        let proof: Value = serde_json::from_str(&proof_result.proof)?;
        for g1 in ["pi_a", "pi_c"] {
            assert_eq!(proof[g1].as_array().unwrap().len(), 3, "{g1}");
        }
        assert_eq!(proof["pi_b"].as_array().unwrap().len(), 3);
        for pair in proof["pi_b"].as_array().unwrap() {
            assert_eq!(pair.as_array().unwrap().len(), 2);
        }
        Ok(())
    }

    #[test]
    fn test_bn254_public_signals_order() -> Result<()> {
        let proof_result = prove_bn254(3, 5)?;
        let signals: Value = serde_json::from_str(&proof_result.public_signals)?;
        println!("BN254 public signals: {signals}");
        assert_eq!(signals, json!(["15", "3"]));
        Ok(())
    }

    #[test]
    fn test_tampered_public_signal_is_rejected() -> Result<()> {
        let proof_result = prove_bls(3, 5)?;
        let proof: Value = serde_json::from_str(&proof_result.proof)?;
        assert!(!verify_json(&proof, &json!(["16"]), BLS_VKEY)?);
        Ok(())
    }

    #[test]
    fn test_bn254_witness_against_bls_zkey_fails() -> Result<()> {
        let wtns = multiplier2bls_witness(ab_inputs(3, 5));
        let buffer = parse_bigints_to_witness(wtns)?;
        let err = groth16_prover_zkey_file_wrapper(BLS_ZKEY, buffer).unwrap_err();
        assert!(err.to_string().contains("different wtns curve"), "{err}");
        Ok(())
    }

    #[test]
    fn test_parse_bigints_default_matches_bn254_prime() -> Result<()> {
        let values: Vec<BigInt> = vec![BigInt::from(1), BigInt::from(0), big(BN254_R) - 1];
        assert_eq!(
            parse_bigints_to_witness(values.clone())?,
            parse_bigints_to_witness_with_prime(values, &big(BN254_R))?
        );
        Ok(())
    }

    #[test]
    fn test_parse_bigints_rejects_non_positive_prime() {
        for p in [BigInt::from(0), BigInt::from(-7)] {
            assert!(parse_bigints_to_witness_with_prime(vec![BigInt::from(1)], &p).is_err());
        }
    }

    #[test]
    fn test_wtns_layout_for_both_primes() -> Result<()> {
        for prime in [big(BN254_R), big(BLS_R)] {
            let values: Vec<BigInt> = (1..=5).map(BigInt::from).collect();
            let n = values.len();
            let buf = parse_bigints_to_witness_with_prime(values, &prime)?;
            let n8 = 32usize;
            // magic, version, nSections + (id, len) + (n8, prime, nValues) + (id, len) + values
            assert_eq!(buf.len(), 12 + 12 + 4 + n8 + 4 + 12 + n8 * n);
            assert_eq!(&buf[0..4], b"wtns");
            assert_eq!(u32::from_le_bytes(buf[24..28].try_into()?), n8 as u32);
            assert_eq!(&buf[28..28 + n8], &prime.to_bytes_le().1[..]);
            let s1_len = u64::from_le_bytes(buf[16..24].try_into()?);
            assert_eq!(s1_len as usize, 8 + n8);
            let s2 = 24 + s1_len as usize;
            assert_eq!(u32::from_le_bytes(buf[s2..s2 + 4].try_into()?), 2);
            let s2_len = u64::from_le_bytes(buf[s2 + 4..s2 + 12].try_into()?);
            assert_eq!(s2_len as usize, n8 * n);
            assert_eq!(buf.len(), s2 + 12 + s2_len as usize);
        }
        Ok(())
    }

    #[test]
    fn test_wtns_n8_follows_prime_size() -> Result<()> {
        let prime = BigInt::from(1u8) << 300usize; // 301 bits -> 40 bytes
        let buf = parse_bigints_to_witness_with_prime(vec![BigInt::from(1)], &prime)?;
        assert_eq!(u32::from_le_bytes(buf[24..28].try_into()?), 40);
        Ok(())
    }

    /// Mutations rapidsnark v0.1.0 rejects on both curves (snarkjs 0.8.0 behaviour); each
    /// must verify as false while the unmodified proof verifies.
    fn check_strict_verifier(
        proof_result: &ProofResult,
        vkey_path: &str,
        r: &str,
        q: &str,
    ) -> Result<()> {
        let proof: Value = serde_json::from_str(&proof_result.proof)?;
        let signals: Value = serde_json::from_str(&proof_result.public_signals)?;
        assert!(verify_json(&proof, &signals, vkey_path)?);

        // public input + r
        let mut unreduced = signals.clone();
        unreduced[0] = add(&signals[0], r);
        let res = verify_json(&proof, &unreduced, vkey_path);
        println!("public + r: {res:?}");
        assert!(matches!(res, Ok(false)));

        // non-decimal public input
        let mut hex = signals.clone();
        hex[0] = json!("0xf");
        let res = verify_json(&proof, &hex, vkey_path);
        println!("non-decimal public: {res:?}");
        // The verifier reports malformed inputs as VERIFIER_ERROR, which the wrapper maps to Err.
        assert!(res.unwrap_err().to_string().contains("invalid inputs data"));

        // third coordinate of pi_a other than 1
        let mut z = proof.clone();
        z["pi_a"][2] = json!("2");
        let res = verify_json(&z, &signals, vkey_path);
        println!("pi_a z = 2: {res:?}");
        assert!(matches!(res, Ok(false)));

        // pi_a x not reduced mod q
        let mut x = proof.clone();
        x["pi_a"][0] = add(&proof["pi_a"][0], q);
        let res = verify_json(&x, &signals, vkey_path);
        println!("pi_a x + q: {res:?}");
        assert!(matches!(res, Ok(false)));
        Ok(())
    }

    #[test]
    fn test_strict_verifier_bn254() -> Result<()> {
        check_strict_verifier(&prove_bn254(3, 5)?, BN_VKEY, BN254_R, BN254_Q)
    }

    #[test]
    fn test_strict_verifier_bls12_381() -> Result<()> {
        check_strict_verifier(&prove_bls(3, 5)?, BLS_VKEY, BLS_R, BLS_Q)
    }

    extern "C" {
        fn groth16_proof_size(proof_size: *mut u64);
    }

    const PROVER_OK: i32 = 0;
    const PROVER_ERROR: i32 = 1;
    const PROVER_ERROR_SHORT_BUFFER: i32 = 2;
    const PROVER_INVALID_WITNESS_LENGTH: i32 = 3;

    struct RawProve {
        rc: i32,
        proof_size: u64,
        public_size: u64,
        proof: Vec<u8>,
        public: Vec<u8>,
        error: String,
    }

    /// Calls `groth16_prover_zkey_file` directly, since the wrapper fixes both buffers at 4 MiB.
    /// Buffers are filled with 0xff so a missing NUL terminator shows up.
    fn raw_prove(wtns: &[u8], proof_cap: usize, public_cap: usize) -> RawProve {
        let zkey = std::ffi::CString::new(BLS_ZKEY).unwrap();
        let mut proof = vec![0xffu8; proof_cap];
        let mut public = vec![0xffu8; public_cap];
        let mut error = vec![0u8; 256];
        let mut proof_size = proof_cap as u64;
        let mut public_size = public_cap as u64;
        let rc = unsafe {
            rust_rapidsnark::groth16_prover_zkey_file(
                zkey.as_ptr(),
                wtns.as_ptr() as *const std::os::raw::c_void,
                wtns.len() as u64,
                proof.as_mut_ptr() as *mut std::ffi::c_char,
                &mut proof_size,
                public.as_mut_ptr() as *mut std::ffi::c_char,
                &mut public_size,
                error.as_mut_ptr() as *mut std::ffi::c_char,
                error.len() as u64,
            )
        };
        let error = std::ffi::CStr::from_bytes_until_nul(&error)
            .unwrap()
            .to_string_lossy()
            .into_owned();
        RawProve {
            rc,
            proof_size,
            public_size,
            proof,
            public,
            error,
        }
    }

    fn bls_wtns(a: u32, b: u32) -> Vec<u8> {
        let wtns = multiplier2bls_witness(ab_inputs(a, b));
        parse_bigints_to_witness_with_prime(wtns, &big(BLS_R)).unwrap()
    }

    #[test]
    fn test_raw_proof_buffer_uses_documented_size() {
        let mut min = 0u64;
        unsafe { groth16_proof_size(&mut min) };
        println!("groth16_proof_size: {min}");
        assert_eq!(min, 1120);

        // No determinism needed: only this call's own length is checked.
        let out = raw_prove(&bls_wtns(3, 5), min as usize, 4096);
        assert_eq!(out.rc, PROVER_OK, "{}", out.error);
        let len = out.proof_size as usize;
        println!("proof JSON length: {len}");
        assert!(len < min as usize);
        assert_eq!(out.proof[len], 0);
        assert_eq!(out.proof.iter().position(|&b| b == 0), Some(len));
        let proof: Value = serde_json::from_slice(&out.proof[..len]).unwrap();
        assert_eq!(proof["pi_a"].as_array().unwrap().len(), 3);
    }

    #[test]
    fn test_raw_proof_short_buffer() {
        // No determinism needed. One call shows the required size is at least 2 and that the
        // public size is updated too. It cannot show that the proof size includes the NUL: this
        // call's proof length is unknown because proofs are randomized.
        let out = raw_prove(&bls_wtns(3, 5), 1, 4096);
        println!("short proof buffer: rc {} {:?}", out.rc, out.error);
        assert_eq!(out.rc, PROVER_ERROR_SHORT_BUFFER);
        assert!(out.proof_size >= 2);
        assert!(out.error.contains("Buffer insufficient"));
        assert!(out.public_size > 0 && out.public_size < 4096);
    }

    #[test]
    fn test_raw_public_buffer_boundary() {
        // Relies on the public signals being deterministic for fixed inputs.
        let wtns = bls_wtns(3, 5);
        let ok = raw_prove(&wtns, 1120, 4096);
        assert_eq!(ok.rc, PROVER_OK);
        let p = ok.public_size as usize;
        println!(
            "public JSON: {:?} ({p} bytes)",
            String::from_utf8_lossy(&ok.public[..p])
        );
        assert_eq!(&ok.public[..p], b"[\"15\"]");
        assert_eq!(ok.public[p], 0);

        // Exactly the string length leaves no room for the NUL.
        let short = raw_prove(&wtns, 1120, p);
        assert_eq!(short.rc, PROVER_ERROR_SHORT_BUFFER);
        assert_eq!(short.public_size as usize, p + 1);
        println!(
            "public cap {p}: SHORT_BUFFER, required {}",
            short.public_size
        );

        let exact = raw_prove(&wtns, 1120, p + 1);
        assert_eq!(exact.rc, PROVER_OK);
        assert_eq!(exact.public_size as usize, p);
        assert_eq!(exact.public[p], 0);
    }

    #[test]
    fn test_invalid_witness_length() {
        // multiplier2 has 4 witness values; give it 3.
        let wtns = parse_bigints_to_witness_with_prime(
            vec![BigInt::from(1), BigInt::from(15), BigInt::from(3)],
            &big(BLS_R),
        )
        .unwrap();
        let out = raw_prove(&wtns, 1120, 4096);
        println!("invalid length: rc {} {:?}", out.rc, out.error);
        assert_eq!(out.rc, PROVER_INVALID_WITNESS_LENGTH);
        assert_eq!(out.error, "Invalid witness length. Circuit: 4, witness: 3");

        let err = groth16_prover_zkey_file_wrapper(BLS_ZKEY, wtns).unwrap_err();
        assert_eq!(
            err.to_string(),
            "Proof generation failed: Invalid witness length. Circuit: 4, witness: 3"
        );
    }

    #[test]
    fn test_witness_section_size_must_match_header() {
        let mut wtns = bls_wtns(3, 5);
        // header (12), section 1 id and length (12) and body (8 + 32), then section 2's id
        let len_at = 12 + 12 + 8 + 32 + 4;
        let n8 = 32u64;
        let declared = u64::from_le_bytes(wtns[len_at..len_at + 8].try_into().unwrap());
        assert_eq!(declared, 4 * n8);
        wtns[len_at..len_at + 8].copy_from_slice(&(3 * n8).to_le_bytes());

        let out = raw_prove(&wtns, 1120, 4096);
        println!("section size mismatch: rc {} {:?}", out.rc, out.error);
        assert_eq!(out.rc, PROVER_ERROR);
        assert!(
            out.error.contains("does not hold 4 values"),
            "{}",
            out.error
        );
    }
}
