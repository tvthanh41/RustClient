use super::*;

impl WorldSyncHandler {
    /// `0x34` `S2C_NpcTagValueSync` (`VA 0x004eab50 -> 0x005087b0`): dispatches all verified
    /// tags in `0x00..=0x8a` (`0x50a644` jump table).
    pub(super) fn on_npc_tag_value_sync(&mut self, world: &mut WorldState, p: &S2cNpcTagValueSync) {
        let Some(key) = world.get_by_dw_id(p.npc_id) else {
            return;
        };
        let is_local = world.local_player == Some(key);
        let Some(entity) = world.get_mut(key) else {
            return;
        };
        let mut life_changed = false;
        let mut clear_cd_mask: i16 = 0;
        let mut attr_writes: Vec<(u32, i32)> = Vec::new();
        let mut state_effect_ops: Vec<(u16, i32)> = Vec::new();
        for &(tag, value) in &p.pairs {
            if apply_equipment_tag(entity, tag, value) || apply_combat_tag(entity, tag, value) {
                continue;
            }
            match tag {
                0x10..=0x19 if is_local => {
                    life_changed |= apply_vital_tag(entity, tag, value);
                }
                0x1a if is_local => {
                    entity.stat_sync.unspent_stat_points = Some(i32::from(value as i16));
                }
                0x1c if is_local => {
                    entity.reputation =
                        ((entity.reputation as u32 & 0xffff_0000) | u32::from(value)) as i32;
                }
                0x1d if is_local => {
                    entity.reputation = ((u32::from(value) << 16)
                        | (entity.reputation as u32 & 0x0000_ffff))
                        as i32;
                }
                0x50 => entity.relation_byte_210 = Some(((value as i16) >> 8) as i8),
                0x51 => {
                    entity.kind = NpcKind::from_raw(i32::from(value as i16));
                    if matches!(
                        entity.kind,
                        NpcKind::Player | NpcKind::Monster | NpcKind::MonsterLow
                    ) {
                        entity.quest_marker = None;
                    }
                }
                0x52 => {
                    entity.relation_mode_211 = Some((value & 0x0f) as i8);
                    entity.relation_submode_212 = Some(((value >> 4) & 0x0f) as i8);
                }
                0x0a if is_local => {
                    let hi32 = i32::from(value as i16) as u32;
                    let exp = &mut entity.player_normal_sync_mirror.experience;
                    *exp = (u64::from(hi32) << 32) | (*exp & 0x0000_0000_ffff_ffff);
                }
                0x0e if is_local => {
                    let exp = &mut entity.player_normal_sync_mirror.experience;
                    *exp = (*exp & 0xffff_ffff_0000_ffff) | (u64::from(value) << 16);
                }
                0x0f if is_local => {
                    let exp = &mut entity.player_normal_sync_mirror.experience;
                    *exp = (*exp & 0xffff_ffff_ffff_0000) | u64::from(value);
                }
                0x1e => apply_player_state_flags(entity, value),
                0x63 if is_local => clear_cd_mask |= value as i16,
                0x21 => {
                    entity.current_camp = (value & 0xff) as u8;
                    entity.camp = ((value >> 8) & 0xff) as u8;
                    entity.current_camp = current_camp_from_camp(entity.camp);
                }
                0x22 => {
                    let signed = i32::from(value as i16);
                    entity.immobilize_root = (signed & 2) != 0 || (signed >> 6) == 2;
                    attr_writes.push((0xa8, signed));
                }
                0x23 => {
                    entity.attr_c1 = value;
                    attr_writes.push((0xc1, i32::from(value as i16)));
                }
                0x65 => {
                    entity.allow_high_speed = value != 0;
                    attr_writes.push((0x177, i32::from(value as i16)));
                }
                0x68 => {
                    set_flag(&mut entity.entity_flags, 0x4000_0000, (value & 1) != 0);
                }
                0x6c | 0x6d | 0x7c | 0x7d => {
                    state_effect_ops.push((tag, i32::from(value as i16)));
                }
                0x71 => entity.hidden_by_state_flag = (value as i16) > 0,
                // See `docs/evidence/server-driven-ui-and-s2c-multiplexers.md` §5.
                0x41 => entity.npc_35e0_params = (0, value & 0x07ff, value >> 11),
                0x46 if is_local => {
                    entity.player_data_1519c =
                        (u32::from(value) << 16) | (entity.player_data_1519c & 0x0000_ffff);
                }
                0x47 if is_local => {
                    entity.player_data_1519c =
                        (entity.player_data_1519c & 0xffff_0000) | u32::from(value);
                }
                // `KPlayer+0x65e4` Account Gold Coin (`0x00509c72` lo16 / `0x00509cd2` hi16).
                // See `docs/evidence/ibshop-end-to-end-parity.md` §2.3.
                0x59 if is_local => {
                    entity.ib_gold_coin = (entity.ib_gold_coin & 0xffff_0000) | u32::from(value);
                }
                0x5a if is_local => {
                    entity.ib_gold_coin =
                        (entity.ib_gold_coin & 0x0000_ffff) | (u32::from(value) << 16);
                }
                // `CollectionCoin` (`0x00509d35` lo16 / `0x00509daf` hi16).
                0x5b if is_local => {
                    entity.collection_coin =
                        (entity.collection_coin & 0xffff_0000) | u32::from(value);
                }
                0x5c if is_local => {
                    entity.collection_coin =
                        (entity.collection_coin & 0x0000_ffff) | (u32::from(value) << 16);
                }
                0x5f if is_local => {
                    entity.player_data_6668 =
                        (u32::from(value) << 16) | (entity.player_data_6668 & 0x0000_ffff);
                }
                0x60 if is_local => {
                    entity.player_data_6668 =
                        (entity.player_data_6668 & 0xffff_0000) | u32::from(value);
                }
                0x61 if is_local => entity.player_data_6674 = u32::from(value),
                0x69 if is_local => entity.player_field_200 = i32::from(value as i16),
                0x80 => entity.npc_flag_3a1c = value > 0,
                0x81 => entity.npc_field_3a20 = i32::from(value as i16),
                0x7e | 0x7f => {}
                _ => queue_attribute_tag(entity, tag, value, &mut attr_writes),
            }
        }
        if life_changed {
            if let (Some(life), Some(max_life)) =
                (entity.vital_sync.life, entity.vital_sync.max_life)
            {
                if max_life > 0 {
                    entity.life_percent = ((u64::from(life.max(0) as u32) * 100)
                        / u64::from(max_life as u32))
                    .min(100) as u8;
                }
            }
        }
        for (attr_id, attr_val) in attr_writes {
            world.set_entity_attr(key, attr_id, attr_val);
        }
        for (tag, effect_id) in state_effect_ops {
            match tag {
                0x6c => world.set_entity_state_effect_ac0(key, effect_id),
                0x6d => world.clear_entity_state_effect_ac0(key, effect_id),
                0x7c => world.set_entity_state_effect_ae0(key, effect_id),
                0x7d => world.clear_entity_state_effect_ae0(key, effect_id),
                _ => {}
            }
        }
        if clear_cd_mask != 0 {
            let ids: Vec<u16> = world
                .cooldowns
                .tracked_skill_ids()
                .filter(|&skill_id| {
                    world.skills.get(skill_id).is_some_and(|def| {
                        let style = def.style1;
                        ((clear_cd_mask & 0x01) != 0 && (0..=7).contains(&style))
                            || ((clear_cd_mask & 0x02) != 0 && (8..=13).contains(&style))
                            || ((clear_cd_mask & 0x04) != 0 && matches!(style, 16 | 17 | 19))
                            || ((clear_cd_mask & 0x08) != 0 && style == 18)
                    })
                })
                .collect();
            world.cooldowns.clear_skill_ids(ids);
        }
    }
}
/// Merges the signed high 16-bit word of a `S2C 0x34` tag pair into an `i32` bound.
fn merge_hi16(field: &mut Option<i32>, value: u16) {
    let cur = field.unwrap_or(0);
    *field = Some((i32::from(value as i16) << 16) | (cur & 0xffff));
}

/// Merges the unsigned low 16-bit word of a `S2C 0x34` tag pair into an `i32` bound.
fn merge_lo16(field: &mut Option<i32>, value: u16) {
    let cur = field.unwrap_or(0);
    *field = Some((cur & !0xffff) | i32::from(value));
}

fn apply_vital_tag(entity: &mut WorldEntity, tag: u16, value: u16) -> bool {
    match tag {
        0x10 => {
            merge_hi16(&mut entity.vital_sync.max_life, value);
        }
        0x11 => {
            merge_lo16(&mut entity.vital_sync.max_life, value);
        }
        0x12 => {
            merge_hi16(&mut entity.vital_sync.life, value);
        }
        0x13 => {
            merge_lo16(&mut entity.vital_sync.life, value);
        }
        0x14 => merge_hi16(&mut entity.vital_sync.max_mana, value),
        0x15 => merge_lo16(&mut entity.vital_sync.max_mana, value),
        0x16 => merge_hi16(&mut entity.vital_sync.mana, value),
        0x17 => merge_lo16(&mut entity.vital_sync.mana, value),
        0x18 => {
            entity.vital_sync.max_stamina = Some(value as i16);
        }
        0x19 => {
            entity.vital_sync.stamina = Some(value as i16);
        }
        _ => unreachable!(),
    }
    tag <= 0x13
}

fn apply_combat_tag(entity: &mut WorldEntity, tag: u16, value: u16) -> bool {
    match tag {
        0x24 => merge_hi16(&mut entity.effective_damage.outer_max, value),
        0x25 => merge_lo16(&mut entity.effective_damage.outer_max, value),
        0x26 => merge_hi16(&mut entity.effective_damage.outer_min, value),
        0x27 => merge_lo16(&mut entity.effective_damage.outer_min, value),
        0x28 => merge_hi16(&mut entity.effective_damage.inner_max, value),
        0x29 => merge_lo16(&mut entity.effective_damage.inner_max, value),
        0x2a => merge_hi16(&mut entity.effective_damage.inner_min, value),
        0x2b => merge_lo16(&mut entity.effective_damage.inner_min, value),
        0x2f..=0x33 => {
            entity.stat_sync.confirmed_base[usize::from(tag - 0x2f)] = i32::from(value as i16);
        }
        0x34..=0x38 => {
            entity.stat_sync.effective[usize::from(tag - 0x34)] = i32::from(value as i16);
        }
        0x48 => {
            entity.stat_sync.allowed_weapon_mask = u32::from(value);
        }
        0x4f => {
            entity.stat_sync.equip_level_reduction = value as i16;
        }
        0x1f => entity.stat_sync.combat_attrs.attack_speed = i32::from(value as i16),
        0x2c => {
            let (walk, run) = ((value & 0xff) as u8, (value >> 8) as u8);
            entity.stat_sync.combat_attrs.walk_speed_attr = Some(walk);
            entity.stat_sync.combat_attrs.run_speed_attr = Some(run);
            entity.walk_speed = u16::from(walk);
            entity.run_speed = u16::from(run);
        }
        0x3b => entity.stat_sync.combat_attrs.fixed_damage = i32::from(value as i16),
        0x3c => entity.stat_sync.combat_attrs.fatal_strike = i32::from((value as i16) >> 8),
        0x3d => {
            entity.stat_sync.combat_attrs.outer_def_pct = i32::from((value as i16) >> 8);
            entity.stat_sync.combat_attrs.inner_def_pct = i32::from(value & 0xff);
        }
        0x3e => entity.stat_sync.combat_attrs.outer_def_flat = i32::from(value as i16),
        0x3f => entity.stat_sync.combat_attrs.inner_def_flat = i32::from(value as i16),
        0x42 => entity.stat_sync.combat_attrs.cast_speed = i32::from(value as i16),
        0x72..=0x7b => {
            let idx = usize::from((tag - 0x72) / 2);
            if tag.is_multiple_of(2) {
                entity.stat_sync.combat_attrs.element_attack[idx] = i32::from(value as i16);
            } else {
                entity.stat_sync.combat_attrs.element_defend[idx] = i32::from(value as i16);
            }
        }
        0x82 => entity.stat_sync.combat_attrs.crit_rate = i32::from(value as i16),
        0x83 => entity.stat_sync.combat_attrs.crit_dmg_bonus = i32::from(value as i16),
        0x84 => entity.stat_sync.combat_attrs.crit_def = i32::from(value as i16),
        0x85 => entity.stat_sync.combat_attrs.crit_dmg_red = i32::from(value as i16),
        0x86 => entity.stat_sync.combat_attrs.dodge_bonus = i32::from(value as i16),
        0x87 => entity.stat_sync.combat_attrs.accuracy_bonus = i32::from(value as i16),
        0x89 => entity.stat_sync.combat_attrs.armor_pierce = i32::from(value as i16),
        0x8a => entity.stat_sync.combat_attrs.dmg_negation = i32::from(value as i16),
        _ => return false,
    }
    true
}

fn apply_equipment_tag(entity: &mut WorldEntity, tag: u16, value: u16) -> bool {
    match tag {
        0x00 => entity.equipment.ids.body = value as i16,
        0x01 => entity.equipment.ids.head = value as i16,
        0x02 => entity.equipment.ids.leg = value as i16,
        0x03 => {
            entity.equipment.ids.horse = (value as i16).max(0);
            entity.set_riding(entity.equipment.ids.horse > 0);
        }
        0x04 => {
            let raw = value as i16;
            let weapon = raw & 0x1ff;
            let ids = &mut entity.equipment.ids;
            (ids.weapon, ids.weapon_hand_mode) = if weapon == 0x1ff || weapon <= 0 {
                (0, 0)
            } else {
                (weapon, ((raw as u16 & 0xc000) >> 14) as u8)
            };
        }
        0x05 => entity.equipment.ids.coat_head = value as i16,
        0x06 => entity.equipment.ids.coat_body = value as i16,
        0x07 => entity.equipment.ids.coat_leg = value as i16,
        0x08 | 0x09 => {
            let ids = &mut entity.equipment.ids;
            let body = if value == 0 { 0 } else { (value as i16).max(0) };
            ids.coat_body = body;
            ids.coat_leg = if value == 0 { 0 } else { -1 };
            if tag == 0x08 {
                ids.coat_head = if value == 0 { 0 } else { -1 };
            }
        }
        // `0x00508b1b -> 0x004a9a60`: packed cloak/extra slot (`slot = (val>>12)&0xf`, clamped <2).
        0x0b => {
            let slot = usize::from((value >> 12) & 0xf);
            let clamped_slot = if slot >= 2 { 0 } else { slot };
            entity.equipment.extra_slots[clamped_slot] = value & 0x0fff;
        }
        // `0x00508b64 -> 0x004a9a60(1, slot, val)` (`[npc+0x2e4 + slot*2]`, slots 2..=3).
        // See `docs/evidence/server-driven-ui-and-s2c-multiplexers.md` §5 & Addendum (2026-12-17).
        0x0c => {
            let slot = usize::from((value >> 12) & 0xf);
            let clamped_slot = if slot >= 2 { 0 } else { slot };
            entity.equipment.extra_slots[2 + clamped_slot] = value & 0x0fff;
        }
        // `0x00508bae -> 0x004a9a60(2, slot, val)` (`[npc+0x2e8 + slot*2]`, slots 4..=5).
        0x0d => {
            let slot = usize::from((value >> 12) & 0xf);
            let clamped_slot = if slot >= 2 { 0 } else { slot };
            entity.equipment.extra_slots[4 + clamped_slot] = value & 0x0fff;
        }
        0x6e => entity.equipment.packed_23 = value,
        0x6f => entity.equipment.param_25 = value as i16,
        _ => return false,
    }
    true
}

fn queue_attribute_tag(
    entity: &mut WorldEntity,
    tag: u16,
    value: u16,
    attr_writes: &mut Vec<(u32, i32)>,
) {
    match tag {
        // See `docs/evidence/server-driven-ui-and-s2c-multiplexers.md` §5.
        0x1b => {
            attr_writes.push((0x04, i32::from((value as i16) >> 8)));
            attr_writes.push((0x03, i32::from(value & 0xff)));
        }
        0x2d => attr_writes.push((0x50, i32::from(value as i16))),
        0x2e => attr_writes.push((0xc3, i32::from(value as i16))),
        0x20 => attr_writes.push((0x67, i32::from(value as i16))),
        0x39 => attr_writes.push((0x2a, i32::from(value as i16))),
        0x3a => attr_writes.push((0x30, i32::from(value as i16))),
        0x40 => attr_writes.push((0x17, i32::from(value as i16))),
        0x43 => {
            let signed = i32::from(value as i16);
            entity.stat_sync.ankylose_speed_rate = 100i32.saturating_add(signed).max(1);
            attr_writes.push((0xa2, signed));
        }
        0x44 => attr_writes.push((0x3c, i32::from(value as i16))),
        0x45 => {
            attr_writes.push((0xe3, i32::from(value & 0xff)));
            attr_writes.push((0xe5, i32::from((value >> 8) & 0xff)));
        }
        0x49 => attr_writes.push((0x7c, i32::from(value as i16))),
        0x4a => attr_writes.push((0x35, i32::from(value as i16))),
        0x4b => attr_writes.push((0x34, i32::from(value as i16))),
        0x4c => attr_writes.push((0x36, i32::from(value as i16))),
        0x4d => attr_writes.push((0xb4, i32::from(value as i16))),
        0x4e => attr_writes.push((0xb3, i32::from(value as i16))),
        0x53 => attr_writes.push((0x96, i32::from(value as i16))),
        0x54 => attr_writes.push((0x105, i32::from(value as i16))),
        0x55 => attr_writes.push((0x106, i32::from(value as i16))),
        0x56 => attr_writes.push((0x10f, i32::from(value as i16))),
        0x57 => attr_writes.push((0xbe, i32::from(value as i16))),
        0x58 => attr_writes.push((0x97, i32::from(value as i16))),
        0x5d => attr_writes.push((0x142, i32::from(value as i16))),
        0x5e => attr_writes.push((0x144, i32::from(value as i16))),
        0x62 => attr_writes.push((0x16f, i32::from(value as i16))),
        0x64 => attr_writes.push((0x17c, i32::from(value as i16))),
        0x66 | 0x67 => {
            let unpacked = ((i32::from(value) & 0xf000) << 4) + (i32::from(value) & 0x0fff);
            let attr_id = if tag == 0x66 { 0x17d } else { 0x17e };
            attr_writes.push((attr_id, unpacked));
        }
        0x6a => attr_writes.push((0x93, i32::from(value as i16))),
        0x6b => attr_writes.push((0x98, i32::from(value as i16))),
        0x70 => attr_writes.push((0x18a, i32::from(value as i16))),
        0x88 => attr_writes.push((0x10e, i32::from(value as i16))),
        _ => {}
    }
}
