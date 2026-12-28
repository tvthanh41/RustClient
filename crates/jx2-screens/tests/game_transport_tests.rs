use std::time::{Duration, Instant};

use bytes::BytesMut;
use jx2_net::transport::{FramedReader, FramedWriter, TransportError};
use jx2_net::{build_account_begin, FramerMode};
use jx2_protocol::bishop::BishopEnterGameInfo;
use jx2_protocol::game_login::{GAME_LOGIN_BODY_SIZE, GAME_LOGIN_OPCODE};
use jx2_screens::game_transport::{
    GameServerTransport, GameTransportEvent, DEFAULT_GAME_RECV_IDLE_TIMEOUT,
};
use tokio::net::TcpListener;
use tokio::runtime::{Builder, Runtime};

const TEST_SEND_KEY: u32 = 0x1122_3344;
const TEST_RECV_KEY: u32 = 0x5566_7788;
const TEST_PLAYER_INDEX: u32 = 8;
const TEST_TOKEN: u32 = 0x7D98_3643;
const TEST_MAC: [u8; 6] = [0x00, 0x0C, 0x29, 0x35, 0xD5, 0x37];

fn build_runtime() -> Runtime {
    Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .expect("build 2-thread tokio runtime")
}

fn test_enter_info(port: u16) -> BishopEnterGameInfo {
    let mut role_name = [0u8; 32];
    role_name[..7].copy_from_slice(b"testabc");
    BishopEnterGameInfo {
        role_name,
        server_group: 1,
        player_index: TEST_PLAYER_INDEX,
        token: TEST_TOKEN,
        mac: TEST_MAC,
        game_ip: [127, 0, 0, 1],
        game_port: port,
        raw: [0u8; 59],
    }
}

fn poll_until<F>(
    transport: &mut GameServerTransport,
    timeout: Duration,
    mut pred: F,
) -> Vec<GameTransportEvent>
where
    F: FnMut(&[GameTransportEvent]) -> bool,
{
    let deadline = Instant::now() + timeout;
    let mut collected = Vec::new();
    while Instant::now() < deadline {
        let batch = transport.poll();
        if !batch.is_empty() {
            collected.extend(batch);
            if pred(&collected) {
                return collected;
            }
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("timed out waiting for transport events; collected={collected:?}");
}

fn assert_login_body(body: &[u8], info: &BishopEnterGameInfo) {
    assert_eq!(body.len(), GAME_LOGIN_BODY_SIZE);
    assert_eq!(body[0], GAME_LOGIN_OPCODE);
    assert_eq!(&body[1..5], &info.player_index.to_le_bytes());
    assert_eq!(&body[5..9], &info.token.to_le_bytes());
    assert_eq!(&body[9..15], &info.mac);
    assert!(
        body[0x0F..].iter().all(|&b| b == 0),
        "padding bytes 0x0F.. must be zero"
    );
}

#[test]
fn unreachable_port_emits_failed_and_never_marks_connected() {
    let runtime = build_runtime();
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind ephemeral port");
    let closed_port = listener.local_addr().expect("local addr").port();
    drop(listener);

    let info = test_enter_info(closed_port);
    let mut transport = GameServerTransport::new();
    let attempt_id = transport
        .connect(&runtime, &info)
        .expect("connect should validate and spawn");

    let events = poll_until(&mut transport, Duration::from_secs(5), |evts| {
        evts.iter()
            .any(|e| matches!(e, GameTransportEvent::Failed { .. }))
    });

    assert!(events.iter().any(|e| matches!(
        e,
        GameTransportEvent::Failed { attempt_id: id, .. } if *id == attempt_id
    )));
    assert!(!transport.is_connected());
    assert!(!transport.send_frame(vec![0x20]));
}

#[test]
fn non_sync_world_first_packet_fails_handshake() {
    let runtime = build_runtime();
    let listener = runtime
        .block_on(TcpListener::bind("127.0.0.1:0"))
        .expect("bind synthetic peer");
    let port = listener.local_addr().expect("peer addr").port();
    let info = test_enter_info(port);
    let expected_info = info.clone();

    let peer = runtime.spawn(async move {
        let (stream, _) = listener.accept().await.expect("accept client");
        let (read_half, write_half) = stream.into_split();
        let mut peer_reader = FramedReader::new(read_half, FramerMode::WithIdentify4, 65535);
        let mut peer_writer = FramedWriter::new(write_half, FramerMode::Standard);

        let handshake = build_account_begin(TEST_SEND_KEY, TEST_RECV_KEY);
        peer_writer
            .write_packet(BytesMut::from(&handshake[..]))
            .await
            .expect("send handshake");
        peer_writer.set_framer_mode(FramerMode::Standard4);

        let login_pkt = peer_reader.read_packet().await.expect("read game login");
        assert_login_body(&login_pkt, &expected_info);

        peer_writer
            .write_packet(BytesMut::from(&[0x99u8, 0x01][..]))
            .await
            .expect("send non-0x22 packet");
    });

    let mut transport = GameServerTransport::new();
    let attempt_id = transport
        .connect(&runtime, &info)
        .expect("connect should validate and spawn");

    let events = poll_until(&mut transport, Duration::from_secs(5), |evts| {
        evts.iter()
            .any(|e| matches!(e, GameTransportEvent::Failed { .. }))
    });

    assert!(events.iter().any(|e| matches!(
        e,
        GameTransportEvent::Failed { attempt_id: id, .. } if *id == attempt_id
    )));
    assert!(!transport.is_connected());
    runtime.block_on(peer).expect("peer task panicked");
}

#[test]
fn valid_handshake_pumps_bidirectional_fifo_and_disconnect_closes_peer() {
    let runtime = build_runtime();
    let listener = runtime
        .block_on(TcpListener::bind("127.0.0.1:0"))
        .expect("bind synthetic peer");
    let port = listener.local_addr().expect("peer addr").port();
    let info = test_enter_info(port);
    let expected_info = info.clone();

    let sync_world = vec![0x22u8, 0x01, 0x02, 0x03];
    let server_frame_1 = vec![0x24u8, 0xAA, 0xBB];
    let server_frame_2 = vec![0x25u8, 0xCC, 0xDD, 0xEE];
    let client_frame_1 = vec![0x41u8, 0x10, 0x11];
    let client_frame_2 = vec![0x42u8, 0x20, 0x21, 0x22];

    let peer_sync = sync_world.clone();
    let stale_sync = sync_world.clone();
    let stale_expected_info = info.clone();
    let peer_s1 = server_frame_1.clone();
    let peer_s2 = server_frame_2.clone();
    let peer_c1 = client_frame_1.clone();
    let peer_c2 = client_frame_2.clone();

    let (received_both_tx, received_both_rx) = std::sync::mpsc::channel();
    let peer = runtime.spawn(async move {
        let (stream, _) = listener.accept().await.expect("accept client");
        let (read_half, write_half) = stream.into_split();
        let mut peer_reader = FramedReader::new(read_half, FramerMode::WithIdentify4, 65535);
        let mut peer_writer = FramedWriter::new(write_half, FramerMode::Standard);

        let handshake = build_account_begin(TEST_SEND_KEY, TEST_RECV_KEY);
        peer_writer
            .write_packet(BytesMut::from(&handshake[..]))
            .await
            .expect("send handshake");
        peer_writer.set_framer_mode(FramerMode::Standard4);

        let login_pkt = peer_reader.read_packet().await.expect("read game login");
        assert_login_body(&login_pkt, &expected_info);

        peer_writer
            .write_packet(BytesMut::from(&peer_sync[..]))
            .await
            .expect("send SyncWorld 0x22");
        peer_writer
            .write_packet(BytesMut::from(&peer_s1[..]))
            .await
            .expect("send server frame 1");
        peer_writer
            .write_packet(BytesMut::from(&peer_s2[..]))
            .await
            .expect("send server frame 2");

        let got_c1 = peer_reader
            .read_packet()
            .await
            .expect("read client frame 1");
        assert_eq!(&got_c1[..], &peer_c1[..]);
        let got_c2 = peer_reader
            .read_packet()
            .await
            .expect("read client frame 2");
        assert_eq!(&got_c2[..], &peer_c2[..]);
        received_both_tx
            .send(())
            .expect("signal client frames received");

        let eof = peer_reader.read_packet().await;
        assert!(
            matches!(eof, Err(TransportError::ConnectionReset)),
            "expected ConnectionReset on disconnect, got {eof:?}"
        );
        listener
    });

    let mut transport = GameServerTransport::new();
    let attempt_id = transport
        .connect(&runtime, &info)
        .expect("connect should validate and spawn");

    let events = poll_until(&mut transport, Duration::from_secs(5), |evts| {
        let frame_count = evts
            .iter()
            .filter(|e| matches!(e, GameTransportEvent::Frame { .. }))
            .count();
        evts.iter()
            .any(|e| matches!(e, GameTransportEvent::Connected { .. }))
            && frame_count >= 2
    });

    assert!(transport.is_connected());
    match &events[0] {
        GameTransportEvent::Connected {
            attempt_id: id,
            initial_frame,
        } => {
            assert_eq!(*id, attempt_id);
            assert_eq!(initial_frame, &sync_world);
        }
        other => panic!("expected Connected first, got {other:?}"),
    }

    let frames: Vec<&[u8]> = events
        .iter()
        .filter_map(|e| match e {
            GameTransportEvent::Frame {
                attempt_id: id,
                payload,
            } => {
                assert_eq!(*id, attempt_id);
                Some(payload.as_slice())
            }
            _ => None,
        })
        .collect();
    assert_eq!(
        frames,
        vec![server_frame_1.as_slice(), server_frame_2.as_slice()]
    );

    assert!(transport.send_frame(client_frame_1));
    assert!(transport.send_frame(client_frame_2));

    received_both_rx
        .recv_timeout(Duration::from_secs(5))
        .expect("peer should receive both client frames");
    transport.disconnect();
    assert!(!transport.is_connected());
    assert!(transport.poll().is_empty());

    let listener = runtime.block_on(peer).expect("peer task panicked");

    let stale_peer = runtime.spawn(async move {
        let (stream, _) = listener.accept().await.expect("accept stale-event client");
        let (read_half, write_half) = stream.into_split();
        let mut peer_reader = FramedReader::new(read_half, FramerMode::WithIdentify4, 65535);
        let mut peer_writer = FramedWriter::new(write_half, FramerMode::Standard);

        let handshake = build_account_begin(TEST_SEND_KEY, TEST_RECV_KEY);
        peer_writer
            .write_packet(BytesMut::from(&handshake[..]))
            .await
            .expect("send handshake");
        peer_writer.set_framer_mode(FramerMode::Standard4);

        let login_pkt = peer_reader.read_packet().await.expect("read game login");
        assert_login_body(&login_pkt, &stale_expected_info);

        peer_writer
            .write_packet(BytesMut::from(&stale_sync[..]))
            .await
            .expect("send SyncWorld 0x22");
        // Closing the write half ensures Connected and Disconnected are queued before the client socket closes.
        drop(peer_writer);

        let eof = peer_reader.read_packet().await;
        assert!(
            matches!(eof, Err(TransportError::ConnectionReset)),
            "expected ConnectionReset after server write half closed, got {eof:?}"
        );
    });

    transport
        .connect(&runtime, &info)
        .expect("reconnect should validate and spawn");
    runtime
        .block_on(stale_peer)
        .expect("stale peer task panicked");

    transport.disconnect();
    assert!(!transport.is_connected());
    assert!(transport.poll().is_empty());
}

#[test]
fn silent_server_triggers_recv_idle_timeout_despite_outbound_traffic() {
    assert_eq!(DEFAULT_GAME_RECV_IDLE_TIMEOUT, Duration::from_secs(15));

    let runtime = build_runtime();
    let listener = runtime
        .block_on(TcpListener::bind("127.0.0.1:0"))
        .expect("bind silent peer");
    let port = listener.local_addr().expect("peer addr").port();
    let info = test_enter_info(port);
    let expected_info = info.clone();

    let peer = runtime.spawn(async move {
        let (stream, _) = listener.accept().await.expect("accept client");
        let (read_half, write_half) = stream.into_split();
        let mut peer_reader = FramedReader::new(read_half, FramerMode::WithIdentify4, 65535);
        let mut peer_writer = FramedWriter::new(write_half, FramerMode::Standard);

        let handshake = build_account_begin(TEST_SEND_KEY, TEST_RECV_KEY);
        peer_writer
            .write_packet(BytesMut::from(&handshake[..]))
            .await
            .expect("send handshake");
        peer_writer.set_framer_mode(FramerMode::Standard4);

        let login_pkt = peer_reader.read_packet().await.expect("read game login");
        assert_login_body(&login_pkt, &expected_info);

        peer_writer
            .write_packet(BytesMut::from(&[0x22u8, 0x01, 0x02, 0x03][..]))
            .await
            .expect("send SyncWorld 0x22");

        let mut received = 0usize;
        while let Ok(Ok(_)) =
            tokio::time::timeout(Duration::from_millis(500), peer_reader.read_packet()).await
        {
            received += 1;
        }
        received
    });

    let mut transport = GameServerTransport::new();
    transport.set_recv_idle_timeout(Duration::from_millis(200));
    assert_eq!(transport.recv_idle_timeout(), Duration::from_millis(200));
    let attempt_id = transport
        .connect(&runtime, &info)
        .expect("connect should validate and spawn");

    let connected_events = poll_until(&mut transport, Duration::from_secs(5), |evts| {
        evts.iter()
            .any(|e| matches!(e, GameTransportEvent::Connected { .. }))
    });
    assert!(connected_events.iter().any(|e| matches!(
        e,
        GameTransportEvent::Connected { attempt_id: id, .. } if *id == attempt_id
    )));
    assert!(transport.is_connected());

    std::thread::sleep(Duration::from_millis(80));
    assert!(transport.send_frame(vec![0x20, 0x01, 0x00, 0x00, 0x00]));
    std::thread::sleep(Duration::from_millis(80));
    assert!(transport.send_frame(vec![0x20, 0x02, 0x00, 0x00, 0x00]));

    let events = poll_until(&mut transport, Duration::from_secs(5), |evts| {
        evts.iter()
            .any(|e| matches!(e, GameTransportEvent::Disconnected { .. }))
    });
    assert!(events.iter().any(|e| matches!(
        e,
        GameTransportEvent::Disconnected { attempt_id: id, reason }
            if *id == attempt_id && reason == "connection timed out"
    )));
    assert!(!transport.is_connected());

    let peer_received = runtime.block_on(peer).expect("peer task panicked");
    assert!(
        peer_received >= 2,
        "peer should have received both outbound frames before timeout, got {peer_received}"
    );
}

#[test]
fn active_server_traffic_resets_recv_idle_timeout() {
    let runtime = build_runtime();
    let listener = runtime
        .block_on(TcpListener::bind("127.0.0.1:0"))
        .expect("bind active peer");
    let port = listener.local_addr().expect("peer addr").port();
    let info = test_enter_info(port);
    let expected_info = info.clone();

    let peer = runtime.spawn(async move {
        let (stream, _) = listener.accept().await.expect("accept client");
        let (read_half, write_half) = stream.into_split();
        let mut peer_reader = FramedReader::new(read_half, FramerMode::WithIdentify4, 65535);
        let mut peer_writer = FramedWriter::new(write_half, FramerMode::Standard);

        let handshake = build_account_begin(TEST_SEND_KEY, TEST_RECV_KEY);
        peer_writer
            .write_packet(BytesMut::from(&handshake[..]))
            .await
            .expect("send handshake");
        peer_writer.set_framer_mode(FramerMode::Standard4);

        let login_pkt = peer_reader.read_packet().await.expect("read game login");
        assert_login_body(&login_pkt, &expected_info);

        peer_writer
            .write_packet(BytesMut::from(&[0x22u8, 0x01, 0x02, 0x03][..]))
            .await
            .expect("send SyncWorld 0x22");

        for i in 0..4u8 {
            tokio::time::sleep(Duration::from_millis(80)).await;
            peer_writer
                .write_packet(BytesMut::from(&[0x24u8, i][..]))
                .await
                .expect("send active inbound frame");
        }

        tokio::time::sleep(Duration::from_secs(1)).await;
    });

    let mut transport = GameServerTransport::new();
    transport.set_recv_idle_timeout(Duration::from_millis(200));
    let attempt_id = transport
        .connect(&runtime, &info)
        .expect("connect should validate and spawn");

    let frame_events = poll_until(&mut transport, Duration::from_secs(5), |evts| {
        evts.iter()
            .filter(|e| matches!(e, GameTransportEvent::Frame { .. }))
            .count()
            >= 4
    });
    assert!(transport.is_connected());
    let frame_payloads: Vec<Vec<u8>> = frame_events
        .iter()
        .filter_map(|e| match e {
            GameTransportEvent::Frame {
                attempt_id: id,
                payload,
            } => {
                assert_eq!(*id, attempt_id);
                Some(payload.clone())
            }
            _ => None,
        })
        .collect();
    assert_eq!(
        frame_payloads,
        vec![vec![0x24, 0], vec![0x24, 1], vec![0x24, 2], vec![0x24, 3],]
    );

    let disconnect_events = poll_until(&mut transport, Duration::from_secs(5), |evts| {
        evts.iter()
            .any(|e| matches!(e, GameTransportEvent::Disconnected { .. }))
    });
    assert!(disconnect_events.iter().any(|e| matches!(
        e,
        GameTransportEvent::Disconnected { attempt_id: id, reason }
            if *id == attempt_id && reason == "connection timed out"
    )));
    assert!(!transport.is_connected());
    runtime.block_on(peer).expect("peer task panicked");
}
