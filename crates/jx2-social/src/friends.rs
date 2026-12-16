use jx2_data::utf8_to_tcvn3;
use jx2_protocol::{C2sOpcode, ClientPacket, S2cFriendRelationSync};

use crate::view::{
    FriendActionError, FriendActionRequest, FriendGroupView, FriendMemberView, FriendPanelView,
    RelationKind,
};

// See docs/evidence/parity-audit-protocol-and-opcodes.md §6 (`U-23-PROTO-2`) and
// docs/evidence/f3-pet-master-marriage-protocols.md §3.
pub const FRIEND_RELATION_C2S_OPCODE: u8 = C2sOpcode::Unverified0x72 as u8;
pub const FRIEND_C2S_SUB_GROUP_BATCH: u8 = 0x02;
pub const FRIEND_C2S_SUB_SYNC_REQUEST: u8 = 0x03;
pub const FRIEND_C2S_SUB_ADD_RELATION: u8 = 0x08;
pub const MAX_FRIEND_NAME_TCVN3_BYTES: usize = 31;
pub const SPOUSE_GROUP_NAME: &str = "Phối ngẫu";

#[derive(Debug, Clone, Default)]
struct FriendGroupState {
    group: String,
    members: Vec<FriendMemberView>,
}

/// Authoritative client store for friends, family/sworn, spouse, enemies (`S2C 0x3e` / `C2S 0x72`)
/// and client-local blacklist filtering.
#[derive(Debug, Clone, Default)]
pub struct FriendListStore {
    has_sync: bool,
    epoch: u64,
    groups: Vec<FriendGroupState>,
    blacklist: Vec<String>,
    check_invisible: bool,
    local_player_name: Option<String>,
    last_notice: Option<String>,
}

impl FriendListStore {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_local_player_name(&mut self, name: Option<String>) {
        self.local_player_name = name;
    }

    #[must_use]
    pub fn local_player_name(&self) -> Option<&str> {
        self.local_player_name.as_deref()
    }

    #[must_use]
    pub fn has_sync(&self) -> bool {
        self.has_sync
    }

    #[must_use]
    pub fn epoch(&self) -> u64 {
        self.epoch
    }

    #[must_use]
    pub fn check_invisible(&self) -> bool {
        self.check_invisible
    }

    pub fn clear(&mut self) {
        self.has_sync = false;
        self.epoch = self.epoch.wrapping_add(1);
        self.groups.clear();
        self.blacklist.clear();
        self.check_invisible = false;
        self.local_player_name = None;
        self.last_notice = None;
    }

    /// Consumes a decoded `S2C 0x3e` (`FriendRelationSync`) packet across all 6 legacy sub-commands.
    pub fn apply_friend_relation_sync(&mut self, pkt: &S2cFriendRelationSync) {
        self.has_sync = true;
        self.epoch = self.epoch.wrapping_add(1);
        match pkt {
            S2cFriendRelationSync::Snapshot { groups, .. } => {
                self.groups = groups
                    .iter()
                    .map(|g| FriendGroupState {
                        group: g.group.clone(),
                        members: g
                            .members
                            .iter()
                            .map(|m| FriendMemberView {
                                name: m.name.clone(),
                                online: m.online,
                                friendliness: m.friendliness,
                            })
                            .collect(),
                    })
                    .collect();
            }
            S2cFriendRelationSync::SingleRelation {
                rel_type,
                state,
                name,
                ..
            } => {
                if *rel_type == 0 {
                    if *state >= 0 && !name.is_empty() {
                        for group in &mut self.groups {
                            group.members.retain(|m| m.name != *name);
                        }
                        self.groups.retain(|g| !g.members.is_empty());
                    }
                    return;
                }
                let kind = RelationKind::from_wire(*rel_type);
                let target_group = kind.default_group_name();
                if target_group.is_empty() || name.is_empty() {
                    return;
                }
                let is_spouse = *rel_type == S2cFriendRelationSync::REL_SPOUSE;
                let (online, friendliness) = if is_spouse {
                    (true, (*state).max(0) as u32)
                } else {
                    (*state != 0, 0)
                };
                if let Some(group) = self
                    .groups
                    .iter_mut()
                    .find(|g| matches_group_name(&g.group, target_group))
                {
                    if let Some(member) = group.members.iter_mut().find(|m| m.name == *name) {
                        member.online = online;
                        if is_spouse {
                            member.friendliness = friendliness;
                        }
                    } else {
                        group.members.push(FriendMemberView {
                            name: name.clone(),
                            online,
                            friendliness,
                        });
                    }
                } else {
                    self.groups.push(FriendGroupState {
                        group: target_group.to_owned(),
                        members: vec![FriendMemberView {
                            name: name.clone(),
                            online,
                            friendliness,
                        }],
                    });
                }
                self.last_notice = Some(format!("{target_group}: {name}"));
            }
            S2cFriendRelationSync::Offline { name, .. } => {
                for group in &mut self.groups {
                    for member in &mut group.members {
                        if member.name == *name {
                            member.online = false;
                        }
                    }
                }
            }
            S2cFriendRelationSync::Online { state, name, .. } => {
                let online = *state != 0;
                for group in &mut self.groups {
                    for member in &mut group.members {
                        if member.name == *name {
                            member.online = online;
                        }
                    }
                }
            }
            S2cFriendRelationSync::BatchOnline { state, names } => {
                let online = *state != 0;
                for group in &mut self.groups {
                    for member in &mut group.members {
                        if names.iter().any(|n| n == &member.name) {
                            member.online = online;
                        }
                    }
                }
            }
            S2cFriendRelationSync::Delete { group_name, names } => {
                for group in &mut self.groups {
                    if matches_group_name(&group.group, group_name) {
                        group
                            .members
                            .retain(|m| !names.iter().any(|n| n == &m.name));
                    }
                }
                self.groups.retain(|g| !g.members.is_empty());
            }
            S2cFriendRelationSync::UnknownSub { .. } => {}
        }
    }

    /// Client-local blacklist addition (no C2S wire packet).
    pub fn add_blacklist(&mut self, name: &str) -> Result<bool, FriendActionError> {
        let trimmed = self.validate_target_name(name)?;
        if self.is_blacklisted(&trimmed) {
            return Ok(false);
        }
        self.blacklist.push(trimmed.clone());
        self.last_notice = Some(format!("Blacklisted {trimmed}"));
        self.epoch = self.epoch.wrapping_add(1);
        Ok(true)
    }

    /// Client-local blacklist removal (no C2S wire packet).
    pub fn remove_blacklist(&mut self, name: &str) -> bool {
        let trimmed = name.trim();
        let before = self.blacklist.len();
        self.blacklist
            .retain(|entry| !entry.eq_ignore_ascii_case(trimmed));
        let removed = self.blacklist.len() != before;
        if removed {
            self.last_notice = Some(format!("Unblocked {trimmed}"));
            self.epoch = self.epoch.wrapping_add(1);
        }
        removed
    }

    #[must_use]
    pub fn is_blacklisted(&self, name: &str) -> bool {
        let trimmed = name.trim();
        !trimmed.is_empty()
            && self
                .blacklist
                .iter()
                .any(|entry| entry.eq_ignore_ascii_case(trimmed))
    }

    #[must_use]
    pub fn blacklist(&self) -> &[String] {
        &self.blacklist
    }

    #[must_use]
    pub fn members_in_group(&self, query: &str) -> Vec<&FriendMemberView> {
        self.groups
            .iter()
            .filter(|g| matches_group_name(&g.group, query))
            .flat_map(|g| g.members.iter())
            .collect()
    }

    #[must_use]
    pub fn friends(&self) -> Vec<&FriendMemberView> {
        self.members_in_group(RelationKind::Friend.default_group_name())
    }

    #[must_use]
    pub fn family_members(&self) -> Vec<&FriendMemberView> {
        self.members_in_group(RelationKind::Family.default_group_name())
    }

    #[must_use]
    pub fn spouse(&self) -> Option<&FriendMemberView> {
        self.members_in_group(SPOUSE_GROUP_NAME).into_iter().next()
    }

    #[must_use]
    pub fn enemies(&self) -> Vec<&FriendMemberView> {
        self.members_in_group(RelationKind::Enemy.default_group_name())
    }

    #[must_use]
    pub fn online_count(&self) -> usize {
        self.groups
            .iter()
            .flat_map(|g| g.members.iter())
            .filter(|m| m.online)
            .count()
    }

    #[must_use]
    pub fn total_relation_count(&self) -> usize {
        self.groups.iter().map(|g| g.members.len()).sum()
    }

    #[must_use]
    pub fn view(&self) -> FriendPanelView {
        FriendPanelView {
            has_sync: self.has_sync,
            epoch: self.epoch,
            groups: self
                .groups
                .iter()
                .map(|g| {
                    let (unit, subgroup) = split_unit_group(&g.group);
                    FriendGroupView {
                        group: g.group.clone(),
                        unit: unit.to_owned(),
                        subgroup: subgroup.to_owned(),
                        members: g.members.clone(),
                    }
                })
                .collect(),
            blacklist: self.blacklist.clone(),
            check_invisible: self.check_invisible,
            last_notice: self.last_notice.clone(),
        }
    }

    /// Validates an intent from `KUiChatCentre` and builds the optional `C2S 0x72` packet.
    ///
    /// Blacklist operations and invisible-check toggles are client-local and return `Ok(None)`.
    pub fn prepare_action(
        &mut self,
        req: &FriendActionRequest,
    ) -> Result<Option<ClientPacket>, FriendActionError> {
        match req {
            FriendActionRequest::RequestSync => {
                self.last_notice = Some("Requested friend sync (C2S 0x72 sub 0x03)".to_owned());
                Ok(Some(build_friend_sync_request_packet()))
            }
            FriendActionRequest::AddRelation { rel_type, name } => {
                let trimmed = self.validate_target_name(name)?;
                let pkt = build_add_friend_relation_packet(*rel_type, &trimmed)?;
                self.last_notice = Some(format!(
                    "Sent relation request ({}) -> {trimmed}",
                    rel_type.default_group_name()
                ));
                Ok(Some(pkt))
            }
            FriendActionRequest::SyncGroupBatch {
                unit_group,
                members,
            } => {
                let pkt = build_friend_group_batch_packet(unit_group, members)?;
                self.last_notice = Some(format!("Updated group {unit_group}"));
                Ok(Some(pkt))
            }
            FriendActionRequest::AddBlackList { name } => {
                let _ = self.add_blacklist(name)?;
                Ok(None)
            }
            FriendActionRequest::RemoveBlackList { name } => {
                let _ = self.remove_blacklist(name);
                Ok(None)
            }
            FriendActionRequest::SetCheckInvisible(enabled) => {
                self.check_invisible = *enabled;
                self.epoch = self.epoch.wrapping_add(1);
                Ok(None)
            }
        }
    }

    fn validate_target_name(&self, name: &str) -> Result<String, FriendActionError> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(FriendActionError::EmptyName);
        }
        let encoded = utf8_to_tcvn3(trimmed);
        if encoded.len() > MAX_FRIEND_NAME_TCVN3_BYTES {
            return Err(FriendActionError::NameTooLong {
                max_bytes: MAX_FRIEND_NAME_TCVN3_BYTES,
            });
        }
        if self
            .local_player_name
            .as_deref()
            .is_some_and(|local| local.trim().eq_ignore_ascii_case(trimmed))
        {
            return Err(FriendActionError::SelfTarget);
        }
        Ok(trimmed.to_owned())
    }
}

/// Builds `C2S 0x72 sub 0x03` (`[0x72, 0x07, 0, 0, 0, 0x03, 0xff, 0x01]`).
// TODO(FEAT-23-STAGE2): promote to typed `C2sFriendRelation` in `jx2-protocol` and forward `0x3e` via `GameSession`.
#[must_use]
pub fn build_friend_sync_request_packet() -> ClientPacket {
    ClientPacket::RawUnknown {
        opcode: FRIEND_RELATION_C2S_OPCODE,
        payload: vec![
            0x07,
            0x00,
            0x00,
            0x00,
            FRIEND_C2S_SUB_SYNC_REQUEST,
            0xff,
            0x01,
        ]
        .into(),
    }
}

/// Builds `C2S 0x72 sub 0x08`: `[0x72, wLen=11+name_len, 0x08, rel_type:u32_le, name_len:u8, name[name_len], 0x00]`.
// TODO(FEAT-23-STAGE2): promote to typed `C2sFriendRelation` in `jx2-protocol`.
pub fn build_add_friend_relation_packet(
    rel_type: RelationKind,
    name: &str,
) -> Result<ClientPacket, FriendActionError> {
    let rel_code = rel_type
        .to_wire()
        .ok_or(FriendActionError::InvalidRelationType(0))?;
    if !matches!(rel_code, 1..=4) {
        return Err(FriendActionError::InvalidRelationType(rel_code));
    }
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err(FriendActionError::EmptyName);
    }
    let encoded_name = utf8_to_tcvn3(trimmed);
    if encoded_name.len() > MAX_FRIEND_NAME_TCVN3_BYTES {
        return Err(FriendActionError::NameTooLong {
            max_bytes: MAX_FRIEND_NAME_TCVN3_BYTES,
        });
    }
    let name_len = encoded_name.len();
    let w_len = (11 + name_len) as u32;
    let mut payload = Vec::with_capacity(w_len as usize);
    payload.extend_from_slice(&w_len.to_le_bytes());
    payload.push(FRIEND_C2S_SUB_ADD_RELATION);
    payload.extend_from_slice(&u32::from(rel_code).to_le_bytes());
    payload.push(name_len as u8);
    payload.extend_from_slice(&encoded_name);
    payload.push(0x00);
    Ok(ClientPacket::RawUnknown {
        opcode: FRIEND_RELATION_C2S_OPCODE,
        payload: payload.into(),
    })
}

/// Builds `C2S 0x72 sub 0x02`: `[0x72, wLen, 0x02, 0x01, NUL("unit\ngroup"), (0x02, NUL(name))*, 0x00]`.
// TODO(FEAT-23-STAGE2): promote to typed `C2sFriendRelation` in `jx2-protocol`.
pub fn build_friend_group_batch_packet(
    unit_group: &str,
    members: &[String],
) -> Result<ClientPacket, FriendActionError> {
    let trimmed_group = unit_group.trim();
    if trimmed_group.is_empty() {
        return Err(FriendActionError::EmptyGroupName);
    }
    let encoded_group = utf8_to_tcvn3(trimmed_group);
    let mut payload = Vec::with_capacity(16 + encoded_group.len() + members.len() * 16);
    payload.extend_from_slice(&[0u8; 4]);
    payload.push(FRIEND_C2S_SUB_GROUP_BATCH);
    payload.push(0x01);
    payload.extend_from_slice(&encoded_group);
    payload.push(0x00);
    for member in members {
        let trimmed = member.trim();
        if trimmed.is_empty() {
            return Err(FriendActionError::EmptyName);
        }
        let encoded = utf8_to_tcvn3(trimmed);
        if encoded.len() > MAX_FRIEND_NAME_TCVN3_BYTES {
            return Err(FriendActionError::NameTooLong {
                max_bytes: MAX_FRIEND_NAME_TCVN3_BYTES,
            });
        }
        payload.push(0x02);
        payload.extend_from_slice(&encoded);
        payload.push(0x00);
    }
    payload.push(0x00);
    let w_len = payload.len() as u32;
    payload[..4].copy_from_slice(&w_len.to_le_bytes());
    Ok(ClientPacket::RawUnknown {
        opcode: FRIEND_RELATION_C2S_OPCODE,
        payload: payload.into(),
    })
}

fn split_unit_group(s: &str) -> (&str, &str) {
    match s.split_once('\n') {
        Some((unit, subgroup)) => (unit, subgroup),
        None => ("", s),
    }
}

fn matches_group_name(raw: &str, query: &str) -> bool {
    if raw == query {
        return true;
    }
    if raw.is_empty() || query.is_empty() {
        return false;
    }
    let (raw_unit, raw_sub) = split_unit_group(raw);
    let (q_unit, q_sub) = split_unit_group(query);
    match (raw.contains('\n'), query.contains('\n')) {
        (false, false) => false,
        (true, false) => raw_unit == query || raw_sub == query,
        (false, true) => q_unit == raw || q_sub == raw,
        (true, true) => {
            (raw_sub.is_empty() || q_sub.is_empty()) && !raw_unit.is_empty() && raw_unit == q_unit
        }
    }
}
