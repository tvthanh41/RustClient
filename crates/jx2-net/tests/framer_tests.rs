use bytes::Bytes;
use jx2_net::codec::{
    encode_frame, FramerError, FramerMode, PacketFramer, DEFAULT_MAX_PACKET_SIZE,
};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use std::time::Instant;

#[test]
fn test_standard_framer_single_packet() {
    let mut framer = PacketFramer::new(FramerMode::Standard);
    let payload = b"Hello, JX2 Server!";
    let encoded = encode_frame(FramerMode::Standard, None, payload).unwrap();

    assert_eq!(encoded.len(), payload.len() + 2);
    framer.feed(&encoded);

    let frame = framer.poll_next().unwrap().expect("frame should be ready");
    assert_eq!(frame.identify_code, None);
    assert_eq!(frame.payload, Bytes::from_static(payload));
    assert_eq!(framer.poll_next().unwrap(), None);
    assert!(framer.is_empty());
}

#[test]
fn test_with_identify_framer_single_packet() {
    let mut framer = PacketFramer::new(FramerMode::WithIdentify);
    let payload = b"Protected packet with security code";
    let identify_code = 0x7E;
    let encoded = encode_frame(FramerMode::WithIdentify, Some(identify_code), payload).unwrap();

    assert_eq!(encoded.len(), payload.len() + 3);
    framer.feed(&encoded);

    let frame = framer.poll_next().unwrap().expect("frame should be ready");
    assert_eq!(frame.identify_code, Some(0x7E));
    assert_eq!(frame.payload, Bytes::from_static(payload));
    assert_eq!(framer.poll_next().unwrap(), None);
}

#[test]
fn test_sticky_packets() {
    let mut framer = PacketFramer::new(FramerMode::Standard);
    let mut stream = Vec::new();

    let num_packets = 50;
    let mut expected_payloads = Vec::new();

    for i in 0..num_packets {
        let payload = format!("Packet sequence #{:04}", i).into_bytes();
        let encoded = encode_frame(FramerMode::Standard, None, &payload).unwrap();
        stream.extend_from_slice(&encoded);
        expected_payloads.push(payload);
    }

    // Feed entire sticky stream at once
    framer.feed(&stream);

    for (i, expected) in expected_payloads.iter().enumerate() {
        let frame = framer.poll_next().unwrap().unwrap_or_else(|| {
            panic!("Expected packet #{} to be available", i);
        });
        assert_eq!(&frame.payload[..], expected);
    }

    assert_eq!(framer.poll_next().unwrap(), None);
    assert!(framer.is_empty());
}

#[test]
fn test_fragmented_stream_1000_packets() {
    let mut framer = PacketFramer::new(FramerMode::WithIdentify);
    let mut rng = StdRng::seed_from_u64(0x12345678);

    let mut full_stream = Vec::new();
    let mut expected_frames = Vec::new();

    for i in 0..1000 {
        let len = rng.gen_range(1..=128);
        let mut payload = vec![0u8; len];
        rng.fill(&mut payload[..]);

        let id_code = (i % 256) as u8;
        let encoded = encode_frame(FramerMode::WithIdentify, Some(id_code), &payload).unwrap();
        full_stream.extend_from_slice(&encoded);
        expected_frames.push((Some(id_code), payload));
    }

    // Feed the stream in random fragmented chunks between 1 and 7 bytes
    let mut offset = 0;
    let mut parsed_count = 0;

    while offset < full_stream.len() {
        let chunk_size = rng.gen_range(1..=7).min(full_stream.len() - offset);
        framer.feed(&full_stream[offset..offset + chunk_size]);
        offset += chunk_size;

        while let Some(frame) = framer.poll_next().unwrap() {
            let (expected_code, expected_payload) = &expected_frames[parsed_count];
            assert_eq!(frame.identify_code, *expected_code);
            assert_eq!(&frame.payload[..], expected_payload);
            parsed_count += 1;
        }
    }

    assert_eq!(parsed_count, 1000);
    assert!(framer.is_empty());
}

#[test]
fn test_incomplete_header_bytes() {
    let mut framer = PacketFramer::new(FramerMode::Standard);
    let payload = b"Test 1-byte feed";
    let encoded = encode_frame(FramerMode::Standard, None, payload).unwrap();

    // Feed only 1 byte (not enough for 2-byte header)
    framer.feed(&encoded[0..1]);
    assert_eq!(framer.poll_next().unwrap(), None);
    assert_eq!(framer.buffer_len(), 1);

    // Feed second byte of header
    framer.feed(&encoded[1..2]);
    assert_eq!(framer.poll_next().unwrap(), None);
    assert_eq!(framer.buffer_len(), 2);

    // Feed remaining payload
    framer.feed(&encoded[2..]);
    let frame = framer.poll_next().unwrap().unwrap();
    assert_eq!(frame.payload, Bytes::from_static(payload));
    assert!(framer.is_empty());
}

#[test]
fn test_packet_too_large_error() {
    let mut framer = PacketFramer::with_capacity_and_max(FramerMode::Standard, 1024, 100);
    // Malformed packet stating size is 150 bytes (exceeds max of 100)
    let bad_header = 150u16.to_le_bytes();
    framer.feed(&bad_header);

    let err = framer.poll_next().unwrap_err();
    assert_eq!(
        err,
        FramerError::PacketTooLarge {
            size: 150,
            max: 100
        }
    );
}

#[test]
fn test_invalid_packet_length_error() {
    let mut framer = PacketFramer::new(FramerMode::Standard);
    // Standard mode requires uPackSize > 2 (min 3)
    let bad_header = 2u16.to_le_bytes();
    framer.feed(&bad_header);

    let err = framer.poll_next().unwrap_err();
    assert_eq!(
        err,
        FramerError::InvalidPacketLength { size: 2, min: 3 }
    );

    let mut id_framer = PacketFramer::new(FramerMode::WithIdentify);
    // WithIdentify requires uPackSize > 3 (min 4)
    let bad_header_id = 3u16.to_le_bytes();
    id_framer.feed(&bad_header_id);

    let err_id = id_framer.poll_next().unwrap_err();
    assert_eq!(
        err_id,
        FramerError::InvalidPacketLength { size: 3, min: 4 }
    );
}

#[test]
fn test_mode_switching() {
    let mut framer = PacketFramer::new(FramerMode::Standard);

    // Packet in Standard mode
    let p1 = encode_frame(FramerMode::Standard, None, b"Unauthenticated frame").unwrap();
    framer.feed(&p1);
    let frame1 = framer.poll_next().unwrap().unwrap();
    assert_eq!(frame1.identify_code, None);
    assert_eq!(frame1.payload, Bytes::from_static(b"Unauthenticated frame"));

    // Switch mode to WithIdentify after handshake
    framer.set_mode(FramerMode::WithIdentify);
    assert_eq!(framer.mode(), FramerMode::WithIdentify);

    // Packet in WithIdentify mode
    let p2 = encode_frame(FramerMode::WithIdentify, Some(0x55), b"Authenticated frame").unwrap();
    framer.feed(&p2);
    let frame2 = framer.poll_next().unwrap().unwrap();
    assert_eq!(frame2.identify_code, Some(0x55));
    assert_eq!(frame2.payload, Bytes::from_static(b"Authenticated frame"));
}

#[test]
fn test_encode_errors() {
    let err = encode_frame(FramerMode::WithIdentify, None, b"data").unwrap_err();
    assert_eq!(err, FramerError::MissingIdentifyCode);

    let huge_payload = vec![0u8; DEFAULT_MAX_PACKET_SIZE];
    let err2 = encode_frame(FramerMode::Standard, None, &huge_payload).unwrap_err();
    assert_eq!(err2, FramerError::PayloadTooLarge(DEFAULT_MAX_PACKET_SIZE));
}

#[test]
fn test_framer_throughput() {
    let mut framer = PacketFramer::with_capacity_and_max(
        FramerMode::Standard,
        1024 * 1024,
        DEFAULT_MAX_PACKET_SIZE,
    );
    let payload = vec![0xAB; 256];
    let encoded = encode_frame(FramerMode::Standard, None, &payload).unwrap();

    let count = 50_000;
    let mut batch = Vec::with_capacity(encoded.len() * count);
    for _ in 0..count {
        batch.extend_from_slice(&encoded);
    }

    let total_bytes = batch.len();
    let start = Instant::now();

    framer.feed(&batch);
    let mut processed = 0;
    while let Some(frame) = framer.poll_next().unwrap() {
        assert_eq!(frame.payload.len(), 256);
        processed += 1;
    }

    let elapsed = start.elapsed();
    assert_eq!(processed, count);

    let mbytes_per_sec = (total_bytes as f64 / 1_000_000.0) / elapsed.as_secs_f64();
    println!(
        "\nFramer Throughput: {:.2} MB/s ({} packets in {:.2?})",
        mbytes_per_sec, count, elapsed
    );
    assert!(
        mbytes_per_sec > 300.0,
        "Throughput was {:.2} MB/s, expected > 300 MB/s",
        mbytes_per_sec
    );
}
