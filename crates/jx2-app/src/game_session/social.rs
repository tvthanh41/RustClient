use super::*;

impl GameSession {
    /// Opens the guild storage box locally (`ROOM_GUILD_BOX = 19`, 5×12) with no C2S packet.
    pub fn open_guild_box_local(&mut self) {
        self.guild_box_open = true;
    }

    /// Closes the guild storage box locally (`ROOM_GUILD_BOX = 19`) with no C2S packet.
    pub fn close_guild_box_local(&mut self) {
        self.guild_box_open = false;
    }

    /// Returns whether the guild storage box (`ROOM_GUILD_BOX = 19`) is currently open locally.
    #[must_use]
    pub const fn is_guild_box_open(&self) -> bool {
        self.guild_box_open
    }

    /// Moves an item involving `ROOM_GUILD_BOX` (`19`, 5×12) while the guild box is open over `C2S 0x25` (`C2sPlayerMoveItem`).
    pub fn guild_box_move_item(
        &mut self,
        item_id: u32,
        target: InventoryLocation,
        requirements: EquipRequirements,
    ) -> Result<(), StorageError> {
        if !self.guild_box_open {
            return Err(StorageError::NotOpen);
        }
        let session = self
            .items
            .as_ref()
            .ok_or(StorageError::ItemsNotConfigured)?;
        let placed = session
            .inventory
            .item(item_id)
            .ok_or(StorageError::InvalidLocation)?;
        let src = placed.location;
        if src.room != ROOM_GUILD_BOX && target.room != ROOM_GUILD_BOX {
            return Err(StorageError::InvalidLocation);
        }
        let guild_room = session
            .inventory
            .room_view(ROOM_GUILD_BOX)
            .ok_or(StorageError::InvalidLocation)?;
        if (src.room == ROOM_GUILD_BOX && (src.x >= guild_room.width || src.y >= guild_room.height))
            || (target.room == ROOM_GUILD_BOX
                && (target.x >= guild_room.width || target.y >= guild_room.height))
        {
            return Err(StorageError::InvalidLocation);
        }
        if self.request_item_move(item_id, target, requirements) {
            Ok(())
        } else {
            Err(StorageError::InvalidMove)
        }
    }

    /// Monotonic revision bumped whenever chat channels, messages, or recent whispers change.
    #[must_use]
    pub fn chat_revision(&self) -> u64 {
        self.chat.revision()
    }

    /// Read-only chat panel snapshot (subscribed channels and delivered history).
    #[must_use]
    pub fn chat_view(&self) -> jx2_social::ChatPanelView {
        self.chat.view()
    }

    /// Appends a client-originated system notice to the chat log (visible via [`Self::chat_view`]).
    pub fn push_system_message(&mut self, text: impl Into<String>) {
        self.chat.push_system_message(text);
    }

    #[must_use]
    pub fn private_msg_mode(&self) -> bool {
        self.chat.private_msg_mode()
    }

    pub fn toggle_private_msg_mode(&mut self) -> bool {
        self.chat.toggle_private_msg_mode()
    }

    /// Appends a local-news marquee entry at the current session clock (`AddLocalNews`).
    /// See docs/evidence/lua-4-runtime-shortcuts-and-script-host-commands.md §3.
    pub fn push_local_news(&mut self, text: impl Into<String>) {
        self.news_marquee.push(text.into(), self.session_clock_ms);
    }

    /// Replaces `ChatStore` banned channel names from `ShortcutRegistry::banned_channels()`.
    pub fn set_banned_channels(&mut self, channels: &[String]) {
        self.chat.set_banned_channels(channels);
    }

    pub fn ban_chat_channel(&mut self, channel: &str) {
        self.chat.ban_channel(channel);
    }

    pub fn set_banned_chat_channels(&mut self, channels: &[String]) {
        self.chat.set_banned_channels(channels);
    }

    pub fn load_chat_sent_filter(&mut self, bytes: &[u8]) {
        self.chat.load_sent_filter(bytes);
    }

    pub fn load_chat_cost_table(&mut self, bytes: &[u8]) {
        self.chat.load_cost_table(bytes);
    }

    pub fn load_chat_channel_intervals(&mut self, bytes: &[u8]) {
        self.chat.load_channel_intervals(bytes);
    }

    #[must_use]
    pub fn social_summary(&self) -> jx2_social::SocialSummaryView {
        self.chat.social_summary(&self.friends, &self.mail)
    }

    #[must_use]
    pub fn mail_view(&self) -> jx2_social::MailPanelView {
        self.mail.view()
    }

    pub fn select_mail(&mut self, guid: Option<u64>) {
        self.mail.select_mail(guid);
    }

    pub fn prepare_mail_action(
        &mut self,
        req: &jx2_social::MailActionRequest,
    ) -> Result<(), jx2_social::MailActionError> {
        let actor_name = self.local_player_name().unwrap_or("").to_owned();
        let pkt = self.mail.prepare_client_packet(req, &actor_name)?;
        self.outbound_packets.push(pkt);
        Ok(())
    }

    /// Returns currently banned channel names stored on `ChatStore`.
    #[must_use]
    pub fn banned_channels(&self) -> &[String] {
        self.chat.banned_channels()
    }

    /// Read-only top-banner news marquee view at the current session clock.
    #[must_use]
    pub fn news_marquee_view(&self) -> Option<NewsMarqueeView> {
        self.news_marquee.view(self.session_clock_ms)
    }

    /// Validates a chat send request and queues the outbound packet without mutating history.
    pub fn request_chat_send(
        &mut self,
        req: &jx2_social::ChatSendRequest,
        now_ms: u32,
    ) -> Result<(), jx2_social::ChatSendError> {
        let vitals = self.local_chat_vitals();
        let pkt = self.chat.prepare_send_with_cost(req, now_ms, vitals)?;
        self.outbound_packets.push(pkt);
        Ok(())
    }

    fn local_chat_vitals(&self) -> Option<jx2_social::ChatPlayerVitals> {
        let entity = self
            .sim
            .world
            .local_player
            .and_then(|key| self.sim.world.get(key))?;
        let pct = |cur: Option<i32>, max: Option<i32>| -> u8 {
            match (cur, max) {
                (Some(c), Some(m)) if m > 0 => {
                    ((c.max(0) as u64).saturating_mul(100) / (m as u64)).min(100) as u8
                }
                _ => 100,
            }
        };
        let vs = &entity.vital_sync;
        Some(jx2_social::ChatPlayerVitals {
            level: u32::from(entity.level),
            money: u32::try_from(self.silver.bag_silver().max(0)).unwrap_or(u32::MAX),
            mana_percent: pct(vs.mana, vs.max_mana),
            stamina_percent: pct(vs.stamina.map(i32::from), vs.max_stamina.map(i32::from)),
        })
    }

    /// Read-only party panel projection combining `WorldState.local_team`, AOI players, and prompts.
    #[must_use]
    pub fn party_view(&self) -> jx2_social::PartyPanelView {
        let local_dw_id = self.local_player_dw_id();
        let (role, leader_id, loot_mode, members) = self.project_party_roster(local_dw_id);
        let mut nearby_players: Vec<jx2_social::NearbyPlayerView> = self
            .sim
            .world
            .active_entities()
            .into_iter()
            .filter_map(|(_, entity)| {
                if entity.kind != NpcKind::Player
                    || entity.dw_id == 0
                    || Some(entity.dw_id) == local_dw_id
                {
                    return None;
                }
                let name = if entity.name.is_empty() {
                    format!("#{}", entity.dw_id)
                } else {
                    entity.name.clone()
                };
                Some(jx2_social::NearbyPlayerView {
                    dw_id: entity.dw_id,
                    name,
                })
            })
            .collect();
        nearby_players.sort_by_key(|player| player.dw_id);

        jx2_social::PartyPanelView {
            role,
            leader_id,
            loot_mode,
            members,
            nearby_players,
            pending_invites: self.party.pending_invites().to_vec(),
            pending_applies: self.party.pending_applies().to_vec(),
            reject_invites: self.party.reject_invites(),
            team_flag_0x40: self.party.team_flag_0x40(),
            last_notice: self.party.last_notice().cloned(),
        }
    }

    /// Returns `true` if the active authoritative party roster has any visible HUD member without allocating.
    #[must_use]
    pub fn has_party_hud_members(&self, exclude_dw_id: Option<u32>) -> bool {
        let Some(local_id) = self.local_player_dw_id() else {
            return false;
        };
        matches!(
            self.sim.world.local_team_state(),
            LocalTeamState::Owned {
                owner_dw_id,
                authority: TeamRosterAuthority::Authoritative,
                active: true,
                slots,
                ..
            } if *owner_dw_id == local_id
                && slots
                    .iter()
                    .any(|slot| slot.dw_id != 0 && exclude_dw_id != Some(slot.dw_id))
        )
    }

    /// Projects the roster for frame drawing without scanning nearby players.
    #[must_use]
    pub fn party_hud_members(&self) -> Vec<jx2_social::PartyMemberView> {
        let (_, _, _, members) = self.project_party_roster(self.local_player_dw_id());
        members
    }

    fn project_party_roster(
        &self,
        local_dw_id: Option<u32>,
    ) -> (
        jx2_social::PartyRoleState,
        u32,
        u8,
        Vec<jx2_social::PartyMemberView>,
    ) {
        match (local_dw_id, self.sim.world.local_team_state()) {
            (
                Some(local_id),
                LocalTeamState::Owned {
                    owner_dw_id,
                    authority: TeamRosterAuthority::Authoritative,
                    active,
                    leader_id,
                    loot_mode,
                    slots,
                },
            ) if *owner_dw_id == local_id => {
                let mut members: Vec<_> = slots
                    .iter()
                    .enumerate()
                    .filter(|(_, slot)| slot.dw_id != 0)
                    .map(|(slot_idx, slot)| {
                        let aoi_entity = self
                            .sim
                            .world
                            .get_by_dw_id(slot.dw_id)
                            .and_then(|key| self.sim.world.get(key));
                        let name = if !slot.name.is_empty() {
                            slot.name.clone()
                        } else if let Some(aoi_name) = aoi_entity
                            .map(|entity| entity.name.as_str())
                            .filter(|name| !name.is_empty())
                        {
                            aoi_name.to_owned()
                        } else {
                            format!("#{}", slot.dw_id)
                        };
                        let level = aoi_entity
                            .map(|e| e.level)
                            .filter(|&lv| lv > 0)
                            .map(|lv| lv.min(u16::from(u8::MAX)) as u8);
                        jx2_social::PartyMemberView {
                            slot: slot_idx,
                            dw_id: slot.dw_id,
                            name,
                            is_leader: slot.dw_id == *leader_id,
                            online: slot.online,
                            camp: slot.camp,
                            attr: slot.attr,
                            route: slot.route,
                            blood_step: slot.blood_step,
                            mana_step: slot.mana_step,
                            level,
                            map_id: slot.map_id,
                            pos_x: slot.pos_x,
                            pos_y: slot.pos_y,
                        }
                    })
                    .collect();
                if !*active || members.is_empty() {
                    (jx2_social::PartyRoleState::Closed, 0, 0, Vec::new())
                } else {
                    let role = if *leader_id == local_id {
                        jx2_social::PartyRoleState::Leader
                    } else {
                        jx2_social::PartyRoleState::Member
                    };
                    self.party.apply_member_attr_overrides(&mut members);
                    (role, *leader_id, *loot_mode, members)
                }
            }
            _ => (jx2_social::PartyRoleState::Unavailable, 0, 0, Vec::new()),
        }
    }

    /// Validates a party action against authoritative roster/PK guards and queues `C2S 0x2a`.
    pub fn request_party_action(
        &mut self,
        action: jx2_social::PartyActionRequest,
    ) -> Result<C2sTeamCmd, jx2_social::PartyActionError> {
        use jx2_social::{PartyActionError, PartyActionRequest};

        let Some(local_entity) = self
            .sim
            .world
            .local_player
            .and_then(|key| self.sim.world.get(key))
        else {
            return Err(PartyActionError::RosterUnavailable);
        };
        let local_dw_id = local_entity.dw_id;
        let local_flags = local_entity.entity_flags;

        let (active, leader_id, slot_dw_ids) = match self.sim.world.local_team_state() {
            LocalTeamState::Owned {
                owner_dw_id,
                authority: TeamRosterAuthority::Authoritative,
                active,
                leader_id,
                slots,
                ..
            } if *owner_dw_id == local_dw_id => {
                let ids: [u32; MAX_TEAM_MEMBERS] = std::array::from_fn(|i| slots[i].dw_id);
                let has_members = ids.iter().any(|&dw_id| dw_id != 0);
                (*active && has_members, *leader_id, ids)
            }
            _ => return Err(PartyActionError::RosterUnavailable),
        };
        let is_leader = active && leader_id == local_dw_id;

        let cmd = match action {
            PartyActionRequest::CreateTeam => {
                if active || (local_flags & NPC_FLAG_TEAM_CREATE_BLOCKED) != 0 {
                    return Err(PartyActionError::CreateBlocked);
                }
                match self.sim.world.local_pk_relation_view() {
                    LocalPkRelationView::Unavailable => {
                        return Err(PartyActionError::RosterUnavailable);
                    }
                    LocalPkRelationView::Authoritative { enmity_state, .. }
                        if enmity_state != 0 =>
                    {
                        return Err(PartyActionError::CreateBlocked);
                    }
                    LocalPkRelationView::Authoritative { .. } => C2sTeamCmd::create_team(),
                }
            }
            PartyActionRequest::DismissTeam => {
                if !is_leader {
                    return Err(PartyActionError::NotLeader);
                }
                C2sTeamCmd::dismiss_team()
            }
            PartyActionRequest::LeaveTeam => {
                if !active {
                    return Err(PartyActionError::NotInParty);
                }
                C2sTeamCmd::leave_team()
            }
            PartyActionRequest::InvitePlayer { target_dw_id } => {
                if !is_leader {
                    return Err(PartyActionError::NotLeader);
                }
                if target_dw_id == 0 || target_dw_id == local_dw_id {
                    return Err(PartyActionError::InvalidTarget);
                }
                C2sTeamCmd::invite_player(target_dw_id as i32)
            }
            PartyActionRequest::ApplyJoin { leader_dw_id } => {
                if active {
                    return Err(PartyActionError::AlreadyInParty);
                }
                if leader_dw_id == 0 || leader_dw_id == local_dw_id {
                    return Err(PartyActionError::InvalidTarget);
                }
                C2sTeamCmd::apply_to_team(leader_dw_id as i32)
            }
            PartyActionRequest::ReplyInvite {
                inviter_dw_id,
                accept,
            } => {
                if active {
                    return Err(PartyActionError::AlreadyInParty);
                }
                if inviter_dw_id == 0 || inviter_dw_id == local_dw_id {
                    return Err(PartyActionError::InvalidTarget);
                }
                self.party.consume_invite(inviter_dw_id);
                C2sTeamCmd::reply_invite(inviter_dw_id as i32, accept)
            }
            PartyActionRequest::ReplyApply {
                applicant_dw_id,
                accept,
            } => {
                if !is_leader {
                    return Err(PartyActionError::NotLeader);
                }
                if applicant_dw_id == 0 || applicant_dw_id == local_dw_id {
                    return Err(PartyActionError::InvalidTarget);
                }
                self.party.consume_apply(applicant_dw_id);
                C2sTeamCmd::reply_apply(applicant_dw_id as i32, accept)
            }
            PartyActionRequest::KickMember { member_dw_id } => {
                if !is_leader {
                    return Err(PartyActionError::NotLeader);
                }
                if member_dw_id == 0
                    || member_dw_id == local_dw_id
                    || !slot_dw_ids.contains(&member_dw_id)
                {
                    return Err(PartyActionError::InvalidTarget);
                }
                C2sTeamCmd::kick_member(member_dw_id as i32)
            }
            PartyActionRequest::TransferLeader { member_dw_id } => {
                if !is_leader {
                    return Err(PartyActionError::NotLeader);
                }
                if member_dw_id == 0
                    || member_dw_id == local_dw_id
                    || !slot_dw_ids.contains(&member_dw_id)
                {
                    return Err(PartyActionError::InvalidTarget);
                }
                C2sTeamCmd::transfer_leader(member_dw_id as i32)
            }
            PartyActionRequest::SetLootMode { mode } => {
                if !is_leader {
                    return Err(PartyActionError::NotLeader);
                }
                if mode > 3 {
                    return Err(PartyActionError::InvalidLootMode);
                }
                C2sTeamCmd::set_loot_mode(mode)
            }
            PartyActionRequest::SetRejectInvite { reject } => {
                self.party.set_reject_invites(reject);
                C2sTeamCmd::set_reject_invite(reject)
            }
            PartyActionRequest::SetTeamFlag0x40 { enabled } => {
                self.party.set_team_flag_0x40(enabled);
                C2sTeamCmd::set_team_flag_0x40(enabled)
            }
        };

        self.outbound_packets.push(ClientPacket::Team(cmd));
        Ok(cmd)
    }

    /// Returns `true` when the local player belongs to a guild without projecting a full view.
    #[must_use]
    pub fn is_in_guild(&self) -> bool {
        let Some(entity) = self
            .sim
            .world
            .local_player
            .and_then(|key| self.sim.world.get(key))
        else {
            return false;
        };
        !entity.tong_name.is_empty() || entity.tong_name_id.unwrap_or(0) != 0
    }

    /// Projects read-only guild overview combining local `WorldEntity` identity and `GuildStore`.
    #[must_use]
    pub fn guild_view(&self) -> jx2_social::GuildPanelView {
        let last_notice = self.guild.last_notice().cloned();
        let Some(entity) = self
            .sim
            .world
            .local_player
            .and_then(|key| self.sim.world.get(key))
        else {
            return jx2_social::GuildPanelView::NotInGuild { last_notice };
        };
        let tong_name_id = entity.tong_name_id.unwrap_or(0);
        let in_guild = !entity.tong_name.is_empty() || tong_name_id != 0;
        if !in_guild {
            return jx2_social::GuildPanelView::NotInGuild { last_notice };
        }
        jx2_social::GuildPanelView::MemberSummary {
            tong_name: entity.tong_name.clone(),
            tong_title: entity.tong_title.clone(),
            tong_name_id,
            tong_figure: entity.tong_figure,
            tong_flag: entity.tong_flag,
            level: self.guild.level(),
            population: self.guild.population(),
            rank: self.guild.rank(),
            cash: self.guild.cash(),
            personal_liveness: self.guild.personal_liveness(),
            rule_text: self.guild.rule_text().to_string(),
            notice_text: self.guild.notice_text().to_string(),
            members: self.guild.members(),
            online_member_count: self.guild.online_member_count(),
            recent_events: self.guild.recent_events().iter().cloned().collect(),
            last_notice,
        }
    }

    /// Validates a guild action at `now_ms` (enforcing the 60s refresh cooldown) and queues `C2S 0x48`.
    pub fn request_guild_action_at(
        &mut self,
        req: jx2_social::GuildActionRequest,
        now_ms: u64,
    ) -> Result<Vec<C2sNewTongHandler>, jx2_social::GuildActionError> {
        if let jx2_social::GuildActionRequest::Unsupported { label } = req {
            return Err(jx2_social::GuildActionError::Unsupported(label));
        }
        let Some(entity) = self
            .sim
            .world
            .local_player
            .and_then(|key| self.sim.world.get(key))
        else {
            return Err(jx2_social::GuildActionError::Disconnected);
        };
        let in_guild = !entity.tong_name.is_empty() || entity.tong_name_id.unwrap_or(0) != 0;
        let is_roster_refresh = matches!(req, jx2_social::GuildActionRequest::QueryRosterAllRanks);
        let packets = jx2_social::validate_guild_action_packets(in_guild, req)?;
        if is_roster_refresh {
            self.guild.check_and_mark_refresh(now_ms)?;
        }
        for pkt in &packets {
            self.outbound_packets
                .push(ClientPacket::NewTongHandler(pkt.clone()));
        }
        Ok(packets)
    }

    /// Validates a guild action against local membership/input guards and queues `C2S 0x48`.
    pub fn request_guild_action(
        &mut self,
        req: jx2_social::GuildActionRequest,
    ) -> Result<C2sNewTongHandler, jx2_social::GuildActionError> {
        let packets = self.request_guild_action_at(req, self.session_clock_ms)?;
        packets
            .into_iter()
            .next()
            .ok_or(jx2_social::GuildActionError::Unsupported("EmptyAction"))
    }

    /// Loads `\settings\tongsetting\tongtotem.txt` (`0xef4d02bb`) into the guild catalog.
    pub fn configure_guild_totem_catalog_from_vfs(&mut self, vfs: &jx2_vfs::Vfs) {
        let entries = jx2_data::load_tab_bytes_from_vfs(vfs, jx2_social::TONG_TOTEM_PATH)
            .map(|bytes| jx2_social::parse_tong_totem_tsv(&bytes))
            .unwrap_or_default();
        self.guild.set_totem_catalog(entries);
    }

    /// Read-only `UiTongTotem` (`0x8ab9408f`) projection of the static catalog and live `S2C 0x62` totem fields.
    #[must_use]
    pub fn guild_totem_view(&self) -> jx2_social::GuildTotemView {
        self.guild.totem_view()
    }

    /// Counts `S2C 0x78` refreshes that queued guild sync for the current role.
    #[must_use]
    pub const fn guild_base_refresh_epoch(&self) -> u64 {
        self.guild_base_refresh_epoch
    }

    pub(super) fn refresh_guild_base_on_tong_refresh(&mut self) {
        if !self.request_initial_guild_sync().is_empty() {
            self.guild_base_refresh_epoch = self.guild_base_refresh_epoch.wrapping_add(1);
        }
    }

    /// Emits initial guild sync queries without consuming the manual `BtnRefresh` cooldown.
    pub fn request_initial_guild_sync(&mut self) -> Vec<C2sNewTongHandler> {
        let Some(entity) = self
            .sim
            .world
            .local_player
            .and_then(|key| self.sim.world.get(key))
        else {
            return Vec::new();
        };
        let in_guild = !entity.tong_name.is_empty() || entity.tong_name_id.unwrap_or(0) != 0;
        if !in_guild {
            return Vec::new();
        }
        let mut packets = Vec::with_capacity(10);
        packets.push(C2sNewTongHandler::RefreshBaseInfo);
        for rank_kind in 1..=6 {
            packets.push(C2sNewTongHandler::QueryMemberList {
                rank_kind,
                start_index: 0,
                count: 30,
            });
        }
        packets.push(C2sNewTongHandler::QueryRule);
        packets.push(C2sNewTongHandler::QueryNotice);
        packets.push(C2sNewTongHandler::QueryAllEvents);
        for pkt in &packets {
            self.outbound_packets
                .push(ClientPacket::NewTongHandler(pkt.clone()));
        }
        packets
    }

    /// Loads optional chat filter, chat cost, channel interval, and emote tables from VFS.
    pub fn configure_social_tables_from_vfs(&mut self, vfs: &jx2_vfs::Vfs) {
        if let Ok(bytes) = vfs.read_file(jx2_social::CHAT_SENT_FILTER_PATH) {
            self.chat.load_sent_filter(&bytes);
        }
        if let Ok(bytes) = vfs.read_file(jx2_social::CHAT_COST_INI_PATH) {
            self.chat.load_cost_table(&bytes);
        }
        if let Ok(bytes) = vfs.read_file_by_hash(jx2_social::CHAT_PANEL_LEFT_INI_HASH) {
            self.chat.load_channel_intervals(&bytes);
        }
        let emotion = vfs
            .read_file_by_hash(jx2_social::EMOTION_ACTION_TABLE_HASH)
            .ok();
        let faces = vfs
            .read_file_by_hash(jx2_social::FACE_CATALOG_INI_HASH)
            .ok();
        let gestures = vfs
            .read_file_by_hash(jx2_social::GESTURE_CATALOG_INI_HASH)
            .ok();
        let chat_actions = vfs.read_file_by_hash(jx2_social::CHAT_ACTION_INI_HASH).ok();
        self.emote_catalog = jx2_social::EmoteCatalog::from_table_bytes(
            emotion.as_deref(),
            faces.as_deref(),
            gestures.as_deref(),
            chat_actions.as_deref(),
        );
    }

    /// Returns the loaded emote, face, gesture, and chat-action catalog.
    #[must_use]
    pub fn emote_catalog(&self) -> &jx2_social::EmoteCatalog {
        &self.emote_catalog
    }

    /// Installs or replaces the session's emote catalog (consumed by `TASK-15-42-02`).
    pub fn set_emote_catalog(&mut self, catalog: jx2_social::EmoteCatalog) {
        self.emote_catalog = catalog;
    }

    /// Returns `true` once any `S2C 0x3e` relation packet has been processed in this session.
    #[must_use]
    pub fn has_friend_relation_sync(&self) -> bool {
        self.friends.has_sync()
    }

    /// Revision of the friend list and its local settings.
    #[must_use]
    pub fn friend_relation_epoch(&self) -> u64 {
        self.friends.epoch()
    }

    /// Clears the session's friend list and local blacklist on disconnect.
    pub fn clear_friend_relations(&mut self) {
        self.friends.clear();
    }

    #[must_use]
    pub fn friend_view(&self) -> jx2_social::FriendPanelView {
        self.friends.view()
    }

    pub fn prepare_friend_action(
        &mut self,
        req: &jx2_social::FriendActionRequest,
    ) -> Result<bool, jx2_social::FriendActionError> {
        let local_name = self.local_player_name().map(str::to_owned);
        self.friends.set_local_player_name(local_name);
        if let Some(packet) = self.friends.prepare_action(req)? {
            self.outbound_packets.push(packet);
            Ok(true)
        } else {
            Ok(false)
        }
    }

    pub fn load_blacklist_ini(&mut self, bytes: &[u8]) {
        self.friends.load_blacklist_ini(bytes);
    }

    #[must_use]
    pub fn serialize_blacklist_ini(&self) -> Vec<u8> {
        self.friends.serialize_blacklist_ini()
    }

    /// Returns the pending incoming `S2C 0x52` interactive action request, if any.
    #[must_use]
    pub fn interactive_request_view(&self) -> Option<IncomingInteractiveRequest> {
        self.interactive.pending_request
    }

    /// Returns the full interactive player-action handshake state.
    #[must_use]
    pub fn interactive_state(&self) -> &InteractiveSessionState {
        &self.interactive
    }

    /// Sends an outgoing interactive player action request via `C2S 0x3d` (`C2sInteractiveApply`).
    pub fn apply_interactive_action(&mut self, kind: i8, target_id: u32) -> bool {
        if target_id == 0 {
            return false;
        }
        self.send_interactive_apply(C2sInteractiveApply { kind, target_id });
        true
    }

    /// Accepts (`reply = 1`) or declines (`reply = 0`) the pending `S2C 0x52` request via `C2S 0x3e`.
    pub fn reply_interactive_request(&mut self, accept: bool) -> bool {
        let Some(req) = self.interactive.pending_request.take() else {
            return false;
        };
        self.send_interactive_reply(C2sInteractiveReply {
            reply: u8::from(accept),
            target_id: req.requester_id,
        });
        true
    }

    /// Cancels the pending or active interactive action via `C2S 0x3f` (`C2sInteractiveClean`).
    pub fn cancel_interactive_request(&mut self) -> bool {
        self.interactive.pending_request = None;
        self.interactive.active_pair = None;
        self.send_interactive_clean(C2sInteractiveClean);
        true
    }

    pub(super) fn team_sync_snapshot(&self) -> TeamSyncSnapshot {
        let bound_dw_id =
            self.sim
                .world
                .local_player
                .and_then(|key| match self.sim.world.counterpart_for(key) {
                    CounterpartLookup::Bound(cp) => Some(cp.dw_id),
                    _ => None,
                });
        match (bound_dw_id, self.sim.world.local_team_state()) {
            (
                Some(local_id),
                LocalTeamState::Owned {
                    owner_dw_id,
                    authority,
                    active,
                    leader_id,
                    loot_mode,
                    slots,
                },
            ) if *owner_dw_id == local_id => {
                let slot_dw_ids: [u32; MAX_TEAM_MEMBERS] = std::array::from_fn(|i| slots[i].dw_id);
                let member_count = slot_dw_ids.iter().filter(|&&id| id != 0).count();
                TeamSyncSnapshot {
                    bound_dw_id: Some(local_id),
                    authoritative: *authority == TeamRosterAuthority::Authoritative,
                    active: *active,
                    leader_id: *leader_id,
                    loot_mode: *loot_mode,
                    slot_dw_ids,
                    member_count,
                }
            }
            _ => TeamSyncSnapshot {
                bound_dw_id,
                authoritative: false,
                active: false,
                leader_id: 0,
                loot_mode: 0,
                slot_dw_ids: [0; MAX_TEAM_MEMBERS],
                member_count: 0,
            },
        }
    }

    pub(super) fn apply_party_team_sync_event(
        &mut self,
        ev: &S2cTeamSyncEvent,
        pre: &TeamSyncSnapshot,
        post: &TeamSyncSnapshot,
    ) {
        let Some(local_dw_id) = post.bound_dw_id else {
            return;
        };
        let same_bound_owner = pre.bound_dw_id == Some(local_dw_id);
        let should_apply = match ev {
            S2cTeamSyncEvent::CreateTeam => {
                same_bound_owner && !pre.active && post.active && post.authoritative
            }
            S2cTeamSyncEvent::DisbandTeam => {
                same_bound_owner
                    && (pre.active || pre.member_count > 0 || !pre.authoritative)
                    && !post.active
                    && post.authoritative
            }
            S2cTeamSyncEvent::AddMember { member_dw_id, .. } => {
                same_bound_owner
                    && pre.authoritative
                    && pre.active
                    && post.authoritative
                    && post.active
                    && *member_dw_id != 0
                    && !pre.slot_dw_ids.contains(member_dw_id)
                    && post.slot_dw_ids.contains(member_dw_id)
            }
            S2cTeamSyncEvent::RemoveMember { .. } => {
                same_bound_owner
                    && pre.authoritative
                    && pre.active
                    && (post.active != pre.active
                        || post.leader_id != pre.leader_id
                        || post.slot_dw_ids != pre.slot_dw_ids)
            }
            S2cTeamSyncEvent::FullSnapshot { .. } => {
                same_bound_owner
                    && post.active
                    && (!pre.active
                        || !pre.authoritative
                        || post.leader_id != pre.leader_id
                        || post.loot_mode != pre.loot_mode
                        || post.slot_dw_ids != pre.slot_dw_ids)
            }
            S2cTeamSyncEvent::LeaderChanged { .. } => {
                same_bound_owner
                    && pre.authoritative
                    && post.authoritative
                    && post.active
                    && post.leader_id != pre.leader_id
            }
            S2cTeamSyncEvent::LootModeSync { .. } => {
                same_bound_owner
                    && pre.authoritative
                    && post.authoritative
                    && post.active
                    && post.loot_mode != pre.loot_mode
            }
            S2cTeamSyncEvent::ApplyReceived { .. } => {
                post.authoritative
                    && post.active
                    && post.member_count > 0
                    && post.leader_id == local_dw_id
            }
            S2cTeamSyncEvent::InviteReceived { .. }
            | S2cTeamSyncEvent::JoinedNotice { .. }
            | S2cTeamSyncEvent::RejectedNoticeA { .. }
            | S2cTeamSyncEvent::RejectedNoticeB { .. } => true,
            S2cTeamSyncEvent::MemberAttrSync { .. } => {
                same_bound_owner && post.authoritative && post.active
            }
            S2cTeamSyncEvent::MemberPosSync { .. } => false,
        };
        if should_apply {
            self.party
                .on_team_sync_event_at(ev, local_dw_id, self.session_clock_ms);
            if matches!(ev, S2cTeamSyncEvent::RemoveMember { .. })
                && (!post.active || post.member_count == 0)
            {
                self.party.clear_applies();
            }
        }
    }
}
