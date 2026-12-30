/// Layout hash for the synthetic F3 Equipment window.
pub const F3_EQUIPMENT_HASH: u32 = 0x4a58_3203;
/// Layout hash for the synthetic F4 Inventory window.
pub const F4_INVENTORY_HASH: u32 = 0x4a58_3204;

/// Legacy F3 parent frame layout (`\ui\第三版\主界面-玩家信息分页-公用底图.ini`).
pub const LEGACY_F3_FRAME_HASH: u32 = 0x7a35_dec6;
/// Legacy F3 equipment/attributes tab (`\ui\第三版\主界面-玩家信息分页-属性装备.ini`).
pub const LEGACY_F3_EQUIP_HASH: u32 = 0x3c65_2479;
/// Legacy F3 base info tab (`\ui\第三版\主界面-玩家信息分页-基本.ini`).
pub const LEGACY_F3_TAB1_BASE_INFO_HASH: u32 = 0xc755_37f6;
/// Legacy F3 pet tab (`\ui\第三版\主界面-玩家信息分页-宠物.ini`).
pub const LEGACY_F3_TAB2_PET_HASH: u32 = 0x8c1b_9a5e;
/// Legacy F3 master/prentice tab (`\ui\第三版\主界面-玩家信息分页-师徒.ini`).
pub const LEGACY_F3_TAB3_MASTER_PRENTICE_HASH: u32 = 0xe88e_6ea9;
/// Legacy F3 marriage tab (`\ui\第三版\主界面-玩家信息分页-婚姻.ini`).
pub const LEGACY_F3_TAB4_MARRIAGE_HASH: u32 = 0x7da8_d02b;
/// Legacy F4 primary inventory (`\ui\第三版\主界面-物品栏.ini`).
pub const LEGACY_F4_INVENTORY_HASH: u32 = 0x4b75_93bb;
/// Legacy F4 extension bag (`\ui\第三版\主界面-物品栏-扩展.ini`).
pub const LEGACY_F4_EXT_BAG_HASH: u32 = 0x0fd2_045a;
/// Legacy F4 item lock selector modal (`\ui\第三版\物品锁定选择.ini`).
pub const LEGACY_F4_LOCK_OP_HASH: u32 = 0xb080_9fc5;
/// Legacy prompt confirmation modal (`\ui\第三版\提示.ini`).
pub const LEGACY_PROMPT_HASH: u32 = 0x6c93_2e86;

pub const SCRIPT_F3_CLOSE: &str = "ItemF3Close()";
pub const SCRIPT_F3_TAB_0: &str = "__jx2_f3_tab_0";
pub const SCRIPT_F3_TAB_1: &str = "__jx2_f3_tab_1";
pub const SCRIPT_F3_TAB_2: &str = "__jx2_f3_tab_2";
pub const SCRIPT_F3_TAB_3: &str = "__jx2_f3_tab_3";
pub const SCRIPT_F3_TAB_4: &str = "__jx2_f3_tab_4";
pub const SCRIPT_F3_TURN_LEFT: &str = "__jx2_f3_turn_left";
pub const SCRIPT_F3_TURN_RIGHT: &str = "__jx2_f3_turn_right";
pub const SCRIPT_F3_TOGGLE_COAT: &str = "__jx2_f3_toggle_coat";
pub const SCRIPT_F3_TITLE_DROPDOWN: &str = "__jx2_f3_title_dropdown";
pub const SCRIPT_F3_LEVEL_UP: &str = "__jx2_f3_level_up";
pub const SCRIPT_F3_LEVEL_UP_FAIR: &str = "__jx2_f3_level_up_fair";
pub const SCRIPT_F3_OPEN_LEFT_PEARL: &str = "__jx2_f3_open_left_pearl";
pub const SCRIPT_F3_OPEN_ATTR2: &str = "__jx2_f3_open_attr2";
pub const SCRIPT_F3_CLOSE_ATTR2: &str = "__jx2_f3_close_attr2";
pub const SCRIPT_F3_PET_ACTION_PREFIX: &str = "__jx2_f3_pet_action:";
pub const SCRIPT_F3_MP_CREATE_TASK: &str = "__jx2_f3_mp_create_task";
pub const SCRIPT_F3_MP_CHANGE_WORDS: &str = "__jx2_f3_mp_change_words";
pub const SCRIPT_F3_FORCE_UNLOCK: &str = "OpenForceUnlock()";
pub const SCRIPT_F3_ITEM_UNLOCKING: &str = "ItemUnlocking()";
pub(super) const SCRIPT_F3_TABS: [&str; 5] = [
    SCRIPT_F3_TAB_0,
    SCRIPT_F3_TAB_1,
    SCRIPT_F3_TAB_2,
    SCRIPT_F3_TAB_3,
    SCRIPT_F3_TAB_4,
];
pub const SCRIPT_F4_CLOSE: &str = "ItemF4Close()";
pub const SCRIPT_F4_OPEN_F3: &str = "ItemF4OpenF3()";
pub const SCRIPT_F4_EX_BAG: &str = "ItemF4ExBag()";
pub const SCRIPT_F4_SORT: &str = "ItemF4Sort()";
pub const SCRIPT_F4_SORT_CONFIRM: &str = "ItemF4SortConfirm()";
pub const SCRIPT_F4_SORT_CANCEL: &str = "ItemF4SortCancel()";
pub const SCRIPT_F4_STALL: &str = "ItemF4Stall()";
pub const SCRIPT_F4_LOCK: &str = "ItemF4Lock()";
pub const SCRIPT_F4_LOCK_OP_CLOSE: &str = "ItemF4LockOpClose()";
pub const SCRIPT_F4_LOCK_OP_UNLOCK: &str = "ItemF4LockOpUnlock()";
pub const SCRIPT_F4_LOCK_OP_CONFIRM_UNLOCK: &str = "ConfirmUnlock()";
pub const SCRIPT_F4_PASSWORD: &str = "ItemF4Password()";
pub const SCRIPT_F4_EXT_CLOSE: &str = "ItemF4ExtClose()";
pub const SCRIPT_F4_SEPARATE_ITEM: &str = "SeparateItem()";
pub const SCRIPT_F4_EXT_PREV_PAGE: &str = "ExBagPrevPage()";
pub const SCRIPT_F4_EXT_NEXT_PAGE: &str = "ExBagNextPage()";

/// Returns `true` when `hash` identifies a synthetic or legacy F3 equipment window.
pub const fn is_f3_screen_hash(hash: u32) -> bool {
    matches!(
        hash,
        F3_EQUIPMENT_HASH | LEGACY_F3_FRAME_HASH | LEGACY_F3_EQUIP_HASH
    )
}

/// Returns `true` when `hash` identifies a synthetic or legacy F4 inventory or extension bag window.
pub const fn is_f4_screen_hash(hash: u32) -> bool {
    matches!(
        hash,
        F4_INVENTORY_HASH | LEGACY_F4_INVENTORY_HASH | LEGACY_F4_EXT_BAG_HASH
    )
}

/// Returns `true` when `hash` identifies the primary F4 inventory window.
pub const fn is_f4_primary_hash(hash: u32) -> bool {
    matches!(hash, F4_INVENTORY_HASH | LEGACY_F4_INVENTORY_HASH)
}

pub(crate) const INVENTORY_GRID_COLS: u16 = 5;
pub(crate) const INVENTORY_GRID_ROWS: u16 = 12;
pub(crate) const EXT_BAG_BASE_ROW: u16 = 6;

pub(super) const EQUIP_COLUMNS: usize = 4;

/// Default per-stat allocation cap for non-reborn characters (`0x15e`).
pub const DEFAULT_STAT_CAP: i32 = 350;
/// Anti-addiction fatigue threshold in seconds blocking stat allocation (`0x4650` = 18,000 s).
pub const FATIGUE_LOCK_SECS: u32 = 0x4650;
