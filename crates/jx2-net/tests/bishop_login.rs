//! Live integration test cho Bishop Pre-Game login.
//!
//! Không chạy mặc định; cần một Bishop server thật và test account:
//!
//! ```powershell
//! $env:BISHOP_ADDR="192.168.45.130:32489"
//! $env:BISHOP_ACCOUNT="thanh1"
//! $env:BISHOP_PASSWORD="a"
//! cargo test -p jx2-net --test bishop_login -- --ignored --nocapture
//! ```
//!
//! Test chỉ gửi `C2B_PLAYER_LOGIN_INFO` (opcode 0x20, 219 byte) và đọc
//! `S2C_VERIFY_RESULT`; không ghi hay thay đổi dữ liệu server.

use std::env;
use std::net::SocketAddr;
use std::time::Duration;

use bytes::BytesMut;
use jx2_net::{NetworkSession, SessionConfig, SessionEvent};
use jx2_protocol::bishop::{BishopLoginRequest, BishopVerifyResult};

#[tokio::test]
#[ignore = "requires a live Bishop server and a test account"]
async fn live_bishop_login() {
    let addr_text = env::var("BISHOP_ADDR").expect("BISHOP_ADDR (e.g. 192.168.45.130:32489)");
    let account = env::var("BISHOP_ACCOUNT").expect("BISHOP_ACCOUNT");
    let password = env::var("BISHOP_PASSWORD").expect("BISHOP_PASSWORD");
    let addr: SocketAddr = addr_text.parse().expect("invalid BISHOP_ADDR");
    let identify_mode = env::var("BISHOP_IDENTIFY")
        .map(|v| v != "0" && !v.eq_ignore_ascii_case("false"))
        .unwrap_or(true);
    let config = SessionConfig {
        identify_mode,
        ..Default::default()
    };

    let (session, mut events) = NetworkSession::connect(addr, config)
        .await
        .expect("connect to Bishop");

    let request = BishopLoginRequest::new_2021(&account, &password).expect("build login");
    session
        .send(BytesMut::from(&request.encode()[..]))
        .await
        .expect("send login");

    loop {
        match tokio::time::timeout(Duration::from_secs(10), events.recv()).await {
            Ok(Some(SessionEvent::Packet(payload))) => {
                let result = BishopVerifyResult::decode(&payload).expect("parse verify result");
                println!(
                    "result_code=0x{:X} success={} account={:?} game_version={} bishop_version={}",
                    result.result_code,
                    result.is_success(),
                    result.account_str(),
                    result.game_server_version,
                    result.bishop_version
                );
                assert!(
                    result.is_success(),
                    "login rejected with result_code=0x{:X}",
                    result.result_code
                );
                break;
            }
            Ok(Some(SessionEvent::Connected { kind, .. })) => {
                println!("connected handshake={:?}", kind);
            }
            Ok(Some(SessionEvent::Error(e))) => panic!("session error: {e}"),
            Ok(Some(SessionEvent::Disconnected)) => panic!("disconnected before verify result"),
            Ok(Some(SessionEvent::HeartbeatStatus(status))) => {
                println!("heartbeat: {status:?}");
            }
            Ok(None) => panic!("event channel closed"),
            Err(_) => panic!("timeout waiting for S2C_VERIFY_RESULT"),
        }
    }

    session.disconnect();
}
