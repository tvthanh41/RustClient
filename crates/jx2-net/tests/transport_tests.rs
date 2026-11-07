use bytes::BytesMut;
use tokio::io::duplex;

use jx2_net::codec::framer::FramerMode;
use jx2_net::transport::{FramedReader, FramedWriter};

#[tokio::test]
async fn test_framed_writer_and_reader_with_both_encryption_and_identify() {
    let (client_io, server_io) = duplex(65536);

    let mut writer = FramedWriter::new(client_io, FramerMode::WithIdentify);
    let mut reader = FramedReader::new(server_io, FramerMode::WithIdentify, 65535);

    let initial_key = 0x1234_5678;
    writer.enable_security(initial_key, true, initial_key);
    reader.enable_security(initial_key, true, initial_key);

    // Send and receive 100 packets of varying sizes
    for i in 0..100 {
        let msg = format!("Hello packet sequence #{i} with padding extra bytes!");
        let payload = BytesMut::from(msg.as_bytes());

        writer.write_packet(payload.clone()).await.expect("write_packet must succeed");
        let received = reader.read_packet().await.expect("read_packet must succeed");

        assert_eq!(received.as_ref(), payload.as_ref(), "Payload mismatch at packet #{i}");
    }
}

#[tokio::test]
async fn test_framed_writer_and_reader_batched_with_encryption_and_identify() {
    let (client_io, server_io) = duplex(65536);

    let mut writer = FramedWriter::new(client_io, FramerMode::WithIdentify);
    let mut reader = FramedReader::new(server_io, FramerMode::WithIdentify, 65535);

    let initial_key = 0x8765_4321;
    writer.enable_security(initial_key, true, initial_key);
    reader.enable_security(initial_key, true, initial_key);

    let mut batch = vec![
        BytesMut::from(&b"First message in batch"[..]),
        BytesMut::from(&b"Second message with different length"[..]),
        BytesMut::from(&b"Third packet testing dual-key evolution"[..]),
    ];

    let original = batch.clone();
    writer.write_batch(&mut batch).await.expect("write_batch must succeed");

    for (idx, expected) in original.iter().enumerate() {
        let received = reader.read_packet().await.expect("read_packet must succeed");
        assert_eq!(received.as_ref(), expected.as_ref(), "Batch item #{idx} mismatch");
    }
}
