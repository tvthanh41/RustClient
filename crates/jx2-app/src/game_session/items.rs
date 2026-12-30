use super::*;

/// Snapshot of an equipped Main Book (`0x0b`) or Sub-Book (`0x09`) for F5 rendering (`0x0041f3de..0x0041f5e0`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EquippedBookView {
    pub name: String,
    pub icon: Option<Vec<u8>>,
    pub level: u8,
    pub practice: u32,
    pub next_level_practice: i32,
    pub book_skill_id: u16,
    pub book_skill_level: u8,
    pub sub_book_article: Option<String>,
    pub appendices: Vec<ResolvedBookAppendix>,
}

/// Error returned when [`GameSession::configure_items`] fails to load item data or build rooms.
#[derive(Debug, thiserror::Error)]
pub enum ItemSessionSetupError {
    #[error(transparent)]
    Catalog(#[from] ItemCatalogError),
    #[error(transparent)]
    BookAppendixCatalog(#[from] BookAppendixCatalogError),
    #[error(transparent)]
    ShopCatalog(#[from] ShopCatalogError),
    #[error(transparent)]
    EquipShopCatalog(#[from] EquipShopCatalogError),
    #[error(transparent)]
    EquipRecycleTable(#[from] EquipRecycleTableError),
    #[error(transparent)]
    EnhanceCatalog(#[from] EnhanceCatalogError),
    #[error(transparent)]
    Inventory(#[from] InventoryError),
}

/// Account-level item protection action currently in flight (`C2S 0x54`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemProtectionOp {
    Enable,
    Unlock,
}

impl ItemProtectionOp {
    /// Returns the `C2S 0x54` wire operation byte (`0x01` or `0x06`).
    #[must_use]
    pub const fn wire_op(self) -> u8 {
        match self {
            Self::Enable => C2sItemLockOp::OP_SET_PASSWORD,
            Self::Unlock => C2sItemLockOp::OP_UNLOCK_SESSION,
        }
    }
}

/// Request parameters for [`GameSession::request_item_protection`].
#[derive(Clone, Copy)]
pub enum ItemProtectionRequest<'a> {
    Enable {
        password: &'a str,
        confirm_password: &'a str,
    },
    Unlock {
        password: &'a str,
    },
}

impl fmt::Debug for ItemProtectionRequest<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Enable { .. } => f
                .debug_struct("Enable")
                .field("password", &"<redacted>")
                .field("confirm_password", &"<redacted>")
                .finish(),
            Self::Unlock { .. } => f
                .debug_struct("Unlock")
                .field("password", &"<redacted>")
                .finish(),
        }
    }
}

/// Resolved server outcome for an account-level item protection request (`S2C 0x32/0x2b`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemProtectionOutcome {
    Enabled,
    AlreadyConfigured,
    EnableRejected { result: u16 },
    Unlocked,
    WrongPassword { remaining_retries: Option<u8> },
    RetryLimitExceeded,
    UnlockRejected { result: u16 },
}

impl ItemProtectionOutcome {
    pub(super) const fn from_server(
        op: ItemProtectionOp,
        result: u16,
        remaining_retries: Option<u8>,
    ) -> Self {
        match (op, result) {
            (ItemProtectionOp::Enable, 1) => Self::Enabled,
            (ItemProtectionOp::Enable, 0) => Self::AlreadyConfigured,
            (ItemProtectionOp::Enable, _) => Self::EnableRejected { result },
            (ItemProtectionOp::Unlock, 1) => Self::Unlocked,
            (ItemProtectionOp::Unlock, 0) => Self::WrongPassword { remaining_retries },
            (ItemProtectionOp::Unlock, 2) => Self::RetryLimitExceeded,
            (ItemProtectionOp::Unlock, _) => Self::UnlockRejected { result },
        }
    }
}

/// Error returned when [`GameSession::request_item_protection`] rejects a request locally.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ItemProtectionError {
    #[error("items are not configured")]
    ItemsNotConfigured,
    #[error("a protection request is already pending")]
    RequestPending,
    #[error("password must be 3 to 8 bytes")]
    InvalidPasswordLength,
    #[error("passwords do not match")]
    PasswordMismatch,
}

/// Synchronized life-skill entry (`S2C 0x4f` / `0x32` subs `0x0a..=0x0b`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LifeSkillEntry {
    pub skill_type: u8,
    pub skill_id: u8,
    pub level: u8,
    pub max_level: u8,
    pub exp: u32,
    pub flag: u8,
}

/// Client-side store for learned life skills and crafting recipes (`KPlayer+0x5e28`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LifeSkillStore {
    entries: Vec<LifeSkillEntry>,
    recipes: Vec<u32>,
    last_notify: Option<(u8, u16)>,
}

impl LifeSkillStore {
    #[must_use]
    pub fn entries(&self) -> &[LifeSkillEntry] {
        &self.entries
    }

    #[must_use]
    pub fn recipes(&self) -> &[u32] {
        &self.recipes
    }

    #[must_use]
    pub fn last_notify(&self) -> Option<(u8, u16)> {
        self.last_notify
    }

    #[must_use]
    pub fn get(&self, skill_type: u8, skill_id: u8) -> Option<&LifeSkillEntry> {
        self.entries
            .iter()
            .find(|e| e.skill_type == skill_type && e.skill_id == skill_id)
    }

    pub fn apply_sync(&mut self, pkt: S2cLifeSkillSync) {
        if pkt.max_level > 0 {
            let entry = LifeSkillEntry {
                skill_type: pkt.skill_type,
                skill_id: pkt.skill_id,
                level: pkt.level,
                max_level: pkt.max_level,
                exp: pkt.exp,
                flag: pkt.flag,
            };
            if let Some(existing) = self
                .entries
                .iter_mut()
                .find(|e| e.skill_type == pkt.skill_type && e.skill_id == pkt.skill_id)
            {
                *existing = entry;
            } else {
                self.entries.push(entry);
            }
        } else {
            self.entries
                .retain(|e| !(e.skill_type == pkt.skill_type && e.skill_id == pkt.skill_id));
        }
    }

    pub fn apply_learn(&mut self, skill_type: u8, skill_id: u8) {
        if let Some(existing) = self
            .entries
            .iter_mut()
            .find(|e| e.skill_type == skill_type && e.skill_id == skill_id)
        {
            existing.level = existing.level.saturating_add(1);
            existing.exp = 0;
        } else {
            self.entries.push(LifeSkillEntry {
                skill_type,
                skill_id,
                level: 1,
                max_level: 0,
                exp: 0,
                flag: 0,
            });
        }
    }

    pub fn apply_exp_update(&mut self, skill_type: u8, skill_id: u8, exp_delta: u16) {
        if let Some(existing) = self
            .entries
            .iter_mut()
            .find(|e| e.skill_type == skill_type && e.skill_id == skill_id)
        {
            existing.exp = existing.exp.saturating_add(u32::from(exp_delta));
        }
    }

    pub fn apply_notify(&mut self, p1: u8, p2: u16) {
        self.last_notify = Some((p1, p2));
    }

    pub fn add_recipe(&mut self, recipe_id: u32) {
        if !self.recipes.contains(&recipe_id) {
            self.recipes.push(recipe_id);
        }
    }

    pub fn remove_recipe(&mut self, recipe_id: u32) {
        self.recipes.retain(|&id| id != recipe_id);
    }
}

impl GameSession {
    /// Configures item catalog, inventory rooms, and verified equipment slots for this session.
    ///
    /// Preserves any existing item session if loading the catalog or constructing rooms fails.
    pub fn configure_items(
        &mut self,
        vfs: &jx2_vfs::Vfs,
        rooms: &[jx2_item::RoomSpec],
        equipment_slots: &[jx2_item::EquipmentSlot],
    ) -> Result<(), ItemSessionSetupError> {
        let catalog = ItemCatalog::from_vfs(vfs)?;
        let book_appendices = BookAppendixCatalog::from_vfs(vfs)?;
        let shop_catalog = ShopCatalog::from_vfs_optional(vfs)?;
        let equip_shop_catalog = EquipShopCatalog::from_vfs_optional(vfs)?;
        let equip_recycle_table = EquipRecycleTable::from_vfs_optional(vfs)?;
        let enhance_catalog = EnhanceCatalog::from_vfs(vfs)?;
        let ib_shop_catalog = IbShopCatalog::from_vfs_optional(vfs)?;
        let inventory = InventoryState::new(rooms)?;
        let owner_dw_id = self
            .sim
            .world
            .local_player
            .and_then(|key| self.sim.world.get(key))
            .map(|entity| entity.dw_id);
        self.items = Some(ItemSession {
            catalog,
            book_appendices,
            inventory,
            rooms: rooms.to_vec(),
            equipment_slots: equipment_slots.to_vec(),
            pending_move: None,
            active_sort: None,
            owner_dw_id,
            item_protection_enabled: None,
            item_protection_unlocked: false,
            item_protection_retries: None,
            pending_item_protection: None,
            last_item_protection_outcome: None,
        });
        self.item_session_epoch = self.item_session_epoch.wrapping_add(1);
        self.shops.shop_catalog = shop_catalog;
        self.shops.equip_shop_catalog = equip_shop_catalog;
        self.shops.equip_recycle_table = equip_recycle_table;
        self.shops.enhance_catalog = Some(enhance_catalog);
        self.shops.ib_shop_catalog = ib_shop_catalog;
        self.string_resources = StringResourceTable::from_vfs_optional(vfs);
        self.configure_pet_templates_from_vfs(vfs);
        self.configure_social_tables_from_vfs(vfs);
        self.configure_guild_totem_catalog_from_vfs(vfs);
        self.configure_progression(vfs);
        self.clear_queued_item_packets();
        Ok(())
    }

    /// Returns the confirmed inventory state when items have been configured.
    #[must_use]
    pub fn inventory(&self) -> Option<&jx2_item::InventoryState> {
        self.items.as_ref().map(|items| &items.inventory)
    }

    /// Returns confirmed account-level item protection (`0x00800000` flag from `S2C 0x32/0x2b`,
    /// `0x004e868c..0x004e89bd`; see `docs/evidence/bag-and-skill-screen-actions.md`).
    #[must_use]
    pub fn item_protection_enabled(&self) -> Option<bool> {
        self.items
            .as_ref()
            .and_then(|items| items.item_protection_enabled)
    }

    /// Returns whether session-verified item protection unlock (`0x02000000` flag) is active.
    #[must_use]
    pub fn item_protection_unlocked(&self) -> bool {
        self.items
            .as_ref()
            .is_some_and(|items| items.item_protection_unlocked)
    }

    /// Returns remaining item protection password retries (`player+0x87b8`) when synced.
    #[must_use]
    pub fn item_protection_retries(&self) -> Option<u8> {
        self.items
            .as_ref()
            .and_then(|items| items.item_protection_retries)
    }

    /// Returns the unresolved account-level item protection action, if one is in flight.
    #[must_use]
    pub fn pending_item_protection(&self) -> Option<ItemProtectionOp> {
        self.items
            .as_ref()
            .and_then(|items| items.pending_item_protection)
    }

    /// Returns the most recent resolved `S2C 0x32/0x2b` item protection outcome, if any.
    #[must_use]
    pub fn last_item_protection_outcome(&self) -> Option<ItemProtectionOutcome> {
        self.items
            .as_ref()
            .and_then(|items| items.last_item_protection_outcome)
    }

    /// Monotonic counter incremented when item session state resets or reconfigures.
    #[must_use]
    pub fn item_session_epoch(&self) -> u64 {
        self.item_session_epoch
    }

    /// Validates credentials at the session boundary and queues a `C2S 0x54` (`ItemLockOp`) request.
    pub fn request_item_protection(
        &mut self,
        request: ItemProtectionRequest<'_>,
    ) -> Result<(), ItemProtectionError> {
        let Some(items) = self.items.as_ref() else {
            return Err(ItemProtectionError::ItemsNotConfigured);
        };
        if items.pending_item_protection.is_some() {
            return Err(ItemProtectionError::RequestPending);
        }
        let (op, slot_a) = match request {
            ItemProtectionRequest::Enable {
                password,
                confirm_password,
            } => {
                let slot = encode_item_lock_password_slot(password)
                    .map_err(|_| ItemProtectionError::InvalidPasswordLength)?;
                if password != confirm_password {
                    return Err(ItemProtectionError::PasswordMismatch);
                }
                (ItemProtectionOp::Enable, slot)
            }
            ItemProtectionRequest::Unlock { password } => {
                let slot = encode_item_lock_password_slot(password)
                    .map_err(|_| ItemProtectionError::InvalidPasswordLength)?;
                (ItemProtectionOp::Unlock, slot)
            }
        };
        let pkt = C2sItemLockOp::new(op.wire_op(), slot_a, [0u8; 64])
            .expect("ItemProtectionOp::wire_op() is always <= MAX_OPERATION");
        let items = self.items.as_mut().expect("checked above");
        items.pending_item_protection = Some(op);
        items.last_item_protection_outcome = None;
        self.outbound_packets
            .push(ClientPacket::ItemLockOp(Box::new(pkt)));
        Ok(())
    }

    /// Returns the loaded item template catalog when items have been configured.
    #[must_use]
    pub fn item_catalog(&self) -> Option<&jx2_item::ItemCatalog> {
        self.items.as_ref().map(|items| &items.catalog)
    }

    /// Returns the loaded book appendix and level-up practice catalog when configured.
    #[must_use]
    pub fn book_appendix_catalog(&self) -> Option<&jx2_item::BookAppendixCatalog> {
        self.items.as_ref().map(|items| &items.book_appendices)
    }

    /// Returns the local player's equip eligibility context when synced.
    #[must_use]
    pub fn local_equip_context(&self) -> Option<EquipEligibilityContext> {
        self.sim
            .world
            .local_equip_context()
            .map(|c| EquipEligibilityContext {
                level: c.level,
                reborn_count: c.reborn_count,
                equip_level_reduction: c.equip_level_reduction,
                sex: c.sex,
                figure: c.figure,
                route: c.route,
                allowed_weapon_mask: c.allowed_weapon_mask,
                pk_mode: c.pk_mode,
                slot_lock_mask: c.slot_lock_mask,
                faction_reputation: c.faction_reputation,
                task_6b3_state: c.task_6b3_state,
                costume_appearance_valid: c.costume_appearance_valid,
            })
    }

    /// Projects an equipped Main Book (`0x0b`) or Sub-Book (`0x09`) view for F5 (`0x0041f3de..0x0041f5e0`).
    #[must_use]
    pub fn equipped_book_view(&self, equip_slot: u8) -> Option<EquippedBookView> {
        let expected_detail = match equip_slot {
            0x0b => 0x6bu8,
            0x09 => 0x70u8,
            _ => return None,
        };
        let items = self.items.as_ref()?;
        let eq = EquipmentView::new(&items.inventory, &items.equipment_slots);
        let placed = eq
            .equipped(EquipmentSlot::new(equip_slot))
            .filter(|p| p.item.key.genre == 0 && p.item.key.detail == expected_detail)?;
        let tpl = items.catalog.get(placed.item.key);
        let name = tpl
            .map(jx2_item::ItemTemplate::name)
            .filter(|n| !n.is_empty())
            .unwrap_or("Mật tịch")
            .to_owned();
        let icon = tpl
            .and_then(jx2_item::ItemTemplate::resource_path)
            .filter(|p| !p.is_empty())
            .map(<[u8]>::to_vec);
        let details = placed.item.details.as_ref().map(BookItemDetails::from_raw);
        let level = details.map_or(0, |d| d.level);
        let practice = details.map_or(0, |d| d.practice);
        let next_level_practice = items
            .book_appendices
            .next_level_practice(placed.item.key.particular, level);
        let book_skill_id = tpl
            .and_then(jx2_item::ItemTemplate::miji_skill_id)
            .and_then(|id| u16::try_from(id).ok())
            .unwrap_or(0);
        let book_skill_level = if book_skill_id > 0 {
            self.effective_skill_level(book_skill_id)
                .unwrap_or(0)
                .min(u16::from(u8::MAX)) as u8
        } else {
            0
        };
        let sub_book_article = tpl
            .and_then(jx2_item::ItemTemplate::sub_book_article)
            .map(str::to_owned);
        // S2C 0x34 tag 0x70 (0x0050a1be) writes attr 0x18a (state_add_book_attribute_value).
        // See docs/evidence/server-driven-ui-and-s2c-multiplexers.md §5.
        let bonus_0x18a = self
            .sim
            .world
            .local_player
            .and_then(|local_npc| self.sim.world.entity_attr(local_npc, 0x18a))
            .unwrap_or(0);
        let appendices = resolve_book_appendices(
            &placed.item,
            &items.catalog,
            &items.book_appendices,
            bonus_0x18a,
        );
        Some(EquippedBookView {
            name,
            icon,
            level,
            practice,
            next_level_practice,
            book_skill_id,
            book_skill_level,
            sub_book_article,
            appendices,
        })
    }

    /// Returns a read-only equipment view over the configured inventory and slots.
    #[must_use]
    pub fn equipment_view(&self) -> Option<jx2_item::EquipmentView<'_, '_>> {
        self.items
            .as_ref()
            .map(|items| EquipmentView::new(&items.inventory, &items.equipment_slots))
    }

    /// Evaluates live client equip eligibility (`KItemList::CanEquip`, `0x004fe960`).
    #[must_use]
    pub fn evaluate_equip_requirements(
        &self,
        item_id: u32,
        slot: EquipmentSlot,
    ) -> EquipRequirements {
        self.evaluate_equip_requirements_detailed(item_id, slot).0
    }

    /// Evaluates live client equip eligibility with an optional rejection reason.
    #[must_use]
    pub fn evaluate_equip_requirements_detailed(
        &self,
        item_id: u32,
        slot: EquipmentSlot,
    ) -> (EquipRequirements, Option<EquipRejectionReason>) {
        let Some(items) = self.items.as_ref() else {
            return (EquipRequirements::Unknown, None);
        };
        let Some(placed) = items.inventory.item(item_id) else {
            return (EquipRequirements::Unknown, None);
        };
        let equip_view = EquipmentView::new(&items.inventory, &items.equipment_slots);
        let ctx = self.local_equip_context();
        let prereq_skills = if slot == EquipmentSlot::new(0x09) {
            self.derive_effective_skill_roster(false)
        } else {
            self.effective_skill_roster()
        };
        let skills = WorldEquipSkillLookup {
            skills: &self.sim.world.skills,
            local_skills: &prereq_skills,
        };
        evaluate_equip_requirements_detailed(
            &placed.item,
            &items.catalog,
            slot,
            &equip_view,
            ctx.as_ref(),
            Some(&skills),
        )
    }

    /// Returns the ground object ID currently queued for approach-then-pickup, if any.
    #[must_use]
    pub fn pending_pickup_obj_id(&self) -> Option<u32> {
        self.pending_pickup_obj_id
    }

    /// Requests picking up ground object `obj_id` (`0x00590000..0x0059015e`, `C2S 0x26/0x03`).
    pub fn request_pick_obj(&mut self, obj_id: u32) -> bool {
        if self.sim.world.local_player.is_none()
            || self.is_local_player_dead()
            || !self
                .sim
                .world
                .ground_objects
                .get(obj_id)
                .is_some_and(jx2_world::GroundObject::is_selectable)
        {
            return false;
        }
        self.pending_talk_npc_id = None;
        self.pending_chase_attack = None;
        self.follow_target_dw_id = None;
        if self.auto_move.is_active() || self.has_active_cross_map_plan() {
            self.cancel_automove();
        }
        self.pending_pickup_obj_id = Some(obj_id);
        let _ = self.check_pending_obj_pickup();
        true
    }

    /// Requests picking up the nearest pickable ground object (`0x00641170 -> 0x0040bb63 -> 0x005900ef`, `C2S 0x26/0x03`).
    ///
    /// Queries `GroundObjectTable::find_nearest_pickable` (`0x00510d8f`) and delegates to [`Self::request_pick_obj`].
    pub fn request_pick_nearest_obj(&mut self) -> bool {
        let Some(local_mps) = self
            .sim
            .world
            .local_player
            .and_then(|key| self.sim.world.get(key))
            .filter(|ent| !matches!(ent.doing, NpcDoing::Death | NpcDoing::Corpse))
            .map(|ent| {
                let pos = ent.mps_pos();
                (pos.x, pos.y)
            })
        else {
            return false;
        };
        let Some(obj_id) = self
            .sim
            .world
            .ground_objects
            .find_nearest_pickable(local_mps, i32::from(u16::MAX))
            .map(|obj| obj.obj_id)
        else {
            return false;
        };
        self.request_pick_obj(obj_id)
    }

    /// Returns `(progress_0_to_1, label)` for `KUiGatherProgress` (`0x004ab9fd..0x004aba5b`).
    pub fn gather_progress(&self) -> Option<(f32, String)> {
        let ch = self.mount_channel?;
        if ch.max_ticks == 0 {
            return None;
        }
        let pct = ch.cur_ticks.saturating_mul(100) / ch.max_ticks;
        Some((
            ch.cur_ticks as f32 / ch.max_ticks as f32,
            format!("Thú cưỡi({pct}%)"),
        ))
    }

    /// Returns `(cur_energy, max_energy, recover_ticks)` from `KPlayerTask 0x0c44` (`0x005a6bf0`)
    /// and `S2C 0x32/0x44` (`0x005a6c40`), or `None` when `max_energy <= 0`.
    #[must_use]
    pub fn life_energy(&self) -> Option<(i32, i32, u32)> {
        let raw = self.quest_subsystems.quest.task_value(0x0c44) as u32;
        let max_energy = (raw & 0xffff) as i32;
        if max_energy <= 0 {
            return None;
        }
        let cur_energy = ((raw >> 16) & 0xffff) as i32;
        Some((cur_energy, max_energy, self.energy_recover_ticks))
    }

    /// Returns local player's max carry weight from `attr[0x17]` (`S2C 0x34` tag `0x40`, `0x004fdd20`).
    #[must_use]
    pub fn max_carry_weight(&self) -> Option<i64> {
        let local_key = self.sim.world.local_player?;
        self.sim.world.entity_attr(local_key, 0x17).map(i64::from)
    }

    /// Returns bag carry weight ratio `0..=100+` (`GetGameData 0x36` `0x004115e2` -> `0x004fdd20`).
    #[must_use]
    pub fn carry_weight_pct(&self) -> Option<u32> {
        let max_weight = self.max_carry_weight()?;
        let mut cur_weight: u64 = 0;
        if let Some(items) = self.items.as_ref() {
            if let Some(view) = items.inventory.room_view(ROOM_BAG) {
                let mut seen_ids = HashSet::new();
                for placed in view.cells.iter().flatten() {
                    if !seen_ids.insert(placed.item.id) {
                        continue;
                    }
                    let unit_weight = items
                        .catalog
                        .get(placed.item.key)
                        .and_then(|t| t.weight())
                        .unwrap_or(0)
                        .max(0) as u64;
                    let qty = u64::from(placed.item.quantity().map_or(1, |q| q.get()));
                    cur_weight = cur_weight.saturating_add(unit_weight.saturating_mul(qty));
                }
            }
        }
        if max_weight <= 0 {
            return (cur_weight > 0).then_some(100);
        }
        let max_u64 = max_weight as u64;
        Some(((cur_weight.saturating_mul(100_000) / max_u64) / 1000) as u32)
    }

    /// Returns `(min_durability_pct, item_name)` across damaged equipped slots (`GetGameData 0x35` `0x00411340`).
    #[must_use]
    pub fn min_equipped_durability_pct(&self) -> Option<(i32, String)> {
        let items = self.items.as_ref()?;
        let equip_view = self.equipment_view()?;
        let mut best: Option<(i32, String)> = None;
        // See docs/evidence/world-entry-huds-and-status-bar-parity.md (§3.3 + Addendum, 0x0041138c..0x004114f4).
        for slot_idx in 0..EQUIP_SLOT_COUNT {
            let Some(placed) = equip_view.equipped(EquipmentSlot::new(slot_idx as u8)) else {
                continue;
            };
            let key = placed.item.key;
            if key.genre != 0 || matches!(key.detail, 0x6b | 0x70 | 0x71..=0x75 | 0x77..=0x79) {
                continue;
            }
            let Some(details) = placed.item.details.as_ref() else {
                continue;
            };
            let max_dur = u16::from_le_bytes([details.fields[0x1a], details.fields[0x1b]]);
            let cur_dur = u16::from_le_bytes([details.fields[0x1c], details.fields[0x1d]]);
            if max_dur == 0 || cur_dur == max_dur {
                continue;
            }
            let pct = i32::from(cur_dur) * 100 / i32::from(max_dur);
            if best.as_ref().is_none_or(|(min_pct, _)| pct < *min_pct) {
                let name = items
                    .catalog
                    .get(key)
                    .map(|t| t.name().to_owned())
                    .unwrap_or_default();
                best = Some((pct, name));
            }
        }
        best
    }

    fn clear_queued_item_packets(&mut self) {
        self.outbound_packets.retain(|pkt| {
            !matches!(
                pkt,
                ClientPacket::PlayerMoveItem(_)
                    | ClientPacket::SeparateItem(_)
                    | ClientPacket::ItemLockOp(_)
                    | ClientPacket::UseItem(_)
            )
        });
    }

    pub(super) fn reset_item_session(&mut self) {
        if self.items.is_none() {
            return;
        }
        let prev_roster = self.effective_skill_roster();
        let Some(session) = self.items.as_mut() else {
            return;
        };
        if let Ok(fresh_inventory) = InventoryState::new(&session.rooms) {
            session.inventory = fresh_inventory;
        }
        session.pending_move = None;
        session.active_sort = None;
        session.owner_dw_id = None;
        session.item_protection_enabled = None;
        session.item_protection_unlocked = false;
        session.item_protection_retries = None;
        session.pending_item_protection = None;
        session.last_item_protection_outcome = None;
        self.item_session_epoch = self.item_session_epoch.wrapping_add(1);
        self.clear_queued_item_packets();
        if prev_roster != self.effective_skill_roster() {
            self.reconcile_skill_selections();
        }
    }

    /// Checks whether a pending ground-object pickup is within `<= 200` MPS (`0x00590083..0x0059015e`).
    /// Emits `C2S 0x26/0x03` and clears `pending_pickup_obj_id` when in range, otherwise approaches.
    pub(super) fn check_pending_obj_pickup(&mut self) -> bool {
        const PICK_OBJ_RANGE_MPS: i32 = 200;

        let Some(obj_id) = self.pending_pickup_obj_id else {
            return false;
        };
        let Some(local_entity) = self
            .sim
            .world
            .local_player
            .and_then(|key| self.sim.world.get(key))
        else {
            self.pending_pickup_obj_id = None;
            return false;
        };
        if matches!(local_entity.doing, NpcDoing::Death | NpcDoing::Corpse) {
            self.pending_pickup_obj_id = None;
            return false;
        }
        let local_pos = local_entity.mps_pos();

        let Some(obj) = self.sim.world.ground_objects.get(obj_id) else {
            self.pending_pickup_obj_id = None;
            return false;
        };
        let obj_pos = (obj.mps_x, obj.mps_y);

        let dx = f64::from(obj_pos.0) - f64::from(local_pos.x);
        let dy = f64::from(obj_pos.1) - f64::from(local_pos.y);
        let dist = (dx * dx + dy * dy).sqrt() as i32;
        if dist <= PICK_OBJ_RANGE_MPS {
            self.pending_pickup_obj_id = None;
            self.outbound_packets
                .push(ClientPacket::Notify(C2sNotifyEnvelope::pick_obj(obj_id)));
            true
        } else {
            let _ = self.issue_move_command(obj_pos, false);
            true
        }
    }
}

pub(super) struct WorldEquipSkillLookup<'a> {
    pub(super) skills: &'a jx2_combat::SkillTable,
    pub(super) local_skills: &'a jx2_combat::LocalSkillRoster,
}

impl EquipSkillLookup for WorldEquipSkillLookup<'_> {
    fn lookup_skill(&self, skill_id: u16) -> Option<MijiSkillInfo> {
        let def = self.skills.get(skill_id)?;
        Some(MijiSkillInfo {
            style: def.style1,
            level: self.local_skills.base_level(skill_id).unwrap_or(0),
        })
    }
}
