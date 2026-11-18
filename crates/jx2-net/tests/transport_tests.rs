use bytes::BytesMut;
use tokio::io::duplex;

use jx2_net::codec::crypto::{CipherMode, IdentifyMode};
use jx2_net::codec::framer::FramerMode;
use jx2_net::transport::{FramedReader, FramedWriter};

#[tokio::test]
async fn test_framed_writer_and_reader_with_both_encryption_and_identify() {
    let (client_io, server_io) = duplex(65536);

    let mut writer = FramedWriter::new(client_io, FramerMode::WithIdentify);
    let mut reader = FramedReader::new(server_io, FramerMode::WithIdentify, 65535);

    let initial_key = 0x1234_5678;
    writer.enable_security(
        initial_key,
        CipherMode::Mode0,
        IdentifyMode::Both,
        initial_key,
    );
    reader.enable_security(
        initial_key,
        CipherMode::Mode0,
        IdentifyMode::Both,
        initial_key,
    );

    // Send and receive 100 packets of varying sizes
    for i in 0..100 {
        let msg = format!("Hello packet sequence #{i} with padding extra bytes!");
        let payload = BytesMut::from(msg.as_bytes());

        writer
            .write_packet(payload.clone())
            .await
            .expect("write_packet must succeed");
        let received = reader
            .read_packet()
            .await
            .expect("read_packet must succeed");

        assert_eq!(
            received.as_ref(),
            payload.as_ref(),
            "Payload mismatch at packet #{i}"
        );
    }
}

#[tokio::test]
async fn test_framed_writer_and_reader_batched_with_encryption_and_identify() {
    let (client_io, server_io) = duplex(65536);

    let mut writer = FramedWriter::new(client_io, FramerMode::WithIdentify);
    let mut reader = FramedReader::new(server_io, FramerMode::WithIdentify, 65535);

    let initial_key = 0x8765_4321;
    writer.enable_security(
        initial_key,
        CipherMode::Mode0,
        IdentifyMode::Both,
        initial_key,
    );
    reader.enable_security(
        initial_key,
        CipherMode::Mode0,
        IdentifyMode::Both,
        initial_key,
    );

    let mut batch = vec![
        BytesMut::from(&b"First message in batch"[..]),
        BytesMut::from(&b"Second message with different length"[..]),
        BytesMut::from(&b"Third packet testing dual-key evolution"[..]),
    ];

    let original = batch.clone();
    writer
        .write_batch(&mut batch)
        .await
        .expect("write_batch must succeed");

    for (idx, expected) in original.iter().enumerate() {
        let received = reader
            .read_packet()
            .await
            .expect("read_packet must succeed");
        assert_eq!(
            received.as_ref(),
            expected.as_ref(),
            "Batch item #{idx} mismatch"
        );
    }
}

#[tokio::test]
async fn test_identify_mode_none_uses_standard_frames() {
    let (client_io, server_io) = duplex(65536);

    let mut writer = FramedWriter::new(client_io, FramerMode::WithIdentify);
    let mut reader = FramedReader::new(server_io, FramerMode::WithIdentify, 65535);

    let key = 0x0BAD_F00Du32;
    writer.enable_security(key, CipherMode::Mode0, IdentifyMode::None, key);
    reader.enable_security(key, CipherMode::Mode0, IdentifyMode::None, key);

    let payload = BytesMut::from(&b"no identify code on this frame"[..]);
    writer.write_packet(payload.clone()).await.expect("write");
    let received = reader.read_packet().await.expect("read");
    assert_eq!(received.as_ref(), payload.as_ref());
}

#[tokio::test]
async fn test_identify_mode_send_only_with_recv_only_peer() {
    let (client_io, server_io) = duplex(65536);

    let mut writer = FramedWriter::new(client_io, FramerMode::Standard);
    let mut reader = FramedReader::new(server_io, FramerMode::Standard, 65535);

    let key = 0x1234_ABCDu32;
    // Sender generates IdentifyCode only; receiver verifies only.
    writer.enable_security(key, CipherMode::Mode1, IdentifyMode::SendOnly, key);
    reader.enable_security(key, CipherMode::Mode1, IdentifyMode::RecvOnly, key);

    for i in 0..25u32 {
        let payload = BytesMut::from(format!("send-only frame #{i}").as_bytes());
        writer.write_packet(payload.clone()).await.expect("write");
        let received = reader.read_packet().await.expect("read");
        assert_eq!(received.as_ref(), payload.as_ref(), "frame #{i} mismatch");
    }
}
