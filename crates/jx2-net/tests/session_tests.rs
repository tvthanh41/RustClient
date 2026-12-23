use std::time::{Duration, Instant};

use bytes::BytesMut;
use jx2_net::{
    build_account_begin, build_easycrypt_account_begin, encode_frame, ksg_gen_identify_code,
    ksg_verify_identify_code, FramerMode, HandshakeKind, HeartbeatConfig, HeartbeatStatus,
    KingsoftCipher, NetworkSession, PacketFramer, SessionConfig, SessionError, SessionEvent,
    SessionState,
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

#[tokio::test]
async fn test_session_lifecycle_with_account_begin() {
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .expect("Failed to bind listener");
    let addr = listener.local_addr().unwrap();

    let server_send_key = 0x8765_4321u32; // Client's recv_key
    let server_recv_key = 0x1234_5678u32; // Client's send_key

    // Spawn mock server
    let server_handle = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();

        // 1. Send Handshake packet (ACCOUNT_BEGIN 42 bytes)
        let handshake_payload = build_account_begin(server_recv_key, server_send_key);
        let frame = encode_frame(FramerMode::Standard, None, &handshake_payload).unwrap();
        socket.write_all(&frame).await.unwrap();
        socket.flush().await.unwrap();

        // 2. Setup Server Crypto & Identify
        let mut server_cipher_send = KingsoftCipher::new(server_send_key);
        let mut server_cipher_recv = KingsoftCipher::new(server_recv_key);
        let mut server_identify_send = server_send_key;
        let mut server_identify_recv = server_recv_key;
        let mut framer = PacketFramer::new(FramerMode::WithIdentify);

        let mut buf = vec![0u8; 4096];

        // Receive 5 packets from client, verify, and echo back
        for i in 0..5 {
            let received_frame = loop {
                if let Some(f) = framer.poll_next().unwrap() {
                    break f;
                }
                let n = socket.read(&mut buf).await.unwrap();
                assert!(n > 0);
                framer.feed_bytes(BytesMut::from(&buf[..n]));
            };

            // Verify identify code and sync cipher key (rainbow.dll dual-key protocol)
            let code = received_frame.identify_code.unwrap();
            let pre_verify = server_identify_recv;
            assert!(ksg_verify_identify_code(code, &mut server_identify_recv));

            // Decrypt
            let mut payload = BytesMut::from(received_frame.payload);
            server_cipher_recv.set_key(pre_verify);
            server_cipher_recv.decrypt(&mut payload);
            assert_eq!(&payload[..], format!("Hello #{}", i).as_bytes());

            // Echo back to client
            let mut echo_payload = payload;
            server_cipher_send.set_key(server_identify_send);
            server_cipher_send.encrypt(&mut echo_payload);
            let echo_code = ksg_gen_identify_code(&mut server_identify_send);
            let echo_frame =
                encode_frame(FramerMode::WithIdentify, Some(echo_code), &echo_payload).unwrap();
            socket.write_all(&echo_frame).await.unwrap();
            socket.flush().await.unwrap();
        }
    });

    // Client connects
    let config = SessionConfig {
        connect_timeout: Duration::from_secs(2),
        handshake_timeout: Duration::from_secs(2),
        ..Default::default()
    };

    let (session, mut event_rx) = NetworkSession::connect(addr, config)
        .await
        .expect("Client failed to connect");

    assert_eq!(session.state(), SessionState::Connected);
    assert!(session.is_connected());

    // Expect Connected event
    match event_rx.recv().await.unwrap() {
        SessionEvent::Connected {
            send_key,
            recv_key,
            kind,
        } => {
            assert_eq!(send_key, server_recv_key);
            assert_eq!(recv_key, server_send_key);
            assert_eq!(kind, HandshakeKind::AccountBegin);
        }
        other => panic!("Unexpected event: {:?}", other),
    }

    // Send 5 packets
    for i in 0..5 {
        let msg = format!("Hello #{}", i);
        session
            .send(BytesMut::from(msg.as_bytes()))
            .await
            .expect("Failed to send");
    }

    // Receive 5 echoed packets
    for i in 0..5 {
        match event_rx.recv().await.unwrap() {
            SessionEvent::Packet(payload) => {
                assert_eq!(&payload[..], format!("Hello #{}", i).as_bytes());
            }
            other => panic!("Unexpected event: {:?}", other),
        }
    }

    assert_eq!(session.packets_sent(), 5);
    assert_eq!(session.packets_received(), 5);

    // Disconnect
    session.disconnect();
    assert_eq!(session.state(), SessionState::Closed);
    assert!(!session.is_connected());

    server_handle.await.unwrap();
}

#[tokio::test]
async fn test_session_lifecycle_with_easycrypt() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();

    let server_send_key = 0x9988_7766u32;
    let server_recv_key = 0x5544_3322u32;

    tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();

        // Send EASYCRYPT handshake (32 bytes)
        let handshake_payload = build_easycrypt_account_begin(server_recv_key, server_send_key);
        let frame = encode_frame(FramerMode::Standard, None, &handshake_payload).unwrap();
        socket.write_all(&frame).await.unwrap();
        socket.flush().await.unwrap();
    });

    let (session, mut event_rx) = NetworkSession::connect(addr, SessionConfig::default())
        .await
        .unwrap();

    match event_rx.recv().await.unwrap() {
        SessionEvent::Connected {
            send_key,
            recv_key,
            kind,
        } => {
            assert_eq!(send_key, server_recv_key);
            assert_eq!(recv_key, server_send_key);
            assert_eq!(kind, HandshakeKind::EasyCrypt);
        }
        other => panic!("Unexpected event: {:?}", other),
    }

    session.disconnect();
}

#[tokio::test]
async fn test_session_throughput_1000_packets_echo() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();

    let server_send_key = 0xa1b2_c3d4u32;
    let server_recv_key = 0xd4c3_b2a1u32;
    const NUM_PACKETS: usize = 1000;

    let server_handle = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let _ = socket.set_nodelay(true);

        // Handshake
        let handshake = build_account_begin(server_recv_key, server_send_key);
        let frame = encode_frame(FramerMode::Standard, None, &handshake).unwrap();
        socket.write_all(&frame).await.unwrap();
        socket.flush().await.unwrap();

        let mut cipher_send = KingsoftCipher::new(server_send_key);
        let mut cipher_recv = KingsoftCipher::new(server_recv_key);
        let mut id_send = server_send_key;
        let mut id_recv = server_recv_key;
        let mut framer = PacketFramer::new(FramerMode::WithIdentify);

        let mut buf = vec![0u8; 16384];

        for _ in 0..NUM_PACKETS {
            let frame = loop {
                if let Some(f) = framer.poll_next().unwrap() {
                    break f;
                }
                let n = socket.read(&mut buf).await.unwrap();
                if n == 0 {
                    panic!("Premature socket close");
                }
                framer.feed_bytes(BytesMut::from(&buf[..n]));
            };

            let code = frame.identify_code.unwrap();
            let pre_recv = id_recv;
            assert!(ksg_verify_identify_code(code, &mut id_recv));
            cipher_recv.set_key(pre_recv);
            let mut payload = BytesMut::from(frame.payload);
            cipher_recv.decrypt(&mut payload);

            // Echo
            let mut echo_payload = payload;
            cipher_send.set_key(id_send);
            cipher_send.encrypt(&mut echo_payload);
            let echo_code = ksg_gen_identify_code(&mut id_send);
            let echo_frame =
                encode_frame(FramerMode::WithIdentify, Some(echo_code), &echo_payload).unwrap();
            socket.write_all(&echo_frame).await.unwrap();
        }
        socket.flush().await.unwrap();
    });

    let config = SessionConfig {
        channel_capacity: 2048,
        ..Default::default()
    };

    let (session, mut event_rx) = NetworkSession::connect(addr, config).await.unwrap();

    // Consume Connected event
    let _ = event_rx.recv().await.unwrap();

    let start = Instant::now();

    // Spawn sender task
    let session_clone = session.clone();
    let sender_handle = tokio::spawn(async move {
        for i in 0..NUM_PACKETS {
            let mut payload = BytesMut::with_capacity(32);
            payload.extend_from_slice(&(i as u32).to_le_bytes());
            payload.extend_from_slice(b"TEST_PACKET_THROUGHPUT_DATA_PAYLOAD");
            session_clone.send(payload).await.unwrap();
        }
    });

    // Receive 1,000 packets
    for i in 0..NUM_PACKETS {
        match event_rx.recv().await.unwrap() {
            SessionEvent::Packet(payload) => {
                let seq = u32::from_le_bytes(payload[0..4].try_into().unwrap());
                assert_eq!(seq, i as u32);
                assert_eq!(&payload[4..], b"TEST_PACKET_THROUGHPUT_DATA_PAYLOAD");
            }
            other => panic!("Unexpected event during throughput test: {:?}", other),
        }
    }

    sender_handle.await.unwrap();
    server_handle.await.unwrap();

    let elapsed = start.elapsed();
    let packets_per_sec = (NUM_PACKETS as f64) / elapsed.as_secs_f64();
    println!(
        "Throughput: {} packets in {:.3?} ({:.0} packets/sec)",
        NUM_PACKETS, elapsed, packets_per_sec
    );

    assert_eq!(session.packets_sent(), NUM_PACKETS as u64);
    assert_eq!(session.packets_received(), NUM_PACKETS as u64);

    // AC-2: Ensure high throughput on loopback (at least 2,000 pkts/s even in debug mode)
    assert!(
        packets_per_sec > 2000.0,
        "Throughput too low: {:.0} pkts/s",
        packets_per_sec
    );

    session.disconnect();
}

#[tokio::test]
async fn test_session_disconnect_and_channel_closure() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();

    tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let handshake = build_account_begin(0x1111_1111, 0x2222_2222);
        let frame = encode_frame(FramerMode::Standard, None, &handshake).unwrap();
        socket.write_all(&frame).await.unwrap();
        socket.flush().await.unwrap();

        // Wait a bit then close
        tokio::time::sleep(Duration::from_millis(50)).await;
    });

    let (session, mut event_rx) = NetworkSession::connect(addr, SessionConfig::default())
        .await
        .unwrap();

    let _ = event_rx.recv().await.unwrap(); // Connected

    assert!(session.is_connected());

    // Disconnect
    session.disconnect();
    assert_eq!(session.state(), SessionState::Closed);
    assert!(!session.is_connected());

    // Sending should fail with NotConnected
    let res = session.send(BytesMut::from(&b"fail"[..])).await;
    assert!(matches!(res, Err(SessionError::NotConnected(_))));

    let try_res = session.try_send(BytesMut::from(&b"fail"[..]));
    assert!(matches!(try_res, Err(SessionError::NotConnected(_))));
}

#[tokio::test]
async fn test_session_timeout_on_unresponsive_server() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();

    tokio::spawn(async move {
        // Accept socket but never send handshake
        let (_socket, _) = listener.accept().await.unwrap();
        tokio::time::sleep(Duration::from_millis(200)).await;
    });

    let config = SessionConfig {
        connect_timeout: Duration::from_millis(100),
        handshake_timeout: Duration::from_millis(100),
        ..Default::default()
    };

    let res = NetworkSession::connect(addr, config).await;
    assert!(matches!(res, Err(SessionError::HandshakeTimeout(_))));
}

#[tokio::test]
async fn test_session_recognizes_9byte_synctime_pong() {
    assert_eq!(jx2_net::heartbeat::JX2_PONG_OPCODE_RESPONSE, 0x20);

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();

    let server_send_key = 0x1357_9bdfu32;
    let server_recv_key = 0x2468_ace0u32;

    let server_handle = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();

        let handshake = build_account_begin(server_recv_key, server_send_key);
        let frame = encode_frame(FramerMode::Standard, None, &handshake).unwrap();
        socket.write_all(&frame).await.unwrap();
        socket.flush().await.unwrap();

        let mut cipher_send = KingsoftCipher::new(server_send_key);
        let mut cipher_recv = KingsoftCipher::new(server_recv_key);
        let mut id_send = server_send_key;
        let mut id_recv = server_recv_key;
        let mut framer = PacketFramer::new(FramerMode::WithIdentify);
        let mut buf = vec![0u8; 1024];

        // Read client's 5-byte C2S 0x20 ping
        let ping_frame = loop {
            if let Some(f) = framer.poll_next().unwrap() {
                break f;
            }
            let n = socket.read(&mut buf).await.unwrap();
            assert!(n > 0);
            framer.feed_bytes(BytesMut::from(&buf[..n]));
        };

        let code = ping_frame.identify_code.unwrap();
        let pre_verify = id_recv;
        assert!(ksg_verify_identify_code(code, &mut id_recv));
        cipher_recv.set_key(pre_verify);
        let mut ping_payload = BytesMut::from(ping_frame.payload);
        cipher_recv.decrypt(&mut ping_payload);
        assert_eq!(ping_payload.len(), 5);
        assert_eq!(ping_payload[0], 0x20);

        tokio::time::sleep(Duration::from_millis(20)).await;

        // Reply with 9-byte S2C 0x20 SyncTime pong: [0x20, client_tick, server_tick]
        let mut pong = BytesMut::with_capacity(9);
        pong.extend_from_slice(&[0x20]);
        pong.extend_from_slice(&ping_payload[1..5]);
        pong.extend_from_slice(&0x0000_0001u32.to_le_bytes());

        cipher_send.set_key(id_send);
        cipher_send.encrypt(&mut pong);
        let pong_code = ksg_gen_identify_code(&mut id_send);
        let pong_frame = encode_frame(FramerMode::WithIdentify, Some(pong_code), &pong).unwrap();
        socket.write_all(&pong_frame).await.unwrap();
        socket.flush().await.unwrap();

        tokio::time::sleep(Duration::from_millis(120)).await;
    });

    let config = SessionConfig {
        heartbeat: jx2_net::HeartbeatConfig {
            ping_interval: Duration::from_millis(40),
            ..Default::default()
        },
        ..Default::default()
    };

    let (session, mut event_rx) = NetworkSession::connect(addr, config).await.unwrap();
    let _ = event_rx.recv().await.unwrap(); // Connected

    match event_rx.recv().await.unwrap() {
        SessionEvent::Packet(payload) => {
            assert_eq!(payload.len(), 9);
            assert_eq!(payload[0], 0x20);
        }
        other => panic!("Unexpected event: {:?}", other),
    }

    // Wait for next heartbeat tick to publish latest_rtt_ms into SessionStats
    tokio::time::sleep(Duration::from_millis(70)).await;
    assert!(
        session.latest_rtt_ms() >= 10,
        "Expected latest_rtt_ms >= 10 after 9-byte 0x20 pong, got {}",
        session.latest_rtt_ms()
    );

    session.disconnect();
    server_handle.await.unwrap();
}

#[tokio::test]
async fn test_heartbeat_timeout_closes_session_and_stops_background_tasks() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();

    let server_handle = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let handshake = build_account_begin(0x1111_1111, 0x2222_2222);
        let frame = encode_frame(FramerMode::Standard, None, &handshake).unwrap();
        socket.write_all(&frame).await.unwrap();
        socket.flush().await.unwrap();

        // Keep the socket open without replying; drain 1-2 encrypted pings until client EOF.
        let mut buf = [0u8; 1024];
        tokio::time::timeout(Duration::from_millis(500), async {
            loop {
                if socket.read(&mut buf).await.unwrap() == 0 {
                    break;
                }
            }
        })
        .await
        .expect("server did not observe EOF within 500ms after heartbeat timeout");
    });

    let config = SessionConfig {
        heartbeat: HeartbeatConfig {
            ping_interval: Duration::from_millis(25),
            timeout_threshold: Duration::from_millis(60),
            ..Default::default()
        },
        ..Default::default()
    };

    let (session, mut event_rx) = NetworkSession::connect(addr, config).await.unwrap();
    assert!(matches!(
        event_rx.recv().await,
        Some(SessionEvent::Connected { .. })
    ));

    let timeout_event = tokio::time::timeout(Duration::from_millis(500), event_rx.recv())
        .await
        .expect("TimedOut event not received within 500ms");
    assert_eq!(
        timeout_event,
        Some(SessionEvent::HeartbeatStatus(HeartbeatStatus::TimedOut))
    );

    let disconnect_event = tokio::time::timeout(Duration::from_millis(500), event_rx.recv())
        .await
        .expect("Disconnected event not received within 500ms");
    assert_eq!(disconnect_event, Some(SessionEvent::Disconnected));
    assert_eq!(session.state(), SessionState::Closed);

    // Keep `session` alive until after EOF is verified so dropping it cannot mask a broken TimedOut shutdown.
    server_handle.await.unwrap();
    drop(session);
}

#[tokio::test]
async fn test_drop_last_session_handle_shuts_down_tasks_while_clone_keeps_alive() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();

    let server_handle = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let handshake = build_account_begin(0x3333_3333, 0x4444_4444);
        let frame = encode_frame(FramerMode::Standard, None, &handshake).unwrap();
        socket.write_all(&frame).await.unwrap();
        socket.flush().await.unwrap();

        let mut buf = [0u8; 1024];
        tokio::time::timeout(Duration::from_millis(500), async {
            loop {
                if socket.read(&mut buf).await.unwrap() == 0 {
                    break;
                }
            }
        })
        .await
        .expect("server did not observe EOF within 500ms after dropping last session handle");
    });

    let (session, mut event_rx) = NetworkSession::connect(addr, SessionConfig::default())
        .await
        .unwrap();
    assert!(matches!(
        event_rx.recv().await,
        Some(SessionEvent::Connected { .. })
    ));

    let session_clone = session.clone();
    drop(session_clone);
    assert!(session.is_connected());

    drop(session);

    let disconnect_event = tokio::time::timeout(Duration::from_millis(500), event_rx.recv())
        .await
        .expect("Disconnected event not received within 500ms");
    assert_eq!(disconnect_event, Some(SessionEvent::Disconnected));
    server_handle.await.unwrap();
}

#[tokio::test]
async fn test_connect_host_resolves_localhost_and_handshakes() {
    let listener = TcpListener::bind("localhost:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();

    let server_send_key = 0x9988_7766u32;
    let server_recv_key = 0x5544_3322u32;

    let server_handle = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let handshake = build_account_begin(server_recv_key, server_send_key);
        let frame = encode_frame(FramerMode::Standard, None, &handshake).unwrap();
        socket.write_all(&frame).await.unwrap();
        socket.flush().await.unwrap();
    });

    let (session, mut event_rx) =
        NetworkSession::connect_host("localhost", port, SessionConfig::default())
            .await
            .unwrap();

    match event_rx.recv().await.unwrap() {
        SessionEvent::Connected {
            send_key,
            recv_key,
            kind,
        } => {
            assert_eq!(send_key, server_recv_key);
            assert_eq!(recv_key, server_send_key);
            assert_eq!(kind, HandshakeKind::AccountBegin);
        }
        other => panic!("Unexpected event: {:?}", other),
    }
    assert!(session.is_connected());

    session.disconnect();
    server_handle.await.unwrap();
}

#[tokio::test]
async fn test_connect_host_rejects_unresolvable_host() {
    let res = NetworkSession::connect_host(
        "nonexistent.invalid",
        1,
        SessionConfig {
            connect_timeout: Duration::from_millis(200),
            ..Default::default()
        },
    )
    .await;
    assert!(matches!(
        res,
        Err(SessionError::Io(_) | SessionError::ConnectTimeout(_))
    ));
}
