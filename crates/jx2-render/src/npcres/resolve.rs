use crate::material::MaterialFile;

use super::*;

enum SlotRow {
    Row(u16),
    Suppressed,
    Unset,
}

/// `show_coat` with `coat > 0` replaces the base row, `coat < 0` hides the slot (`KNpcRes::SetCoatPart` `0x005f16ef..0x005f1732`).
fn select_slot_row(base: i16, coat: i16, show_coat: bool) -> SlotRow {
    match (show_coat, coat, base) {
        (true, c, _) if c < 0 => SlotRow::Suppressed,
        (true, c, _) if c > 0 => SlotRow::Row(c as u16),
        (_, _, b) if b >= 0 => SlotRow::Row(b as u16),
        _ => SlotRow::Unset,
    }
}

impl NpcResRegistry {
    /// Returns the 0-based `普通npc资源.txt` data row index for `display_type` (first-row-wins).
    /// See `docs/evidence/combat-skill-and-npc-action-sfx.md` (§3).
    #[must_use]
    pub fn normal_npc_row(&self, display_type: &str) -> Option<usize> {
        self.normal_npc_rows.get(display_type).copied()
    }

    /// Looks up a `DecorateModelInfo.ini` entry by section name.
    #[must_use]
    pub fn decorate_model(&self, key: &str) -> Option<&DecorateModelEntry> {
        self.decorate_models.get(key)
    }

    /// Looks up a `DecorateEffectInfo.ini` entry by section name.
    #[must_use]
    pub fn decorate_effect(&self, key: &str) -> Option<&DecorateEffectEntry> {
        self.decorate_effects.get(key)
    }

    #[must_use]
    pub fn weapon_effect_active(
        &self,
        weapon_detail_type: i32,
    ) -> Option<&WeaponEffectActiveEntry> {
        self.weapon_effect_active.get(&weapon_detail_type)
    }

    /// Resolves the non-empty active weapon effect animation/path for `(weapon_detail_type, is_riding)` (`0x49ab70`).
    #[must_use]
    pub fn weapon_effect_active_ani(
        &self,
        weapon_detail_type: i32,
        is_riding: bool,
    ) -> Option<&str> {
        let entry = self.weapon_effect_active.get(&weapon_detail_type)?;
        let raw = if is_riding {
            &entry.active_ani_on_horse
        } else {
            &entry.active_ani_not_on_horse
        };
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed)
        }
    }

    #[must_use]
    pub fn blood_pop_config(&self, section: &str) -> Option<BloodPopConfig> {
        self.blood_pop_configs.get(section).copied()
    }

    #[must_use]
    pub fn blood_pop_config_for_feedback_kind(&self, kind: u8) -> Option<BloodPopConfig> {
        let section = match kind {
            0 => "DAMAGE_PVN",
            1 => "RESTORE_LIFE",
            2 => "DAMAGE_NVP",
            3 => "DAMAGE_PVN_S",
            4 => "RESTORE_MANA",
            5 => "EXP_ADD",
            6 => "DODGE_PVN",
            7 => "DODGE_NVP",
            8 => "RESIST_PVN",
            9 => "RESIST_NVP",
            _ => "SKILL_WORD",
        };
        self.blood_pop_config(section)
    }

    #[must_use]
    pub fn canonical_action_name<'a>(&'a self, action: &'a str) -> &'a str {
        self.action_id_table
            .get(action)
            .map(String::as_str)
            .unwrap_or(action)
    }

    #[must_use]
    pub fn transform_action_for(&self, player_action: &str) -> Option<&str> {
        self.transform_actions
            .get(player_action)
            .map(String::as_str)
    }

    #[must_use]
    pub fn common_anim_id(&self, action: &str) -> Option<usize> {
        self.common_anim_ids.get(action).copied()
    }

    /// Exact lookup by `level` (returns `None` if absent; no silent clamping).
    #[must_use]
    pub fn resolve_stall_model(
        &self,
        level: u8,
        body: CharacterBodyType,
    ) -> Option<&StallModelEntry> {
        let idx = match body {
            CharacterBodyType::StandardMale => 0,
            CharacterBodyType::MuscularMale => 1,
            CharacterBodyType::SexyFemale => 2,
            CharacterBodyType::PetiteFemale => 3,
        };
        self.stall_models.get(&level).map(|row| &row[idx])
    }

    #[must_use]
    pub fn npc_wuxing_for(&self, template_name: &str) -> Option<NpcWuxingEntry> {
        self.npc_wuxing.get(template_name).copied()
    }

    /// Resolves the `ShadowConfig` for a 1-based `shadow_size` (`1..=5`), falling back to legacy defaults.
    #[must_use]
    pub fn shadow_config_for(&self, shadow_size: u32) -> Option<ShadowConfig> {
        self.shadows
            .get(&shadow_size)
            .cloned()
            .or_else(|| ShadowConfig::default_for_size(shadow_size))
    }

    /// Resolves the configured `shadow_size` (`1..=5`) for `display_type` from `人物类型.txt`.
    #[must_use]
    pub fn entity_shadow_size(&self, display_type: &str) -> Option<u32> {
        self.character_types
            .get(display_type)
            .map(|e| e.shadow_size)
            .filter(|&sz| (1..=5).contains(&sz))
    }

    /// Resolves resources for a normal NPC or monster.
    pub fn resolve_normal_npc(
        &self,
        npc_display_type: &str,
        action: LogicalAction,
    ) -> Result<NormalNpcResolvedRes, RenderError> {
        let char_entry = self.character_types.get(npc_display_type).ok_or_else(|| {
            RenderError::NpcResError(format!(
                "Character display type '{}' not found in 人物类型.txt",
                npc_display_type
            ))
        })?;

        let npc_entry = self.normal_npcs.get(npc_display_type).ok_or_else(|| {
            RenderError::NpcResError(format!(
                "NPC display type '{}' not found in 普通npc资源.txt",
                npc_display_type
            ))
        })?;

        let base_dir = char_entry.base_dir.trim_end_matches(['\\', '/']);
        let mesh_path = format!(r"{}\{}", base_dir, npc_entry.mesh.trim_start_matches('\\'));
        let mtl_path = format!(r"{}\{}", base_dir, npc_entry.mtl.trim_start_matches('\\'));
        let ani_path = format!(r"{}\{}", base_dir, npc_entry.ani.trim_start_matches('\\'));

        let action_name = action.as_str();
        let mut clip_name = self
            .basic_actions
            .get(action_name)
            .map(String::as_str)
            .or_else(|| self.transform_action_for(action_name))
            .unwrap_or("站立01")
            .to_string();

        let speed_percent = self
            .normal_npc_speeds
            .get(&(npc_display_type.to_string(), action_name.to_string()))
            .copied()
            .unwrap_or(100);

        let mount = npc_entry
            .mount
            .as_deref()
            .and_then(|m| self.normal_npc_mounts.get(m))
            .map(|entry| {
                let clip = self
                    .mounted_basic_actions
                    .get(action_name)
                    .or_else(|| self.mounted_basic_actions.get("普通站立"))
                    .cloned()
                    .unwrap_or_else(|| "骑马空手站立".to_string());
                let mount_ani_path = format!(
                    r"{}\{}.Ani",
                    entry.ani_dir.trim_end_matches(['\\', '/']),
                    clip
                );
                clip_name = clip.clone();
                NormalNpcMountRef {
                    mesh_path: entry.mesh_path.clone(),
                    mtl_path: entry.mtl_path.clone(),
                    ani_dir: entry.ani_dir.clone(),
                    ani_path: mount_ani_path,
                    clip_name: clip,
                }
            });

        let mut weapons = Vec::new();
        for (slot, weapon_name, is_first) in [
            (&npc_entry.slot1, &npc_entry.weapon1, true),
            (&npc_entry.slot2, &npc_entry.weapon2, false),
        ] {
            if slot.is_empty() || weapon_name.is_empty() {
                continue;
            }
            let Some(weap) = self.weapons.get(weapon_name) else {
                continue;
            };
            let (mesh, mtl, ani) = if is_first {
                (&weap.left_mesh, &weap.left_mtl, &weap.left_ani)
            } else {
                (&weap.right_mesh, &weap.right_mtl, &weap.right_ani)
            };
            if let (Some(mesh_path), Some(mtl_path)) = (mesh, mtl) {
                weapons.push(NormalNpcWeaponRef {
                    socket_name: slot.clone(),
                    mesh_path: mesh_path.clone(),
                    mtl_path: mtl_path.clone(),
                    ani_path: ani.clone(),
                });
            }
        }

        Ok(NormalNpcResolvedRes {
            mesh_path,
            mtl_path,
            ani_path,
            clip_name,
            scale: char_entry.scale,
            height: char_entry.height,
            speed_percent,
            weapons,
            mount,
        })
    }

    /// Resolves a player equipment part by 0-based `NpcRes` data row index (`KTabFile` row `row_id + 2`).
    ///
    /// See `docs/evidence/role-select-wire-and-3d-preview.md` (Addendum §3).
    pub fn resolve_player_part_by_row(
        &self,
        body_type: u8,
        part_kind: PlayerPartKind,
        row_id: u16,
    ) -> Option<PartMeshRef> {
        if row_id == 0xFFFF {
            return None;
        }

        let (prefix, display_type) = match body_type {
            0 => ("标准男", "标准男主角"),
            1 => ("魁梧男", "魁梧男主角"),
            2 => ("性感女", "性感女主角"),
            3 => ("娇小女", "娇小女主角"),
            _ => return None,
        };

        let table_name = format!("{prefix}{}", part_kind.table_suffix());
        let (mesh, mtl) = self
            .equipment_part_rows
            .get(&table_name)?
            .get(row_id as usize)?;
        if mesh.is_empty() {
            return None;
        }

        let base_dir = self
            .character_types
            .get(display_type)
            .map(|e| e.base_dir.trim_end_matches(['\\', '/']))
            .filter(|s| !s.is_empty())
            .unwrap_or(r"\image\player");

        Some(PartMeshRef {
            mesh_path: format!(r"{}\{}", base_dir, mesh.trim_start_matches('\\')),
            mtl_path: format!(r"{}\{}", base_dir, mtl.trim_start_matches('\\')),
        })
    }

    /// `KNpcRes::SetWeapon` (`0x005f0970`): mode 0 = `S_HR` only, 1 = `S_HL` only, 2 = both; row `<= 0` is unarmed.
    pub fn resolve_weapon_by_row(&self, row_id: i16, hand_mode: u8) -> PlayerWeaponRes {
        let Some(entry) = usize::try_from(row_id)
            .ok()
            .filter(|r| *r > 0)
            .and_then(|r| self.weapon_rows.get(r))
        else {
            return PlayerWeaponRes::default();
        };
        let part = |m: &Option<String>, t: &Option<String>| {
            m.clone()
                .zip(t.clone())
                .map(|(mesh_path, mtl_path)| PartMeshRef {
                    mesh_path,
                    mtl_path,
                })
        };
        let (left, right) = match hand_mode {
            0 => (false, true),
            1 => (true, false),
            2 => (true, true),
            _ => (false, false),
        };
        PlayerWeaponRes {
            weapon_name: (!entry.weapon_name.is_empty()).then(|| entry.weapon_name.clone()),
            left: if left {
                part(&entry.left_mesh, &entry.left_mtl)
            } else {
                None
            },
            right: if right {
                part(&entry.right_mesh, &entry.right_mtl)
            } else {
                None
            },
        }
    }

    /// `KNpcRes::SetHorse` (`0x005f2f90..0x005f3130`): row `<= 0` is unmounted; rows index the body type's mount table.
    pub fn resolve_mount_by_row(
        &self,
        body_type: CharacterBodyType,
        row_id: i16,
    ) -> Option<PartMeshRef> {
        let entry = self.character_types.get(body_type.as_str())?;
        let (mesh, mtl) = self
            .equipment_part_rows
            .get(&entry.mount_table)?
            .get(usize::try_from(row_id).ok().filter(|r| *r > 0)?)?;
        let base_dir = entry.base_dir.trim_end_matches(['\\', '/']);
        (!mesh.is_empty()).then(|| PartMeshRef {
            mesh_path: format!(r"{}\{}", base_dir, mesh.trim_start_matches('\\')),
            mtl_path: format!(r"{}\{}", base_dir, mtl.trim_start_matches('\\')),
        })
    }

    /// Resolves Paperdoll parts and animations for a player character.
    pub fn resolve_player_paperdoll(
        &self,
        body_type: CharacterBodyType,
        equipment: &PlayerEquipmentQuery,
        action: LogicalAction,
    ) -> Result<PlayerPaperdollResolvedRes, RenderError> {
        let char_entry = self
            .character_types
            .get(body_type.as_str())
            .ok_or_else(|| {
                RenderError::NpcResError(format!(
                    "Player body type '{}' not found in 人物类型.txt",
                    body_type.as_str()
                ))
            })?;

        let base_dir = char_entry.base_dir.trim_end_matches(['\\', '/']);

        // 1. Head
        let head = equipment.head.and_then(|eq| {
            if eq.is_empty() {
                return None;
            }
            self.equipment_parts
                .get(&(char_entry.head_table.clone(), eq.to_string()))
                .map(|(mesh, mtl)| PartMeshRef {
                    mesh_path: format!(r"{}\{}", base_dir, mesh),
                    mtl_path: format!(r"{}\{}", base_dir, mtl),
                })
        });

        // 2. Body
        let body = equipment.body.and_then(|eq| {
            if eq.is_empty() {
                return None;
            }
            self.equipment_parts
                .get(&(char_entry.body_table.clone(), eq.to_string()))
                .map(|(mesh, mtl)| PartMeshRef {
                    mesh_path: format!(r"{}\{}", base_dir, mesh),
                    mtl_path: format!(r"{}\{}", base_dir, mtl),
                })
        });

        // 3. Leg
        let leg = equipment.leg.and_then(|eq| {
            if eq.is_empty() {
                return None;
            }
            self.equipment_parts
                .get(&(char_entry.leg_table.clone(), eq.to_string()))
                .map(|(mesh, mtl)| PartMeshRef {
                    mesh_path: format!(r"{}\{}", base_dir, mesh),
                    mtl_path: format!(r"{}\{}", base_dir, mtl),
                })
        });

        // 4. Mount
        let mount = equipment.mount.and_then(|eq| {
            if eq.is_empty() || eq == "马00" {
                return None;
            }
            self.equipment_parts
                .get(&(char_entry.mount_table.clone(), eq.to_string()))
                .map(|(mesh, mtl)| PartMeshRef {
                    mesh_path: format!(r"{}\{}", base_dir, mesh),
                    mtl_path: format!(r"{}\{}", base_dir, mtl),
                })
        });

        let is_mounted = mount.is_some();

        // 5. Weapon
        let weapon_name = equipment.weapon.unwrap_or("空手");
        let weapon_name = if weapon_name.is_empty() {
            "空手"
        } else {
            weapon_name
        };

        let weapon_entry = self.weapons.get(weapon_name);

        let left_weapon = weapon_entry.and_then(|w| match (&w.left_mesh, &w.left_mtl) {
            (Some(mesh), Some(mtl)) => Some(PartMeshRef {
                mesh_path: mesh.clone(),
                mtl_path: mtl.clone(),
            }),
            _ => None,
        });

        let right_weapon = weapon_entry.and_then(|w| match (&w.right_mesh, &w.right_mtl) {
            (Some(mesh), Some(mtl)) => Some(PartMeshRef {
                mesh_path: mesh.clone(),
                mtl_path: mtl.clone(),
            }),
            _ => None,
        });

        let (body_ani_path, mount_ani_path) =
            self.resolve_player_action_paths(char_entry, weapon_name, is_mounted, action);

        Ok(PlayerPaperdollResolvedRes {
            head,
            body,
            leg,
            mount,
            left_weapon,
            right_weapon,
            body_ani_path,
            mount_ani_path,
            speed_percent: 100,
        })
    }

    fn resolve_player_action_paths(
        &self,
        char_entry: &CharacterTypeEntry,
        weapon_name: &str,
        is_mounted: bool,
        action: LogicalAction,
    ) -> (String, Option<String>) {
        let base_dir = char_entry.base_dir.trim_end_matches(['\\', '/']);
        // 6. Action animation name
        let action_col = action.as_str();
        let explicit_action = if is_mounted {
            self.mounted_actions
                .get(&(weapon_name.to_string(), action_col.to_string()))
                .or_else(|| {
                    self.mounted_actions
                        .get(&("空手".to_string(), action_col.to_string()))
                })
                .cloned()
        } else {
            self.unmounted_actions
                .get(&(weapon_name.to_string(), action_col.to_string()))
                .or_else(|| {
                    self.unmounted_actions
                        .get(&("空手".to_string(), action_col.to_string()))
                })
                .cloned()
        };

        let action_name = if let Some(act) = explicit_action {
            act
        } else {
            // Unmounted action table has no attack columns (Attack1, Attack2, CritAttack).
            // Derive the standard attack animation based on weapon class and stance associations.
            let is_attack = matches!(
                action,
                LogicalAction::Attack1 | LogicalAction::Attack2 | LogicalAction::CritAttack
            );
            if is_attack {
                let stand_act = self
                    .unmounted_actions
                    .get(&(weapon_name.to_string(), "战斗站立".to_string()))
                    .or_else(|| {
                        self.unmounted_actions
                            .get(&(weapon_name.to_string(), "普通站立".to_string()))
                    });

                let is_pen = weapon_name.contains("笔");
                let is_single_handed = stand_act.is_some_and(|s| s.contains("单手类"))
                    || weapon_name.contains("单")
                    || weapon_name.contains("刀")
                    || weapon_name.contains("剑")
                    || is_pen;
                let is_two_handed =
                    stand_act.is_some_and(|s| s.contains("双手类")) || weapon_name.contains("棍");
                let is_spear =
                    stand_act.is_some_and(|s| s.contains("枪")) || weapon_name.contains("枪");
                let is_bow =
                    stand_act.is_some_and(|s| s.contains("弓")) || weapon_name.contains("弓");
                let is_dual_blades =
                    stand_act.is_some_and(|s| s.contains("双刀")) || weapon_name.contains("双刀");
                let is_claw =
                    stand_act.is_some_and(|s| s.contains("爪")) || weapon_name.contains("爪");
                let is_hidden_weapon =
                    stand_act.is_some_and(|s| s.contains("暗器")) || weapon_name.contains("暗器");

                if is_mounted {
                    match action {
                        LogicalAction::Attack1 => {
                            if is_spear {
                                "骑马枪攻击00"
                            } else if is_bow {
                                "骑马弓攻击00"
                            } else {
                                "骑马单手类站立"
                            }
                        }
                        LogicalAction::Attack2 => {
                            if is_spear {
                                "骑马枪攻击01"
                            } else if is_bow {
                                "骑马弓攻击01"
                            } else {
                                "骑马单手类站立"
                            }
                        }
                        LogicalAction::CritAttack => {
                            if is_spear {
                                "骑马枪暴击"
                            } else if is_bow {
                                "骑马弓暴击"
                            } else {
                                "骑马单手类站立"
                            }
                        }
                        _ => "骑马单手类站立",
                    }
                    .to_string()
                } else {
                    match action {
                        LogicalAction::Attack1 => {
                            if is_pen {
                                "单手类笔攻击00"
                            } else if is_single_handed {
                                "单手类剑攻击00"
                            } else if is_two_handed {
                                "双手类棍攻击00"
                            } else if is_spear {
                                "枪攻击00"
                            } else if is_bow {
                                "弓攻击00"
                            } else if is_dual_blades {
                                "双刀攻击00"
                            } else if is_claw {
                                "爪攻击00"
                            } else if is_hidden_weapon {
                                "暗器攻击"
                            } else {
                                "空手攻击00"
                            }
                        }
                        LogicalAction::Attack2 => {
                            if is_pen {
                                "单手类笔攻击01"
                            } else if is_single_handed {
                                "单手类剑攻击01"
                            } else if is_two_handed {
                                "双手类棍攻击01"
                            } else if is_spear {
                                "枪攻击01"
                            } else if is_bow {
                                "弓攻击01"
                            } else if is_dual_blades {
                                "双刀攻击01"
                            } else if is_claw {
                                "爪攻击01"
                            } else if is_hidden_weapon {
                                "暗器攻击"
                            } else {
                                "空手攻击01"
                            }
                        }
                        LogicalAction::CritAttack => {
                            if is_pen {
                                "单手类笔暴击"
                            } else if is_single_handed {
                                "单手类剑暴击"
                            } else if is_two_handed {
                                "双手类棍暴击"
                            } else if is_spear {
                                "枪暴击"
                            } else if is_bow {
                                "弓暴击"
                            } else if is_dual_blades {
                                "双刀暴击"
                            } else if is_claw {
                                "爪暴击"
                            } else if is_hidden_weapon {
                                "暗器暴击"
                            } else {
                                "空手暴击"
                            }
                        }
                        _ => "空手普通站立",
                    }
                    .to_string()
                }
            } else if is_mounted {
                "骑马空手站立".to_string()
            } else {
                "空手普通站立".to_string()
            }
        };

        let body_ani_path = format!(
            r"{}{}\{}.ani",
            base_dir, char_entry.body_action_dir, action_name
        );

        let mount_ani_path = if is_mounted {
            Some(format!(
                r"{}{}\{}.ani",
                base_dir, char_entry.mount_action_dir, action_name
            ))
        } else {
            None
        };

        (body_ani_path, mount_ani_path)
    }

    /// Resolves a player paperdoll from wire row ids; an unresolved slot falls back to the default part, a suppressed slot stays empty.
    pub fn resolve_player_paperdoll_by_ids(
        &self,
        vfs: &VirtualFileSystem,
        body_type: CharacterBodyType,
        equipment: &PlayerEquipmentIds,
        action: LogicalAction,
    ) -> Result<PlayerPaperdollResolvedRes, RenderError> {
        self.resolve_player_paperdoll_with_clip_override(vfs, body_type, equipment, action, None)
    }

    /// Resolves a player paperdoll from wire row ids with an optional skill `.ani` clip override (`0x005f4290`, `0x004fb645`).
    pub fn resolve_player_paperdoll_with_clip_override(
        &self,
        vfs: &VirtualFileSystem,
        body_type: CharacterBodyType,
        equipment: &PlayerEquipmentIds,
        action: LogicalAction,
        clip_override: Option<&str>,
    ) -> Result<PlayerPaperdollResolvedRes, RenderError> {
        let mounted = equipment.horse > 0;
        let defaults =
            self.resolve_default_player_paperdoll(vfs, body_type, mounted, None, action)?;
        let char_entry = self
            .character_types
            .get(body_type.as_str())
            .ok_or_else(|| {
                RenderError::NpcResError(format!(
                    "CharacterBodyType not found: {}",
                    body_type.as_str()
                ))
            })?;
        let index = body_type as u8;
        let slot = |kind: PlayerPartKind, base: i16, coat: i16, fallback: &Option<PartMeshRef>| {
            match select_slot_row(base, coat, equipment.show_coat) {
                SlotRow::Suppressed => None,
                SlotRow::Row(row) => self
                    .resolve_player_part_by_row(index, kind, row)
                    .or_else(|| fallback.clone()),
                SlotRow::Unset => fallback.clone(),
            }
        };
        let head = slot(
            PlayerPartKind::Head,
            equipment.head,
            equipment.coat_head,
            &defaults.head,
        );
        let body = slot(
            PlayerPartKind::Body,
            equipment.body,
            equipment.coat_body,
            &defaults.body,
        );
        let leg = slot(
            PlayerPartKind::Leg,
            equipment.leg,
            equipment.coat_leg,
            &defaults.leg,
        );
        let mount = if mounted {
            self.resolve_mount_by_row(body_type, equipment.horse)
                .or(defaults.mount)
        } else {
            None
        };
        let weapon = self.resolve_weapon_by_row(equipment.weapon, equipment.weapon_hand_mode);
        let weapon_name = weapon.weapon_name.as_deref().unwrap_or("空手");
        let (body_ani_path, mount_ani_path) = self.resolve_player_action_paths_with_clip_override(
            vfs,
            char_entry,
            weapon_name,
            mount.is_some(),
            action,
            clip_override,
        );

        Ok(PlayerPaperdollResolvedRes {
            head,
            body,
            leg,
            mount,
            left_weapon: weapon.left,
            right_weapon: weapon.right,
            body_ani_path,
            mount_ani_path,
            speed_percent: 100,
        })
    }

    /// Resolves player body/mount `.ani` paths with an optional skill clip override without VFS `.mtl` reads.
    pub fn resolve_player_action_with_clip_override(
        &self,
        vfs: &VirtualFileSystem,
        body_type: CharacterBodyType,
        weapon_row: i16,
        is_mounted: bool,
        action: LogicalAction,
        clip_override: Option<&str>,
    ) -> Result<PlayerActionResolvedRes, RenderError> {
        let char_entry = self
            .character_types
            .get(body_type.as_str())
            .ok_or_else(|| {
                RenderError::NpcResError(format!(
                    "CharacterBodyType not found: {}",
                    body_type.as_str()
                ))
            })?;
        let weapon_name = self.weapon_name_by_row(weapon_row);
        let (body_ani_path, mount_ani_path) = self.resolve_player_action_paths_with_clip_override(
            vfs,
            char_entry,
            weapon_name,
            is_mounted,
            action,
            clip_override,
        );
        Ok(PlayerActionResolvedRes {
            body_ani_path,
            mount_ani_path,
            speed_percent: 100,
        })
    }

    fn weapon_name_by_row(&self, row_id: i16) -> &str {
        usize::try_from(row_id)
            .ok()
            .filter(|r| *r > 0)
            .and_then(|r| self.weapon_rows.get(r))
            .map(|entry| entry.weapon_name.as_str())
            .filter(|name| !name.is_empty())
            .unwrap_or("空手")
    }

    fn resolve_player_action_paths_with_clip_override(
        &self,
        vfs: &VirtualFileSystem,
        char_entry: &CharacterTypeEntry,
        weapon_name: &str,
        is_mounted: bool,
        action: LogicalAction,
        clip_override: Option<&str>,
    ) -> (String, Option<String>) {
        let (default_body_ani, default_mount_ani) =
            self.resolve_player_action_paths(char_entry, weapon_name, is_mounted, action);

        if let Some(raw_clip) = clip_override.map(str::trim).filter(|s| !s.is_empty()) {
            let clip = self.canonical_action_name(raw_clip);
            let base_dir = char_entry.base_dir.trim_end_matches(['\\', '/']);
            let candidate_body =
                format!(r"{}{}\{}.ani", base_dir, char_entry.body_action_dir, clip);
            let body_ani = if vfs_gbk_exists(vfs, &candidate_body) {
                candidate_body
            } else {
                let mut fallbacks = vec![default_body_ani.clone()];
                if is_mounted {
                    fallbacks.push(format!(
                        r"{}{}\骑马空手攻击00.ani",
                        base_dir, char_entry.body_action_dir
                    ));
                    fallbacks.push(format!(
                        r"{}{}\骑马空手站立.ani",
                        base_dir, char_entry.body_action_dir
                    ));
                } else {
                    fallbacks.push(format!(
                        r"{}{}\空手攻击00.ani",
                        base_dir, char_entry.body_action_dir
                    ));
                    fallbacks.push(format!(
                        r"{}{}\空手普通站立.ani",
                        base_dir, char_entry.body_action_dir
                    ));
                    fallbacks.push(format!(
                        r"{}{}\普通站立.ani",
                        base_dir, char_entry.body_action_dir
                    ));
                }
                fallbacks
                    .into_iter()
                    .find(|path| vfs_gbk_exists(vfs, path))
                    .unwrap_or(default_body_ani)
            };

            let mount_ani = default_mount_ani.map(|default_mount| {
                let candidate_mount =
                    format!(r"{}{}\{}.ani", base_dir, char_entry.mount_action_dir, clip);
                if vfs_gbk_exists(vfs, &candidate_mount) {
                    candidate_mount
                } else if vfs_gbk_exists(vfs, &default_mount) {
                    default_mount
                } else {
                    let stand = format!(
                        r"{}{}\骑马空手站立.ani",
                        base_dir, char_entry.mount_action_dir
                    );
                    if vfs_gbk_exists(vfs, &stand) {
                        stand
                    } else {
                        default_mount
                    }
                }
            });
            (body_ani, mount_ani)
        } else {
            (default_body_ani, default_mount_ani)
        }
    }

    /// Resolves a default playable Paperdoll loadout for any of the 4 `CharacterBodyType`s,
    /// automatically picking the first valid Head, Body, Leg, and optional Mount that exists in `vfs`.
    pub fn resolve_default_player_paperdoll(
        &self,
        vfs: &VirtualFileSystem,
        body_type: CharacterBodyType,
        mounted: bool,
        weapon: Option<&str>,
        action: LogicalAction,
    ) -> Result<PlayerPaperdollResolvedRes, RenderError> {
        let type_name = body_type.as_str();
        let char_entry = self.character_types.get(type_name).ok_or_else(|| {
            RenderError::NpcResError(format!("CharacterBodyType not found: {}", type_name))
        })?;
        let base_dir = char_entry.base_dir.trim_end_matches('\\');

        let find_part = |table_name: &str| -> Option<String> {
            let mut candidates: Vec<(&String, &String, &String)> = self
                .equipment_parts
                .iter()
                .filter_map(|((tbl, disp), (mesh, mtl))| {
                    if tbl == table_name && !mesh.is_empty() && disp != "马00" {
                        Some((disp, mesh, mtl))
                    } else {
                        None
                    }
                })
                .collect();

            // Prioritize candidates with "mod" in mesh filename, then sort by name
            candidates.sort_by(|a, b| {
                let a_is_mod = a.1.contains("mod");
                let b_is_mod = b.1.contains("mod");
                b_is_mod.cmp(&a_is_mod).then_with(|| a.0.cmp(b.0))
            });

            for (disp, mesh, mtl) in &candidates {
                let full_mesh = format!(r"{}\{}", base_dir, mesh);
                let full_mtl = format!(r"{}\{}", base_dir, mtl);
                if vfs.contains_hash(hash_gbk_path(&full_mesh))
                    && vfs.contains_hash(hash_gbk_path(&full_mtl))
                {
                    if let Ok(bytes) = read_vfs_gbk(vfs, &full_mtl) {
                        if MaterialFile::parse(&bytes).is_ok() {
                            return Some((*disp).clone());
                        }
                    }
                }
            }
            candidates.first().map(|(disp, _, _)| (*disp).clone())
        };

        let head_eq = find_part(&char_entry.head_table);
        let body_eq = find_part(&char_entry.body_table);
        let leg_eq = find_part(&char_entry.leg_table);
        let mount_eq = if mounted {
            find_part(&char_entry.mount_table)
        } else {
            None
        };

        let weapon_resolved = weapon.filter(|w| self.weapons.contains_key(*w));

        let query = PlayerEquipmentQuery {
            head: head_eq.as_deref(),
            body: body_eq.as_deref(),
            leg: leg_eq.as_deref(),
            mount: mount_eq.as_deref(),
            weapon: weapon_resolved,
        };

        self.resolve_player_paperdoll(body_type, &query, action)
    }

    /// Resolves `KNpcRes::GetHeight + GetHorseHeightOffset` (`0x005f3a90..0x005f3b63`).
    /// See `docs/evidence/overhead-nameplate-stature-height.md` (§2.2–2.3).
    #[must_use]
    pub fn resolve_stature_height(&self, display_type: &str, mounted: bool, horse_id: i32) -> i32 {
        let base = self
            .character_types
            .get(display_type)
            .map_or(0, |e| e.height.round() as i32)
            .max(0);
        if !mounted {
            return base;
        }
        base.saturating_add(35).saturating_add(
            self.special_mount_heights
                .get(&horse_id)
                .copied()
                .unwrap_or(0),
        )
    }
}
