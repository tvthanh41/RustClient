//! Live test: login → role list → enter world → game server login (port 6666).
//! Requires an existing role on the account and a live server.
use std::env;
use std::net::{Ipv4Addr, SocketAddr};
use std::time::Duration;

use bytes::BytesMut;
use jx2_net::transport::{FramedReader, FramedWriter};
use jx2_net::FramerMode;
use jx2_protocol::bishop::{
    BishopEnterGameInfo, BishopEnterGameRequest, BishopLoginRequest, BishopRoleList,
    BishopVerifyResult,
};
use jx2_protocol::game_login::GameServerLoginRequest;
use tokio::net::TcpStream;

#[tokio::test]
#[ignore = "requires a live Bishop/GameServer and an existing role"]
async fn live_enter_world() {
    let addr: SocketAddr = env::var("BISHOP_ADDR").unwrap().parse().unwrap();
    let account = env::var("BISHOP_ACCOUNT").unwrap();
    let password = env::var("BISHOP_PASSWORD").unwrap();
    let role_name = env::var("BISHOP_ENTER_ROLE").unwrap();

    let stream = TcpStream::connect(addr).await.expect("connect Bishop");
    let (read_half, write_half) = stream.into_split();
    let mut reader = FramedReader::new(read_half, FramerMode::Standard, 65535);
    let keys = reader.read_handshake().await.expect("Bishop handshake");
    reader.set_framer_mode(FramerMode::Standard4);
    let mut writer = FramedWriter::new(write_half, FramerMode::WithIdentify4);
    writer.enable_identify_only(keys.send_key);

    let login = BishopLoginRequest::new_2021(&account, &password).expect("build login");
    writer
        .write_packet(BytesMut::from(&login.encode()[..]))
        .await
        .expect("send login");
    let verify = tokio::time::timeout(Duration::from_secs(10), reader.read_packet())
        .await
        .expect("timeout verify")
        .expect("read verify");
    let verify = BishopVerifyResult::decode(&verify).expect("parse verify");
    assert!(
        verify.is_success(),
        "login result=0x{:X}",
        verify.result_code
    );

    let roles_frame = tokio::time::timeout(Duration::from_secs(10), reader.read_packet())
        .await
        .expect("timeout role list")
        .expect("read role list");
    let roles = BishopRoleList::decode(&roles_frame).expect("parse role list");
    println!(
        "role_count={} roles={:?}",
        roles.roles.len(),
        roles.roles.iter().map(|r| r.name_str()).collect::<Vec<_>>()
    );
    assert!(
        roles
            .roles
            .iter()
            .any(|r| r.name_str() == Some(role_name.as_str())),
        "role {role_name} not found"
    );

    let enter = BishopEnterGameRequest::new(&role_name).expect("build enter");
    writer
        .write_packet(BytesMut::from(&enter.encode_body()[..]))
        .await
        .expect("send enter");
    let info_frame = tokio::time::timeout(Duration::from_secs(10), reader.read_packet())
        .await
        .expect("timeout enter info")
        .expect("read enter info");
    let info = BishopEnterGameInfo::decode(&info_frame).expect("parse enter info");
    let game_addr = SocketAddr::from((Ipv4Addr::from(info.game_ip), info.game_port));
    println!(
        "enter_role={:?} player_index={} token=0x{:08X} game_addr={}",
        info.role_name_str(),
        info.player_index,
        info.token,
        game_addr
    );
    assert_eq!(info.role_name_str(), Some(role_name.as_str()));

    let game_stream = TcpStream::connect(game_addr)
        .await
        .expect("connect game server");
    let (game_read, game_write) = game_stream.into_split();
    let mut game_reader = FramedReader::new(game_read, FramerMode::Standard, 65535);
    let game_keys = game_reader.read_handshake().await.expect("game handshake");
    game_reader.set_framer_mode(FramerMode::Standard4);
    let mut game_writer = FramedWriter::new(game_write, FramerMode::WithIdentify4);
    game_writer.enable_identify_only(game_keys.send_key);

    let game_login = GameServerLoginRequest::from_enter_info(&info);
    game_writer
        .write_packet(BytesMut::from(&game_login.encode_body()[..]))
        .await
        .expect("send game login");
    let first = tokio::time::timeout(Duration::from_secs(10), game_reader.read_packet())
        .await
        .expect("timeout game response")
        .expect("read game response");
    println!(
        "game_first_len={} opcode=0x{:02X}",
        first.len(),
        first.first().copied().unwrap_or(0)
    );
    assert!(!first.is_empty());
}
