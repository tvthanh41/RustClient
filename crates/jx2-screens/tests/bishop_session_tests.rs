use std::net::SocketAddr;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use jx2_net::codec::framer::{encode_frame, PacketFramer};
use jx2_net::handshake::build_account_begin;
use jx2_net::FramerMode;
use jx2_protocol::bishop::{
    BishopLoginRequest, BISHOP_LOGIN_BODY_LENGTH, BISHOP_LOGIN_ERR_ACCOUNT_STATE,
    BISHOP_LOGIN_PACKET_SIZE, BISHOP_LOGIN_SUCCESS, BISHOP_OPCODE_LOGIN,
};
use jx2_screens::bishop_session::{BishopEvent, BishopSession, ServerEndpoint};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::runtime::{Builder, Runtime};

fn build_verify_result(result_code: u32, account: &str) -> [u8; BISHOP_LOGIN_PACKET_SIZE] {
    let mut bytes = [0u8; BISHOP_LOGIN_PACKET_SIZE];
    bytes[0] = BISHOP_OPCODE_LOGIN;
    bytes[1..3].copy_from_slice(&BISHOP_LOGIN_BODY_LENGTH.to_le_bytes());
    bytes[3..7].copy_from_slice(&result_code.to_le_bytes());
    let acct_bytes = account.as_bytes();
    let len = acct_bytes.len().min(32);
    bytes[7..7 + len].copy_from_slice(&acct_bytes[..len]);
    bytes[0x6B..0x6F].copy_from_slice(&309u32.to_le_bytes());
    bytes[0x6F..0x73].copy_from_slice(&2u32.to_le_bytes());
    bytes
}

async fn read_login_request(stream: &mut TcpStream) -> BishopLoginRequest {
    BishopLoginRequest::decode(&read_request(stream).await).expect("valid login request")
}

async fn read_request(stream: &mut TcpStream) -> Vec<u8> {
    let mut framer = PacketFramer::new(FramerMode::WithIdentify4);
    let mut buf = [0u8; 1024];
    loop {
        if let Some(frame) = framer.poll_next().expect("valid frame") {
            assert!(frame.identify_code.is_some());
            return frame.payload.to_vec();
        }
        let n = stream.read(&mut buf).await.expect("read login");
        assert!(n > 0, "unexpected EOF before login request");
        framer.feed(&buf[..n]);
    }
}

async fn send_handshake(stream: &mut TcpStream) -> std::io::Result<()> {
    let handshake = build_account_begin(0x1122_3344, 0x5566_7788);
    let frame = encode_frame(FramerMode::Standard, None, &handshake).expect("encode handshake");
    stream.write_all(&frame).await?;
    stream.flush().await
}

async fn wait_for_eof(stream: &mut TcpStream) {
    let mut buf = [0u8; 64];
    loop {
        match stream.read(&mut buf).await {
            Ok(0) | Err(_) => break,
            Ok(_) => {}
        }
    }
}

fn spawn_peer<F, Fut>(rt: &Runtime, handler: F) -> SocketAddr
where
    F: FnOnce(TcpStream) -> Fut + Send + 'static,
    Fut: std::future::Future<Output = ()> + Send + 'static,
{
    let listener = rt
        .block_on(TcpListener::bind("127.0.0.1:0"))
        .expect("bind listener");
    let addr = listener.local_addr().expect("listener addr");
    rt.spawn(async move {
        let (stream, _) = listener.accept().await.expect("accept peer");
        handler(stream).await;
    });
    addr
}

fn spawn_success_peer(
    rt: &Runtime,
    account: &'static str,
) -> (SocketAddr, mpsc::Receiver<()>, mpsc::Receiver<()>) {
    let (sent_tx, sent_rx) = mpsc::channel();
    let (eof_tx, eof_rx) = mpsc::channel();
    let addr = spawn_peer(rt, move |mut stream| async move {
        if send_handshake(&mut stream).await.is_err() {
            return;
        }
        let req = read_login_request(&mut stream).await;
        assert_eq!(req.bishop_version, 2);
        let resp = build_verify_result(BISHOP_LOGIN_SUCCESS, account);
        let frame = encode_frame(FramerMode::Standard4, None, &resp).expect("encode verify");
        stream.write_all(&frame).await.expect("write verify");
        stream.flush().await.expect("flush verify");
        let _ = sent_tx.send(());
        wait_for_eof(&mut stream).await;
        let _ = eof_tx.send(());
    });
    (addr, sent_rx, eof_rx)
}

fn poll_until_event(session: &mut BishopSession, timeout: Duration) -> BishopEvent {
    let deadline = Instant::now() + timeout;
    loop {
        let mut events = session.poll();
        if !events.is_empty() {
            assert_eq!(events.len(), 1, "expected single event, got {events:?}");
            return events.remove(0);
        }
        assert!(
            Instant::now() < deadline,
            "timed out waiting for BishopEvent"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn bishop_session_dynamic_password_challenge_resend_and_submit() {
    let rt = Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .unwrap();
    let addr = spawn_peer(&rt, |mut stream| async move {
        send_handshake(&mut stream).await.unwrap();
        read_login_request(&mut stream).await;
        let first = [0x8a, 0, 3, 0, 0, 0, 0, b'1', b'2', 0];
        let second = [0x8a, 1, 2, 0, 0, 0, 0, b'3', b'4', 0];
        for challenge in [first, second] {
            stream
                .write_all(&encode_frame(FramerMode::Standard4, None, &challenge).unwrap())
                .await
                .unwrap();
            let frame = read_request(&mut stream).await;
            if challenge == first {
                assert_eq!(frame, [0x5d]);
            } else {
                assert_eq!(frame.len(), 33);
                assert_eq!(&frame[..7], b"\x5e345678");
                assert!(frame[7..].iter().all(|&b| b == 0));
            }
        }
        let verify = build_verify_result(BISHOP_LOGIN_SUCCESS, "tester");
        stream
            .write_all(&encode_frame(FramerMode::Standard4, None, &verify).unwrap())
            .await
            .unwrap();
        wait_for_eof(&mut stream).await;
    });
    let mut session = BishopSession::new().unwrap();
    let attempt = session.submit_login(addr.into(), "tester".into(), "secret".into());
    let timeout = Duration::from_secs(3);
    for (series, tries, error) in [("12", 3, false), ("34", 2, true)] {
        let BishopEvent::DynamicPasswordChallenge {
            attempt_id,
            challenge,
        } = poll_until_event(&mut session, timeout)
        else {
            panic!("expected challenge")
        };
        assert_eq!(attempt_id, attempt);
        assert_eq!(challenge.series, series);
        assert_eq!(challenge.try_times_left, tries);
        assert_eq!(challenge.show_last_error, error);
        if !error {
            assert!(session.resend_dynamic_password());
        }
    }
    assert!(session.submit_dynamic_password("5678".into()));
    assert!(
        matches!(poll_until_event(&mut session, timeout), BishopEvent::AuthVerified{attempt_id, ..} if attempt_id == attempt)
    );
    assert!(!session.resend_dynamic_password());
}

#[test]
fn bishop_session_handles_rejection_stale_attempts_and_success() {
    let peer_rt = Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .expect("peer runtime");

    let reject_addr = spawn_peer(&peer_rt, |mut stream| async move {
        if send_handshake(&mut stream).await.is_err() {
            return;
        }
        let _req = read_login_request(&mut stream).await;
        let resp = build_verify_result(BISHOP_LOGIN_ERR_ACCOUNT_STATE, "alice");
        let frame = encode_frame(FramerMode::Standard4, None, &resp).expect("encode verify");
        stream.write_all(&frame).await.expect("write verify");
        stream.flush().await.expect("flush verify");
    });

    let (stalled_req_tx, stalled_req_rx) = mpsc::channel();
    let (stalled_eof_tx, stalled_eof_rx) = mpsc::channel();
    let stalled_addr = spawn_peer(&peer_rt, |mut stream| async move {
        if send_handshake(&mut stream).await.is_err() {
            return;
        }
        let _req = read_login_request(&mut stream).await;
        let _ = stalled_req_tx.send(());
        wait_for_eof(&mut stream).await;
        let _ = stalled_eof_tx.send(());
    });

    let (queued_addr, queued_sent_rx, queued_eof_rx) = spawn_success_peer(&peer_rt, "stale-queued");
    let (ok_addr, _ok_sent_rx, eof_rx) = spawn_success_peer(&peer_rt, "bob");
    let (disconnect_queued_addr, dq_sent_rx, dq_eof_rx) =
        spawn_success_peer(&peer_rt, "stale-disconnect");

    let mut session = BishopSession::new().expect("create BishopSession");

    // 1. Rejected login (0x50003) emits AuthFailed with matching attempt_id and result_code.
    let attempt_reject = session.submit_login(
        ServerEndpoint::from(reject_addr),
        "alice".into(),
        "wrong".into(),
    );
    match poll_until_event(&mut session, Duration::from_secs(3)) {
        BishopEvent::AuthFailed {
            attempt_id,
            message,
            result_code,
        } => {
            assert_eq!(attempt_id, attempt_reject);
            assert_eq!(result_code, Some(BISHOP_LOGIN_ERR_ACCOUNT_STATE));
            assert!(
                message.contains("50003"),
                "expected 0x50003 in failure message, got: {message}"
            );
        }
        other => panic!("expected AuthFailed, got {other:?}"),
    }

    // 2a. Stalled in-flight attempt is aborted (EOF on peer) when superseded.
    let attempt_stalled = session.submit_login(
        ServerEndpoint::from(stalled_addr),
        "bob".into(),
        "stale".into(),
    );
    stalled_req_rx
        .recv_timeout(Duration::from_secs(2))
        .expect("stalled peer should receive login request");

    let attempt_queued = session.submit_login(
        ServerEndpoint::from(queued_addr),
        "bob".into(),
        "queued".into(),
    );
    assert!(attempt_queued > attempt_stalled);
    stalled_eof_rx
        .recv_timeout(Duration::from_secs(2))
        .expect("stalled peer should observe EOF when superseded");

    // 2b. Already-queued event from a completed attempt is discarded by poll() after supersession.
    queued_sent_rx
        .recv_timeout(Duration::from_secs(2))
        .expect("queued peer should send verify response");
    std::thread::sleep(Duration::from_millis(50));

    let attempt_ok =
        session.submit_login(ServerEndpoint::from(ok_addr), "bob".into(), "secret".into());
    assert!(attempt_ok > attempt_queued);
    queued_eof_rx
        .recv_timeout(Duration::from_secs(2))
        .expect("queued peer should observe EOF when superseded");

    match poll_until_event(&mut session, Duration::from_secs(3)) {
        BishopEvent::AuthVerified { attempt_id, result } => {
            assert_eq!(attempt_id, attempt_ok);
            assert!(result.is_success());
            assert_eq!(result.account_str(), Some("bob"));
        }
        other => panic!("expected AuthVerified, got {other:?}"),
    }
    std::thread::sleep(Duration::from_millis(50));
    assert!(
        session.poll().is_empty(),
        "stale attempt must not emit any events"
    );

    // 3. disconnect() closes the live Bishop connection cleanly (EOF on peer).
    session.disconnect();
    eof_rx
        .recv_timeout(Duration::from_secs(2))
        .expect("peer should observe EOF after disconnect()");

    // 4. disconnect() also discards an already-queued event before poll().
    let _attempt_dq = session.submit_login(
        ServerEndpoint::from(disconnect_queued_addr),
        "bob".into(),
        "queued2".into(),
    );
    dq_sent_rx
        .recv_timeout(Duration::from_secs(2))
        .expect("disconnect-queued peer should send verify response");
    std::thread::sleep(Duration::from_millis(50));
    session.disconnect();
    dq_eof_rx
        .recv_timeout(Duration::from_secs(2))
        .expect("disconnect-queued peer should observe EOF after disconnect()");
    assert!(
        session.poll().is_empty(),
        "poll() must discard already-queued event after disconnect()"
    );
}

#[test]
fn bishop_session_connects_via_localhost_dns_endpoint() {
    let peer_rt = Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .expect("peer runtime");
    let listener = peer_rt
        .block_on(TcpListener::bind("localhost:0"))
        .expect("bind localhost");
    let port = listener.local_addr().expect("listener addr").port();
    let (eof_tx, eof_rx) = mpsc::channel();
    peer_rt.spawn(async move {
        let (mut stream, _) = listener.accept().await.expect("accept peer");
        if send_handshake(&mut stream).await.is_err() {
            return;
        }
        let req = read_login_request(&mut stream).await;
        assert_eq!(req.bishop_version, 2);
        let resp = build_verify_result(BISHOP_LOGIN_SUCCESS, "dnsuser");
        let frame = encode_frame(FramerMode::Standard4, None, &resp).expect("encode verify");
        stream.write_all(&frame).await.expect("write verify");
        stream.flush().await.expect("flush verify");
        wait_for_eof(&mut stream).await;
        let _ = eof_tx.send(());
    });

    let mut session = BishopSession::new().expect("create BishopSession");
    session.submit_login(
        ServerEndpoint::new("localhost", port),
        "dnsuser".into(),
        "secret".into(),
    );
    match poll_until_event(&mut session, Duration::from_secs(3)) {
        BishopEvent::AuthVerified { result, .. } => {
            assert!(result.is_success());
            assert_eq!(result.account_str(), Some("dnsuser"));
        }
        other => panic!("expected AuthVerified, got {other:?}"),
    }
    session.disconnect();
    assert!(eof_rx.recv_timeout(Duration::from_secs(2)).is_ok());
}
