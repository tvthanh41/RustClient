use jx2_net::codec::{
    ksg_gen_identify_code, ksg_peek_identify_code, ksg_verify_identify_code, IdentifyContext,
    IDENTIFY_ADD_1, IDENTIFY_ADD_2, IDENTIFY_KEY_ADD, IDENTIFY_KEY_MUL, IDENTIFY_MUL_1,
    IDENTIFY_MUL_2,
};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};

#[test]
fn test_identify_constants() {
    assert_eq!(IDENTIFY_MUL_1, 0x0054_0c35);
    assert_eq!(IDENTIFY_ADD_1, 0x0808_8405);
    assert_eq!(IDENTIFY_MUL_2, 0x0063_edfd);
    assert_eq!(IDENTIFY_ADD_2, 0x0032_d79d);
    assert_eq!(IDENTIFY_KEY_MUL, 0x0098_920d);
    assert_eq!(IDENTIFY_KEY_ADD, 0x0808_8405);
}

#[test]
fn test_manual_vector_step_by_step() {
    // Test with initial key = 0
    let mut key = 0u32;
    // Step 1: c1 = (0 * 0x540c35 + 0x8088405) & 0xff = 0x05
    // Step 2: c2 = (0x05 * 0x63edfd + 0x32d79d) & 0xff
    //         0x05 * 0x63edfd = 0x1F3A6F1
    //         0x1F3A6F1 + 0x32d79d = 0x2267E8E -> & 0xff = 0x8E
    // Step 3: code = 0x05 ^ 0x8E = 0x8B
    // Step 4: next key = 0 * 0x98920d + 0x8088405 = 0x8088405
    let peeked = ksg_peek_identify_code(key);
    assert_eq!(peeked, 0x8B);

    let generated = ksg_gen_identify_code(&mut key);
    assert_eq!(generated, 0x8B);
    assert_eq!(key, 0x0808_8405);
}

#[test]
fn test_lockstep_100k_rounds() {
    let mut rng = StdRng::seed_from_u64(0xABCDEF01);

    for _ in 0..10 {
        let initial_key: u32 = rng.gen();
        let mut client_ctx = IdentifyContext::new(initial_key);
        let mut server_ctx = IdentifyContext::new(initial_key);

        for round in 0..10_000 {
            assert_eq!(client_ctx.key(), server_ctx.key());

            let code = client_ctx.generate();
            assert!(
                server_ctx.verify(code),
                "Server failed to verify round {} with initial key 0x{:08X}",
                round,
                initial_key
            );
            assert_eq!(client_ctx.key(), server_ctx.key());
        }
    }
}

#[test]
fn test_tamper_detection_and_key_preservation() {
    let mut key = 0x1234_5678;
    let expected_code = ksg_peek_identify_code(key);
    let original_key = key;

    // Send corrupted code
    let bad_code = expected_code ^ 0x01;
    let result = ksg_verify_identify_code(bad_code, &mut key);
    assert!(!result, "Verification must fail for corrupted code");
    assert_eq!(
        key, original_key,
        "Key MUST NOT advance on verification failure"
    );

    // Send valid code now
    let valid_result = ksg_verify_identify_code(expected_code, &mut key);
    assert!(
        valid_result,
        "Verification should succeed with correct code"
    );
    assert_ne!(key, original_key, "Key must advance on success");
}

#[test]
fn test_extreme_keys_roundtrip() {
    for initial_key in [0u32, 1u32, 0xFFFF_FFFFu32, 0x8000_0000u32, 0x7FFF_FFFFu32] {
        let mut client_ctx = IdentifyContext::new(initial_key);
        let mut server_ctx = IdentifyContext::new(initial_key);

        for _ in 0..100 {
            let code = client_ctx.generate();
            assert!(server_ctx.verify(code));
            assert_eq!(client_ctx.key(), server_ctx.key());
        }
    }
}

#[test]
fn test_context_setters_and_getters() {
    let mut ctx = IdentifyContext::default();
    assert_eq!(ctx.key(), 0);

    ctx.set_key(0xFEED_FACE);
    assert_eq!(ctx.key(), 0xFEED_FACE);

    let peek = ctx.peek();
    let gen = ctx.generate();
    assert_eq!(peek, gen);
}
