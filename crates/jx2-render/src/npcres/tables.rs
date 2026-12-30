use std::collections::HashSet;

use jx2_data::TabDocument;

use super::*;

impl NpcResRegistry {
    /// Loads and parses all required NPC resource tables from VFS.
    pub fn load_from_vfs(vfs: &VirtualFileSystem) -> Result<Self, RenderError> {
        let mut registry = Self::new_empty();

        // 1. 人物类型.txt
        let char_type_bytes = read_vfs_gbk(vfs, r"\settings\npcres\人物类型.txt")?;
        let char_type_text = decode_gbk_text(&char_type_bytes);
        let char_type_tab = TabDocument::parse(&char_type_text)
            .map_err(|e| RenderError::NpcResError(format!("人物类型.txt parse error: {e}")))?;
        registry.parse_character_types(&char_type_tab);

        // 2. 普通npc资源.txt
        let npc_res_bytes = read_vfs_gbk(vfs, r"\settings\npcres\普通npc资源.txt")?;
        let npc_res_text = decode_gbk_text(&npc_res_bytes);
        let npc_res_tab = TabDocument::parse(&npc_res_text)
            .map_err(|e| RenderError::NpcResError(format!("普通npc资源.txt parse error: {e}")))?;
        registry.parse_normal_npcs(&npc_res_tab);

        // 3. 普通npc资源信息.txt
        let npc_info_bytes = read_vfs_gbk(vfs, r"\settings\npcres\普通npc资源信息.txt")?;
        let npc_info_text = decode_gbk_text(&npc_info_bytes);
        let npc_info_tab = TabDocument::parse(&npc_info_text).map_err(|e| {
            RenderError::NpcResError(format!("普通npc资源信息.txt parse error: {e}"))
        })?;
        registry.parse_normal_npc_speeds(&npc_info_tab);

        // 4. 基本动作表.txt
        let basic_act_bytes = read_vfs_gbk(vfs, r"\settings\npcres\基本动作表.txt")?;
        let basic_act_text = decode_gbk_text(&basic_act_bytes);
        let basic_act_tab = TabDocument::parse(&basic_act_text)
            .map_err(|e| RenderError::NpcResError(format!("基本动作表.txt parse error: {e}")))?;
        registry.parse_basic_actions(&basic_act_tab);

        // Optional: 普通npc坐骑类型表.txt (absent in settings.pak-only fixtures)
        if let Ok(bytes) = read_vfs_gbk(vfs, r"\settings\npcres\普通npc坐骑类型表.txt") {
            if let Ok(tab) = TabDocument::parse(&decode_gbk_text(&bytes)) {
                registry.parse_normal_npc_mounts(&tab);
            }
        }

        // Optional: 特殊坐骑动作路径表.txt (missing file defaults to empty map).
        if let Ok(bytes) = read_vfs_gbk(vfs, r"\settings\npcres\特殊坐骑动作路径表.txt") {
            if let Ok(tab) = TabDocument::parse(&decode_gbk_text(&bytes)) {
                registry.parse_special_mount_heights(&tab);
            }
        }

        // 5. 武器图形类型表.txt
        let wea_bytes = read_vfs_gbk(vfs, r"\settings\npcres\武器图形类型表.txt")?;
        let wea_text = decode_gbk_text(&wea_bytes);
        let wea_tab = TabDocument::parse(&wea_text).map_err(|e| {
            RenderError::NpcResError(format!("武器图形类型表.txt parse error: {e}"))
        })?;
        registry.parse_weapons(&wea_tab);

        // 6. 无坐骑行为关联表.txt
        let unmounted_bytes = read_vfs_gbk(vfs, r"\settings\npcres\无坐骑行为关联表.txt")?;
        let unmounted_text = decode_gbk_text(&unmounted_bytes);
        let unmounted_tab = TabDocument::parse(&unmounted_text).map_err(|e| {
            RenderError::NpcResError(format!("无坐骑行为关联表.txt parse error: {e}"))
        })?;
        registry.parse_action_associations(&unmounted_tab, false);

        // 7. 有坐骑行为关联表.txt
        let mounted_bytes = read_vfs_gbk(vfs, r"\settings\npcres\有坐骑行为关联表.txt")?;
        let mounted_text = decode_gbk_text(&mounted_bytes);
        let mounted_tab = TabDocument::parse(&mounted_text).map_err(|e| {
            RenderError::NpcResError(format!("有坐骑行为关联表.txt parse error: {e}"))
        })?;
        registry.parse_action_associations(&mounted_tab, true);

        // 8. Equipment part tables referenced by player character types
        let mut part_table_names = Vec::new();
        for entry in registry.character_types.values() {
            if entry.is_player {
                for table_name in [
                    &entry.head_table,
                    &entry.body_table,
                    &entry.leg_table,
                    &entry.mount_table,
                ] {
                    if !table_name.is_empty() && !part_table_names.contains(table_name) {
                        part_table_names.push(table_name.clone());
                    }
                }
            }
        }

        for table_name in part_table_names {
            let path = format!(r"\settings\npcres\{}", table_name);
            if let Ok(bytes) = read_vfs_gbk(vfs, &path) {
                let text = decode_gbk_text(&bytes);
                if let Ok(tab) = TabDocument::parse(&text) {
                    registry.parse_part_table(&table_name, &tab);
                }
            }
        }

        // 9. Optional ground shadow configs (shadow_s/m/l/xl/long.ini), DecorateModelInfo.ini, and DecorateEffectInfo.ini
        for shadow_size in 1..=5u32 {
            if let Some(path) = shadow_ini_path_for_size(shadow_size) {
                let cfg = read_vfs_gbk(vfs, path)
                    .map(|bytes| ShadowConfig::parse_ini(&bytes, shadow_size))
                    .ok()
                    .or_else(|| ShadowConfig::default_for_size(shadow_size));
                if let Some(cfg) = cfg {
                    registry.shadows.insert(shadow_size, cfg);
                }
            }
        }
        if let Ok(bytes) = read_vfs_gbk(vfs, DECORATE_MODEL_INFO_INI_PATH) {
            registry.decorate_models = parse_decorate_model_info_ini(&bytes);
        }
        if let Ok(bytes) = read_vfs_gbk(vfs, DECORATE_EFFECT_INFO_INI_PATH) {
            registry.decorate_effects = parse_decorate_effect_info_ini(&bytes);
        }
        registry.color_adjustment = read_vfs_gbk(vfs, COLOR_ADJUSTMENT_INI_PATH)
            .map(|bytes| ColorAdjustmentTable::parse_ini(&bytes))
            .unwrap_or_default();

        if let Ok(bytes) = read_vfs_gbk(vfs, NPC_BLOOD_TABLE_PATH) {
            registry.blood_pop_configs = parse_blood_pop_configs(&bytes);
        }
        if let Ok(bytes) = read_vfs_gbk(vfs, NPC_ACTION_ID_TABLE_PATH) {
            if let Ok(tab) = TabDocument::parse(&decode_gbk_text(&bytes)) {
                registry.parse_action_id_table(&tab);
            }
        }
        if let Ok(bytes) = read_vfs_gbk(vfs, NPC_TRANSFORM_ACTION_TABLE_PATH) {
            if let Ok(tab) = TabDocument::parse(&decode_gbk_text(&bytes)) {
                registry.parse_transform_actions(&tab);
            }
        }
        if let Ok(bytes) = read_vfs_gbk(vfs, NPC_COMMON_ANIM_TABLE_PATH) {
            if let Ok(tab) = TabDocument::parse(&decode_gbk_text(&bytes)) {
                registry.parse_common_anim_ids(&tab);
            }
        }
        if let Ok(bytes) = read_vfs_gbk(vfs, NPC_STALL_MODEL_LEVEL_TABLE_PATH) {
            if let Ok(tab) = TabDocument::parse(&decode_gbk_text(&bytes)) {
                registry.parse_stall_models(&tab);
            }
        }
        if let Ok(bytes) = read_vfs_gbk(vfs, NPC_WUXING_TABLE_PATH) {
            registry.parse_npc_wuxing_bytes(&bytes);
        }
        if let Ok(bytes) = read_vfs_gbk(vfs, WEAPON_EFFECT_ACTIVE_INFO_PATH) {
            registry.weapon_effect_active = parse_weapon_effect_active_info(&bytes);
        }
        if let Ok(bytes) = read_vfs_gbk(vfs, PORTRAIT_INI_PATH) {
            registry.portrait_config = parse_portrait_ini(&bytes);
        }

        Ok(registry)
    }

    pub fn parse_action_id_table(&mut self, tab: &TabDocument) {
        for row in 0..tab.row_count() {
            let k = tab.get_str(row, 0).map(str::trim).unwrap_or("");
            let v = tab.get_str(row, 1).map(str::trim).unwrap_or("");
            if !k.is_empty() && !v.is_empty() {
                self.action_id_table
                    .entry(k.to_string())
                    .or_insert_with(|| v.to_string());
            }
        }
    }

    pub fn parse_transform_actions(&mut self, tab: &TabDocument) {
        for row in 0..tab.row_count() {
            let k = tab.get_str(row, 0).map(str::trim).unwrap_or("");
            let v = tab.get_str(row, 1).map(str::trim).unwrap_or("");
            if !k.is_empty() && !v.is_empty() {
                self.transform_actions
                    .entry(k.to_string())
                    .or_insert_with(|| v.to_string());
            }
        }
    }

    /// Parses `图形常用动画名称.txt` (`KNameList::Init` `0x0051f100`): 1-based data row index (`row + 1`), first-row-wins.
    pub fn parse_common_anim_ids(&mut self, tab: &TabDocument) {
        for row in 0..tab.row_count() {
            let k = tab.get_str(row, 0).map(str::trim).unwrap_or("");
            if !k.is_empty() {
                self.common_anim_ids.entry(k.to_string()).or_insert(row + 1);
            }
        }
    }

    pub fn parse_stall_models(&mut self, tab: &TabDocument) {
        for row in 0..tab.row_count() {
            let Some(level) = tab
                .get_str(row, 0)
                .and_then(|s| s.trim().parse::<u8>().ok())
            else {
                continue;
            };
            let entry_at = |base: usize| StallModelEntry {
                mesh: tab.get_str(row, base).unwrap_or("").trim().to_string(),
                mtl: tab.get_str(row, base + 1).unwrap_or("").trim().to_string(),
                ani_dir: tab.get_str(row, base + 2).unwrap_or("").trim().to_string(),
            };
            self.stall_models
                .entry(level)
                .or_insert_with(|| [entry_at(1), entry_at(4), entry_at(7), entry_at(10)]);
        }
    }

    /// Parses `\settings\npc_wuxing.txt` from raw TCVN3 bytes (skips header row, empty cells => `0`, first-row-wins).
    pub fn parse_npc_wuxing_bytes(&mut self, bytes: &[u8]) {
        for raw_line in bytes.split(|&b| b == b'\n').skip(1) {
            let line = raw_line.strip_suffix(b"\r").unwrap_or(raw_line);
            if line.is_empty() {
                continue;
            }
            let cells: Vec<&[u8]> = line.split(|&b| b == b'\t').collect();
            let name = cells
                .first()
                .map(|c| jx2_text::tcvn3_to_utf8(c).trim().to_string())
                .unwrap_or_default();
            if name.is_empty() {
                continue;
            }
            let parse_i16 = |idx: usize| -> i16 {
                cells
                    .get(idx)
                    .and_then(|c| jx2_text::tcvn3_to_utf8(c).trim().parse::<i16>().ok())
                    .unwrap_or(0)
            };
            let entry = NpcWuxingEntry {
                attack_pct: [
                    parse_i16(1),
                    parse_i16(2),
                    parse_i16(3),
                    parse_i16(4),
                    parse_i16(5),
                ],
                defense_pct: [
                    parse_i16(6),
                    parse_i16(7),
                    parse_i16(8),
                    parse_i16(9),
                    parse_i16(10),
                ],
            };
            self.npc_wuxing.entry(name).or_insert(entry);
        }
    }

    /// Parses `人物类型.txt` into `character_types` (first-row-wins per `0x0051f290` / `0x0047c000`).
    pub fn parse_character_types(&mut self, tab: &TabDocument) {
        let col_disp = tab.find_column("人物显示类型");
        let col_type = tab.find_column("人物类型");
        let col_dir = tab.find_column("资源文件路经");
        let col_shadow = tab.find_column("阴影大小");
        let col_height = tab.find_column("高度");
        let col_scale = tab.find_column("缩放比例");
        let col_head = tab.find_column("头部");
        let col_body = tab.find_column("躯体");
        let col_leg = tab.find_column("下身");
        let col_mount = tab.find_column("坐骑");
        let col_body_act = tab.find_column("躯体基本动作");
        let col_mount_act = tab.find_column("坐骑基本动作");

        for row in 0..tab.row_count() {
            let display_type = match col_disp.and_then(|c| tab.get_str(row, c)) {
                Some(s) if !s.trim().is_empty() => s.trim().to_string(),
                _ => continue,
            };
            if self.character_types.contains_key(&display_type) {
                continue;
            }

            let is_player = col_type
                .and_then(|c| tab.get_str(row, c))
                .map(|s| s.trim() == "主角")
                .unwrap_or(false);

            let base_dir = col_dir
                .and_then(|c| tab.get_str(row, c))
                .unwrap_or("")
                .trim()
                .to_string();

            let shadow_size = col_shadow
                .and_then(|c| tab.get_int(row, c))
                .map(|v| v.max(0) as u32)
                .unwrap_or(2);

            let height = col_height
                .and_then(|c| tab.get_float(row, c))
                .unwrap_or(0.0);

            let scale = col_scale
                .and_then(|c| tab.get_float(row, c))
                .unwrap_or(60.0);

            let head_table = col_head
                .and_then(|c| tab.get_str(row, c))
                .unwrap_or("")
                .trim()
                .to_string();

            let body_table = col_body
                .and_then(|c| tab.get_str(row, c))
                .unwrap_or("")
                .trim()
                .to_string();

            let leg_table = col_leg
                .and_then(|c| tab.get_str(row, c))
                .unwrap_or("")
                .trim()
                .to_string();

            let mount_table = col_mount
                .and_then(|c| tab.get_str(row, c))
                .unwrap_or("")
                .trim()
                .to_string();

            let body_action_dir = col_body_act
                .and_then(|c| tab.get_str(row, c))
                .unwrap_or("")
                .trim()
                .to_string();

            let mount_action_dir = col_mount_act
                .and_then(|c| tab.get_str(row, c))
                .unwrap_or("")
                .trim()
                .to_string();

            self.character_types.insert(
                display_type.clone(),
                CharacterTypeEntry {
                    display_type,
                    is_player,
                    base_dir,
                    shadow_size,
                    height,
                    scale,
                    head_table,
                    body_table,
                    leg_table,
                    mount_table,
                    body_action_dir,
                    mount_action_dir,
                },
            );
        }
    }

    /// Parses `普通npc资源.txt` into `normal_npcs` (first-row-wins per `0x0051f290` / `0x0047c440`).
    pub fn parse_normal_npcs(&mut self, tab: &TabDocument) {
        let col_disp = tab.find_column("Npc显示类型");
        let col_mesh = tab.find_column("模型");
        let col_mtl = tab.find_column("贴图");
        let col_ani = tab.find_column("动画");
        let col_s1 = tab.find_column("插槽1");
        let col_w1 = tab.find_column("武器名称1");
        let col_s2 = tab.find_column("插槽2");
        let col_w2 = tab.find_column("武器名称2");
        let col_mount = tab.find_column("坐骑");

        for row in 0..tab.row_count() {
            let display_type = match col_disp.and_then(|c| tab.get_str(row, c)) {
                Some(s) if !s.trim().is_empty() => s.trim().to_string(),
                _ => continue,
            };
            if self.normal_npcs.contains_key(&display_type) {
                continue;
            }

            let mesh = col_mesh
                .and_then(|c| tab.get_str(row, c))
                .unwrap_or("")
                .trim()
                .to_string();

            let mtl = col_mtl
                .and_then(|c| tab.get_str(row, c))
                .unwrap_or("")
                .trim()
                .to_string();

            let ani = col_ani
                .and_then(|c| tab.get_str(row, c))
                .unwrap_or("")
                .trim()
                .to_string();

            let slot1 = col_s1
                .and_then(|c| tab.get_str(row, c))
                .unwrap_or("")
                .trim()
                .to_string();

            let weapon1 = col_w1
                .and_then(|c| tab.get_str(row, c))
                .unwrap_or("")
                .trim()
                .to_string();

            let slot2 = col_s2
                .and_then(|c| tab.get_str(row, c))
                .unwrap_or("")
                .trim()
                .to_string();

            let weapon2 = col_w2
                .and_then(|c| tab.get_str(row, c))
                .unwrap_or("")
                .trim()
                .to_string();

            let mount = col_mount
                .and_then(|c| tab.get_str(row, c))
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string);

            self.normal_npc_rows.insert(display_type.clone(), row);
            self.normal_npcs.insert(
                display_type.clone(),
                NormalNpcEntry {
                    display_type,
                    mesh,
                    mtl,
                    ani,
                    slot1,
                    weapon1,
                    slot2,
                    weapon2,
                    mount,
                },
            );
        }
    }

    /// Parses `普通npc资源信息.txt` into `normal_npc_speeds` (first-row-wins per `0x0051f290` / `0x0047c7f0`).
    pub fn parse_normal_npc_speeds(&mut self, tab: &TabDocument) {
        let col_disp = match tab.find_column("NPC显示类型") {
            Some(c) => c,
            None => return,
        };

        let mut seen_display_types = HashSet::new();
        for row in 0..tab.row_count() {
            let display_type = match tab.get_str(row, col_disp) {
                Some(s) if !s.trim().is_empty() => s.trim().to_string(),
                _ => continue,
            };
            if !seen_display_types.insert(display_type.clone()) {
                continue;
            }

            for col_idx in 0..tab.col_count() {
                if col_idx == col_disp {
                    continue;
                }
                if let Some(col_name) = tab.column_name(col_idx) {
                    if let Some(speed) = tab.get_int(row, col_idx) {
                        self.normal_npc_speeds
                            .entry((display_type.clone(), col_name.to_string()))
                            .or_insert(speed.max(0) as u32);
                    }
                }
            }
        }
    }

    /// Parses `基本动作表.txt` into `basic_actions` and `mounted_basic_actions`.
    pub fn parse_basic_actions(&mut self, tab: &TabDocument) {
        let col_doing = tab
            .find_column("基础动作")
            .or_else(|| tab.find_column("Doing"));
        let col_ani = tab
            .find_column("马下动作名")
            .or_else(|| tab.find_column("动画名"));
        let col_mounted = tab.find_column("马上动作名");

        for row in 0..tab.row_count() {
            let Some(doing) = col_doing.and_then(|c| tab.get_str(row, c)).map(str::trim) else {
                continue;
            };
            if doing.is_empty() {
                continue;
            }
            if let Some(ani) = col_ani.and_then(|c| tab.get_str(row, c)).map(str::trim) {
                if !ani.is_empty() {
                    self.basic_actions
                        .insert(doing.to_string(), ani.to_string());
                }
            }
            if let Some(mounted) = col_mounted.and_then(|c| tab.get_str(row, c)).map(str::trim) {
                if !mounted.is_empty() {
                    self.mounted_basic_actions
                        .insert(doing.to_string(), mounted.to_string());
                }
            }
        }
    }

    /// Parses a player equipment part table (e.g. `标准男主角头部.txt`, first-row-wins per `0x0051f290` / `0x0047ba93`).
    pub fn parse_part_table(&mut self, table_name: &str, tab: &TabDocument) {
        let col_disp = tab.find_column("装备显示类型");
        let col_mesh = tab.find_column("模型");
        let col_mtl = tab.find_column("贴图");

        let mut rows = Vec::with_capacity(tab.row_count());
        for row in 0..tab.row_count() {
            let raw_mesh = col_mesh.and_then(|c| tab.get_str(row, c));
            let raw_mtl = col_mtl.and_then(|c| tab.get_str(row, c));
            let mesh = raw_mesh.unwrap_or("").trim().to_string();
            let mtl = raw_mtl.unwrap_or("").trim().to_string();
            rows.push((mesh.clone(), mtl.clone()));

            if let (Some(disp), Some(_), Some(_)) = (
                col_disp.and_then(|c| tab.get_str(row, c)),
                raw_mesh,
                raw_mtl,
            ) {
                let disp = disp.trim().to_string();
                if !disp.is_empty() {
                    self.equipment_parts
                        .entry((table_name.to_string(), disp))
                        .or_insert((mesh, mtl));
                }
            }
        }
        self.equipment_part_rows
            .insert(table_name.to_string(), rows);
    }

    /// Parses `普通npc坐骑类型表.txt` (`horse | mesh | mtl | ani`, `ani` is a directory), first-row-wins.
    pub fn parse_normal_npc_mounts(&mut self, tab: &TabDocument) {
        let (Some(c_horse), Some(c_mesh), Some(c_mtl), Some(c_ani)) = (
            tab.find_column("horse"),
            tab.find_column("mesh"),
            tab.find_column("mtl"),
            tab.find_column("ani"),
        ) else {
            return;
        };
        for row in 0..tab.row_count() {
            let cell = |c: usize| tab.get_str(row, c).unwrap_or("").trim().to_string();
            let horse_name = cell(c_horse);
            let mesh_path = cell(c_mesh);
            if horse_name.is_empty() || mesh_path.is_empty() {
                continue;
            }
            self.normal_npc_mounts
                .entry(horse_name.clone())
                .or_insert(NormalNpcMountEntry {
                    horse_name,
                    mesh_path,
                    mtl_path: cell(c_mtl),
                    ani_dir: cell(c_ani),
                });
        }
    }

    /// Parses `特殊坐骑动作路径表.txt` (`AniPath`, `Height`) by 0-based data row index (`0x0047daa4..0x0047dc08`).
    /// See `docs/evidence/overhead-nameplate-stature-height.md` (§2.2).
    pub fn parse_special_mount_heights(&mut self, tab: &TabDocument) {
        let (Some(c_ani), Some(c_height)) = (tab.find_column("AniPath"), tab.find_column("Height"))
        else {
            return;
        };
        for row in 0..tab.row_count() {
            let ani_path = tab.get_str(row, c_ani).unwrap_or("").trim();
            if ani_path.is_empty() {
                continue;
            }
            let height = tab.get_int(row, c_height).unwrap_or(0);
            if height != 0 {
                self.special_mount_heights.insert(row as i32, height);
            }
        }
    }

    /// Parses `武器图形类型表.txt` into `weapons` using positional columns (first-row-wins).
    pub fn parse_weapons(&mut self, tab: &TabDocument) {
        let col_count = tab.col_count();
        if col_count == 0 {
            return;
        }

        self.weapon_rows.clear();
        for row in 0..tab.row_count() {
            let opt_cell = |col: usize| -> Option<String> {
                if col >= col_count {
                    return None;
                }
                tab.get_str(row, col)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
            };

            let Some(weapon_name) = opt_cell(0) else {
                self.weapon_rows.push(WeaponEntry::default());
                continue;
            };

            let entry = WeaponEntry {
                weapon_name: weapon_name.clone(),
                left_mesh: opt_cell(1),
                left_mtl: opt_cell(2),
                left_ani: opt_cell(3),
                right_mesh: opt_cell(4),
                right_mtl: opt_cell(5),
                right_ani: opt_cell(6),
            };
            self.weapon_rows.push(entry.clone());
            self.weapons.entry(weapon_name).or_insert(entry);
        }
    }

    /// Parses `无坐骑行为关联表.txt` or `有坐骑行为关联表.txt`.
    pub fn parse_action_associations(&mut self, tab: &TabDocument, is_mounted: bool) {
        let col_wea = match tab.find_column("武器显示类型") {
            Some(c) => c,
            None => return,
        };

        for row in 0..tab.row_count() {
            let weapon_type = match tab.get_str(row, col_wea) {
                Some(s) if !s.trim().is_empty() => s.trim().to_string(),
                _ => continue,
            };

            for col_idx in 0..tab.col_count() {
                if col_idx == col_wea {
                    continue;
                }
                if let (Some(col_name), Some(action_name)) =
                    (tab.column_name(col_idx), tab.get_str(row, col_idx))
                {
                    let col_name = col_name.trim().to_string();
                    let action_name = action_name.trim().to_string();
                    if !col_name.is_empty() && !action_name.is_empty() {
                        let map = if is_mounted {
                            &mut self.mounted_actions
                        } else {
                            &mut self.unmounted_actions
                        };
                        map.insert((weapon_type.clone(), col_name), action_name);
                    }
                }
            }
        }
    }
}
