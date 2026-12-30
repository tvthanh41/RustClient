use super::*;

pub use jx2_world::LocalStatAllocationState;

/// Carries the current local character's verified damage bounds for F3.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LocalCharacterDamage {
    pub outer: Option<(i32, i32)>,
    pub inner: Option<(i32, i32)>,
}

/// Basic identity snapshot for the bound local player (`S2C 0x23`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalPlayerIdentity {
    pub name: String,
    pub sex: u8, // 1 = male ("Nam"), 2 = female ("Nữ")
    pub level: u16,
    pub move_speed: u8,
}

/// F3 Tab 1 (`KUiPlayerBaseInfoPad`) player info snapshot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalPlayerBaseInfo {
    pub name: String,
    pub school_points: i32,
    pub cultural: String,
    pub reborn: u8,
    pub level: u16,
    pub realm_stars: i32,
    pub military_rank: String,
    pub merit: i32,
    pub true_qi: i32,
    pub school_prestige: i32,
    pub charm: i32,
    pub faction: String,
    pub tong_name: String,
    pub tong_title: String,
    pub pk_value: i32,
    pub reputation: i32,
    pub nickname: String,
    pub titles: Vec<(u32, String)>,
    pub active_title_id: u32,
}

fn cultural_name(id: u8) -> &'static str {
    match id {
        1 => "Long Tử",
        2 => "Hổ Tử",
        3 => "Ưng Tử",
        4 => "Phụng Tử",
        _ => "Không",
    }
}

fn military_rank_name(rank: i32) -> &'static str {
    match rank {
        1 => "Binh sĩ",
        2 => "Hiệu úy",
        3 => "Đô thống",
        4 => "Tiên phong",
        5 => "Tướng quân",
        6 => "Nguyên Soái",
        7 => "Nguyên soái vĩnh viễn",
        _ => "Chưa",
    }
}

fn faction_name(faction_id: u8) -> &'static str {
    match faction_id {
        1 => "Thiếu Lâm",
        2 => "Võ Đang",
        3 => "Nga My",
        4 => "Cái Bang",
        5 => "Đường Môn",
        6 => "Dương Môn",
        7 => "Ngũ Độc",
        8 => "Côn Lôn",
        9 => "Minh giáo",
        10 => "Thúy Yên",
        _ => "Vô môn phái",
    }
}

#[derive(Debug, Clone, Default)]
pub(super) struct PetTemplateTable {
    names: BTreeMap<u16, String>,
}

impl PetTemplateTable {
    fn from_vfs_optional(vfs: &jx2_vfs::Vfs) -> Self {
        match jx2_data::load_tab_bytes_from_vfs(vfs, r"\settings\player\pet\pets.txt") {
            Ok(data) => Self::from_tsv_bytes(&data),
            Err(_) => Self::default(),
        }
    }

    fn from_tsv_bytes(raw: &[u8]) -> Self {
        let utf8 = jx2_data::decode_text(raw);
        let mut names = BTreeMap::new();
        let mut lines = utf8.lines();
        let mut id_col = 0usize;
        let mut primary_name_col: Option<usize> = None;
        let mut fallback_name_col: Option<usize> = None;

        if let Some(header) = lines.next() {
            let cols: Vec<&str> = header.split('\t').collect();
            if let Some(idx) = cols.iter().position(|c| {
                let c = c.trim();
                c.eq_ignore_ascii_case("id") || c.eq_ignore_ascii_case("petid")
            }) {
                id_col = idx;
            }
            primary_name_col = cols.iter().position(|c| {
                let c = c.trim();
                c.eq_ignore_ascii_case("defaultpetname")
                    || c.eq_ignore_ascii_case("name")
                    || c.eq_ignore_ascii_case("petname")
            });
            fallback_name_col = cols
                .iter()
                .position(|c| c.trim().eq_ignore_ascii_case("npctemplatename"));
            Self::insert_row(
                &cols,
                id_col,
                primary_name_col,
                fallback_name_col,
                &mut names,
            );
        }

        for line in lines {
            let cols: Vec<&str> = line.split('\t').collect();
            Self::insert_row(
                &cols,
                id_col,
                primary_name_col,
                fallback_name_col,
                &mut names,
            );
        }

        Self { names }
    }

    fn insert_row(
        cols: &[&str],
        id_col: usize,
        primary_name_col: Option<usize>,
        fallback_name_col: Option<usize>,
        names: &mut BTreeMap<u16, String>,
    ) {
        let Some(id_str) = cols.get(id_col) else {
            return;
        };
        let Ok(id) = id_str.trim().parse::<u16>() else {
            return;
        };
        let pick_col = |idx: usize| -> Option<String> {
            let clean = cols.get(idx)?.trim().replace('\0', "");
            (!clean.is_empty()).then_some(clean)
        };
        let name = primary_name_col
            .and_then(pick_col)
            .or_else(|| fallback_name_col.and_then(pick_col))
            .or_else(|| {
                (primary_name_col.is_none() && fallback_name_col.is_none())
                    .then(|| pick_col(1))
                    .flatten()
            });
        if let Some(clean) = name {
            names.insert(id, clean);
        }
    }

    fn get(&self, template_id: u16) -> Option<&str> {
        self.names.get(&template_id).map(String::as_str)
    }
}

/// Single assist skill entry on a pet slot (`2882+4*s..=2885+4*s`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PetAssistSkillView {
    pub skill_id: u16,
    pub level: u8,
}

/// Single occupied pet slot (`0..5`) in [`PetRosterView`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PetEntryView {
    pub slot: usize,
    pub template_id: u16,
    pub template_name: Option<String>,
    pub name: String,
    pub locked: bool,
    pub active: bool,
    pub stat0: u16,
    pub stat1: u16,
    pub assist_skills: Vec<PetAssistSkillView>,
}

impl PetEntryView {
    /// Display name: custom pet name, else `pets.txt` template name, else `#{template_id}`.
    #[must_use]
    pub fn display_name(&self) -> String {
        if !self.name.is_empty() {
            self.name.clone()
        } else if let Some(tpl) = &self.template_name {
            tpl.clone()
        } else {
            format!("#{}", self.template_id)
        }
    }
}

/// Read-only F3 Tab 2 (`KUiPlayerPetPad`) snapshot.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PetRosterView {
    pub lingli: i32,
    pub secondary_stat: i32,
    pub innate_skill_level: u16,
    pub pets: Vec<PetEntryView>,
}

impl PetRosterView {
    /// Returns the currently summoned/active pet entry if any.
    #[must_use]
    pub fn active_pet(&self) -> Option<&PetEntryView> {
        self.pets.iter().find(|p| p.active)
    }
}

fn decode_pet_name(raw: &[u8; 16]) -> String {
    let end = raw.iter().position(|&b| b == 0).unwrap_or(raw.len());
    let sanitized: Vec<u8> = raw[..end]
        .iter()
        .map(|&b| match b {
            b'<' | b'>' | b'=' => b' ',
            _ => b,
        })
        .collect();
    jx2_data::tcvn3_to_utf8(&sanitized).trim().to_string()
}

impl GameSession {
    pub fn configure_progression(&mut self, vfs: &jx2_vfs::Vfs) {
        self.fair_catalog = FairCatalog::from_vfs_optional(vfs);
        self.charm_catalog = CharmCatalog::from_vfs_optional(vfs);
    }

    pub fn configure_progression_catalogs(
        &mut self,
        fair_catalog: FairCatalog,
        charm_catalog: CharmCatalog,
    ) {
        self.fair_catalog = fair_catalog;
        self.charm_catalog = charm_catalog;
    }

    #[must_use]
    pub fn momentum(&self) -> u32 {
        self.sim.world.local_momentum()
    }

    #[must_use]
    pub fn meridian_view(&self) -> jx2_world::MeridianState {
        self.sim.world.local_meridian()
    }

    #[must_use]
    pub fn collection_slot(&self, slot: u8) -> Option<&[u8]> {
        self.sim.world.collection_slot(slot)
    }

    #[must_use]
    pub fn fair_view(&self) -> FairView {
        let state = self.sim.world.local_fair();
        let (fair_table_rows, fair_star_table_rows) = self.fair_catalog.row_counts();
        FairView {
            level_row: self.fair_catalog.level_row(state.level),
            star_row: self.fair_catalog.star_row(state.star),
            state,
            fair_table_rows,
            fair_star_table_rows,
        }
    }

    #[must_use]
    pub fn charm_view(&self) -> CharmView {
        let state = self.sim.world.local_charm_state();
        let (level_table_rows, rank_table_rows) = self.charm_catalog.row_counts();
        CharmView {
            // `S2C 0xa4` `+0x19` (`state.rank`) is the single synced charm rank/level key
            // (`charm_level.txt` col 0 `Level`, `charm_rank.txt` col 0 `Type`).
            level_row: self.charm_catalog.level_row(state.rank),
            rank_row: self.charm_catalog.rank_row(state.rank),
            state,
            level_table_rows,
            rank_table_rows,
        }
    }

    /// Projects the local player's server-confirmed stat allocation state, or `None` before `S2C 0x23`.
    #[must_use]
    pub fn local_stat_allocation_state(&self) -> Option<LocalStatAllocationState> {
        self.sim.world.local_stat_allocation_state()
    }

    /// Requests an authoritative stat resync (`C2S 0x26` subtype `0x0e`) unless dead/corpse.
    pub fn request_stat_resync(&mut self) -> bool {
        let Some(entity) = self
            .sim
            .world
            .local_player
            .and_then(|key| self.sim.world.get(key))
        else {
            return false;
        };
        if matches!(entity.doing, NpcDoing::Death | NpcDoing::Corpse) {
            return false;
        }
        self.outbound_packets
            .push(ClientPacket::Notify(C2sNotifyEnvelope::Standard(
                C2sNotify::stat_resync(),
            )));
        true
    }

    /// Dispatches `C2S 0x28` (`[Str, Dex, Eng, Vit, Ins]`) followed by `C2S 0x26/0x0e` resync.
    ///
    /// Never mutates confirmed stats locally; awaits `S2C 0x34` confirmation.
    pub fn request_add_property(&mut self, deltas: [i16; 5]) -> bool {
        let Some(entity) = self
            .sim
            .world
            .local_player
            .and_then(|key| self.sim.world.get(key))
        else {
            return false;
        };
        if matches!(entity.doing, NpcDoing::Death | NpcDoing::Corpse) {
            return false;
        }
        if deltas.iter().any(|&d| d < 0) || deltas.iter().all(|&d| d == 0) {
            return false;
        }
        let Ok(pkt) =
            C2sPlayerAddProperty::new(deltas[0], deltas[1], deltas[2], deltas[3], deltas[4])
        else {
            return false;
        };
        self.outbound_packets
            .push(ClientPacket::PlayerAddProperty(pkt));
        self.outbound_packets
            .push(ClientPacket::Notify(C2sNotifyEnvelope::Standard(
                C2sNotify::stat_resync(),
            )));
        true
    }

    /// Returns the local player's authoritative absolute vitals (`S2C 0x23` + `S2C 0x34` tags `0x10..=0x19`).
    #[must_use]
    pub fn local_vitals(&self) -> Option<jx2_world::LocalVitalSync> {
        self.sim
            .world
            .local_player
            .and_then(|key| self.sim.world.get(key))
            .map(|entity| entity.vital_sync)
    }

    /// Returns the local player's authoritative `(mana, max_mana)` when both have been synced.
    #[must_use]
    pub fn local_mana_values(&self) -> Option<(i32, i32)> {
        let vitals = self.local_vitals()?;
        Some((vitals.mana?, vitals.max_mana?))
    }

    /// Returns `(level, experience)` for the bound local player from `S2C 0x23`.
    #[must_use]
    pub fn local_experience(&self) -> Option<(u16, u64)> {
        let entity = self
            .sim
            .world
            .local_player
            .and_then(|key| self.sim.world.get(key))?;
        Some((entity.level, entity.player_normal_sync_mirror.experience))
    }

    /// Local F3 combat values (`WorldState::local_combat_attributes`).
    #[must_use]
    pub fn local_combat_attributes(&self) -> Option<jx2_world::LocalCombatAttributes> {
        self.sim.world.local_combat_attributes()
    }

    /// EXP needed for the next level (`WorldState::local_next_level_exp`).
    #[must_use]
    pub fn local_next_level_exp(&self) -> Option<i64> {
        self.sim.world.local_next_level_exp()
    }

    /// Returns identity fields for the bound local player from `WorldEntity`.
    #[must_use]
    pub fn local_player_identity(&self) -> Option<LocalPlayerIdentity> {
        let entity = self
            .sim
            .world
            .local_player
            .and_then(|key| self.sim.world.get(key))?;
        let speed = if entity.run_mode {
            entity.run_speed
        } else {
            entity.walk_speed
        };
        Some(LocalPlayerIdentity {
            name: entity.name.clone(),
            sex: entity.sex,
            level: entity.level,
            move_speed: u8::try_from(speed).unwrap_or(u8::MAX),
        })
    }

    /// Base info snapshot for F3 Tab 1 (`KUiPlayerBaseInfoPad`, `0xc75537f6`).
    ///
    /// Reads all synced F3 Tab 1 (`KUiPlayerBaseInfoPad`) fields for the local player.
    #[must_use]
    pub fn local_player_base_info(&self) -> Option<LocalPlayerBaseInfo> {
        const SHOW_NICKNAME_TITLE_ID: u32 = 0x00ff_ffff;

        let entity = self
            .sim
            .world
            .local_player
            .and_then(|key| self.sim.world.get(key))?;
        let tong_name = if entity.tong_name.trim().is_empty() {
            "Chưa".to_string()
        } else {
            entity.tong_name.clone()
        };
        let tong_title = if entity.tong_title.trim().is_empty() {
            "Chưa".to_string()
        } else {
            entity.tong_title.clone()
        };
        let pk_value = i32::from(self.sim.world.local_pk_state().pk_value().unwrap_or(0));
        let school_points = self.quest_subsystems.quest.task_value(0x150);
        let cultural = cultural_name(self.local_cultural()).to_string();
        let realm_stars = self.quest_subsystems.quest.task_value(0xdb6);
        let military_rank_idx =
            i32::from(self.quest_subsystems.quest.task_value(0x2c0) as i8).abs();
        let military_rank = military_rank_name(military_rank_idx).to_string();
        let merit = self
            .quest_subsystems
            .quest
            .task_value(0x2bd)
            .saturating_abs();
        let true_qi = self
            .quest_subsystems
            .quest
            .task_value(0xb76)
            .saturating_add(self.quest_subsystems.quest.task_value(0xb83))
            .saturating_add(self.quest_subsystems.quest.task_value(0xb84))
            .saturating_add(self.quest_subsystems.quest.task_value(0xb85))
            .saturating_add(self.quest_subsystems.quest.task_value(0xb86));
        let school_prestige = self.quest_subsystems.quest.task_value(0xe13);
        let mut titles: Vec<(u32, String)> = entity
            .owned_titles
            .iter()
            .take(200)
            .map(|&(genre, detail)| {
                let packed = (u32::from(genre) << 16) | u32::from(detail);
                let label = self
                    .resolve_title(genre, detail)
                    .map(str::to_string)
                    .unwrap_or_else(|| format!("{genre}:{detail}"));
                (packed, label)
            })
            .collect();
        titles.push((
            SHOW_NICKNAME_TITLE_ID,
            jx2_world::SHOW_NICKNAME_TITLE_LABEL.to_string(),
        ));
        let active_title_id = entity.active_title.map_or(0, |(genre, detail)| {
            (u32::from(genre) << 16) | u32::from(detail)
        });

        Some(LocalPlayerBaseInfo {
            name: entity.name.clone(),
            school_points,
            cultural,
            reborn: self.local_reborn(),
            level: entity.level,
            realm_stars,
            military_rank,
            merit,
            true_qi,
            school_prestige,
            charm: entity.charm,
            faction: faction_name(route_to_faction(entity.route)).to_string(),
            tong_name,
            tong_title,
            pk_value,
            reputation: entity.reputation,
            nickname: entity.stall_name.clone(),
            titles,
            active_title_id,
        })
    }

    /// Loads optional pet template names from `\settings\player\pet\pets.txt`.
    pub fn configure_pet_templates_from_vfs(&mut self, vfs: &jx2_vfs::Vfs) {
        self.pet_templates = PetTemplateTable::from_vfs_optional(vfs);
    }

    /// Read-only F3 Tab 2 (`KUiPlayerPetPad`) snapshot decoded from `KPlayerTask` + `0x75c5`.
    #[must_use]
    pub fn pet_summary(&self) -> PetRosterView {
        let lingli = self.quest_subsystems.quest.task_value(2560) / 100;
        let secondary_stat = self.quest_subsystems.quest.task_value(1535) / 100;
        let active_raw = self.quest_subsystems.quest.task_value(2912);
        let active_slot = (0..5).contains(&active_raw).then_some(active_raw as usize);
        let innate_skill_level = self.sim.world.local_skills.base_level(0x75c5).unwrap_or(0);

        let mut pets = Vec::new();
        for slot in 0..5usize {
            let meta = self.quest_subsystems.quest.task_value(2907 + slot as u16) as u32;
            let template_id = (meta & 0xffff) as u16;
            if template_id == 0 {
                continue;
            }
            let locked = ((meta >> 16) & 2) != 0;

            let mut name_bytes = [0u8; 16];
            let (words, _) = name_bytes.as_chunks_mut::<4>();
            for (word_idx, dst) in words.iter_mut().enumerate() {
                let word =
                    self.quest_subsystems
                        .quest
                        .task_value(2861 + (4 * slot + word_idx) as u16) as u32;
                *dst = word.to_le_bytes();
            }
            let name = decode_pet_name(&name_bytes);

            let mut assist_skills = Vec::new();
            for idx in 0..4usize {
                let packed = self
                    .quest_subsystems
                    .quest
                    .task_value(2882 + (4 * slot + idx) as u16) as u32;
                let skill_id = (packed >> 8) as u16;
                let level = (packed & 0xff) as u8;
                if skill_id > 0 && level > 0 {
                    assist_skills.push(PetAssistSkillView { skill_id, level });
                }
            }

            let stats_packed = self.quest_subsystems.quest.task_value(2902 + slot as u16) as u32;
            let stat0 = (stats_packed & 0xffff) as u16;
            let stat1 = ((stats_packed >> 16) & 0xffff) as u16;
            let template_name = self.pet_templates.get(template_id).map(str::to_owned);

            pets.push(PetEntryView {
                slot,
                template_id,
                template_name,
                name,
                locked,
                active: active_slot == Some(slot),
                stat0,
                stat1,
                assist_skills,
            });
        }

        PetRosterView {
            lingli,
            secondary_stat,
            innate_skill_level,
            pets,
        }
    }

    /// Effective `reborn` (`0..=10`) from `S2C 0x87` (`reborn_hi + 5`) or `task(0x602) & 0xff`.
    #[must_use]
    pub fn local_reborn(&self) -> u8 {
        self.sim.world.local_effective_reborn().unwrap_or(0)
    }

    /// Effective `cultural` (`Môn Hội`) from `S2C 0x87` or `(task(0x602) >> 8) & 0xff`.
    #[must_use]
    pub fn local_cultural(&self) -> u8 {
        self.sim.world.local_effective_cultural().unwrap_or(0)
    }

    #[must_use]
    pub fn local_reputation(&self) -> i32 {
        self.sim
            .world
            .local_player
            .and_then(|key| self.sim.world.get(key))
            .map_or(0, |e| e.reputation)
    }

    #[must_use]
    pub fn local_charm(&self) -> i32 {
        self.sim
            .world
            .local_player
            .and_then(|key| self.sim.world.get(key))
            .map_or(0, |e| e.charm)
    }

    #[must_use]
    pub fn local_nickname(&self) -> Option<&str> {
        self.sim
            .world
            .local_player
            .and_then(|key| self.sim.world.get(key))
            .map(|e| e.stall_name.as_str())
    }

    #[must_use]
    pub fn local_owned_titles(&self) -> &[(u8, u16)] {
        self.sim
            .world
            .local_player
            .and_then(|key| self.sim.world.get(key))
            .map_or(&[], |e| e.owned_titles.as_slice())
    }

    #[must_use]
    pub fn local_active_title(&self) -> Option<(u8, u16)> {
        self.sim
            .world
            .local_player
            .and_then(|key| self.sim.world.get(key))
            .and_then(|e| e.active_title)
    }

    #[must_use]
    pub fn resolve_title(&self, genre: u8, detail: u16) -> Option<&str> {
        self.sim.world.resolve_title(genre, detail)
    }

    /// Queues `C2S 0x26 sub=0x0d` to select a title by packed ID (`0x00ff_ffff` for nickname).
    pub fn select_player_title(&mut self, packed_id: u32) {
        let (genre, detail) = if packed_id == 0x00ff_ffff {
            (0xff, 0xffff)
        } else {
            (
                ((packed_id >> 16) & 0xff) as u8,
                (packed_id & 0xffff) as u16,
            )
        };
        self.queue_select_title(genre, detail);
    }

    /// Queues `C2S 0x46` (`SetMoodPhrase`) to update the player's nickname.
    pub fn set_player_nickname(&mut self, text: &str) -> bool {
        self.queue_set_nickname(text)
    }

    /// Queues `C2S 0x26 sub=0x0d` to select a title (or `(0xff, 0xffff)` for nickname).
    pub fn queue_select_title(&mut self, genre: u8, detail: u16) {
        self.outbound_packets.push(ClientPacket::Notify(
            jx2_protocol::C2sNotifyEnvelope::select_title(genre, detail),
        ));
    }

    /// Queues `C2S 0x46` (`SetMoodPhrase`) to update the player's nickname.
    pub fn queue_set_nickname(&mut self, nickname: impl Into<String>) -> bool {
        let pkt = jx2_protocol::C2sSetMoodPhrase::new(nickname);
        if jx2_data::utf8_to_tcvn3(&pkt.nickname).len()
            > jx2_protocol::C2sSetMoodPhrase::MAX_NICK_BYTES
        {
            return false;
        }
        self.outbound_packets.push(ClientPacket::SetMoodPhrase(pkt));
        true
    }

    /// Reads server-effective damage from the bound local player (0x00415559, 0x005096b1).
    #[must_use]
    pub fn local_character_damage(&self) -> LocalCharacterDamage {
        let Some(entity) = self
            .sim
            .world
            .local_player
            .and_then(|key| self.sim.world.get(key))
        else {
            return LocalCharacterDamage::default();
        };
        let dmg = entity.effective_damage;
        LocalCharacterDamage {
            outer: dmg.outer_min.zip(dmg.outer_max),
            inner: dmg.inner_min.zip(dmg.inner_max),
        }
    }
}
