use std::path::Path;
use std::sync::Arc;

use jx2_app::{GameSession, GameSessionParityExt, ParityS2cEvent};
use jx2_protocol::npc::{PackedNpcPosition, S2cNpcNormalSync};
use jx2_protocol::{
    C2sFriendRelation, ClientPacket, ProtocolDispatcher, S2cChatChannel, S2cFriendRelationSync,
    S2cSyncWorld, ServerPacket,
};
use jx2_render::RegionCoord;
use jx2_social::FriendActionRequest;
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{EntityKey, NpcKind, WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};

const NEARBY_CHANNEL_ID: u32 = 1;

fn session() -> GameSession {
    let client = Path::new(r"D:\Games\Volam\Client-2021-Offline-Original");
    let mut vfs = VirtualFileSystem::new(client, FindFileMode::PakFirst);
    for name in NPC_FIXTURE_ARCHIVE_PRECEDENCE {
        let path = client.join("data").join(name);
        vfs.add_package(
            PakArchive::open(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display())),
        );
    }
    GameSession::new(WorldSimulation::new(Arc::new(vfs)).expect("load world fixtures"))
}

fn feed(session: &mut GameSession, packet: &ServerPacket) {
    let mut dispatcher = ProtocolDispatcher::new();
    let frame = dispatcher.encode_s2c(packet).expect("encode S2C fixture");
    assert!(session.feed_network_frame(&frame));
}

fn spawn_speaker(session: &mut GameSession, id: u32, name: &str) -> EntityKey {
    feed(
        session,
        &ServerPacket::NpcNormalSync(Box::new(S2cNpcNormalSync {
            id,
            position: PackedNpcPosition {
                mps_x: 64,
                mps_y: 64,
                life_percent: 100,
                ..PackedNpcPosition::default()
            },
            npc_setting_idx: 1,
            kind: NpcKind::Player.to_raw() as u8,
            camp: 1,
            name: name.to_owned(),
            ..S2cNpcNormalSync::default()
        })),
    );
    session.sim.world.get_by_dw_id(id).expect("speaker exists")
}

fn whisper(session: &mut GameSession, sender: &str, text: &str) {
    feed(
        session,
        &ServerPacket::ChatChannel(S2cChatChannel::Whisper {
            sender: sender.to_owned(),
            message: text.to_owned(),
        }),
    );
}

fn nearby(session: &mut GameSession, sender: &str, text: &str) {
    feed(
        session,
        &ServerPacket::ChatChannel(S2cChatChannel::ChannelMessage {
            sender: sender.to_owned(),
            channel_id: NEARBY_CHANNEL_ID,
            message: text.to_owned(),
        }),
    );
}

#[test]
fn friend_relation_sync_updates_friend_view_marriage_and_parity_event() {
    let mut session = session();
    let sync = Box::new(S2cFriendRelationSync::SingleRelation {
        rel_type: S2cFriendRelationSync::REL_SPOUSE,
        state: 120,
        reserved_0b: 0,
        name: "Ngọc Nhi".to_owned(),
    });
    let initial_epoch = session.friend_relation_epoch();
    feed(
        &mut session,
        &ServerPacket::FriendRelationSync(sync.clone()),
    );

    assert!(session.has_friend_relation_sync());
    assert_ne!(session.friend_relation_epoch(), initial_epoch);
    let view = session.friend_view();
    let spouse = &view.groups[0].members[0];
    assert_eq!(spouse.name, "Ngọc Nhi");
    assert_eq!(spouse.friendliness, 120);
    let marriage = session.marriage_info().expect("spouse projection");
    assert_eq!(marriage.spouse_name, "Ngọc Nhi");
    assert_eq!(marriage.spouse_friendliness, 120);
    assert_eq!(
        session.drain_parity_s2c_events(),
        [ParityS2cEvent::FriendRelationSync(sync)]
    );
}

#[test]
fn prepare_friend_action_queues_c2s_and_applies_local_blacklist() {
    let mut session = session();
    assert_eq!(
        session.prepare_friend_action(&FriendActionRequest::RequestSync),
        Ok(true)
    );
    let packets = session.drain_outbound_packets();
    assert!(
        matches!(packets.as_slice(), [ClientPacket::FriendRelation(packet)]
        if matches!(packet.as_ref(), C2sFriendRelation::SyncRequest { .. }))
    );
    assert_eq!(
        session.prepare_friend_action(&FriendActionRequest::AddBlackList {
            name: "Spammer".to_owned(),
        }),
        Ok(false)
    );
    assert!(session.drain_outbound_packets().is_empty());

    feed(
        &mut session,
        &ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 1,
            region_id: RegionCoord::new(0, 0).region_id(),
            weather: 0,
            reserved: [0; 4],
        }),
    );
    feed(
        &mut session,
        &ServerPacket::ChatChannel(S2cChatChannel::NotifyChannelId {
            channel_name: "Cận".to_owned(),
            channel_id: NEARBY_CHANNEL_ID,
            cost: 0,
            flag: 0,
        }),
    );
    let spammer = spawn_speaker(&mut session, 2002, "Spammer");
    let ally = spawn_speaker(&mut session, 2003, "Ally");

    whisper(&mut session, "Spammer", "blocked whisper");
    nearby(&mut session, "Spammer", "blocked Nearby");
    assert!(session.chat_view().messages.is_empty());
    let entity = session.sim.world.get(spammer).expect("Spammer exists");
    assert_eq!(entity.name, "Spammer");
    assert_eq!(entity.kind, NpcKind::Player);
    assert!(entity.chat_bubble.is_none());

    whisper(&mut session, "Ally", "allowed whisper");
    nearby(&mut session, "Ally", "allowed Nearby");
    let view = session.chat_view();
    let texts: Vec<_> = view
        .messages
        .iter()
        .map(|message| message.text.as_str())
        .collect();
    assert_eq!(texts, ["allowed whisper", "allowed Nearby"]);
    let entity = session.sim.world.get(ally).expect("Ally exists");
    assert_eq!(
        entity.chat_bubble.as_ref().expect("Nearby bubble").text,
        "allowed Nearby"
    );
}

#[test]
fn blacklist_ini_session_roundtrip() {
    let mut original = session();
    assert_eq!(
        original.prepare_friend_action(&FriendActionRequest::AddBlackList {
            name: "Spammer".to_owned(),
        }),
        Ok(false)
    );

    let mut restored = session();
    restored.load_blacklist_ini(&original.serialize_blacklist_ini());
    assert_eq!(restored.friend_view().blacklist, ["Spammer"]);
    whisper(&mut restored, "Spammer", "blocked after reload");
    whisper(&mut restored, "Ally", "allowed after reload");
    let view = restored.chat_view();
    assert_eq!(view.messages.len(), 1);
    assert_eq!(view.messages[0].text, "allowed after reload");
}
