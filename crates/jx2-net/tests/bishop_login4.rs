//! Live Bishop login: 4-byte framing, identify on C2S, plaintext payload.
//!
//! Bishop player sockets (`KG_BishopD` port 32489) use:
//! - C2S: `u32 total_len | u8 identify | plaintext payload`
//! - S2C: `u32 total_len | plaintext payload` (no identify)
//!
//! Requires a valid account/password on the live server.
use std::env;
use std::net::SocketAddr;
use std::time::Duration;

use bytes::BytesMut;
use jx2_net::transport::{FramedReader, FramedWriter};
use jx2_net::FramerMode;
use jx2_protocol::bishop::{
    BishopCreateRoleRequest, BishopCreateRoleResult, BishopLoginRequest, BishopRoleList,
    BishopVerifyResult,
};
use tokio::net::TcpStream;

#[tokio::test]
#[ignore = "requires a live Bishop server and a valid test account"]
async fn live_bishop_login_header4() {
    let addr: SocketAddr = env::var("BISHOP_ADDR").unwrap().parse().unwrap();
    let account = env::var("BISHOP_ACCOUNT").unwrap();
    let password = env::var("BISHOP_PASSWORD").unwrap();

    let stream = TcpStream::connect(addr).await.expect("connect");
    let (read_half, write_half) = stream.into_split();
    let mut reader = FramedReader::new(read_half, FramerMode::Standard, 65535);
    let keys = reader.read_handshake().await.expect("handshake");
    reader.set_framer_mode(FramerMode::Standard4);

    let mut writer = FramedWriter::new(write_half, FramerMode::WithIdentify4);
    writer.enable_identify_only(keys.send_key);

    let req = BishopLoginRequest::new_2021(&account, &password).unwrap();
    writer
        .write_packet(BytesMut::from(&req.encode()[..]))
        .await
        .expect("send login");

    let frame = tokio::time::timeout(Duration::from_secs(10), reader.read_packet())
        .await
        .expect("timeout waiting for verify result")
        .expect("read verify result");
    let result = BishopVerifyResult::decode(&frame).expect("parse verify result");
    println!(
        "result_code=0x{:X} success={} account={:?} game_version={} bishop_version={}",
        result.result_code,
        result.is_success(),
        result.account_str(),
        result.game_server_version,
        result.bishop_version
    );
    assert!(result.is_success(), "result=0x{:X}", result.result_code);

    let role_frame = tokio::time::timeout(Duration::from_secs(10), reader.read_packet())
        .await
        .expect("timeout waiting for role list")
        .expect("read role list");
    let roles = BishopRoleList::decode(&role_frame).expect("parse role list");
    println!(
        "role_count={} roles={:?}",
        roles.roles.len(),
        roles
            .roles
            .iter()
            .map(|r| r.name_str())
            .collect::<Vec<_>>()
    );
    assert!(!roles.roles.is_empty(), "role list is empty");

    let create_name = env::var("BISHOP_CREATE_NAME").unwrap_or_else(|_| "rustabc".to_string());
    let create = BishopCreateRoleRequest::new(&create_name).expect("build create role");
    writer
        .write_packet(BytesMut::from(&create.encode_body()[..]))
        .await
        .expect("send create role");
    let create_frame = tokio::time::timeout(Duration::from_secs(10), reader.read_packet())
        .await
        .expect("timeout waiting for create result")
        .expect("read create result");
    let create_result = BishopCreateRoleResult::decode(&create_frame).expect("parse create result");
    println!(
        "create_name={create_name} create_result={} success={}",
        create_result.result,
        create_result.is_success()
    );
    assert!(
        create_result.is_success(),
        "create role failed with result={}",
        create_result.result
    );
}
