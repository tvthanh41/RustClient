use crate::{
    InventoryLocation, InventoryState, ItemCatalog, ItemInstance, ItemKey, ItemTemplate,
    PlacedItem, RoomView, ROOM_EQUIP,
};

pub const EQUIP_SLOT_COUNT: usize = 36;

/// Verified 36-entry `g_EquipDetailType` table (legacy 0x008f8a48..0x008f8a90).
pub const EQUIP_DETAIL_TABLE: [i16; EQUIP_SLOT_COUNT] = [
    103, 100, -1, 101, 102, 102, 108, 109, 110, 112, 105, 107, -1, -1, -1, -1, -1, 152, 153, 154,
    155, 119, 120, 121, 116, 113, 114, 115, 117, 122, 122, 122, 122, 122, 122, 122,
];

/// Static route-to-faction table (`0..=32`, `z_unpacked.exe 0x00873134` / `0x00495fc0`).
pub const ROUTE_TO_FACTION: [u8; 33] = [
    0, 1, 1, 1, 1, 5, 5, 3, 3, 3, 4, 4, 4, 2, 2, 2, 6, 6, 6, 7, 7, 7, 8, 8, 9, 9, 9, 9, 10, 10, 10,
    5, 8,
];

/// Static route-to-camp (branched-sect) table (`0..=32`, `z_unpacked.exe 0x00873158` / `0x00496230`).
pub const ROUTE_TO_CAMP: [u8; 33] = [
    0, 0, 1, 3, 3, 0, 2, 0, 3, 2, 0, 1, 2, 0, 3, 2, 0, 1, 1, 0, 2, 3, 0, 3, 0, 1, 1, 2, 0, 2, 2, 1,
    3,
];

/// Maps a player route (`0..=32`) to its faction id (`0..=10`), returning `0` when out of range.
#[must_use]
pub fn route_to_faction(route: u8) -> u8 {
    ROUTE_TO_FACTION
        .get(usize::from(route))
        .copied()
        .unwrap_or(0)
}

/// Maps a player route (`0..=32`) to its branched-sect camp flag (`0..=3`), returning `0` when out of range.
#[must_use]
pub fn route_to_camp(route: u8) -> u8 {
    ROUTE_TO_CAMP.get(usize::from(route)).copied().unwrap_or(0)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EquipmentSlot(u8);

impl EquipmentSlot {
    pub const fn new(index: u8) -> Self {
        Self(index)
    }

    pub const fn index(self) -> u8 {
        self.0
    }

    /// Converts a slot to its confirmed worn-item coordinate (0x00503af0).
    pub const fn location(self) -> InventoryLocation {
        InventoryLocation {
            room: ROOM_EQUIP,
            x: 0,
            y: self.0,
        }
    }
}

/// Returns the default slot for a verified category pair (0x004fe2c0).
pub fn default_slot(key: ItemKey) -> Option<EquipmentSlot> {
    match key.genre {
        0 => {
            if key.detail < 15 {
                return Some(EquipmentSlot::new(2));
            }
            let detail = i16::from(key.detail);
            EQUIP_DETAIL_TABLE
                .iter()
                .position(|&entry| entry == detail)
                .map(|idx| EquipmentSlot::new(idx as u8))
        }
        2 if matches!(key.detail, 11 | 15 | 16 | 20) => Some(EquipmentSlot::new(12)),
        _ => None,
    }
}

/// Returns true when `slot` accepts `key` (supports dual ring slots 4/5 and pearl slots 29..=35).
pub fn slot_accepts_item(slot: EquipmentSlot, key: ItemKey) -> bool {
    let idx = usize::from(slot.0);
    if idx >= EQUIP_SLOT_COUNT {
        return false;
    }
    match key.genre {
        0 => (idx == 2 && key.detail < 15) || EQUIP_DETAIL_TABLE[idx] == i16::from(key.detail),
        2 => idx == 12 && matches!(key.detail, 11 | 15 | 16 | 20),
        _ => false,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EquipRequirements {
    Met,
    Unmet,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EquipRequestDecision {
    Allowed,
    MissingItem,
    UnavailableSlot,
    UnknownSlotMapping,
    WrongSlot,
    RequirementsUnmet,
    RequirementsUnknown,
    Occupied,
}

#[derive(Debug, Clone)]
pub struct EquipmentView<'state, 'profile> {
    inventory: &'state InventoryState,
    room: Option<RoomView<'state>>,
    verified_slots: &'profile [EquipmentSlot],
}

impl<'state, 'profile> EquipmentView<'state, 'profile> {
    pub fn new(
        inventory: &'state InventoryState,
        verified_slots: &'profile [EquipmentSlot],
    ) -> Self {
        Self {
            inventory,
            room: inventory.room_view(ROOM_EQUIP),
            verified_slots,
        }
    }

    fn is_slot_available(&self, slot: EquipmentSlot) -> bool {
        let Some(room) = &self.room else {
            return false;
        };
        room.width == 1
            && usize::from(slot.0) < usize::from(room.height)
            && self.verified_slots.contains(&slot)
    }

    pub fn equipped(&self, slot: EquipmentSlot) -> Option<&'state PlacedItem> {
        if !self.is_slot_available(slot) {
            return None;
        }
        self.room
            .as_ref()?
            .cells
            .get(usize::from(slot.0))
            .copied()
            .flatten()
    }

    pub fn iter(&self) -> impl Iterator<Item = (EquipmentSlot, &'state PlacedItem)> + '_ {
        let cells = self
            .room
            .as_ref()
            .filter(|room| room.width == 1)
            .map(|room| room.cells.as_slice())
            .unwrap_or(&[]);

        cells.iter().enumerate().filter_map(|(idx, cell)| {
            let placed = (*cell)?;
            let slot_idx = u8::try_from(idx).ok()?;
            let slot = EquipmentSlot::new(slot_idx);
            self.verified_slots
                .contains(&slot)
                .then_some((slot, placed))
        })
    }

    /// Checks an equip intent against verified slot rules and requirements (0x004fe960).
    pub fn check_equip_request(
        &self,
        item_id: u32,
        slot: EquipmentSlot,
        requirements: EquipRequirements,
    ) -> EquipRequestDecision {
        let Some(placed) = self.inventory.item(item_id) else {
            return EquipRequestDecision::MissingItem;
        };

        if !self.is_slot_available(slot) {
            return EquipRequestDecision::UnavailableSlot;
        }

        if default_slot(placed.item.key).is_none() {
            return EquipRequestDecision::UnknownSlotMapping;
        }
        if !slot_accepts_item(slot, placed.item.key) {
            return EquipRequestDecision::WrongSlot;
        }

        match requirements {
            EquipRequirements::Met => {}
            EquipRequirements::Unmet => return EquipRequestDecision::RequirementsUnmet,
            EquipRequirements::Unknown => return EquipRequestDecision::RequirementsUnknown,
        }

        if self.equipped(slot).is_some() {
            EquipRequestDecision::Occupied
        } else {
            EquipRequestDecision::Allowed
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MijiSkillInfo {
    pub style: i32,
    pub level: u16,
}

pub trait EquipSkillLookup {
    fn lookup_skill(&self, skill_id: u16) -> Option<MijiSkillInfo>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EquipEligibilityContext {
    pub level: u16,
    pub reborn_count: Option<u16>,
    pub equip_level_reduction: i16,
    pub sex: u8,
    pub figure: u8,
    pub route: u8,
    pub allowed_weapon_mask: u32,
    pub pk_mode: Option<u8>,
    pub slot_lock_mask: Option<u32>,
    pub faction_reputation: Option<i32>,
    pub task_6b3_state: Option<i32>,
    pub costume_appearance_valid: Option<(bool, bool)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EquipRejectionReason {
    InvalidSlot,
    LeftPearlPkMode,
    LeftPearlDuplicate,
    LeftPearlSpecialCap,
    SpecialMountRule,
    SlotLocked,
    ItemLocked,
    ZeroDurabilityCostume,
    FactionReputationInsufficient,
    Genre2RouteMismatch,
    GenreNotEquippable,
    Unidentified,
    NoviceCampRestricted,
    RouteMismatch,
    WrongSlot,
    FactionMismatch,
    CostumeSlotConflict,
    CostumeAppearanceInvalid,
    LevelTooLow,
    SexMismatch,
    FigureMismatch,
    WeaponTypeDisallowed,
    MijiSkillLevelTooLow,
    MultiSlotConflict,
}

enum StepResult {
    Continue,
    ShortCircuitMet,
    Done(EquipRequirements, Option<EquipRejectionReason>),
}

impl StepResult {
    fn reject(reason: EquipRejectionReason) -> Self {
        Self::Done(EquipRequirements::Unmet, Some(reason))
    }
}

/// Evaluates `KItemList::CanEquip` (`0x004fe960` / `0x00763f18`) Steps 1–21 in strict legacy order.
#[must_use]
pub fn evaluate_equip_requirements(
    item: &ItemInstance,
    catalog: &ItemCatalog,
    target_slot: EquipmentSlot,
    equipment: &EquipmentView<'_, '_>,
    ctx: Option<&EquipEligibilityContext>,
    skills: Option<&dyn EquipSkillLookup>,
) -> EquipRequirements {
    evaluate_equip_requirements_detailed(item, catalog, target_slot, equipment, ctx, skills).0
}

/// Evaluates `KItemList::CanEquip` (`0x004fe960` / `0x00763f18`) returning both tri-state status and rejection reason.
#[must_use]
pub fn evaluate_equip_requirements_detailed(
    item: &ItemInstance,
    catalog: &ItemCatalog,
    target_slot: EquipmentSlot,
    equipment: &EquipmentView<'_, '_>,
    ctx: Option<&EquipEligibilityContext>,
    skills: Option<&dyn EquipSkillLookup>,
) -> (EquipRequirements, Option<EquipRejectionReason>) {
    let Some(template) = catalog.get(item.key) else {
        return (EquipRequirements::Unknown, None);
    };
    let Some(ctx) = ctx else {
        return (EquipRequirements::Unknown, None);
    };

    let slot = target_slot.index();
    if usize::from(slot) >= EQUIP_SLOT_COUNT {
        return (
            EquipRequirements::Unmet,
            Some(EquipRejectionReason::InvalidSlot),
        );
    }

    if item.key.genre == 0 && item.key.detail == 0x7a {
        match check_left_pearl(template, target_slot, equipment, catalog, ctx) {
            StepResult::Continue => {}
            StepResult::ShortCircuitMet => return (EquipRequirements::Met, None),
            StepResult::Done(req, reason) => return (req, reason),
        }
    }

    match check_task_6b3_mount(template, slot, ctx.task_6b3_state) {
        StepResult::Continue => {}
        StepResult::ShortCircuitMet => return (EquipRequirements::Met, None),
        StepResult::Done(req, reason) => return (req, reason),
    }

    if let Some(lock_mask) = ctx.slot_lock_mask {
        let slot_bit = if slot < 32 { 1u32 << slot } else { 0 };
        if (lock_mask & slot_bit) != 0 {
            return (
                EquipRequirements::Unmet,
                Some(EquipRejectionReason::SlotLocked),
            );
        }
    }

    let (series, bit_flags, cur_durability) = match &item.details {
        Some(raw) => (
            raw.fields[0x04],
            u32::from_le_bytes([
                raw.fields[0x15],
                raw.fields[0x16],
                raw.fields[0x17],
                raw.fields[0x18],
            ]),
            u16::from_le_bytes([raw.fields[0x1c], raw.fields[0x1d]]),
        ),
        None => (0, 0, 0),
    };

    if (series & 0x80) != 0 {
        return (
            EquipRequirements::Unmet,
            Some(EquipRejectionReason::ItemLocked),
        );
    }
    if item.key.genre == 0 && matches!(item.key.detail, 0x6c..=0x6f) && cur_durability == 0 {
        return (
            EquipRequirements::Unmet,
            Some(EquipRejectionReason::ZeroDurabilityCostume),
        );
    }

    if let Some(rep) = ctx.faction_reputation {
        if rep < 0 {
            return (
                EquipRequirements::Unmet,
                Some(EquipRejectionReason::FactionReputationInsufficient),
            );
        }
    }

    if item.key.genre == 2 {
        return match check_genre_2_equip(item.key, template, slot, ctx.route) {
            StepResult::ShortCircuitMet => (EquipRequirements::Met, None),
            StepResult::Done(req, reason) => (req, reason),
            StepResult::Continue => (EquipRequirements::Met, None),
        };
    }

    if item.key.genre != 0 {
        return (
            EquipRequirements::Unmet,
            Some(EquipRejectionReason::GenreNotEquippable),
        );
    }

    // Books (0, 0x6b | 0x70) are marked identified at template init (0x004d006d).
    let is_identified = matches!(item.key.detail, 0x6b | 0x70) || (bit_flags & 0x01) != 0;
    if !is_identified {
        return (
            EquipRequirements::Unmet,
            Some(EquipRejectionReason::Unidentified),
        );
    }

    if template.require_non_novice_or_horse_kind() > 0 && route_to_camp(ctx.route) == 0 {
        return (
            EquipRequirements::Unmet,
            Some(EquipRejectionReason::NoviceCampRestricted),
        );
    }

    if let Some(req_route) = template.required_route().filter(|&r| r > 0) {
        if i16::from(ctx.route) != req_route {
            return (
                EquipRequirements::Unmet,
                Some(EquipRejectionReason::RouteMismatch),
            );
        }
    }

    match check_slot_and_costume_rules(item.key, template, slot, equipment, catalog, ctx) {
        StepResult::Continue => {}
        StepResult::ShortCircuitMet => return (EquipRequirements::Met, None),
        StepResult::Done(req, reason) => return (req, reason),
    }

    match check_effective_level(template, ctx) {
        StepResult::Continue => {}
        StepResult::ShortCircuitMet => return (EquipRequirements::Met, None),
        StepResult::Done(req, reason) => return (req, reason),
    }

    if let Some(req_sex) = template.required_sex().filter(|&s| s > 0) {
        if req_sex != i16::from(ctx.sex) {
            return (
                EquipRequirements::Unmet,
                Some(EquipRejectionReason::SexMismatch),
            );
        }
    }

    let req_figure = template.required_figure();
    if req_figure >= 0 && req_figure != i16::from(ctx.figure) {
        return (
            EquipRequirements::Unmet,
            Some(EquipRejectionReason::FigureMismatch),
        );
    }

    if (item.key.detail == 8 && ctx.sex == 2) || (item.key.detail == 10 && ctx.sex == 1) {
        return (
            EquipRequirements::Unmet,
            Some(EquipRejectionReason::SexMismatch),
        );
    }

    if slot == 2 && ctx.allowed_weapon_mask != 0 {
        let bit = 1u32.checked_shl(u32::from(item.key.detail)).unwrap_or(0);
        if (ctx.allowed_weapon_mask & bit) == 0 {
            return (
                EquipRequirements::Unmet,
                Some(EquipRejectionReason::WeaponTypeDisallowed),
            );
        }
    }

    if item.key.detail == 0x70 {
        if let Some(skill_id) = template
            .miji_skill_id()
            .and_then(|id| u16::try_from(id).ok())
            .filter(|&id| id > 0)
        {
            if let Some(info) = skills.and_then(|s| s.lookup_skill(skill_id)) {
                if matches!(info.style, 3 | 7) && info.level < 10 {
                    return (
                        EquipRequirements::Unmet,
                        Some(EquipRejectionReason::MijiSkillLevelTooLow),
                    );
                }
            }
        }
    }

    // Steps 20-21 (multi-slot mask & recursive sub-items, docs/evidence/character-equip-and-stat-actions.md §1.2):
    let mut occupied_equip_mask = 0u32;
    for (eq_slot, _) in equipment.iter() {
        let eq_idx = eq_slot.index();
        if eq_idx < 32 {
            occupied_equip_mask |= 1u32 << eq_idx;
        }
    }
    let self_bit = if slot < 32 { 1u32 << slot } else { 0 };
    let conflict_mask = equip_slot_mask(item, Some(target_slot), true) & !self_bit;
    if (conflict_mask & occupied_equip_mask) != 0 {
        return (
            EquipRequirements::Unmet,
            Some(EquipRejectionReason::MultiSlotConflict),
        );
    }

    for sub in item.attached_sub_items() {
        let Some(sub_slot) = default_slot(sub.key) else {
            return (
                EquipRequirements::Unmet,
                Some(EquipRejectionReason::InvalidSlot),
            );
        };
        let (req, reason) = evaluate_equip_requirements_detailed(
            sub,
            catalog,
            sub_slot,
            equipment,
            Some(ctx),
            skills,
        );
        if req != EquipRequirements::Met {
            return (req, reason);
        }
    }

    (EquipRequirements::Met, None)
}

/// Computes the occupied-slot bitmask for `item` and all attached sub-items (`KItemList::GetEquipSlotMask` `0x004cf350`).
#[must_use]
pub fn equip_slot_mask(
    item: &ItemInstance,
    slot: Option<EquipmentSlot>,
    include_self: bool,
) -> u32 {
    let resolved_slot = match slot {
        Some(s) => s,
        None => match default_slot(item.key) {
            Some(s) => s,
            None => return 0,
        },
    };
    let mut mask = 0u32;
    for sub in item.attached_sub_items() {
        mask |= equip_slot_mask(sub, None, true);
    }
    if include_self && resolved_slot.index() < 32 {
        mask |= 1u32 << resolved_slot.index();
    }
    mask
}

fn check_left_pearl(
    template: &ItemTemplate,
    target_slot: EquipmentSlot,
    equipment: &EquipmentView<'_, '_>,
    catalog: &ItemCatalog,
    ctx: &EquipEligibilityContext,
) -> StepResult {
    let Some(pk_mode) = ctx.pk_mode else {
        return StepResult::Done(EquipRequirements::Unknown, None);
    };
    if pk_mode != 0 {
        return StepResult::reject(EquipRejectionReason::LeftPearlPkMode);
    }

    let cand_group = template.pearl_group_5c().unwrap_or(0);
    let cand_type = template.pearl_type_60().unwrap_or(0);
    let cand_special = template.pearl_special_64().unwrap_or(0);
    let mut special_count: usize = 0;

    for slot_idx in 29u8..=35u8 {
        if slot_idx == target_slot.index() {
            continue;
        }
        let Some(equipped) = equipment.equipped(EquipmentSlot::new(slot_idx)) else {
            continue;
        };
        let Some(eq_tpl) = catalog.get(equipped.item.key) else {
            return StepResult::Done(EquipRequirements::Unknown, None);
        };
        let eq_group = eq_tpl.pearl_group_5c().unwrap_or(0);
        let eq_type = eq_tpl.pearl_type_60().unwrap_or(0);
        let eq_special = eq_tpl.pearl_special_64().unwrap_or(0);

        if eq_type == cand_type || eq_group == cand_group {
            return StepResult::reject(EquipRejectionReason::LeftPearlDuplicate);
        }
        if eq_special != 0 {
            special_count += 1;
        }
    }

    if cand_special != 0 && special_count >= 2 {
        return StepResult::reject(EquipRejectionReason::LeftPearlSpecialCap);
    }

    StepResult::Continue
}

fn check_task_6b3_mount(
    template: &ItemTemplate,
    slot: u8,
    task_6b3_state: Option<i32>,
) -> StepResult {
    let is_special_mount = template.require_non_novice_or_horse_kind() == 0x14 && slot == 10;
    match task_6b3_state {
        Some(2) => {
            if is_special_mount {
                StepResult::ShortCircuitMet
            } else {
                StepResult::reject(EquipRejectionReason::SpecialMountRule)
            }
        }
        Some(_) => {
            if is_special_mount {
                StepResult::reject(EquipRejectionReason::SpecialMountRule)
            } else {
                StepResult::Continue
            }
        }
        None => StepResult::Continue,
    }
}

fn check_genre_2_equip(key: ItemKey, template: &ItemTemplate, slot: u8, route: u8) -> StepResult {
    if !matches!(key.detail, 0x06 | 0x0b | 0x0f | 0x10 | 0x14) {
        return StepResult::reject(EquipRejectionReason::GenreNotEquippable);
    }
    if slot != 12 {
        return StepResult::reject(EquipRejectionReason::Genre2RouteMismatch);
    }
    let matched = match key.detail {
        0x0b => matches!(route, 0 | 6),
        0x0f => route == 18,
        0x10 => route == 21,
        0x14 => {
            (route == 30 && key.particular <= 99)
                || (route == 32 && (100..=199).contains(&key.particular))
        }
        0x06 => i16::from(route) == template.required_route().unwrap_or(0),
        _ => false,
    };
    if matched {
        StepResult::ShortCircuitMet
    } else {
        StepResult::reject(EquipRejectionReason::Genre2RouteMismatch)
    }
}

fn check_slot_and_costume_rules(
    key: ItemKey,
    template: &ItemTemplate,
    slot: u8,
    equipment: &EquipmentView<'_, '_>,
    catalog: &ItemCatalog,
    ctx: &EquipEligibilityContext,
) -> StepResult {
    let table_detail = EQUIP_DETAIL_TABLE[usize::from(slot)];
    if table_detail == -1 {
        if slot != 2 || key.detail >= 15 {
            return StepResult::reject(EquipRejectionReason::WrongSlot);
        }
        return StepResult::Continue;
    }

    let costume_type = template.costume_faction_type().unwrap_or(0);
    if matches!(table_detail, 0x6c | 0x6d)
        && (1..=10).contains(&costume_type)
        && costume_type != i32::from(route_to_faction(ctx.route))
    {
        return StepResult::reject(EquipRejectionReason::FactionMismatch);
    }

    if table_detail == 0x6d && costume_type == 11 {
        if equipment.equipped(EquipmentSlot::new(6)).is_some()
            || equipment.equipped(EquipmentSlot::new(8)).is_some()
        {
            return StepResult::reject(EquipRejectionReason::CostumeSlotConflict);
        }
    } else if table_detail == 0x6d
        && (1..=10).contains(&costume_type)
        && equipment.equipped(EquipmentSlot::new(8)).is_some()
    {
        return StepResult::reject(EquipRejectionReason::CostumeSlotConflict);
    }

    if table_detail == 0x6c && ctx.costume_appearance_valid.is_some_and(|(s6, _)| !s6) {
        return StepResult::reject(EquipRejectionReason::CostumeAppearanceInvalid);
    }
    if table_detail == 0x6e && ctx.costume_appearance_valid.is_some_and(|(_, s8)| !s8) {
        return StepResult::reject(EquipRejectionReason::CostumeAppearanceInvalid);
    }

    if table_detail != i16::from(key.detail) {
        return StepResult::reject(EquipRejectionReason::WrongSlot);
    }

    if costume_type == 1 {
        let opposite = match table_detail {
            0x6c => Some(EquipmentSlot::new(7)),
            0x6d => Some(EquipmentSlot::new(6)),
            _ => None,
        };
        if let Some(opp_slot) = opposite {
            if let Some(opp_item) = equipment.equipped(opp_slot) {
                let Some(opp_tpl) = catalog.get(opp_item.item.key) else {
                    return StepResult::Done(EquipRequirements::Unknown, None);
                };
                if opp_tpl.costume_faction_type().unwrap_or(0) != 1 {
                    return StepResult::reject(EquipRejectionReason::CostumeSlotConflict);
                }
            }
        }
    }

    StepResult::Continue
}

fn check_effective_level(template: &ItemTemplate, ctx: &EquipEligibilityContext) -> StepResult {
    let req_level = template.required_level().unwrap_or(0);
    if req_level <= 0 {
        return StepResult::Continue;
    }
    let effective_req = req_level - i32::from(ctx.equip_level_reduction);
    let base_level = i32::from(ctx.level);
    match ctx.reborn_count {
        Some(reborn) => {
            let effective_level = base_level + i32::from(reborn) * 100;
            if effective_req > effective_level {
                StepResult::reject(EquipRejectionReason::LevelTooLow)
            } else {
                StepResult::Continue
            }
        }
        None => {
            if effective_req > base_level {
                StepResult::Done(EquipRequirements::Unknown, None)
            } else {
                StepResult::Continue
            }
        }
    }
}
