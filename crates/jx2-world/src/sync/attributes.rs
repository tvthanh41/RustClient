use super::*;

impl WorldSyncHandler {
    pub(super) fn on_player_pk_sync(
        &mut self,
        world: &mut WorldState,
        p: &jx2_protocol::combat::S2cPlayerPkSync,
    ) {
        world.apply_player_pk_sync(p.sub_cmd, &p.payload);
    }

    /// S2C 0x88: VA 0x004ed4a0 forwards ordered keys and signed value to VA 0x005b5290.
    pub(super) fn on_custom_camp_pair_sync(
        &mut self,
        world: &mut WorldState,
        p: &S2cCustomCampPairSync,
    ) {
        world.update_custom_camp_entry(p.key1, p.key2, p.value);
    }

    /// S2C 0x89: VA 0x004ed547 stores packet +0x5 in resolved NPC +0xb0.
    pub(super) fn on_npc_custom_camp_sync(
        &mut self,
        world: &mut WorldState,
        p: &S2cNpcCustomCampSync,
    ) {
        let _ = world.set_custom_camp_by_dw_id(p.id, p.custom_camp);
    }

    pub(super) fn on_player_attr_sync(&mut self, world: &mut WorldState, p: &S2cPlayerAttrSync) {
        let Some(local_key) = world.local_player else {
            return;
        };
        if let Some((id, lvl)) = p.learned_skill_delta() {
            world.local_skills.apply_learned_level(id, lvl);
        }
        if let Some((is_add, genre, detail)) = p.title_delta() {
            if let Some(entity) = world.get_mut(local_key) {
                if is_add {
                    if !entity.owned_titles.contains(&(genre, detail)) {
                        entity.owned_titles.push((genre, detail));
                    }
                } else {
                    entity.owned_titles.retain(|&t| t != (genre, detail));
                }
            }
        }
        if let Some(momentum) = p.momentum_value() {
            world.set_local_momentum(momentum);
        }
    }

    pub(super) fn on_player_attr2_sync(&mut self, world: &mut WorldState, p: &S2cPlayerAttr2Sync) {
        let Some((npc_dw_id, genre, detail)) = p.active_title_sync() else {
            return;
        };
        let Some(key) = world.get_by_dw_id(npc_dw_id) else {
            return;
        };
        let Some(entity) = world.get_mut(key) else {
            return;
        };
        if entity.kind != NpcKind::Player {
            return;
        }
        if (genre, detail) == (0xff, 0xffff) {
            entity.custom_text_title_enabled = true;
            entity.active_title = Some((0xff, 0xffff));
        } else if (genre, detail) == (0, 0) {
            entity.custom_text_title_enabled = false;
            entity.active_title = None;
        } else {
            entity.custom_text_title_enabled = false;
            entity.active_title = Some((genre, detail));
        }
    }

    pub(super) fn on_npc_nickname_sync(&mut self, world: &mut WorldState, p: &S2cNpcNicknameSync) {
        let Some(key) = world.get_by_dw_id(p.npc_dw_id) else {
            return;
        };
        let Some(entity) = world.get_mut(key) else {
            return;
        };
        if entity.kind == NpcKind::Player {
            entity.stall_name.clone_from(&p.nickname);
        }
    }

    pub(super) fn on_player_reborn_sync(
        &mut self,
        world: &mut WorldState,
        p: &S2cPlayerRebornSync,
    ) {
        // `z_unpacked.exe 0x004ed440` copies only bytes `[1..=2]` (`reborn_hi`, `cultural_hi`);
        // `p.tail` (`[u8; 62]`) is never read by the original client.
        world.set_local_reborn_hi(p.reborn_hi, p.cultural_hi);
    }

    pub(super) fn on_player_charm_sync(&mut self, world: &mut WorldState, p: &S2cPlayerCharmSync) {
        let state = crate::world::CharmState {
            categories: p.categories(),
            total: p.total(),
            rank: p.rank(),
        };
        world.set_local_charm_state(state);
        let Some(local_key) = world.local_player else {
            return;
        };
        if let Some(entity) = world.get_mut(local_key) {
            entity.charm = state.total as i32;
        }
    }

    /// `0x41` `S2C_PlayerFactionSync` (`0x004eb3c0 -> 0x004abf00`).
    pub(super) fn on_player_faction_sync(
        &mut self,
        world: &mut WorldState,
        p: &S2cPlayerFactionSync,
    ) {
        world.set_local_faction(p.faction);
    }

    /// `0x70` `S2C_AttributeSetSync` (`0x004eab70 -> 0x00514520`).
    pub(super) fn on_attribute_set_sync(
        &mut self,
        world: &mut WorldState,
        p: &S2cAttributeSetSync,
    ) {
        let Some(key) = world.get_by_dw_id(p.npc_id) else {
            return;
        };
        world.set_entity_attr(key, p.attr_id, p.value);
        if let Some(entity) = world.get_mut(key) {
            match p.attr_id {
                0xa2 => {
                    entity.stat_sync.ankylose_speed_rate = 100i32.saturating_add(p.value).max(1);
                }
                0xa8 => {
                    entity.immobilize_root = (p.value & 2) != 0 || (p.value >> 6) == 2;
                }
                0x177 => {
                    entity.allow_high_speed = p.value != 0;
                }
                _ => {}
            }
        }
    }

    /// `0x8d` `S2C_AntiAddictionSync` (`0x004ed6d0 -> 0x005a6d50`).
    pub(super) fn on_anti_addiction_sync(
        &mut self,
        world: &mut WorldState,
        p: &S2cAntiAddictionSync,
    ) {
        let Some(local_key) = world.local_player else {
            return;
        };
        if let Some(entity) = world.get_mut(local_key) {
            entity.player_normal_sync_mirror.anti_addiction = AntiAddictionState {
                kind: p.kind as u8,
                value_lo: p.value_lo,
                value_hi: p.value_hi,
            };
        }
    }

    /// `0x92` `S2C_PlayerSaveBlobSync` (`0x004ed8e0 -> 0x0056fdc0`).
    pub(super) fn on_player_save_blob_sync(
        &mut self,
        world: &mut WorldState,
        p: &S2cPlayerSaveBlobSync,
    ) {
        world.set_collection_slot(p.category, p.active_slice().to_vec());
    }

    /// `0x39` `S2C_TeamSync` (VA `0x004eae30`, jump table `0x004eb098`): applies verified
    /// local slot-1 team roster transitions.
    pub(super) fn on_team_sync(&mut self, world: &mut WorldState, p: &S2cTeamSync) {
        world.apply_team_sync(p.sub_cmd, &p.payload);
    }

    /// `0x65` `S2C_NpcTongSync` (`VA 0x004eb930`): updates `KNpc+0x264` (`tong_name_id`),
    /// `tong_figure`, `tong_flag`, `tong_name`, and `tong_title` for an existing entity without spawning.
    pub(super) fn on_npc_tong_sync(&mut self, world: &mut WorldState, p: &S2cNpcTongSync) {
        let Some(key) = world.get_by_dw_id(p.npc_id) else {
            return;
        };
        let Some(entity) = world.get_mut(key) else {
            return;
        };
        entity.tong_name_id = Some(p.tong_name_id);
        entity.tong_figure = p.tong_figure;
        entity.tong_flag = p.tong_flag;
        entity.tong_name.clone_from(&p.tong_name);
        entity.tong_title.clone_from(&p.tong_title);
    }
}

pub(super) fn vital_sync_from_player_sync(p: &S2cPlayerNormalSync) -> LocalVitalSync {
    let mut vital = LocalVitalSync::default();
    apply_player_vital_sync(&mut vital, p);
    vital
}

pub(super) fn apply_player_vital_sync(vital: &mut LocalVitalSync, p: &S2cPlayerNormalSync) {
    vital.life = Some(p.life as i32);
    vital.max_life = Some(p.field_1f as i32);
    vital.mana = Some(p.mana as i32);
    vital.max_mana = Some(p.field_27 as i32);
    vital.stamina = Some(p.attr_11_raw as i16);
}

pub(super) fn initial_stats_from_player_sync(p: &S2cPlayerNormalSync) -> [i32; 5] {
    [
        i32::from(p.stat_15),
        i32::from(p.stat_17),
        i32::from(p.stat_19),
        i32::from(p.stat_1b),
        i32::from(p.stat_1d),
    ]
}
