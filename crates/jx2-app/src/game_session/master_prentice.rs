use super::*;

#[derive(Default)]
pub(super) struct MasterPrenticeSession {
    pub(super) master_prentice: Option<MasterPrenticeState>,
    pub(super) master_prentice_sync_requested: bool,
    pub(super) master_prentice_epoch: u64,
    pub(super) master_prentice_control_epoch: u64,
}

/// Read-only F3 Tab 4 (`KUiMarriageInfo`) snapshot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarriageInfoView {
    pub spouse_name: String,
    pub spouse_online: bool,
    pub spouse_friendliness: u32,
    pub male_name: String,
    pub female_name: String,
    pub dong_tam_text: String,
    pub date_text: String,
    pub portrait_index: Option<u8>,
    pub skill_levels: [u16; 5],
}

/// Domain actions mapped to all 15 `C2S 0x57` (`C2sMasterPrentice`) sub-commands (`0x00..=0x0e`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MasterPrenticeAction {
    Relay00 {
        param: u32,
    },
    Relay01 {
        param: u32,
        flag: u8,
    },
    Relay02 {
        name: String,
    },
    Relay03,
    Relay04 {
        param: u32,
    },
    Relay05,
    ChangeWords {
        words: String,
    },
    MasterTransfer {
        name: String,
    },
    MasterLalala {
        name: String,
    },
    PrenticeTransfer {
        name: String,
    },
    Relay0a {
        name: String,
        param: u32,
    },
    /// `sub 0x0b` is an empty server no-op (`SO2GameSvrD 0x0066b56f`); rejected without emitting packets.
    ServerNoOp,
    Relay0c {
        name: String,
        param: u32,
    },
    Relay0d {
        name: String,
        param: u32,
    },
    QueryTree,
}

/// Lineage state synchronized from `S2C 0x7f` (`S2cMasterPrenticeSync`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MasterPrenticeState {
    pub words: String,
    pub root_name: String,
    pub root: Option<MasterPrenticeNode>,
    pub pending: Vec<MasterPrenticePendingEntry>,
    pub last_control_event: Option<(u8, Vec<u8>)>,
    pub control_refresh_count: u32,
    pub last_incremental_event: Option<(u8, Vec<u8>)>,
    pub incremental_update_count: u32,
    pub unknown_sub_count: u32,
    pub last_unknown_sub: Option<u8>,
}

/// Flattened lineage member entry for F3 Tab 3 (`KUiMasterPrentice`) rendering.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MasterPrenticeMemberView {
    pub name: String,
    pub is_master: bool,
    pub level: u16,
    pub online: bool,
}

/// Read-only F3 Tab 3 (`KUiMasterPrentice`) snapshot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MasterPrenticeView {
    pub words: String,
    pub root_name: String,
    pub master_points: i32,
    pub moral_points: i32,
    pub task_id: i16,
    pub task_progress: i16,
    pub members: Vec<MasterPrenticeMemberView>,
    pub pending: Vec<MasterPrenticePendingEntry>,
}

impl MasterPrenticeState {
    #[must_use]
    pub fn is_enabled(&self) -> bool {
        self.root
            .as_ref()
            .is_some_and(MasterPrenticeNode::is_enabled)
    }

    pub(super) fn apply_packet(&mut self, pkt: &S2cMasterPrenticeSync, local_name: Option<&str>) {
        match pkt {
            S2cMasterPrenticeSync::FullTree {
                words,
                root_name,
                root,
            } => {
                self.words = words.clone();
                self.root_name = root_name.clone();
                self.root = Some((**root).clone());
            }
            S2cMasterPrenticeSync::PendingList { entries } => {
                self.pending = entries.clone();
            }
            S2cMasterPrenticeSync::IncrementalUpdate {
                update_kind,
                payload,
            } => {
                self.apply_incremental(*update_kind, payload, local_name);
            }
            S2cMasterPrenticeSync::Control {
                control_kind,
                payload,
            } => {
                // `0x0053e490` dispatches `0x00..=0x14` and emits `CDC 0x80`.
                if *control_kind <= 0x14 {
                    self.last_control_event = Some((*control_kind, payload.clone()));
                    self.control_refresh_count = self.control_refresh_count.saturating_add(1);
                } else {
                    self.unknown_sub_count = self.unknown_sub_count.saturating_add(1);
                    self.last_unknown_sub = Some(*control_kind);
                }
            }
            S2cMasterPrenticeSync::UnknownSub { sub_cmd, .. } => {
                self.unknown_sub_count = self.unknown_sub_count.saturating_add(1);
                self.last_unknown_sub = Some(*sub_cmd);
            }
        }
    }

    fn apply_incremental(&mut self, update_kind: u8, payload: &[u8], local_name: Option<&str>) {
        self.last_incremental_event = Some((update_kind, payload.to_vec()));
        self.incremental_update_count = self.incremental_update_count.saturating_add(1);
        match update_kind {
            0x00 | 0x01 => {
                let name = decode_nul_tcvn3(payload, C2sMasterPrentice::NAME_LEN);
                if let Some(root) = self.root.as_mut() {
                    if let Some(node) = find_mp_node_mut(root, &self.root_name, &name) {
                        if update_kind == 0x00 {
                            node.set_online(true);
                            node.set_flags(node.flags() | 0x01);
                            node.set_expire_offset(i32::MAX);
                        }
                        if payload.len() >= 0x40 {
                            copy_nul_tcvn3_into(
                                &mut node.raw_head[0x3c..0x5c],
                                &payload[0x20..0x40],
                            );
                        }
                        if payload.len() >= 0x48 {
                            node.raw_head[0x26] = payload[0x43];
                            node.raw_head[0x27] = payload[0x42];
                            node.raw_head[0x28..0x2a].copy_from_slice(&payload[0x40..0x42]);
                            node.raw_head[0x2a..0x2c].copy_from_slice(&payload[0x44..0x46]);
                        }
                    }
                }
            }
            0x02 | 0x03 => {
                let name = decode_nul_tcvn3(payload, C2sMasterPrentice::NAME_LEN);
                if let Some(root) = self.root.as_mut() {
                    if let Some(node) = find_mp_node_mut(root, &self.root_name, &name) {
                        node.set_online(false);
                        node.set_flags(node.flags() & !0x01);
                    }
                }
            }
            0x06 | 0x07 | 0x0b => {
                if payload.len() > 0x20 {
                    let target_name =
                        decode_nul_tcvn3(&payload[0x20..], C2sMasterPrentice::NAME_LEN);
                    if !target_name.is_empty() {
                        if let Some(root) = self.root.as_mut() {
                            remove_mp_child(root, &target_name);
                        }
                        if local_name.is_some_and(|ln| ln == target_name) {
                            self.root = None;
                        }
                    }
                }
            }
            0x08 => {
                self.words = decode_nul_tcvn3(payload, C2sMasterPrentice::WORDS_LEN);
            }
            0x09 => {}
            0x0a => {
                let name = decode_nul_tcvn3(payload, C2sMasterPrentice::NAME_LEN);
                if let Some(root) = self.root.as_mut() {
                    if let Some(node) = find_mp_node_mut(root, &self.root_name, &name) {
                        node.set_flags(node.flags() & !MasterPrenticeNode::FLAG_ENABLED);
                    }
                    if local_name.is_some_and(|ln| ln == name) {
                        root.set_flags(root.flags() & !MasterPrenticeNode::FLAG_ENABLED);
                    }
                }
            }
            0x15 | 0x16 => {
                let name = decode_nul_tcvn3(payload, C2sMasterPrentice::NAME_LEN);
                if payload.len() >= 0x22 {
                    let delta = u16::from_le_bytes([payload[0x20], payload[0x21]]) as i16;
                    if let Some(root) = self.root.as_mut() {
                        if let Some(node) = find_mp_node_mut(root, &self.root_name, &name) {
                            let cur_mp = mp_node_i16(node, 0x0c);
                            node.raw_head[0x0c..0x0e]
                                .copy_from_slice(&(cur_mp.saturating_sub(delta)).to_le_bytes());
                            if update_kind == 0x15 {
                                let cur_prog = mp_node_i16(node, 0x0e);
                                node.raw_head[0x0e..0x10].copy_from_slice(
                                    &(cur_prog.saturating_add(delta)).to_le_bytes(),
                                );
                            } else if payload.len() >= 0x24
                                && u16::from_le_bytes([payload[0x22], payload[0x23]]) == 0
                            {
                                let cur_moral = mp_node_i32(node, 0x16);
                                node.raw_head[0x16..0x1a].copy_from_slice(
                                    &(cur_moral.saturating_add(i32::from(delta))).to_le_bytes(),
                                );
                            }
                        }
                    }
                }
            }
            0x19 => {
                let name = decode_nul_tcvn3(payload, C2sMasterPrentice::NAME_LEN);
                self.pending.retain(|e| e.name != name);
            }
            0x04 | 0x05 | 0x0c..=0x14 | 0x17 | 0x18 => {
                // TODO(FEAT-17-14-02): payload layouts unverified in 0x0053ee30
            }
            _ => {
                self.unknown_sub_count = self.unknown_sub_count.saturating_add(1);
                self.last_unknown_sub = Some(update_kind);
            }
        }
    }

    fn to_view(&self, root: &MasterPrenticeNode, local_name: Option<&str>) -> MasterPrenticeView {
        let mut members = Vec::new();
        collect_mp_members(root, &self.root_name, true, &mut members);
        let focus = local_name
            .and_then(|name| find_mp_node(root, &self.root_name, name))
            .unwrap_or(root);
        MasterPrenticeView {
            words: self.words.clone(),
            root_name: self.root_name.clone(),
            master_points: i32::from(mp_node_i16(focus, 0x0c)),
            moral_points: mp_node_i32(focus, 0x16),
            task_id: mp_node_i16(focus, 0x08),
            task_progress: mp_node_i16(focus, 0x0e),
            members,
            pending: self.pending.clone(),
        }
    }
}

fn decode_nul_tcvn3(bytes: &[u8], max_len: usize) -> String {
    let end = bytes
        .iter()
        .position(|&b| b == 0)
        .unwrap_or(bytes.len())
        .min(max_len);
    jx2_data::tcvn3_to_utf8(&bytes[..end])
}

fn copy_nul_tcvn3_into(dst: &mut [u8], src: &[u8]) {
    dst.fill(0);
    if dst.is_empty() {
        return;
    }
    let max_copy = dst.len() - 1;
    let copy_len = src
        .iter()
        .position(|&b| b == 0)
        .unwrap_or(src.len())
        .min(max_copy);
    dst[..copy_len].copy_from_slice(&src[..copy_len]);
}

fn mp_node_i16(node: &MasterPrenticeNode, offset: usize) -> i16 {
    i16::from_le_bytes([node.raw_head[offset], node.raw_head[offset + 1]])
}

fn mp_node_u16(node: &MasterPrenticeNode, offset: usize) -> u16 {
    u16::from_le_bytes([node.raw_head[offset], node.raw_head[offset + 1]])
}

fn mp_node_i32(node: &MasterPrenticeNode, offset: usize) -> i32 {
    i32::from_le_bytes([
        node.raw_head[offset],
        node.raw_head[offset + 1],
        node.raw_head[offset + 2],
        node.raw_head[offset + 3],
    ])
}

fn mp_node_display_name(node: &MasterPrenticeNode, fallback: &str) -> String {
    let role = node.role_name();
    if role.is_empty() {
        fallback.to_string()
    } else {
        role
    }
}

fn find_mp_node<'a>(
    node: &'a MasterPrenticeNode,
    edge_name: &str,
    target: &str,
) -> Option<&'a MasterPrenticeNode> {
    if edge_name == target || node.role_name() == target {
        return Some(node);
    }
    for child in &node.children {
        if let Some(found) = find_mp_node(&child.node, &child.name, target) {
            return Some(found);
        }
    }
    None
}

fn find_mp_node_mut<'a>(
    node: &'a mut MasterPrenticeNode,
    edge_name: &str,
    target: &str,
) -> Option<&'a mut MasterPrenticeNode> {
    if edge_name == target || node.role_name() == target {
        return Some(node);
    }
    for child in &mut node.children {
        if let Some(found) = find_mp_node_mut(&mut child.node, &child.name, target) {
            return Some(found);
        }
    }
    None
}

fn remove_mp_child(node: &mut MasterPrenticeNode, target: &str) -> bool {
    let before = node.children.len();
    node.children
        .retain(|child| child.name != target && child.node.role_name() != target);
    if node.children.len() != before {
        return true;
    }
    for child in &mut node.children {
        if remove_mp_child(&mut child.node, target) {
            return true;
        }
    }
    false
}

fn collect_mp_members(
    node: &MasterPrenticeNode,
    edge_name: &str,
    is_master: bool,
    out: &mut Vec<MasterPrenticeMemberView>,
) {
    out.push(MasterPrenticeMemberView {
        name: mp_node_display_name(node, edge_name),
        is_master,
        level: mp_node_u16(node, 0x28),
        online: node.online(),
    });
    for child in &node.children {
        collect_mp_members(&child.node, &child.name, false, out);
    }
}

impl GameSession {
    /// Returns whether `S2C 0x7f` Master/Prentice lineage is active (`flags & 4 != 0`, `0x004174bf`).
    #[must_use]
    pub fn is_master_prentice_enabled(&self) -> bool {
        self.master_prentice_session
            .master_prentice
            .as_ref()
            .is_some_and(MasterPrenticeState::is_enabled)
    }

    /// Returns whether any `S2C 0x7f` Master/Prentice packet has been applied.
    #[must_use]
    pub fn has_master_prentice_sync(&self) -> bool {
        self.master_prentice_session.master_prentice.is_some()
    }

    /// Monotonic counter incremented whenever `S2C 0x7f` Master/Prentice state changes or clears.
    #[must_use]
    pub fn master_prentice_epoch(&self) -> u64 {
        self.master_prentice_session.master_prentice_epoch
    }

    /// Clears cached `S2C 0x7f` Master/Prentice state (e.g. on disconnect or character switch).
    pub fn clear_master_prentice(&mut self) {
        self.master_prentice_session.master_prentice = None;
        self.master_prentice_session.master_prentice_sync_requested = false;
        self.master_prentice_session.master_prentice_epoch = self
            .master_prentice_session
            .master_prentice_epoch
            .wrapping_add(1);
        self.master_prentice_session.master_prentice_control_epoch = self
            .master_prentice_session
            .master_prentice_control_epoch
            .wrapping_add(1);
    }

    /// Monotonic counter incremented on `S2C 0x7f sub 0x18` (`Control`, `CDC 0x80`) or clear.
    #[must_use]
    pub fn master_prentice_control_epoch(&self) -> u64 {
        self.master_prentice_session.master_prentice_control_epoch
    }

    #[must_use]
    pub fn master_prentice_last_control_event(&self) -> Option<(u8, &[u8])> {
        self.master_prentice_session
            .master_prentice
            .as_ref()?
            .last_control_event
            .as_ref()
            .map(|(k, p)| (*k, p.as_slice()))
    }

    #[must_use]
    pub fn master_prentice_last_incremental_event(&self) -> Option<(u8, &[u8])> {
        self.master_prentice_session
            .master_prentice
            .as_ref()?
            .last_incremental_event
            .as_ref()
            .map(|(k, p)| (*k, p.as_slice()))
    }

    #[must_use]
    pub fn master_prentice_state(&self) -> Option<&MasterPrenticeState> {
        self.master_prentice_session.master_prentice.as_ref()
    }

    /// Queues `C2S 0x57` for a Master/Prentice action; returns `false` with 0 packets for `ServerNoOp`.
    pub fn request_master_prentice_action(&mut self, action: MasterPrenticeAction) -> bool {
        let pkt = match action {
            MasterPrenticeAction::Relay00 { param } => C2sMasterPrentice::relay_00(param),
            MasterPrenticeAction::Relay01 { param, flag } => {
                C2sMasterPrentice::relay_01(param, flag)
            }
            MasterPrenticeAction::Relay02 { name } => C2sMasterPrentice::relay_02(name),
            MasterPrenticeAction::Relay03 => C2sMasterPrentice::relay_03(),
            MasterPrenticeAction::Relay04 { param } => C2sMasterPrentice::relay_04(param),
            MasterPrenticeAction::Relay05 => C2sMasterPrentice::relay_05(),
            MasterPrenticeAction::ChangeWords { words } => C2sMasterPrentice::change_words(words),
            MasterPrenticeAction::MasterTransfer { name } => {
                C2sMasterPrentice::master_transfer(name)
            }
            MasterPrenticeAction::MasterLalala { name } => C2sMasterPrentice::master_lalala(name),
            MasterPrenticeAction::PrenticeTransfer { name } => {
                C2sMasterPrentice::prentice_transfer(name)
            }
            MasterPrenticeAction::Relay0a { name, param } => {
                C2sMasterPrentice::relay_0a(name, param)
            }
            MasterPrenticeAction::ServerNoOp => return false,
            MasterPrenticeAction::Relay0c { name, param } => {
                C2sMasterPrentice::relay_0c(name, param)
            }
            MasterPrenticeAction::Relay0d { name, param } => {
                C2sMasterPrentice::relay_0d(name, param)
            }
            MasterPrenticeAction::QueryTree => C2sMasterPrentice::query_tree(),
        };
        self.send_master_prentice(pkt);
        true
    }

    /// Emits `C2S 0x57 sub=0x0e` (6 B) once while the Master/Prentice tree is unsynced (`0x004174bf`).
    pub fn request_master_prentice_sync(&mut self) {
        let has_tree = self
            .master_prentice_session
            .master_prentice
            .as_ref()
            .is_some_and(|mp| mp.root.is_some());
        if has_tree || self.master_prentice_session.master_prentice_sync_requested {
            return;
        }
        self.master_prentice_session.master_prentice_sync_requested = true;
        self.outbound_packets
            .push(ClientPacket::MasterPrentice(C2sMasterPrentice::query_tree()));
    }

    /// Read-only F3 Tab 3 (`KUiMasterPrentice`) snapshot when `flags & 4 != 0`.
    #[must_use]
    pub fn master_prentice_view(&self) -> Option<MasterPrenticeView> {
        let mp = self.master_prentice_session.master_prentice.as_ref()?;
        if !mp.is_enabled() {
            return None;
        }
        let root = mp.root.as_ref()?;
        Some(mp.to_view(root, self.local_player_name()))
    }

    /// Read-only F3 Tab 4 (`KUiMarriageInfo`) snapshot when a `"Phối ngẫu"` spouse exists.
    #[must_use]
    pub fn marriage_info(&self) -> Option<MarriageInfoView> {
        let spouse = self.friends.spouse()?;
        let identity = self.local_player_identity();
        let player_name = identity
            .as_ref()
            .map(|id| id.name.clone())
            .unwrap_or_default();
        let is_female = identity.as_ref().is_some_and(|id| id.sex == 2);
        let (male_name, female_name) = if is_female {
            (spouse.name.clone(), player_name)
        } else {
            (player_name, spouse.name.clone())
        };

        let dong_tam = self.quest_subsystems.quest.task_value(2015);
        let max_dong_tam = self.quest_subsystems.quest.task_value(2023);
        let dong_tam_text = format!("{dong_tam}/{max_dong_tam}");

        let packed_date = self.quest_subsystems.quest.task_value(2016);
        let date_text = if packed_date > 0 {
            let year = packed_date / 600;
            let rem = packed_date % 600;
            let month = rem / 40;
            let day = rem % 40;
            format!("{day:02}/{month:02}/{year}")
        } else {
            String::new()
        };

        let portrait_raw = self.quest_subsystems.quest.task_value(2017);
        let portrait_index = (1..=4)
            .contains(&portrait_raw)
            .then_some(portrait_raw as u8);

        let mut skill_levels = [0u16; 5];
        for (i, skill_id) in (865u16..=869).enumerate() {
            skill_levels[i] = self
                .sim
                .world
                .local_skills
                .base_level(skill_id)
                .unwrap_or(0);
        }

        Some(MarriageInfoView {
            spouse_name: spouse.name.clone(),
            spouse_online: spouse.online,
            spouse_friendliness: spouse.friendliness,
            male_name,
            female_name,
            dong_tam_text,
            date_text,
            portrait_index,
            skill_levels,
        })
    }
}
