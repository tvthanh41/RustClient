use std::time::{Duration, Instant};

use jx2_net::{
    build_account_begin, build_easycrypt_account_begin, decode_account_begin_key,
    encode_account_begin_key, parse_handshake_packet, HandshakeError, HandshakeKind,
    HeartbeatConfig, HeartbeatStatus, HeartbeatTracker, PingPayload, ACCOUNT_BEGIN_SIZE,
    CIPHER_KEY_SUB, CIPHER_KEY_XOR, CIPHER_MODE_STREAM, CIPHER_PROTOCOL_TYPE,
    DEFAULT_HIGH_LATENCY_THRESHOLD, DEFAULT_PING_INTERVAL, DEFAULT_TIMEOUT_THRESHOLD,
    EASYCRYPT_ACCOUNT_BEGIN_SIZE, PING_PAYLOAD_SIZE,
};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};

#[test]
fn test_handshake_constants() {
    assert_eq!(ACCOUNT_BEGIN_SIZE, 42);
    assert_eq!(EASYCRYPT_ACCOUNT_BEGIN_SIZE, 32);
    assert_eq!(CIPHER_PROTOCOL_TYPE, 0x20);
    assert_eq!(CIPHER_MODE_STREAM, 0x00);
    assert_eq!(CIPHER_KEY_XOR, 0x2e6d23cf);
    assert_eq!(CIPHER_KEY_SUB, 0x2e6d2399);
    assert_eq!(PING_PAYLOAD_SIZE, 12);
}

#[test]
fn test_account_begin_exact_disassembly_vector() {
    // Test vector from disassembled MSVC instructions in rainbow.dll (VA 0x1000b1d0)
    let raw = 0x5a3c89f1u32;
    let step1_xor = raw ^ 0x2e6d23cf;
    let step2_sub = step1_xor.wrapping_sub(0x2e6d2399);
    let step3_not = !step2_sub;
    let expected = ((step3_not & 0xff00_0000) >> 24)
        | ((step3_not & 0x0000_00ff) << 24)
        | (step3_not & 0x00ff_ff00);

    let actual = decode_account_begin_key(raw);
    assert_eq!(actual, expected);

    // Verify inverse
    let encoded = encode_account_begin_key(actual);
    assert_eq!(encoded, raw);
}

#[test]
fn test_account_begin_roundtrip_1000_random_keys() {
    let mut rng = StdRng::seed_from_u64(0xcafe_d00d_1234_5678);

    // Test edge cases
    let edge_keys = [
        0x0000_0000,
        0x0000_0001,
        0xffff_ffff,
        0x7fff_ffff,
        0x8000_0000,
        0x8088_4050,
        0x2e6d_23cf,
        0x2e6d_2399,
    ];
    for &key in &edge_keys {
        let raw = encode_account_begin_key(key);
        let decoded = decode_account_begin_key(raw);
        assert_eq!(decoded, key, "Failed for edge key: 0x{:08X}", key);
    }

    // Test 1000 random keys
    for _ in 0..1000 {
        let key: u32 = rng.gen();
        let raw = encode_account_begin_key(key);
        let decoded = decode_account_begin_key(raw);
        assert_eq!(decoded, key, "Failed for random key: 0x{:08X}", key);
    }
}

#[test]
fn test_parse_account_begin_packet() {
    let send_key = 0xdead_beef;
    let recv_key = 0xcafe_babe;

    let packet = build_account_begin(send_key, recv_key);
    assert_eq!(packet.len(), 42);
    assert_eq!(packet[0], CIPHER_PROTOCOL_TYPE);
    assert_eq!(packet[1], CIPHER_MODE_STREAM);

    let parsed = parse_handshake_packet(&packet).expect("Failed to parse ACCOUNT_BEGIN");
    assert_eq!(parsed.send_key, send_key);
    assert_eq!(parsed.recv_key, recv_key);
    assert_eq!(parsed.kind, HandshakeKind::AccountBegin);
}

#[test]
fn test_parse_easycrypt_packet() {
    let send_key = 0x1337_c0de;
    let recv_key = 0x8765_4321;

    let packet = build_easycrypt_account_begin(send_key, recv_key);
    assert_eq!(packet.len(), 32);
    assert_eq!(packet[0], CIPHER_PROTOCOL_TYPE);
    assert_eq!(packet[1], CIPHER_MODE_STREAM);

    // Verify offset 8 holds !recv_key and offset 12 holds !send_key
    let raw_recv = u32::from_le_bytes(packet[8..12].try_into().unwrap());
    let raw_send = u32::from_le_bytes(packet[12..16].try_into().unwrap());
    assert_eq!(!raw_recv, recv_key);
    assert_eq!(!raw_send, send_key);

    let parsed = parse_handshake_packet(&packet).expect("Failed to parse EASYCRYPT");
    assert_eq!(parsed.send_key, send_key);
    assert_eq!(parsed.recv_key, recv_key);
    assert_eq!(parsed.kind, HandshakeKind::EasyCrypt);
}

#[test]
fn test_handshake_error_handling() {
    // 1. Invalid size
    let buf_short = [0u8; 10];
    assert_eq!(
        parse_handshake_packet(&buf_short),
        Err(HandshakeError::InvalidSize(10))
    );

    let buf_40 = [0u8; 40];
    assert_eq!(
        parse_handshake_packet(&buf_40),
        Err(HandshakeError::InvalidSize(40))
    );

    // 2. Invalid ProtocolType
    let mut bad_proto = build_account_begin(1, 2);
    bad_proto[0] = 0x19;
    assert_eq!(
        parse_handshake_packet(&bad_proto),
        Err(HandshakeError::InvalidProtocolType {
            expected: 0x20,
            actual: 0x19
        })
    );

    // 3. Invalid Mode
    let mut bad_mode = build_easycrypt_account_begin(1, 2);
    bad_mode[1] = 0x01;
    assert_eq!(
        parse_handshake_packet(&bad_mode),
        Err(HandshakeError::InvalidMode {
            expected: 0x00,
            actual: 0x01
        })
    );
}

#[test]
fn test_heartbeat_ping_encode_decode() {
    let payload = PingPayload::new(42, 1730822400000);
    let bytes = payload.encode();
    assert_eq!(bytes.len(), 12);

    let decoded = PingPayload::decode(&bytes).expect("Failed to decode ping payload");
    assert_eq!(decoded.seq, 42);
    assert_eq!(decoded.timestamp_ms, 1730822400000);

    // Slice too short
    assert_eq!(PingPayload::decode(&bytes[..11]), None);
}

#[test]
fn test_heartbeat_tracker_lifecycle_and_rtt() {
    let t0 = Instant::now();
    let config = HeartbeatConfig::default();
    assert_eq!(config.ping_interval, DEFAULT_PING_INTERVAL);
    assert_eq!(config.timeout_threshold, DEFAULT_TIMEOUT_THRESHOLD);
    assert_eq!(
        config.high_latency_threshold,
        DEFAULT_HIGH_LATENCY_THRESHOLD
    );

    let mut tracker = HeartbeatTracker::new(config, t0);

    // Initial state: ping is due immediately
    assert!(tracker.is_ping_due(t0));
    assert!(!tracker.is_timed_out(t0));
    assert_eq!(tracker.check_status(t0), HeartbeatStatus::Healthy);

    // Dispatch Ping #1
    let ping1 = tracker.next_ping(t0, 1000);
    assert_eq!(ping1.seq, 1);
    assert_eq!(tracker.pending_count(), 1);
    assert!(!tracker.is_ping_due(t0));

    // After 5 seconds: ping not yet due
    let t5 = t0 + Duration::from_secs(5);
    assert!(!tracker.is_ping_due(t5));

    // Pong received after 45ms:
    let t_pong1 = t0 + Duration::from_millis(45);
    let rtt1 = tracker
        .handle_pong(1, t_pong1)
        .expect("Pong not recognized");
    assert_eq!(rtt1, Duration::from_millis(45));
    assert_eq!(tracker.latest_rtt(), Some(Duration::from_millis(45)));
    assert_eq!(tracker.smoothed_rtt(), Some(Duration::from_millis(45)));
    assert_eq!(tracker.pending_count(), 0);

    // After 10 seconds: ping #2 is due
    let t10 = t0 + Duration::from_secs(10);
    assert!(tracker.is_ping_due(t10));
    let ping2 = tracker.next_ping(t10, 2000);
    assert_eq!(ping2.seq, 2);

    // Pong #2 received after 65ms
    let t_pong2 = t10 + Duration::from_millis(65);
    let rtt2 = tracker.handle_pong(2, t_pong2).expect("Pong 2 failed");
    assert_eq!(rtt2, Duration::from_millis(65));
    assert_eq!(tracker.latest_rtt(), Some(Duration::from_millis(65)));

    // Smoothed RTT should be between 45ms and 65ms (EWMA smoothing)
    let smoothed = tracker.smoothed_rtt().unwrap();
    assert!(smoothed >= Duration::from_millis(45) && smoothed <= Duration::from_millis(65));
}

#[test]
fn test_heartbeat_high_latency_and_timeout() {
    let t0 = Instant::now();
    let mut tracker = HeartbeatTracker::new(HeartbeatConfig::default(), t0);

    // Dispatch ping at t0
    tracker.next_ping(t0, 1000);

    // Pong received with high latency: 550ms (> 500ms threshold)
    let t_slow = t0 + Duration::from_millis(550);
    tracker.handle_pong(1, t_slow);
    assert_eq!(
        tracker.check_status(t_slow),
        HeartbeatStatus::HighLatency {
            rtt: Duration::from_millis(550)
        }
    );

    // Subsequent fast packet arrives at t_slow + 50ms, resetting latency status
    tracker.next_ping(t_slow, 2000);
    let t_fast = t_slow + Duration::from_millis(30);
    tracker.handle_pong(2, t_fast);
    assert_eq!(tracker.check_status(t_fast), HeartbeatStatus::Healthy);

    // 30 seconds of total silence from server -> timeout
    let t_silent = t_fast + Duration::from_secs(31);
    assert!(tracker.is_timed_out(t_silent));
    assert_eq!(tracker.check_status(t_silent), HeartbeatStatus::TimedOut);

    // Server sends a packet -> activity recorded -> timeout cleared!
    tracker.record_activity(t_silent);
    assert!(!tracker.is_timed_out(t_silent));
    assert_eq!(tracker.check_status(t_silent), HeartbeatStatus::Healthy);
}
