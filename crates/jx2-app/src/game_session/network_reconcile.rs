use super::*;

pub(super) enum EconomyResetMode {
    ItemSessionReset,
    SyncWorld,
    RoleSwitch { has_new_role: bool },
}

pub(super) struct PrePacketSnapshot {
    prev_local_dw_id: Option<u32>,
    prev_riding: Option<bool>,
    prev_local_dead: bool,
    prev_local_stall_state: Option<u8>,
    watched_seller_id: Option<u32>,
    prev_watched_seller_stall_state: Option<u8>,
    prev_default_normal: u16,
    prev_effective_roster: Option<jx2_combat::LocalSkillRoster>,
}

impl GameSession {
    pub(super) fn pre_packet_snapshot(&self, packet: &ServerPacket) -> PrePacketSnapshot {
        let prev_local_dw_id = self.local_player_dw_id();
        let prev_riding = self.local_player_riding();
        let prev_local_dead = self.is_local_player_dead();
        let prev_local_stall_state = self.local_player_stall_state();
        let watched_seller_id = self.buyer_stall.watched_seller_dw_id();
        let prev_watched_seller_stall_state =
            watched_seller_id.and_then(|id| self.sim.world.entity_stall_state(id));
        let prev_default_normal = self.default_normal_attack_skill();
        let prev_effective_roster = match packet {
            ServerPacket::ItemSync(_)
            | ServerPacket::ItemMoved(_)
            | ServerPacket::ItemRemove(_)
            | ServerPacket::IdentifyItemSync(_)
            | ServerPacket::PlayerAttrSync(_)
            | ServerPacket::PlayerNormalSync(_)
            | ServerPacket::NpcTagValueSync(_)
            | ServerPacket::PlayerRebornSync(_) => true,
            ServerPacket::SyncTaskValue(p) => p.task_id == 0x602,
            ServerPacket::NpcNormalSync(p) => self.local_player_dw_id() == Some(p.id),
            _ => false,
        }
        .then(|| self.effective_skill_roster());
        PrePacketSnapshot {
            prev_local_dw_id,
            prev_riding,
            prev_local_dead,
            prev_local_stall_state,
            watched_seller_id,
            prev_watched_seller_stall_state,
            prev_default_normal,
            prev_effective_roster,
        }
    }

    pub(super) fn close_or_reset_economy_panels(&mut self, mode: EconomyResetMode) {
        match mode {
            EconomyResetMode::ItemSessionReset => {
                self.seller_stall.reset();
                self.buyer_stall.reset();
                self.storage.close_local();
                self.shops.shop.close_local();
                self.shops.equip_shop.close_local();
                self.shops.ib_shop.reset();
                self.clear_stall_packets();
                self.clear_storage_packets();
                self.clear_shop_packets();
            }
            EconomyResetMode::SyncWorld => {
                self.clear_buyer_stall_room();
                self.buyer_stall.reset();
                self.seller_stall.on_local_stall_state_changed(0);
                self.storage.close_local();
                self.shops.shop.close_local();
                self.shops.equip_shop.close_local();
                self.shops.ib_shop.close_local();
                self.clear_stall_packets();
                self.clear_storage_packets();
                self.clear_shop_packets();
                self.trade.reset();
                self.clear_trade_rooms();
                self.outbound_packets
                    .retain(|pkt| !matches!(pkt, ClientPacket::Trade(_)));
            }
            EconomyResetMode::RoleSwitch { has_new_role } => {
                self.trade.reset();
                self.clear_trade_rooms();
                if has_new_role {
                    self.cancel_automove();
                    self.seller_stall.reset();
                    self.clear_stall_rooms();
                    self.storage.reset();
                    self.storage_owner_dw_id = None;
                    self.shops.shop.reset();
                    self.shops.equip_shop.reset();
                    self.shops.ib_shop.reset();
                } else {
                    self.seller_stall.on_local_stall_state_changed(0);
                    self.clear_buyer_stall_room();
                    self.storage.close_local();
                    self.shops.shop.close_local();
                    self.shops.equip_shop.close_local();
                    self.shops.ib_shop.close_local();
                }
                self.buyer_stall.reset();
                self.reset_parity_state();
                self.clear_stall_packets();
                self.clear_storage_packets();
                self.clear_shop_packets();
                self.outbound_packets
                    .retain(|pkt| !matches!(pkt, ClientPacket::Trade(_)));
            }
        }
    }

    pub(super) fn reconcile_post_packet_state(
        &mut self,
        packet: &ServerPacket,
        before: PrePacketSnapshot,
    ) {
        let PrePacketSnapshot {
            prev_local_dw_id,
            prev_riding,
            prev_local_dead,
            prev_local_stall_state,
            watched_seller_id,
            prev_watched_seller_stall_state,
            prev_default_normal,
            prev_effective_roster,
        } = before;
        if matches!(packet, ServerPacket::PlayerAttrSync(_)) {
            self.try_auto_select_default_skill();
        }
        for momentum in self.sim.world.drain_momentum_notifications() {
            self.parity_events
                .parity_s2c_events
                .push_back(ParityS2cEvent::MomentumChanged(momentum));
        }
        self.sync_left_skill_after_weapon_change(prev_default_normal);
        if let Some(prev_roster) = prev_effective_roster {
            if prev_roster != self.effective_skill_roster() {
                self.reconcile_skill_selections();
            }
        }
        if let Some(after_riding) = self.local_player_riding() {
            if prev_riding != Some(after_riding) {
                self.mount_channel = None;
            }
        }

        let after_local_dw_id = self.local_player_dw_id();
        if matches!(packet, ServerPacket::PlayerNormalSync(_)) {
            if let Some(owner_dw_id) = self.items.as_ref().map(|session| session.owner_dw_id) {
                if owner_dw_id != after_local_dw_id {
                    self.reset_item_session();
                    self.seller_stall.reset();
                    self.buyer_stall.reset();
                    self.clear_stall_packets();
                }
                if let Some(session) = self.items.as_mut() {
                    session.owner_dw_id = after_local_dw_id;
                }
            }
        }
        if let Some(prev_dw_id) = prev_local_dw_id {
            if after_local_dw_id != Some(prev_dw_id) {
                self.reset_session_combat_state();
                self.pending_talk_npc_id = None;
                self.npc_dialog.clear_all();
                self.common_input = None;
                self.quest_subsystems.quest.clear();
                self.chat.clear();
                self.news_marquee.reset();
                self.friends.clear();
                self.mail.clear();
                self.clear_master_prentice();
                self.interactive.reset();
                self.party.reset();
                self.guild.reset();
                self.guild_base_refresh_epoch = 0;
                self.guild_box_open = false;
                self.silver.reset();
                self.close_or_reset_economy_panels(EconomyResetMode::RoleSwitch {
                    has_new_role: after_local_dw_id.is_some(),
                });
            }
        }
        if let ServerPacket::PlayerNormalSync(p) = packet {
            if after_local_dw_id == Some(p.player_id) {
                self.silver.set_initial(p.bag_silver, p.storage_silver);
                self.shops.shop.close_local();
                self.shops.equip_shop.close_local();
                self.guild_box_open = false;
                if self.storage_owner_dw_id != Some(p.player_id) {
                    self.storage.reset();
                    self.storage_owner_dw_id = Some(p.player_id);
                    self.outbound_packets
                        .push(ClientPacket::BoxOperation(Box::new(
                            C2sBoxOperation::query(),
                        )));
                } else {
                    self.storage.close_local();
                }
                if let Some(entity) = self
                    .sim
                    .world
                    .local_player
                    .and_then(|k| self.sim.world.get(k))
                {
                    if !entity.name.is_empty() {
                        self.chat.set_local_player_name(Some(entity.name.clone()));
                    } else if !p.name.is_empty() {
                        self.chat.set_local_player_name(Some(p.name.clone()));
                    }
                    self.party.set_reject_invites(
                        (entity.entity_flags & NPC_FLAG_REJECT_PARTY_INVITES) != 0,
                    );
                    self.party
                        .set_team_flag_0x40((entity.entity_flags & NPC_FLAG_TEAM_FLAG_0X40) != 0);
                } else if !p.name.is_empty() {
                    self.chat.set_local_player_name(Some(p.name.clone()));
                }
                if self.cross_map_nav.pending_cross_map_resume.is_some() {
                    if self
                        .cross_map_nav
                        .cross_map_owner_dw_id
                        .is_some_and(|owner| after_local_dw_id != Some(owner))
                    {
                        self.cancel_automove();
                    } else {
                        self.try_resume_cross_map_after_sync();
                    }
                }
            }
        }
        let after_local_stall_state = self.local_player_stall_state();
        if after_local_stall_state != prev_local_stall_state {
            if let Some(state) = after_local_stall_state {
                self.seller_stall.on_local_stall_state_changed(state);
                if state != 0 && matches!(self.trade.stage(), TradeStage::InvitePrompt { .. }) {
                    if let Ok(decline) = self.trade.reply_invite(false, true) {
                        self.outbound_packets
                            .push(ClientPacket::Trade(C2sTradeCmd::ReplyStart(decline)));
                    }
                }
            }
        }
        if let Some(seller_dw_id) = watched_seller_id {
            if !matches!(packet, ServerPacket::SyncWorld(_)) {
                let after_seller_stall_state = self.sim.world.entity_stall_state(seller_dw_id);
                let closed_by_sync = after_seller_stall_state == Some(0)
                    && (prev_watched_seller_stall_state != Some(0)
                        || matches!(packet, ServerPacket::NpcMinSync(p) if p.id == seller_dw_id)
                        || matches!(packet, ServerPacket::NpcPosMinSync(p) if p.id == seller_dw_id));
                let despawned =
                    after_seller_stall_state.is_none() && prev_watched_seller_stall_state.is_some();
                if (closed_by_sync || despawned)
                    && self
                        .buyer_stall
                        .on_seller_stall_state_changed(seller_dw_id, 0)
                {
                    self.clear_buyer_stall_room();
                }
            }
        }
        if !prev_local_dead && self.is_local_player_dead() {
            self.mount_channel = None;
            self.pending_pickup_obj_id = None;
            self.pending_chase_attack = None;
            self.follow_target_dw_id = None;
            self.cancel_automove();
            self.npc_dialog.clear_all();
            self.common_input = None;
        }
        if matches!(
            packet,
            ServerPacket::SyncWorld(_)
                | ServerPacket::SyncTaskValue(_)
                | ServerPacket::GTaskStateSync(_)
                | ServerPacket::PlayerNormalSync(_)
                | ServerPacket::NpcNormalSync(_)
                | ServerPacket::NpcSyncWithoutPos(_)
                | ServerPacket::NpcDeathSync(_)
                | ServerPacket::NpcCommandSync(_)
                | ServerPacket::NpcTagValueSync(_)
                | ServerPacket::BagSilverSync(_)
                | ServerPacket::ExchangeMoney(_)
                | ServerPacket::PlayerAttrSync(_)
        ) {
            self.sync_npc_quest_markers();
        }
        self.sync_reconciler_events();
    }
}
