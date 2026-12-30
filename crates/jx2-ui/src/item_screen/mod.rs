mod binding;
mod constants;
mod controller;
mod f3_tab0;
mod f3_tab1_base;
mod f3_tab2_pet;
mod f3_tab3_4_social;
mod geometry;
mod layouts;
mod stat_alloc;
#[cfg(test)]
mod tests;
mod tooltip;

pub use binding::{
    bind_legacy_f3_widgets, bind_legacy_f4_lock_op_widgets, bind_legacy_f4_sort_prompt,
    bind_legacy_f4_widgets,
};
pub use constants::{
    is_f3_screen_hash, is_f4_primary_hash, is_f4_screen_hash, DEFAULT_STAT_CAP, F3_EQUIPMENT_HASH,
    F4_INVENTORY_HASH, FATIGUE_LOCK_SECS, LEGACY_F3_EQUIP_HASH, LEGACY_F3_FRAME_HASH,
    LEGACY_F3_TAB1_BASE_INFO_HASH, LEGACY_F3_TAB2_PET_HASH, LEGACY_F3_TAB3_MASTER_PRENTICE_HASH,
    LEGACY_F3_TAB4_MARRIAGE_HASH, LEGACY_F4_EXT_BAG_HASH, LEGACY_F4_INVENTORY_HASH,
    LEGACY_F4_LOCK_OP_HASH, LEGACY_PROMPT_HASH, SCRIPT_F3_CLOSE, SCRIPT_F3_CLOSE_ATTR2,
    SCRIPT_F3_FORCE_UNLOCK, SCRIPT_F3_ITEM_UNLOCKING, SCRIPT_F3_LEVEL_UP, SCRIPT_F3_LEVEL_UP_FAIR,
    SCRIPT_F3_MP_CHANGE_WORDS, SCRIPT_F3_MP_CREATE_TASK, SCRIPT_F3_OPEN_ATTR2,
    SCRIPT_F3_OPEN_LEFT_PEARL, SCRIPT_F3_PET_ACTION_PREFIX, SCRIPT_F3_TAB_0, SCRIPT_F3_TAB_1,
    SCRIPT_F3_TAB_2, SCRIPT_F3_TAB_3, SCRIPT_F3_TAB_4, SCRIPT_F3_TITLE_DROPDOWN,
    SCRIPT_F3_TOGGLE_COAT, SCRIPT_F3_TURN_LEFT, SCRIPT_F3_TURN_RIGHT, SCRIPT_F4_CLOSE,
    SCRIPT_F4_EXT_CLOSE, SCRIPT_F4_EXT_NEXT_PAGE, SCRIPT_F4_EXT_PREV_PAGE, SCRIPT_F4_EX_BAG,
    SCRIPT_F4_LOCK, SCRIPT_F4_LOCK_OP_CLOSE, SCRIPT_F4_LOCK_OP_CONFIRM_UNLOCK,
    SCRIPT_F4_LOCK_OP_UNLOCK, SCRIPT_F4_OPEN_F3, SCRIPT_F4_PASSWORD, SCRIPT_F4_SEPARATE_ITEM,
    SCRIPT_F4_SORT, SCRIPT_F4_SORT_CANCEL, SCRIPT_F4_SORT_CONFIRM, SCRIPT_F4_STALL,
};
pub(crate) use constants::{EXT_BAG_BASE_ROW, INVENTORY_GRID_COLS, INVENTORY_GRID_ROWS};
pub use controller::{ItemScreenController, ItemScreenInput};
pub use f3_tab2_pet::f3_tab2_pet_button_rects;
pub(crate) use geometry::{equipment_slot_rect, topmost_item_screen};
pub use geometry::{
    ext_bag_visible_rows, f3_equip_slot_at, f3_paperdoll_rect, f3_pet_view_rect, f4_bag_cell_at,
    f4_bag_cell_at_for_page,
};
pub use layouts::{compose_legacy_f3_layout, item_screen_layouts, prepare_legacy_f4_layout};
pub use stat_alloc::{StatAllocationAction, StatAllocationDraft};
pub use tooltip::{
    build_item_tooltip_lines, build_item_tooltip_lines_for_session, draw_item_tooltip_lines,
    format_vietnamese_price, measure_tooltip_lines_size, split_affix_rich_text, ItemTooltipInput,
    TooltipLine, TooltipSpan,
};

#[cfg(test)]
pub(crate) use geometry::inventory_cell_at;
#[cfg(test)]
pub(crate) use geometry::inventory_cell_rect;
