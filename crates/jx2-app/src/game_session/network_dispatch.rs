use super::network_reconcile::EconomyResetMode;
use super::*;

/// Subscribe order sent after `C2S 0x22` (docs/evidence/live-protocol-and-movement-audit.md P-1).
const DEFAULT_CHANNEL_SUBSCRIPTIONS: [&str; 38] = [
    "Cận",
    "Thế giới",
    "GM",
    "Thành",
    "Bang hội",
    "Custom",
    "Thôn trang",
    "tài nguyên",
    "Pháo đài",
    "Chiến trường",
    "Thôn trang",
    "Thôn trang",
    "tài nguyên",
    "tài nguyên",
    "Pháo đài",
    "Pháo đài",
    "Chiến trường",
    "Chiến trường",
    "Tống",
    "Liêu",
    "Kết hôn",
    "Tuyền Châu",
    "Thành Đô",
    "Tương Dương",
    "Phe công",
    "Phe thủ_",
    "Phe công",
    "Phe thủ_",
    "Phe công",
    "Phe thủ_",
    "Chiến trường",
    "Chiến trường",
    "Chiến trường",
    "Tống",
    "Liêu",
    "Đại Lý",
    "Thổ Phồn",
    "Tây Hạ",
];
/// `param` of every `C2S 0x71 sub=6` in the pcap (frames #49..#51 zero-based).
const CHANNEL_COST_TOGGLE_PARAM: u32 = 1;

/// Summary returned by [`GameSession::feed_tcp_frame`] after splitting and dispatching
/// a stripped `Standard4` GameServer S2C TCP frame.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TcpFrameSummary {
    pub packets_split: usize,
    pub packets_handled: usize,
    pub packets_failed: usize,
    pub saw_sync_end: bool,
    pub unconsumed_bytes: usize,
}

/// Formatted `S2C 0x66` (`SystemMessageParam`) notification queued for UI listeners.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SystemMessageEvent {
    pub param: i16,
    pub text: String,
}

/// Audio event queued from `S2C 0x28` `msg_type 6/7` or `DoScript` `PlaySound`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShowChatAudioEvent {
    PlayMusic { path: String, looped: bool },
    PlaySound { path: String },
}

fn format_system_message_param(param: i16, raw_text: &str) -> String {
    let cleaned = strip_color_tags(raw_text);
    if cleaned.contains("%d") {
        cleaned.replacen("%d", &param.to_string(), 1)
    } else if cleaned.contains("%u") {
        cleaned.replacen("%u", &(param as u16).to_string(), 1)
    } else if cleaned.contains("%s") {
        cleaned.replacen("%s", &param.to_string(), 1)
    } else {
        cleaned
    }
}

fn resolve_show_chat_text(table: &StringResourceTable, p: &S2cPlayerShowChat) -> Option<String> {
    let raw_text = if p.flag1 != 0 {
        let raw = jx2_data::utf8_to_tcvn3(&p.msg);
        if raw.is_empty() {
            return None;
        }
        let mut buf = [0u8; 4];
        let n = raw.len().min(4);
        buf[..n].copy_from_slice(&raw[..n]);
        let id = u32::from_le_bytes(buf);
        u16::try_from(id)
            .ok()
            .and_then(|k| table.get(k))?
            .to_owned()
    } else if p.reserved > 0 {
        let bytes = jx2_data::utf8_to_tcvn3(&p.msg);
        let len = (p.reserved as usize).min(510).min(bytes.len());
        let decoded = jx2_data::tcvn3_to_utf8(&bytes[..len]);
        decoded.split('\0').next().unwrap_or_default().to_owned()
    } else {
        p.msg.split('\0').next().unwrap_or_default().to_owned()
    };
    Some(strip_color_tags(&raw_text))
}

fn combat_hp_sync_wire(packet: &ServerPacket) -> Option<(u8, u32, u8, bool)> {
    match packet {
        ServerPacket::NpcPosMinSync(p) => {
            Some((packet.opcode(), p.id, p.position.life_percent, true))
        }
        ServerPacket::NpcMinSync(p) => Some((packet.opcode(), p.id, p.life_percent, true)),
        ServerPacket::NpcMedSync(p) => Some((packet.opcode(), p.id, p.life_percent, false)),
        ServerPacket::NpcSyncWithoutPos(p) => Some((packet.opcode(), p.id, p.life_percent, false)),
        _ => None,
    }
}

impl GameSession {
    /// Drains queued `S2C 0x28` `msg_type 6/7` and `DoScript` audio events (public API for `FEAT-15` / `jx2-screens` audio wiring).
    pub fn drain_audio_effects(&mut self) -> Vec<ShowChatAudioEvent> {
        self.parity_events.pending_audio_effects.drain(..).collect()
    }

    /// Drains queued non-`EquipShop` `S2C 0x28/08` `DoScriptAction`s (consumed by `TASK-15-31-01` in `host.rs`).
    pub fn drain_do_script_actions(&mut self) -> Vec<DoScriptAction> {
        self.parity_events
            .pending_do_script_actions
            .drain(..)
            .collect()
    }

    fn apply_do_script(&mut self, script: &str) {
        let Some(action) = parse_do_script_command(script) else {
            return;
        };
        match action {
            DoScriptAction::OpenEquipShop { shop_id, title } => {
                self.npc_dialog.clear_all();
                self.shops.shop.close_local();
                self.storage.close_local();
                self.shops.equip_shop.open(shop_id, title);
            }
            DoScriptAction::PlaySound { sound_id } => {
                self.parity_events
                    .pending_audio_effects
                    .push_back(ShowChatAudioEvent::PlaySound { path: sound_id });
            }
            DoScriptAction::SystemMessage { text } => {
                let clean = strip_color_tags(&text);
                if !clean.trim().is_empty() {
                    self.chat.push_system_message(clean);
                }
            }
            other => {
                self.parity_events
                    .pending_do_script_actions
                    .push_back(other);
            }
        }
    }

    /// Splits a stripped `Standard4` GameServer S2C TCP burst frame into subpackets and feeds
    /// each subpacket through [`Self::feed_network_frame`].
    /// See `docs/evidence/gameserver-s2c-demux-and-handshake.md`.
    pub fn feed_tcp_frame(&mut self, frame: &[u8]) -> TcpFrameSummary {
        let split = jx2_protocol::split_s2c_tcp_frame(frame);
        let unconsumed_bytes = frame.len().saturating_sub(split.unconsumed_offset);
        match split.error {
            Some(jx2_protocol::ProtocolError::UnknownS2cOpcode(opcode)) => {
                self.warn_unknown_s2c(opcode, unconsumed_bytes);
            }
            Some(err) => tracing::warn!(
                unconsumed = unconsumed_bytes,
                error = ?err,
                "S2C TCP burst split error"
            ),
            None => {}
        }

        let mut summary = TcpFrameSummary {
            packets_split: split.packets.len(),
            unconsumed_bytes,
            ..TcpFrameSummary::default()
        };

        for pkt in split.packets {
            if pkt.first() == Some(&0x21) {
                summary.saw_sync_end = true;
            }
            match self.feed_network_frame_inner(pkt) {
                Ok(_) => summary.packets_handled += 1,
                Err(err) => {
                    summary.packets_failed += 1;
                    tracing::warn!(
                        opcode = pkt.first().copied(),
                        len = pkt.len(),
                        error = ?err,
                        "S2C subpacket decode error"
                    );
                }
            }
        }

        summary
    }

    /// Decodes one S2C frame, routes QuickBar, quest (`SyncTaskValue`, `GTaskStateSync`), chat
    /// (`ChatChannel`, `DynChannelSync`, `NewTongHandler`), and configured item updates, forwards
    /// world packets to `WorldSimulation::apply_decoded_server_packet`, resets combat, item,
    /// quest, and chat session state on role transitions, and applies visual position reconciliation
    /// events.
    pub fn feed_network_frame(&mut self, frame: &[u8]) -> bool {
        self.feed_network_frame_inner(frame).unwrap_or(false)
    }

    fn warn_unknown_s2c(&mut self, opcode: u8, len: usize) {
        if self.warned_unknown_s2c.insert(opcode) {
            tracing::warn!(
                opcode = format_args!("{opcode:#04x}"),
                len,
                "S2C opcode has no parser"
            );
        }
    }

    // Traffic stays at debug; transitions are info; an unparsed opcode warns once per session.
    fn trace_s2c_packet(&mut self, packet: &ServerPacket, frame_len: usize) {
        match packet {
            ServerPacket::RawUnknown { opcode, payload } => {
                self.warn_unknown_s2c(*opcode, payload.len() + 1);
            }
            ServerPacket::SyncWorld(p) => tracing::info!(
                subworld_id = p.subworld_id,
                region_id = p.region_id,
                "S2C SyncWorld"
            ),
            ServerPacket::SyncEnd => tracing::info!(
                learned_skills = self.sim.world.local_skills.learned_levels().count(),
                "S2C SyncEnd"
            ),
            ServerPacket::OpenUiSync(p) => {
                tracing::info!(ui_id = p.ui_id, param = p.param, "S2C OpenUiSync")
            }
            ServerPacket::ItemMoveRejected(_) => tracing::warn!("S2C ItemMoveRejected"),
            other => tracing::debug!(opcode = other.opcode(), len = frame_len, "S2C packet"),
        }
    }

    fn feed_network_frame_inner(
        &mut self,
        frame: &[u8],
    ) -> Result<bool, jx2_protocol::ProtocolError> {
        let packet = match self.sim.dispatcher.decode_s2c(frame) {
            Ok(packet) => packet,
            Err(err) => {
                self.sync_reconciler_events();
                return Err(err);
            }
        };
        self.trace_s2c_packet(&packet, frame.len());
        let before = self.pre_packet_snapshot(&packet);
        let hp_sync_before = if tracing::enabled!(target: "jx2::combat_trace", tracing::Level::DEBUG)
        {
            combat_hp_sync_wire(&packet)
                .filter(|&(_, target_id, _, skips_local_life)| {
                    !skips_local_life || self.local_player_dw_id() != Some(target_id)
                })
                .map(|(opcode, target_id, wire_life_percent, _)| {
                    let world = &self.sim.world;
                    let prev_life_percent = world
                        .get_by_dw_id(target_id)
                        .and_then(|key| world.get(key))
                        .map(|entity| entity.life_percent);
                    (
                        opcode,
                        target_id,
                        prev_life_percent,
                        wire_life_percent,
                        self.sim.sync.stats.updated,
                    )
                })
        } else {
            None
        };
        let applied = self.dispatch_s2c_packet(&packet, frame);
        self.reconcile_post_packet_state(&packet, before);
        if let Some((opcode, target_id, prev_life_percent, wire_life_percent, _)) = hp_sync_before
            .filter(|&(_, _, _, _, updated_before)| {
                applied && self.sim.sync.stats.updated > updated_before
            })
        {
            let world = &self.sim.world;
            if let Some(entity) = world.get_by_dw_id(target_id).and_then(|key| world.get(key)) {
                tracing::debug!(
                    target: "jx2::combat_trace",
                    opcode = format_args!("{opcode:#04x}"),
                    tick = world.current_tick,
                    target_id,
                    prev_life_percent = ?prev_life_percent,
                    wire_life_percent,
                    applied_life_percent = entity.life_percent,
                    "combat_hp_sync"
                );
            }
        }
        Ok(applied)
    }

    fn dispatch_s2c_packet(&mut self, packet: &ServerPacket, frame: &[u8]) -> bool {
        match packet {
            ServerPacket::SyncEnd => {
                // Single owner of C2S 0x22 handshake reply (docs/evidence/gameserver-s2c-demux-and-handshake.md §4).
                self.sync_end_received = true;
                self.outbound_packets.push(ClientPacket::SyncEnd);
                self.outbound_packets
                    .extend(DEFAULT_CHANNEL_SUBSCRIPTIONS.iter().map(|name| {
                        ClientPacket::ExtendChat(C2sExtendChat::SubscribeChannel {
                            channel_name: (*name).to_string(),
                        })
                    }));
            }
            ServerPacket::SyncTime {
                client_tick,
                server_tick,
            } => {
                self.last_sync_time_tick = Some(*client_tick);
                self.server_tick = Some(*server_tick);
            }
            ServerPacket::SyncFrame { frame } => {
                self.server_frame = Some(*frame);
            }
            ServerPacket::QuickBarSync(p) => {
                self.handle_quickbar_sync(*p);
            }
            ServerPacket::ItemSync(p) if self.items.is_some() => {
                self.handle_item_sync(frame, p);
            }
            ServerPacket::ItemMoved(p) if self.items.is_some() => {
                self.handle_item_moved(*p);
            }
            ServerPacket::ItemCountSync(p) if self.items.is_some() => {
                self.handle_item_count_sync(*p);
            }
            ServerPacket::ItemDurabilitySync(p) if self.items.is_some() => {
                self.handle_item_durability_sync(*p);
            }
            ServerPacket::ItemRemove(p) if self.items.is_some() => {
                self.handle_item_remove(*p);
            }
            ServerPacket::ItemMoveRejected(_) if self.items.is_some() => {
                let continue_sort = if let Some(session) = self.items.as_mut() {
                    session.pending_move = None;
                    if let Some(sort) = session.active_sort.as_mut() {
                        // Legacy `0x004e827e` clears only the wait flag; skip rejected step and continue.
                        sort.in_flight = None;
                        true
                    } else {
                        false
                    }
                } else {
                    false
                };
                if continue_sort {
                    self.dispatch_next_bag_sort_step();
                }
            }
            ServerPacket::ItemSessionReset(_) if self.items.is_some() => {
                self.close_or_reset_economy_panels(EconomyResetMode::ItemSessionReset);
                self.reset_item_session();
                return self.sim.apply_decoded_server_packet(packet);
            }
            ServerPacket::ObjRemove(p) => {
                if self.pending_pickup_obj_id == Some(p.obj_id) {
                    self.pending_pickup_obj_id = None;
                }
                return self.sim.apply_decoded_server_packet(packet);
            }
            ServerPacket::NpcRemoveSync(p) => {
                if self
                    .pending_chase_attack
                    .is_some_and(|chase| chase.target_dw_id == p.id)
                {
                    self.pending_chase_attack = None;
                }
                if self.follow_target_dw_id == Some(p.id) {
                    self.follow_target_dw_id = None;
                }
                return self.sim.apply_decoded_server_packet(packet);
            }
            ServerPacket::NpcDeathSync(p) => {
                if self.local_player_dw_id() == Some(p.id) {
                    self.mount_channel = None;
                }
                if self
                    .pending_chase_attack
                    .is_some_and(|chase| chase.target_dw_id == p.id)
                {
                    self.pending_chase_attack = None;
                }
                if self.follow_target_dw_id == Some(p.id) {
                    self.follow_target_dw_id = None;
                }
                return self.sim.apply_decoded_server_packet(packet);
            }
            ServerPacket::SyncWorld(p) => {
                return self.on_sync_world(packet, u16::try_from(p.subworld_id).ok());
            }
            ServerPacket::PlayerShowChat(p) => return self.on_player_show_chat(packet, p),
            // S2C 0x7a is BattleReportSync (`CDC 0x7c` -> `KUiBattle`), never EquipShop;
            // see docs/evidence/server-driven-ui-and-s2c-multiplexers.md §1.
            ServerPacket::BattleReportSync(p) => {
                self.parity_events
                    .parity_s2c_events
                    .push_back(ParityS2cEvent::BattleReportSync(p.clone()));
            }
            ServerPacket::DoScript(p) => {
                let mut payload = jx2_data::utf8_to_tcvn3(&p.script);
                payload.push(0);
                self.parity_events
                    .parity_s2c_events
                    .push_back(ParityS2cEvent::BattleReportSync(S2cBattleReportSync::new(
                        payload,
                    )));
            }
            ServerPacket::CountDownDialog(p) => {
                self.npc_dialog.on_countdown_dialog(p);
                self.countdown_tick_ms_rem = 0;
            }
            ServerPacket::CommonInputPrompt(p) => {
                self.common_input = Some(CommonInputView::from_packet(p));
            }
            ServerPacket::SyncTaskValue(p) => {
                self.quest_subsystems
                    .quest
                    .set_task_value(p.task_id, p.value);
                self.sim.world.apply_meridian_task(p.task_id, p.value);
                self.sim.world.apply_fair_task(p.task_id, p.value);
                if p.task_id == 0x602 {
                    self.sim.world.set_local_task_0x602(p.value);
                }
            }
            ServerPacket::FriendRelationSync(p) => {
                self.friends.apply_friend_relation_sync(p);
                self.parity_events
                    .parity_s2c_events
                    .push_back(ParityS2cEvent::FriendRelationSync(p.clone()));
            }
            ServerPacket::MailOperation(p) => {
                if let Some(ev) = jx2_social::S2cMailEvent::from_wire(p) {
                    self.mail.apply_mail_event(&ev);
                }
                self.parity_events
                    .parity_s2c_events
                    .push_back(ParityS2cEvent::MailOperation(p.clone()));
            }
            ServerPacket::MasterPrenticeSync(p) => {
                let local_name = self.local_player_name().map(str::to_owned);
                let state = self
                    .master_prentice_session
                    .master_prentice
                    .get_or_insert_with(MasterPrenticeState::default);
                let prev_ctrl = state.control_refresh_count;
                state.apply_packet(p, local_name.as_deref());
                if state.control_refresh_count != prev_ctrl {
                    self.master_prentice_session.master_prentice_control_epoch = self
                        .master_prentice_session
                        .master_prentice_control_epoch
                        .wrapping_add(1);
                }
                self.master_prentice_session.master_prentice_epoch = self
                    .master_prentice_session
                    .master_prentice_epoch
                    .wrapping_add(1);
            }
            ServerPacket::GTaskStateSync(p) => {
                self.quest_subsystems
                    .quest
                    .set_gtask_state(p.category, p.slot_id, p.state_flag);
                if p.state_flag == 0 {
                    self.quest_subsystems
                        .quest
                        .prune_unmatched_progress(&self.quest_subsystems.quest_catalog);
                }
            }
            ServerPacket::TaskProgressText(p) => {
                if p.msg_id == S2cTaskProgressText::QUEST_PROGRESS_MSG_ID {
                    self.quest_subsystems.quest.update_progress_text(&p.text);
                }
                self.push_resolved_system_message(p.msg_id, &[&p.text]);
            }
            ServerPacket::TaskProgressPacked(p) => {
                if p.msg_id == S2cTaskProgressPacked::QUEST_PROGRESS_MSG_ID {
                    self.quest_subsystems.quest.update_target_progress(
                        &p.target_name,
                        p.cur_val,
                        p.max_val,
                    );
                }
                self.push_resolved_system_message(
                    p.msg_id,
                    &[&format!("{} {}/{}", p.target_name, p.cur_val, p.max_val)],
                );
            }
            ServerPacket::ChatChannel(p) => self.on_chat_channel(p),
            ServerPacket::DynChannelSync(p) => {
                self.chat.apply_dyn_channel(p);
            }
            ServerPacket::NewTongHandler(p) => self.on_new_tong_handler(p),
            ServerPacket::TeamSync(p) => {
                let pre = self.team_sync_snapshot();
                let applied = self.sim.apply_decoded_server_packet(packet);
                let post = self.team_sync_snapshot();
                if let Ok(ev) = p.decode_event() {
                    self.apply_party_team_sync_event(&ev, &pre, &post);
                }
                return applied;
            }
            ServerPacket::BagSilverSync(p) => {
                let _ = self.silver.set_bag_silver(p.new_bag_silver);
                self.buyer_stall.on_buy_commit_or_resync();
            }
            ServerPacket::StorageSilverSync(p) => {
                let _ = self.silver.set_storage_silver(p.new_storage_silver);
            }
            ServerPacket::ExchangeMoney(p) => {
                let _ = self.silver.apply_exchange(p.src_room, p.dst_room, p.amount);
            }
            ServerPacket::StallAdvSync(p) => {
                self.sim
                    .world
                    .set_entity_stall_banner(p.npc_dw_id, p.adv.clone());
                if self.local_player_dw_id() == Some(p.npc_dw_id) {
                    self.seller_stall.on_banner_synced(p.adv.clone());
                }
                self.buyer_stall.on_banner_updated(p.npc_dw_id, &p.adv);
            }
            ServerPacket::StallRestoreSync(p) => {
                self.seller_stall.apply_restore(p.adv.clone(), &p.items);
                if let Some(local_dw_id) = self.local_player_dw_id() {
                    self.sim
                        .world
                        .set_entity_stall_banner(local_dw_id, p.adv.clone());
                }
                self.sync_room7_prices_from_seller_stall();
            }
            ServerPacket::OpenUiSync(p) => {
                if p.ui_id == S2cOpenUiSync::UI_ID_STALL && p.param == 0x0001 {
                    let banner = self
                        .buyer_stall
                        .watched_seller_dw_id()
                        .and_then(|id| self.sim.world.entity_stall_banner(id))
                        .unwrap_or_default()
                        .to_owned();
                    self.buyer_stall.on_open_ui_stall(banner);
                } else if p.ui_id == S2cOpenUiSync::UI_ID_SKILL {
                    match p.param {
                        0 => {
                            self.pending_skill_ui_sync = Some(PendingSkillUiCommand::Close);
                        }
                        1 => {
                            self.pending_skill_ui_sync =
                                Some(PendingSkillUiCommand::Open { learn_mode: false });
                        }
                        2 => {
                            self.pending_skill_ui_sync =
                                Some(PendingSkillUiCommand::Open { learn_mode: true });
                        }
                        _ => {}
                    }
                }
                self.parity_events.pending_open_ui.push_back(*p);
            }
            ServerPacket::LifeSkillSync(p) => {
                self.life_skills.apply_sync(*p);
            }
            ServerPacket::LifeSkillRecipeAdd(p) => {
                self.life_skills.add_recipe(p.recipe_id);
            }
            ServerPacket::LifeSkillRecipeRemove(p) => {
                self.life_skills.remove_recipe(p.recipe_id);
            }
            ServerPacket::LifeSkillLearnSync(p) => {
                self.life_skills.apply_learn(p.skill_type, p.skill_id);
            }
            ServerPacket::LifeSkillUpdateSync(p) => {
                self.life_skills
                    .apply_exp_update(p.skill_type, p.skill_id, p.exp_or_val);
            }
            ServerPacket::LifeSkillNotifySync(p) => {
                self.life_skills.apply_notify(p.p1, p.p2);
            }
            ServerPacket::BookPracticeSync(p) => {
                self.handle_book_practice_sync(p.item_id);
            }
            ServerPacket::OpenSaleSync(p) => {
                let valid_shop = self
                    .shops
                    .shop_catalog
                    .as_ref()
                    .is_none_or(|catalog| usize::from(p.shop_id) < catalog.shop_count());
                if valid_shop {
                    self.close_npc_dialog_local();
                    self.storage.close_local();
                    self.shops.equip_shop.close_local();
                    self.shops.shop.on_open_sale(p.shop_id, p.price_rate);
                }
            }
            ServerPacket::IdentifyItemSync(p) => {
                self.handle_identify_item_sync(*p);
            }
            ServerPacket::OpenStoreBoxSync(p) => {
                self.close_npc_dialog_local();
                self.shops.shop.close_local();
                self.shops.equip_shop.close_local();
                self.storage.on_open_store_box(p.box_state);
            }
            ServerPacket::BoxOperationSync(p) => {
                self.storage
                    .on_box_operation_sync(p.op_code, p.box_state, p.result_code);
            }
            ServerPacket::TradeApplySync(p) => {
                let requester_name = self.entity_display_name(p.requester_dw_id);
                let is_busy = self.is_local_player_trade_busy();
                if let Some(auto_decline) =
                    self.trade
                        .on_trade_apply(p.requester_dw_id, requester_name, is_busy)
                {
                    self.outbound_packets
                        .push(ClientPacket::Trade(C2sTradeCmd::ReplyStart(auto_decline)));
                }
            }
            ServerPacket::TradeStartSync(p) => {
                self.clear_trade_rooms();
                let partner_name = if p.partner_level_or_zero != 0 {
                    self.entity_display_name(p.partner_dw_id)
                } else {
                    String::new()
                };
                self.trade.on_trade_start(
                    p.partner_level_or_zero,
                    p.partner_dw_id,
                    partner_name,
                    self.session_clock_ms,
                );
                // TODO(FEAT-17-11-01): populate caps once S2C balance sync (U-1) is verified.
                self.trade.set_extra_currency_balances(None, None, None);
            }
            ServerPacket::TradeMoneySync(p) => {
                self.trade
                    .on_partner_money_changed(p.partner_silver, self.session_clock_ms);
            }
            ServerPacket::TradeStateSync(p) => {
                if self.trade.on_trade_state(p.state, self.session_clock_ms) {
                    self.clear_trade_rooms();
                }
            }
            ServerPacket::SystemMessageId(p) => {
                self.trade.on_system_message(p.msg_id);
                if let Some(raw) = self.string_resources.get(p.msg_id) {
                    if !raw.contains("%s") && !raw.contains("%d") {
                        self.chat.push_system_message(strip_color_tags(raw));
                    }
                }
            }
            ServerPacket::SystemMessageText(p) => {
                self.chat.push_system_message(strip_color_tags(&p.text));
            }
            ServerPacket::SystemMessageParam(p) => {
                tracing::debug!(param = p.param, "S2C 0x66 system message");
                let text = format_system_message_param(p.param, &p.text);
                self.chat.push_system_message(text.clone());
                self.parity_events
                    .system_message_events
                    .push_back(SystemMessageEvent {
                        param: p.param,
                        text,
                    });
            }
            ServerPacket::PlayerFactionSync(p) => {
                self.parity_events
                    .parity_s2c_events
                    .push_back(ParityS2cEvent::PlayerFactionSync(*p));
            }
            ServerPacket::NpcBattleStateSync(p) => {
                self.parity_events
                    .parity_s2c_events
                    .push_back(ParityS2cEvent::NpcBattleStateSync(*p));
            }
            ServerPacket::NotifyBig(p) => {
                self.parity_events
                    .parity_s2c_events
                    .push_back(ParityS2cEvent::NotifyBig(*p));
            }
            ServerPacket::AttributeSetSync(p) => {
                self.parity_events
                    .parity_s2c_events
                    .push_back(ParityS2cEvent::AttributeSetSync(*p));
                // Forward S2C 0x70 into WorldSync::on_attribute_set_sync so packed 32-bit
                // cooldown/speed slots reach WorldState::entity_attrs.
                let _ = self.sim.apply_decoded_server_packet(packet);
            }
            ServerPacket::TongBaseRefresh(p) => {
                self.parity_events
                    .parity_s2c_events
                    .push_back(ParityS2cEvent::TongBaseRefresh(*p));
                self.refresh_guild_base_on_tong_refresh();
            }
            ServerPacket::ServerGateMessageSync(p) => {
                self.parity_events
                    .parity_s2c_events
                    .push_back(ParityS2cEvent::ServerGateMessageSync(p.as_ref().clone()));
            }
            ServerPacket::AntiAddictionSync(p) => {
                self.sim.apply_decoded_server_packet(packet);
                self.parity_events
                    .parity_s2c_events
                    .push_back(ParityS2cEvent::AntiAddictionSync(*p));
            }
            ServerPacket::PlayerSaveBlobSync(p) => {
                self.sim.apply_decoded_server_packet(packet);
                self.parity_events
                    .parity_s2c_events
                    .push_back(ParityS2cEvent::PlayerSaveBlobSync(p.clone()));
            }
            ServerPacket::SubsystemDataSync(p) => {
                self.parity_events
                    .parity_s2c_events
                    .push_back(ParityS2cEvent::SubsystemDataSync(p.as_ref().clone()));
            }
            ServerPacket::UiNoticeSync(p) => {
                self.parity_events
                    .parity_s2c_events
                    .push_back(ParityS2cEvent::UiNoticeSync(p.clone()));
            }
            ServerPacket::GTaskNotify(p) => {
                self.parity_events
                    .parity_s2c_events
                    .push_back(ParityS2cEvent::GTaskNotify(*p));
            }
            ServerPacket::InteractiveRequest(_)
            | ServerPacket::InteractiveResponse(_)
            | ServerPacket::InteractiveCleanSync(_)
            | ServerPacket::InteractiveFlagSync(_) => self.on_interactive_packet(packet),
            ServerPacket::IbShopSortListSync(p) => {
                self.shops.ib_shop.apply_sort_list(p);
                self.parity_events
                    .parity_s2c_events
                    .push_back(ParityS2cEvent::IbShopSortListSync(p.clone()));
            }
            ServerPacket::IbShopPageSync(p) => {
                self.shops.ib_shop.apply_page_sync(p);
                self.parity_events
                    .parity_s2c_events
                    .push_back(ParityS2cEvent::IbShopPageSync(p.clone()));
            }
            ServerPacket::OpenIbShopSync(p) => {
                self.parity_events
                    .parity_s2c_events
                    .push_back(ParityS2cEvent::OpenIbShop(*p));
            }
            ServerPacket::SystemMessageFormat2(p) => {
                self.push_resolved_system_message(p.msg_id, &[&p.arg1, &p.arg2]);
            }
            // L3 + U-3 (`0x004e868c..0x004e89bd`): S2C 0x32/0x2b updates protection flags and retries.
            ServerPacket::PlayerAttrSync(p) if p.attr_id == 0x2b && self.items.is_some() => {
                self.on_item_protection_attr_sync(p.value)
            }
            // See docs/evidence/world-entry-huds-and-status-bar-parity.md (§4.2, 0x004e928e -> 0x005a6c40).
            ServerPacket::PlayerAttrSync(p) if p.attr_id == 0x44 => {
                self.energy_recover_ticks = p.value.max(0) as u32;
            }
            // See docs/evidence/trade-stall-screen-contract.md §2.3 for partner offer subcodes.
            ServerPacket::PlayerAttrSync(p) if p.attr_id == 0x1e => {
                self.trade
                    .on_partner_high_yinpiao_changed(p.value, self.session_clock_ms);
            }
            ServerPacket::PlayerAttrSync(p) if p.attr_id == 0x1f => {
                self.trade
                    .on_partner_low_yinpiao_changed(p.value, self.session_clock_ms);
            }
            ServerPacket::PlayerAttrSync(p) if p.attr_id == 0x2f => {
                self.trade
                    .on_partner_special_currency_changed(p.value, self.session_clock_ms);
            }
            _ => return self.sim.apply_decoded_server_packet(packet),
        }
        true
    }

    fn on_sync_world(&mut self, packet: &ServerPacket, new_map_id: Option<u16>) -> bool {
        self.mount_channel = None;
        self.energy_recover_ticks = 0;
        self.sit_requested = false;
        self.pending_talk_npc_id = None;
        self.pending_pickup_obj_id = None;
        self.pending_chase_attack = None;
        self.follow_target_dw_id = None;
        self.cross_map_nav.pending_wayout_sel_chain = None;
        self.cross_map_nav.pending_wayout_npc = None;
        self.pending_waypoint_sync = None;
        self.automation.last_automove_pos = None;
        self.automation.automove_stuck_ticks = 0;
        self.cmd_emitter.reset();
        self.npc_dialog.clear_all();
        self.common_input = None;
        self.close_or_reset_economy_panels(EconomyResetMode::SyncWorld);
        let ok = self.sim.apply_decoded_server_packet(packet);
        match new_map_id.and_then(|id| self.auto_move.advance_cross_map_on_map_change(id)) {
            Some(CrossMapAdvance::NextHop) => {
                self.cross_map_nav.pending_cross_map_resume =
                    new_map_id.map(|map_id| PendingCrossMapResume::NextHop { map_id });
            }
            Some(CrossMapAdvance::ArrivedFinalMap { dest_mps }) => {
                if let Some(dest_mps) = dest_mps {
                    self.cross_map_nav.pending_cross_map_resume = new_map_id
                        .map(|map_id| PendingCrossMapResume::FinalWalk { map_id, dest_mps });
                } else {
                    self.cross_map_nav.pending_cross_map_resume = None;
                    self.cross_map_nav.cross_map_owner_dw_id = None;
                }
            }
            Some(CrossMapAdvance::UnexpectedMap) | None => {
                self.cross_map_nav.pending_cross_map_resume = None;
                self.cross_map_nav.cross_map_owner_dw_id = None;
                if self.auto_move.is_active() || self.auto_move.cross_map_plan().is_some() {
                    self.auto_move.cancel();
                }
            }
        }
        ok
    }

    fn on_player_show_chat(&mut self, packet: &ServerPacket, p: &S2cPlayerShowChat) -> bool {
        match p.as_dialog_view() {
            Some(PlayerShowChatDialogView::Talk {
                pages,
                str_ids,
                dw_param,
                b_str_id,
                b_callback,
            }) => {
                let resolved_pages = if b_str_id != 0 {
                    pages
                        .into_iter()
                        .enumerate()
                        .map(|(idx, raw)| {
                            str_ids
                                .get(idx)
                                .copied()
                                .and_then(|id| u16::try_from(id).ok())
                                .and_then(|k| self.string_resources.get(k))
                                .map(str::to_owned)
                                .unwrap_or(raw)
                        })
                        .collect()
                } else {
                    pages
                };
                let speaker_npc_id = self.npc_dialog.last_talk_npc_id();
                tracing::info!(dw_param, b_str_id, b_callback, "NPC Talk dialog opened");
                self.npc_dialog.open_talk_extended(
                    speaker_npc_id,
                    None,
                    resolved_pages,
                    dw_param,
                    b_callback,
                );
                true
            }
            Some(PlayerShowChatDialogView::Say {
                dialog_param,
                str_id,
                question,
                options,
            }) => {
                let resolved_question = if str_id != 0 && question.is_empty() {
                    u16::try_from(str_id)
                        .ok()
                        .and_then(|k| self.string_resources.get(k))
                        .map(str::to_owned)
                        .unwrap_or(question)
                } else {
                    question
                };
                if !self.try_intercept_wayout_say(dialog_param, &resolved_question, &options) {
                    let speaker_npc_id = self.npc_dialog.last_talk_npc_id();
                    tracing::info!(dialog_param, str_id, "NPC Say dialog opened");
                    self.npc_dialog.open_say_standard(
                        speaker_npc_id,
                        None,
                        dialog_param,
                        resolved_question,
                        options,
                    );
                }
                true
            }
            None => match p.msg_type {
                9 => {
                    if let Some(clean) = resolve_show_chat_text(&self.string_resources, p) {
                        self.chat.push_system_message(clean);
                    }
                    true
                }
                2..=4 => {
                    if let Some(clean) = resolve_show_chat_text(&self.string_resources, p) {
                        self.news_marquee.push(clean, self.session_clock_ms);
                    }
                    true
                }
                5..=8 => {
                    if let Some(effect) =
                        classify_show_chat_side_effect(p.msg_type, p.flag1, &p.msg)
                    {
                        match effect {
                            ShowChatSideEffect::Noop => {}
                            ShowChatSideEffect::PlayMusic { path, looped } => {
                                self.parity_events
                                    .pending_audio_effects
                                    .push_back(ShowChatAudioEvent::PlayMusic { path, looped });
                            }
                            ShowChatSideEffect::PlaySound { path } => {
                                self.parity_events
                                    .pending_audio_effects
                                    .push_back(ShowChatAudioEvent::PlaySound { path });
                            }
                            ShowChatSideEffect::DoScript(script) => {
                                self.apply_do_script(&script);
                            }
                        }
                    }
                    true
                }
                _ => self.sim.apply_decoded_server_packet(packet),
            },
        }
    }

    fn on_chat_channel(&mut self, p: &S2cChatChannel) {
        let local_name = self.local_player_name().map(str::to_owned);
        let delivered = self
            .chat
            .apply_chat_channel_with_blacklist(p, &self.friends);
        if let S2cChatChannel::NotifyChannelId { channel_id, .. } = p {
            if self.sync_end_received && *channel_id != jx2_social::WHISPER_CHANNEL_SENTINEL {
                self.outbound_packets.push(ClientPacket::ExtendChat(
                    C2sExtendChat::ChannelCostToggle {
                        channel_id: *channel_id,
                        param: CHANNEL_COST_TOGGLE_PARAM,
                    },
                ));
            }
        }
        let bubble_target = match p {
            S2cChatChannel::ChannelMessage {
                sender,
                channel_id,
                message,
            } if self.chat.channel_kind(*channel_id)
                == Some(jx2_social::ChatChannelKind::Nearby) =>
            {
                Some((sender.as_str(), message))
            }
            S2cChatChannel::ChannelReceipt {
                status,
                channel_id,
                message,
            } if *status != 1
                && self.chat.channel_kind(*channel_id)
                    == Some(jx2_social::ChatChannelKind::Nearby) =>
            {
                local_name.as_deref().map(|name| (name, message))
            }
            _ => None,
        };
        if let Some((sender_name, message)) = bubble_target.filter(|_| delivered) {
            let current_tick = self.sim.world.current_tick;
            let _ = self.sim.world.set_player_chat_bubble_by_name(
                sender_name,
                message.clone(),
                current_tick,
            );
        }
    }

    fn on_new_tong_handler(&mut self, p: &S2cNewTongHandler) {
        self.chat.apply_tong_handler(p);
        let local_name = self.local_player_name().map(str::to_owned);
        let in_guild = self
            .sim
            .world
            .local_player
            .and_then(|k| self.sim.world.get(k))
            .map(|entity| !entity.tong_name.is_empty() || entity.tong_name_id.unwrap_or(0) != 0);
        if let Some(in_guild) = in_guild {
            match self
                .guild
                .apply_telemetry_or_notice(p, local_name.as_deref())
            {
                jx2_social::GuildMembershipEffect::ApplyBaseInfo => {
                    if let S2cNewTongHandler::BaseInfo(info) = p {
                        self.sim.world.apply_local_tong_base_info(
                            info.tong_name.clone(),
                            info.duty_title.clone(),
                            info.tong_figure,
                            info.tong_flag,
                        );
                    }
                }
                jx2_social::GuildMembershipEffect::ClearMembership => {
                    self.sim.world.clear_local_tong_identity();
                }
                jx2_social::GuildMembershipEffect::None => {}
            }
            // Drain queued RelayListReady entries (`0x62` sub `0x08`, `0x005a46c0`) unconditionally
            // so non-guild entries cannot linger; emit `C2S 0x48` sub `0x06` only when `in_guild`.
            let pending = self.guild.take_pending_relay_lists();
            if in_guild {
                for (list_kind, list_id) in pending {
                    if matches!(list_kind, 1..=6 | 8..=11) {
                        self.outbound_packets.push(ClientPacket::NewTongHandler(
                            C2sNewTongHandler::FetchRelayList { list_kind, list_id },
                        ));
                    }
                }
            }
        }
    }

    fn on_interactive_packet(&mut self, packet: &ServerPacket) {
        match packet {
            ServerPacket::InteractiveRequest(p) => {
                self.interactive.pending_request = Some(IncomingInteractiveRequest {
                    action_id: p.action_id,
                    requester_id: p.requester_id,
                });
                self.parity_events
                    .parity_s2c_events
                    .push_back(ParityS2cEvent::InteractiveRequest(*p));
            }
            ServerPacket::InteractiveResponse(p) => {
                self.interactive.last_response = Some(*p);
                // Legacy `0x004ec2a0` -> `0x511420` (special `action_id == 4` Propose); track active pair when accepted.
                if p.reply != 0 {
                    self.interactive.active_pair = Some((p.requester_id, p.target_id, p.action_id));
                }
                if self
                    .interactive
                    .pending_request
                    .is_some_and(|r| r.requester_id == p.requester_id)
                {
                    self.interactive.pending_request = None;
                }
                self.parity_events
                    .parity_s2c_events
                    .push_back(ParityS2cEvent::InteractiveResponse(*p));
            }
            ServerPacket::InteractiveCleanSync(p) => {
                let clear_all = p.id1 == 0 && p.id2 == 0;
                if self.interactive.pending_request.is_some_and(|r| {
                    clear_all || r.requester_id == p.id1 || r.requester_id == p.id2
                }) {
                    self.interactive.pending_request = None;
                }
                if self.interactive.active_pair.is_some_and(|(a, b, _)| {
                    clear_all || a == p.id1 || a == p.id2 || b == p.id1 || b == p.id2
                }) {
                    self.interactive.active_pair = None;
                }
                self.parity_events
                    .parity_s2c_events
                    .push_back(ParityS2cEvent::InteractiveCleanSync(*p));
            }
            ServerPacket::InteractiveFlagSync(p) => {
                self.interactive.last_flag_sync = Some(*p);
                // Legacy `0x004ec470` -> `0x49bc70` sets/clears `KNpc` flag `0x2000_0000` on `entity_id`.
                if let Some(entity) = self
                    .sim
                    .world
                    .get_by_dw_id(p.entity_id)
                    .and_then(|k| self.sim.world.get_mut(k))
                {
                    if p.flag_val != 0 {
                        entity.entity_flags |= 0x2000_0000;
                    } else {
                        entity.entity_flags &= !0x2000_0000;
                    }
                }
                self.parity_events
                    .parity_s2c_events
                    .push_back(ParityS2cEvent::InteractiveFlagSync(*p));
            }
            _ => unreachable!("only interactive packets are routed here"),
        }
    }

    fn on_item_protection_attr_sync(&mut self, value: i32) {
        let [kind_lo, kind_hi, result_lo, result_hi] = value.to_le_bytes();
        let kind = u16::from_le_bytes([kind_lo, kind_hi]);
        let result = u16::from_le_bytes([result_lo, result_hi]);
        if let Some(items) = self.items.as_mut() {
            match kind {
                0 => {
                    let enabled = result != 0;
                    items.item_protection_enabled = Some(enabled);
                    if !enabled {
                        items.item_protection_unlocked = false;
                    }
                }
                1 | 0x0e => {
                    if result == 1 {
                        items.item_protection_enabled = Some(true);
                    }
                }
                2 => {
                    items.item_protection_unlocked = false;
                    if result != 1 {
                        if let Some(retries) = items.item_protection_retries.as_mut() {
                            *retries = retries.saturating_sub(1);
                        }
                    }
                }
                5 => {
                    let enabled = result == 0;
                    items.item_protection_enabled = Some(enabled);
                    if !enabled {
                        items.item_protection_unlocked = false;
                    }
                }
                6 | 0x0d => {
                    if result == 1 {
                        items.item_protection_unlocked = true;
                    } else {
                        items.item_protection_unlocked = false;
                        if let Some(retries) = items.item_protection_retries.as_mut() {
                            *retries = retries.saturating_sub(1);
                        }
                    }
                }
                8 => {
                    items.item_protection_retries = Some(result as u8);
                }
                0x0b if result == 0 => {
                    if let Some(retries) = items.item_protection_retries.as_mut() {
                        *retries = retries.saturating_sub(1);
                    }
                }
                _ => {}
            }
            if let Some(pending) = items.pending_item_protection {
                if kind == u16::from(pending.wire_op()) {
                    items.pending_item_protection = None;
                    items.last_item_protection_outcome = Some(ItemProtectionOutcome::from_server(
                        pending,
                        result,
                        items.item_protection_retries,
                    ));
                }
            }
        }
    }

    fn push_resolved_system_message(&mut self, msg_id: u16, args: &[&str]) {
        let text = match self.string_resources.get(msg_id) {
            Some(template) => format_sysmsg(template, args),
            None => {
                tracing::warn!(msg_id, "sysmsg id missing from string_resource.txt");
                args.join(" ")
            }
        };
        self.chat.push_system_message(strip_color_tags(&text));
    }
}
