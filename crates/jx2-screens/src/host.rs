mod alerts;
mod arena;
mod battlefield;
mod bounty;
mod charm;
mod chat;
mod collection;
mod crafting;
mod enhance;
mod fair;
mod friends;
mod guild;
mod help;
mod ib_shop;
mod item_protection;
mod left_pearl;
mod mail;
mod meridian;
mod momentum;
mod parade_item;
mod party;
mod pet_book;
mod pet_compose;
mod player_interact;
mod pop_large_msg;
mod quest_log;
mod role_status_hud;
mod shop;
mod skill_screen;
mod stall;
mod storage;
pub(crate) mod trade;
pub(crate) mod ui_helpers;
mod world_huds;

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::audio_director::WorldAudioDirector;
use crate::bishop_session::{
    auth_error_info_string_id, BishopEvent, BishopSession, RealmCatalog, RealmEntry,
};
use crate::connect_info::{
    bind_legacy_connect_info_widgets, prepare_legacy_connect_info_layout, ConnectInfoModal,
    ConnectInfoStage, ConnectReturnTarget, InfoStringTable, LEGACY_CONNECT_INFO_HASH,
    SCRIPT_CONNECT_INFO_ACTIVE, SCRIPT_CONNECT_INFO_CANCEL, SCRIPT_CONNECT_INFO_CANCEL_DEL_ROLE,
    SCRIPT_CONNECT_INFO_CONFIRM, SCRIPT_CONNECT_INFO_CONTINUE, SCRIPT_CONNECT_INFO_DEL_ROLE,
    SCRIPT_CONNECT_INFO_UNLOCK, SCRIPT_CONNECT_INFO_WEB,
};
use crate::equip_shop_panel;
use crate::game_transport::{GameServerTransport, GameTransportEvent};
use crate::loading::{KUiLoadingState, LEGACY_LOADING_HASH};
use crate::login::bind_legacy_widget;
use crate::login::{
    bind_legacy_login_bg_widgets, bind_legacy_login_widgets, bind_legacy_realm_select_widgets,
    is_login_hash, is_realm_select_hash, login_layout, prepare_legacy_logo_layout,
    select_legacy_login_bg, server_list_page_size, LoginScreen, RealmClickOutcome, SubmitAttempt,
    LEGACY_LOGIN_BG_HASH, LEGACY_LOGIN_HASH, LEGACY_LOGO_HASH, LEGACY_REALM_SELECT_HASH,
    LOGIN_SCREEN_HASH, SCRIPT_LOGIN_CANCEL, SCRIPT_LOGIN_SUBMIT, SCRIPT_OPEN_REALM_SELECT,
    SCRIPT_REALM_CANCEL, SCRIPT_REALM_CONFIRM, SCRIPT_REALM_NEXT, SCRIPT_REALM_PREV,
    SCRIPT_TOGGLE_MINI_KEYBOARD, SCRIPT_TOGGLE_REMEMBER,
};
use crate::npc_dialog_panel;
use crate::offline_trade_panel;
use crate::options::{
    bind_legacy_options_widgets, bind_legacy_system_menu_widgets, is_options_hash,
    is_system_menu_hash, options_layout, OptionsRuntimeToggles, OptionsScreen, SettingsSink,
    SharedAudioEngine, LEGACY_OPTIONS_HASH, LEGACY_SYSTEM_MENU_HASH, OPTIONS_SCREEN_HASH,
    SCRIPT_OPT_AMBIENT_DEC, SCRIPT_OPT_AMBIENT_INC, SCRIPT_OPT_APPLY, SCRIPT_OPT_CANCEL,
    SCRIPT_OPT_DEFAULT, SCRIPT_OPT_MODE_BORDERLESS, SCRIPT_OPT_MODE_WINDOWED, SCRIPT_OPT_MUSIC_DEC,
    SCRIPT_OPT_MUSIC_INC, SCRIPT_OPT_POP_MENU, SCRIPT_OPT_RES_NEXT, SCRIPT_OPT_SFX_DEC,
    SCRIPT_OPT_SFX_INC, SCRIPT_OPT_TOGGLE_ENHANCE, SCRIPT_OPT_TOGGLE_EXCHANGE,
    SCRIPT_OPT_TOGGLE_GAME_HELP, SCRIPT_OPT_TOGGLE_HIDE_NEAR, SCRIPT_OPT_TOGGLE_LIGHT,
    SCRIPT_OPT_TOGGLE_OUTFITS, SCRIPT_OPT_VOL_DEC, SCRIPT_OPT_VOL_INC,
};
use crate::role_preview::{
    RolePreviewState, RolePreviewTarget, DEFAULT_PREVIEW_TURN_STEP_RAD, DEFAULT_PREVIEW_YAW_RAD,
    LEGACY_CAMERA_LOOK_AT_Y, PREVIEW_FEET_FRAC_FROM_TOP, PREVIEW_ORTHO_WORLD_HEIGHT,
    PREVIEW_ORTHO_WORLD_WIDTH,
};
use crate::role_select::{
    bind_legacy_create_role_widgets, bind_legacy_role_select_widgets, compute_cover_rect,
    create_role_layout, has_legacy_sprite, is_create_role_hash, is_role_select_hash,
    panel_clip_rect, prepend_panel_background, role_select_layout, RoleSelectScreen,
    CREATE_ROLE_HASH, LEGACY_CREATE_ROLE_HASH, LEGACY_ROLE_SELECT_HASH, ROLE_SELECT_HASH,
    SCRIPT_ROLE_BODY_0, SCRIPT_ROLE_BODY_1, SCRIPT_ROLE_BODY_2, SCRIPT_ROLE_BODY_3,
    SCRIPT_ROLE_CREATE_BACK, SCRIPT_ROLE_CREATE_OPEN, SCRIPT_ROLE_CREATE_SUBMIT,
    SCRIPT_ROLE_DELETE, SCRIPT_ROLE_ENTER, SCRIPT_ROLE_SCROLL_DOWN, SCRIPT_ROLE_SCROLL_UP,
    SCRIPT_ROLE_SELECT_CANCEL, SCRIPT_ROLE_SLOT_0, SCRIPT_ROLE_SLOT_1, SCRIPT_ROLE_SLOT_2,
    SCRIPT_ROLE_TRANSFER, SCRIPT_ROLE_TURN_LEFT, SCRIPT_ROLE_TURN_RIGHT, SCRIPT_ROLE_VIRTUAL_CLICK,
};
use crate::script_bridge::{
    classify_open_target, classify_switch_target, init_world_shortcuts,
    init_world_shortcuts_with_vfs, key_event_to_shortcut, mouse_event_to_shortcut,
    parse_rich_text_link_script, try_handle_slash_or_auto_command, OpenTarget, RichTextLinkCommand,
    SlashCommandOutcome, SwitchTarget,
};
use crate::world_map_runtime::WorldMapRuntime;
use crate::world_overlays;
use crate::world_picking::{self, WorldHoverTarget};
use jx2_app::config::WindowMode;
use jx2_app::input::{InputEvent, InputPipeline, MouseButton, VirtualCanvas};
use jx2_app::keycodes::KeyCode;
use jx2_app::user_settings::RoleUiConfig;
use jx2_app::{
    estimate_item_repair_price, ActiveNpcDialogView, AutomationOutcome, BuyerStallStage,
    CombatAction, CombatInputOutcome, CombatInputRouter, CommonInputView, DoScriptAction,
    GameSession, GameSessionParityExt, IncomingInteractiveRequest, ItemSessionSetupError,
    ParityS2cEvent, SellerStallStage, ShopError, ShopRepairMode, ShortcutProfile, StallError,
    StorageBoxRequest, StorageError, SystemMessageEvent, TradeError, TradeStage,
    SHOP_MIN_BUY_COUNT, STORAGE_GRID_HEIGHT, TRADE_GRID_HEIGHT, TRADE_GRID_WIDTH,
};
use jx2_item::{
    default_profile_rooms, EquipRequirements, EquipmentSlot, InventoryLocation,
    ItemAttributeTables, ItemKey, EQUIP_SLOT_COUNT, ROOM_BAG, ROOM_STORAGE, ROOM_TRADE_SELF,
};
use jx2_protocol::bishop::BishopEnterGameInfo;
use jx2_protocol::bishop::{BishopDynamicPasswordChallenge, BishopRoleEntry};
use jx2_protocol::{C2sIdentifyItem, ClientPacket, ProtocolDispatcher, S2cOpenUiSync};
use jx2_render::{ActiveRegionGrid, IsometricCamera, NpcResRegistry, ScreenCoord, WorldMpsCoord};
use jx2_script::{MouseBindingKind, ScriptError, ScriptHostCommand, ShortcutRuntime};
use jx2_social::{ChatSendError, ChatSendRequest, ChatTabFilter};
use jx2_text::{
    font::{AsfAlphaMode, AsfFont, FontSet},
    TextError,
};
use jx2_ui::layout::{RawValue, WndClass};
use jx2_ui::render::{
    append_solid_box, collect_sprite_keys, PakSpriteSource, SpriteDimensions, SpriteError,
    SpriteKey,
};
use jx2_ui::tree::WidgetState;
use jx2_ui::widgets::{MemoryClipboard, TextMetrics};
use jx2_ui::{
    bind_legacy_f3_widgets, bind_legacy_f4_lock_op_widgets, bind_legacy_f4_sort_prompt,
    bind_legacy_f4_widgets, compose_legacy_f3_layout, effect_view_spec, ext_bag_visible_rows,
    f3_equip_slot_at, f3_paperdoll_rect, f3_pet_view_rect, f4_bag_cell_at_for_page,
    is_f3_screen_hash, is_f4_primary_hash, is_f4_screen_hash, item_screen_layouts,
    load_layout_from_pak, model_view_spec, parse_layout, prepare_legacy_f4_layout, DawnUiShell,
    DrawItem, DrawList, EffectViewState, ExternalTextureId, ItemScreenController, ItemScreenInput,
    LayoutDoc, LayoutLoader, ModelViewState, OpenScreen, PointI, RectI, ScreenLayer, ShellResult,
    StatAllocationAction, UiAction, UiError, UiEvent, UiTextCmd, WidgetFlags, WidgetId,
    DRAG_THRESHOLD, DYNAMIC_VIEW_TEXTURE_ID_BASE, F3_EQUIPMENT_HASH, F3_PAPERDOLL_TEXTURE_ID,
    F3_PET_VIEW_TEXTURE_ID, F4_INVENTORY_HASH, IB_PREVIEW_TEXTURE_ID, LEGACY_F3_EQUIP_HASH,
    LEGACY_F3_FRAME_HASH, LEGACY_F3_TAB1_BASE_INFO_HASH, LEGACY_F3_TAB2_PET_HASH,
    LEGACY_F3_TAB3_MASTER_PRENTICE_HASH, LEGACY_F3_TAB4_MARRIAGE_HASH, LEGACY_F4_EXT_BAG_HASH,
    LEGACY_F4_INVENTORY_HASH, LEGACY_F4_LOCK_OP_HASH, LEGACY_PROMPT_HASH, SCRIPT_F3_CLOSE,
    SCRIPT_F3_FORCE_UNLOCK, SCRIPT_F3_ITEM_UNLOCKING, SCRIPT_F3_TAB_0, SCRIPT_F3_TAB_1,
    SCRIPT_F3_TAB_2, SCRIPT_F3_TAB_3, SCRIPT_F3_TAB_4, SCRIPT_F3_TITLE_DROPDOWN,
    SCRIPT_F3_TOGGLE_COAT, SCRIPT_F3_TURN_LEFT, SCRIPT_F3_TURN_RIGHT, SCRIPT_F4_CLOSE,
    SCRIPT_F4_EXT_CLOSE, SCRIPT_F4_EXT_NEXT_PAGE, SCRIPT_F4_EXT_PREV_PAGE, SCRIPT_F4_EX_BAG,
    SCRIPT_F4_LOCK, SCRIPT_F4_LOCK_OP_CLOSE, SCRIPT_F4_LOCK_OP_CONFIRM_UNLOCK,
    SCRIPT_F4_LOCK_OP_UNLOCK, SCRIPT_F4_OPEN_F3, SCRIPT_F4_PASSWORD, SCRIPT_F4_SEPARATE_ITEM,
    SCRIPT_F4_SORT, SCRIPT_F4_SORT_CANCEL, SCRIPT_F4_SORT_CONFIRM, SCRIPT_F4_STALL,
};
use jx2_vfs::{PakArchive, Vfs, VirtualFileSystem};
use jx2_world::{
    EntityVisibility, NpcDoing, NpcKind, OverheadDisplayOptions, RelationContext, RelationOutcome,
    RelationRaw, RenderFrame, SkillTable, VisibilityOutcome, WorldSimulation,
    COMMON_MOVEMENT_SKILL_HASH, SKILL_BRANCH_HASHES,
};

pub use crate::world_overlays::{CHAT_BUBBLE_DRAW_TAG, QUEST_MARKER_DRAW_TAG};

pub use crate::minimap::{
    parse_shichen_names, sync_minimap_widgets, LEGACY_MINIMAP_HASH, LEGACY_TIME_SETTING_INI_HASH,
};
pub use crate::world_map::{
    LEGACY_INPUT_POS_HASH, LEGACY_REGIONAL_MAP_HASH, LEGACY_WORLD_MAP_HASH,
};
pub use arena::LEGACY_XVX_3V3_HASH;
pub use battlefield::LEGACY_TOP_SCORE_HASH;
pub use charm::{
    prepare_charm_frame_pak_doc, prepare_charm_main_pak_doc, prepare_charm_rank_pak_doc,
    LEGACY_CHARM_FRAME_HASH, LEGACY_CHARM_MAIN_HASH, LEGACY_CHARM_RANK_HASH,
};
pub use chat::{
    apply_role_button_sprite, ITEM_LINK_TOOLTIP_DRAW_TAG, LEGACY_CHAT_PANEL_HASH,
    LEGACY_FACE_SELECTOR_HASH, LEGACY_PLAYER_INTERACT_HASH,
};
pub use collection::{
    compose_legacy_collection_layout, LEGACY_COLLECTION_COLLECT_HASH,
    LEGACY_COLLECTION_EXHIBIT_HASH,
};
pub use fair::{
    prepare_fair_help_pak_doc, prepare_fair_pak_doc, LEGACY_FAIR_HASH, LEGACY_FAIR_HELP_HASH,
};
pub use guild::{
    LEGACY_GUILD_PANEL_HASH, LEGACY_TONG_ATTRIBUTES_HASH, LEGACY_TONG_CREATE_CONFIRM_HASH,
    LEGACY_TONG_CREATE_SHEET_HASH, LEGACY_TONG_GET_STRING_HASH, LEGACY_TONG_MELEE_HASH,
    LEGACY_TONG_UPDATE_TITLE_NAME_HASH,
};
pub use ib_shop::{
    extract_vip_level_thresholds, format_ib_last_pay_ini, parse_ib_last_pay_ini,
    prepare_ib_preview_doc, IbLastPayEntry, IbShopTab, LEGACY_IB_FRAME_HASH,
    LEGACY_IB_MAIN_BUTTON_HASH, LEGACY_IB_NAV_HASH, LEGACY_IB_OTHER_TYPE_HASH,
    LEGACY_IB_PREVIEW_HASH, LEGACY_IB_RESULT_HASH, LEGACY_IB_SILVER_HASH,
};
pub use meridian::prepare_meridian_pak_doc;
pub use momentum::{prepare_momentum_pak_doc, LEGACY_MOMENTUM_HASH};
pub use party::{LEGACY_PARTY_HUD_HASH, LEGACY_PARTY_PANEL_HASH, PARTY_HUD_TOOLTIP_DRAW_TAG};
pub use pet_book::{prepare_pet_book_pak_doc, LEGACY_PET_BOOK_HASH};
pub use pet_compose::{prepare_pet_compose_pak_doc, LEGACY_PET_COMPOSE_HASH};
pub use player_interact::PLAYER_SOCIAL_MENU_DRAW_TAG;
pub use pop_large_msg::{
    prepare_legacy_large_msg_layout, prepare_legacy_pop_frame_layout, LEGACY_LARGE_MSG_HASH,
    LEGACY_POP_FRAME_HASH,
};
pub use quest_log::{
    compose_legacy_quest_log_layout, prepare_legacy_task_cancel_layout,
    LEGACY_F11_QUEST_FRAME_HASH, LEGACY_F11_QUEST_PAGE_HASH, LEGACY_TASK_CANCEL_HASH,
};
pub use role_status_hud::{
    bind_legacy_role_status_widgets, compute_banked_exp_progress, draw_legacy_role_status_overlay,
    format_status_remaining_time, format_status_tooltip_duration,
    prepare_legacy_role_status_layout, sync_role_status_bar_text_visibility, sync_role_status_hud,
    LEGACY_ROLE_STATUS_HASH, ROLE_STATUS_TOOLTIP_DRAW_TAG, SCRIPT_ROLE_STATUS_RANK,
    SCRIPT_ROLE_STATUS_TOGGLE_TEXT,
};
pub use shop::{
    LEGACY_SHOP_BUY_MODAL_HASH, LEGACY_SHOP_PANEL_HASH, LEGACY_SHOP_REPAIR_MODAL_HASH,
    LEGACY_SHOP_SELL_MODAL_HASH,
};
pub use skill_screen::{
    bind_legacy_quickbar_widgets, bind_legacy_skill_bar_widgets, compose_legacy_f5_layout,
    compose_legacy_f5_layout_with_tabs, draw_legacy_skill_bar_overlay,
    draw_skill_tree_popup_overlay, legacy_quickbar_slot_target_at,
    prepare_legacy_book_appendix_layout, prepare_legacy_quickbar_layout,
    prepare_legacy_select_skill_level_layout, prepare_legacy_skill_bar_layout,
    resolve_live_skill_recipe_open, skill_tree_popup_skill_at, F5BgBtnInfo, LiveSkillRecipeOpen,
    SkillBarSelectorMode, SkillBarSelectorState, F5_INFO_HASH, LEGACY_BOOK_APPENDIX_HASH,
    LEGACY_F5_BOOK_HASH, LEGACY_F5_FRAME_HASH, LEGACY_F5_LIVE_SKILL_HASH, LEGACY_QUICKBAR_HASH,
    LEGACY_SELECT_SKILL_LEVEL_HASH, LEGACY_SKILL_BAR_HASH, LEGACY_SKILL_TREE_POPUP_HASH,
    SCRIPT_F5_LIVE_CRAFT_BASE, SCRIPT_F5_LIVE_CRAFT_SLOTS, SCRIPT_F5_TABS,
};
pub use stall::{
    LEGACY_STALL_BUY_CONFIRM_HASH, LEGACY_STALL_BUY_PANEL_HASH, LEGACY_STALL_MANAGE_PANEL_HASH,
    LEGACY_STALL_PRICE_MODAL_HASH,
};
pub use storage::{
    LEGACY_STORAGE_DEPOSIT_HASH, LEGACY_STORAGE_PANEL_HASH, LEGACY_STORAGE_PW_ASK_HASH,
    LEGACY_STORAGE_PW_CHANGE_HASH, LEGACY_STORAGE_PW_SET_HASH, LEGACY_STORAGE_WITHDRAW_HASH,
};
pub use trade::{LEGACY_TRADE_INVITE_HASH, LEGACY_TRADE_PANEL_HASH};
use winit::event::{ElementState, WindowEvent};
use winit::keyboard::PhysicalKey;
pub use world_huds::{
    bind_legacy_gather_progress_widgets, bind_legacy_interactive_bar_widgets,
    bind_legacy_news_message_widgets, bind_legacy_sys_msg_centre_widgets,
    bind_legacy_system_status_widgets, draw_gather_progress_overlay, draw_interactive_bar_overlay,
    interactive_bar_show_counter, prepare_legacy_gather_progress_layout,
    prepare_legacy_interactive_bar_layout, prepare_legacy_news_message_layout,
    prepare_legacy_sys_msg_centre_layout, prepare_legacy_system_status_layout,
    sync_interactive_bar_battlefield_button, sync_interactive_bar_life_energy,
    sync_news_message_hud, sync_sys_msg_centre_hud, sync_system_status_hud, sys_msg_slot_at_point,
    SysMsgCategory, SysMsgCentreState, SysMsgEntry, LEGACY_ANTI_ENTHRALLMENT_HASH,
    LEGACY_CARRY_ALERT_HASH, LEGACY_COMPOSE_PROGRESS_HASH, LEGACY_DEFAULT_MESSAGE_HASH,
    LEGACY_EQUIP_REPAIR_ALERT_HASH, LEGACY_GATHER_PROGRESS_HASH, LEGACY_INTERACTIVE_BAR_HASH,
    LEGACY_NEWS_MESSAGE_HASH, LEGACY_NOTICE_FUNC_ZONE_HASH, LEGACY_SYSTEM_STATUS_HASH,
    LEGACY_SYS_MSG_CENTRE_HASH, SCRIPT_INTERACTIVE_ADD_FRIEND, SCRIPT_INTERACTIVE_BATTLEFIELD,
    SCRIPT_INTERACTIVE_DAILY_GUIDE, SCRIPT_INTERACTIVE_EXPAND, SCRIPT_INTERACTIVE_FOLLOW,
    SCRIPT_INTERACTIVE_HELP, SCRIPT_INTERACTIVE_PARTY, SCRIPT_INTERACTIVE_STALL,
    SCRIPT_INTERACTIVE_STATE_CHESS, SCRIPT_INTERACTIVE_TRADE, SCRIPT_INTERACTIVE_UNEXPAND,
    SCRIPT_INTERACTIVE_VIEW_EQUIP, SCRIPT_INTERACTIVE_WHISPER, SYS_MSG_EXPIRY_MS,
    SYS_MSG_SLOT_COUNT,
};

pub const STARTUP_HASH: u32 = 0x4A58_3501;
pub(crate) const SYSTEM_MENU_HASH: u32 = 0x4A58_3502;
const WORLD_CAMERA_ZOOM_STEP: i32 = 500;
const F4_SORT_CONFIRM_MODAL_HASH: u32 = 0x4A58_3525;
const F4_SORT_BTN_GEOM: (i32, i32, i32, i32) = (16, 342, 56, 20);
const F4_SORT_CONFIRM_BTN_GEOM: (i32, i32, i32, i32) = (14, 84, 128, 26);
const F4_SORT_CANCEL_BTN_GEOM: (i32, i32, i32, i32) = (158, 84, 128, 26);

const F4_SORT_CONFIRM_MODAL_INI: &[u8] = b"\
[Main]\n\
._WndType=WndWindow\n\
Left=250\n\
Top=160\n\
Width=300\n\
Height=132\n\
\n\
[Title]\n\
._WndType=WndText\n\
._Parent=Main\n\
Left=14\n\
Top=8\n\
Width=240\n\
Height=20\n\
Font=12\n\
Color=255,255,255\n\
$Text=SORT INVENTORY\n";

fn f4_sort_confirm_modal_layout() -> LayoutDoc {
    parse_layout(F4_SORT_CONFIRM_MODAL_INI, F4_SORT_CONFIRM_MODAL_HASH)
}

const CLOSE_STARTUP_SCRIPT: &str = "CloseStartup()";
const SCRIPT_OPEN_OPTIONS: &str = "OpenOptions()";
const SCRIPT_EXIT_GAME: &str = "ExitGame()";
const SCRIPT_EXIT_TO_SEL_GAME: &str = "ExitToSelGame()";
const SCRIPT_CLOSE_SYSTEM_MENU: &str = "CloseSystemMenu()";

const STARTUP_INI: &[u8] = b"\
[Main]\n\
._WndType=WndWindow\n\
Left=24\n\
Top=24\n\
Width=320\n\
Height=112\n\
\n\
[Heading]\n\
._WndType=WndText\n\
._Parent=Main\n\
Left=16\n\
Top=12\n\
Width=280\n\
Height=20\n\
Font=12\n\
$Text=READY\n\
\n\
[Close]\n\
._WndType=WndLabeledBtn\n\
._Parent=Main\n\
Left=16\n\
Top=48\n\
Width=128\n\
Height=32\n\
Font=12\n\
Color=255,255,255\n\
OverColor=255,216,128\n\
$Label=CLOSE\n\
Script=CloseStartup()\n";

pub(crate) fn system_menu_layout() -> jx2_ui::LayoutDoc {
    let ini = br#"[Main]
._WndType=WndWindow
Left=288
Top=180
Width=224
Height=168
[Title]
._WndType=WndText
._Parent=Main
Left=16
Top=12
Width=192
Height=20
Color=255,255,255
Font=12
$Text=SYSTEM MENU
[ResumeHint]
._WndType=WndText
._Parent=Main
Left=16
Top=44
Width=192
Height=20
Color=232,232,232
Font=12
$Text=ESC TO RESUME
[OptionsBtn]
._WndType=WndLabeledBtn
._Parent=Main
Left=16
Top=76
Width=192
Height=32
Font=12
Color=255,255,255
OverColor=255,216,128
$Label=OPTIONS
Script=OpenOptions()
[ExitBtn]
._WndType=WndLabeledBtn
._Parent=Main
Left=16
Top=120
Width=192
Height=32
Font=12
Color=255,255,255
OverColor=255,216,128
$Label=EXIT
Script=ExitGame()
"#;
    jx2_ui::parse_layout(ini, SYSTEM_MENU_HASH)
}

pub fn startup_shell(viewport: (u32, u32)) -> DawnUiShell {
    let (w, h) = (viewport.0.max(1), viewport.1.max(1));
    let doc = parse_layout(STARTUP_INI, STARTUP_HASH);
    let mut shell = DawnUiShell::new(
        LayoutLoader::from_docs(vec![doc, system_menu_layout(), options_layout()]),
        (w as i32, h as i32),
        Box::new(MemoryClipboard::default()),
    );
    let _ = shell.open(STARTUP_HASH);
    shell
}

fn item_equipment_slots() -> Vec<EquipmentSlot> {
    (0..EQUIP_SLOT_COUNT as u8)
        .map(EquipmentSlot::new)
        .collect()
}

pub fn world_item_layouts() -> Vec<LayoutDoc> {
    let [mut f3, mut f4] = item_screen_layouts(&item_equipment_slots());
    if let Some(root) = f3.root {
        // F3 fits between the F4 window and the pinned chat panel.
        let root = &mut f3.sections[root].explicit;
        root.insert("Left", RawValue::raw(&b"170"[..]));
        root.insert("Width", RawValue::raw(&b"270"[..]));
    }
    if let Some(root) = f4.root {
        // Reserve space below the protection line (324..340) while keeping Top(40)+Height <= 424 < chat_top(426).
        f4.sections[root]
            .explicit
            .insert("Height", RawValue::raw(&b"370"[..]));
    }
    let mut docs = vec![
        system_menu_layout(),
        options_layout(),
        f3,
        f4,
        f4_sort_confirm_modal_layout(),
        item_protection::f4_protection_modal_layout(),
        item_protection::f4_lock_op_ext_modal_layout(),
        skill_screen::skill_layout(),
        skill_screen::skill_info_layout(),
        quest_log::quest_log_layout(),
        quest_log::task_cancel_modal_layout(),
        chat::chat_panel_layout(),
        party::party_panel_layout(),
        guild::guild_panel_layout(),
        trade::trade_panel_layout(),
        trade::trade_invite_layout(),
        stall::stall_manage_layout(),
        stall::stall_buy_layout(),
        stall::stall_price_modal_layout(),
        stall::stall_buy_confirm_modal_layout(),
        storage::storage_panel_layout(),
        storage::storage_silver_modal_layout(),
        storage::storage_password_modal_layout(),
        storage::storage_separate_modal_layout(),
        shop::shop_panel_layout(),
        shop::shop_buy_modal_layout(),
        shop::shop_sell_modal_layout(),
        shop::shop_repair_modal_layout(),
        npc_dialog_panel::npc_msg_sel_layout(),
        npc_dialog_panel::npc_talk_info_layout(),
        npc_dialog_panel::get_string_layout(),
        npc_dialog_panel::countdown_dialog_layout(),
        equip_shop_panel::equip_shop_panel_layout(),
        offline_trade_panel::offline_trade_panel_layout(),
    ];
    ParityHostStates::default_layouts(&mut docs);
    docs
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct RadarMetaKey {
    map_generation: u64,
    active_map_id: Option<u32>,
    jpg_hash: Option<u32>,
    pak_source_ptr: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct CachedRadarMeta {
    key: RadarMetaKey,
    jpg_hash: Option<u32>,
    jpg_size: Option<(u32, u32)>,
}

fn resolve_radar_meta(
    pak_source: Option<&Rc<RefCell<PakSpriteSource>>>,
    world: &WorldItems,
) -> (Option<u32>, Option<(u32, u32)>) {
    let raw_jpg_hash = world.map_runtime.minimap_jpg_hash();
    let key = RadarMetaKey {
        map_generation: world.map_runtime.map_generation(),
        active_map_id: world.map_runtime.active_map_id(),
        jpg_hash: raw_jpg_hash,
        pak_source_ptr: pak_source.map_or(0, |src| Rc::as_ptr(src) as usize),
    };
    let mut cache = world.cached_radar_meta.borrow_mut();
    if let Some(cached) = cache.as_ref().filter(|entry| entry.key == key) {
        return (cached.jpg_hash, cached.jpg_size);
    }
    let resolved = raw_jpg_hash.and_then(|hash| {
        let source = pak_source?;
        let exists = source
            .borrow()
            .archives()
            .iter()
            .any(|pak| pak.contains_hash(hash));
        if !exists {
            return None;
        }
        let (w, h) = source.borrow_mut().canvas_size(hash)?;
        (w > 0 && h > 0).then_some((hash, (u32::from(w), u32::from(h))))
    });
    let (resolved_hash, resolved_size) = match resolved {
        Some((hash, size)) => (Some(hash), Some(size)),
        None => (None, None),
    };
    *cache = Some(CachedRadarMeta {
        key,
        jpg_hash: resolved_hash,
        jpg_size: resolved_size,
    });
    (resolved_hash, resolved_size)
}

pub(crate) struct ParityModuleCtx<'a> {
    pub(crate) shell: &'a mut DawnUiShell,
    pub(crate) session: &'a mut GameSession,
    pub(crate) pak_source: Option<&'a Rc<RefCell<PakSpriteSource>>>,
    pub(crate) vfs: Option<&'a Arc<VirtualFileSystem>>,
    pub(crate) audio: Option<&'a WorldAudioDirector>,
    pub(crate) last_cursor: PointI,
    pub(crate) now_ms: u32,
}

impl ParityModuleCtx<'_> {
    pub(crate) fn _touch_context_fields(&self) -> (u32, bool, bool, bool, PointI, u32) {
        let _ = self.shell.viewport();
        (
            self.session.server_frame().unwrap_or(0),
            self.pak_source.is_some(),
            self.vfs.is_some(),
            self.audio.is_some(),
            self.last_cursor,
            self.now_ms,
        )
    }
}

pub(crate) trait ParityScreenModule {
    fn default_layouts(&self, _docs: &mut Vec<LayoutDoc>) {}

    fn load_layouts(&self, _archives: &[PakArchive], _docs: &mut Vec<LayoutDoc>) {}

    fn bind_widgets(
        &self,
        _screen: &mut OpenScreen,
        _pak_source: Option<&Rc<RefCell<PakSpriteSource>>>,
    ) {
    }

    fn hides_party_hud(&self, _screen: &OpenScreen) -> bool {
        false
    }

    fn handle_open_target(
        &mut self,
        _target: OpenTarget,
        _raw_target: &str,
        _ctx: &mut ParityModuleCtx<'_>,
    ) -> bool {
        false
    }

    fn handle_switch_target(
        &mut self,
        _target: SwitchTarget,
        _raw_target: &str,
        _ctx: &mut ParityModuleCtx<'_>,
    ) -> bool {
        false
    }

    fn handle_script_command(
        &mut self,
        _cmd: &ScriptHostCommand,
        _ctx: &mut ParityModuleCtx<'_>,
    ) -> bool {
        false
    }

    fn handle_ui_action(&mut self, _action: &UiAction, _ctx: &mut ParityModuleCtx<'_>) -> bool {
        false
    }

    fn on_input(
        &mut self,
        _event: &InputEvent,
        _ctx: &mut ParityModuleCtx<'_>,
        _result: &mut ShellResult,
    ) -> bool {
        false
    }

    fn on_open_ui(&mut self, _event: S2cOpenUiSync, _ctx: &mut ParityModuleCtx<'_>) -> bool {
        false
    }

    fn on_parity_s2c(&mut self, _event: &ParityS2cEvent, _ctx: &mut ParityModuleCtx<'_>) -> bool {
        false
    }

    fn on_system_message(
        &mut self,
        _event: &SystemMessageEvent,
        _ctx: &mut ParityModuleCtx<'_>,
    ) -> bool {
        false
    }

    fn tick(&mut self, _ctx: &mut ParityModuleCtx<'_>, _metrics: &dyn TextMetrics) {}

    fn draw_screen_overlay(
        &self,
        _screen: &OpenScreen,
        _part: &mut DrawList,
        _viewport: (i32, i32),
        _session: &GameSession,
        _last_cursor: PointI,
        _metrics: &dyn TextMetrics,
    ) {
    }

    fn draw_post_shell_overlay(
        &self,
        _shell: &DawnUiShell,
        _session: &GameSession,
        _last_cursor: PointI,
        _now_ms: u32,
        _metrics: &dyn TextMetrics,
        _list: &mut DrawList,
    ) {
    }

    fn reset(&mut self) {}
}

#[derive(Default)]
pub(crate) struct ParityHostStates {
    pub(crate) enhance: enhance::EnhanceUiState,
    pub(crate) crafting: crafting::CraftingUiState,
    pub(crate) ib_shop: ib_shop::IbShopUiState,
    pub(crate) meridian: meridian::MeridianUiState,
    pub(crate) momentum: momentum::MomentumUiState,
    pub(crate) fair: fair::FairUiState,
    pub(crate) charm: charm::CharmUiState,
    pub(crate) pet_book: pet_book::PetBookUiState,
    pub(crate) pet_compose: pet_compose::PetComposeUiState,
    pub(crate) left_pearl: left_pearl::LeftPearlUiState,
    pub(crate) parade_item: parade_item::ParadeItemUiState,
    pub(crate) collection: collection::CollectionUiState,
    pub(crate) friends: friends::FriendsUiState,
    pub(crate) mail: mail::MailUiState,
    pub(crate) battlefield: battlefield::BattlefieldUiState,
    pub(crate) arena: arena::ArenaUiState,
    pub(crate) bounty: bounty::BountyUiState,
    pub(crate) help: help::HelpUiState,
    pub(crate) pop_large_msg: pop_large_msg::PopLargeMsgUiState,
    pub(crate) alerts: alerts::AlertsUiState,
}

impl ParityHostStates {
    fn modules(&self) -> [&dyn ParityScreenModule; 20] {
        [
            &self.enhance,
            &self.crafting,
            &self.ib_shop,
            &self.meridian,
            &self.momentum,
            &self.fair,
            &self.charm,
            &self.pet_book,
            &self.pet_compose,
            &self.left_pearl,
            &self.parade_item,
            &self.collection,
            &self.friends,
            &self.mail,
            &self.battlefield,
            &self.arena,
            &self.bounty,
            &self.help,
            &self.pop_large_msg,
            &self.alerts,
        ]
    }

    fn modules_mut(&mut self) -> [&mut dyn ParityScreenModule; 20] {
        [
            &mut self.enhance,
            &mut self.crafting,
            &mut self.ib_shop,
            &mut self.meridian,
            &mut self.momentum,
            &mut self.fair,
            &mut self.charm,
            &mut self.pet_book,
            &mut self.pet_compose,
            &mut self.left_pearl,
            &mut self.parade_item,
            &mut self.collection,
            &mut self.friends,
            &mut self.mail,
            &mut self.battlefield,
            &mut self.arena,
            &mut self.bounty,
            &mut self.help,
            &mut self.pop_large_msg,
            &mut self.alerts,
        ]
    }

    fn default_layouts(docs: &mut Vec<LayoutDoc>) {
        let states = Self::default();
        for module in states.modules() {
            module.default_layouts(docs);
        }
    }

    fn load_layouts(archives: &[PakArchive], docs: &mut Vec<LayoutDoc>) {
        let states = Self::default();
        for module in states.modules() {
            module.load_layouts(archives, docs);
        }
    }

    fn bind_widgets(screen: &mut OpenScreen, pak_source: Option<&Rc<RefCell<PakSpriteSource>>>) {
        let states = Self::default();
        for module in states.modules() {
            module.bind_widgets(screen, pak_source);
        }
    }

    fn hides_party_hud(&self, screen: &OpenScreen) -> bool {
        self.modules().iter().any(|m| m.hides_party_hud(screen))
    }

    fn dispatch_open_target(
        &mut self,
        target: OpenTarget,
        raw_target: &str,
        ctx: &mut ParityModuleCtx<'_>,
    ) -> bool {
        self.modules_mut()
            .into_iter()
            .any(|m| m.handle_open_target(target, raw_target, ctx))
    }

    fn dispatch_switch_target(
        &mut self,
        target: SwitchTarget,
        raw_target: &str,
        ctx: &mut ParityModuleCtx<'_>,
    ) -> bool {
        self.modules_mut()
            .into_iter()
            .any(|m| m.handle_switch_target(target, raw_target, ctx))
    }

    fn dispatch_script_command(
        &mut self,
        cmd: &ScriptHostCommand,
        ctx: &mut ParityModuleCtx<'_>,
    ) -> bool {
        self.modules_mut()
            .into_iter()
            .any(|m| m.handle_script_command(cmd, ctx))
    }

    fn dispatch_ui_action(&mut self, action: &UiAction, ctx: &mut ParityModuleCtx<'_>) -> bool {
        self.modules_mut()
            .into_iter()
            .any(|m| m.handle_ui_action(action, ctx))
    }

    fn on_input(
        &mut self,
        event: &InputEvent,
        ctx: &mut ParityModuleCtx<'_>,
        result: &mut ShellResult,
    ) -> bool {
        self.modules_mut()
            .into_iter()
            .any(|m| m.on_input(event, ctx, result))
    }

    fn fan_out_all<const N: usize>(
        modules: [&mut dyn ParityScreenModule; N],
        mut f: impl FnMut(&mut dyn ParityScreenModule) -> bool,
    ) -> bool {
        let mut handled = false;
        for module in modules {
            handled |= f(module);
        }
        handled
    }

    fn on_open_ui(&mut self, event: S2cOpenUiSync, ctx: &mut ParityModuleCtx<'_>) -> bool {
        // Enforce legacy OpenUiSync jump table bounds (`0x00..=0x15`) and NO-OP slots (`0x0d`, `0x11`).
        // See `docs/evidence/server-driven-ui-and-s2c-multiplexers.md` §3.
        if !S2cOpenUiSync::is_authoritative_ui_id(event.ui_id)
            || matches!(
                event.ui_id,
                S2cOpenUiSync::UI_ID_NOOP_0D | S2cOpenUiSync::UI_ID_NOOP_11
            )
        {
            return false;
        }
        Self::fan_out_all(self.modules_mut(), |module| module.on_open_ui(event, ctx))
    }

    fn on_parity_s2c(&mut self, event: &ParityS2cEvent, ctx: &mut ParityModuleCtx<'_>) -> bool {
        Self::fan_out_all(self.modules_mut(), |module| {
            module.on_parity_s2c(event, ctx)
        })
    }

    fn on_system_message(
        &mut self,
        event: &SystemMessageEvent,
        ctx: &mut ParityModuleCtx<'_>,
    ) -> bool {
        Self::fan_out_all(self.modules_mut(), |module| {
            module.on_system_message(event, ctx)
        })
    }

    fn tick(&mut self, ctx: &mut ParityModuleCtx<'_>, metrics: &dyn TextMetrics) {
        let _ = ctx._touch_context_fields();
        for module in self.modules_mut() {
            module.tick(ctx, metrics);
        }
    }

    fn draw_screen_overlay(
        &self,
        screen: &OpenScreen,
        part: &mut DrawList,
        viewport: (i32, i32),
        session: &GameSession,
        last_cursor: PointI,
        metrics: &dyn TextMetrics,
    ) {
        for module in self.modules() {
            module.draw_screen_overlay(screen, part, viewport, session, last_cursor, metrics);
        }
    }

    fn draw_post_shell_overlay(
        &self,
        shell: &DawnUiShell,
        session: &GameSession,
        last_cursor: PointI,
        now_ms: u32,
        metrics: &dyn TextMetrics,
        list: &mut DrawList,
    ) {
        for module in self.modules() {
            module.draw_post_shell_overlay(shell, session, last_cursor, now_ms, metrics, list);
        }
    }

    fn reset(&mut self) {
        for module in self.modules_mut() {
            module.reset();
        }
    }
}

pub const LEGACY_ANTI_PLUG_HASH: u32 = 0x5a8f_1093;
const SCRIPT_ANTI_PLUG_SELECT: [&str; 8] = [
    "host:anti_plug_sel_1",
    "host:anti_plug_sel_2",
    "host:anti_plug_sel_3",
    "host:anti_plug_sel_4",
    "host:anti_plug_sel_5",
    "host:anti_plug_sel_6",
    "host:anti_plug_sel_7",
    "host:anti_plug_sel_8",
];
const SCRIPT_ANTI_PLUG_CONFIRM: &str = "host:anti_plug_confirm";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct AntiPlugState {
    param0: u16,
    param2: u16,
    selected_index: Option<u8>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DynamicPreviewEntry {
    pub screen_hash: u32,
    pub widget_id: WidgetId,
    pub texture_id: ExternalTextureId,
    pub size: (u32, u32),
    pub state: RolePreviewState,
}

struct WorldItems {
    sys_msg_centre: SysMsgCentreState,
    anti_plug: Option<AntiPlugState>,
    session: GameSession,
    controller: ItemScreenController,
    router: CombatInputRouter,
    camera: IsometricCamera,
    tables: Option<ItemAttributeTables>,
    skill_ui: skill_screen::SkillUiState,
    book_appendix_ui: skill_screen::BookAppendixUiState,
    quest_ui: quest_log::QuestLogUiState,
    chat_ui: chat::ChatUiState,
    party_ui: party::PartyUiState,
    guild_ui: guild::GuildUiState,
    trade_ui: trade::TradeUiState,
    stall_ui: stall::StallUiState,
    storage_ui: storage::StorageUiState,
    shop_ui: shop::ShopUiState,
    equip_shop_ui: equip_shop_panel::EquipShopUiState,
    offline_trade_ui: offline_trade_panel::OfflineTradeUiState,
    protect_ui: item_protection::F4ProtectionUiState,
    lock_op_ext_ui: item_protection::ItemLockOpModalState,
    last_common_input_prompt: Option<CommonInputView>,
    last_tick_ms: Option<u32>,
    last_ping_sent_ms: Option<u32>,
    map_runtime: WorldMapRuntime,
    last_render_frame: Option<RenderFrame>,
    sim_clock_base: Instant,
    sim_elapsed_ms: u64,
    world_map: crate::world_map::WorldMapOverlay,
    map_links_by_id: std::collections::BTreeMap<u16, Vec<crate::world_map::WorldMapHotspot>>,
    search_catalog: jx2_nav::WorldSearchCatalog,
    pub(crate) minimap_ctrl: crate::minimap::MinimapControlState,
    input_pos_modal: crate::world_map::InputPosModalState,
    world_map_search: crate::world_map::WorldMapSearchState,
    world_map_tooltips: jx2_ui::TooltipManager<u16>,
    pub(crate) player_menu: Option<player_interact::ExtendedPlayerSocialMenuState>,
    shortcuts: ShortcutRuntime,
    shortcuts_modified: bool,
    initial_shortcut_bytes: Option<Vec<u8>>,
    last_automation_outcome: Option<AutomationOutcome>,
    left_world_move_held: bool,
    last_hold_move_ms: u32,
    last_cast_rejection_notice: Option<(&'static str, u32)>,
    hovered_world_target: Option<WorldHoverTarget>,
    panel_item_tooltips: jx2_ui::TooltipManager<PanelItemHoverKey>,
    interactive_bar_expanded: bool,
    role_status_show_bar_text: bool,
    compose_progress: Option<(i32, i32, String)>,
    f3_preview: RolePreviewState,
    f3_pet_preview: RolePreviewState,
    ib_preview: RolePreviewState,
    dynamic_views: Vec<DynamicPreviewEntry>,
    role_resource: crate::role_preview::RoleResourceConfig,
    last_role_button_body_type: Option<u8>,
    show_coat: bool,
    switch_assist: bool,
    combat_stance: bool,
    last_friend_relation_epoch: u64,
    last_master_prentice_epoch: u64,
    cached_chat_view: RefCell<Option<(u64, Arc<jx2_social::ChatPanelView>)>>,
    cached_radar_meta: RefCell<Option<CachedRadarMeta>>,
    parity: ParityHostStates,
}

impl WorldItems {
    fn chat_view_arc(&self) -> Arc<jx2_social::ChatPanelView> {
        let rev = self.session.chat_revision();
        let mut guard = self.cached_chat_view.borrow_mut();
        if let Some((cached_rev, cached_view)) = guard.as_ref() {
            if *cached_rev == rev {
                return Arc::clone(cached_view);
            }
        }
        let fresh = Arc::new(self.session.chat_view());
        *guard = Some((rev, Arc::clone(&fresh)));
        fresh
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum PanelItemHoverKey {
    Storage {
        screen: jx2_ui::ScreenId,
        item_id: u32,
    },
    Shop {
        screen: jx2_ui::ScreenId,
        slot_idx: usize,
        key: jx2_item::ItemKey,
    },
    EquipShop {
        screen: jx2_ui::ScreenId,
        good_id: u32,
        key: jx2_item::ItemKey,
    },
    TradeSelf {
        screen: jx2_ui::ScreenId,
        item_id: u32,
    },
    TradePartner {
        screen: jx2_ui::ScreenId,
        item_id: u32,
    },
    StallSeller {
        screen: jx2_ui::ScreenId,
        item_id: u32,
    },
    StallBuyer {
        screen: jx2_ui::ScreenId,
        item_id: u32,
    },
    QuickBar {
        screen: jx2_ui::ScreenId,
        page: u8,
        col: u8,
        item_id: u32,
    },
}

fn resolve_hovered_panel_item(
    shell: &DawnUiShell,
    world: &WorldItems,
    cursor: PointI,
) -> Option<(PanelItemHoverKey, WidgetId)> {
    if shell.has_modal() {
        return None;
    }
    let viewport = shell.viewport();
    let viewport_rect = RectI::new(0, 0, viewport.0.max(1), viewport.1.max(1));
    if !viewport_rect.contains(cursor) {
        return None;
    }
    if let Some((window_rect, _)) = world
        .skill_ui
        .selector
        .layout_cells(&world.session, viewport)
    {
        if window_rect.intersect(&viewport_rect).contains(cursor) {
            return None;
        }
    }
    let top_screen = shell
        .screens()
        .iter()
        .rev()
        .find(|s| !shell.accepts_input(s.id) || s.tree.hit_test(cursor).is_some())?;
    if !shell.accepts_input(top_screen.id) {
        return None;
    }

    if storage::is_storage_panel_hash(top_screen.hash) {
        let (gx, gy) = storage::storage_cell_at(shell, cursor)?;
        let view = world.session.storage_panel_view();
        let entry = view
            .page_items
            .iter()
            .find(|e| e.x == gx && e.page_y == gy)?;
        return Some((
            PanelItemHoverKey::Storage {
                screen: top_screen.id,
                item_id: entry.item.id,
            },
            top_screen.root,
        ));
    }
    if shop::is_shop_panel_hash(top_screen.hash) {
        let view = world.session.merchant_shop_view();
        let slot_idx = shop::shop_cell_at(shell, cursor, view.page_items.len())?;
        let item = view.page_items.get(slot_idx)?;
        return Some((
            PanelItemHoverKey::Shop {
                screen: top_screen.id,
                slot_idx,
                key: jx2_item::ItemKey {
                    genre: item.genre,
                    detail: item.detail,
                    particular: item.particular,
                },
            },
            top_screen.root,
        ));
    }
    if equip_shop_panel::is_equip_shop_hash(top_screen.hash) {
        let view = world.session.equip_shop_view();
        let (good_id, key) = equip_shop_panel::hovered_equip_shop_good(
            top_screen,
            &view,
            viewport,
            cursor,
            world.equip_shop_ui.scroll_offset,
        )?;
        return Some((
            PanelItemHoverKey::EquipShop {
                screen: top_screen.id,
                good_id,
                key,
            },
            top_screen.root,
        ));
    }
    if trade::is_trade_panel_hash(top_screen.hash) {
        let view = world.session.trade_view();
        let (is_self, item_id) = trade::hovered_trade_item(top_screen, &view, viewport, cursor)?;
        let key = if is_self {
            PanelItemHoverKey::TradeSelf {
                screen: top_screen.id,
                item_id,
            }
        } else {
            PanelItemHoverKey::TradePartner {
                screen: top_screen.id,
                item_id,
            }
        };
        return Some((key, top_screen.root));
    }
    if stall::is_stall_manage_hash(top_screen.hash) || stall::is_stall_buy_hash(top_screen.hash) {
        let seller_view = world.session.seller_stall_view();
        let buyer_view = world.session.buyer_stall_view();
        let (is_seller, item_id) =
            stall::hovered_stall_item(top_screen, &seller_view, &buyer_view, viewport, cursor)?;
        let key = if is_seller {
            PanelItemHoverKey::StallSeller {
                screen: top_screen.id,
                item_id,
            }
        } else {
            PanelItemHoverKey::StallBuyer {
                screen: top_screen.id,
                item_id,
            }
        };
        return Some((key, top_screen.root));
    }
    if top_screen.hash == skill_screen::LEGACY_QUICKBAR_HASH {
        let (col, item_id) = skill_screen::hovered_quickbar_item(
            top_screen,
            &world.session,
            &world.skill_ui,
            viewport,
            cursor,
        )?;
        return Some((
            PanelItemHoverKey::QuickBar {
                screen: top_screen.id,
                page: world.skill_ui.quickbar_page,
                col,
                item_id,
            },
            top_screen.root,
        ));
    }
    None
}

fn draw_panel_item_tooltip_overlay(
    shell: &DawnUiShell,
    world: &WorldItems,
    cursor: PointI,
    now_ms: u32,
    list: &mut DrawList,
    metrics: &dyn TextMetrics,
) -> bool {
    let Some(visible_key) = world.panel_item_tooltips.visible(now_ms) else {
        return false;
    };
    let Some((live_key, widget_id)) = resolve_hovered_panel_item(shell, world, cursor) else {
        return false;
    };
    if live_key != visible_key {
        return false;
    }

    let lines = match visible_key {
        PanelItemHoverKey::Storage { item_id, .. } => {
            let view = world.session.storage_panel_view();
            let Some(entry) = view.page_items.iter().find(|e| e.item.id == item_id) else {
                return false;
            };
            jx2_ui::build_item_tooltip_lines_for_session(
                &world.session,
                entry.item.key,
                Some(&entry.item),
                false,
                world.tables.as_ref(),
                None,
            )
        }
        PanelItemHoverKey::Shop { slot_idx, key, .. } => {
            let view = world.session.merchant_shop_view();
            let Some(item) = view.page_items.get(slot_idx) else {
                return false;
            };
            let live_item_key = jx2_item::ItemKey {
                genre: item.genre,
                detail: item.detail,
                particular: item.particular,
            };
            if live_item_key != key {
                return false;
            }
            let offer_price = (item.unit_price_copper > 0)
                .then(|| i32::try_from(item.unit_price_copper).unwrap_or(i32::MAX));
            jx2_ui::build_item_tooltip_lines_for_session(
                &world.session,
                key,
                None,
                false,
                world.tables.as_ref(),
                offer_price,
            )
        }
        PanelItemHoverKey::EquipShop { good_id, key, .. } => {
            let view = world.session.equip_shop_view();
            if !view.page_goods.iter().any(|g| g.good_id == good_id) {
                return false;
            }
            jx2_ui::build_item_tooltip_lines_for_session(
                &world.session,
                key,
                None,
                false,
                world.tables.as_ref(),
                None,
            )
        }
        PanelItemHoverKey::TradeSelf { item_id, .. } => {
            let view = world.session.trade_view();
            let Some(entry) = view.self_items.iter().find(|e| e.item.id == item_id) else {
                return false;
            };
            jx2_ui::build_item_tooltip_lines_for_session(
                &world.session,
                entry.item.key,
                Some(&entry.item),
                false,
                world.tables.as_ref(),
                None,
            )
        }
        PanelItemHoverKey::TradePartner { item_id, .. } => {
            let view = world.session.trade_view();
            let Some(entry) = view.partner_items.iter().find(|e| e.item.id == item_id) else {
                return false;
            };
            jx2_ui::build_item_tooltip_lines_for_session(
                &world.session,
                entry.item.key,
                Some(&entry.item),
                false,
                world.tables.as_ref(),
                None,
            )
        }
        PanelItemHoverKey::StallSeller { item_id, .. } => {
            let view = world.session.seller_stall_view();
            let Some(entry) = view.items.iter().find(|e| e.item.id == item_id) else {
                return false;
            };
            let offer_price = (entry.price_copper > 0)
                .then(|| i32::try_from(entry.price_copper).unwrap_or(i32::MAX));
            jx2_ui::build_item_tooltip_lines_for_session(
                &world.session,
                entry.item.key,
                Some(&entry.item),
                false,
                world.tables.as_ref(),
                offer_price,
            )
        }
        PanelItemHoverKey::StallBuyer { item_id, .. } => {
            let view = world.session.buyer_stall_view();
            let Some(entry) = view.items.iter().find(|e| e.item.id == item_id) else {
                return false;
            };
            let offer_price = (entry.price_copper > 0)
                .then(|| i32::try_from(entry.price_copper).unwrap_or(i32::MAX));
            jx2_ui::build_item_tooltip_lines_for_session(
                &world.session,
                entry.item.key,
                Some(&entry.item),
                false,
                world.tables.as_ref(),
                offer_price,
            )
        }
        PanelItemHoverKey::QuickBar { item_id, .. } => {
            let Some(placed) = world.session.inventory().and_then(|inv| inv.item(item_id)) else {
                return false;
            };
            jx2_ui::build_item_tooltip_lines_for_session(
                &world.session,
                placed.item.key,
                Some(&placed.item),
                placed.location.room == jx2_item::ROOM_EQUIP,
                world.tables.as_ref(),
                None,
            )
        }
    };

    let _ = jx2_ui::draw_item_tooltip_lines(
        list,
        widget_id,
        cursor,
        shell.viewport(),
        &lines,
        [130, 140, 160, 255],
        metrics,
    );
    true
}

fn is_over_skill_bar_slot(shell: &DawnUiShell, point: PointI) -> bool {
    let Some(top_screen) = shell
        .screens()
        .iter()
        .rev()
        .find(|s| shell.accepts_input(s.id) && s.tree.hit_test(point).is_some())
    else {
        return false;
    };
    if top_screen.hash != skill_screen::LEGACY_SKILL_BAR_HASH {
        return false;
    }
    let Some(hit_id) = top_screen.tree.hit_test_interactive(point) else {
        return false;
    };
    ["ImediaLeftSkill", "ImediaRightSkill"]
        .iter()
        .any(|name| top_screen.tree.find(name) == Some(hit_id))
}

fn selected_other_player(world: &WorldItems) -> Option<&jx2_world::WorldEntity> {
    let sim_world = &world.session.sim.world;
    let key = sim_world.selected_entity()?;
    if Some(key) == sim_world.local_player {
        return None;
    }
    sim_world.get(key).filter(|ent| ent.kind == NpcKind::Player)
}

const LEFT_HOLD_MOVE_DEBOUNCE_MS: u32 = 100;
const CAST_REJECTION_NOTICE_COOLDOWN_MS: u32 = 1_000;
const KEEPALIVE_INTERVAL_MS: u32 = 3_000;
const LOGO_SPLASH_TIMEOUT_MS: u32 = 1_500;

fn push_cast_rejection_notice(
    world: &mut WorldItems,
    outcome: CombatInputOutcome,
    now_ms: u32,
) -> bool {
    let CombatInputOutcome::Cast(jx2_combat::CastDecision::Rejected(reason)) = outcome else {
        return false;
    };
    let Some(msg) = reason.legacy_message() else {
        tracing::debug!(?reason, "cast rejected without legacy notice");
        return false;
    };
    if let Some((last_msg, last_ms)) = world.last_cast_rejection_notice {
        if last_msg == msg && now_ms.saturating_sub(last_ms) < CAST_REJECTION_NOTICE_COOLDOWN_MS {
            return false;
        }
    }
    world.last_cast_rejection_notice = Some((msg, now_ms));
    world.session.push_system_message(msg);
    true
}

fn is_pointer_blocked_by_synthetic_map(
    shell: &DawnUiShell,
    world: &WorldItems,
    pointer: PointI,
) -> bool {
    world.world_map.is_open()
        && !shell
            .screens()
            .iter()
            .any(|s| s.hash == crate::world_map::LEGACY_REGIONAL_MAP_HASH)
        && crate::world_map::WorldMapOverlay::panel_rect(shell.viewport()).contains(pointer)
}

fn try_reissue_left_hold_move(
    shell: &DawnUiShell,
    world: &mut WorldItems,
    cursor: PointI,
    screen_coord: ScreenCoord,
    now_ms: u32,
) -> bool {
    if world.left_world_move_held
        && !shell.has_modal()
        && !is_pointer_blocked_by_synthetic_map(shell, world, cursor)
        && world.player_menu.is_none()
        && !shell.is_input_consumed_at(cursor)
        && now_ms.saturating_sub(world.last_hold_move_ms) >= LEFT_HOLD_MOVE_DEBOUNCE_MS
    {
        world.last_hold_move_ms = now_ms;
        let _ = world
            .session
            .request_click_move(&world.camera, screen_coord);
        true
    } else {
        false
    }
}

fn visible_sys_msg_slot(shell: &DawnUiShell, point: PointI) -> Option<usize> {
    let screen = shell
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_SYS_MSG_CENTRE_HASH)?;
    let slot = sys_msg_slot_at_point(screen, point)?;
    if shell.has_modal()
        || shell
            .screens()
            .iter()
            .any(|s| s.layer != ScreenLayer::Hud && s.tree.hit_test(point).is_some())
    {
        return None;
    }
    Some(slot)
}

fn is_persistent_world_hud(hash: u32) -> bool {
    chat::is_chat_panel_hash(hash)
        || matches!(
            hash,
            skill_screen::LEGACY_QUICKBAR_HASH
                | skill_screen::LEGACY_SKILL_BAR_HASH
                | crate::minimap::LEGACY_MINIMAP_HASH
                | party::LEGACY_PARTY_HUD_HASH
                | role_status_hud::LEGACY_ROLE_STATUS_HASH
                | world_huds::LEGACY_SYSTEM_STATUS_HASH
                | world_huds::LEGACY_GATHER_PROGRESS_HASH
                | world_huds::LEGACY_INTERACTIVE_BAR_HASH
                | world_huds::LEGACY_ANTI_ENTHRALLMENT_HASH
                | world_huds::LEGACY_EQUIP_REPAIR_ALERT_HASH
                | world_huds::LEGACY_CARRY_ALERT_HASH
                | world_huds::LEGACY_COMPOSE_PROGRESS_HASH
                | world_huds::LEGACY_NOTICE_FUNC_ZONE_HASH
                | world_huds::LEGACY_NEWS_MESSAGE_HASH
                | world_huds::LEGACY_SYS_MSG_CENTRE_HASH
                | ib_shop::LEGACY_IB_MAIN_BUTTON_HASH
                | LEGACY_LOADING_HASH
        )
}

#[derive(Clone)]
struct LegacyF5Assets {
    frame: LayoutDoc,
    jump: Option<LayoutDoc>,
    branches: HashMap<u32, LayoutDoc>,
    live_skill: Option<LayoutDoc>,
    book: Option<LayoutDoc>,
    skill_tree_popup: Option<LayoutDoc>,
    select_skill_level: Option<LayoutDoc>,
}

fn load_optional_layout(archives: &[PakArchive], hash: u32) -> Option<LayoutDoc> {
    let archive = archives.iter().find(|pak| pak.contains_hash(hash))?;
    let doc = load_layout_from_pak(archive, hash).ok()?;
    (!doc.sections.is_empty()).then_some(doc)
}

fn load_legacy_f5_assets(
    archives: &[PakArchive],
    skill_tree_popup: Option<LayoutDoc>,
    select_skill_level: Option<LayoutDoc>,
) -> Option<(LayoutDoc, LegacyF5Assets)> {
    let frame = load_optional_layout(archives, skill_screen::LEGACY_F5_FRAME_HASH)?;
    let jump = load_optional_layout(archives, COMMON_MOVEMENT_SKILL_HASH);
    let mut branches = HashMap::new();
    for &branch_hash in &SKILL_BRANCH_HASHES {
        if let std::collections::hash_map::Entry::Vacant(e) = branches.entry(branch_hash) {
            if let Some(doc) = load_optional_layout(archives, branch_hash) {
                e.insert(doc);
            }
        }
    }
    let live_skill = load_optional_layout(archives, skill_screen::LEGACY_F5_LIVE_SKILL_HASH);
    let book = load_optional_layout(archives, skill_screen::LEGACY_F5_BOOK_HASH);
    let initial_pad = branches
        .get(&skill_screen::LEGACY_F5_NO_ROUTE_HASH)
        .or_else(|| branches.values().next())?;
    let composed = skill_screen::compose_legacy_f5_layout_with_tabs(
        &frame,
        initial_pad,
        jump.as_ref(),
        [live_skill.as_ref(), book.as_ref(), book.as_ref()],
    );
    Some((
        composed,
        LegacyF5Assets {
            frame,
            jump,
            branches,
            live_skill,
            book,
            skill_tree_popup,
            select_skill_level,
        },
    ))
}

fn load_legacy_world_layouts(archives: &[PakArchive]) -> (Vec<LayoutDoc>, Option<LegacyF5Assets>) {
    let mut docs = Vec::new();
    if let Some(doc) = load_optional_layout(archives, LEGACY_ANTI_PLUG_HASH) {
        docs.push(doc);
    }
    if let (Some(frame), Some(equip)) = (
        load_optional_layout(archives, LEGACY_F3_FRAME_HASH),
        load_optional_layout(archives, LEGACY_F3_EQUIP_HASH),
    ) {
        let tab1 = load_optional_layout(archives, LEGACY_F3_TAB1_BASE_INFO_HASH);
        let tab2 = load_optional_layout(archives, LEGACY_F3_TAB2_PET_HASH);
        let tab3 = load_optional_layout(archives, LEGACY_F3_TAB3_MASTER_PRENTICE_HASH);
        let tab4 = load_optional_layout(archives, LEGACY_F3_TAB4_MARRIAGE_HASH);
        docs.push(compose_legacy_f3_layout(
            &frame,
            &equip,
            [tab1.as_ref(), tab2.as_ref(), tab3.as_ref(), tab4.as_ref()],
        ));
    }
    if let Some(f4) = load_optional_layout(archives, LEGACY_F4_INVENTORY_HASH) {
        docs.push(prepare_legacy_f4_layout(&f4));
    }
    if let Some(ext) = load_optional_layout(archives, LEGACY_F4_EXT_BAG_HASH) {
        docs.push(prepare_legacy_f4_layout(&ext));
    }
    for extra in [LEGACY_F4_LOCK_OP_HASH, LEGACY_PROMPT_HASH] {
        if let Some(doc) = load_optional_layout(archives, extra) {
            if extra == LEGACY_PROMPT_HASH {
                docs.push(trade::prepare_legacy_trade_invite_layout(&doc));
                docs.push(npc_dialog_panel::prepare_legacy_npc_talk_layout(&doc));
            }
            docs.push(doc);
        }
    }
    if let Some(talk2) =
        load_optional_layout(archives, npc_dialog_panel::LEGACY_NPC_TALK_INFO2_HASH)
    {
        docs.push(npc_dialog_panel::prepare_legacy_npc_talk_layout(&talk2));
    }
    if let Some(msg_sel) = load_optional_layout(archives, npc_dialog_panel::LEGACY_NPC_MSG_SEL_HASH)
    {
        docs.push(npc_dialog_panel::prepare_legacy_msg_sel_layout(&msg_sel));
    }
    if let Some(get_str) = load_optional_layout(archives, npc_dialog_panel::LEGACY_GET_STRING_HASH)
    {
        docs.push(npc_dialog_panel::prepare_legacy_get_string_layout(&get_str));
    }
    if let Some(countdown) =
        load_optional_layout(archives, npc_dialog_panel::LEGACY_COUNTDOWN_DIALOG_HASH)
    {
        docs.push(npc_dialog_panel::prepare_legacy_countdown_layout(
            &countdown,
        ));
    }
    if let Some(trade_doc) = load_optional_layout(archives, trade::LEGACY_TRADE_PANEL_HASH) {
        docs.push(trade::prepare_legacy_trade_layout(&trade_doc));
    }
    if let Some(stall_manage) =
        load_optional_layout(archives, stall::LEGACY_STALL_MANAGE_PANEL_HASH)
    {
        docs.push(stall::prepare_legacy_stall_manage_layout(&stall_manage));
    }
    if let Some(stall_buy) = load_optional_layout(archives, stall::LEGACY_STALL_BUY_PANEL_HASH) {
        docs.push(stall::prepare_legacy_stall_buy_layout(&stall_buy));
    }
    if let Some(stall_price) = load_optional_layout(archives, stall::LEGACY_STALL_PRICE_MODAL_HASH)
    {
        docs.push(stall::prepare_legacy_stall_price_modal_layout(&stall_price));
    }
    if let Some(stall_confirm) =
        load_optional_layout(archives, stall::LEGACY_STALL_BUY_CONFIRM_HASH)
    {
        docs.push(stall::prepare_legacy_stall_buy_confirm_layout(
            &stall_confirm,
        ));
    }
    if let Some(storage_doc) = load_optional_layout(archives, storage::LEGACY_STORAGE_PANEL_HASH) {
        docs.push(storage::prepare_legacy_storage_layout(&storage_doc));
    }
    for silver_hash in [
        storage::LEGACY_STORAGE_DEPOSIT_HASH,
        storage::LEGACY_STORAGE_WITHDRAW_HASH,
    ] {
        if let Some(doc) = load_optional_layout(archives, silver_hash) {
            docs.push(storage::prepare_legacy_storage_silver_modal_layout(
                &doc,
                silver_hash,
            ));
        }
    }
    for pw_hash in [
        storage::LEGACY_STORAGE_PW_ASK_HASH,
        storage::LEGACY_STORAGE_PW_SET_HASH,
        storage::LEGACY_STORAGE_PW_CHANGE_HASH,
    ] {
        if let Some(doc) = load_optional_layout(archives, pw_hash) {
            docs.push(storage::prepare_legacy_storage_pw_modal_layout(
                &doc, pw_hash,
            ));
        }
    }
    if let Some(shop_doc) = load_optional_layout(archives, shop::LEGACY_SHOP_PANEL_HASH) {
        docs.push(shop::prepare_legacy_shop_layout(&shop_doc));
    }
    if let Some(equip_shop_doc) =
        load_optional_layout(archives, equip_shop_panel::LEGACY_EQUIP_SHOP_HASH)
    {
        docs.push(equip_shop_panel::prepare_legacy_equip_shop_layout(
            &equip_shop_doc,
        ));
    }
    if let Some(offline_trade_doc) =
        load_optional_layout(archives, offline_trade_panel::LEGACY_OFFLINE_TRADE_HASH)
    {
        docs.push(offline_trade_panel::prepare_legacy_offline_trade_layout(
            &offline_trade_doc,
        ));
    }
    if let Some(shop_buy) = load_optional_layout(archives, shop::LEGACY_SHOP_BUY_MODAL_HASH) {
        docs.push(shop::prepare_legacy_shop_buy_modal_layout(&shop_buy));
    }
    if let Some(shop_sell) = load_optional_layout(archives, shop::LEGACY_SHOP_SELL_MODAL_HASH) {
        docs.push(shop::prepare_legacy_shop_sell_modal_layout(&shop_sell));
    }
    if let Some(shop_repair) = load_optional_layout(archives, shop::LEGACY_SHOP_REPAIR_MODAL_HASH) {
        docs.push(shop::prepare_legacy_shop_repair_modal_layout(&shop_repair));
    }
    if let Some(qb) = load_optional_layout(archives, skill_screen::LEGACY_QUICKBAR_HASH) {
        docs.push(skill_screen::prepare_legacy_quickbar_layout(&qb));
    }
    if let Some(mut skill_bar) = load_optional_layout(archives, skill_screen::LEGACY_SKILL_BAR_HASH)
    {
        skill_screen::prepare_legacy_skill_bar_layout(&mut skill_bar);
        docs.push(skill_bar);
    }
    if let Some(appendix) = load_optional_layout(archives, skill_screen::LEGACY_BOOK_APPENDIX_HASH)
    {
        docs.push(skill_screen::prepare_legacy_book_appendix_layout(&appendix));
    }
    if let Some(minimap) = load_optional_layout(archives, crate::minimap::LEGACY_MINIMAP_HASH) {
        docs.push(crate::minimap::prepare_legacy_minimap_layout(&minimap));
    }
    if let Some(regional) =
        load_optional_layout(archives, crate::world_map::LEGACY_REGIONAL_MAP_HASH)
    {
        docs.push(crate::world_map::prepare_legacy_regional_map_layout(
            &regional,
        ));
    }
    if let Some(world_map) = load_optional_layout(archives, crate::world_map::LEGACY_WORLD_MAP_HASH)
    {
        docs.push(crate::world_map::prepare_legacy_world_map_layout(
            &world_map,
        ));
    }
    if let Some(input_pos) = load_optional_layout(archives, crate::world_map::LEGACY_INPUT_POS_HASH)
    {
        docs.push(crate::world_map::prepare_legacy_input_pos_layout(
            &input_pos,
        ));
    }
    if let (Some(qframe), Some(qpage)) = (
        load_optional_layout(archives, quest_log::LEGACY_F11_QUEST_FRAME_HASH),
        load_optional_layout(archives, quest_log::LEGACY_F11_QUEST_PAGE_HASH),
    ) {
        docs.push(quest_log::compose_legacy_quest_log_layout(&qframe, &qpage));
    }
    if let Some(qcancel) = load_optional_layout(archives, quest_log::LEGACY_TASK_CANCEL_HASH) {
        docs.push(quest_log::prepare_legacy_task_cancel_layout(&qcancel));
    }
    if let (Some(chat_pad), Some(player_bar)) = (
        load_optional_layout(archives, chat::LEGACY_CHAT_PANEL_HASH),
        load_optional_layout(archives, chat::LEGACY_PLAYER_BAR_HASH),
    ) {
        docs.push(chat::compose_legacy_chat_layout(&chat_pad, &player_bar));
    }
    if let Some(mut face_sel) = load_optional_layout(archives, chat::LEGACY_FACE_SELECTOR_HASH) {
        chat::prepare_legacy_face_selector_layout(&mut face_sel);
        docs.push(face_sel);
    }
    if let Some(mut player_interact) =
        load_optional_layout(archives, chat::LEGACY_PLAYER_INTERACT_HASH)
    {
        chat::prepare_legacy_player_interact_layout(&mut player_interact);
        docs.push(player_interact);
    }
    if let Some(party_manage) = load_optional_layout(archives, party::LEGACY_PARTY_PANEL_HASH) {
        docs.push(party::prepare_legacy_party_layout(&party_manage));
    }
    if let Some(party_hud) = load_optional_layout(archives, party::LEGACY_PARTY_HUD_HASH) {
        docs.push(party::prepare_legacy_party_hud_layout(&party_hud));
    }
    if let Some(mut role_status) =
        load_optional_layout(archives, role_status_hud::LEGACY_ROLE_STATUS_HASH)
    {
        role_status_hud::prepare_legacy_role_status_layout(&mut role_status);
        docs.push(role_status);
    }
    if let Some(mut system_status) =
        load_optional_layout(archives, world_huds::LEGACY_SYSTEM_STATUS_HASH)
    {
        world_huds::prepare_legacy_system_status_layout(&mut system_status);
        docs.push(system_status);
    }
    if let Some(mut gather_progress) =
        load_optional_layout(archives, world_huds::LEGACY_GATHER_PROGRESS_HASH)
    {
        world_huds::prepare_legacy_gather_progress_layout(&mut gather_progress);
        docs.push(gather_progress);
    }
    if let Some(mut interactive_bar) =
        load_optional_layout(archives, world_huds::LEGACY_INTERACTIVE_BAR_HASH)
    {
        world_huds::prepare_legacy_interactive_bar_layout(&mut interactive_bar);
        docs.push(interactive_bar);
    }
    if let Some(mut anti_enthrallment) =
        load_optional_layout(archives, world_huds::LEGACY_ANTI_ENTHRALLMENT_HASH)
    {
        world_huds::prepare_legacy_anti_enthrallment_layout(&mut anti_enthrallment);
        docs.push(anti_enthrallment);
    }
    if let Some(mut equip_repair_alert) =
        load_optional_layout(archives, world_huds::LEGACY_EQUIP_REPAIR_ALERT_HASH)
    {
        world_huds::prepare_legacy_equip_repair_alert_layout(&mut equip_repair_alert);
        docs.push(equip_repair_alert);
    }
    if let Some(mut carry_alert) =
        load_optional_layout(archives, world_huds::LEGACY_CARRY_ALERT_HASH)
    {
        world_huds::prepare_legacy_carry_alert_layout(&mut carry_alert);
        docs.push(carry_alert);
    }
    if let Some(mut compose_progress) =
        load_optional_layout(archives, world_huds::LEGACY_COMPOSE_PROGRESS_HASH)
    {
        world_huds::prepare_legacy_compose_progress_layout(&mut compose_progress);
        docs.push(compose_progress);
    }
    if let Some(mut notice_func_zone) =
        load_optional_layout(archives, world_huds::LEGACY_NOTICE_FUNC_ZONE_HASH)
    {
        world_huds::prepare_legacy_notice_func_zone_layout(&mut notice_func_zone);
        docs.push(notice_func_zone);
    }
    if let Some(mut centre) = load_optional_layout(archives, LEGACY_SYS_MSG_CENTRE_HASH) {
        prepare_legacy_sys_msg_centre_layout(&mut centre);
        docs.push(centre);
    }
    if let Some(mut news_message) =
        load_optional_layout(archives, world_huds::LEGACY_NEWS_MESSAGE_HASH)
    {
        world_huds::prepare_legacy_news_message_layout(&mut news_message);
        docs.push(news_message);
    }
    if let (Some(gframe), Some(gt0), Some(gt1), Some(gt2), Some(gt3)) = (
        load_optional_layout(archives, guild::LEGACY_GUILD_PANEL_HASH),
        load_optional_layout(archives, guild::LEGACY_GUILD_TAB_HASHES[0]),
        load_optional_layout(archives, guild::LEGACY_GUILD_TAB_HASHES[1]),
        load_optional_layout(archives, guild::LEGACY_GUILD_TAB_HASHES[2]),
        load_optional_layout(archives, guild::LEGACY_GUILD_TAB_HASHES[3]),
    ) {
        docs.push(guild::compose_legacy_guild_layout(
            &gframe,
            [&gt0, &gt1, &gt2, &gt3],
        ));
    }
    for hash in guild::LEGACY_TONG_SUBSCREEN_HASHES {
        if let Some(doc) = load_optional_layout(archives, hash) {
            docs.push(doc);
        }
    }

    let skill_tree_popup =
        load_optional_layout(archives, skill_screen::LEGACY_SKILL_TREE_POPUP_HASH);
    if let Some(doc) = skill_tree_popup.as_ref() {
        docs.push(doc.clone());
    }
    let select_skill_level =
        load_optional_layout(archives, skill_screen::LEGACY_SELECT_SKILL_LEVEL_HASH)
            .map(|doc| skill_screen::prepare_legacy_select_skill_level_layout(&doc));
    if let Some(doc) = select_skill_level.as_ref() {
        docs.push(doc.clone());
    }

    let f5_assets = load_legacy_f5_assets(archives, skill_tree_popup, select_skill_level).map(
        |(composed, assets)| {
            docs.push(composed);
            assets
        },
    );

    ParityHostStates::load_layouts(archives, &mut docs);

    (docs, f5_assets)
}

fn sprite_exists_in_pak(pak_source: Option<&Rc<RefCell<PakSpriteSource>>>, hash: u32) -> bool {
    let Some(source) = pak_source else {
        return true;
    };
    source
        .borrow()
        .archives()
        .iter()
        .any(|pak| pak.contains_hash(hash))
}

fn bind_legacy_world_screen(
    screen: &mut OpenScreen,
    pak_source: Option<&Rc<RefCell<PakSpriteSource>>>,
) {
    bind_legacy_f3_widgets(screen, |hash| sprite_exists_in_pak(pak_source, hash));
    bind_legacy_f4_widgets(screen);
    skill_screen::bind_legacy_f5_widgets(screen, |hash| sprite_exists_in_pak(pak_source, hash));
    skill_screen::bind_legacy_quickbar_widgets(screen, |hash| {
        sprite_exists_in_pak(pak_source, hash)
    });
    if screen.hash == skill_screen::LEGACY_QUICKBAR_HASH {
        skill_screen::sync_legacy_quickbar_state(screen, false, false);
    }
    skill_screen::bind_legacy_skill_bar_widgets(screen);
    skill_screen::bind_legacy_book_appendix_widgets(screen, |hash| {
        sprite_exists_in_pak(pak_source, hash)
    });
    crate::minimap::bind_legacy_minimap_widgets(screen, |hash| {
        sprite_exists_in_pak(pak_source, hash)
    });
    crate::world_map::bind_legacy_regional_map_widgets(screen, |hash| {
        sprite_exists_in_pak(pak_source, hash)
    });
    crate::world_map::bind_legacy_world_map_widgets(screen, |hash| {
        sprite_exists_in_pak(pak_source, hash)
    });
    crate::world_map::bind_legacy_input_pos_widgets(screen, |hash| {
        sprite_exists_in_pak(pak_source, hash)
    });
    quest_log::bind_legacy_quest_log_widgets(screen, |hash| sprite_exists_in_pak(pak_source, hash));
    quest_log::bind_legacy_task_cancel_widgets(screen, None, |hash| {
        sprite_exists_in_pak(pak_source, hash)
    });
    chat::bind_legacy_chat_widgets(screen, |hash| sprite_exists_in_pak(pak_source, hash));
    chat::bind_legacy_face_selector_widgets(screen, |hash| sprite_exists_in_pak(pak_source, hash));
    chat::bind_legacy_player_interact_widgets(screen, |hash| {
        sprite_exists_in_pak(pak_source, hash)
    });
    party::bind_legacy_party_widgets(screen, |hash| sprite_exists_in_pak(pak_source, hash));
    role_status_hud::bind_legacy_role_status_widgets(screen);
    world_huds::bind_legacy_system_status_widgets(screen);
    world_huds::bind_legacy_gather_progress_widgets(screen);
    world_huds::bind_legacy_interactive_bar_widgets(screen, true);
    world_huds::bind_legacy_anti_enthrallment_widgets(screen);
    world_huds::bind_legacy_equip_repair_alert_widgets(screen);
    world_huds::bind_legacy_carry_alert_widgets(screen);
    world_huds::bind_legacy_compose_progress_widgets(screen);
    world_huds::bind_legacy_notice_func_zone_widgets(screen);
    world_huds::bind_legacy_news_message_widgets(screen);
    bind_legacy_sys_msg_centre_widgets(screen);
    guild::bind_legacy_guild_widgets(screen, |hash| sprite_exists_in_pak(pak_source, hash));
    guild::bind_legacy_tong_subscreen_widgets(screen);
    trade::bind_legacy_trade_widgets(screen, |hash| sprite_exists_in_pak(pak_source, hash));
    stall::bind_legacy_stall_widgets(screen, |hash| sprite_exists_in_pak(pak_source, hash));
    storage::bind_legacy_storage_widgets(screen, |hash| sprite_exists_in_pak(pak_source, hash));
    shop::bind_legacy_shop_widgets(screen, |hash| sprite_exists_in_pak(pak_source, hash));
    equip_shop_panel::bind_legacy_equip_shop_widgets(screen, |hash| {
        sprite_exists_in_pak(pak_source, hash)
    });
    offline_trade_panel::bind_legacy_offline_trade_widgets(screen, |hash| {
        sprite_exists_in_pak(pak_source, hash)
    });
    npc_dialog_panel::bind_legacy_npc_dialog_widgets(screen, |hash| {
        sprite_exists_in_pak(pak_source, hash)
    });
    ParityHostStates::bind_widgets(screen, pak_source);
}

fn open_preferred_world_screen(
    shell: &mut DawnUiShell,
    pak_source: Option<&Rc<RefCell<PakSpriteSource>>>,
    audio: Option<&WorldAudioDirector>,
    legacy_hash: u32,
    fallback_hash: u32,
    modal: bool,
) -> Option<u32> {
    let hash = if shell.loader().by_hash(legacy_hash).is_some() {
        legacy_hash
    } else {
        fallback_hash
    };
    let opened = if modal {
        shell.open_modal(hash)
    } else {
        shell.open(hash)
    };
    if opened {
        if let Some(screen) = shell.screens_mut().iter_mut().find(|s| s.hash == hash) {
            bind_legacy_world_screen(screen, pak_source);
        }
        if let Some(audio) = audio {
            audio.play_ui_sfx(1);
        }
        Some(hash)
    } else {
        None
    }
}

fn ensure_persistent_hud_open(
    shell: &mut DawnUiShell,
    pak_source: Option<&Rc<RefCell<PakSpriteSource>>>,
    hash: u32,
) {
    if shell.loader().by_hash(hash).is_none() {
        return;
    }
    if !shell.screens().iter().any(|s| s.hash == hash)
        && shell.open_in_layer(hash, ScreenLayer::Hud, false).is_ok()
    {
        if let Some(screen) = shell.screens_mut().iter_mut().find(|s| s.hash == hash) {
            bind_legacy_world_screen(screen, pak_source);
        }
    }
}

fn open_storage_lock_modal(
    shell: &mut DawnUiShell,
    world: &mut WorldItems,
    pak_source: Option<&Rc<RefCell<PakSpriteSource>>>,
    audio: Option<&WorldAudioDirector>,
) {
    world.storage_ui.modal_status_banner = None;
    let storage_view = world.session.storage_panel_view();
    let legacy_hash = if !storage_view.has_password() {
        storage::LEGACY_STORAGE_PW_SET_HASH
    } else {
        storage::LEGACY_STORAGE_PW_ASK_HASH
    };
    let _ = open_preferred_world_screen(
        shell,
        pak_source,
        audio,
        legacy_hash,
        storage::STORAGE_PASSWORD_MODAL_HASH,
        true,
    );
    storage::clear_password_modal_inputs(shell);
}

fn ensure_quickbar_open(
    shell: &mut DawnUiShell,
    pak_source: Option<&Rc<RefCell<PakSpriteSource>>>,
) {
    ensure_persistent_hud_open(shell, pak_source, skill_screen::LEGACY_QUICKBAR_HASH);
    ensure_persistent_hud_open(shell, pak_source, skill_screen::LEGACY_SKILL_BAR_HASH);
    ensure_persistent_hud_open(shell, pak_source, crate::minimap::LEGACY_MINIMAP_HASH);
    ensure_persistent_hud_open(shell, pak_source, party::LEGACY_PARTY_HUD_HASH);
    ensure_persistent_hud_open(shell, pak_source, role_status_hud::LEGACY_ROLE_STATUS_HASH);
    ensure_persistent_hud_open(shell, pak_source, world_huds::LEGACY_SYSTEM_STATUS_HASH);
    ensure_persistent_hud_open(shell, pak_source, world_huds::LEGACY_GATHER_PROGRESS_HASH);
    ensure_persistent_hud_open(shell, pak_source, world_huds::LEGACY_INTERACTIVE_BAR_HASH);
    ensure_persistent_hud_open(shell, pak_source, world_huds::LEGACY_ANTI_ENTHRALLMENT_HASH);
    ensure_persistent_hud_open(
        shell,
        pak_source,
        world_huds::LEGACY_EQUIP_REPAIR_ALERT_HASH,
    );
    ensure_persistent_hud_open(shell, pak_source, world_huds::LEGACY_CARRY_ALERT_HASH);
    ensure_persistent_hud_open(shell, pak_source, ib_shop::LEGACY_IB_MAIN_BUTTON_HASH);
    ensure_persistent_hud_open(shell, pak_source, world_huds::LEGACY_COMPOSE_PROGRESS_HASH);
    ensure_persistent_hud_open(shell, pak_source, world_huds::LEGACY_NOTICE_FUNC_ZONE_HASH);
    ensure_persistent_hud_open(shell, pak_source, world_huds::LEGACY_NEWS_MESSAGE_HASH);
    ensure_persistent_hud_open(shell, pak_source, LEGACY_SYS_MSG_CENTRE_HASH);
    if let Some(hud) = shell
        .screens_mut()
        .iter_mut()
        .find(|s| s.hash == party::LEGACY_PARTY_HUD_HASH)
    {
        if let Some(root) = hud.tree.widget_mut(hud.root) {
            root.flags.insert(WidgetFlags::HIDDEN);
        }
    }
}

fn should_hide_party_hud(
    shell: &DawnUiShell,
    parity: &ParityHostStates,
    has_members: bool,
) -> bool {
    !has_members
        || shell.screens().iter().any(|screen| {
            party::is_party_panel_hash(screen.hash)
                || guild::is_guild_panel_hash(screen.hash)
                || is_f3_screen_hash(screen.hash)
                || is_f4_screen_hash(screen.hash)
                || stall::is_stall_manage_hash(screen.hash)
                || stall::is_stall_buy_hash(screen.hash)
                || storage::is_storage_panel_hash(screen.hash)
                || shop::is_shop_panel_hash(screen.hash)
                || equip_shop_panel::is_equip_shop_hash(screen.hash)
                || trade::is_trade_panel_hash(screen.hash)
                || skill_screen::is_f5_skills_hash(screen.hash)
                || quest_log::is_quest_log_hash(screen.hash)
                || screen.hash == crate::world_map::LEGACY_WORLD_MAP_HASH
                || parity.hides_party_hud(screen)
        })
}

fn has_legacy_minimap_ui(shell: &DawnUiShell) -> bool {
    shell.screens().iter().any(|s| {
        s.hash == crate::minimap::LEGACY_MINIMAP_HASH
            || s.hash == crate::world_map::LEGACY_REGIONAL_MAP_HASH
    })
}

fn sync_legacy_minimap_visibility(shell: &mut DawnUiShell) {
    let regional_open = shell
        .screens()
        .iter()
        .any(|s| s.hash == crate::world_map::LEGACY_REGIONAL_MAP_HASH);
    for screen in shell.screens_mut() {
        if screen.hash == crate::minimap::LEGACY_MINIMAP_HASH {
            if let Some(root) = screen.tree.widget_mut(screen.root) {
                root.flags.set(WidgetFlags::HIDDEN, regional_open);
            }
        }
    }
}

fn open_legacy_regional_map(
    shell: &mut DawnUiShell,
    world: &mut WorldItems,
    pak_source: Option<&Rc<RefCell<PakSpriteSource>>>,
    result: &mut ShellResult,
) {
    if shell.open_full(crate::world_map::LEGACY_REGIONAL_MAP_HASH, false, true) {
        if let Some(screen) = shell
            .screens_mut()
            .iter_mut()
            .find(|s| s.hash == crate::world_map::LEGACY_REGIONAL_MAP_HASH)
        {
            bind_legacy_world_screen(screen, pak_source);
        }
        world.world_map.set_open(true);
        sync_legacy_minimap_visibility(shell);
        result.opened = Some(crate::world_map::LEGACY_REGIONAL_MAP_HASH);
    }
}

fn close_legacy_regional_map(
    shell: &mut DawnUiShell,
    world: &mut WorldItems,
    result: &mut ShellResult,
) -> bool {
    world.minimap_ctrl.reset_pan();
    if close_screen_by_hash(shell, crate::world_map::LEGACY_REGIONAL_MAP_HASH) {
        world.world_map.set_open(false);
        sync_legacy_minimap_visibility(shell);
        result.closed = Some(crate::world_map::LEGACY_REGIONAL_MAP_HASH);
        true
    } else {
        false
    }
}

fn open_legacy_input_pos(
    shell: &mut DawnUiShell,
    world: &mut WorldItems,
    pak_source: Option<&Rc<RefCell<PakSpriteSource>>>,
    map_id: u16,
    result: &mut ShellResult,
) {
    if shell.open_full(LEGACY_INPUT_POS_HASH, true, true) {
        world.input_pos_modal.open_for_map(map_id);
        world.minimap_ctrl.des_pos_input_open = true;
        if let Some(screen) = shell
            .screens_mut()
            .iter_mut()
            .find(|s| s.hash == LEGACY_INPUT_POS_HASH)
        {
            bind_legacy_world_screen(screen, pak_source);
            crate::world_map::sync_input_pos_widgets(screen, &world.input_pos_modal);
        }
        result.opened = Some(LEGACY_INPUT_POS_HASH);
    }
}

fn close_legacy_input_pos(
    shell: &mut DawnUiShell,
    world: &mut WorldItems,
    result: &mut ShellResult,
) {
    if close_screen_by_hash(shell, LEGACY_INPUT_POS_HASH) {
        world.input_pos_modal.close();
        world.minimap_ctrl.des_pos_input_open = false;
        result.closed = Some(LEGACY_INPUT_POS_HASH);
    }
}

fn open_legacy_world_map(
    shell: &mut DawnUiShell,
    pak_source: Option<&Rc<RefCell<PakSpriteSource>>>,
    result: &mut ShellResult,
) {
    if shell.open_full(crate::world_map::LEGACY_WORLD_MAP_HASH, false, true) {
        if let Some(screen) = shell
            .screens_mut()
            .iter_mut()
            .find(|s| s.hash == crate::world_map::LEGACY_WORLD_MAP_HASH)
        {
            bind_legacy_world_screen(screen, pak_source);
        }
        result.opened = Some(crate::world_map::LEGACY_WORLD_MAP_HASH);
    }
}

fn open_legacy_book_appendix(
    shell: &mut DawnUiShell,
    pak_source: Option<&Rc<RefCell<PakSpriteSource>>>,
    book_appendix_ui: &skill_screen::BookAppendixUiState,
) -> bool {
    if shell
        .screens()
        .iter()
        .any(|s| s.hash == skill_screen::LEGACY_BOOK_APPENDIX_HASH)
    {
        return false;
    }
    if !shell.open_full(skill_screen::LEGACY_BOOK_APPENDIX_HASH, false, false) {
        return false;
    }
    if let Some(screen) = shell
        .screens_mut()
        .iter_mut()
        .find(|s| s.hash == skill_screen::LEGACY_BOOK_APPENDIX_HASH)
    {
        bind_legacy_world_screen(screen, pak_source);
        skill_screen::sync_book_appendix_button_states(book_appendix_ui, screen);
    }
    true
}

fn clear_pending_skill_drag(
    shell: &mut DawnUiShell,
    skill_ui: &mut skill_screen::SkillUiState,
) -> bool {
    skill_ui.pending_drag_right_cancel = false;
    let Some(pending) = skill_ui.pending_drag.take() else {
        return false;
    };
    if let Some(screen) = shell
        .screens_mut()
        .iter_mut()
        .find(|screen| screen.id == pending.screen_id)
    {
        screen.tree.cancel_drag_and_capture();
    }
    true
}

fn close_skill_level_picker(
    shell: &mut DawnUiShell,
    skill_ui: &mut skill_screen::SkillUiState,
) -> bool {
    skill_ui.level_picker = None;
    skill_ui.hovered_skill = None;
    close_screen_by_hash(shell, skill_screen::LEGACY_SELECT_SKILL_LEVEL_HASH)
}

fn quickbar_drop_col(shell: &DawnUiShell, cursor: PointI) -> Option<(bool, u8)> {
    if shell
        .screens()
        .iter()
        .any(|s| s.hash == skill_screen::LEGACY_QUICKBAR_HASH)
    {
        let top_is_quickbar_or_none = shell
            .screens()
            .iter()
            .rev()
            .find(|s| !shell.accepts_input(s.id) || s.tree.hit_test(cursor).is_some())
            .is_none_or(|s| s.hash == skill_screen::LEGACY_QUICKBAR_HASH);
        if top_is_quickbar_or_none {
            skill_screen::legacy_quickbar_slot_target_at(shell, cursor)
        } else {
            None
        }
    } else if !shell.is_input_consumed_at(cursor) {
        skill_screen::quickbar_slot_at(shell.viewport(), cursor).map(|col| (false, col))
    } else {
        None
    }
}

fn try_drop_pending_skill_drag(
    shell: &DawnUiShell,
    world: &mut WorldItems,
    pending: skill_screen::PendingSkillDrag,
    cursor: PointI,
) -> bool {
    if world.skill_ui.quickbar_locked
        || !shell.accepts_input(pending.screen_id)
        || shell.has_modal()
        || skill_screen::local_player_dw_id(&world.session) != Some(pending.local_dw_id)
        || world
            .session
            .effective_skill_level(pending.skill_id)
            .is_none()
    {
        return false;
    }
    let Some((is_subbar, col)) = quickbar_drop_col(shell, cursor) else {
        return false;
    };
    let target_page = if is_subbar {
        (world.skill_ui.quickbar_page + 1) % 3
    } else {
        world.skill_ui.quickbar_page
    };
    let _ = world.session.assign_quickbar(
        target_page,
        col,
        4,
        pending.chosen_level,
        i32::from(pending.skill_id),
    );
    true
}

fn sync_legacy_f5_route_layout(
    shell: &mut DawnUiShell,
    world: &mut WorldItems,
    assets: Option<&LegacyF5Assets>,
    pak_source: Option<&Rc<RefCell<PakSpriteSource>>>,
) {
    let Some(assets) = assets else {
        return;
    };
    let route = world
        .session
        .sim
        .world
        .local_equip_context()
        .map(|ctx| ctx.route)
        .unwrap_or(0);
    if world.skill_ui.active_f5_route == Some(route) {
        return;
    }
    let branch_hash = SkillTable::branch_layout_hash(route);
    let Some(pad) = assets
        .branches
        .get(&branch_hash)
        .or_else(|| assets.branches.get(&skill_screen::LEGACY_F5_NO_ROUTE_HASH))
    else {
        return;
    };
    let doc = skill_screen::compose_legacy_f5_layout_with_tabs(
        &assets.frame,
        pad,
        assets.jump.as_ref(),
        [
            assets.live_skill.as_ref(),
            assets.book.as_ref(),
            assets.book.as_ref(),
        ],
    );
    shell.loader_mut().upsert(doc);
    world.skill_ui.active_f5_route = Some(route);
    if shell.reload_open_screen(skill_screen::LEGACY_F5_FRAME_HASH) {
        let _ = clear_pending_skill_drag(shell, &mut world.skill_ui);
        let _ = close_skill_level_picker(shell, &mut world.skill_ui);
        if let Some(screen) = shell
            .screens_mut()
            .iter_mut()
            .find(|s| s.hash == skill_screen::LEGACY_F5_FRAME_HASH)
        {
            bind_legacy_world_screen(screen, pak_source);
            let active_tab = world.skill_ui.active_tab;
            skill_screen::set_f5_tab(&mut world.skill_ui, screen, active_tab);
        }
    }
}

struct LoginState {
    screen: LoginScreen,
    role_select: RoleSelectScreen,
    role_preview: RolePreviewState,
    bishop: BishopSession,
    authenticated_account: Option<String>,
    connect_info: ConnectInfoModal,
    active_login_bg: String,
    pending_enter_info: Option<BishopEnterGameInfo>,
    logo_splash_active: bool,
    logo_splash_start_ms: Option<u32>,
}

fn ensure_chat_panel_open(
    shell: &mut DawnUiShell,
    pak_source: Option<&Rc<RefCell<PakSpriteSource>>>,
) {
    let target_hash = if shell
        .loader()
        .by_hash(chat::LEGACY_CHAT_PANEL_HASH)
        .is_some()
    {
        chat::LEGACY_CHAT_PANEL_HASH
    } else {
        chat::CHAT_PANEL_HASH
    };
    if !shell
        .screens()
        .iter()
        .any(|screen| screen.hash == target_hash)
        && shell
            .open_in_layer(target_hash, ScreenLayer::Hud, false)
            .is_ok()
        && target_hash == chat::LEGACY_CHAT_PANEL_HASH
    {
        if let Some(screen) = shell
            .screens_mut()
            .iter_mut()
            .find(|s| s.hash == target_hash)
        {
            bind_legacy_world_screen(screen, pak_source);
        }
    }
}

fn find_chat_edit(shell: &DawnUiShell) -> Option<(usize, jx2_ui::WidgetId)> {
    shell
        .screens()
        .iter()
        .enumerate()
        .find_map(|(idx, screen)| {
            chat::is_chat_panel_hash(screen.hash)
                .then(|| chat::find_chat_input_id(screen).map(|id| (idx, id)))
                .flatten()
        })
}

fn is_chat_edit_focused(shell: &DawnUiShell) -> bool {
    find_chat_edit(shell)
        .is_some_and(|(idx, id)| shell.screens()[idx].edits().focused() == Some(id))
}

fn is_chat_edit_composing(shell: &DawnUiShell) -> bool {
    find_chat_edit(shell).is_some_and(|(idx, id)| {
        let edits = shell.screens()[idx].edits();
        edits.focused() == Some(id) && edits.has_active_preedit()
    })
}

fn blur_other_screen_edits(shell: &mut DawnUiShell, keep_idx: usize) {
    for (i, screen) in shell.screens_mut().iter_mut().enumerate() {
        if i != keep_idx {
            let _ = screen.blur_edit();
        }
    }
}

fn focus_chat_edit(
    shell: &mut DawnUiShell,
    pak_source: Option<&Rc<RefCell<PakSpriteSource>>>,
    now_ms: u32,
) -> bool {
    ensure_chat_panel_open(shell, pak_source);
    let Some((idx, id)) = find_chat_edit(shell) else {
        return false;
    };
    blur_other_screen_edits(shell, idx);
    shell.screens_mut()[idx].focus_edit(id, now_ms)
}

pub(crate) fn prefill_chat_input(
    shell: &mut DawnUiShell,
    pak_source: Option<&Rc<RefCell<PakSpriteSource>>>,
    now_ms: u32,
    prefix: &str,
) -> bool {
    ensure_chat_panel_open(shell, pak_source);
    let Some((idx, id)) = find_chat_edit(shell) else {
        return false;
    };
    blur_other_screen_edits(shell, idx);
    let screen = &mut shell.screens_mut()[idx];
    let _ = screen.focus_edit(id, now_ms);
    screen.set_edit_text(id, prefix);
    screen.edits().focused() == Some(id)
}

fn append_chat_input_link(
    shell: &mut DawnUiShell,
    pak_source: Option<&Rc<RefCell<PakSpriteSource>>>,
    now_ms: u32,
    link: &str,
) -> bool {
    ensure_chat_panel_open(shell, pak_source);
    let Some((idx, id)) = find_chat_edit(shell) else {
        return false;
    };
    let mut updated = shell.screens()[idx].edit_value(id);
    updated.push_str(link);
    blur_other_screen_edits(shell, idx);
    let screen = &mut shell.screens_mut()[idx];
    let _ = screen.focus_edit(id, now_ms);
    screen.set_edit_text(id, &updated);
    screen.edits().focused() == Some(id)
}

fn clear_untouched_cycled_whisper_prefix(shell: &mut DawnUiShell, chat_ui: &mut chat::ChatUiState) {
    if let Some(prev_prefix) = chat_ui.last_cycled_whisper_prefix.take() {
        if let Some((screen_idx, edit_id)) = find_chat_edit(shell) {
            if shell.screens()[screen_idx].edit_value(edit_id) == prev_prefix {
                shell.screens_mut()[screen_idx].clear_edit(edit_id);
            }
        }
    }
}

// Legacy KUiPlayerBar::InputNameMsg (0x00675880) replaces any leading `/<OldName> ` while keeping the draft body.
fn format_cycled_whisper_input(
    existing: &str,
    prev_cycled_prefix: Option<&str>,
    new_prefix: &str,
) -> String {
    let body = if let Some(rest) = prev_cycled_prefix.and_then(|p| existing.strip_prefix(p)) {
        rest
    } else if let Some(rest) = existing.strip_prefix('/') {
        rest.split_once(' ').map_or("", |(_, body)| body)
    } else {
        existing
    };
    let mut out = String::with_capacity(new_prefix.len() + body.len());
    out.push_str(new_prefix);
    out.push_str(body);
    out
}

fn apply_chat_cycle(
    shell: &mut DawnUiShell,
    pak_source: Option<&Rc<RefCell<PakSpriteSource>>>,
    world: &mut WorldItems,
    delta: isize,
    now_ms: u32,
) -> bool {
    let chat_view = world.session.chat_view();
    let Some(target) = world.chat_ui.cycle_channel(&chat_view, delta) else {
        return false;
    };
    match target {
        chat::ChatCycleTarget::Whisper(peer) => {
            let prefix = format!("/{peer} ");
            let prev_prefix = world.chat_ui.last_cycled_whisper_prefix.take();
            let existing = find_chat_edit(shell)
                .map(|(screen_idx, edit_id)| shell.screens()[screen_idx].edit_value(edit_id))
                .unwrap_or_default();
            let updated = format_cycled_whisper_input(&existing, prev_prefix.as_deref(), &prefix);
            world.chat_ui.last_cycled_whisper_prefix = Some(prefix);
            world.chat_ui.status_banner = None;
            let _ = prefill_chat_input(shell, pak_source, now_ms, &updated);
        }
        chat::ChatCycleTarget::Channel(_) => {
            world.chat_ui.status_banner = None;
            clear_untouched_cycled_whisper_prefix(shell, &mut world.chat_ui);
        }
    }
    true
}

fn decode_shortcut_phrase(raw: &str) -> std::borrow::Cow<'_, str> {
    if raw.is_ascii()
        || !raw.chars().all(|ch| (ch as u32) <= 0xFF)
        || raw.chars().all(|ch| jx2_text::char_to_tcvn3(ch).is_some())
    {
        return std::borrow::Cow::Borrowed(raw);
    }
    let raw_bytes: Vec<u8> = raw.chars().map(|ch| ch as u8).collect();
    std::borrow::Cow::Owned(jx2_text::tcvn3_to_utf8(&raw_bytes).into_owned())
}

fn submit_chat_text(
    shell: &mut DawnUiShell,
    world: &mut WorldItems,
    is_connected: bool,
    screen_idx: usize,
    edit_id: WidgetId,
    raw_text: String,
    now_ms: u32,
) -> Vec<ScriptHostCommand> {
    if raw_text.trim().is_empty() {
        world.chat_ui.status_banner = None;
        world.chat_ui.recall_cursor = None;
        let _ = shell.screens_mut()[screen_idx].blur_edit();
        return Vec::new();
    }
    sync_shortcut_runtime_context(world);
    match try_handle_slash_or_auto_command(&raw_text, &mut world.shortcuts, &mut world.session) {
        SlashCommandOutcome::Handled { commands, banner } => {
            world.chat_ui.push_recall(raw_text);
            world.chat_ui.status_banner = banner;
            world.chat_ui.cycle_whisper_index = None;
            world.chat_ui.last_cycled_whisper_prefix = None;
            let screen = &mut shell.screens_mut()[screen_idx];
            screen.clear_edit(edit_id);
            let _ = screen.blur_edit();
            return commands;
        }
        SlashCommandOutcome::FallthroughToChat => {}
    }
    let send_result = if !is_connected {
        Err(ChatSendError::Disconnected)
    } else {
        let chat_view = world.session.chat_view();
        let active_channel_id = world
            .chat_ui
            .resolved_channel(&chat_view)
            .map(|c| c.channel_id);
        jx2_social::parse_chat_input(&raw_text, &chat_view.channels, active_channel_id)
            .and_then(|req| world.session.request_chat_send(&req, now_ms))
    };
    match send_result {
        Ok(()) => {
            world.chat_ui.push_recall(raw_text);
            world.chat_ui.status_banner = None;
            world.chat_ui.cycle_whisper_index = None;
            world.chat_ui.last_cycled_whisper_prefix = None;
            let screen = &mut shell.screens_mut()[screen_idx];
            screen.clear_edit(edit_id);
            let _ = screen.blur_edit();
        }
        Err(err) => {
            world.chat_ui.status_banner = Some(chat::ChatUiState::format_error(err));
            shell.screens_mut()[screen_idx].set_edit_text(edit_id, &raw_text);
        }
    }
    Vec::new()
}

fn toggle_normal_screen(shell: &mut DawnUiShell, hash: u32, result: &mut ShellResult) {
    if let Some(id) = shell
        .screens()
        .iter()
        .find(|s| s.hash == hash)
        .map(|s| s.id)
    {
        let closed = shell.close(id);
        result.closed = closed;
        result.consumed = true;
        result.redraw = true;
    } else if shell.open(hash) {
        result.opened = Some(hash);
        result.consumed = true;
        result.redraw = true;
    }
}

fn maybe_trigger_initial_guild_sync(world: &mut WorldItems, connected: bool) {
    if connected
        && !world.guild_ui.initial_sync_sent
        && !world.session.request_initial_guild_sync().is_empty()
    {
        world.guild_ui.initial_sync_sent = true;
    }
}

fn toggle_guild_panel_inner(
    shell: &mut DawnUiShell,
    pak_source: Option<&Rc<RefCell<PakSpriteSource>>>,
    world: &mut WorldItems,
    result: &mut ShellResult,
) -> bool {
    let guild_hash = if shell
        .loader()
        .by_hash(guild::LEGACY_GUILD_PANEL_HASH)
        .is_some()
    {
        guild::LEGACY_GUILD_PANEL_HASH
    } else {
        guild::GUILD_PANEL_HASH
    };
    toggle_normal_screen(shell, guild_hash, result);
    if result.opened.is_some_and(guild::is_guild_panel_hash)
        || result.closed.is_some_and(guild::is_guild_panel_hash)
    {
        world.guild_ui.reset_panel_state();
        if let Some(opened_hash) = result.opened {
            if opened_hash == guild::LEGACY_GUILD_PANEL_HASH {
                if let Some(screen) = shell
                    .screens_mut()
                    .iter_mut()
                    .find(|s| s.hash == opened_hash)
                {
                    bind_legacy_world_screen(screen, pak_source);
                }
            }
            guild::sync_guild_edit_visibility(
                shell,
                matches!(
                    world.session.guild_view(),
                    jx2_social::GuildPanelView::MemberSummary { .. }
                ),
                world.guild_ui.active_tab,
            );
            guild::sync_legacy_online_checkbox(shell, world.guild_ui.online_only);
        }
        return true;
    }
    false
}

fn open_tong_subscreen_inner(shell: &mut DawnUiShell, hash: u32) -> bool {
    if !guild::is_tong_subscreen_hash(hash) || !shell.open(hash) {
        return false;
    }
    if let Some(screen) = shell.screens_mut().iter_mut().find(|s| s.hash == hash) {
        guild::bind_legacy_tong_subscreen_widgets(screen);
    }
    true
}

pub const LEGACY_CLIENT_PAKS: [&str; 9] = [
    "shiina.pak",
    "update.pak",
    "update_c.pak",
    "maps.pak",
    "resource.pak",
    "ui.pak",
    "image.pak",
    "uimage.pak",
    "spr.pak",
];

/// Resolves legacy sprite PAK paths from `EopiVip.ini`/`package.ini` in numeric slot order,
/// falling back to `LEGACY_CLIENT_PAKS` when no package INI exists.
/// See docs/evidence/vfs-precedence-config-persistence-ime-and-packaging.md §2.2.
fn resolve_legacy_sprite_pak_paths(data_dir: &Path) -> Vec<PathBuf> {
    let mut paths = jx2_vfs::resolve_pak_paths_from_ini(data_dir);
    if paths.is_empty() {
        if let Some(parent) = data_dir.parent() {
            paths = jx2_vfs::resolve_pak_paths_from_ini(parent);
        }
    }
    if !paths.is_empty() {
        return paths;
    }
    LEGACY_CLIENT_PAKS
        .iter()
        .filter_map(|name| jx2_vfs::resolve_case_insensitive_child(data_dir, name))
        .filter(|path| path.is_file())
        .collect()
}

/// Open the ordered legacy PAK sprite/layout source from a client `data/` directory.
pub fn open_legacy_sprite_source(
    data_dir: &Path,
) -> Result<Option<Rc<RefCell<PakSpriteSource>>>, SpriteError> {
    let paths = resolve_legacy_sprite_pak_paths(data_dir);
    if paths.is_empty() {
        return Ok(None);
    }
    Ok(Some(Rc::new(RefCell::new(
        PakSpriteSource::from_pak_paths(&paths)?,
    ))))
}

fn bind_legacy_screen_widgets(screen: &mut OpenScreen) {
    bind_legacy_login_bg_widgets(screen);
    bind_legacy_login_widgets(screen);
    bind_legacy_realm_select_widgets(screen);
    bind_legacy_role_select_widgets(screen);
    bind_legacy_create_role_widgets(screen);
    bind_legacy_connect_info_widgets(screen, &ConnectInfoStage::Hidden);
    bind_legacy_system_menu_widgets(screen);
    bind_legacy_options_widgets(screen);
    role_status_hud::bind_legacy_role_status_widgets(screen);
    world_huds::bind_legacy_system_status_widgets(screen);
    world_huds::bind_legacy_gather_progress_widgets(screen);
    world_huds::bind_legacy_interactive_bar_widgets(screen, true);
    skill_screen::bind_legacy_skill_bar_widgets(screen);
}

fn has_legacy_connect_info(shell: &DawnUiShell) -> bool {
    shell.loader().by_hash(LEGACY_CONNECT_INFO_HASH).is_some()
}

fn open_connect_info(shell: &mut DawnUiShell, login: &mut LoginState) -> Option<u32> {
    if !shell.open_full(LEGACY_CONNECT_INFO_HASH, true, false) {
        return None;
    }
    let is_confirm_delete = matches!(
        login.connect_info.stage(),
        ConnectInfoStage::ConfirmDeleteRole { .. }
    );
    for screen in shell.screens_mut() {
        if screen.hash == LEGACY_CONNECT_INFO_HASH {
            bind_legacy_connect_info_widgets(screen, login.connect_info.stage());
            if !is_confirm_delete {
                let _ = screen.blur_edit();
                if let Some(pw_id) = screen.tree.find("Password") {
                    screen.clear_edit(pw_id);
                }
            }
        } else {
            let _ = screen.blur_edit();
        }
    }
    sync_login_background(shell, Some(&mut login.active_login_bg));
    sync_role_preview_target(shell, login);
    Some(LEGACY_CONNECT_INFO_HASH)
}

fn open_connect_info_confirm_delete(
    shell: &mut DawnUiShell,
    login: &mut LoginState,
    role_name: String,
    now_ms: u32,
) -> Option<u32> {
    if !has_legacy_connect_info(shell) {
        return None;
    }
    login
        .connect_info
        .show_progress(ConnectInfoStage::ConfirmDeleteRole { role_name });
    let opened = open_connect_info(shell, login)?;
    if let Some(screen) = shell
        .screens_mut()
        .iter_mut()
        .find(|s| s.hash == LEGACY_CONNECT_INFO_HASH)
    {
        if let Some(pw_id) = screen.tree.find("Password") {
            screen.clear_edit(pw_id);
            let _ = screen.focus_edit(pw_id, now_ms);
        }
    }
    Some(opened)
}

fn open_connect_info_progress(
    shell: &mut DawnUiShell,
    login: &mut LoginState,
    stage: ConnectInfoStage,
) -> Option<u32> {
    if !has_legacy_connect_info(shell) {
        return None;
    }
    login.connect_info.show_progress(stage);
    open_connect_info(shell, login)
}

fn open_connect_info_error(
    shell: &mut DawnUiShell,
    login: &mut LoginState,
    message: impl Into<String>,
    return_to: ConnectReturnTarget,
) -> Option<u32> {
    if !has_legacy_connect_info(shell) {
        return None;
    }
    login.connect_info.show_error(message, return_to);
    open_connect_info(shell, login)
}

fn open_connect_info_account_action(
    shell: &mut DawnUiShell,
    login: &mut LoginState,
    message: impl Into<String>,
    url: impl Into<String>,
) -> Option<u32> {
    if !has_legacy_connect_info(shell) {
        return None;
    }
    login.connect_info.show_account_action(message, url);
    open_connect_info(shell, login)
}

fn handle_bishop_auth_failed(
    shell: &mut DawnUiShell,
    login: &mut LoginState,
    message: &str,
    result_code: Option<u32>,
) {
    login.authenticated_account = None;
    login.screen.on_auth_failed(message);
    let info_id = auth_error_info_string_id(result_code);
    let modal_msg = login.connect_info.strings().get(info_id).to_string();
    if matches!(
        result_code.map(|code| code & 0xFF00_FFFF),
        Some(0x0a | 0x0b)
    ) {
        let _ = open_connect_info_account_action(shell, login, modal_msg, String::new());
    } else {
        let _ = open_connect_info_error(shell, login, modal_msg, ConnectReturnTarget::Login);
    }
}

/// Opens `http://`/`https://` URL via OS shell (`ShellExecute` `0x0065b0bb`); no-op in `#[cfg(test)]`.
fn open_external_url(url: &str) -> bool {
    let trimmed = url.trim();
    if !(trimmed.starts_with("http://") || trimmed.starts_with("https://")) {
        return false;
    }
    #[cfg(test)]
    {
        true
    }
    #[cfg(not(test))]
    {
        #[cfg(target_os = "windows")] // rundll32 avoids cmd.exe interpreting `&`/`|` query chars
        let status = std::process::Command::new("rundll32")
            .args(["url.dll,FileProtocolHandler", trimmed])
            .spawn();
        #[cfg(target_os = "macos")]
        let status = std::process::Command::new("open").arg(trimmed).spawn();
        #[cfg(all(unix, not(target_os = "macos")))]
        let status = std::process::Command::new("xdg-open").arg(trimmed).spawn();
        status.is_ok()
    }
}

fn close_connect_info(shell: &mut DawnUiShell, login: &mut LoginState) -> Option<u32> {
    login.connect_info.hide();
    if let Some(screen) = shell
        .screens_mut()
        .iter_mut()
        .find(|s| s.hash == LEGACY_CONNECT_INFO_HASH)
    {
        if let Some(pw_id) = screen.tree.find("Password") {
            screen.clear_edit(pw_id);
        }
        let _ = screen.blur_edit();
    }
    shell
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_CONNECT_INFO_HASH)
        .map(|s| s.id)
        .and_then(|id| shell.close(id))
}

fn restore_connect_return_target(
    shell: &mut DawnUiShell,
    login: &mut LoginState,
    target: ConnectReturnTarget,
    now_ms: u32,
) -> Option<u32> {
    let mut opened = None;
    match target {
        ConnectReturnTarget::Login => {
            let login_hash = if shell.loader().by_hash(LEGACY_LOGIN_HASH).is_some() {
                LEGACY_LOGIN_HASH
            } else {
                LOGIN_SCREEN_HASH
            };
            if !shell.screens().iter().any(|s| is_login_hash(s.hash))
                && shell.open_full(login_hash, false, false)
            {
                opened = Some(login_hash);
                if let Some(screen) = shell
                    .screens_mut()
                    .iter_mut()
                    .find(|s| s.hash == login_hash)
                {
                    bind_legacy_screen_widgets(screen);
                }
            }
            if let Some(screen) = shell
                .screens_mut()
                .iter_mut()
                .find(|s| is_login_hash(s.hash))
            {
                login.screen.sync_widgets(screen);
                login.screen.prefill_and_focus(screen, now_ms);
            }
        }
        ConnectReturnTarget::RoleSelect => {
            for hash in [CREATE_ROLE_HASH, LEGACY_CREATE_ROLE_HASH] {
                if let Some(id) = shell
                    .screens()
                    .iter()
                    .find(|s| s.hash == hash)
                    .map(|s| s.id)
                {
                    let _ = shell.close(id);
                }
            }
            let role_hash = if shell.loader().by_hash(LEGACY_ROLE_SELECT_HASH).is_some() {
                LEGACY_ROLE_SELECT_HASH
            } else {
                ROLE_SELECT_HASH
            };
            if !shell.screens().iter().any(|s| is_role_select_hash(s.hash))
                && shell.open_full(role_hash, false, false)
            {
                opened = Some(role_hash);
                if let Some(screen) = shell.screens_mut().iter_mut().find(|s| s.hash == role_hash) {
                    bind_legacy_screen_widgets(screen);
                }
            }
            if let Some(screen) = shell
                .screens_mut()
                .iter_mut()
                .find(|s| is_role_select_hash(s.hash))
            {
                login.role_select.sync_widgets(screen);
            }
        }
        ConnectReturnTarget::ConfirmDeleteRole { role_name } => {
            return open_connect_info_confirm_delete(shell, login, role_name, now_ms);
        }
    }
    sync_login_background(shell, Some(&mut login.active_login_bg));
    sync_role_preview_target(shell, login);
    opened
}

fn sync_login_background(shell: &mut DawnUiShell, active_login_bg: Option<&mut String>) {
    let has_create_role = shell.screens().iter().any(|s| is_create_role_hash(s.hash));
    let has_connect_info = shell
        .screens()
        .iter()
        .any(|s| s.hash == LEGACY_CONNECT_INFO_HASH);

    for screen in shell.screens_mut() {
        if is_role_select_hash(screen.hash) {
            let hide = has_create_role || has_connect_info;
            if let Some(root) = screen.tree.widget_mut(screen.root) {
                root.flags.set(WidgetFlags::HIDDEN, hide);
            }
            if hide {
                let _ = screen.blur_edit();
            }
        } else if is_login_hash(screen.hash) || is_create_role_hash(screen.hash) {
            if let Some(root) = screen.tree.widget_mut(screen.root) {
                root.flags.set(WidgetFlags::HIDDEN, has_connect_info);
            }
            if has_connect_info {
                let _ = screen.blur_edit();
            }
        }
    }

    let detected_bg = if has_connect_info {
        None
    } else {
        shell
            .screens()
            .iter()
            .rev()
            .filter(|s| s.hash != LEGACY_LOGIN_BG_HASH && s.hash != LEGACY_CONNECT_INFO_HASH)
            .find_map(|s| {
                let root = s.tree.root().and_then(|id| s.tree.widget(id));
                if root.is_some_and(|w| w.flags.contains(WidgetFlags::HIDDEN)) {
                    return None;
                }
                let from_prop = root
                    .and_then(|w| w.props.get_text("LoginBg"))
                    .filter(|v| !v.trim().is_empty())
                    .map(|v| v.to_string());
                from_prop.or_else(|| match s.hash {
                    LEGACY_CREATE_ROLE_HASH => Some("Login4".to_string()),
                    LEGACY_ROLE_SELECT_HASH => Some("Login3".to_string()),
                    LEGACY_REALM_SELECT_HASH => Some("Login2".to_string()),
                    LEGACY_LOGIN_HASH => Some("Login5".to_string()),
                    _ => None,
                })
            })
    };

    // Preserve the last non-connect-info LoginBg while KUiConnectInfo is open so
    // KUiLoginBackGround never falls back to the 800x400 `[Init]` section.
    // See `docs/evidence/login-server-select-and-connect-info.md` §2.
    let active_bg = match (detected_bg, active_login_bg) {
        (Some(bg), Some(saved)) => {
            *saved = bg.clone();
            bg
        }
        (Some(bg), None) => bg,
        (None, Some(saved)) => {
            if saved.is_empty() || saved.eq_ignore_ascii_case("Init") {
                *saved = "Login5".to_string();
            }
            saved.clone()
        }
        (None, None) => {
            if has_connect_info {
                "Login5".to_string()
            } else {
                "Init".to_string()
            }
        }
    };

    for screen in shell.screens_mut() {
        if screen.hash == LEGACY_LOGIN_BG_HASH {
            select_legacy_login_bg(screen, &active_bg);
        }
    }
}

fn is_screen_widget_visible(screen: &OpenScreen, name: &str) -> bool {
    screen
        .tree
        .find(name)
        .and_then(|id| screen.tree.widget(id))
        .is_some_and(|w| !w.flags.contains(WidgetFlags::HIDDEN))
}

const ROLE_PREVIEW_CLICK_TURN_RAD: f32 = 0.15;
const LEGACY_BASE_VIEWPORT_W: f32 = 800.0;
const LEGACY_BASE_VIEWPORT_H: f32 = 600.0;
const LEGACY_DEFAULT_MODEL_POS_X: f32 = 365.0;
const LEGACY_DEFAULT_MODEL_POS_Y: f32 = 240.0;
const LEGACY_DEFAULT_MODEL_SCALE: f32 = 1.8;

fn is_screen_root_hidden(screen: &OpenScreen) -> bool {
    screen
        .tree
        .widget(screen.root)
        .is_some_and(|w| w.flags.contains(WidgetFlags::HIDDEN))
}

fn build_local_role_preview_target(
    world: &WorldItems,
    cached_role: Option<&BishopRoleEntry>,
) -> RolePreviewTarget {
    let local_key = world.session.sim.world.local_player;
    let local_entity = local_key.and_then(|key| world.session.sim.world.get(key));
    let body_type = if let Some(ent) = local_entity {
        if ent.figure <= 3 {
            ent.figure
        } else if ent.sex == 2 {
            2
        } else {
            0
        }
    } else if let Some(role) = cached_role {
        role.body_type()
    } else {
        0
    };
    let id_u16 = |value: i16| u16::try_from(value).unwrap_or(0);
    let positive_id = |value: i16| u16::try_from(value).ok().filter(|&id| id > 0);
    let (
        head_res_id,
        body_res_id,
        leg_res_id,
        coat_head_res_id,
        coat_body_res_id,
        coat_leg_res_id,
        main_weapon_res_id,
        off_hand_res_id,
        mount_res_id,
        cap_effect_id,
        cloth_effect_id,
        foot_effect_id,
        horse_effect_id,
    ) = if let Some(entity) = local_entity {
        let equipment = &entity.equipment;
        let ids = equipment.ids;
        let weapon = positive_id(ids.weapon);
        let (main, off_hand) = match ids.weapon_hand_mode {
            0 => (weapon, None),
            1 => (None, weapon),
            2 => (weapon, weapon),
            _ => (None, None),
        };
        let (mount, aura) = if equipment.is_riding {
            let aura = local_key
                .and_then(|key| world.session.sim.world.mount_aura(key))
                .and_then(|(_, active, id)| (active && id != 0).then_some(id));
            (positive_id(ids.horse), aura)
        } else {
            (None, None)
        };
        let effect = |range: std::ops::Range<usize>| {
            equipment.extra_slots[range]
                .iter()
                .copied()
                .find(|&id| id != 0)
        };
        (
            id_u16(ids.head),
            id_u16(ids.body),
            id_u16(ids.leg),
            id_u16(ids.coat_head),
            id_u16(ids.coat_body),
            id_u16(ids.coat_leg),
            main,
            off_hand,
            mount,
            effect(0..2),
            effect(2..4),
            effect(4..6),
            aura,
        )
    } else if let Some(role) = cached_role {
        (
            role.head_res_id(),
            role.body_res_id(),
            role.leg_res_id(),
            role.coat_head_res_id(),
            role.coat_body_res_id(),
            role.coat_leg_res_id(),
            None,
            None,
            None,
            None,
            None,
            None,
            None,
        )
    } else {
        (0, 0, 0, 0, 0, 0, None, None, None, None, None, None, None)
    };

    RolePreviewTarget::RoleSelect {
        body_type,
        head_res_id,
        body_res_id,
        leg_res_id,
        coat_head_res_id,
        coat_body_res_id,
        coat_leg_res_id,
        show_coat: world.show_coat,
        main_weapon_res_id,
        off_hand_res_id,
        mount_res_id,
        cap_effect_id,
        cloth_effect_id,
        foot_effect_id,
        horse_effect_id,
    }
}

fn is_widget_pressed(screen: &OpenScreen, name: &str) -> bool {
    screen
        .tree
        .find(name)
        .and_then(|id| screen.tree.widget(id))
        .is_some_and(|w| {
            !w.is_hidden()
                && !w.flags.contains(WidgetFlags::DISABLED)
                && w.state == WidgetState::Pressed
        })
}

fn active_preview_screen(shell: &DawnUiShell) -> Option<(&OpenScreen, bool)> {
    let blocked = shell.screens().iter().any(|s| {
        s.hash == LEGACY_CONNECT_INFO_HASH
            || ((is_realm_select_hash(s.hash) || is_login_hash(s.hash))
                && !is_screen_root_hidden(s))
    });
    if blocked {
        return None;
    }
    if let Some(screen) = shell
        .screens()
        .iter()
        .rev()
        .find(|s| is_create_role_hash(s.hash) && !is_screen_root_hidden(s))
    {
        return Some((screen, true));
    }
    if let Some(screen) = shell
        .screens()
        .iter()
        .rev()
        .find(|s| is_role_select_hash(s.hash) && !is_screen_root_hidden(s))
    {
        return Some((screen, false));
    }
    None
}

fn sync_role_preview_target(shell: &DawnUiShell, login: &mut LoginState) {
    let next_target = match active_preview_screen(shell) {
        Some((_, true)) => Some(RolePreviewTarget::CreateRole {
            body_type: login.role_select.body_type(),
        }),
        Some((_, false)) => {
            login
                .role_select
                .selected_role()
                .map(|role| RolePreviewTarget::RoleSelect {
                    body_type: role.body_type(),
                    head_res_id: role.head_res_id(),
                    body_res_id: role.body_res_id(),
                    leg_res_id: role.leg_res_id(),
                    coat_head_res_id: role.coat_head_res_id(),
                    coat_body_res_id: role.coat_body_res_id(),
                    coat_leg_res_id: role.coat_leg_res_id(),
                    show_coat: true,
                    main_weapon_res_id: None,
                    off_hand_res_id: None,
                    mount_res_id: None,
                    cap_effect_id: None,
                    cloth_effect_id: None,
                    foot_effect_id: None,
                    horse_effect_id: None,
                })
        }
        None => None,
    };
    if login.role_preview.target != next_target {
        login.role_preview.target = next_target;
        login.role_preview.yaw_rad = DEFAULT_PREVIEW_YAW_RAD;
        login.role_preview.anim_time_s = 0.0;
    }
}

/// Legacy `represent3.dll` `0x10027bb1` bottom-anchored foot projection; see docs/evidence/role-select-wire-and-3d-preview.md Addendum 3.
fn compute_role_preview_viewport(screen: &OpenScreen, viewport: (i32, i32)) -> [f32; 4] {
    let vw = viewport.0.max(1) as f32;
    let vh = viewport.1.max(1) as f32;

    let (feet_x, raw_top, model_scale) = if let Some(widget) = screen
        .tree
        .find("ModelPos")
        .and_then(|id| screen.tree.widget(id))
    {
        // Legacy `[ModelPos]` has no `._Parent` and stores screen-space coordinates directly;
        // reparenting top-level sections under `SelRole` (`Top=166`) offsets `absolute.y`.
        // See `docs/evidence/role-select-wire-and-3d-preview.md` §4 & Addendum 3.
        let rect = if widget.props.get_text("._Parent").is_some() {
            widget.absolute
        } else {
            widget.local
        };
        if rect.width > 0 && rect.height > 0 {
            return [
                rect.x as f32,
                rect.y as f32,
                rect.width as f32,
                rect.height as f32,
            ];
        }
        let variant_scale = screen
            .tree
            .position_variant()
            .and_then(|slot| widget.resolution_variant_props(slot))
            .and_then(|props| props.get_text("Scale"))
            .and_then(|s| s.trim().parse::<f32>().ok())
            .filter(|v| v.is_finite() && *v > 0.0);
        let model_scale = variant_scale.unwrap_or_else(|| {
            let base_scale = widget
                .props
                .get_text("Scale")
                .and_then(|s| s.trim().parse::<f32>().ok())
                .filter(|v| v.is_finite() && *v > 0.0)
                .unwrap_or(LEGACY_DEFAULT_MODEL_SCALE);
            base_scale * (vh / LEGACY_BASE_VIEWPORT_H)
        });
        (rect.x as f32, rect.y as f32, model_scale)
    } else {
        (
            LEGACY_DEFAULT_MODEL_POS_X * (vw / LEGACY_BASE_VIEWPORT_W),
            LEGACY_DEFAULT_MODEL_POS_Y * (vh / LEGACY_BASE_VIEWPORT_H),
            LEGACY_DEFAULT_MODEL_SCALE * (vh / LEGACY_BASE_VIEWPORT_H),
        )
    };

    let feet_y = vh - (raw_top - LEGACY_CAMERA_LOOK_AT_Y);
    let box_w = PREVIEW_ORTHO_WORLD_WIDTH * model_scale;
    let box_h = PREVIEW_ORTHO_WORLD_HEIGHT * model_scale;
    [
        feet_x - box_w * 0.5,
        feet_y - box_h * PREVIEW_FEET_FRAC_FROM_TOP,
        box_w,
        box_h,
    ]
}

fn handle_connect_info_cancel(
    shell: &mut DawnUiShell,
    login: &mut LoginState,
    now_ms: u32,
) -> (Option<u32>, Option<u32>) {
    login.bishop.disconnect();
    login.authenticated_account = None;
    login.role_select.on_create_failed("");
    login.role_select.on_enter_failed("");
    login.role_select.on_delete_failed("");
    login.role_select.set_roles(Vec::new());
    login.pending_enter_info = None;
    login.screen.on_auth_failed("");
    for hash in [
        CREATE_ROLE_HASH,
        LEGACY_CREATE_ROLE_HASH,
        ROLE_SELECT_HASH,
        LEGACY_ROLE_SELECT_HASH,
    ] {
        if let Some(id) = shell
            .screens()
            .iter()
            .find(|s| s.hash == hash)
            .map(|s| s.id)
        {
            let _ = shell.close(id);
        }
    }
    let closed = close_connect_info(shell, login);
    let opened = restore_connect_return_target(shell, login, ConnectReturnTarget::Login, now_ms);
    (closed, opened)
}

fn handle_connect_info_confirm(
    shell: &mut DawnUiShell,
    login: &mut LoginState,
    now_ms: u32,
) -> (Option<u32>, Option<u32>) {
    let target = match login.connect_info.stage() {
        ConnectInfoStage::Error { return_to, .. } => return_to.clone(),
        _ => ConnectReturnTarget::Login,
    };
    if let ConnectReturnTarget::ConfirmDeleteRole { role_name } = target {
        let opened = open_connect_info_confirm_delete(shell, login, role_name, now_ms);
        return (None, opened);
    }
    let closed = close_connect_info(shell, login);
    let opened = restore_connect_return_target(shell, login, target, now_ms);
    (closed, opened)
}

fn handle_connect_info_del_role(
    shell: &mut DawnUiShell,
    login: &mut LoginState,
    audio: Option<&mut WorldAudioDirector>,
    now_ms: u32,
) -> (Option<u32>, Option<u32>) {
    let ConnectInfoStage::ConfirmDeleteRole { role_name } = login.connect_info.stage().clone()
    else {
        return (None, None);
    };
    let mut password = shell
        .screens_mut()
        .iter_mut()
        .find(|s| s.hash == LEGACY_CONNECT_INFO_HASH)
        .and_then(|screen| {
            let id = screen.tree.find("Password")?;
            let value = screen.edit_value(id);
            screen.clear_edit(id);
            let _ = screen.blur_edit();
            Some(value)
        })
        .unwrap_or_default();

    if password.is_empty() {
        let msg = login.connect_info.strings().get(15).to_string();
        let opened = open_connect_info_error(
            shell,
            login,
            msg,
            ConnectReturnTarget::ConfirmDeleteRole { role_name },
        );
        return (None, opened);
    }

    let account = login.authenticated_account.clone().unwrap_or_default();
    let send_res = login.bishop.delete_role(&account, &password, &role_name);
    password.clear();

    match send_res {
        Ok(_) => {
            login.role_select.begin_delete(&role_name);
            let opened = open_connect_info_progress(
                shell,
                login,
                ConnectInfoStage::DeletingRole { role_name },
            );
            if let Some(screen) = shell
                .screens_mut()
                .iter_mut()
                .find(|s| is_role_select_hash(s.hash))
            {
                login.role_select.sync_widgets(screen);
            }
            (None, opened)
        }
        Err(err) => {
            if login.bishop.has_live_link() {
                login.role_select.on_delete_failed(&err.to_string());
                let msg = login.connect_info.strings().get(20).to_string();
                let opened =
                    open_connect_info_error(shell, login, msg, ConnectReturnTarget::RoleSelect);
                (None, opened)
            } else {
                return_to_login_on_disconnect(shell, login, audio, &err.to_string(), now_ms);
                (Some(LEGACY_CONNECT_INFO_HASH), None)
            }
        }
    }
}

fn handle_connect_info_cancel_del_role(
    shell: &mut DawnUiShell,
    login: &mut LoginState,
    now_ms: u32,
) -> (Option<u32>, Option<u32>) {
    let closed = close_connect_info(shell, login);
    let opened =
        restore_connect_return_target(shell, login, ConnectReturnTarget::RoleSelect, now_ms);
    (closed, opened)
}

fn handle_realm_confirm(
    shell: &mut DawnUiShell,
    login: &mut LoginState,
    now_ms: u32,
) -> (Option<u32>, Option<u32>) {
    let closed = shell
        .screens()
        .iter()
        .find(|s| is_realm_select_hash(s.hash))
        .map(|s| s.id)
        .and_then(|id| shell.close(id));
    let opened = if !shell.screens().iter().any(|s| is_login_hash(s.hash))
        && shell.loader().by_hash(LEGACY_LOGIN_HASH).is_some()
        && shell.open_full(LEGACY_LOGIN_HASH, false, false)
    {
        Some(LEGACY_LOGIN_HASH)
    } else {
        None
    };
    if let Some(screen) = shell
        .screens_mut()
        .iter_mut()
        .find(|s| is_login_hash(s.hash))
    {
        bind_legacy_screen_widgets(screen);
        login.screen.sync_widgets(screen);
        login.screen.prefill_and_focus(screen, now_ms);
    }
    sync_login_background(shell, Some(&mut login.active_login_bg));
    sync_role_preview_target(shell, login);
    (closed, opened)
}

fn handle_login_submit(shell: &mut DawnUiShell, login: &mut LoginState) -> Option<u32> {
    let attempt = shell
        .screens_mut()
        .iter_mut()
        .find(|s| is_login_hash(s.hash))
        .map(|screen| {
            let attempt = login.screen.try_submit_attempt(screen);
            login.screen.sync_widgets(screen);
            attempt
        })
        .unwrap_or(SubmitAttempt::Ignored);
    match attempt {
        SubmitAttempt::Ready(realm, account, password) => {
            tracing::info!(realm = %realm.name, addr = %realm.addr, "login submitted");
            login.authenticated_account = Some(account.clone());
            login.bishop.submit_login(realm.addr, account, password);
            open_connect_info_progress(shell, login, ConnectInfoStage::ConnectingAccount)
        }
        SubmitAttempt::EmptyCredentials => {
            let msg = login.connect_info.strings().get(15).to_string();
            open_connect_info_error(shell, login, msg, ConnectReturnTarget::Login)
        }
        SubmitAttempt::Ignored => None,
    }
}

fn return_to_login_on_disconnect(
    shell: &mut DawnUiShell,
    login: &mut LoginState,
    audio: Option<&mut WorldAudioDirector>,
    message: &str,
    now_ms: u32,
) {
    let _ = close_connect_info(shell, login);
    login.authenticated_account = None;
    login.role_select.on_enter_failed("");
    login.role_select.on_create_failed("");
    login.role_select.on_delete_failed("");
    login.role_select.set_roles(Vec::new());
    login.pending_enter_info = None;
    login
        .screen
        .on_auth_failed(&format!("DISCONNECTED: {message}"));
    for hash in [
        CREATE_ROLE_HASH,
        LEGACY_CREATE_ROLE_HASH,
        ROLE_SELECT_HASH,
        LEGACY_ROLE_SELECT_HASH,
        LEGACY_REALM_SELECT_HASH,
    ] {
        if let Some(id) = shell
            .screens()
            .iter()
            .find(|s| s.hash == hash)
            .map(|s| s.id)
        {
            let _ = shell.close(id);
        }
    }
    let login_hash = if shell.loader().by_hash(LEGACY_LOGIN_HASH).is_some() {
        LEGACY_LOGIN_HASH
    } else {
        LOGIN_SCREEN_HASH
    };
    if !shell.screens().iter().any(|s| is_login_hash(s.hash)) {
        let _ = shell.open_full(login_hash, false, false);
    }
    if let Some(screen) = shell
        .screens_mut()
        .iter_mut()
        .find(|s| is_login_hash(s.hash))
    {
        bind_legacy_screen_widgets(screen);
        login.screen.sync_widgets(screen);
        login.screen.prefill_and_focus(screen, now_ms);
    }
    sync_login_background(shell, Some(&mut login.active_login_bg));
    sync_role_preview_target(shell, login);
    if let Some(audio) = audio {
        audio.enter_title_screen();
    }
}

fn return_to_realm_select_on_role_cancel(
    shell: &mut DawnUiShell,
    login: &mut LoginState,
    audio: Option<&mut WorldAudioDirector>,
) -> (Option<u32>, Option<u32>) {
    let _ = close_connect_info(shell, login);
    login.authenticated_account = None;
    login.role_select.on_enter_failed("");
    login.role_select.on_create_failed("");
    login.role_select.on_delete_failed("");
    login.role_select.set_roles(Vec::new());
    login.pending_enter_info = None;
    login.screen.on_auth_failed("");
    let mut closed = None;
    for hash in [
        CREATE_ROLE_HASH,
        LEGACY_CREATE_ROLE_HASH,
        ROLE_SELECT_HASH,
        LEGACY_ROLE_SELECT_HASH,
        LOGIN_SCREEN_HASH,
        LEGACY_LOGIN_HASH,
    ] {
        if let Some(id) = shell
            .screens()
            .iter()
            .find(|s| s.hash == hash)
            .map(|s| s.id)
        {
            if let Some(closed_hash) = shell.close(id) {
                if closed_hash == LEGACY_ROLE_SELECT_HASH || closed.is_none() {
                    closed = Some(closed_hash);
                }
            }
        }
    }
    let opened = if !shell
        .screens()
        .iter()
        .any(|s| s.hash == LEGACY_REALM_SELECT_HASH)
        && shell.open_full(LEGACY_REALM_SELECT_HASH, false, false)
    {
        Some(LEGACY_REALM_SELECT_HASH)
    } else {
        None
    };
    if let Some(screen) = shell
        .screens_mut()
        .iter_mut()
        .find(|s| s.hash == LEGACY_REALM_SELECT_HASH)
    {
        bind_legacy_screen_widgets(screen);
        login.screen.sync_realm_select_widgets(screen);
    }
    sync_login_background(shell, Some(&mut login.active_login_bg));
    sync_role_preview_target(shell, login);
    if let Some(audio) = audio {
        audio.enter_title_screen();
    }
    (closed, opened)
}

pub const LEGACY_DYNAMIC_PASSWORD_HASH: u32 = 0xedfa_442b;
const SCRIPT_DYN_PW_CONFIRM: &str = "host:dyn_pw_confirm";
const SCRIPT_DYN_PW_RESEND: &str = "host:dyn_pw_resend";
const SCRIPT_DYN_PW_CANCEL: &str = "host:dyn_pw_cancel";

fn bind_and_sync_dynamic_password_screen<'a>(
    shell: &'a mut DawnUiShell,
    challenge: &BishopDynamicPasswordChallenge,
) -> Option<&'a mut OpenScreen> {
    let layout = shell.loader().by_hash(LEGACY_DYNAMIC_PASSWORD_HASH);
    let tries = challenge.try_times_left.to_string();
    let labels = [
        ("Series", "%s", challenge.series.as_str()),
        ("TryTimes", "%d", tries.as_str()),
    ]
    .map(|(name, placeholder, value)| {
        let template = layout
            .and_then(|doc| doc.section(name))
            .and_then(|section| section.get_text("$Text"))
            .map(|text| text.into_owned());
        (name, placeholder, value, template)
    });
    let screen = shell
        .screens_mut()
        .iter_mut()
        .find(|s| s.hash == LEGACY_DYNAMIC_PASSWORD_HASH)?;
    for (name, script) in [
        ("Confirm", SCRIPT_DYN_PW_CONFIRM),
        ("ReSend", SCRIPT_DYN_PW_RESEND),
        ("Cancel", SCRIPT_DYN_PW_CANCEL),
    ] {
        bind_legacy_widget(screen, name, WndClass::WndButton, Some(script));
    }
    bind_legacy_widget(screen, "Input", WndClass::WndEdit, None);
    if let Some(id) = screen.tree.find("Input") {
        screen.clear_edit(id);
        if let Some(widget) = screen.tree.widget_mut(id) {
            widget.props.insert("$Text", RawValue::text(""));
        }
    }
    for (name, placeholder, value, template) in labels {
        if let Some(widget) = screen
            .tree
            .find(name)
            .and_then(|id| screen.tree.widget_mut(id))
        {
            let text = template
                .or_else(|| widget.props.get_text("$Text").map(|t| t.into_owned()))
                .filter(|t| t.contains(placeholder))
                .map_or_else(|| value.to_owned(), |t| t.replace(placeholder, value));
            widget.props.insert("$Text", RawValue::text(text));
        }
    }
    if let Some(widget) = screen
        .tree
        .find("LastError")
        .and_then(|id| screen.tree.widget_mut(id))
    {
        widget.flags.set(
            jx2_ui::tree::WidgetFlags::HIDDEN,
            !challenge.show_last_error,
        );
    }
    Some(screen)
}

const LEGACY_LOGIN_SHELL_HASHES: [u32; 8] = [
    LEGACY_LOGIN_BG_HASH,
    LEGACY_LOGIN_HASH,
    LEGACY_REALM_SELECT_HASH,
    LEGACY_ROLE_SELECT_HASH,
    LEGACY_CREATE_ROLE_HASH,
    LEGACY_CONNECT_INFO_HASH,
    LEGACY_SYSTEM_MENU_HASH,
    LEGACY_OPTIONS_HASH,
];

fn build_login_shell(
    viewport: (i32, i32),
    pak_source: Option<&Rc<RefCell<PakSpriteSource>>>,
    login_screen: &LoginScreen,
    allow_synthetic_fallback: bool,
) -> Result<DawnUiShell, UiError> {
    let viewport = (viewport.0.max(1), viewport.1.max(1));
    if let Some(source) = pak_source {
        match LayoutLoader::from_archive_hashes(
            &LEGACY_LOGIN_SHELL_HASHES,
            source.borrow().archives(),
        ) {
            Ok(mut loader) => {
                if let Some(doc) =
                    load_optional_layout(source.borrow().archives(), LEGACY_DYNAMIC_PASSWORD_HASH)
                {
                    loader.upsert(doc);
                }
                if let Some(doc) = loader.by_hash(LEGACY_CONNECT_INFO_HASH).cloned() {
                    loader.upsert(prepare_legacy_connect_info_layout(&doc));
                }
                if let Some(doc) =
                    load_optional_layout(source.borrow().archives(), LEGACY_LOGO_HASH)
                {
                    loader.upsert(prepare_legacy_logo_layout(&doc, viewport));
                }
                if let Some(doc) =
                    load_optional_layout(source.borrow().archives(), LEGACY_LOADING_HASH)
                {
                    loader.upsert(doc);
                }
                let mut shell =
                    DawnUiShell::new(loader, viewport, Box::new(MemoryClipboard::default()));
                shell.set_sprite_dimensions(Box::new(source.clone()));
                let _ = shell.open_full(LEGACY_LOGIN_BG_HASH, false, false);
                let _ = shell.open_full(LEGACY_REALM_SELECT_HASH, false, false);
                for screen in shell.screens_mut() {
                    bind_legacy_screen_widgets(screen);
                    if screen.hash == LEGACY_REALM_SELECT_HASH {
                        login_screen.sync_realm_select_widgets(screen);
                    }
                }
                sync_login_background(&mut shell, None);
                return Ok(shell);
            }
            Err(err) if !allow_synthetic_fallback => return Err(err),
            Err(_) => {}
        }
    }

    let mut shell = DawnUiShell::new(
        LayoutLoader::from_docs(vec![
            system_menu_layout(),
            options_layout(),
            login_layout(),
            role_select_layout(),
            create_role_layout(),
        ]),
        viewport,
        Box::new(MemoryClipboard::default()),
    );
    let _ = shell.open_full(LOGIN_SCREEN_HASH, false, false);
    if let Some(screen) = shell
        .screens_mut()
        .iter_mut()
        .find(|s| s.hash == LOGIN_SCREEN_HASH)
    {
        login_screen.sync_widgets(screen);
        login_screen.prefill_and_focus(screen, 0);
    }
    sync_login_background(&mut shell, None);
    Ok(shell)
}

#[derive(Clone)]
pub struct WorldBootstrap {
    pub vfs: Arc<Vfs>,
    pub tables: Option<ItemAttributeTables>,
}

/// Read-only snapshot of live world state borrowed by `WorldGpuRenderer`.
pub struct WorldRenderInputs<'a> {
    pub map_generation: u64,
    pub camera: &'a IsometricCamera,
    pub region_grid: Option<&'a ActiveRegionGrid>,
    pub render_frame: Option<&'a RenderFrame>,
    pub vfs: Option<&'a Arc<VirtualFileSystem>>,
    pub sim: &'a WorldSimulation,
    pub local_pos_mps: Option<(f32, f32)>,
    pub local_attacking: bool,
}

pub struct ScreenHost {
    shell: DawnUiShell,
    input: InputPipeline,
    last_cursor: PointI,
    world: Option<WorldItems>,
    world_bootstrap: Option<WorldBootstrap>,
    world_vfs_override: Option<Arc<Vfs>>,
    // Drop transport before login so TCP tasks abort before BishopSession's Runtime shuts down.
    game_transport: GameServerTransport,
    protocol_dispatcher: ProtocolDispatcher,
    login: Option<LoginState>,
    options: OptionsScreen,
    settings: Option<Box<dyn SettingsSink>>,
    audio: Option<WorldAudioDirector>,
    last_audio_tick_ms: Option<u32>,
    pak_source: Option<Rc<RefCell<PakSpriteSource>>>,
    shichen_names: Option<[String; 12]>,
    legacy_f5_assets: Option<LegacyF5Assets>,
    shortcut_ini_path: Option<PathBuf>,
    role_ui_config_path: Option<PathBuf>,
    shared_npc_res: std::sync::OnceLock<Arc<NpcResRegistry>>,
    exit_requested: bool,
    loading: KUiLoadingState,
    world_entry_loading: bool,
}

impl ScreenHost {
    pub fn open_anti_plug(&mut self, param0: u16, param2: u16) {
        let Some(world) = self.world.as_mut() else {
            return;
        };
        world.anti_plug = Some(AntiPlugState {
            param0,
            param2,
            selected_index: None,
        });
        if self.shell.loader().by_hash(LEGACY_ANTI_PLUG_HASH).is_none() {
            return;
        }
        if !self
            .shell
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_ANTI_PLUG_HASH)
        {
            let _ = self.shell.open_full(LEGACY_ANTI_PLUG_HASH, true, false);
        }
        if let Some(screen) = self
            .shell
            .screens_mut()
            .iter_mut()
            .find(|s| s.hash == LEGACY_ANTI_PLUG_HASH)
        {
            for (idx, script) in SCRIPT_ANTI_PLUG_SELECT.iter().enumerate() {
                let name = format!("Select{}", idx + 1);
                bind_legacy_widget(screen, &name, WndClass::WndButton, Some(script));
                if let Some(id) = screen.tree.find(&name) {
                    screen.set_button_checked(id, false);
                }
            }
            bind_legacy_widget(
                screen,
                "Qure",
                WndClass::WndButton,
                Some(SCRIPT_ANTI_PLUG_CONFIRM),
            );
        }
    }

    fn select_anti_plug_choice(&mut self, choice: u8) {
        if !(1..=8).contains(&choice) {
            return;
        }
        if let Some(world) = self.world.as_mut() {
            if let Some(state) = world.anti_plug.as_mut() {
                state.selected_index = Some(choice);
            }
        }
        if let Some(screen) = self
            .shell
            .screens_mut()
            .iter_mut()
            .find(|s| s.hash == LEGACY_ANTI_PLUG_HASH)
        {
            for idx in 1u8..=8 {
                if let Some(id) = screen.tree.find(&format!("Select{idx}")) {
                    screen.set_button_checked(id, idx == choice);
                }
            }
        }
    }

    pub fn confirm_anti_plug(&mut self) {
        let Some(state) = self.world.as_ref().and_then(|w| w.anti_plug) else {
            return;
        };
        let Some(answer_index) = state.selected_index.filter(|&i| (1..=8).contains(&i)) else {
            return;
        };
        let packet = ClientPacket::C2sGamePlugAnti {
            param0: state.param0,
            answer_index,
            param2: state.param2,
        };
        if let Ok(bytes) = self.protocol_dispatcher.encode_c2s(&packet) {
            let _ = self.game_transport.send_frame(bytes.to_vec());
        }
        if let Some(world) = self.world.as_mut() {
            world.anti_plug = None;
        }
        let _ = close_screen_by_hash(&mut self.shell, LEGACY_ANTI_PLUG_HASH);
    }

    pub fn new(viewport: (u32, u32), mut shell: DawnUiShell) -> Self {
        let (w, h) = (viewport.0.max(1), viewport.1.max(1));
        shell.resize((w as i32, h as i32));
        let input = InputPipeline::new(VirtualCanvas::new(w as f32, h as f32), w, h);
        Self {
            shell,
            input,
            last_cursor: PointI::new(0, 0),
            world: None,
            world_bootstrap: None,
            world_vfs_override: None,
            game_transport: GameServerTransport::new(),
            protocol_dispatcher: ProtocolDispatcher::new(),
            login: None,
            options: OptionsScreen::default(),
            settings: None,
            audio: None,
            last_audio_tick_ms: None,
            pak_source: None,
            shichen_names: None,
            legacy_f5_assets: None,
            shortcut_ini_path: None,
            role_ui_config_path: None,
            shared_npc_res: std::sync::OnceLock::new(),
            exit_requested: false,
            loading: KUiLoadingState::default(),
            world_entry_loading: false,
        }
    }

    /// Returns the `KUiLoading` map-transition overlay state.
    #[must_use]
    pub fn loading_state(&self) -> &KUiLoadingState {
        &self.loading
    }

    /// Returns `true` while the `KUiLoading` overlay is active.
    #[must_use]
    pub fn is_loading_screen_visible(&self) -> bool {
        self.loading.active
    }

    /// Opens PAK-backed `KUiLogo` (`0x1085_8ae1`) before `KUiSelServer`; returns `false` if absent (no video probe).
    pub fn open_logo_splash(&mut self) -> bool {
        if self.login.is_none() || self.shell.loader().by_hash(LEGACY_LOGO_HASH).is_none() {
            return false;
        }
        for hash in [LEGACY_REALM_SELECT_HASH, LEGACY_LOGIN_BG_HASH] {
            if let Some(id) = self
                .shell
                .screens()
                .iter()
                .find(|s| s.hash == hash)
                .map(|s| s.id)
            {
                let _ = self.shell.close(id);
            }
        }
        if !self.shell.open_full(LEGACY_LOGO_HASH, false, false) {
            return false;
        }
        if let Some(login) = self.login.as_mut() {
            login.logo_splash_active = true;
            login.logo_splash_start_ms = None;
        }
        true
    }

    /// Returns `true` while the `KUiLogo` boot splash is active.
    #[must_use]
    pub fn is_logo_splash_visible(&self) -> bool {
        self.login.as_ref().is_some_and(|l| l.logo_splash_active)
    }

    fn dismiss_logo_splash(&mut self) -> ShellResult {
        let Some(login) = self.login.as_mut() else {
            return ShellResult::default();
        };
        if !login.logo_splash_active {
            return ShellResult::default();
        }
        login.logo_splash_active = false;
        login.logo_splash_start_ms = None;
        let closed = self
            .shell
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_LOGO_HASH)
            .map(|s| s.id)
            .and_then(|id| self.shell.close(id));
        let _ = self.shell.open_full(LEGACY_LOGIN_BG_HASH, false, false);
        let _ = self.shell.open_full(LEGACY_REALM_SELECT_HASH, false, false);
        for screen in self.shell.screens_mut() {
            bind_legacy_screen_widgets(screen);
            if screen.hash == LEGACY_REALM_SELECT_HASH {
                login.screen.sync_realm_select_widgets(screen);
            }
        }
        sync_login_background(&mut self.shell, Some(&mut login.active_login_bg));
        ShellResult {
            consumed: true,
            redraw: true,
            closed,
            opened: Some(LEGACY_REALM_SELECT_HASH),
            ..ShellResult::default()
        }
    }

    fn open_loading_overlay(&mut self) {
        if !self
            .shell
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_LOADING_HASH)
            && self.shell.open_full(LEGACY_LOADING_HASH, false, false)
        {
            if let Some(screen) = self
                .shell
                .screens()
                .iter()
                .find(|s| s.hash == LEGACY_LOADING_HASH)
            {
                self.loading.load_tips_from_screen(screen);
            }
        }
        if let Some(screen) = self
            .shell
            .screens_mut()
            .iter_mut()
            .find(|s| s.hash == LEGACY_LOADING_HASH)
        {
            self.loading.sync_widgets(screen);
        }
    }

    fn close_loading_overlay(&mut self) {
        self.world_entry_loading = false;
        self.loading.complete();
        if let Some(id) = self
            .shell
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_LOADING_HASH)
            .map(|s| s.id)
        {
            let _ = self.shell.close(id);
        }
    }

    /// Returns the session-wide shared `NpcResRegistry`, loading it from `vfs` at most once.
    /// See docs/evidence/cosmetics-dds-spr-and-3d-ui-preview-contract.md §5.1.
    #[must_use]
    pub fn shared_npc_res(&self, vfs: &VirtualFileSystem) -> Arc<NpcResRegistry> {
        Arc::clone(
            self.shared_npc_res
                .get_or_init(|| Arc::new(NpcResRegistry::load_from_vfs(vfs).unwrap_or_default())),
        )
    }

    pub fn with_login(
        viewport: (u32, u32),
        realms: Vec<RealmEntry>,
        config_path: Option<PathBuf>,
    ) -> std::io::Result<Self> {
        Self::with_login_catalog(viewport, RealmCatalog::from_flat(realms), config_path)
    }

    pub fn with_login_catalog(
        viewport: (u32, u32),
        catalog: RealmCatalog,
        config_path: Option<PathBuf>,
    ) -> std::io::Result<Self> {
        let (w, h) = (viewport.0.max(1), viewport.1.max(1));
        let login_screen = LoginScreen::with_catalog(catalog, config_path);
        let shell = build_login_shell((w as i32, h as i32), None, &login_screen, true)
            .expect("synthetic login shell cannot fail");
        let bishop = BishopSession::new()?;
        let mut host = Self::new(viewport, shell);
        host.login = Some(LoginState {
            screen: login_screen,
            role_select: RoleSelectScreen::new(),
            role_preview: RolePreviewState::new(),
            bishop,
            authenticated_account: None,
            connect_info: ConnectInfoModal::default(),
            active_login_bg: "Login5".to_string(),
            pending_enter_info: None,
            logo_splash_active: false,
            logo_splash_start_ms: None,
        });
        Ok(host)
    }

    pub fn with_login_and_paks(
        viewport: (u32, u32),
        realms: Vec<RealmEntry>,
        config_path: Option<PathBuf>,
        source: Rc<RefCell<PakSpriteSource>>,
    ) -> Result<Self, UiError> {
        Self::with_login_catalog_and_paks(
            viewport,
            RealmCatalog::from_flat(realms),
            config_path,
            source,
        )
    }

    pub fn with_login_catalog_and_paks(
        viewport: (u32, u32),
        catalog: RealmCatalog,
        config_path: Option<PathBuf>,
        source: Rc<RefCell<PakSpriteSource>>,
    ) -> Result<Self, UiError> {
        let (w, h) = (viewport.0.max(1), viewport.1.max(1));
        let login_screen = LoginScreen::with_catalog(catalog, config_path);
        let shell = build_login_shell((w as i32, h as i32), Some(&source), &login_screen, false)?;
        let bishop = BishopSession::new()?;
        let info_strings = InfoStringTable::from_archives(source.borrow().archives());
        let mut host = Self::new(viewport, shell);
        host.pak_source = Some(source);
        host.login = Some(LoginState {
            screen: login_screen,
            role_select: RoleSelectScreen::new(),
            role_preview: RolePreviewState::new(),
            bishop,
            authenticated_account: None,
            connect_info: ConnectInfoModal::new(info_strings),
            active_login_bg: "Login5".to_string(),
            pending_enter_info: None,
            logo_splash_active: false,
            logo_splash_start_ms: None,
        });
        sync_login_background(
            &mut host.shell,
            host.login.as_mut().map(|l| &mut l.active_login_bg),
        );
        Ok(host)
    }

    pub fn login_catalog(&self) -> Option<&RealmCatalog> {
        self.login.as_ref().map(|login| login.screen.catalog())
    }

    pub fn with_archived_layout(
        viewport: (u32, u32),
        source: Rc<RefCell<PakSpriteSource>>,
        hash: u32,
    ) -> Result<Self, UiError> {
        let loader = LayoutLoader::from_archive_hashes(&[hash], source.borrow().archives())?;
        let mut shell = DawnUiShell::new(
            loader,
            (viewport.0.max(1) as i32, viewport.1.max(1) as i32),
            Box::new(MemoryClipboard::default()),
        );
        shell.set_sprite_dimensions(Box::new(source.clone()));
        shell.open_full(hash, false, false);
        let mut host = Self::new(viewport, shell);
        host.pak_source = Some(source);
        let options = &host.options;
        if let Some(screen) = host.shell.screens_mut().iter_mut().find(|s| s.hash == hash) {
            bind_legacy_screen_widgets(screen);
            if is_options_hash(hash) {
                options.sync_widgets(screen);
            }
        }
        Ok(host)
    }

    fn active_hash(&self, legacy: u32, fallback: u32) -> u32 {
        if self.shell.loader().by_hash(legacy).is_some() {
            legacy
        } else {
            fallback
        }
    }

    pub fn take_pending_enter_info(&mut self) -> Option<BishopEnterGameInfo> {
        self.login
            .as_mut()
            .and_then(|login| login.pending_enter_info.take())
    }

    pub fn set_world_bootstrap(&mut self, bootstrap: WorldBootstrap) {
        self.world_bootstrap = Some(bootstrap);
    }

    pub fn set_world_vfs(&mut self, vfs: Arc<Vfs>) {
        if let Some(world) = self.world.as_mut() {
            world.shortcuts.bind_vfs(Arc::clone(&vfs));
            world.map_runtime.clear();
            world.last_render_frame = None;
        }
        self.world_vfs_override = Some(vfs);
    }

    fn resolve_world_vfs<'a>(
        world_vfs_override: Option<&'a Arc<Vfs>>,
        world_bootstrap: Option<&'a WorldBootstrap>,
    ) -> Option<&'a Arc<Vfs>> {
        world_vfs_override.or_else(|| world_bootstrap.map(|b| &b.vfs))
    }

    fn active_world_vfs(&self) -> Option<&Arc<Vfs>> {
        Self::resolve_world_vfs(
            self.world_vfs_override.as_ref(),
            self.world_bootstrap.as_ref(),
        )
    }

    pub fn world_vfs(&self) -> Option<&Arc<Vfs>> {
        self.active_world_vfs()
    }

    pub fn set_settings_sink(&mut self, sink: Box<dyn SettingsSink>) {
        self.settings = Some(sink);
    }

    pub fn set_audio_engine(&mut self, audio: SharedAudioEngine, vfs: Option<&Arc<Vfs>>) {
        let mut director = WorldAudioDirector::new(audio, vfs);
        self.shell.set_sfx_sink(director.ui_sfx_sink());
        if self.world.is_none() {
            director.enter_title_screen();
        }
        self.audio = Some(director);
    }

    #[must_use]
    pub fn audio_director(&self) -> Option<&WorldAudioDirector> {
        self.audio.as_ref()
    }

    pub fn audio_director_mut(&mut self) -> Option<&mut WorldAudioDirector> {
        self.audio.as_mut()
    }

    pub fn exit_requested(&self) -> bool {
        self.exit_requested
    }

    pub fn take_pending_fullscreen(&mut self) -> Option<bool> {
        let pending = self.world.as_mut()?.parity.arena.take_pending_fullscreen();
        if let Some(fs) = pending {
            self.options.set_mode(if fs {
                WindowMode::Borderless
            } else {
                WindowMode::Windowed
            });
        }
        pending
    }

    pub fn take_pending_cursor_grab(&mut self) -> Option<bool> {
        self.world.as_mut()?.parity.arena.take_pending_cursor_grab()
    }

    pub fn take_screenshot_request(&mut self) -> bool {
        self.world
            .as_mut()
            .is_some_and(|world| world.parity.arena.take_screenshot_request())
    }

    pub fn disconnect_active_sessions(&mut self) {
        let active_path = self
            .role_ui_config_path
            .as_deref()
            .or(self.shortcut_ini_path.as_deref());
        if let (Some(path), Some(world)) = (active_path, self.world.as_ref()) {
            let changed = world.shortcuts_modified
                || world.initial_shortcut_bytes.as_deref().is_some_and(|init| {
                    world.shortcuts.export_script_auto_ini_bytes().as_slice() != init
                });
            if changed || path.exists() {
                if let Err(err) = self.save_shortcut_ini() {
                    tracing::warn!(
                        error = %err,
                        path = %path.display(),
                        "failed to save shortcut INI on disconnect"
                    );
                }
            }
        }
        self.game_transport.disconnect();
        if self.world_entry_loading || self.loading.active {
            self.close_loading_overlay();
        }
        if let Some(world) = self.world.as_mut() {
            let f3_screen = self
                .shell
                .screens_mut()
                .iter_mut()
                .find(|s| s.hash == LEGACY_F3_FRAME_HASH);
            reset_world_on_disconnect(world, f3_screen);
        }
        if let Some(login) = self.login.as_mut() {
            login.bishop.disconnect();
        }
    }

    fn on_game_transport_disconnected(&mut self, reason: &str) {
        tracing::warn!(%reason, "GameServer disconnected");
        if let Some(world) = self.world.as_mut() {
            let f3_screen = self
                .shell
                .screens_mut()
                .iter_mut()
                .find(|s| s.hash == LEGACY_F3_FRAME_HASH);
            reset_world_on_disconnect(world, f3_screen);
            world
                .session
                .push_system_message(format!("Disconnected: {reason}"));
        }
        if let Some(login) = self.login.as_mut() {
            let _ =
                open_connect_info_error(&mut self.shell, login, reason, ConnectReturnTarget::Login);
        }
    }

    pub fn can_open_ib_shop(&self) -> bool {
        self.world
            .as_ref()
            .is_some_and(|w| ib_shop::can_open_ib_shop(&self.shell, &w.session))
    }

    pub fn ib_shop_active_tab(&self) -> Option<IbShopTab> {
        self.world
            .as_ref()
            .filter(|w| w.parity.ib_shop.is_open())
            .map(|w| w.parity.ib_shop.active_tab())
    }

    pub fn ib_shop_preview_yaw_step(&self) -> Option<i32> {
        self.shell
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_IB_PREVIEW_HASH)
            .then(|| {
                self.world
                    .as_ref()
                    .map(|w| w.parity.ib_shop.preview_yaw_step())
            })
            .flatten()
    }

    pub fn ib_shop_switch_tab(&mut self, tab: IbShopTab) -> bool {
        let Some(world) = self.world.as_mut() else {
            return false;
        };
        if !world.parity.ib_shop.is_open() {
            return false;
        }
        let vfs = Self::resolve_world_vfs(
            self.world_vfs_override.as_ref(),
            self.world_bootstrap.as_ref(),
        );
        let mut ctx = ParityModuleCtx {
            shell: &mut self.shell,
            session: &mut world.session,
            pak_source: self.pak_source.as_ref(),
            vfs,
            audio: self.audio.as_ref(),
            last_cursor: self.last_cursor,
            now_ms: 0,
        };
        world.parity.ib_shop.switch_tab(tab, &mut ctx);
        true
    }

    pub fn ib_shop_add_to_cart(&mut self, sort: u8, page: u8, pos: u16, buy_count: u32) -> bool {
        let Some(world) = self.world.as_mut() else {
            return false;
        };
        world
            .parity
            .ib_shop
            .add_to_cart(&world.session, sort, page, pos, buy_count)
    }

    pub fn ib_shop_try_on_item(&mut self, item: Option<ItemKey>) -> bool {
        let Some(world) = self.world.as_mut() else {
            return false;
        };
        {
            let vfs = Self::resolve_world_vfs(
                self.world_vfs_override.as_ref(),
                self.world_bootstrap.as_ref(),
            );
            let mut ctx = ParityModuleCtx {
                shell: &mut self.shell,
                session: &mut world.session,
                pak_source: self.pak_source.as_ref(),
                vfs,
                audio: self.audio.as_ref(),
                last_cursor: self.last_cursor,
                now_ms: 0,
            };
            world.parity.ib_shop.set_preview_try_on(item, &mut ctx);
        }
        self.sync_ib_preview_and_generic_3d_views();
        true
    }

    #[must_use]
    pub fn ib_shop_preview_action_selected(&self) -> Option<bool> {
        self.world
            .as_ref()
            .map(|w| w.parity.ib_shop.preview_action_selected())
    }
    pub fn export_ib_last_pay_ini(&self) -> Option<String> {
        self.world
            .as_ref()
            .map(|w| w.parity.ib_shop.export_last_pay_ini())
    }

    pub fn load_ib_last_pay_ini(&mut self, ini: &str) -> bool {
        let Some(world) = self.world.as_mut() else {
            return false;
        };
        world.parity.ib_shop.load_last_pay_ini(ini);
        true
    }

    pub fn return_to_login_from_world(&mut self) {
        self.disconnect_active_sessions();
        self.world = None;
        self.legacy_f5_assets = None;
        self.options.discard();
        let viewport = self.shell.viewport();
        let pak_source = self.pak_source.as_ref();
        if let Some(login) = self.login.as_mut() {
            login.connect_info.hide();
            login.role_select.on_enter_failed("");
            login.role_select.on_create_failed("");
            login.role_select.set_roles(Vec::new());
            login.pending_enter_info = None;
            login.screen.on_auth_failed("");
            if let Ok(shell) = build_login_shell(viewport, pak_source, &login.screen, true) {
                self.shell = shell;
                if let Some(audio) = self.audio.as_ref() {
                    self.shell.set_sfx_sink(audio.ui_sfx_sink());
                }
            }
            sync_login_background(&mut self.shell, Some(&mut login.active_login_bg));
            sync_role_preview_target(&self.shell, login);
        }
        if let Some(audio) = self.audio.as_mut() {
            audio.stop_world_loops();
            audio.enter_title_screen();
        }
    }

    fn return_to_realm_select(&mut self) -> (Option<u32>, Option<u32>) {
        let Some(login) = self.login.as_mut() else {
            return (None, None);
        };
        if self
            .shell
            .loader()
            .by_hash(LEGACY_REALM_SELECT_HASH)
            .is_none()
        {
            return (None, None);
        }
        let _ = close_connect_info(&mut self.shell, login);
        let closed = self
            .shell
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_LOGIN_HASH)
            .map(|s| s.id)
            .and_then(|id| self.shell.close(id));
        login.bishop.disconnect();
        login.screen.on_auth_failed("");
        let opened = if !self
            .shell
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_REALM_SELECT_HASH)
            && self.shell.open_full(LEGACY_REALM_SELECT_HASH, false, false)
        {
            Some(LEGACY_REALM_SELECT_HASH)
        } else {
            None
        };
        if let Some(screen) = self
            .shell
            .screens_mut()
            .iter_mut()
            .find(|s| s.hash == LEGACY_REALM_SELECT_HASH)
        {
            bind_legacy_screen_widgets(screen);
            login.screen.sync_realm_select_widgets(screen);
        }
        sync_login_background(&mut self.shell, Some(&mut login.active_login_bg));
        sync_role_preview_target(&self.shell, login);
        (closed, opened)
    }

    fn handle_pre_game_keyboard_shortcut(
        &mut self,
        event: &InputEvent,
        now_ms: u32,
    ) -> Option<ShellResult> {
        let InputEvent::KeyDown { code, is_repeat } = event else {
            return None;
        };
        self.login.as_ref()?;
        if let Some(connect_screen) = self
            .shell
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_CONNECT_INFO_HASH)
        {
            let confirm_visible = is_screen_widget_visible(connect_screen, "ConfirmBtn");
            let cancel_visible = is_screen_widget_visible(connect_screen, "CancelBtn");
            let del_role_visible = is_screen_widget_visible(connect_screen, "DelRole");
            let cancel_del_role_visible = is_screen_widget_visible(connect_screen, "CancelDelRole");
            match code {
                KeyCode::Enter | KeyCode::NumpadEnter => {
                    if *is_repeat {
                        return Some(ShellResult {
                            consumed: true,
                            ..ShellResult::default()
                        });
                    }
                    if del_role_visible && self.shell.has_active_ime_preedit() {
                        return None;
                    }
                    let mut result = ShellResult {
                        consumed: true,
                        ..ShellResult::default()
                    };
                    if del_role_visible {
                        let login = self.login.as_mut().unwrap();
                        let (closed, opened) = handle_connect_info_del_role(
                            &mut self.shell,
                            login,
                            self.audio.as_mut(),
                            now_ms,
                        );
                        result.closed = closed;
                        result.opened = opened;
                        result.redraw = true;
                    } else if confirm_visible {
                        let login = self.login.as_mut().unwrap();
                        let (closed, opened) =
                            handle_connect_info_confirm(&mut self.shell, login, now_ms);
                        result.closed = closed;
                        result.opened = opened;
                        result.redraw = true;
                    }
                    return Some(result);
                }
                KeyCode::Escape => {
                    if *is_repeat {
                        return Some(ShellResult {
                            consumed: true,
                            ..ShellResult::default()
                        });
                    }
                    let mut result = ShellResult {
                        consumed: true,
                        ..ShellResult::default()
                    };
                    if cancel_del_role_visible {
                        let login = self.login.as_mut().unwrap();
                        let (closed, opened) =
                            handle_connect_info_cancel_del_role(&mut self.shell, login, now_ms);
                        result.closed = closed;
                        result.opened = opened;
                        result.redraw = true;
                    } else if cancel_visible {
                        let login = self.login.as_mut().unwrap();
                        let (closed, opened) =
                            handle_connect_info_cancel(&mut self.shell, login, now_ms);
                        result.closed = closed;
                        result.opened = opened;
                        result.redraw = true;
                    } else if confirm_visible {
                        let login = self.login.as_mut().unwrap();
                        let (closed, opened) =
                            handle_connect_info_confirm(&mut self.shell, login, now_ms);
                        result.closed = closed;
                        result.opened = opened;
                        result.redraw = true;
                    }
                    return Some(result);
                }
                KeyCode::Tab | KeyCode::ArrowUp | KeyCode::ArrowDown => {
                    return Some(ShellResult {
                        consumed: true,
                        ..ShellResult::default()
                    });
                }
                _ => return None,
            }
        }

        let top_hash = self
            .shell
            .screens()
            .iter()
            .rev()
            .find(|s| {
                self.shell.accepts_input(s.id)
                    && s.tree
                        .widget(s.root)
                        .is_some_and(|root| !root.flags.contains(WidgetFlags::HIDDEN))
            })
            .map(|s| s.hash)?;

        if is_login_hash(top_hash) {
            match code {
                KeyCode::Tab => {
                    if *is_repeat {
                        return Some(ShellResult {
                            consumed: true,
                            ..ShellResult::default()
                        });
                    }
                    if let Some(screen) = self
                        .shell
                        .screens_mut()
                        .iter_mut()
                        .find(|s| s.hash == top_hash)
                    {
                        let account_id = screen
                            .tree
                            .find("AccountEdit")
                            .or_else(|| screen.tree.find("Account"));
                        let password_id = screen
                            .tree
                            .find("PasswordEdit")
                            .or_else(|| screen.tree.find("Password"));
                        let focused = screen.edits().focused();
                        let target = if focused.is_some() && focused == account_id {
                            password_id.or(account_id)
                        } else {
                            account_id.or(password_id)
                        };
                        if let Some(id) = target {
                            let _ = screen.blur_edit();
                            let _ = screen.focus_edit(id, now_ms);
                        }
                    }
                    return Some(ShellResult {
                        consumed: true,
                        redraw: true,
                        ..ShellResult::default()
                    });
                }
                KeyCode::Enter | KeyCode::NumpadEnter if !self.shell.has_active_ime_preedit() => {
                    if *is_repeat {
                        return Some(ShellResult {
                            consumed: true,
                            ..ShellResult::default()
                        });
                    }
                    let advance_to_password = self
                        .shell
                        .screens()
                        .iter()
                        .find(|s| s.hash == top_hash)
                        .and_then(|screen| {
                            let account_id = screen
                                .tree
                                .find("AccountEdit")
                                .or_else(|| screen.tree.find("Account"))?;
                            let password_id = screen
                                .tree
                                .find("PasswordEdit")
                                .or_else(|| screen.tree.find("Password"))?;
                            (screen.edits().focused() == Some(account_id)).then_some(password_id)
                        });
                    if let Some(password_id) = advance_to_password {
                        if let Some(screen) = self
                            .shell
                            .screens_mut()
                            .iter_mut()
                            .find(|s| s.hash == top_hash)
                        {
                            let _ = screen.blur_edit();
                            let _ = screen.focus_edit(password_id, now_ms);
                        }
                        return Some(ShellResult {
                            consumed: true,
                            redraw: true,
                            ..ShellResult::default()
                        });
                    }
                    let login = self.login.as_mut().unwrap();
                    let opened = handle_login_submit(&mut self.shell, login);
                    return Some(ShellResult {
                        consumed: true,
                        redraw: true,
                        opened,
                        ..ShellResult::default()
                    });
                }
                KeyCode::Escape
                    if top_hash == LEGACY_LOGIN_HASH && !self.shell.has_active_ime_preedit() =>
                {
                    if *is_repeat {
                        return Some(ShellResult {
                            consumed: true,
                            ..ShellResult::default()
                        });
                    }
                    let (closed, opened) = self.return_to_realm_select();
                    return Some(ShellResult {
                        consumed: true,
                        redraw: true,
                        closed,
                        opened,
                        ..ShellResult::default()
                    });
                }
                _ => return None,
            }
        }

        if is_realm_select_hash(top_hash) {
            match code {
                KeyCode::ArrowUp | KeyCode::ArrowDown => {
                    if *is_repeat {
                        return Some(ShellResult {
                            consumed: true,
                            ..ShellResult::default()
                        });
                    }
                    let delta = if *code == KeyCode::ArrowUp { -1 } else { 1 };
                    let login = self.login.as_mut().unwrap();
                    login.screen.step_realm(delta);
                    if let Some(screen) = self
                        .shell
                        .screens_mut()
                        .iter_mut()
                        .find(|s| is_realm_select_hash(s.hash))
                    {
                        login.screen.sync_realm_select_widgets(screen);
                    }
                    return Some(ShellResult {
                        consumed: true,
                        redraw: true,
                        ..ShellResult::default()
                    });
                }
                KeyCode::Enter | KeyCode::NumpadEnter => {
                    if *is_repeat {
                        return Some(ShellResult {
                            consumed: true,
                            ..ShellResult::default()
                        });
                    }
                    let login = self.login.as_mut().unwrap();
                    let (closed, opened) = handle_realm_confirm(&mut self.shell, login, now_ms);
                    return Some(ShellResult {
                        consumed: true,
                        redraw: true,
                        closed,
                        opened,
                        ..ShellResult::default()
                    });
                }
                KeyCode::Escape => {
                    if *is_repeat {
                        return Some(ShellResult {
                            consumed: true,
                            ..ShellResult::default()
                        });
                    }
                    self.exit_requested = true;
                    return Some(ShellResult {
                        consumed: true,
                        redraw: true,
                        ..ShellResult::default()
                    });
                }
                _ => return None,
            }
        }

        None
    }

    fn build_skill_tree_popup_selector(
        &self,
        active: Option<skill_screen::SkillBarSelectorMode>,
    ) -> skill_screen::SkillBarSelectorState {
        let mut selector = self
            .legacy_f5_assets
            .as_ref()
            .and_then(|assets| assets.skill_tree_popup.as_ref())
            .or_else(|| {
                self.shell
                    .loader()
                    .by_hash(skill_screen::LEGACY_SKILL_TREE_POPUP_HASH)
            })
            .map(skill_screen::SkillBarSelectorState::from_layout)
            .unwrap_or_default();
        selector.active = active;
        selector
    }

    pub fn attach_world_items(
        &mut self,
        mut session: GameSession,
        vfs: &Vfs,
        tables: Option<ItemAttributeTables>,
    ) -> Result<(), ItemSessionSetupError> {
        session.configure_items(vfs, &default_profile_rooms(), &item_equipment_slots())?;
        let _ = session.attach_quest_catalog_from_vfs(vfs);
        let _ = session.attach_world_path_from_vfs(vfs);
        let map_links_by_id = vfs
            .read_file(r"\settings\map_links.ini")
            .ok()
            .map(|bytes| crate::world_map::parse_all_map_links_ini(&bytes))
            .unwrap_or_default();
        let search_catalog = jx2_nav::WorldSearchCatalog::from_vfs(vfs).unwrap_or_default();
        let role_resource =
            crate::role_preview::RoleResourceConfig::from_vfs(vfs).unwrap_or_default();
        let (w, h) = self.shell.viewport();
        let camera = IsometricCamera::new(w.max(1) as u32, h.max(1) as u32);
        let controller = ItemScreenController::new(ROOM_BAG);
        let router = CombatInputRouter::new(ShortcutProfile::new());
        let mut shortcuts = match self.active_world_vfs() {
            Some(arc_vfs) => init_world_shortcuts_with_vfs(arc_vfs),
            None => init_world_shortcuts(vfs),
        };
        let mut loaded_role_script_auto = false;
        if let Some(path) = self.role_ui_config_path.as_deref() {
            match RoleUiConfig::load(path) {
                Ok(role_cfg) if !role_cfg.script_auto_raw.is_empty() => {
                    match shortcuts.apply_script_auto_ini_bytes(&role_cfg.script_auto_raw) {
                        Ok(applied) => loaded_role_script_auto = applied,
                        Err(err) => {
                            tracing::warn!(
                                error = %err,
                                path = %path.display(),
                                "failed to apply UiConfig.ini [ScriptAuto]"
                            );
                        }
                    }
                }
                Ok(_) => {}
                Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
                Err(err) => {
                    tracing::warn!(
                        error = %err,
                        path = %path.display(),
                        "failed to read UiConfig.ini"
                    );
                }
            }
        }
        if !loaded_role_script_auto {
            if let Some(path) = self.shortcut_ini_path.as_deref() {
                match std::fs::read(path) {
                    Ok(raw_bytes) => {
                        if let Err(err) = shortcuts.apply_script_auto_ini_bytes(&raw_bytes) {
                            tracing::warn!(
                                error = %err,
                                path = %path.display(),
                                "failed to apply shortcut INI overrides"
                            );
                        }
                    }
                    Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
                    Err(err) => {
                        tracing::warn!(
                            error = %err,
                            path = %path.display(),
                            "failed to read shortcut INI"
                        );
                    }
                }
            }
        }
        let initial_shortcut_bytes = (self.role_ui_config_path.is_some()
            || self.shortcut_ini_path.is_some())
        .then(|| shortcuts.export_script_auto_ini_bytes());
        let protect_ui = item_protection::F4ProtectionUiState::for_session(
            &session,
            skill_screen::local_player_dw_id(&session),
        );
        let skill_ui = skill_screen::SkillUiState {
            selector: self.build_skill_tree_popup_selector(None),
            ..Default::default()
        };
        self.world = Some(WorldItems {
            sys_msg_centre: SysMsgCentreState::default(),
            anti_plug: None,
            session,
            controller,
            router,
            camera,
            tables,
            skill_ui,
            book_appendix_ui: skill_screen::BookAppendixUiState::default(),
            quest_ui: quest_log::QuestLogUiState::default(),
            chat_ui: chat::ChatUiState::default(),
            party_ui: party::PartyUiState::default(),
            guild_ui: guild::GuildUiState::default(),
            trade_ui: trade::TradeUiState::default(),
            stall_ui: stall::StallUiState::default(),
            storage_ui: storage::StorageUiState::default(),
            shop_ui: shop::ShopUiState::default(),
            equip_shop_ui: equip_shop_panel::EquipShopUiState::default(),
            offline_trade_ui: offline_trade_panel::OfflineTradeUiState::default(),
            protect_ui,
            lock_op_ext_ui: item_protection::ItemLockOpModalState::default(),
            last_common_input_prompt: None,
            last_tick_ms: None,
            last_ping_sent_ms: None,
            map_runtime: WorldMapRuntime::new(),
            last_render_frame: None,
            sim_clock_base: Instant::now(),
            sim_elapsed_ms: 0,
            world_map: crate::world_map::WorldMapOverlay::default(),
            map_links_by_id,
            search_catalog,
            world_map_search: crate::world_map::WorldMapSearchState::default(),
            minimap_ctrl: crate::minimap::MinimapControlState::default(),
            input_pos_modal: crate::world_map::InputPosModalState::default(),
            world_map_tooltips: jx2_ui::TooltipManager::default(),
            player_menu: None,
            shortcuts,
            shortcuts_modified: false,
            initial_shortcut_bytes,
            last_automation_outcome: None,
            left_world_move_held: false,
            last_hold_move_ms: 0,
            last_cast_rejection_notice: None,
            hovered_world_target: None,
            panel_item_tooltips: jx2_ui::TooltipManager::default(),
            interactive_bar_expanded: true,
            role_status_show_bar_text: true,
            compose_progress: None,
            f3_preview: RolePreviewState::new(),
            f3_pet_preview: RolePreviewState::new(),
            ib_preview: RolePreviewState::new(),
            dynamic_views: Vec::new(),
            role_resource,
            last_role_button_body_type: None,
            show_coat: true,
            switch_assist: false,
            combat_stance: false,
            last_friend_relation_epoch: 0,
            last_master_prentice_epoch: 0,
            cached_chat_view: RefCell::new(None),
            cached_radar_meta: RefCell::new(None),
            parity: ParityHostStates::default(),
        });
        self.drain_shortcut_runtime_outputs();
        Ok(())
    }

    pub fn attach_legacy_f5_assets(&mut self, archives: &[PakArchive]) {
        if let Some((_, assets)) = load_legacy_f5_assets(archives, None, None) {
            self.legacy_f5_assets = Some(assets);
        }
    }

    pub fn take_last_automation_outcome(&mut self) -> Option<AutomationOutcome> {
        self.world
            .as_mut()
            .and_then(|world| world.last_automation_outcome.take())
    }

    pub fn overhead_display_options(&self) -> Option<&OverheadDisplayOptions> {
        self.world
            .as_ref()
            .map(|world| &world.session.sim.overhead_options)
    }

    #[must_use]
    pub fn switch_assist_enabled(&self) -> bool {
        self.world.as_ref().is_some_and(|w| w.switch_assist)
    }

    #[must_use]
    pub fn combat_stance_enabled(&self) -> bool {
        self.world.as_ref().is_some_and(|w| w.combat_stance)
    }

    pub fn set_shortcut_ini_path(&mut self, path: PathBuf) {
        self.shortcut_ini_path = Some(path);
    }

    /// Sets the per-role `UserData/<role_dir>/UiConfig.ini` path for `[ScriptAuto]` persistence (public API for FEAT-03).
    pub fn set_role_ui_config_path(&mut self, path: PathBuf) {
        self.role_ui_config_path = Some(path);
    }

    pub fn set_ui_common_ini_path(&mut self, path: PathBuf) {
        self.options.set_ui_common_ini_path(path.clone());
        if let Some(login) = self.login.as_mut() {
            login.screen.set_ui_common_path(path);
        }
    }

    pub fn apply_shortcut_ini_bytes(&mut self, raw_bytes: &[u8]) -> Result<bool, ScriptError> {
        let Some(world) = self.world.as_mut() else {
            return Ok(false);
        };
        let applied = world.shortcuts.apply_script_auto_ini_bytes(raw_bytes)?;
        if applied {
            world.shortcuts_modified = true;
        }
        self.drain_shortcut_runtime_outputs();
        Ok(applied)
    }

    pub fn apply_shortcut_ini(&mut self, ini_text: &str) -> Result<bool, ScriptError> {
        self.apply_shortcut_ini_bytes(ini_text.as_bytes())
    }

    pub fn export_shortcut_ini(&self) -> Option<String> {
        self.world
            .as_ref()
            .map(|world| world.shortcuts.export_script_auto_ini())
    }

    pub fn export_shortcut_ini_bytes(&self) -> Option<Vec<u8>> {
        self.world
            .as_ref()
            .map(|world| world.shortcuts.export_script_auto_ini_bytes())
    }

    /// Persist `[ScriptAuto]` atomically (`.tmp` + rename), preserving non-`[ScriptAuto]` sections verbatim.
    pub fn save_shortcut_ini(&self) -> std::io::Result<bool> {
        let Some(script_auto_bytes) = self.export_shortcut_ini_bytes() else {
            return Ok(false);
        };
        if let Some(path) = self.role_ui_config_path.as_deref() {
            let role_cfg = match RoleUiConfig::load(path) {
                Ok(cfg) => cfg,
                Err(err) if err.kind() == std::io::ErrorKind::NotFound => RoleUiConfig::default(),
                Err(err) => return Err(err),
            };
            role_cfg
                .with_script_auto(script_auto_bytes)
                .save_atomic(path)?;
            return Ok(true);
        }
        let Some(path) = self.shortcut_ini_path.as_deref() else {
            return Ok(false);
        };
        let payload = match std::fs::read(path) {
            Ok(existing) => merge_script_auto_section(&existing, &script_auto_bytes),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => script_auto_bytes,
            Err(err) => return Err(err),
        };
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }
        let mut tmp_os = path.as_os_str().to_os_string();
        tmp_os.push(".tmp");
        let tmp_path = PathBuf::from(tmp_os);
        if let Err(err) = std::fs::write(&tmp_path, &payload) {
            let _ = std::fs::remove_file(&tmp_path);
            return Err(err);
        }
        if let Err(err) = std::fs::rename(&tmp_path, path) {
            let _ = std::fs::remove_file(&tmp_path);
            return Err(err);
        }
        Ok(true)
    }

    pub fn request_trade_with_target(&mut self, target_dw_id: u32) -> Result<(), TradeError> {
        let Some(world) = self.world.as_mut() else {
            return Err(TradeError::Disconnected);
        };
        if !self.game_transport.is_connected() {
            world.trade_ui.status_banner =
                Some(trade::format_trade_error(TradeError::Disconnected));
            return Err(TradeError::Disconnected);
        }
        match world.session.request_trade(target_dw_id) {
            Ok(_) => {
                world.trade_ui.status_banner = None;
                Ok(())
            }
            Err(err) => {
                world.trade_ui.status_banner = Some(trade::format_trade_error(err));
                Err(err)
            }
        }
    }

    pub fn open_stall_manage(&mut self) -> bool {
        if self.shell.has_modal() {
            return false;
        }
        let Some(world) = self.world.as_mut() else {
            return false;
        };
        let is_open = self
            .shell
            .screens()
            .iter()
            .any(|s| stall::is_stall_manage_hash(s.hash));
        let changed = if is_open {
            let _ = close_screen_by_hash(&mut self.shell, stall::LEGACY_STALL_MANAGE_PANEL_HASH);
            let _ = close_screen_by_hash(&mut self.shell, stall::STALL_MANAGE_PANEL_HASH);
            world.session.stall_close_manage();
            world.stall_ui.mark_price_target_item_id = None;
            world.stall_ui.mark_price_draft_copper = 0;
            world.stall_ui.price_modal_edits_synced = None;
            world.stall_ui.status_banner = None;
            true
        } else {
            world.session.stall_open_manage();
            let opened = open_preferred_world_screen(
                &mut self.shell,
                self.pak_source.as_ref(),
                self.audio.as_ref(),
                stall::LEGACY_STALL_MANAGE_PANEL_HASH,
                stall::STALL_MANAGE_PANEL_HASH,
                false,
            )
            .is_some();
            let view = world.session.seller_stall_view();
            world.stall_ui.banner_draft = view.banner.clone();
            world.stall_ui.status_banner = None;
            stall::sync_manage_banner_edit(&mut self.shell, &view, &mut world.stall_ui);
            let buyer_view = world.session.buyer_stall_view();
            stall::sync_legacy_stall_widgets(
                &mut self.shell,
                &view,
                &buyer_view,
                &mut world.stall_ui,
            );
            opened
        };
        self.sync_legacy_party_hud_visibility();
        changed
    }

    pub fn inspect_stalling_entity(&mut self, seller_dw_id: u32) -> Result<(), StallError> {
        let Some(world) = self.world.as_mut() else {
            return Err(StallError::Disconnected);
        };
        if !self.game_transport.is_connected() {
            world.stall_ui.status_banner =
                Some(stall::format_stall_error(StallError::Disconnected));
            return Err(StallError::Disconnected);
        }
        match world.session.stall_inspect(seller_dw_id) {
            Ok(_) => {
                world.stall_ui.status_banner = None;
                Ok(())
            }
            Err(err) => {
                world.stall_ui.status_banner = Some(stall::format_stall_error(err));
                Err(err)
            }
        }
    }

    pub fn toggle_guild_panel(&mut self) -> bool {
        let Some(world) = self.world.as_mut() else {
            return false;
        };
        if self.shell.has_modal() {
            return false;
        }
        let mut result = ShellResult::default();
        let toggled = toggle_guild_panel_inner(
            &mut self.shell,
            self.pak_source.as_ref(),
            world,
            &mut result,
        );
        if toggled {
            self.sync_legacy_party_hud_visibility();
        }
        toggled
    }

    /// Opens the Guild panel (if not already open) and triggers initial guild sync once per session/membership.
    pub fn open_guild_panel_and_sync(&mut self) -> bool {
        let connected = self.game_transport.is_connected();
        let Some(world) = self.world.as_mut() else {
            return false;
        };
        if self.shell.has_modal() {
            return false;
        }
        let already_open = self
            .shell
            .screens()
            .iter()
            .any(|s| guild::is_guild_panel_hash(s.hash));
        if !already_open {
            let mut result = ShellResult::default();
            if !toggle_guild_panel_inner(
                &mut self.shell,
                self.pak_source.as_ref(),
                world,
                &mut result,
            ) {
                return false;
            }
        }
        maybe_trigger_initial_guild_sync(world, connected);
        guild::sync_legacy_online_checkbox(&mut self.shell, world.guild_ui.online_only);
        self.sync_legacy_party_hud_visibility();
        true
    }

    pub fn open_tong_subscreen(&mut self, hash: u32) -> bool {
        open_tong_subscreen_inner(&mut self.shell, hash)
    }

    #[must_use]
    pub fn is_in_world(&self) -> bool {
        self.world.is_some()
    }

    #[must_use]
    pub fn world_session(&self) -> Option<&GameSession> {
        self.world.as_ref().map(|world| &world.session)
    }

    pub fn world_session_mut(&mut self) -> Option<&mut GameSession> {
        self.world.as_mut().map(|world| &mut world.session)
    }

    pub fn set_compose_progress(&mut self, cur: i32, max: i32, label: &str) {
        let next = (max > 0 && cur > 0 && cur <= max).then(|| (cur, max, label.to_owned()));
        if let Some(world) = self.world.as_mut() {
            world.compose_progress = next;
        }
        let view = self.world.as_ref().and_then(|w| {
            w.compose_progress
                .as_ref()
                .map(|(c, m, l)| (*c, *m, l.as_str()))
        });
        if let Some(screen) = self
            .shell
            .screens_mut()
            .iter_mut()
            .find(|s| s.hash == LEGACY_COMPOSE_PROGRESS_HASH)
        {
            world_huds::sync_compose_progress_hud(screen, view);
        }
    }

    /// Returns the revision-cached `Arc<ChatPanelView>` snapshot used by `draw_list`.
    #[must_use]
    pub fn cached_chat_view_arc(&self) -> Option<Arc<jx2_social::ChatPanelView>> {
        self.world.as_ref().map(WorldItems::chat_view_arc)
    }

    #[must_use]
    pub fn world_camera(&self) -> Option<&IsometricCamera> {
        self.world.as_ref().map(|world| &world.camera)
    }

    #[must_use]
    pub fn hovered_world_target(&self) -> Option<WorldHoverTarget> {
        self.world
            .as_ref()
            .and_then(|world| world.hovered_world_target)
    }

    #[must_use]
    pub fn world_map_runtime(&self) -> Option<&WorldMapRuntime> {
        self.world.as_ref().map(|world| &world.map_runtime)
    }

    #[must_use]
    pub fn world_search_catalog(&self) -> Option<&jx2_nav::WorldSearchCatalog> {
        self.world.as_ref().map(|world| &world.search_catalog)
    }

    #[must_use]
    pub fn map_links_section_count(&self) -> usize {
        self.world
            .as_ref()
            .map_or(0, |world| world.map_links_by_id.len())
    }

    #[must_use]
    pub fn last_render_frame(&self) -> Option<&RenderFrame> {
        self.world
            .as_ref()
            .and_then(|world| world.last_render_frame.as_ref())
    }

    /// Returns the latest `S2C 0x60` `SyncFrame` counter from the active world session.
    /// See `docs/evidence/vfx-trails-lighting-shadows-weather-environment-contract.md` §3.6.
    #[must_use]
    pub fn world_server_frame(&self) -> Option<u32> {
        self.world
            .as_ref()
            .and_then(|world| world.session.server_frame())
    }

    #[must_use]
    pub fn world_render_inputs(&self) -> Option<WorldRenderInputs<'_>> {
        let world = self.world.as_ref()?;
        let local_attacking = world
            .session
            .sim
            .world
            .local_player
            .and_then(|key| world.session.sim.world.get(key))
            .is_some_and(|entity| {
                matches!(
                    entity.doing,
                    NpcDoing::Attack
                        | NpcDoing::Cast
                        | NpcDoing::SpecialSkill
                        | NpcDoing::RunAttack
                        | NpcDoing::ManyAttack
                        | NpcDoing::JumpAttack
                        | NpcDoing::RunAttackMagic
                )
            });
        Some(WorldRenderInputs {
            map_generation: world.map_runtime.map_generation(),
            camera: &world.camera,
            region_grid: world.map_runtime.region_grid(),
            render_frame: world.last_render_frame.as_ref(),
            vfs: self.active_world_vfs(),
            sim: &world.session.sim,
            local_pos_mps: local_player_visual_mps(&world.session),
            local_attacking,
        })
    }

    pub fn handle_window_event(
        &mut self,
        event: &WindowEvent,
        now_ms: u32,
        metrics: &dyn TextMetrics,
    ) -> ShellResult {
        if let WindowEvent::Resized(size) = event {
            if size.width == 0 || size.height == 0 {
                return ShellResult::default();
            }
            self.input
                .set_canvas(VirtualCanvas::new(size.width as f32, size.height as f32));
            let _ = self.input.handle_window_event(event);
            self.input.drain_events().for_each(drop);
            self.shell.resize((size.width as i32, size.height as i32));
            if let Some(world) = self.world.as_mut() {
                world.camera.set_viewport(size.width, size.height);
            }
            return ShellResult {
                redraw: true,
                ..ShellResult::default()
            };
        }

        if let WindowEvent::KeyboardInput {
            event: key_event, ..
        } = event
        {
            return self.handle_keyboard_input(
                key_event.physical_key,
                key_event.state,
                key_event.repeat,
                key_event.text.as_deref(),
                now_ms,
                metrics,
            );
        }

        let maybe = self.input.handle_window_event(event);
        self.input.drain_events().for_each(drop);
        match maybe {
            Some(input_event) => self.handle_input(&input_event, now_ms, metrics),
            None => ShellResult::default(),
        }
    }

    pub fn handle_keyboard_input(
        &mut self,
        physical_key: PhysicalKey,
        state: ElementState,
        is_repeat: bool,
        text: Option<&str>,
        now_ms: u32,
        metrics: &dyn TextMetrics,
    ) -> ShellResult {
        let code = jx2_app::keycodes::from_winit_key(physical_key);
        let is_pressed = state == ElementState::Pressed;
        let input_event = self.input.process_key(code, is_pressed, is_repeat);
        self.input.drain_events().for_each(drop);
        let mut result = self.handle_input(&input_event, now_ms, metrics);

        let modifiers = self.input.state().modifiers();
        if is_pressed && !modifiers.control && !modifiers.alt && !modifiers.super_key {
            if let Some(text) = text {
                for ch in text.chars().filter(|ch| !ch.is_control()) {
                    let char_result =
                        self.handle_input(&InputEvent::CharReceived(ch), now_ms, metrics);
                    merge_shell_result(&mut result, char_result);
                }
            }
        }
        result
    }

    pub fn handle_input(
        &mut self,
        event: &InputEvent,
        now_ms: u32,
        metrics: &dyn TextMetrics,
    ) -> ShellResult {
        let result = self.handle_input_inner(event, now_ms, metrics, None);
        npc_dialog_panel::ensure_msg_sel_topmost(&mut self.shell);
        self.sync_legacy_party_hud_visibility();
        self.sync_f3_preview_state();
        self.sync_ib_preview_and_generic_3d_views();
        if result.opened.is_some() {
            if let Some(audio) = self.audio.as_ref() {
                audio.play_ui_sfx(1);
            }
        }
        result
    }

    pub fn handle_input_with_equip_requirements(
        &mut self,
        event: &InputEvent,
        now_ms: u32,
        metrics: &dyn TextMetrics,
        equip_requirements: EquipRequirements,
    ) -> ShellResult {
        let result = self.handle_input_inner(event, now_ms, metrics, Some(equip_requirements));
        npc_dialog_panel::ensure_msg_sel_topmost(&mut self.shell);
        self.sync_legacy_party_hud_visibility();
        self.sync_f3_preview_state();
        self.sync_ib_preview_and_generic_3d_views();
        if result.opened.is_some() {
            if let Some(audio) = self.audio.as_ref() {
                audio.play_ui_sfx(1);
            }
        }
        result
    }

    fn apply_compose_progress_update(&mut self, update: Option<Option<(i32, i32, String)>>) {
        if let Some(state) = update {
            match state {
                Some((cur, max, label)) => self.set_compose_progress(cur, max, &label),
                None => self.set_compose_progress(0, 0, ""),
            }
        }
    }

    pub fn push_sys_msg(
        &mut self,
        category: SysMsgCategory,
        dedup_key: u64,
        preview_text: impl Into<String>,
        now_ms: u32,
    ) -> bool {
        let Some(world) = self.world.as_mut() else {
            return false;
        };
        let pushed = world
            .sys_msg_centre
            .push(category, dedup_key, preview_text, now_ms);
        if !pushed {
            return false;
        }
        if let Some(s) = self
            .shell
            .screens_mut()
            .iter_mut()
            .find(|s| s.hash == LEGACY_SYS_MSG_CENTRE_HASH)
        {
            sync_sys_msg_centre_hud(s, &world.sys_msg_centre);
        }
        true
    }

    fn sync_sys_msg_centre(&mut self, now_ms: u32) {
        let (party_inv, trade_inv, mail_badge) = {
            let Some(world) = self.world.as_mut() else {
                return;
            };
            world.sys_msg_centre.expire(now_ms);
            let p = world
                .session
                .party_view()
                .pending_invites
                .first()
                .map(|i| (i.dw_id, i.name.clone()));
            let t = match world.session.trade_view().stage {
                TradeStage::InvitePrompt {
                    requester_dw_id,
                    requester_name,
                } => Some((requester_dw_id, requester_name)),
                _ => None,
            };
            let mail_view = world.session.mail_view();
            let mail_badge =
                (mail_view.new_mail_announced || mail_view.unread_count > 0).then(|| {
                    let preview = if mail_view.unread_count > 0 {
                        format!("New mail ({} unread)", mail_view.unread_count)
                    } else {
                        mail_view
                            .last_notice
                            .clone()
                            .unwrap_or_else(|| "New mail arrived".to_owned())
                    };
                    (mail_view.epoch.max(1), preview)
                });
            world.sys_msg_centre.retain_live_source(
                SysMsgCategory::PartyInvite,
                p.as_ref().map(|(id, _)| u64::from(*id)),
            );
            world.sys_msg_centre.retain_live_source(
                SysMsgCategory::TradeInvite,
                t.as_ref().map(|(id, _)| u64::from(*id)),
            );
            world.sys_msg_centre.retain_live_source(
                world_huds::SysMsgCategory::Other,
                mail_badge.as_ref().map(|(k, _)| *k),
            );
            (p, t, mail_badge)
        };
        if let Some((id, name)) = party_inv {
            self.push_sys_msg(
                SysMsgCategory::PartyInvite,
                u64::from(id),
                format!("Party invite: {name}"),
                now_ms,
            );
        }
        if let Some((id, name)) = trade_inv {
            self.push_sys_msg(
                SysMsgCategory::TradeInvite,
                u64::from(id),
                format!("Trade invite: {name}"),
                now_ms,
            );
        }
        if let Some((key, preview)) = mail_badge {
            self.push_sys_msg(world_huds::SysMsgCategory::Other, key, preview, now_ms);
        }
        // TODO(FEAT-15-30-03): wire FriendRequest (FriendListStore incoming queue) and LevelUp (TASK-15-28-01 banked level-up).
        if let (Some(w), Some(s)) = (
            self.world.as_ref(),
            self.shell
                .screens_mut()
                .iter_mut()
                .find(|s| s.hash == LEGACY_SYS_MSG_CENTRE_HASH),
        ) {
            sync_sys_msg_centre_hud(s, &w.sys_msg_centre);
        }
    }

    fn sync_f3_preview_state(&mut self) {
        let Some(world) = self.world.as_mut() else {
            return;
        };
        let screen = self
            .shell
            .screens_mut()
            .iter_mut()
            .find(|s| s.hash == LEGACY_F3_FRAME_HASH);
        sync_f3_secondary_tab_gating(world, screen);
        let show_coat = world.show_coat;
        let active_tab = world.controller.active_f3_tab();
        let active_pet_display: Option<String> = if active_tab == 2 {
            world
                .session
                .pet_summary()
                .active_pet()
                .and_then(|p| {
                    world
                        .session
                        .sim
                        .world
                        .templates
                        .effective_res_type(p.template_id)
                })
                .map(str::to_string)
        } else {
            None
        };

        let mut f3_visible_tab0 = false;
        if let Some(screen) = self
            .shell
            .screens_mut()
            .iter_mut()
            .find(|s| s.hash == LEGACY_F3_FRAME_HASH && !is_screen_root_hidden(s))
        {
            if active_tab == 0 {
                if let Some(id) = screen.tree.find("CheckButton") {
                    screen.set_button_checked(id, show_coat);
                }
                if let Some((widget_id, _, _)) = f3_paperdoll_rect(&screen.tree) {
                    screen.set_model_view(
                        widget_id,
                        ModelViewState::new().with_texture(F3_PAPERDOLL_TEXTURE_ID),
                    );
                    f3_visible_tab0 = true;
                }
            }

            if active_tab == 2 {
                if let Some((pet_id, _, _)) = f3_pet_view_rect(&screen.tree) {
                    if let Some(npc_display_type) = active_pet_display {
                        let next_target = RolePreviewTarget::NpcTemplate { npc_display_type };
                        if world.f3_pet_preview.target.as_ref() != Some(&next_target) {
                            let was_inactive = world.f3_pet_preview.target.is_none();
                            world.f3_pet_preview.target = Some(next_target);
                            if was_inactive {
                                world.f3_pet_preview.yaw_rad = DEFAULT_PREVIEW_YAW_RAD;
                                world.f3_pet_preview.anim_time_s = 0.0;
                            }
                        }
                        screen.set_model_view(
                            pet_id,
                            ModelViewState::new().with_texture(F3_PET_VIEW_TEXTURE_ID),
                        );
                    } else {
                        world.f3_pet_preview.target = None;
                        screen.set_model_view(pet_id, ModelViewState::default());
                    }
                } else {
                    world.f3_pet_preview.target = None;
                    if let Some(pet_id) = screen.tree.find("TabPage_2_PetView") {
                        screen.set_model_view(pet_id, ModelViewState::default());
                    }
                }
            } else {
                world.f3_pet_preview.target = None;
                if let Some(pet_id) = screen.tree.find("TabPage_2_PetView") {
                    screen.set_model_view(pet_id, ModelViewState::default());
                }
            }

            if !f3_visible_tab0 {
                world.f3_preview.target = None;
                for name in ["RoleImg", "SelfImage"] {
                    if let Some(id) = screen.tree.find(name) {
                        screen.set_model_view(id, ModelViewState::default());
                    }
                }
            }
        } else {
            world.f3_preview.target = None;
            world.f3_pet_preview.target = None;
            if let Some(screen) = self
                .shell
                .screens_mut()
                .iter_mut()
                .find(|s| s.hash == LEGACY_F3_FRAME_HASH)
            {
                for name in ["RoleImg", "SelfImage", "TabPage_2_PetView"] {
                    if let Some(id) = screen.tree.find(name) {
                        screen.set_model_view(id, ModelViewState::default());
                    }
                }
            }
        }

        if !f3_visible_tab0 {
            return;
        }

        let cached_role = self
            .login
            .as_ref()
            .and_then(|login| login.role_select.selected_role());
        let next_target = build_local_role_preview_target(world, cached_role);
        let was_inactive = world.f3_preview.target.is_none();
        if world.f3_preview.target.as_ref() != Some(&next_target) {
            world.f3_preview.target = Some(next_target);
            if was_inactive {
                world.f3_preview.yaw_rad = DEFAULT_PREVIEW_YAW_RAD;
                world.f3_preview.anim_time_s = 0.0;
            }
        }
    }

    fn sync_ib_preview_and_generic_3d_views(&mut self) {
        let Some(world) = self.world.as_mut() else {
            return;
        };
        let cached_role = self
            .login
            .as_ref()
            .and_then(|login| login.role_select.selected_role());

        let ib_screen = self
            .shell
            .screens_mut()
            .iter_mut()
            .find(|s| s.hash == ib_shop::LEGACY_IB_PREVIEW_HASH && !is_screen_root_hidden(s));
        let mut bound_ib = false;
        if let Some(screen) = ib_screen {
            if let Some(preview_id) = screen.tree.find("PreviewView") {
                let rect = screen
                    .tree
                    .widget(preview_id)
                    .map(|w| w.absolute)
                    .unwrap_or_default();
                if screen.tree.is_visible(preview_id) && rect.width > 0 && rect.height > 0 {
                    let mut target = build_local_role_preview_target(world, cached_role);
                    if let (
                        RolePreviewTarget::RoleSelect {
                            head_res_id,
                            body_res_id,
                            leg_res_id,
                            coat_head_res_id,
                            coat_body_res_id,
                            coat_leg_res_id,
                            show_coat,
                            main_weapon_res_id,
                            mount_res_id,
                            ..
                        },
                        Some(ItemKey {
                            genre: 0,
                            detail,
                            particular,
                        }),
                    ) = (&mut target, world.parity.ib_shop.preview_try_on())
                    {
                        if particular > 0 {
                            match detail {
                                103 => *head_res_id = particular,
                                100 => *body_res_id = particular,
                                101 => *leg_res_id = particular,
                                108 => {
                                    *coat_head_res_id = particular;
                                    *show_coat = true;
                                }
                                109 => {
                                    *coat_body_res_id = particular;
                                    *show_coat = true;
                                }
                                110 => {
                                    *coat_leg_res_id = particular;
                                    *show_coat = true;
                                }
                                105 => *mount_res_id = Some(particular),
                                0..=14 => *main_weapon_res_id = Some(particular),
                                _ => {}
                            }
                        }
                    }
                    world.ib_preview.yaw_rad = (DEFAULT_PREVIEW_YAW_RAD
                        - (world.parity.ib_shop.preview_yaw_step() as f32)
                            * DEFAULT_PREVIEW_TURN_STEP_RAD)
                        .rem_euclid(std::f32::consts::TAU);
                    world.ib_preview.action_selected =
                        world.parity.ib_shop.preview_action_selected();
                    if world.ib_preview.target.as_ref() != Some(&target) {
                        world.ib_preview.anim_time_s = 0.0;
                        world.ib_preview.target = Some(target);
                    }
                    screen.set_model_view(
                        preview_id,
                        ModelViewState::new().with_texture(IB_PREVIEW_TEXTURE_ID),
                    );
                    bound_ib = true;
                }
            }
        }
        if !bound_ib {
            world.ib_preview.target = None;
        }

        let prior_anim: HashMap<(u32, WidgetId), f32> = world
            .dynamic_views
            .iter()
            .map(|e| ((e.screen_hash, e.widget_id), e.state.anim_time_s))
            .collect();
        let mut next_dynamic_views = Vec::new();
        let mut next_slot: u32 = 0;
        for screen in self
            .shell
            .screens_mut()
            .iter_mut()
            .filter(|s| !is_screen_root_hidden(s))
        {
            let candidates: Vec<(WidgetId, WndClass)> = screen
                .tree
                .arena()
                .iter()
                .filter(|w| {
                    matches!(
                        w.class,
                        WndClass::WndModel | WndClass::WndModelDice | WndClass::WndEffect
                    ) && screen.tree.is_visible(w.id)
                        && w.absolute.width > 0
                        && w.absolute.height > 0
                })
                .map(|w| (w.id, w.class.clone()))
                .collect();
            for (id, class) in candidates {
                let is_dice = matches!(class, WndClass::WndModelDice);
                let Some(rect) = screen.tree.widget(id).map(|w| w.absolute) else {
                    continue;
                };
                match class {
                    WndClass::WndModel | WndClass::WndModelDice => {
                        let Some(spec) = screen.tree.widget(id).and_then(model_view_spec) else {
                            continue;
                        };
                        if let Some(mesh_path) = spec.mesh_file {
                            let clip_name = if is_dice {
                                let roll_idx = screen
                                    .tree
                                    .model_view_state(id)
                                    .and_then(|s| s.roll_ani_index)
                                    .unwrap_or(0);
                                spec.roll_ani
                                    .get(roll_idx)
                                    .cloned()
                                    .or_else(|| spec.default_ani.clone())
                            } else {
                                spec.default_ani.clone()
                            };
                            let tex_id =
                                ExternalTextureId(DYNAMIC_VIEW_TEXTURE_ID_BASE + next_slot);
                            next_slot += 1;
                            let mv_state = screen
                                .tree
                                .model_view_state(id)
                                .cloned()
                                .unwrap_or_else(ModelViewState::new)
                                .with_texture(tex_id);
                            screen.set_model_view(id, mv_state);
                            let mut state = RolePreviewState::new();
                            state.anim_time_s =
                                prior_anim.get(&(screen.hash, id)).copied().unwrap_or(0.0);
                            state.target = Some(RolePreviewTarget::StaticModel {
                                mesh_path,
                                mtl_path: spec.mtl_file.unwrap_or_default(),
                                ani_path: spec.ani_file,
                                clip_name,
                            });
                            next_dynamic_views.push(DynamicPreviewEntry {
                                screen_hash: screen.hash,
                                widget_id: id,
                                texture_id: tex_id,
                                size: (rect.width as u32, rect.height as u32),
                                state,
                            });
                        }
                    }
                    WndClass::WndEffect => {
                        let Some(spec) = screen.tree.widget(id).and_then(effect_view_spec) else {
                            continue;
                        };
                        if let Some(ani_path) = spec.ani_path {
                            let ani_speed_milli =
                                (spec.ani_speed * 1000.0).round().clamp(1.0, 1_000_000.0) as u32;
                            let tex_id =
                                ExternalTextureId(DYNAMIC_VIEW_TEXTURE_ID_BASE + next_slot);
                            next_slot += 1;
                            screen.set_effect_view(id, EffectViewState::new().with_texture(tex_id));
                            let mut state = RolePreviewState::new();
                            state.anim_time_s =
                                prior_anim.get(&(screen.hash, id)).copied().unwrap_or(0.0);
                            state.target = Some(RolePreviewTarget::EffectPreview {
                                ani_path,
                                ani_speed_milli,
                            });
                            next_dynamic_views.push(DynamicPreviewEntry {
                                screen_hash: screen.hash,
                                widget_id: id,
                                texture_id: tex_id,
                                size: (rect.width as u32, rect.height as u32),
                                state,
                            });
                        }
                    }
                    _ => {}
                }
            }
        }
        world.dynamic_views = next_dynamic_views;
    }

    fn sync_legacy_party_hud_visibility(&mut self) {
        let Some(world) = self.world.as_ref() else {
            return;
        };
        let has_members = world
            .session
            .has_party_hud_members(skill_screen::local_player_dw_id(&world.session));
        let hide_party_hud = should_hide_party_hud(&self.shell, &world.parity, has_members);
        if let Some(hud) = self
            .shell
            .screens_mut()
            .iter_mut()
            .find(|s| s.hash == party::LEGACY_PARTY_HUD_HASH)
        {
            if let Some(root) = hud.tree.widget_mut(hud.root) {
                root.flags.set(WidgetFlags::HIDDEN, hide_party_hud);
            }
        }
    }

    fn handle_input_inner(
        &mut self,
        event: &InputEvent,
        now_ms: u32,
        metrics: &dyn TextMetrics,
        equip_requirements: Option<EquipRequirements>,
    ) -> ShellResult {
        if matches!(
            event,
            InputEvent::KeyDown {
                code: KeyCode::Escape,
                is_repeat: true
            }
        ) || (self.world.is_some()
            && matches!(
                event,
                InputEvent::KeyDown {
                    code: KeyCode::Enter | KeyCode::NumpadEnter,
                    is_repeat: true
                }
            ))
        {
            return ShellResult {
                consumed: true,
                ..ShellResult::default()
            };
        }

        let prev_cursor = self.last_cursor;
        if let InputEvent::MouseMove { logical, .. }
        | InputEvent::MouseDown { logical, .. }
        | InputEvent::MouseUp { logical, .. } = event
        {
            self.last_cursor = PointI::from(*logical);
        }

        if self.is_logo_splash_visible()
            && matches!(
                event,
                InputEvent::KeyDown {
                    is_repeat: false,
                    ..
                } | InputEvent::MouseDown { .. }
            )
        {
            return self.dismiss_logo_splash();
        }

        if self.options.is_resolution_dropdown_open()
            && matches!(
                event,
                InputEvent::MouseDown {
                    button: MouseButton::Left,
                    ..
                }
            )
        {
            let handled = self
                .shell
                .screens()
                .iter()
                .find(|s| is_options_hash(s.hash))
                .is_some_and(|screen| {
                    self.options
                        .handle_resolution_dropdown_click(screen, self.last_cursor)
                });
            if handled {
                self.sync_options_widgets();
                return ShellResult {
                    consumed: true,
                    redraw: true,
                    ..ShellResult::default()
                };
            }
        }

        if self.world.is_some()
            && self
                .shell
                .screens()
                .iter()
                .any(|s| s.hash == LEGACY_CONNECT_INFO_HASH)
            && matches!(
                event,
                InputEvent::KeyDown {
                    code: KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Escape,
                    is_repeat: false
                }
            )
        {
            self.return_to_login_from_world();
            return ShellResult {
                consumed: true,
                redraw: true,
                closed: Some(LEGACY_CONNECT_INFO_HASH),
                opened: self.shell.screens().last().map(|s| s.hash),
                ..ShellResult::default()
            };
        }

        let mut compose_progress_update = None;
        if let Some(world) = self.world.as_mut() {
            let in_guild = matches!(
                world.session.guild_view(),
                jx2_social::GuildPanelView::MemberSummary { .. }
            );
            if !in_guild {
                world.guild_ui.initial_sync_sent = false;
            }
            guild::sync_guild_edit_visibility(&mut self.shell, in_guild, world.guild_ui.active_tab);
            guild::sync_legacy_online_checkbox(&mut self.shell, world.guild_ui.online_only);
            let seller_view = world.session.seller_stall_view();
            stall::sync_manage_banner_edit(&mut self.shell, &seller_view, &mut world.stall_ui);
            item_protection::sync_f4_protection_modal(
                &mut self.shell,
                &mut world.protect_ui,
                &world.session,
                skill_screen::local_player_dw_id(&world.session),
            );
            {
                let open_ui_events = world.session.drain_open_ui_events();
                let parity_s2c_events = world.session.drain_parity_s2c_events();
                let sysmsg_events = world.session.drain_system_message_events();
                let vfs = Self::resolve_world_vfs(
                    self.world_vfs_override.as_ref(),
                    self.world_bootstrap.as_ref(),
                );
                let mut parity_ctx = ParityModuleCtx {
                    shell: &mut self.shell,
                    session: &mut world.session,
                    pak_source: self.pak_source.as_ref(),
                    vfs,
                    audio: self.audio.as_ref(),
                    last_cursor: self.last_cursor,
                    now_ms,
                };
                for event in open_ui_events {
                    let _ = world.parity.on_open_ui(event, &mut parity_ctx);
                    handle_offline_trade_open_ui_event(
                        event,
                        &mut world.offline_trade_ui,
                        parity_ctx.shell,
                        parity_ctx.session,
                        parity_ctx.pak_source,
                        parity_ctx.audio,
                    );
                }
                for event in &parity_s2c_events {
                    if matches!(
                        event,
                        ParityS2cEvent::InteractiveRequest(_)
                            | ParityS2cEvent::InteractiveResponse(_)
                            | ParityS2cEvent::InteractiveCleanSync(_)
                            | ParityS2cEvent::InteractiveFlagSync(_)
                    ) {
                        tracing::trace!(?event, "interactive parity S2C event");
                    }
                    let _ = world.parity.on_parity_s2c(event, &mut parity_ctx);
                }
                for event in &sysmsg_events {
                    let _ = world.parity.on_system_message(event, &mut parity_ctx);
                }
                world.parity.tick(&mut parity_ctx, metrics);
            }
            compose_progress_update = world.parity.crafting.sync_compose_progress_snapshot();
        }
        self.apply_compose_progress_update(compose_progress_update);

        self.drain_and_apply_do_script_actions(now_ms);

        let modifiers = self.input.state().modifiers();
        let fresh_escape = matches!(
            event,
            InputEvent::KeyDown {
                code: KeyCode::Escape,
                is_repeat: false
            }
        );
        if fresh_escape
            && !self.shell.has_focused_edit()
            && self.dismiss_world_transient_escape_state()
        {
            return ShellResult {
                consumed: true,
                redraw: true,
                ..ShellResult::default()
            };
        }
        if matches!(
            event,
            InputEvent::MouseDown {
                button: MouseButton::Left,
                ..
            }
        ) {
            if let Some(world) = self.world.as_mut() {
                world.left_world_move_held = false;
            }
        }
        if !self.shell.has_modal() {
            let selector_active = self.world.as_mut().and_then(|world| {
                let mode = world.skill_ui.selector.active?;
                if world
                    .skill_ui
                    .selector
                    .layout_cells(&world.session, self.shell.viewport())
                    .is_none()
                {
                    world.skill_ui.selector.active = None;
                    world.skill_ui.hovered_skill = None;
                    return None;
                }
                Some(mode)
            });
            if let Some(mode) = selector_active {
                match event {
                    InputEvent::MouseDown {
                        button: MouseButton::Left,
                        ..
                    } => {
                        let viewport = self.shell.viewport();
                        let over_slot = is_over_skill_bar_slot(&self.shell, self.last_cursor);
                        if let Some(world) = self.world.as_mut() {
                            if let Some((skill_id, level)) = skill_screen::skill_tree_popup_skill_at(
                                &world.skill_ui.selector,
                                &world.session,
                                viewport,
                                self.last_cursor,
                            ) {
                                match mode {
                                    skill_screen::SkillBarSelectorMode::Left => {
                                        let _ =
                                            world.session.select_left_skill(skill_id, Some(level));
                                    }
                                    skill_screen::SkillBarSelectorMode::Right => {
                                        let _ =
                                            world.session.select_right_skill(skill_id, Some(level));
                                    }
                                }
                                world.skill_ui.selector.active = None;
                                world.skill_ui.hovered_skill = None;
                                world.hovered_world_target = None;
                                return ShellResult {
                                    consumed: true,
                                    redraw: true,
                                    ..ShellResult::default()
                                };
                            }
                            if !over_slot {
                                world.skill_ui.selector.active = None;
                                world.skill_ui.hovered_skill = None;
                                world.hovered_world_target = None;
                                return ShellResult {
                                    consumed: true,
                                    redraw: true,
                                    ..ShellResult::default()
                                };
                            }
                        }
                    }
                    // Dismiss on MouseUp (legacy WM_RBUTTONUP 0x00703e50) so MouseUp doesn't leak into F4 bag item use.
                    InputEvent::MouseDown {
                        button: MouseButton::Right,
                        ..
                    } => {
                        if let Some(world) = self.world.as_mut() {
                            world.hovered_world_target = None;
                        }
                        return ShellResult {
                            consumed: true,
                            ..ShellResult::default()
                        };
                    }
                    InputEvent::MouseUp {
                        button: MouseButton::Right,
                        ..
                    } => {
                        if let Some(world) = self.world.as_mut() {
                            world.skill_ui.selector.active = None;
                            world.skill_ui.hovered_skill = None;
                            world.hovered_world_target = None;
                        }
                        return ShellResult {
                            consumed: true,
                            redraw: true,
                            ..ShellResult::default()
                        };
                    }
                    _ => {}
                }
            }
            if self
                .world
                .as_ref()
                .is_some_and(|world| world.skill_ui.level_picker.is_some())
            {
                match event {
                    InputEvent::MouseDown {
                        button: MouseButton::Left,
                        ..
                    } => {
                        let hit = self.world.as_ref().and_then(|world| {
                            skill_screen::hit_level_picker_slot(
                                &self.shell,
                                &world.skill_ui,
                                self.last_cursor,
                            )
                            .map(|(slot_idx, _)| slot_idx)
                        });
                        if let Some(slot_idx) = hit {
                            if let Some(world) = self.world.as_mut() {
                                if let Some(screen) =
                                    self.shell.screens_mut().iter_mut().find(|s| {
                                        s.hash == skill_screen::LEGACY_SELECT_SKILL_LEVEL_HASH
                                    })
                                {
                                    screen.tree.cancel_drag_and_capture();
                                }
                                let f5_screen_id = self
                                    .shell
                                    .screens()
                                    .iter()
                                    .find(|s| skill_screen::is_f5_skills_hash(s.hash))
                                    .map(|s| s.id);
                                if let (Some(picker), Some(screen_id), Some(local_dw_id)) = (
                                    world.skill_ui.level_picker.take(),
                                    f5_screen_id,
                                    skill_screen::local_player_dw_id(&world.session),
                                ) {
                                    let _ = close_skill_level_picker(
                                        &mut self.shell,
                                        &mut world.skill_ui,
                                    );
                                    world.skill_ui.pending_drag =
                                        Some(skill_screen::PendingSkillDrag {
                                            screen_id,
                                            local_dw_id,
                                            skill_id: picker.skill_id,
                                            chosen_level: slot_idx + 1,
                                            start: self.last_cursor,
                                            sticky: true,
                                        });
                                } else {
                                    let _ = close_skill_level_picker(
                                        &mut self.shell,
                                        &mut world.skill_ui,
                                    );
                                }
                            }
                            return ShellResult {
                                consumed: true,
                                redraw: true,
                                ..ShellResult::default()
                            };
                        }
                    }
                    InputEvent::MouseDown {
                        button: MouseButton::Right,
                        ..
                    } => {
                        if let Some(world) = self.world.as_mut() {
                            world.hovered_world_target = None;
                        }
                        return ShellResult {
                            consumed: true,
                            ..ShellResult::default()
                        };
                    }
                    InputEvent::MouseUp {
                        button: MouseButton::Right,
                        ..
                    } => {
                        if let Some(world) = self.world.as_mut() {
                            if let Some(picker) = world.skill_ui.level_picker {
                                if let Some((slot_idx, _)) = skill_screen::hit_level_picker_slot(
                                    &self.shell,
                                    &world.skill_ui,
                                    self.last_cursor,
                                ) {
                                    let _ = world
                                        .session
                                        .select_right_skill(picker.skill_id, Some(slot_idx + 1));
                                }
                            }
                            let _ = close_skill_level_picker(&mut self.shell, &mut world.skill_ui);
                            world.hovered_world_target = None;
                        }
                        return ShellResult {
                            consumed: true,
                            redraw: true,
                            ..ShellResult::default()
                        };
                    }
                    _ => {}
                }
            }
            if let Some(world) = self.world.as_mut() {
                if world.skill_ui.pending_drag.is_some() || world.skill_ui.pending_drag_right_cancel
                {
                    match event {
                        InputEvent::MouseDown {
                            button: MouseButton::Left,
                            ..
                        } if world
                            .skill_ui
                            .pending_drag
                            .is_some_and(|pending| pending.sticky) =>
                        {
                            world.skill_ui.pending_drag_right_cancel = false;
                            if let Some(pending) = world.skill_ui.pending_drag.take() {
                                let _ = try_drop_pending_skill_drag(
                                    &self.shell,
                                    world,
                                    pending,
                                    self.last_cursor,
                                );
                                if let Some(screen) = self
                                    .shell
                                    .screens_mut()
                                    .iter_mut()
                                    .find(|s| s.id == pending.screen_id)
                                {
                                    screen.tree.cancel_drag_and_capture();
                                }
                            }
                            world.hovered_world_target = None;
                            return ShellResult {
                                consumed: true,
                                redraw: true,
                                ..ShellResult::default()
                            };
                        }
                        InputEvent::MouseUp {
                            button: MouseButton::Left,
                            ..
                        } if world.skill_ui.pending_drag.is_some() => {
                            if let Some(pending) = world.skill_ui.pending_drag.take() {
                                let dragged = (self.last_cursor.x - pending.start.x).abs()
                                    >= DRAG_THRESHOLD
                                    || (self.last_cursor.y - pending.start.y).abs()
                                        >= DRAG_THRESHOLD;
                                if dragged {
                                    let _ = try_drop_pending_skill_drag(
                                        &self.shell,
                                        world,
                                        pending,
                                        self.last_cursor,
                                    );
                                    if let Some(screen) = self
                                        .shell
                                        .screens_mut()
                                        .iter_mut()
                                        .find(|s| s.id == pending.screen_id)
                                    {
                                        screen.tree.cancel_drag_and_capture();
                                    }
                                } else if pending.sticky {
                                    world.skill_ui.pending_drag = Some(pending);
                                } else if let Some(screen) = self
                                    .shell
                                    .screens_mut()
                                    .iter_mut()
                                    .find(|s| s.id == pending.screen_id)
                                {
                                    screen.tree.cancel_drag_and_capture();
                                }
                            }
                            return ShellResult {
                                consumed: true,
                                redraw: true,
                                ..ShellResult::default()
                            };
                        }
                        InputEvent::MouseDown {
                            button: MouseButton::Right,
                            ..
                        } if world.skill_ui.pending_drag.is_some() => {
                            let _ = clear_pending_skill_drag(&mut self.shell, &mut world.skill_ui);
                            world.skill_ui.pending_drag_right_cancel = true;
                            world.hovered_world_target = None;
                            world.left_world_move_held = false;
                            return ShellResult {
                                consumed: true,
                                redraw: true,
                                ..ShellResult::default()
                            };
                        }
                        InputEvent::MouseUp {
                            button: MouseButton::Right,
                            ..
                        } if world.skill_ui.pending_drag_right_cancel
                            || world.skill_ui.pending_drag.is_some() =>
                        {
                            let _ = clear_pending_skill_drag(&mut self.shell, &mut world.skill_ui);
                            world.hovered_world_target = None;
                            return ShellResult {
                                consumed: true,
                                redraw: true,
                                ..ShellResult::default()
                            };
                        }
                        _ => {}
                    }
                }
            }
        }
        if matches!(
            event,
            InputEvent::MouseDown {
                button: MouseButton::Left,
                ..
            }
        ) && !self.shell.has_modal()
        {
            if let Some(world) = self.world.as_mut() {
                if world.session.interactive_request_view().is_some() {
                    let viewport = self.shell.viewport();
                    let (panel, _, _, _) = interactive_prompt_rects(viewport);
                    let hit = hit_interactive_prompt(viewport, self.last_cursor);
                    match hit {
                        Some(InteractivePromptButton::Accept) => {
                            world.session.reply_interactive_request(true);
                        }
                        Some(InteractivePromptButton::Decline) => {
                            world.session.reply_interactive_request(false);
                        }
                        Some(InteractivePromptButton::Cancel) => {
                            world.session.cancel_interactive_request();
                        }
                        None => {}
                    }
                    if hit.is_some() || panel.contains(self.last_cursor) {
                        world.hovered_world_target = None;
                        return ShellResult {
                            consumed: true,
                            redraw: true,
                            ..ShellResult::default()
                        };
                    }
                }
            }
            let menu_click = self.world.as_mut().and_then(|world| {
                world.player_menu.take().map(|menu| {
                    player_interact::hit_extended_player_social_menu(
                        &menu,
                        self.shell.viewport(),
                        self.last_cursor,
                    )
                })
            });
            if let Some(maybe_action) = menu_click {
                if let Some(world) = self.world.as_mut() {
                    world.hovered_world_target = None;
                }
                if let Some(action) = maybe_action {
                    use player_interact::ExtendedPlayerSocialAction as MenuAction;
                    match action {
                        MenuAction::Whisper(name) => {
                            let _ = prefill_chat_input(
                                &mut self.shell,
                                self.pak_source.as_ref(),
                                now_ms,
                                &format!("/{name} "),
                            );
                        }
                        MenuAction::InviteParty(req) => {
                            if let Some(world) = self.world.as_mut() {
                                if !self.game_transport.is_connected() {
                                    world.party_ui.status_banner = Some(party::format_party_error(
                                        jx2_social::PartyActionError::Disconnected,
                                    ));
                                } else {
                                    world.party_ui.status_banner = world
                                        .session
                                        .request_party_action(req)
                                        .err()
                                        .map(party::format_party_error);
                                }
                            }
                        }
                        MenuAction::Trade(target_dw_id) => {
                            let trade_res = self.request_trade_with_target(target_dw_id);
                            if let Some(world) = self.world.as_mut() {
                                world.party_ui.status_banner =
                                    trade_res.err().map(trade::format_trade_error);
                            }
                        }
                        MenuAction::InspectStall(seller_dw_id) => {
                            let inspect_res = self.inspect_stalling_entity(seller_dw_id);
                            if let Some(world) = self.world.as_mut() {
                                world.party_ui.status_banner =
                                    inspect_res.err().map(stall::format_stall_error);
                            }
                        }
                        MenuAction::Follow(target_dw_id) => {
                            if let Some(world) = self.world.as_mut() {
                                let _ =
                                    world.session.sim.world.select_entity_by_dw_id(target_dw_id);
                                world.party_ui.status_banner =
                                    Some(format!("Following target {target_dw_id} (selected)."));
                            }
                        }
                        MenuAction::AddFriend(_)
                        | MenuAction::ViewEquip(_)
                        | MenuAction::GuildInvite(_)
                        | MenuAction::Duel(_) => {
                            if let Some(world) = self.world.as_mut() {
                                if !self.game_transport.is_connected() {
                                    world.party_ui.status_banner = Some(party::format_party_error(
                                        jx2_social::PartyActionError::Disconnected,
                                    ));
                                } else {
                                    match player_interact::build_extended_player_social_packet(
                                        &action,
                                    ) {
                                        Ok(Some(pkt)) => {
                                            world.session.queue_client_packet(pkt);
                                            world.party_ui.status_banner = None;
                                        }
                                        Ok(None) => world.party_ui.status_banner = None,
                                        Err(err) => {
                                            world.party_ui.status_banner =
                                                Some(format!("Friend error: {err:?}"));
                                        }
                                    }
                                }
                            }
                        }
                        MenuAction::Blacklist(name) => {
                            if let Some(world) = self.world.as_mut() {
                                match world.session.prepare_friend_action(
                                    &jx2_social::FriendActionRequest::AddBlackList { name },
                                ) {
                                    Ok(_) => {
                                        world.party_ui.status_banner =
                                            world.session.friend_view().last_notice;
                                    }
                                    Err(err) => {
                                        world.party_ui.status_banner =
                                            Some(format!("Friend error: {err:?}"));
                                    }
                                }
                            }
                        }
                        MenuAction::CopyName(name) => {
                            if let Some(world) = self.world.as_mut() {
                                world.party_ui.status_banner = Some(format!("Copied name: {name}"));
                            }
                        }
                        MenuAction::Cancel => {}
                    }
                }
                return ShellResult {
                    consumed: true,
                    redraw: true,
                    ..ShellResult::default()
                };
            }
            if let Some(world) = self.world.as_mut() {
                if !world.chat_ui.action_menu_open {
                    if let Some(tab) = chat::hit_filter_tab(&self.shell, self.last_cursor, metrics)
                    {
                        world.hovered_world_target = None;
                        world.chat_ui.active_item_link_tooltip = None;
                        world.chat_ui.active_tab = tab;
                        world.chat_ui.scroll_offset = 0;
                        return ShellResult {
                            consumed: true,
                            redraw: true,
                            ..ShellResult::default()
                        };
                    }
                }
                if modifiers.control {
                    let linked_placed = if let Some((bx, by)) = f4_bag_cell_at_for_page(
                        &self.shell,
                        self.last_cursor,
                        world.controller.ext_bag_page(),
                    ) {
                        let room_id = world.controller.primary_room();
                        world.session.inventory().and_then(|inv| {
                            inv.room_view(room_id).and_then(|room| {
                                let idx =
                                    usize::from(by) * usize::from(room.width) + usize::from(bx);
                                room.cells.get(idx).and_then(|cell| (*cell).cloned())
                            })
                        })
                    } else if let Some(slot) = f3_equip_slot_at(&self.shell, self.last_cursor) {
                        world
                            .session
                            .equipment_view()
                            .and_then(|eq| eq.equipped(slot).cloned())
                    } else {
                        None
                    };
                    if let Some(placed) = linked_placed {
                        let key = placed.item.key;
                        let name = world
                            .session
                            .item_catalog()
                            .and_then(|cat| cat.get(key))
                            .map(|tpl| tpl.name().to_owned())
                            .unwrap_or_else(|| format!("#{}", placed.item.id));
                        let link = jx2_social::format_item_link(
                            u16::from(key.genre),
                            u16::from(key.detail),
                            key.particular,
                            &name,
                        );
                        world.hovered_world_target = None;
                        world.chat_ui.active_item_link_tooltip = None;
                        let _ = append_chat_input_link(
                            &mut self.shell,
                            self.pak_source.as_ref(),
                            now_ms,
                            &link,
                        );
                        return ShellResult {
                            consumed: true,
                            redraw: true,
                            ..ShellResult::default()
                        };
                    }
                }
                if world.session.merchant_shop_view().is_open
                    && world.shop_ui.mode != shop::ShopMode::Buy
                {
                    if let Some((bx, by)) = f4_bag_cell_at_for_page(
                        &self.shell,
                        self.last_cursor,
                        world.controller.ext_bag_page(),
                    ) {
                        world.hovered_world_target = None;
                        let placed = world.session.inventory().and_then(|inv| {
                            inv.room_view(ROOM_BAG).and_then(|room| {
                                let idx =
                                    usize::from(by) * usize::from(room.width) + usize::from(bx);
                                room.cells.get(idx).and_then(|cell| cell.as_ref().cloned())
                            })
                        });
                        if let Some(placed) = placed {
                            let name = world
                                .session
                                .item_catalog()
                                .and_then(|cat| cat.get(placed.item.key))
                                .map(|tpl| tpl.name().to_owned())
                                .unwrap_or_else(|| format!("#{}", placed.item.id));
                            match world.shop_ui.mode {
                                shop::ShopMode::Sell => {
                                    let quote = world
                                        .session
                                        .shop_sell_quote(placed.item.id)
                                        .unwrap_or(jx2_app::SellQuote {
                                            gross_copper: 0,
                                            tax_copper: 0,
                                            net_copper: 0,
                                            is_coin_override: false,
                                            sellable: false,
                                        });
                                    if !quote.sellable {
                                        world.shop_ui.status_banner = Some(
                                            shop::format_shop_error(ShopError::ItemNotSellable),
                                        );
                                        return ShellResult {
                                            consumed: true,
                                            redraw: true,
                                            ..ShellResult::default()
                                        };
                                    }
                                    world.shop_ui.status_banner = None;
                                    world.shop_ui.pending_sell = Some(shop::PendingShopSell {
                                        item_id: placed.item.id,
                                        name,
                                        stack_count: placed
                                            .item
                                            .quantity()
                                            .map_or(1, std::num::NonZeroU16::get),
                                        quote,
                                    });
                                    world.shop_ui.modal_status_banner = None;
                                    let _ = open_preferred_world_screen(
                                        &mut self.shell,
                                        self.pak_source.as_ref(),
                                        self.audio.as_ref(),
                                        shop::LEGACY_SHOP_SELL_MODAL_HASH,
                                        shop::SHOP_SELL_MODAL_HASH,
                                        true,
                                    );
                                    let shop_view = world.session.merchant_shop_view();
                                    shop::sync_legacy_shop_widgets(
                                        &mut self.shell,
                                        &shop_view,
                                        &mut world.shop_ui,
                                    );
                                }
                                shop::ShopMode::Repair => {
                                    let quote = estimate_item_repair_price(
                                        &placed.item,
                                        world.session.item_catalog(),
                                    );
                                    world.shop_ui.pending_repair = Some(shop::PendingShopRepair {
                                        item_id: placed.item.id,
                                        name,
                                        room: ROOM_BAG,
                                        x: bx,
                                        y: by,
                                        mode: ShopRepairMode::Normal,
                                    });
                                    world.shop_ui.pending_repair_cost_copper =
                                        quote.repairable.then_some(quote.cost_copper);
                                    world.shop_ui.modal_status_banner = None;
                                    let _ = open_preferred_world_screen(
                                        &mut self.shell,
                                        self.pak_source.as_ref(),
                                        self.audio.as_ref(),
                                        shop::LEGACY_SHOP_REPAIR_MODAL_HASH,
                                        shop::SHOP_REPAIR_MODAL_HASH,
                                        true,
                                    );
                                    let shop_view = world.session.merchant_shop_view();
                                    shop::sync_legacy_shop_widgets(
                                        &mut self.shell,
                                        &shop_view,
                                        &mut world.shop_ui,
                                    );
                                }
                                shop::ShopMode::Identify => {
                                    if !self.game_transport.is_connected() {
                                        world.shop_ui.status_banner =
                                            Some(shop::format_shop_error(ShopError::Disconnected));
                                    } else {
                                        world.shop_ui.status_banner = None;
                                        world.session.send_identify_item(C2sIdentifyItem {
                                            item_id: placed.item.id,
                                        });
                                    }
                                }
                                shop::ShopMode::Buy => {}
                            }
                        }
                        return ShellResult {
                            consumed: true,
                            redraw: true,
                            ..ShellResult::default()
                        };
                    }
                } else if !world.session.storage_panel_view().is_open
                    && self
                        .shell
                        .screens()
                        .iter()
                        .any(|s| s.hash == trade::LEGACY_TRADE_PANEL_HASH)
                {
                    let trade_view = world.session.trade_view();
                    if matches!(trade_view.stage, TradeStage::Active { .. })
                        && !trade_view.self_locked
                    {
                        if let Some((bx, by)) = f4_bag_cell_at_for_page(
                            &self.shell,
                            self.last_cursor,
                            world.controller.ext_bag_page(),
                        ) {
                            world.hovered_world_target = None;
                            let res = if !self.game_transport.is_connected() {
                                Err(TradeError::Disconnected)
                            } else {
                                offer_specific_bag_cell_to_trade(&mut world.session, bx, by)
                            };
                            match res {
                                Ok(()) => world.trade_ui.status_banner = None,
                                Err(err) => {
                                    world.trade_ui.status_banner =
                                        Some(trade::format_trade_error(err));
                                }
                            }
                            return ShellResult {
                                consumed: true,
                                redraw: true,
                                ..ShellResult::default()
                            };
                        }
                    }
                }
            }
        }
        if let InputEvent::MouseDown {
            button: button @ (MouseButton::Left | MouseButton::Right),
            logical,
        } = event
        {
            if !self.shell.has_modal() {
                let pointer = PointI::from(*logical);
                let hit_slot = visible_sys_msg_slot(&self.shell, pointer);
                if let (Some(slot), Some(world)) = (hit_slot, self.world.as_mut()) {
                    if let Some(entry) = world.sys_msg_centre.dismiss_slot(slot) {
                        if let Some(s) = self
                            .shell
                            .screens_mut()
                            .iter_mut()
                            .find(|s| s.hash == world_huds::LEGACY_SYS_MSG_CENTRE_HASH)
                        {
                            world_huds::sync_sys_msg_centre_hud(s, &world.sys_msg_centre);
                        }
                        if *button == MouseButton::Left {
                            match entry.category {
                                world_huds::SysMsgCategory::PartyInvite => {
                                    let _ = open_preferred_world_screen(
                                        &mut self.shell,
                                        self.pak_source.as_ref(),
                                        self.audio.as_ref(),
                                        party::LEGACY_PARTY_PANEL_HASH,
                                        party::PARTY_PANEL_HASH,
                                        false,
                                    );
                                    let party_view = world.session.party_view();
                                    party::sync_legacy_party_widgets(&mut self.shell, &party_view);
                                }
                                world_huds::SysMsgCategory::TradeInvite => {
                                    world.trade_ui.dismissed_screen_hash = None;
                                    sync_trade_panels_inner(
                                        &mut self.shell,
                                        self.pak_source.as_ref(),
                                        self.audio.as_ref(),
                                        world,
                                        self.game_transport.is_connected(),
                                    );
                                }
                                // TODO(FEAT-15-30-03): FriendRequest / LevelUp / QuestNotice / GuildNotice / Other confirm hooks.
                                _ => {}
                            }
                        }
                        return ShellResult {
                            consumed: true,
                            redraw: true,
                            ..ShellResult::default()
                        };
                    }
                }
            }
        }
        if matches!(
            event,
            InputEvent::MouseUp {
                button: MouseButton::Right,
                ..
            }
        ) && !self.shell.has_modal()
        {
            if let Some(world) = self.world.as_ref() {
                if world.session.merchant_shop_view().is_open
                    && world.shop_ui.mode != shop::ShopMode::Buy
                    && f4_bag_cell_at_for_page(
                        &self.shell,
                        self.last_cursor,
                        world.controller.ext_bag_page(),
                    )
                    .is_some()
                {
                    return ShellResult {
                        consumed: true,
                        ..ShellResult::default()
                    };
                }
            }
        }
        let stack_effectively_empty = self.is_stack_effectively_empty();
        let had_modal = self.shell.has_modal();
        let had_focused_edit = self.shell.has_focused_edit();
        let chat_edit_was_focused = self.world.is_some() && is_chat_edit_focused(&self.shell);
        let chat_edit_was_composing = self.world.is_some() && is_chat_edit_composing(&self.shell);
        let lock_op_ext_was_open_with_preedit =
            self.world.is_some() && item_protection::has_active_lock_op_ext_preedit(&self.shell);
        let lock_op_ext_edit_ids = if self.world.is_some() {
            item_protection::lock_op_ext_modal_edit_ids(&self.shell)
        } else {
            [None; 3]
        };
        let protect_modal_was_open_with_preedit =
            self.world.is_some() && item_protection::has_active_modal_preedit(&self.shell);
        let protect_edit_ids = if self.world.is_some() {
            item_protection::protection_modal_edit_ids(&self.shell)
        } else {
            [None, None]
        };
        let get_string_was_open_with_preedit =
            self.world.is_some() && npc_dialog_panel::has_active_get_string_preedit(&self.shell);
        let get_string_edit_id = self
            .world
            .as_ref()
            .and_then(|_| npc_dialog_panel::get_string_edit_id(&self.shell).map(|(_, id)| id));
        let is_fresh_enter = matches!(
            event,
            InputEvent::KeyDown {
                code: KeyCode::Enter | KeyCode::NumpadEnter,
                is_repeat: false
            }
        );
        if let Some(world) = self.world.as_mut() {
            if !self.shell.has_modal() && !self.shell.has_focused_edit() {
                match world.session.npc_dialog_view() {
                    Some(ActiveNpcDialogView::Say { selected_index, .. }) => match event {
                        InputEvent::KeyDown {
                            code: KeyCode::ArrowUp,
                            ..
                        } => {
                            let _ = world.session.npc_dialog_move_selection(-1);
                            npc_dialog_panel::reveal_msg_sel_selection(
                                &self.shell,
                                &mut world.session,
                                metrics,
                            );
                            return ShellResult {
                                consumed: true,
                                redraw: true,
                                ..ShellResult::default()
                            };
                        }
                        InputEvent::KeyDown {
                            code: KeyCode::ArrowDown,
                            ..
                        } => {
                            let _ = world.session.npc_dialog_move_selection(1);
                            npc_dialog_panel::reveal_msg_sel_selection(
                                &self.shell,
                                &mut world.session,
                                metrics,
                            );
                            return ShellResult {
                                consumed: true,
                                redraw: true,
                                ..ShellResult::default()
                            };
                        }
                        _ if is_fresh_enter => {
                            let _ = world.session.npc_dialog_confirm_option(selected_index);
                            let _ = close_screen_by_hash(
                                &mut self.shell,
                                npc_dialog_panel::LEGACY_NPC_MSG_SEL_HASH,
                            );
                            let _ = close_screen_by_hash(
                                &mut self.shell,
                                npc_dialog_panel::NPC_MSG_SEL_HASH,
                            );
                            return ShellResult {
                                consumed: true,
                                redraw: true,
                                ..ShellResult::default()
                            };
                        }
                        _ => {}
                    },
                    Some(ActiveNpcDialogView::Talk { .. }) if is_fresh_enter => {
                        if world.session.npc_dialog_advance_talk() {
                            let dialog_view = world.session.npc_dialog_view();
                            let input_view = world.session.common_input_view().cloned();
                            npc_dialog_panel::sync_npc_dialog_widgets(
                                &mut self.shell,
                                dialog_view.as_ref(),
                                input_view.as_ref(),
                                |hash| sprite_exists_in_pak(self.pak_source.as_ref(), hash),
                            );
                            npc_dialog_panel::sync_talk_portrait_widget(
                                &mut self.shell,
                                world.session.npc_dialog_talk_portrait_spr(),
                                world.session.npc_dialog_talk_speaker_npc_id(),
                                |hash| sprite_exists_in_pak(self.pak_source.as_ref(), hash),
                            );
                        } else {
                            let _ = close_screen_by_hash(
                                &mut self.shell,
                                npc_dialog_panel::LEGACY_NPC_TALK_INFO_HASH,
                            );
                            let _ = close_screen_by_hash(
                                &mut self.shell,
                                npc_dialog_panel::LEGACY_NPC_TALK_INFO2_HASH,
                            );
                            let _ = close_screen_by_hash(
                                &mut self.shell,
                                npc_dialog_panel::NPC_TALK_INFO_HASH,
                            );
                        }
                        return ShellResult {
                            consumed: true,
                            redraw: true,
                            ..ShellResult::default()
                        };
                    }
                    _ => {}
                }
            }
        }
        if is_fresh_enter {
            if let Some(world) = self.world.as_mut() {
                let trade_view = world.session.trade_view();
                if let Some(action) =
                    trade::handle_trade_enter_key(&self.shell, &trade_view, &mut world.trade_ui)
                {
                    if !self.game_transport.is_connected() {
                        world.trade_ui.status_banner =
                            Some(trade::format_trade_error(TradeError::Disconnected));
                    } else {
                        let action_res = match action {
                            trade::TradeAction::SetSilver(amount) => {
                                world.session.trade_set_silver(amount).map(|_| ())
                            }
                            trade::TradeAction::SetHighYinpiao(amount) => {
                                world.session.trade_set_high_yinpiao(amount).map(|_| ())
                            }
                            trade::TradeAction::SetLowYinpiao(amount) => {
                                world.session.trade_set_low_yinpiao(amount).map(|_| ())
                            }
                            _ => Ok(()),
                        };
                        match action_res {
                            Ok(_) => world.trade_ui.status_banner = None,
                            Err(err) => {
                                world.trade_ui.status_banner = Some(trade::format_trade_error(err));
                            }
                        }
                    }
                    return ShellResult {
                        consumed: true,
                        redraw: true,
                        ..ShellResult::default()
                    };
                }
            }
        }
        let mut result = if let Some(world) = self.world.as_mut() {
            sync_world_camera_to_local_player(world);
            let mut shell_result = world.controller.handle_input(
                &mut self.shell,
                &mut world.session,
                &world.router,
                &world.camera,
                metrics,
                ItemScreenInput {
                    event,
                    modifiers,
                    cursor: self.last_cursor,
                    now_ms,
                    equip_requirements,
                },
            );
            shell_result.actions.retain(|action| {
                !matches!(
                    action,
                    UiAction::TextCommitted { widget, .. }
                        if protect_edit_ids.contains(&Some(*widget))
                            || lock_op_ext_edit_ids.contains(&Some(*widget))
                            || get_string_edit_id == Some(*widget)
                )
            });
            match world.controller.take_stat_action() {
                StatAllocationAction::Confirm { deltas } => {
                    let _ = world.session.request_add_property(deltas);
                    shell_result.redraw = true;
                }
                StatAllocationAction::Cancel => {
                    let _ = world.session.request_stat_resync();
                    shell_result.redraw = true;
                }
                StatAllocationAction::FatigueBlocked => {
                    shell_result.redraw = true;
                }
                StatAllocationAction::None => {}
            }
            if let Some(opened_hash) = shell_result.opened {
                if let Some(screen) = self
                    .shell
                    .screens_mut()
                    .iter_mut()
                    .find(|s| s.hash == opened_hash)
                {
                    bind_legacy_world_screen(screen, self.pak_source.as_ref());
                    if opened_hash == LEGACY_F3_FRAME_HASH {
                        on_legacy_f3_opened(world, screen);
                    }
                }
            }
            shell_result
        } else {
            if let Some(early_result) = self.handle_pre_game_keyboard_shortcut(event, now_ms) {
                return early_result;
            }
            let Some(ui_event) =
                UiEvent::from_input_with_modifiers(event, self.last_cursor, modifiers)
            else {
                return ShellResult::default();
            };
            if !self.shell.has_modal()
                && matches!(
                    event,
                    InputEvent::MouseDown {
                        button: MouseButton::Left,
                        ..
                    }
                )
            {
                if let Some(login) = self.login.as_mut() {
                    if login.screen.is_mini_keyboard_open() {
                        let viewport = self.shell.viewport();
                        let handled = self
                            .shell
                            .screens_mut()
                            .iter_mut()
                            .rev()
                            .find(|s| is_login_hash(s.hash))
                            .is_some_and(|screen| {
                                login.screen.handle_mini_keyboard_click(
                                    screen,
                                    viewport,
                                    self.last_cursor,
                                )
                            });
                        if handled {
                            return ShellResult {
                                consumed: true,
                                redraw: true,
                                ..ShellResult::default()
                            };
                        }
                    }
                }
            }
            if !self.shell.has_modal() && matches!(event, InputEvent::MouseMove { .. }) {
                if let Some(login) = self.login.as_mut() {
                    if let Some(screen) = self
                        .shell
                        .screens_mut()
                        .iter_mut()
                        .rev()
                        .find(|s| is_role_select_hash(s.hash))
                    {
                        login.role_select.update_hover(screen, self.last_cursor);
                    }
                }
            }
            let mut result = self.shell.handle_with(&ui_event, now_ms, metrics);

            let _ = self.shell.drain_scripts();
            let close_startup = result.actions.iter().any(
                |action| matches!(action, UiAction::RunScript(s) if s == CLOSE_STARTUP_SCRIPT),
            );
            if close_startup {
                if let Some(top) = self.shell.screens().last() {
                    if top.hash == STARTUP_HASH {
                        let id = top.id;
                        let closed = self.shell.close(id);
                        result.closed = closed;
                        result.consumed = true;
                        result.redraw = true;
                    }
                }
            }
            result.actions.retain(
                |action| !matches!(action, UiAction::RunScript(s) if s == CLOSE_STARTUP_SCRIPT),
            );
            result.scripts.retain(|s| s != CLOSE_STARTUP_SCRIPT);

            let mut should_return_to_realm_select = false;
            if let Some(login) = self.login.as_mut() {
                let is_enter = matches!(
                    event,
                    InputEvent::KeyDown {
                        code: KeyCode::Enter | KeyCode::NumpadEnter,
                        is_repeat: false,
                    }
                );
                let password_id = self
                    .shell
                    .screens()
                    .iter()
                    .find(|s| is_login_hash(s.hash))
                    .and_then(|s| {
                        s.tree
                            .find("PasswordEdit")
                            .or_else(|| s.tree.find("Password"))
                    });
                let role_name_id = self
                    .shell
                    .screens()
                    .iter()
                    .find(|s| is_create_role_hash(s.hash))
                    .and_then(|s| s.tree.find("RoleNameEdit").or_else(|| s.tree.find("Name")));
                let dyn_pw_input_id = self
                    .shell
                    .screens()
                    .iter()
                    .find(|s| s.hash == LEGACY_DYNAMIC_PASSWORD_HASH)
                    .and_then(|s| s.tree.find("Input"));
                let mut dyn_pw_action = None;
                let connect_info_password_id = self
                    .shell
                    .screens()
                    .iter()
                    .find(|s| s.hash == LEGACY_CONNECT_INFO_HASH)
                    .and_then(|s| s.tree.find("Password"));

                let mut realm_delta = 0isize;
                let mut submit = false;
                let mut toggle_remember = false;
                let mut toggle_mini_keyboard = false;
                let mut realm_confirm = false;
                let mut realm_cancel = false;
                let mut role_enter = false;
                let mut role_virtual_click = false;
                let mut role_create_open = false;
                let mut role_create_back = false;
                let mut role_create_submit = false;
                let mut role_delete = false;
                let mut role_transfer = false;
                let mut role_slot: Option<usize> = None;
                let mut role_scroll: isize = 0;
                let mut role_body: Option<usize> = None;
                let mut role_turn_steps: i32 = 0;
                let mut role_select_cancel = false;
                let mut connect_info_confirm = false;
                let mut connect_info_cancel = false;
                let mut connect_info_del_role = false;
                let mut connect_info_cancel_del_role = false;
                let mut connect_info_continue = false;
                let mut connect_info_account_url = false;
                for action in &result.actions {
                    match action {
                        UiAction::RunScript(s) if s == SCRIPT_REALM_PREV => realm_delta -= 1,
                        UiAction::RunScript(s) if s == SCRIPT_REALM_NEXT => realm_delta += 1,
                        UiAction::RunScript(s) if s == SCRIPT_LOGIN_SUBMIT => submit = true,
                        UiAction::RunScript(s)
                            if s == SCRIPT_LOGIN_CANCEL || s == SCRIPT_OPEN_REALM_SELECT =>
                        {
                            should_return_to_realm_select = true;
                        }
                        UiAction::RunScript(s) if s == SCRIPT_TOGGLE_REMEMBER => {
                            toggle_remember = true;
                        }
                        UiAction::RunScript(s) if s == SCRIPT_TOGGLE_MINI_KEYBOARD => {
                            toggle_mini_keyboard = true;
                        }
                        UiAction::RunScript(s) if s == SCRIPT_REALM_CONFIRM => {
                            realm_confirm = true;
                        }
                        UiAction::RunScript(s) if s == SCRIPT_REALM_CANCEL => {
                            realm_cancel = true;
                        }
                        UiAction::RunScript(s) if s == SCRIPT_ROLE_ENTER => role_enter = true,
                        UiAction::RunScript(s) if s == SCRIPT_ROLE_VIRTUAL_CLICK => {
                            role_virtual_click = true;
                        }
                        UiAction::RunScript(s) if s == SCRIPT_ROLE_CREATE_OPEN => {
                            role_create_open = true;
                        }
                        UiAction::RunScript(s) if s == SCRIPT_ROLE_CREATE_BACK => {
                            role_create_back = true;
                        }
                        UiAction::RunScript(s) if s == SCRIPT_ROLE_CREATE_SUBMIT => {
                            role_create_submit = true;
                        }
                        UiAction::RunScript(s) if s == SCRIPT_ROLE_DELETE => role_delete = true,
                        UiAction::RunScript(s) if s == SCRIPT_ROLE_TRANSFER => role_transfer = true,
                        UiAction::RunScript(s) if s == SCRIPT_ROLE_SLOT_0 => role_slot = Some(0),
                        UiAction::RunScript(s) if s == SCRIPT_ROLE_SLOT_1 => role_slot = Some(1),
                        UiAction::RunScript(s) if s == SCRIPT_ROLE_SLOT_2 => role_slot = Some(2),
                        UiAction::RunScript(s) if s == SCRIPT_ROLE_SCROLL_UP => role_scroll -= 1,
                        UiAction::RunScript(s) if s == SCRIPT_ROLE_SCROLL_DOWN => role_scroll += 1,
                        UiAction::RunScript(s) if s == SCRIPT_ROLE_SELECT_CANCEL => {
                            role_select_cancel = true;
                        }
                        UiAction::RunScript(s) if s == SCRIPT_ROLE_BODY_0 => role_body = Some(0),
                        UiAction::RunScript(s) if s == SCRIPT_ROLE_BODY_1 => role_body = Some(1),
                        UiAction::RunScript(s) if s == SCRIPT_ROLE_BODY_2 => role_body = Some(2),
                        UiAction::RunScript(s) if s == SCRIPT_ROLE_BODY_3 => role_body = Some(3),
                        UiAction::RunScript(s) if s == SCRIPT_ROLE_TURN_LEFT => {
                            role_turn_steps += 1;
                        }
                        UiAction::RunScript(s) if s == SCRIPT_ROLE_TURN_RIGHT => {
                            role_turn_steps -= 1;
                        }
                        UiAction::RunScript(s) if s == SCRIPT_CONNECT_INFO_CONFIRM => {
                            connect_info_confirm = true;
                        }
                        UiAction::RunScript(s)
                            if matches!(
                                s.as_str(),
                                SCRIPT_DYN_PW_CONFIRM | SCRIPT_DYN_PW_RESEND | SCRIPT_DYN_PW_CANCEL
                            ) =>
                        {
                            dyn_pw_action = Some(s.clone())
                        }
                        UiAction::TextCommitted { widget, .. }
                            if is_enter && Some(*widget) == dyn_pw_input_id =>
                        {
                            dyn_pw_action = Some(SCRIPT_DYN_PW_CONFIRM.to_owned())
                        }
                        UiAction::RunScript(s) if s == SCRIPT_CONNECT_INFO_CANCEL => {
                            connect_info_cancel = true;
                        }
                        UiAction::RunScript(s) if s == SCRIPT_CONNECT_INFO_DEL_ROLE => {
                            connect_info_del_role = true;
                        }
                        UiAction::RunScript(s) if s == SCRIPT_CONNECT_INFO_CANCEL_DEL_ROLE => {
                            connect_info_cancel_del_role = true;
                        }
                        UiAction::RunScript(s) if s == SCRIPT_CONNECT_INFO_CONTINUE => {
                            connect_info_continue = true;
                        }
                        UiAction::RunScript(s)
                            if matches!(
                                s.as_str(),
                                SCRIPT_CONNECT_INFO_UNLOCK
                                    | SCRIPT_CONNECT_INFO_ACTIVE
                                    | SCRIPT_CONNECT_INFO_WEB
                            ) =>
                        {
                            connect_info_account_url = true;
                        }
                        UiAction::TextCommitted { widget, .. }
                            if is_enter && Some(*widget) == password_id =>
                        {
                            submit = true;
                        }
                        UiAction::TextCommitted { widget, .. }
                            if is_enter && Some(*widget) == role_name_id =>
                        {
                            role_create_submit = true;
                        }
                        _ => {}
                    }
                }

                let is_login_or_role_script = |s: &str| {
                    matches!(
                        s,
                        SCRIPT_REALM_PREV
                            | SCRIPT_REALM_NEXT
                            | SCRIPT_LOGIN_SUBMIT
                            | SCRIPT_LOGIN_CANCEL
                            | SCRIPT_TOGGLE_REMEMBER
                            | SCRIPT_TOGGLE_MINI_KEYBOARD
                            | SCRIPT_OPEN_REALM_SELECT
                            | SCRIPT_REALM_CONFIRM
                            | SCRIPT_REALM_CANCEL
                            | SCRIPT_ROLE_ENTER
                            | SCRIPT_ROLE_VIRTUAL_CLICK
                            | SCRIPT_ROLE_CREATE_OPEN
                            | SCRIPT_ROLE_CREATE_BACK
                            | SCRIPT_ROLE_CREATE_SUBMIT
                            | SCRIPT_ROLE_DELETE
                            | SCRIPT_ROLE_TRANSFER
                            | SCRIPT_ROLE_SLOT_0
                            | SCRIPT_ROLE_SLOT_1
                            | SCRIPT_ROLE_SLOT_2
                            | SCRIPT_ROLE_SCROLL_UP
                            | SCRIPT_ROLE_SCROLL_DOWN
                            | SCRIPT_ROLE_SELECT_CANCEL
                            | SCRIPT_ROLE_BODY_0
                            | SCRIPT_ROLE_BODY_1
                            | SCRIPT_ROLE_BODY_2
                            | SCRIPT_ROLE_BODY_3
                            | SCRIPT_ROLE_TURN_LEFT
                            | SCRIPT_ROLE_TURN_RIGHT
                            | SCRIPT_CONNECT_INFO_CONFIRM
                            | SCRIPT_DYN_PW_CONFIRM
                            | SCRIPT_DYN_PW_RESEND
                            | SCRIPT_DYN_PW_CANCEL
                            | SCRIPT_CONNECT_INFO_CANCEL
                            | SCRIPT_CONNECT_INFO_DEL_ROLE
                            | SCRIPT_CONNECT_INFO_CANCEL_DEL_ROLE
                            | SCRIPT_CONNECT_INFO_UNLOCK
                            | SCRIPT_CONNECT_INFO_ACTIVE
                            | SCRIPT_CONNECT_INFO_CONTINUE
                            | SCRIPT_CONNECT_INFO_WEB
                    )
                };
                result.actions.retain(|action| match action {
                    UiAction::RunScript(s) => !is_login_or_role_script(s),
                    UiAction::TextCommitted { widget, .. } => {
                        Some(*widget) != password_id
                            && Some(*widget) != role_name_id
                            && Some(*widget) != dyn_pw_input_id
                            && Some(*widget) != connect_info_password_id
                    }
                    _ => true,
                });
                result.scripts.retain(|s| !is_login_or_role_script(s));
                if let Some(action) = dyn_pw_action.as_deref() {
                    result.consumed = true;
                    result.redraw = true;
                    match action {
                        SCRIPT_DYN_PW_CANCEL => {
                            close_screen_by_hash(&mut self.shell, LEGACY_DYNAMIC_PASSWORD_HASH);
                            result.closed = Some(LEGACY_DYNAMIC_PASSWORD_HASH);
                            result.opened =
                                handle_connect_info_cancel(&mut self.shell, login, now_ms).1;
                        }
                        SCRIPT_DYN_PW_RESEND => {
                            login.bishop.resend_dynamic_password();
                        }
                        SCRIPT_DYN_PW_CONFIRM => {
                            if let (Some(screen), Some(id)) = (
                                self.shell
                                    .screens_mut()
                                    .iter_mut()
                                    .find(|s| s.hash == LEGACY_DYNAMIC_PASSWORD_HASH),
                                dyn_pw_input_id,
                            ) {
                                let code = screen.edit_value(id);
                                screen.clear_edit(id);
                                let _ = screen.blur_edit();
                                if login.bishop.submit_dynamic_password(code) {
                                    close_screen_by_hash(
                                        &mut self.shell,
                                        LEGACY_DYNAMIC_PASSWORD_HASH,
                                    );
                                    result.closed = Some(LEGACY_DYNAMIC_PASSWORD_HASH);
                                    result.opened = open_connect_info_progress(
                                        &mut self.shell,
                                        login,
                                        ConnectInfoStage::ConnectingAccount,
                                    );
                                }
                            }
                        }
                        _ => {}
                    }
                }
                if result.closed.is_some_and(is_create_role_hash) {
                    sync_login_background(&mut self.shell, Some(&mut login.active_login_bg));
                }

                if matches!(
                    event,
                    InputEvent::MouseDown {
                        button: MouseButton::Left,
                        ..
                    }
                ) {
                    let realm_click = self
                        .shell
                        .screens()
                        .iter()
                        .rev()
                        .find(|s| self.shell.accepts_input(s.id))
                        .map(|screen| {
                            login
                                .screen
                                .select_realm_at(screen, self.last_cursor, now_ms)
                        })
                        .unwrap_or(RealmClickOutcome::None);
                    match realm_click {
                        RealmClickOutcome::None => {}
                        RealmClickOutcome::Selected => {
                            for screen in self.shell.screens_mut() {
                                if is_login_hash(screen.hash) {
                                    login.screen.sync_widgets(screen);
                                } else if is_realm_select_hash(screen.hash) {
                                    login.screen.sync_realm_select_widgets(screen);
                                }
                            }
                            result.consumed = true;
                            result.redraw = true;
                        }
                        RealmClickOutcome::DoubleClickedConfirm => {
                            for screen in self.shell.screens_mut() {
                                if is_login_hash(screen.hash) {
                                    login.screen.sync_widgets(screen);
                                } else if is_realm_select_hash(screen.hash) {
                                    login.screen.sync_realm_select_widgets(screen);
                                }
                            }
                            realm_confirm = true;
                        }
                    }
                }

                if toggle_remember {
                    login.screen.toggle_remember();
                    if let Some(screen) = self
                        .shell
                        .screens_mut()
                        .iter_mut()
                        .find(|s| is_login_hash(s.hash))
                    {
                        login.screen.sync_widgets(screen);
                    }
                    result.consumed = true;
                    result.redraw = true;
                }

                if toggle_mini_keyboard {
                    login.screen.toggle_mini_keyboard();
                    if let Some(screen) = self
                        .shell
                        .screens_mut()
                        .iter_mut()
                        .find(|s| is_login_hash(s.hash))
                    {
                        login.screen.sync_widgets(screen);
                    }
                    result.consumed = true;
                    result.redraw = true;
                }

                if realm_delta != 0 {
                    let page_size = self
                        .shell
                        .screens()
                        .iter()
                        .find(|s| s.hash == LEGACY_REALM_SELECT_HASH)
                        .map(server_list_page_size);
                    match page_size {
                        Some(size) => login.screen.page_realms(realm_delta, size),
                        None => login.screen.step_realm(realm_delta),
                    }
                    for screen in self.shell.screens_mut() {
                        if is_login_hash(screen.hash) {
                            login.screen.sync_widgets(screen);
                        } else if is_realm_select_hash(screen.hash) {
                            login.screen.sync_realm_select_widgets(screen);
                        }
                    }
                    result.consumed = true;
                    result.redraw = true;
                }

                if realm_confirm {
                    let (closed, opened) = handle_realm_confirm(&mut self.shell, login, now_ms);
                    if closed.is_some() {
                        result.closed = closed;
                    }
                    if opened.is_some() {
                        result.opened = opened;
                    }
                    result.consumed = true;
                    result.redraw = true;
                }

                if realm_cancel {
                    self.exit_requested = true;
                    result.consumed = true;
                    result.redraw = true;
                }

                if submit {
                    if let Some(opened) = handle_login_submit(&mut self.shell, login) {
                        result.opened = Some(opened);
                    }
                    result.consumed = true;
                    result.redraw = true;
                }

                if connect_info_cancel {
                    let (closed, opened) =
                        handle_connect_info_cancel(&mut self.shell, login, now_ms);
                    if closed.is_some() {
                        result.closed = closed;
                    }
                    if opened.is_some() {
                        result.opened = opened;
                    }
                    result.consumed = true;
                    result.redraw = true;
                }

                if connect_info_confirm {
                    let (closed, opened) =
                        handle_connect_info_confirm(&mut self.shell, login, now_ms);
                    if closed.is_some() {
                        result.closed = closed;
                    }
                    if opened.is_some() {
                        result.opened = opened;
                    }
                    result.consumed = true;
                    result.redraw = true;
                }

                if connect_info_del_role {
                    let (closed, opened) = handle_connect_info_del_role(
                        &mut self.shell,
                        login,
                        self.audio.as_mut(),
                        now_ms,
                    );
                    if closed.is_some() {
                        result.closed = closed;
                    }
                    if opened.is_some() {
                        result.opened = opened;
                    }
                    result.consumed = true;
                    result.redraw = true;
                }

                if connect_info_cancel_del_role {
                    let (closed, opened) =
                        handle_connect_info_cancel_del_role(&mut self.shell, login, now_ms);
                    if closed.is_some() {
                        result.closed = closed;
                    }
                    if opened.is_some() {
                        result.opened = opened;
                    }
                    result.consumed = true;
                    result.redraw = true;
                }

                let mut return_to_login = connect_info_continue;
                if connect_info_account_url {
                    let url = match login.connect_info.stage() {
                        ConnectInfoStage::AccountAction { url, .. } => url.clone(),
                        _ => String::new(),
                    };
                    return_to_login |= !open_external_url(&url);
                }
                if return_to_login {
                    if let Some(closed) = close_connect_info(&mut self.shell, login) {
                        result.closed = Some(closed);
                    }
                    if let Some(opened) = restore_connect_return_target(
                        &mut self.shell,
                        login,
                        ConnectReturnTarget::Login,
                        now_ms,
                    ) {
                        result.opened = Some(opened);
                    }
                }
                if connect_info_continue || connect_info_account_url {
                    result.consumed = true;
                    result.redraw = true;
                }

                if let Some(slot) = role_slot {
                    if login.role_select.select_slot(slot) {
                        if let Some(screen) = self
                            .shell
                            .screens_mut()
                            .iter_mut()
                            .find(|s| is_role_select_hash(s.hash))
                        {
                            login.role_select.sync_widgets(screen);
                        }
                    }
                    result.consumed = true;
                    result.redraw = true;
                }

                if role_scroll != 0 {
                    login.role_select.scroll(role_scroll);
                    if let Some(screen) = self
                        .shell
                        .screens_mut()
                        .iter_mut()
                        .find(|s| is_role_select_hash(s.hash))
                    {
                        login.role_select.sync_widgets(screen);
                    }
                    result.consumed = true;
                    result.redraw = true;
                }

                if let Some(body) = role_body {
                    login.role_select.set_body_type(body);
                    if let Some(screen) = self
                        .shell
                        .screens_mut()
                        .iter_mut()
                        .find(|s| is_create_role_hash(s.hash))
                    {
                        login.role_select.sync_create_widgets(screen);
                    }
                    result.consumed = true;
                    result.redraw = true;
                }

                if role_delete {
                    if let Some(role_name) = login.role_select.selected_deletable_role() {
                        if let Some(opened) = open_connect_info_confirm_delete(
                            &mut self.shell,
                            login,
                            role_name,
                            now_ms,
                        ) {
                            result.opened = Some(opened);
                        }
                    }
                    if let Some(screen) = self
                        .shell
                        .screens_mut()
                        .iter_mut()
                        .find(|s| is_role_select_hash(s.hash))
                    {
                        login.role_select.sync_widgets(screen);
                    }
                    result.consumed = true;
                    result.redraw = true;
                }

                if role_transfer {
                    if login.role_select.request_transfer() {
                        if let Some(screen) = self
                            .shell
                            .screens_mut()
                            .iter_mut()
                            .rev()
                            .find(|s| is_role_select_hash(s.hash))
                        {
                            login.role_select.sync_widgets(screen);
                        }
                    }
                    result.consumed = true;
                    result.redraw = true;
                }

                if role_select_cancel {
                    login.bishop.disconnect();
                    if self
                        .shell
                        .loader()
                        .by_hash(LEGACY_REALM_SELECT_HASH)
                        .is_some()
                    {
                        let (closed, opened) = return_to_realm_select_on_role_cancel(
                            &mut self.shell,
                            login,
                            self.audio.as_mut(),
                        );
                        if closed.is_some() {
                            result.closed = closed;
                        }
                        if opened.is_some() {
                            result.opened = opened;
                        }
                    } else {
                        return_to_login_on_disconnect(
                            &mut self.shell,
                            login,
                            self.audio.as_mut(),
                            "",
                            now_ms,
                        );
                    }
                    result.consumed = true;
                    result.redraw = true;
                }

                if matches!(
                    event,
                    InputEvent::MouseDown {
                        button: MouseButton::Left,
                        ..
                    }
                ) && !self.shell.has_modal()
                {
                    let clicked_role_root = self
                        .shell
                        .screens()
                        .iter()
                        .rev()
                        .find_map(|screen| {
                            let hit = screen.tree.hit_test(self.last_cursor)?;
                            Some((screen.id, screen.hash, hit))
                        })
                        .and_then(|(screen_id, hash, hit)| {
                            if hash != ROLE_SELECT_HASH || !self.shell.accepts_input(screen_id) {
                                return None;
                            }
                            let screen = self.shell.screens().iter().find(|s| s.id == screen_id)?;
                            if screen.tree.find("EnterBtn") == Some(hit)
                                || screen.tree.find("OpenCreateBtn") == Some(hit)
                            {
                                return None;
                            }
                            let root = screen.tree.widget(screen.root)?;
                            if root.flags.contains(WidgetFlags::HIDDEN) {
                                return None;
                            }
                            Some(root.absolute)
                        });

                    if let Some(root_rect) = clicked_role_root {
                        if login.role_select.select_at(root_rect, self.last_cursor) {
                            if let Some(screen) = self
                                .shell
                                .screens_mut()
                                .iter_mut()
                                .find(|s| is_role_select_hash(s.hash))
                            {
                                login.role_select.sync_widgets(screen);
                            }
                            result.consumed = true;
                            result.redraw = true;
                        }
                    }
                }

                if role_create_open {
                    let create_hash = if self
                        .shell
                        .loader()
                        .by_hash(LEGACY_CREATE_ROLE_HASH)
                        .is_some()
                    {
                        LEGACY_CREATE_ROLE_HASH
                    } else {
                        CREATE_ROLE_HASH
                    };
                    if login.role_select.can_open_create() && self.shell.open_modal(create_hash) {
                        login.role_select.on_create_open();
                        if let Some(screen) = self
                            .shell
                            .screens_mut()
                            .iter_mut()
                            .find(|s| s.hash == create_hash)
                        {
                            bind_legacy_screen_widgets(screen);
                            if let Some(id) = screen
                                .tree
                                .find("RoleNameEdit")
                                .or_else(|| screen.tree.find("Name"))
                            {
                                screen.clear_edit(id);
                            }
                            login.role_select.sync_create_widgets(screen);
                        }
                        if let Some(screen) = self
                            .shell
                            .screens_mut()
                            .iter_mut()
                            .find(|s| is_role_select_hash(s.hash))
                        {
                            login.role_select.sync_widgets(screen);
                        }
                        sync_login_background(&mut self.shell, Some(&mut login.active_login_bg));
                        result.opened = Some(create_hash);
                    }
                    result.consumed = true;
                    result.redraw = true;
                }

                if role_create_back {
                    if !login.role_select.is_pending_create() {
                        if let Some(create_id) = self
                            .shell
                            .screens()
                            .iter()
                            .find(|s| is_create_role_hash(s.hash))
                            .map(|s| s.id)
                        {
                            let closed = self.shell.close(create_id);
                            result.closed = closed;
                            sync_login_background(
                                &mut self.shell,
                                Some(&mut login.active_login_bg),
                            );
                        }
                    }
                    result.consumed = true;
                    result.redraw = true;
                }

                if role_create_submit {
                    let entered_name = self
                        .shell
                        .screens()
                        .iter()
                        .find(|s| is_create_role_hash(s.hash))
                        .and_then(|screen| {
                            screen
                                .tree
                                .find("RoleNameEdit")
                                .or_else(|| screen.tree.find("Name"))
                                .map(|id| screen.edit_value(id))
                        });
                    if let Some(raw_name) = entered_name {
                        if let Ok(valid_name) = login.role_select.try_begin_create(&raw_name) {
                            let body_type = login.role_select.body_type();
                            match login.bishop.request_create_role(valid_name, body_type) {
                                Ok(_) => {
                                    if let Some(opened) = open_connect_info_progress(
                                        &mut self.shell,
                                        login,
                                        ConnectInfoStage::CreatingRole,
                                    ) {
                                        result.opened = Some(opened);
                                    }
                                }
                                Err(err) => {
                                    if login.bishop.has_live_link() {
                                        login.role_select.on_create_failed(&err.to_string());
                                        let msg = login.connect_info.strings().get(7).to_string();
                                        if let Some(opened) = open_connect_info_error(
                                            &mut self.shell,
                                            login,
                                            msg,
                                            ConnectReturnTarget::RoleSelect,
                                        ) {
                                            result.opened = Some(opened);
                                        }
                                    } else {
                                        return_to_login_on_disconnect(
                                            &mut self.shell,
                                            login,
                                            self.audio.as_mut(),
                                            &err.to_string(),
                                            now_ms,
                                        );
                                    }
                                }
                            }
                        }
                        if let Some(screen) = self
                            .shell
                            .screens_mut()
                            .iter_mut()
                            .find(|s| is_create_role_hash(s.hash))
                        {
                            login.role_select.sync_create_widgets(screen);
                        }
                        if let Some(screen) = self
                            .shell
                            .screens_mut()
                            .iter_mut()
                            .find(|s| is_role_select_hash(s.hash))
                        {
                            login.role_select.sync_widgets(screen);
                        }
                    }
                    result.consumed = true;
                    result.redraw = true;
                }

                if role_virtual_click && login.role_select.handle_virtual_btn_click(now_ms) {
                    role_enter = true;
                }

                if role_enter {
                    let selected_frozen = !login.role_select.is_pending_enter()
                        && !login.role_select.is_pending_delete()
                        && login
                            .role_select
                            .selected_role()
                            .is_some_and(|role| role.is_frozen());
                    if selected_frozen {
                        let _ = login.role_select.try_begin_enter();
                        let msg = login.connect_info.strings().get(41).to_string();
                        if let Some(opened) = open_connect_info_error(
                            &mut self.shell,
                            login,
                            msg,
                            ConnectReturnTarget::RoleSelect,
                        ) {
                            result.opened = Some(opened);
                        }
                    } else if let Some(name) = login.role_select.try_begin_enter() {
                        match login.bishop.request_enter_game(name) {
                            Ok(_) => {
                                if let Some(opened) = open_connect_info_progress(
                                    &mut self.shell,
                                    login,
                                    ConnectInfoStage::EnteringWorld,
                                ) {
                                    result.opened = Some(opened);
                                }
                            }
                            Err(err) => {
                                if login.bishop.has_live_link() {
                                    login.role_select.on_enter_failed(&err.to_string());
                                    let msg = login.connect_info.strings().get(2).to_string();
                                    if let Some(opened) = open_connect_info_error(
                                        &mut self.shell,
                                        login,
                                        msg,
                                        ConnectReturnTarget::RoleSelect,
                                    ) {
                                        result.opened = Some(opened);
                                    }
                                } else {
                                    return_to_login_on_disconnect(
                                        &mut self.shell,
                                        login,
                                        self.audio.as_mut(),
                                        &err.to_string(),
                                        now_ms,
                                    );
                                }
                            }
                        }
                    }
                    if let Some(screen) = self
                        .shell
                        .screens_mut()
                        .iter_mut()
                        .find(|s| is_role_select_hash(s.hash))
                    {
                        login.role_select.sync_widgets(screen);
                    }
                    result.consumed = true;
                    result.redraw = true;
                }

                sync_role_preview_target(&self.shell, login);
                if role_turn_steps > 0 {
                    login
                        .role_preview
                        .turn_left(ROLE_PREVIEW_CLICK_TURN_RAD * (role_turn_steps as f32));
                    result.consumed = true;
                    result.redraw = true;
                } else if role_turn_steps < 0 {
                    login
                        .role_preview
                        .turn_right(ROLE_PREVIEW_CLICK_TURN_RAD * ((-role_turn_steps) as f32));
                    result.consumed = true;
                    result.redraw = true;
                }
            }
            if should_return_to_realm_select {
                let (closed, opened) = self.return_to_realm_select();
                if closed.is_some() {
                    result.closed = closed;
                }
                if opened.is_some() {
                    result.opened = opened;
                }
                result.consumed = true;
                result.redraw = true;
            }
            result
        };

        let mut pending_trade_invite: Option<u32> = None;
        let mut pending_stall_inspect: Option<u32> = None;
        let mut pending_toggle_stall_manage = false;
        let mut pending_chat_script_cmds: Vec<ScriptHostCommand> = Vec::new();
        let dropdown_was_open = self
            .world
            .as_ref()
            .is_some_and(|w| w.controller.title_dropdown_open());
        self.handle_world_ui_scripts(
            &mut result,
            now_ms,
            metrics,
            &mut pending_toggle_stall_manage,
            &mut pending_trade_invite,
            &mut pending_stall_inspect,
        );
        if let Some(world) = self.world.as_mut() {
            if !had_modal && dropdown_was_open {
                if let InputEvent::MouseDown {
                    button: MouseButton::Left,
                    logical,
                    ..
                } = event
                {
                    if world.controller.title_dropdown_open() {
                        let pos = PointI::new(logical.0.round() as i32, logical.1.round() as i32);
                        let f3_is_topmost_at_pos = self
                            .shell
                            .screens()
                            .iter()
                            .rev()
                            .find(|s| {
                                self.shell.accepts_input(s.id) && s.tree.hit_test(pos).is_some()
                            })
                            .is_some_and(|s| s.hash == LEGACY_F3_FRAME_HASH);
                        if let Some(screen) = self
                            .shell
                            .screens_mut()
                            .iter_mut()
                            .find(|s| s.hash == LEGACY_F3_FRAME_HASH)
                        {
                            if !f3_is_topmost_at_pos {
                                world.controller.set_title_dropdown_open(screen, false);
                            } else if world.controller.handle_f3_tab1_title_list_click(
                                screen,
                                pos,
                                &mut world.session,
                            ) {
                                result.consumed = true;
                            }
                        }
                    }
                }
                if !world.controller.title_dropdown_open() {
                    result.redraw = true;
                }
            }
            if let Some(nick_edit_id) = self
                .shell
                .screens()
                .iter()
                .find(|s| s.hash == LEGACY_F3_FRAME_HASH)
                .and_then(|s| s.tree.find("TabPage_1_EditNickName"))
            {
                let committed_nick = result.actions.iter().find_map(|action| match action {
                    UiAction::TextCommitted { widget, text } if *widget == nick_edit_id => {
                        Some(text.clone())
                    }
                    _ => None,
                });
                if let Some(text) = committed_nick {
                    result.actions.retain(|action| {
                        !matches!(action, UiAction::TextCommitted { widget, .. } if *widget == nick_edit_id)
                    });
                    if fresh_escape {
                        if let Some(screen) = self
                            .shell
                            .screens_mut()
                            .iter_mut()
                            .find(|s| s.hash == LEGACY_F3_FRAME_HASH)
                        {
                            world
                                .controller
                                .sync_f3_tab1_edit_nickname(screen, &world.session);
                        }
                        result.redraw = true;
                    } else if is_fresh_enter || text != world.session.local_nickname().unwrap_or("")
                    {
                        let _ = world.session.set_player_nickname(&text);
                        if is_fresh_enter {
                            if let Some(screen) = self
                                .shell
                                .screens_mut()
                                .iter_mut()
                                .find(|s| s.hash == LEGACY_F3_FRAME_HASH)
                            {
                                let _ = screen.blur_edit();
                            }
                        }
                        result.redraw = true;
                    }
                }
            }
        }
        if self.world.is_some() {
            if (fresh_escape || is_fresh_enter)
                && !lock_op_ext_was_open_with_preedit
                && result.closed.is_none()
                && self
                    .shell
                    .screens()
                    .last()
                    .is_some_and(|s| s.hash == item_protection::F4_LOCK_OP_EXT_MODAL_HASH)
            {
                if let Some(world) = self.world.as_mut() {
                    let should_close = if fresh_escape {
                        true
                    } else if let Some(pkt) = item_protection::submit_item_lock_op_modal(
                        &self.shell,
                        &mut world.lock_op_ext_ui,
                    ) {
                        world
                            .session
                            .queue_client_packet(ClientPacket::ItemLockOp(Box::new(pkt)));
                        true
                    } else {
                        false
                    };
                    if should_close
                        && item_protection::close_item_lock_op_modal(
                            &mut self.shell,
                            &mut world.lock_op_ext_ui,
                        )
                    {
                        result.closed = Some(item_protection::F4_LOCK_OP_EXT_MODAL_HASH);
                    }
                    result.consumed = true;
                    result.redraw = true;
                }
            }
            if fresh_escape
                && !protect_modal_was_open_with_preedit
                && result.closed != Some(item_protection::F4_PROTECTION_MODAL_HASH)
                && self
                    .shell
                    .screens()
                    .last()
                    .is_some_and(|s| s.hash == item_protection::F4_PROTECTION_MODAL_HASH)
                && self.world.as_mut().is_some_and(|world| {
                    item_protection::close_f4_protection_modal(
                        &mut self.shell,
                        &mut world.protect_ui,
                    )
                })
            {
                result.closed = Some(item_protection::F4_PROTECTION_MODAL_HASH);
                result.consumed = true;
                result.redraw = true;
            }
            if fresh_escape && !get_string_was_open_with_preedit {
                let get_string_hash = result
                    .closed
                    .filter(|&h| npc_dialog_panel::is_get_string_hash(h))
                    .or_else(|| {
                        self.shell
                            .screens()
                            .last()
                            .map(|s| s.hash)
                            .filter(|&h| npc_dialog_panel::is_get_string_hash(h))
                    });
                if let Some(hash) = get_string_hash {
                    self.reconcile_closed_world_screen(hash);
                    result.consumed = true;
                    result.redraw = true;
                }
            }
            if fresh_escape
                && (result.closed.is_some_and(|h| {
                    npc_dialog_panel::is_npc_msg_sel_hash(h)
                        || npc_dialog_panel::is_npc_talk_info_hash(h)
                }) || (!result.consumed
                    && !self.shell.has_modal()
                    && !self.shell.has_focused_edit()
                    && self
                        .world
                        .as_ref()
                        .is_some_and(|world| world.session.npc_dialog_view().is_some())))
            {
                if let Some(closed) = self.dismiss_npc_dialog_escape_state() {
                    result.closed = Some(closed);
                }
                result.consumed = true;
                result.redraw = true;
            }
            if is_fresh_enter
                && !get_string_was_open_with_preedit
                && self
                    .shell
                    .screens()
                    .last()
                    .is_some_and(|s| npc_dialog_panel::is_get_string_hash(s.hash))
                && self
                    .world
                    .as_mut()
                    .is_some_and(|world| submit_get_string_input(&mut self.shell, world))
            {
                result.consumed = true;
                result.redraw = true;
            }
            if fresh_escape
                && !result.consumed
                && !stack_effectively_empty
                && !had_focused_edit
                && !self.shell.has_focused_edit()
                && self
                    .shell
                    .screens()
                    .last()
                    .is_some_and(|s| is_persistent_world_hud(s.hash))
            {
                if let Some(id) = self
                    .shell
                    .screens()
                    .iter()
                    .rev()
                    .take_while(|s| self.shell.accepts_input(s.id))
                    .find(|s| s.closable)
                    .map(|s| s.id)
                {
                    result.closed = self.shell.close(id);
                    result.consumed = true;
                    result.redraw = true;
                }
            }
            if let Some(hash) = result.closed.filter(|h| {
                matches!(
                    *h,
                    crate::world_map::LEGACY_REGIONAL_MAP_HASH
                        | crate::world_map::LEGACY_WORLD_MAP_HASH
                        | crate::world_map::LEGACY_INPUT_POS_HASH
                        | chat::LEGACY_FACE_SELECTOR_HASH
                ) || ib_shop::is_ib_frame_hash(*h)
                    || ib_shop::is_ib_child_pad_hash(*h)
            }) {
                self.reconcile_closed_world_screen(hash);
            }
        }
        if let Some(world) = self.world.as_mut() {
            if !had_modal && chat_edit_was_focused && !chat_edit_was_composing {
                if is_fresh_enter {
                    if let Some((screen_idx, edit_id)) = find_chat_edit(&self.shell) {
                        let committed_text =
                            result.actions.iter().find_map(|action| match action {
                                UiAction::TextCommitted { widget, text } if *widget == edit_id => {
                                    Some(text.clone())
                                }
                                _ => None,
                            });
                        result.actions.retain(|action| {
                            !matches!(action, UiAction::TextCommitted { widget, .. } if *widget == edit_id)
                        });
                        if let Some(raw_text) = committed_text {
                            pending_chat_script_cmds = submit_chat_text(
                                &mut self.shell,
                                world,
                                self.game_transport.is_connected(),
                                screen_idx,
                                edit_id,
                                raw_text,
                                now_ms,
                            );
                            result.consumed = true;
                            result.redraw = true;
                        }
                    }
                } else if !modifiers.alt && !modifiers.super_key {
                    if let InputEvent::KeyDown {
                        code: code @ (KeyCode::ArrowUp | KeyCode::ArrowDown),
                        ..
                    } = event
                    {
                        let delta = if *code == KeyCode::ArrowUp { -1 } else { 1 };
                        if modifiers.control {
                            if apply_chat_cycle(
                                &mut self.shell,
                                self.pak_source.as_ref(),
                                world,
                                delta,
                                now_ms,
                            ) {
                                result.consumed = true;
                                result.redraw = true;
                            }
                        } else if let Some(recalled) =
                            world.chat_ui.step_recall(delta).map(str::to_string)
                        {
                            if let Some((screen_idx, edit_id)) = find_chat_edit(&self.shell) {
                                self.shell.screens_mut()[screen_idx]
                                    .set_edit_text(edit_id, &recalled);
                                result.consumed = true;
                                result.redraw = true;
                            }
                        }
                    }
                }
            }
        }

        if !pending_chat_script_cmds.is_empty() {
            self.apply_script_commands(pending_chat_script_cmds, &mut result, now_ms);
        }
        self.drain_shortcut_runtime_outputs();

        let mut pending_mouse_shortcut_cmds: Vec<ScriptHostCommand> = Vec::new();
        if let Some(world) = self.world.as_mut() {
            let vfs = Self::resolve_world_vfs(
                self.world_vfs_override.as_ref(),
                self.world_bootstrap.as_ref(),
            );
            let mut parity_ctx = ParityModuleCtx {
                shell: &mut self.shell,
                session: &mut world.session,
                pak_source: self.pak_source.as_ref(),
                vfs,
                audio: self.audio.as_ref(),
                last_cursor: self.last_cursor,
                now_ms,
            };
            if world.parity.on_input(event, &mut parity_ctx, &mut result) {
                result.consumed = true;
                result.redraw = true;
            }
        }

        if self.world.is_some()
            && !result.consumed
            && !had_modal
            && !had_focused_edit
            && !self.shell.has_modal()
            && !self.shell.has_focused_edit()
        {
            if let InputEvent::KeyDown {
                code,
                is_repeat: false,
            } = event
            {
                if *code != KeyCode::Escape {
                    if let Some(sk) = key_event_to_shortcut(*code, modifiers) {
                        let cmds = match self.world.as_mut().unwrap().shortcuts.trigger_key(sk) {
                            Ok(cmds) => cmds,
                            Err(err) => {
                                tracing::warn!(
                                    error = %err,
                                    key = ?code,
                                    "shortcut Lua execution failed"
                                );
                                Vec::new()
                            }
                        };
                        if !cmds.is_empty() {
                            result.consumed = true;
                            result.redraw = true;
                            self.apply_script_commands(cmds, &mut result, now_ms);
                        }
                        self.drain_shortcut_runtime_outputs();
                    }
                }
            }
        }

        if let Some(world) = self.world.as_mut() {
            if self.shell.has_modal() {
                let _ = clear_pending_skill_drag(&mut self.shell, &mut world.skill_ui);
                let _ = close_skill_level_picker(&mut self.shell, &mut world.skill_ui);
                world.skill_ui.hovered_book_appendix = None;
            }
            if result.closed == Some(skill_screen::LEGACY_SELECT_SKILL_LEVEL_HASH) {
                world.skill_ui.level_picker = None;
                world.skill_ui.hovered_skill = None;
            }
            if result.closed.is_some_and(skill_screen::is_f5_skills_hash)
                || result.opened.is_some_and(skill_screen::is_f5_skills_hash)
            {
                world.skill_ui.scroll_offset = 0;
                world.skill_ui.learn_mode = false;
                world.skill_ui.live_skill_page = 0;
                world.skill_ui.book_scroll_offset = [0, 0];
                world.skill_ui.hovered_book_appendix = None;
                let _ = close_skill_level_picker(&mut self.shell, &mut world.skill_ui);
                skill_screen::sync_legacy_f5_book_widgets(
                    &mut self.shell,
                    &world.session,
                    &mut world.skill_ui,
                    Some(metrics),
                );
            }
            if matches!(
                event,
                InputEvent::MouseDown { .. }
                    | InputEvent::MouseMove { .. }
                    | InputEvent::MouseUp { .. }
            ) && skill_screen::sync_book_scroll_from_scrollbar(
                &mut self.shell,
                &world.session,
                &mut world.skill_ui,
                metrics,
            ) {
                result.redraw = true;
            }
            if result.closed.is_some_and(quest_log::is_quest_log_hash)
                || result.opened.is_some_and(quest_log::is_quest_log_hash)
            {
                world.quest_ui = quest_log::QuestLogUiState::default();
            } else if result.closed == Some(quest_log::LEGACY_TASK_CANCEL_HASH) {
                world.quest_ui.pending_cancel_task_id = None;
            }
            if result.closed.is_some_and(party::is_party_panel_hash)
                || result.opened.is_some_and(party::is_party_panel_hash)
            {
                world.party_ui = party::PartyUiState::default();
            }
            if !result.consumed
                && !had_modal
                && !had_focused_edit
                && !self.shell.has_modal()
                && !self.shell.has_focused_edit()
                && modifiers.alt
                && !modifiers.control
                && !modifiers.super_key
                && matches!(
                    event,
                    InputEvent::KeyDown {
                        code: KeyCode::KeyT,
                        is_repeat: false,
                    }
                )
            {
                let _ = toggle_guild_panel_inner(
                    &mut self.shell,
                    self.pak_source.as_ref(),
                    world,
                    &mut result,
                );
                if result.opened.is_some_and(guild::is_guild_panel_hash) {
                    maybe_trigger_initial_guild_sync(world, self.game_transport.is_connected());
                }
                result.consumed = true;
                result.redraw = true;
            }
            if result.closed.is_some_and(guild::is_guild_panel_hash)
                || result.opened.is_some_and(guild::is_guild_panel_hash)
            {
                world.guild_ui.reset_panel_state();
            }
            if result.closed.is_some_and(trade::is_trade_panel_hash) {
                let closed_hash = result.closed.unwrap();
                if self.game_transport.is_connected() {
                    let _ = world.session.trade_cancel();
                    world.trade_ui = trade::TradeUiState::default();
                } else {
                    world.trade_ui = trade::TradeUiState::default();
                    world.trade_ui.dismissed_screen_hash = Some(closed_hash);
                }
            }
            if result.closed.is_some_and(trade::is_trade_invite_hash) {
                let closed_hash = result.closed.unwrap();
                if self.game_transport.is_connected() {
                    let _ = world.session.reply_trade(false);
                    world.trade_ui = trade::TradeUiState::default();
                } else {
                    world.trade_ui = trade::TradeUiState::default();
                    world.trade_ui.dismissed_screen_hash = Some(closed_hash);
                }
            }
            if result.closed.is_some_and(stall::is_stall_price_modal_hash) {
                world.stall_ui.mark_price_target_item_id = None;
                world.stall_ui.mark_price_draft_copper = 0;
                world.stall_ui.price_modal_edits_synced = None;
                world.stall_ui.status_banner = None;
            }
            if result.closed == Some(skill_screen::F5_INFO_HASH) {
                world.skill_ui.info_target = None;
            }
            if result.closed.is_some_and(skill_screen::is_f5_skills_hash) {
                let _ = close_screen_by_hash(&mut self.shell, skill_screen::F5_INFO_HASH);
                let _ =
                    close_screen_by_hash(&mut self.shell, skill_screen::LEGACY_BOOK_APPENDIX_HASH);
                world.skill_ui.info_target = None;
                let _ = close_skill_level_picker(&mut self.shell, &mut world.skill_ui);
            }
            if result.closed.is_some_and(stall::is_stall_buy_confirm_hash) {
                world.stall_ui.buy_confirm_item_id = None;
                world.stall_ui.buy_confirm_price_copper = 0;
                world.stall_ui.status_banner = None;
            }
            if result.closed.is_some_and(stall::is_stall_buy_hash) {
                let _ = close_screen_by_hash(&mut self.shell, stall::LEGACY_STALL_BUY_CONFIRM_HASH);
                let _ = close_screen_by_hash(&mut self.shell, stall::STALL_BUY_CONFIRM_MODAL_HASH);
                world.session.stall_close_buyer();
                world.stall_ui.buy_confirm_item_id = None;
                world.stall_ui.buy_confirm_price_copper = 0;
                world.stall_ui.status_banner = None;
            }
            if result.closed.is_some_and(stall::is_stall_manage_hash) {
                let _ = close_screen_by_hash(&mut self.shell, stall::LEGACY_STALL_PRICE_MODAL_HASH);
                let _ = close_screen_by_hash(&mut self.shell, stall::STALL_PRICE_MODAL_HASH);
                world.session.stall_close_manage();
                world.stall_ui.mark_price_target_item_id = None;
                world.stall_ui.mark_price_draft_copper = 0;
                world.stall_ui.price_modal_edits_synced = None;
                world.stall_ui.status_banner = None;
            }
            if result
                .closed
                .is_some_and(storage::is_storage_silver_modal_hash)
            {
                world.storage_ui.silver_modal_mode = None;
                world.storage_ui.silver_draft_copper = 0;
                world.storage_ui.modal_status_banner = None;
            }
            if result
                .closed
                .is_some_and(storage::is_storage_password_modal_hash)
            {
                world.storage_ui.modal_status_banner = None;
            }
            if result.closed == Some(storage::STORAGE_SEPARATE_MODAL_HASH) {
                world.storage_ui.pending_separate = None;
            }
            if result.closed.is_some_and(storage::is_storage_panel_hash) {
                close_all_storage_modals(&mut self.shell);
                world.session.close_storage_local();
                world.storage_ui.reset_closed();
            }
            if result.closed.is_some_and(shop::is_shop_buy_modal_hash) {
                world.shop_ui.pending_buy = None;
                world.shop_ui.modal_status_banner = None;
            }
            if result.closed.is_some_and(shop::is_shop_sell_modal_hash) {
                world.shop_ui.pending_sell = None;
                world.shop_ui.modal_status_banner = None;
            }
            if result.closed.is_some_and(shop::is_shop_repair_modal_hash) {
                world.shop_ui.pending_repair = None;
                world.shop_ui.pending_repair_cost_copper = None;
                world.shop_ui.modal_status_banner = None;
            }
            if result.closed == Some(item_protection::F4_LOCK_OP_EXT_MODAL_HASH)
                || result.closed.is_some_and(is_f4_primary_hash)
            {
                item_protection::close_item_lock_op_modal(
                    &mut self.shell,
                    &mut world.lock_op_ext_ui,
                );
            }
            if result.closed == Some(item_protection::F4_PROTECTION_MODAL_HASH) {
                let _ = item_protection::close_f4_protection_modal(
                    &mut self.shell,
                    &mut world.protect_ui,
                );
            }
            if result.closed.is_some_and(is_f4_primary_hash) {
                let _ = close_screen_by_hash(&mut self.shell, LEGACY_F4_EXT_BAG_HASH);
                let _ = close_screen_by_hash(&mut self.shell, F4_SORT_CONFIRM_MODAL_HASH);
                let _ = close_screen_by_hash(&mut self.shell, LEGACY_PROMPT_HASH);
                let _ =
                    item_protection::close_f4_protection_ui(&mut self.shell, &mut world.protect_ui);
            }
            if result.closed.is_some_and(shop::is_shop_panel_hash)
                || (result.closed.is_some_and(is_f4_primary_hash)
                    && world.session.merchant_shop_view().is_open)
            {
                close_shop_with_f4(&mut self.shell, world);
            }
            if result
                .closed
                .is_some_and(equip_shop_panel::is_equip_shop_hash)
            {
                world.session.close_equip_shop_local();
                world.equip_shop_ui.reset_selection();
                world.equip_shop_ui.prev_is_open = false;
                world.equip_shop_ui.prev_shop_id = None;
            }
            if result
                .closed
                .is_some_and(offline_trade_panel::is_offline_trade_hash)
            {
                world.session.offline_trade_reset_local();
                world.offline_trade_ui.reset();
            }
            if let InputEvent::MouseWheel { delta_y, .. } = event {
                let f5_scrolled = skill_screen::handle_f5_scroll(
                    &self.shell,
                    &world.session,
                    self.last_cursor,
                    *delta_y,
                    &mut world.skill_ui,
                    metrics,
                );
                if f5_scrolled {
                    skill_screen::sync_legacy_f5_book_widgets(
                        &mut self.shell,
                        &world.session,
                        &mut world.skill_ui,
                        Some(metrics),
                    );
                }
                if (npc_dialog_panel::msg_sel_contains(&self.shell, self.last_cursor)
                    && npc_dialog_panel::apply_msg_sel_scroll(
                        &self.shell,
                        &mut world.session,
                        metrics,
                        npc_dialog_panel::MsgSelScroll::By(if *delta_y > 0.0 { -1 } else { 1 }),
                    ))
                    || f5_scrolled
                {
                    result.consumed = true;
                    result.redraw = true;
                } else {
                    let quest_view = world.session.quest_log_view();
                    if quest_log::handle_quest_log_scroll(
                        &self.shell,
                        &quest_view,
                        self.last_cursor,
                        *delta_y,
                        &mut world.quest_ui.scroll_offset,
                    ) {
                        result.consumed = true;
                        result.redraw = true;
                    } else {
                        let chat_view = world.session.chat_view();
                        if chat::handle_chat_scroll(
                            &self.shell,
                            &chat_view,
                            world.chat_ui.active_tab,
                            self.last_cursor,
                            *delta_y,
                            &mut world.chat_ui.scroll_offset,
                            world.chat_ui.status_banner.is_some(),
                        ) {
                            result.consumed = true;
                            result.redraw = true;
                        } else {
                            let guild_view = world.session.guild_view();
                            if guild::handle_guild_scroll(
                                &self.shell,
                                &guild_view,
                                self.last_cursor,
                                *delta_y,
                                &mut world.guild_ui,
                            ) {
                                result.consumed = true;
                                result.redraw = true;
                            } else {
                                let party_view = world.session.party_view();
                                if party::handle_party_scroll(
                                    &self.shell,
                                    &party_view,
                                    self.last_cursor,
                                    *delta_y,
                                    &mut world.party_ui,
                                ) {
                                    result.consumed = true;
                                    result.redraw = true;
                                } else if !result.consumed
                                    && !had_modal
                                    && !self.shell.has_modal()
                                    && !is_pointer_blocked_by_synthetic_map(
                                        &self.shell,
                                        world,
                                        self.last_cursor,
                                    )
                                    && world.player_menu.is_none()
                                    && !self.shell.is_input_consumed_at(self.last_cursor)
                                {
                                    let prev_zoom = world.camera.zoom;
                                    if *delta_y > 0.0 {
                                        world
                                            .map_runtime
                                            .camera_controller_mut()
                                            .zoom_in(&mut world.camera, WORLD_CAMERA_ZOOM_STEP);
                                        result.consumed = true;
                                    } else if *delta_y < 0.0 {
                                        world
                                            .map_runtime
                                            .camera_controller_mut()
                                            .zoom_out(&mut world.camera, WORLD_CAMERA_ZOOM_STEP);
                                        result.consumed = true;
                                    }
                                    if world.camera.zoom != prev_zoom {
                                        result.redraw = true;
                                    }
                                }
                            }
                        }
                    }
                }
            }

            if matches!(event, InputEvent::WindowFocusChanged(false)) {
                world.chat_ui.active_item_link_tooltip = None;
                world.panel_item_tooltips.hide();
                world.world_map_tooltips.hide();
                world.left_world_move_held = false;
                world.hovered_world_target = None;
                world.skill_ui.hovered_skill = None;
                world.skill_ui.hovered_book_appendix = None;
            }
            if matches!(
                event,
                InputEvent::MouseDown { .. }
                    | InputEvent::MouseUp { .. }
                    | InputEvent::KeyDown { .. }
            ) {
                world.panel_item_tooltips.hide();
                world.world_map_tooltips.hide();
            }
            if matches!(event, InputEvent::WindowFocusChanged(false))
                || result.closed.is_some_and(skill_screen::is_f5_skills_hash)
                || !self
                    .shell
                    .screens()
                    .iter()
                    .any(|screen| skill_screen::is_f5_skills_hash(screen.hash))
            {
                let _ = clear_pending_skill_drag(&mut self.shell, &mut world.skill_ui);
                let _ = close_skill_level_picker(&mut self.shell, &mut world.skill_ui);
            }
            if matches!(
                event,
                InputEvent::WindowFocusChanged(false) | InputEvent::MouseDown { .. }
            ) || result.closed.is_some_and(storage::is_storage_panel_hash)
                || !self
                    .shell
                    .screens()
                    .iter()
                    .any(|screen| storage::is_storage_panel_hash(screen.hash))
            {
                world.storage_ui.pending_drag = None;
            }

            match event {
                InputEvent::MouseDown {
                    button: MouseButton::Left,
                    logical,
                } => {
                    world.left_world_move_held = false;
                    world.storage_ui.pending_drag = None;
                    if clear_pending_skill_drag(&mut self.shell, &mut world.skill_ui) {
                        result.redraw = true;
                    }
                    if world.chat_ui.active_item_link_tooltip.take().is_some() {
                        result.redraw = true;
                    }
                    let pointer = PointI::from(*logical);
                    // Capture topmost hit screen before earlier panel/modal handlers can close it.
                    let initial_topmost_hit_screen_hash = self
                        .shell
                        .screens()
                        .iter()
                        .rev()
                        .take_while(|s| self.shell.accepts_input(s.id))
                        .find(|s| s.tree.hit_test(pointer).is_some())
                        .map(|s| s.hash);
                    let has_legacy_minimap = has_legacy_minimap_ui(&self.shell);
                    let over_map_button = !has_legacy_minimap
                        && crate::minimap::map_button_rect(&world.session, self.shell.viewport())
                            .is_some_and(|rect| rect.contains(pointer));
                    if over_map_button
                        && !result.consumed
                        && !had_modal
                        && !had_focused_edit
                        && !self.shell.has_modal()
                        && !self.shell.has_focused_edit()
                        && !self.shell.is_input_consumed_at(pointer)
                    {
                        world.world_map.toggle();
                        world.hovered_world_target = None;
                        result.consumed = true;
                        result.redraw = true;
                        return result;
                    }
                    if let Some(local_dw_id) = skill_screen::local_player_dw_id(&world.session) {
                        if let Some((f5_screen_id, skill_id)) = skill_screen::hit_f5_learn(
                            &self.shell,
                            &world.session,
                            self.last_cursor,
                            world.skill_ui.scroll_offset,
                            world.skill_ui.learn_mode,
                            world.skill_ui.active_tab,
                        ) {
                            if let Some(screen) = self
                                .shell
                                .screens_mut()
                                .iter_mut()
                                .find(|screen| screen.id == f5_screen_id)
                            {
                                screen.tree.cancel_drag_and_capture();
                            }
                            world.hovered_world_target = None;
                            let _ = world.session.request_learn_skill(skill_id);
                            result.consumed = true;
                            result.redraw = true;
                            return result;
                        }
                        if let Some((f5_screen_id, skill_id)) = skill_screen::hit_f5_info(
                            &self.shell,
                            &world.session,
                            self.last_cursor,
                            world.skill_ui.scroll_offset,
                            world.skill_ui.active_tab,
                        ) {
                            if let Some(screen) = self
                                .shell
                                .screens_mut()
                                .iter_mut()
                                .find(|screen| screen.id == f5_screen_id)
                            {
                                screen.tree.cancel_drag_and_capture();
                            }
                            if self.shell.open_full(skill_screen::F5_INFO_HASH, true, true) {
                                world.hovered_world_target = None;
                                world.skill_ui.hovered_skill = None;
                                world.skill_ui.info_target = Some((local_dw_id, skill_id));
                                result.opened = Some(skill_screen::F5_INFO_HASH);
                                result.consumed = true;
                                result.redraw = true;
                                return result;
                            }
                        }
                        if let Some(hit) = skill_screen::hit_legacy_f5_active_skill(
                            &self.shell,
                            &world.session,
                            self.last_cursor,
                            world.skill_ui.learn_mode,
                            world.skill_ui.active_tab,
                        ) {
                            if let Some(screen) = self
                                .shell
                                .screens_mut()
                                .iter_mut()
                                .find(|screen| screen.id == hit.screen_id)
                            {
                                screen.tree.cancel_drag_and_capture();
                            }
                            if hit.skill_id == 20 {
                                let _ =
                                    close_skill_level_picker(&mut self.shell, &mut world.skill_ui);
                                world.skill_ui.pending_drag =
                                    Some(skill_screen::PendingSkillDrag {
                                        screen_id: hit.screen_id,
                                        local_dw_id,
                                        skill_id: 20,
                                        chosen_level: hit.learned_level,
                                        start: self.last_cursor,
                                        sticky: true,
                                    });
                            } else {
                                let max_level = hit.learned_level.min(20);
                                let _ =
                                    close_skill_level_picker(&mut self.shell, &mut world.skill_ui);
                                world.skill_ui.selector.active = None;
                                if self
                                    .shell
                                    .loader()
                                    .by_hash(skill_screen::LEGACY_SELECT_SKILL_LEVEL_HASH)
                                    .is_none()
                                {
                                    if let Some(doc) = self
                                        .legacy_f5_assets
                                        .as_ref()
                                        .and_then(|a| a.select_skill_level.as_ref())
                                    {
                                        self.shell.loader_mut().upsert(doc.clone());
                                    }
                                }
                                if self
                                    .shell
                                    .open(skill_screen::LEGACY_SELECT_SKILL_LEVEL_HASH)
                                {
                                    world.skill_ui.level_picker =
                                        Some(skill_screen::SkillLevelPickerState {
                                            skill_id: hit.skill_id,
                                            max_level,
                                        });
                                    if let Some(picker_screen) =
                                        self.shell.screens_mut().iter_mut().find(|s| {
                                            s.hash == skill_screen::LEGACY_SELECT_SKILL_LEVEL_HASH
                                        })
                                    {
                                        let pak_source = self.pak_source.as_ref();
                                        skill_screen::bind_legacy_select_skill_level_widgets(
                                            picker_screen,
                                            max_level,
                                            |hash| sprite_exists_in_pak(pak_source, hash),
                                        );
                                    }
                                } else {
                                    world.skill_ui.pending_drag =
                                        Some(skill_screen::PendingSkillDrag {
                                            screen_id: hit.screen_id,
                                            local_dw_id,
                                            skill_id: hit.skill_id,
                                            chosen_level: hit.learned_level,
                                            start: self.last_cursor,
                                            sticky: true,
                                        });
                                }
                            }
                            result.consumed = true;
                            result.redraw = true;
                        } else if let Some((screen_id, skill_id)) = skill_screen::hit_f5_skill_row(
                            &self.shell,
                            &world.session,
                            self.last_cursor,
                            world.skill_ui.scroll_offset,
                            world.skill_ui.learn_mode,
                        ) {
                            world.skill_ui.pending_drag = Some(skill_screen::PendingSkillDrag {
                                screen_id,
                                local_dw_id,
                                skill_id,
                                chosen_level: 0,
                                start: self.last_cursor,
                                sticky: false,
                            });
                            result.consumed = true;
                        } else if world.skill_ui.level_picker.is_some() {
                            let _ = self
                                .shell
                                .open(skill_screen::LEGACY_SELECT_SKILL_LEVEL_HASH);
                        }
                    }
                    if world.skill_ui.pending_drag.is_none()
                        && world.skill_ui.level_picker.is_none()
                    {
                        let quest_view = world.session.quest_log_view();
                        let (quest_row_hit, quest_detail_hit) =
                            if world.quest_ui.show_acceptable_tab {
                                (None, None)
                            } else {
                                (
                                    quest_log::hit_quest_row(
                                        &self.shell,
                                        &quest_view,
                                        self.last_cursor,
                                        world.quest_ui.scroll_offset,
                                    ),
                                    quest_log::hit_quest_detail_action(
                                        &self.shell,
                                        &quest_view,
                                        &world.quest_ui,
                                        self.last_cursor,
                                    ),
                                )
                            };
                        if let Some(selected) = quest_row_hit {
                            if world.quest_ui.selected != Some(selected) {
                                world.quest_ui.selected = Some(selected);
                                world.quest_ui.reset_detail_scroll();
                            }
                            result.consumed = true;
                            result.redraw = true;
                        } else if let Some((quest_screen_id, action)) = quest_detail_hit {
                            if let Some(screen) = self
                                .shell
                                .screens_mut()
                                .iter_mut()
                                .find(|screen| screen.id == quest_screen_id)
                            {
                                screen.tree.cancel_drag_and_capture();
                            }
                            match action {
                                quest_log::QuestDetailAction::NavigateActionPoint(point) => {
                                    let _ = world.session.navigate_to_quest_action_point(&point);
                                    result.consumed = true;
                                    result.redraw = true;
                                }
                                quest_log::QuestDetailAction::OpenCancelModal(task_id) => {
                                    if !self.shell.has_modal()
                                        && self.shell.open_modal(quest_log::LEGACY_TASK_CANCEL_HASH)
                                    {
                                        let quest_title = quest_view
                                            .entries
                                            .iter()
                                            .find(|e| {
                                                e.family == jx2_quest::QuestFamily::GTask
                                                    && (e.quest_id & 0x3ff) as u16 == task_id
                                            })
                                            .map(|e| e.title.as_str());
                                        if let Some(screen) =
                                            self.shell.screens_mut().iter_mut().rev().find(|s| {
                                                s.hash == quest_log::LEGACY_TASK_CANCEL_HASH
                                            })
                                        {
                                            let pak_source = self.pak_source.as_ref();
                                            quest_log::bind_legacy_task_cancel_widgets(
                                                screen,
                                                quest_title,
                                                |hash| sprite_exists_in_pak(pak_source, hash),
                                            );
                                        }
                                        world.quest_ui.pending_cancel_task_id = Some(task_id);
                                        world.skill_ui.hovered_skill = None;
                                        result.opened = Some(quest_log::LEGACY_TASK_CANCEL_HASH);
                                        result.consumed = true;
                                        result.redraw = true;
                                    }
                                }
                            }
                        } else {
                            let chat_view = world.session.chat_view();
                            let chat_msg_hit = chat::hit_chat_message_interaction(
                                &self.shell,
                                &chat_view,
                                &world.chat_ui,
                                self.last_cursor,
                                metrics,
                            )
                            .filter(|hit| {
                                matches!(hit, chat::ChatLogHit::ItemLink { .. })
                                    || (modifiers.control
                                        && matches!(hit, chat::ChatLogHit::Sender(_)))
                            });
                            if let Some(action) = chat::handle_face_selector_click(
                                &self.shell,
                                self.last_cursor,
                                world.session.emote_catalog(),
                                &mut world.chat_ui,
                            )
                            .or_else(|| {
                                chat::handle_gesture_popup_click(
                                    &self.shell,
                                    self.last_cursor,
                                    world.session.emote_catalog(),
                                    &mut world.chat_ui,
                                )
                            }) {
                                apply_chat_button_action(
                                    &mut self.shell,
                                    self.pak_source.as_ref(),
                                    world,
                                    now_ms,
                                    action,
                                    &mut result,
                                );
                            } else if let Some(channel_id) = chat::hit_channel_tab(
                                &self.shell,
                                &chat_view,
                                self.last_cursor,
                                metrics,
                            ) {
                                world.chat_ui.active_channel_id = Some(channel_id);
                                world.chat_ui.cycle_whisper_index = None;
                                clear_untouched_cycled_whisper_prefix(
                                    &mut self.shell,
                                    &mut world.chat_ui,
                                );
                                world.chat_ui.status_banner = None;
                                result.consumed = true;
                                result.redraw = true;
                            } else if let Some(hit) = chat_msg_hit {
                                match hit {
                                    chat::ChatLogHit::ItemLink {
                                        genre,
                                        detail,
                                        particular,
                                    } => {
                                        if let (Ok(g), Ok(d)) =
                                            (u8::try_from(genre), u8::try_from(detail))
                                        {
                                            let key = jx2_item::ItemKey {
                                                genre: g,
                                                detail: d,
                                                particular,
                                            };
                                            if let Some(catalog) = world.session.item_catalog() {
                                                if let Some(tpl) = catalog.get(key) {
                                                    let lines = jx2_ui::build_item_tooltip_lines(
                                                        &jx2_ui::ItemTooltipInput {
                                                            key,
                                                            template: Some(tpl),
                                                            instance: None,
                                                            equipped: false,
                                                            tables: None,
                                                            item_catalog: Some(catalog),
                                                            book_appendices: world
                                                                .session
                                                                .book_appendix_catalog(),
                                                            player: None,
                                                            permission_ctx: None,
                                                            skill_name: None,
                                                            panel_price: None,
                                                            book_affinity_bonus: None,
                                                            enhance_catalog: world
                                                                .session
                                                                .enhance_catalog(),
                                                        },
                                                    );
                                                    world.chat_ui.active_item_link_tooltip =
                                                        Some((self.last_cursor, lines));
                                                }
                                            }
                                        }
                                        result.consumed = true;
                                        result.redraw = true;
                                    }
                                    chat::ChatLogHit::Sender(sender) => {
                                        if prefill_chat_input(
                                            &mut self.shell,
                                            self.pak_source.as_ref(),
                                            now_ms,
                                            &format!("/{sender} "),
                                        ) {
                                            result.consumed = true;
                                            result.redraw = true;
                                        }
                                    }
                                }
                            } else if let Some(outcome) = {
                                let seller_view = world.session.seller_stall_view();
                                let buyer_view = world.session.buyer_stall_view();
                                stall::handle_stall_click(
                                    &self.shell,
                                    &seller_view,
                                    &buyer_view,
                                    self.last_cursor,
                                    &mut world.stall_ui,
                                )
                            } {
                                match outcome {
                                    stall::StallClickOutcome::Consumed => {}
                                    stall::StallClickOutcome::SetBanner(banner) => {
                                        if !self.game_transport.is_connected() {
                                            world.stall_ui.status_banner = Some(
                                                stall::format_stall_error(StallError::Disconnected),
                                            );
                                        } else {
                                            match world.session.stall_set_banner(&banner) {
                                                Ok(_) => world.stall_ui.status_banner = None,
                                                Err(err) => {
                                                    world.stall_ui.status_banner =
                                                        Some(stall::format_stall_error(err));
                                                }
                                            }
                                        }
                                    }
                                    stall::StallClickOutcome::SetBannerAndOpenStall(banner) => {
                                        if !self.game_transport.is_connected() {
                                            world.stall_ui.status_banner = Some(
                                                stall::format_stall_error(StallError::Disconnected),
                                            );
                                        } else {
                                            match world
                                                .session
                                                .stall_set_banner(&banner)
                                                .and_then(|_| world.session.stall_open())
                                            {
                                                Ok(_) => world.stall_ui.status_banner = None,
                                                Err(err) => {
                                                    world.stall_ui.status_banner =
                                                        Some(stall::format_stall_error(err));
                                                }
                                            }
                                        }
                                    }
                                    stall::StallClickOutcome::OpenPriceModal {
                                        item_id,
                                        price_copper,
                                    } => {
                                        if world.session.seller_stall_view().stage
                                            != SellerStallStage::Stalling
                                        {
                                            world.stall_ui.mark_price_target_item_id =
                                                Some(item_id);
                                            world.stall_ui.mark_price_draft_copper = price_copper;
                                            world.stall_ui.price_modal_edits_synced = None;
                                            world.stall_ui.status_banner = None;
                                            let _ = open_preferred_world_screen(
                                                &mut self.shell,
                                                self.pak_source.as_ref(),
                                                self.audio.as_ref(),
                                                stall::LEGACY_STALL_PRICE_MODAL_HASH,
                                                stall::STALL_PRICE_MODAL_HASH,
                                                true,
                                            );
                                            let seller_view = world.session.seller_stall_view();
                                            let buyer_view = world.session.buyer_stall_view();
                                            stall::sync_legacy_stall_widgets(
                                                &mut self.shell,
                                                &seller_view,
                                                &buyer_view,
                                                &mut world.stall_ui,
                                            );
                                        }
                                    }
                                    stall::StallClickOutcome::ConfirmMarkPrice {
                                        item_id,
                                        price_copper,
                                    } => {
                                        if !self.game_transport.is_connected() {
                                            world.stall_ui.status_banner = Some(
                                                stall::format_stall_error(StallError::Disconnected),
                                            );
                                        } else {
                                            match world
                                                .session
                                                .stall_mark_prices(&[(item_id, price_copper)])
                                            {
                                                Ok(_) => {
                                                    world.stall_ui.mark_price_target_item_id = None;
                                                    world.stall_ui.mark_price_draft_copper = 0;
                                                    world.stall_ui.price_modal_edits_synced = None;
                                                    world.stall_ui.status_banner = None;
                                                    let _ = close_screen_by_hash(
                                                        &mut self.shell,
                                                        stall::LEGACY_STALL_PRICE_MODAL_HASH,
                                                    );
                                                    let _ = close_screen_by_hash(
                                                        &mut self.shell,
                                                        stall::STALL_PRICE_MODAL_HASH,
                                                    );
                                                }
                                                Err(err) => {
                                                    world.stall_ui.status_banner =
                                                        Some(stall::format_stall_error(err));
                                                }
                                            }
                                        }
                                    }
                                    stall::StallClickOutcome::CancelPriceModal => {
                                        world.stall_ui.mark_price_target_item_id = None;
                                        world.stall_ui.mark_price_draft_copper = 0;
                                        world.stall_ui.price_modal_edits_synced = None;
                                        world.stall_ui.status_banner = None;
                                        let _ = close_screen_by_hash(
                                            &mut self.shell,
                                            stall::LEGACY_STALL_PRICE_MODAL_HASH,
                                        );
                                        let _ = close_screen_by_hash(
                                            &mut self.shell,
                                            stall::STALL_PRICE_MODAL_HASH,
                                        );
                                    }
                                    stall::StallClickOutcome::OpenStall => {
                                        if !self.game_transport.is_connected() {
                                            world.stall_ui.status_banner = Some(
                                                stall::format_stall_error(StallError::Disconnected),
                                            );
                                        } else {
                                            match world.session.stall_open() {
                                                Ok(_) => world.stall_ui.status_banner = None,
                                                Err(err) => {
                                                    world.stall_ui.status_banner =
                                                        Some(stall::format_stall_error(err));
                                                }
                                            }
                                        }
                                    }
                                    stall::StallClickOutcome::CloseStall => {
                                        if !self.game_transport.is_connected() {
                                            world.stall_ui.status_banner = Some(
                                                stall::format_stall_error(StallError::Disconnected),
                                            );
                                        } else {
                                            match world.session.stall_close() {
                                                Ok(_) => world.stall_ui.status_banner = None,
                                                Err(err) => {
                                                    world.stall_ui.status_banner =
                                                        Some(stall::format_stall_error(err));
                                                }
                                            }
                                        }
                                    }
                                    stall::StallClickOutcome::CloseManagePanel => {
                                        let _ = close_screen_by_hash(
                                            &mut self.shell,
                                            stall::LEGACY_STALL_PRICE_MODAL_HASH,
                                        );
                                        let _ = close_screen_by_hash(
                                            &mut self.shell,
                                            stall::STALL_PRICE_MODAL_HASH,
                                        );
                                        let _ = close_screen_by_hash(
                                            &mut self.shell,
                                            stall::LEGACY_STALL_MANAGE_PANEL_HASH,
                                        );
                                        let _ = close_screen_by_hash(
                                            &mut self.shell,
                                            stall::STALL_MANAGE_PANEL_HASH,
                                        );
                                        world.session.stall_close_manage();
                                        world.stall_ui.mark_price_target_item_id = None;
                                        world.stall_ui.mark_price_draft_copper = 0;
                                        world.stall_ui.price_modal_edits_synced = None;
                                        world.stall_ui.status_banner = None;
                                    }
                                    stall::StallClickOutcome::OpenBuyConfirm {
                                        item_id,
                                        price_copper,
                                    } => {
                                        world.stall_ui.buy_confirm_item_id = Some(item_id);
                                        world.stall_ui.buy_confirm_price_copper = price_copper;
                                        world.stall_ui.status_banner = None;
                                        let _ = open_preferred_world_screen(
                                            &mut self.shell,
                                            self.pak_source.as_ref(),
                                            self.audio.as_ref(),
                                            stall::LEGACY_STALL_BUY_CONFIRM_HASH,
                                            stall::STALL_BUY_CONFIRM_MODAL_HASH,
                                            true,
                                        );
                                        let seller_view = world.session.seller_stall_view();
                                        let buyer_view = world.session.buyer_stall_view();
                                        stall::sync_legacy_stall_widgets(
                                            &mut self.shell,
                                            &seller_view,
                                            &buyer_view,
                                            &mut world.stall_ui,
                                        );
                                    }
                                    stall::StallClickOutcome::ConfirmBuy { item_id } => {
                                        if !self.game_transport.is_connected() {
                                            world.stall_ui.status_banner = Some(
                                                stall::format_stall_error(StallError::Disconnected),
                                            );
                                        } else {
                                            match world.session.stall_buy(item_id) {
                                                Ok(_) => {
                                                    world.stall_ui.buy_confirm_item_id = None;
                                                    world.stall_ui.buy_confirm_price_copper = 0;
                                                    world.stall_ui.status_banner = None;
                                                    let _ = close_screen_by_hash(
                                                        &mut self.shell,
                                                        stall::LEGACY_STALL_BUY_CONFIRM_HASH,
                                                    );
                                                    let _ = close_screen_by_hash(
                                                        &mut self.shell,
                                                        stall::STALL_BUY_CONFIRM_MODAL_HASH,
                                                    );
                                                }
                                                Err(err) => {
                                                    world.stall_ui.status_banner =
                                                        Some(stall::format_stall_error(err));
                                                }
                                            }
                                        }
                                    }
                                    stall::StallClickOutcome::CancelBuyConfirm => {
                                        world.stall_ui.buy_confirm_item_id = None;
                                        world.stall_ui.buy_confirm_price_copper = 0;
                                        world.stall_ui.status_banner = None;
                                        let _ = close_screen_by_hash(
                                            &mut self.shell,
                                            stall::LEGACY_STALL_BUY_CONFIRM_HASH,
                                        );
                                        let _ = close_screen_by_hash(
                                            &mut self.shell,
                                            stall::STALL_BUY_CONFIRM_MODAL_HASH,
                                        );
                                    }
                                    stall::StallClickOutcome::CloseBuyPanel => {
                                        let _ = close_screen_by_hash(
                                            &mut self.shell,
                                            stall::LEGACY_STALL_BUY_CONFIRM_HASH,
                                        );
                                        let _ = close_screen_by_hash(
                                            &mut self.shell,
                                            stall::STALL_BUY_CONFIRM_MODAL_HASH,
                                        );
                                        let _ = close_screen_by_hash(
                                            &mut self.shell,
                                            stall::LEGACY_STALL_BUY_PANEL_HASH,
                                        );
                                        let _ = close_screen_by_hash(
                                            &mut self.shell,
                                            stall::STALL_BUY_PANEL_HASH,
                                        );
                                        world.session.stall_close_buyer();
                                        world.stall_ui.buy_confirm_item_id = None;
                                        world.stall_ui.buy_confirm_price_copper = 0;
                                        world.stall_ui.status_banner = None;
                                    }
                                }
                                result.consumed = true;
                                result.redraw = true;
                            } else if let Some(outcome) = storage::handle_separate_modal_click(
                                &self.shell,
                                self.last_cursor,
                                &mut world.storage_ui.pending_separate,
                            ) {
                                match outcome {
                                    storage::SeparateModalOutcome::Consumed => {}
                                    storage::SeparateModalOutcome::Cancel => {
                                        let _ = close_screen_by_hash(
                                            &mut self.shell,
                                            storage::STORAGE_SEPARATE_MODAL_HASH,
                                        );
                                        world.storage_ui.pending_separate = None;
                                    }
                                    storage::SeparateModalOutcome::Confirm {
                                        item_id,
                                        split_count,
                                    } => {
                                        let _ = close_screen_by_hash(
                                            &mut self.shell,
                                            storage::STORAGE_SEPARATE_MODAL_HASH,
                                        );
                                        world.storage_ui.pending_separate = None;
                                        let is_storage = world
                                            .session
                                            .inventory()
                                            .and_then(|i| i.item(item_id))
                                            .is_some_and(|p| p.location.room == ROOM_STORAGE);
                                        if is_storage || world.session.storage_panel_view().is_open
                                        {
                                            world.storage_ui.status_banner = world
                                                .session
                                                .storage_split_item(item_id, split_count)
                                                .err()
                                                .map(storage::format_storage_error);
                                        } else {
                                            let _ = world
                                                .session
                                                .request_item_split(item_id, split_count);
                                        }
                                    }
                                }
                                result.consumed = true;
                                result.redraw = true;
                            } else if let Some(outcome) = {
                                let storage_view = world.session.storage_panel_view();
                                storage::handle_storage_click(
                                    &self.shell,
                                    &storage_view,
                                    self.last_cursor,
                                    &mut world.storage_ui,
                                )
                            } {
                                match outcome {
                                    storage::StorageClickOutcome::Consumed => {
                                        let storage_view = world.session.storage_panel_view();
                                        if !self.shell.has_modal() && storage_view.is_open {
                                            if let Some((gx, gy)) = storage::storage_cell_at(
                                                &self.shell,
                                                self.last_cursor,
                                            ) {
                                                if let Some(entry) =
                                                    storage_view.page_items.iter().find(|entry| {
                                                        entry.x == gx && entry.page_y == gy
                                                    })
                                                {
                                                    world.storage_ui.pending_drag =
                                                        Some(storage::PendingStorageDrag {
                                                            item_id: entry.item.id,
                                                            source: InventoryLocation {
                                                                room: ROOM_STORAGE,
                                                                x: entry.x,
                                                                y: entry.y,
                                                            },
                                                            origin: self.last_cursor,
                                                        });
                                                }
                                            }
                                        }
                                    }
                                    storage::StorageClickOutcome::ClosePanel => {
                                        close_all_storage_modals(&mut self.shell);
                                        let _ = close_screen_by_hash(
                                            &mut self.shell,
                                            storage::LEGACY_STORAGE_PANEL_HASH,
                                        );
                                        let _ = close_screen_by_hash(
                                            &mut self.shell,
                                            storage::STORAGE_PANEL_HASH,
                                        );
                                        world.session.close_storage_local();
                                        world.storage_ui.reset_closed();
                                    }
                                    storage::StorageClickOutcome::SelectPage(page) => {
                                        if world.session.set_storage_active_page(page) {
                                            world.storage_ui.selected_storage_item = None;
                                            world.storage_ui.status_banner = None;
                                        }
                                    }
                                    storage::StorageClickOutcome::OpenSilverModal(mode) => {
                                        world.storage_ui.silver_modal_mode = Some(mode);
                                        world.storage_ui.silver_draft_copper = 0;
                                        world.storage_ui.modal_status_banner = None;
                                        let legacy_hash = match mode {
                                            storage::SilverModalMode::Deposit => {
                                                storage::LEGACY_STORAGE_DEPOSIT_HASH
                                            }
                                            storage::SilverModalMode::Withdraw => {
                                                storage::LEGACY_STORAGE_WITHDRAW_HASH
                                            }
                                        };
                                        let _ = open_preferred_world_screen(
                                            &mut self.shell,
                                            self.pak_source.as_ref(),
                                            self.audio.as_ref(),
                                            legacy_hash,
                                            storage::STORAGE_SILVER_MODAL_HASH,
                                            true,
                                        );
                                        storage::clear_silver_modal_inputs(&mut self.shell);
                                    }
                                    storage::StorageClickOutcome::ConfirmSilverTransfer => {
                                        let (src_room, dst_room) =
                                            match world.storage_ui.silver_modal_mode {
                                                Some(storage::SilverModalMode::Withdraw) => {
                                                    (ROOM_STORAGE, ROOM_BAG)
                                                }
                                                _ => (ROOM_BAG, ROOM_STORAGE),
                                            };
                                        if !self.game_transport.is_connected() {
                                            world.storage_ui.modal_status_banner =
                                                Some(storage::format_storage_error(
                                                    StorageError::Disconnected,
                                                ));
                                        } else {
                                            match world.session.storage_exchange_silver(
                                                src_room,
                                                dst_room,
                                                world.storage_ui.silver_draft_copper,
                                            ) {
                                                Ok(_) => {
                                                    world.storage_ui.silver_modal_mode = None;
                                                    world.storage_ui.silver_draft_copper = 0;
                                                    world.storage_ui.modal_status_banner = None;
                                                    world.storage_ui.status_banner = None;
                                                    close_all_storage_silver_modals(
                                                        &mut self.shell,
                                                    );
                                                }
                                                Err(err) => {
                                                    world.storage_ui.modal_status_banner =
                                                        Some(storage::format_storage_error(err));
                                                }
                                            }
                                        }
                                    }
                                    storage::StorageClickOutcome::CancelSilverModal => {
                                        world.storage_ui.silver_modal_mode = None;
                                        world.storage_ui.silver_draft_copper = 0;
                                        world.storage_ui.modal_status_banner = None;
                                        close_all_storage_silver_modals(&mut self.shell);
                                    }
                                    storage::StorageClickOutcome::OpenLockModal => {
                                        open_storage_lock_modal(
                                            &mut self.shell,
                                            world,
                                            self.pak_source.as_ref(),
                                            self.audio.as_ref(),
                                        );
                                    }
                                    storage::StorageClickOutcome::OpenPasswordModal => {
                                        world.storage_ui.modal_status_banner = None;
                                        let storage_view = world.session.storage_panel_view();
                                        let legacy_hash = if !storage_view.has_password() {
                                            storage::LEGACY_STORAGE_PW_SET_HASH
                                        } else {
                                            storage::LEGACY_STORAGE_PW_CHANGE_HASH
                                        };
                                        let _ = open_preferred_world_screen(
                                            &mut self.shell,
                                            self.pak_source.as_ref(),
                                            self.audio.as_ref(),
                                            legacy_hash,
                                            storage::STORAGE_PASSWORD_MODAL_HASH,
                                            true,
                                        );
                                        storage::clear_password_modal_inputs(&mut self.shell);
                                        storage::sync_legacy_storage_widgets(
                                            &mut self.shell,
                                            &storage_view,
                                        );
                                    }
                                    storage::StorageClickOutcome::SubmitSetPassword => {
                                        let (pw, _) =
                                            storage::read_password_modal_inputs(&self.shell);
                                        let res = if !self.game_transport.is_connected() {
                                            Err(StorageError::Disconnected)
                                        } else {
                                            storage::validate_password_len(&pw).and_then(|()| {
                                                storage::execute_password_request(
                                                    &mut world.session,
                                                    StorageBoxRequest::SetPassword {
                                                        password: &pw,
                                                    },
                                                )
                                            })
                                        };
                                        match res {
                                            Ok(()) => {
                                                world.storage_ui.modal_status_banner = None;
                                                storage::clear_password_modal_inputs(
                                                    &mut self.shell,
                                                );
                                            }
                                            Err(err) => {
                                                world.storage_ui.modal_status_banner =
                                                    Some(storage::format_storage_error(err));
                                            }
                                        }
                                    }
                                    storage::StorageClickOutcome::SubmitChangePassword => {
                                        let (old_pw, new_pw) =
                                            storage::read_password_modal_inputs(&self.shell);
                                        let res = if !self.game_transport.is_connected() {
                                            Err(StorageError::Disconnected)
                                        } else {
                                            storage::validate_password_len(&old_pw)
                                                .and_then(|()| {
                                                    storage::validate_password_len(&new_pw)
                                                })
                                                .and_then(|()| {
                                                    storage::execute_password_request(
                                                        &mut world.session,
                                                        StorageBoxRequest::ChangePassword {
                                                            old_password: &old_pw,
                                                            new_password: &new_pw,
                                                        },
                                                    )
                                                })
                                        };
                                        match res {
                                            Ok(()) => {
                                                world.storage_ui.modal_status_banner = None;
                                                storage::clear_password_modal_inputs(
                                                    &mut self.shell,
                                                );
                                            }
                                            Err(err) => {
                                                world.storage_ui.modal_status_banner =
                                                    Some(storage::format_storage_error(err));
                                            }
                                        }
                                    }
                                    storage::StorageClickOutcome::SubmitClearPassword => {
                                        let (pw, _) =
                                            storage::read_password_modal_inputs(&self.shell);
                                        let res = if !self.game_transport.is_connected() {
                                            Err(StorageError::Disconnected)
                                        } else {
                                            storage::validate_password_len(&pw).and_then(|()| {
                                                storage::execute_password_request(
                                                    &mut world.session,
                                                    StorageBoxRequest::CancelPassword {
                                                        password: &pw,
                                                    },
                                                )
                                            })
                                        };
                                        match res {
                                            Ok(()) => {
                                                world.storage_ui.modal_status_banner = None;
                                                storage::clear_password_modal_inputs(
                                                    &mut self.shell,
                                                );
                                            }
                                            Err(err) => {
                                                world.storage_ui.modal_status_banner =
                                                    Some(storage::format_storage_error(err));
                                            }
                                        }
                                    }
                                    storage::StorageClickOutcome::SubmitLock => {
                                        let (pw, _) =
                                            storage::read_password_modal_inputs(&self.shell);
                                        let res = if !self.game_transport.is_connected() {
                                            Err(StorageError::Disconnected)
                                        } else {
                                            storage::validate_password_len(&pw).and_then(|()| {
                                                storage::execute_password_request(
                                                    &mut world.session,
                                                    StorageBoxRequest::Lock {
                                                        password: &pw,
                                                        lock_mask: 3,
                                                    },
                                                )
                                            })
                                        };
                                        match res {
                                            Ok(()) => {
                                                world.storage_ui.modal_status_banner = None;
                                                storage::clear_password_modal_inputs(
                                                    &mut self.shell,
                                                );
                                            }
                                            Err(err) => {
                                                world.storage_ui.modal_status_banner =
                                                    Some(storage::format_storage_error(err));
                                            }
                                        }
                                    }
                                    storage::StorageClickOutcome::SubmitUnlock => {
                                        let (pw, _) =
                                            storage::read_password_modal_inputs(&self.shell);
                                        let res = if !self.game_transport.is_connected() {
                                            Err(StorageError::Disconnected)
                                        } else {
                                            storage::validate_password_len(&pw).and_then(|()| {
                                                storage::execute_password_request(
                                                    &mut world.session,
                                                    StorageBoxRequest::Unlock {
                                                        password: &pw,
                                                        unlock_mask: 3,
                                                    },
                                                )
                                            })
                                        };
                                        match res {
                                            Ok(()) => {
                                                world.storage_ui.modal_status_banner = None;
                                                storage::clear_password_modal_inputs(
                                                    &mut self.shell,
                                                );
                                            }
                                            Err(err) => {
                                                world.storage_ui.modal_status_banner =
                                                    Some(storage::format_storage_error(err));
                                            }
                                        }
                                    }
                                    storage::StorageClickOutcome::SubmitPrepareForceUnlock(
                                        enable,
                                    ) => {
                                        let res = if !self.game_transport.is_connected() {
                                            Err(StorageError::Disconnected)
                                        } else {
                                            storage::execute_password_request(
                                                &mut world.session,
                                                StorageBoxRequest::PrepareForceUnlock { enable },
                                            )
                                        };
                                        world.storage_ui.modal_status_banner =
                                            res.err().map(storage::format_storage_error);
                                    }
                                    storage::StorageClickOutcome::SubmitCompleteForceUnlock => {
                                        let res = if !self.game_transport.is_connected() {
                                            Err(StorageError::Disconnected)
                                        } else {
                                            storage::execute_password_request(
                                                &mut world.session,
                                                StorageBoxRequest::CompleteForceUnlock,
                                            )
                                        };
                                        world.storage_ui.modal_status_banner =
                                            res.err().map(storage::format_storage_error);
                                    }
                                    storage::StorageClickOutcome::CancelPasswordModal => {
                                        world.storage_ui.modal_status_banner = None;
                                        close_all_storage_password_modals(&mut self.shell);
                                    }
                                    storage::StorageClickOutcome::StoreSelectedBagItem => {
                                        if let Some(item_id) = world.storage_ui.selected_bag_item {
                                            let res = if !self.game_transport.is_connected() {
                                                Err(StorageError::Disconnected)
                                            } else {
                                                storage::move_bag_item_to_storage_page(
                                                    &mut world.session,
                                                    item_id,
                                                )
                                            };
                                            match res {
                                                Ok(()) => {
                                                    world.storage_ui.selected_bag_item = None;
                                                    world.storage_ui.status_banner = None;
                                                }
                                                Err(err) => {
                                                    world.storage_ui.status_banner =
                                                        Some(storage::format_storage_error(err));
                                                }
                                            }
                                        }
                                    }
                                    storage::StorageClickOutcome::OpenSeparateModal => {
                                        open_selected_split(
                                            &mut self.shell,
                                            world,
                                            ROOM_STORAGE,
                                            &mut result,
                                        );
                                    }
                                    storage::StorageClickOutcome::TakeSelectedStorageItem => {
                                        if let Some(item_id) =
                                            world.storage_ui.selected_storage_item
                                        {
                                            let res = if !self.game_transport.is_connected() {
                                                Err(StorageError::Disconnected)
                                            } else {
                                                storage::move_storage_item_to_bag(
                                                    &mut world.session,
                                                    item_id,
                                                )
                                            };
                                            match res {
                                                Ok(()) => {
                                                    world.storage_ui.selected_storage_item = None;
                                                    world.storage_ui.status_banner = None;
                                                }
                                                Err(err) => {
                                                    world.storage_ui.status_banner =
                                                        Some(storage::format_storage_error(err));
                                                }
                                            }
                                        }
                                    }
                                }
                                result.consumed = true;
                                result.redraw = true;
                            } else if let Some(outcome) = {
                                let ot_view = world.session.offline_trade_view();
                                offline_trade_panel::handle_offline_trade_click(
                                    &self.shell,
                                    &ot_view,
                                    self.last_cursor,
                                    world.storage_ui.selected_bag_item,
                                    &mut world.offline_trade_ui,
                                )
                            } {
                                match outcome {
                                    offline_trade_panel::OfflineTradeClickOutcome::Consumed
                                    | offline_trade_panel::OfflineTradeClickOutcome::SelectSlot(
                                        _,
                                    ) => {}
                                    offline_trade_panel::OfflineTradeClickOutcome::AddItem(id) => {
                                        world.session.offline_trade_add_item(id);
                                        world.storage_ui.selected_bag_item = None;
                                    }
                                    offline_trade_panel::OfflineTradeClickOutcome::RemoveItem(
                                        id,
                                    ) => {
                                        world.session.offline_trade_remove_item(id);
                                    }
                                    offline_trade_panel::OfflineTradeClickOutcome::ClosePanel => {
                                        let _ = close_screen_by_hash(
                                            &mut self.shell,
                                            offline_trade_panel::LEGACY_OFFLINE_TRADE_HASH,
                                        );
                                        let _ = close_screen_by_hash(
                                            &mut self.shell,
                                            offline_trade_panel::OFFLINE_TRADE_PANEL_HASH,
                                        );
                                        world.session.offline_trade_reset_local();
                                        world.offline_trade_ui.reset();
                                    }
                                }
                                let ot_view = world.session.offline_trade_view();
                                offline_trade_panel::sync_offline_trade_widgets(
                                    &mut self.shell,
                                    &ot_view,
                                    &mut world.offline_trade_ui,
                                );
                                result.consumed = true;
                                result.redraw = true;
                            } else if let Some(outcome) = {
                                let es_view = world.session.equip_shop_view();
                                equip_shop_panel::handle_equip_shop_click(
                                    &self.shell,
                                    &es_view,
                                    self.last_cursor,
                                    &mut world.equip_shop_ui,
                                )
                            } {
                                match outcome {
                                    equip_shop_panel::EquipShopClickOutcome::Consumed
                                    | equip_shop_panel::EquipShopClickOutcome::SelectGood(_)
                                    | equip_shop_panel::EquipShopClickOutcome::SelectExchange(_) => {
                                    }
                                    equip_shop_panel::EquipShopClickOutcome::ClosePanel => {
                                        world.session.close_equip_shop_local();
                                        let _ = close_screen_by_hash(
                                            &mut self.shell,
                                            equip_shop_panel::LEGACY_EQUIP_SHOP_HASH,
                                        );
                                        let _ = close_screen_by_hash(
                                            &mut self.shell,
                                            equip_shop_panel::EQUIP_SHOP_PANEL_HASH,
                                        );
                                        world.equip_shop_ui.reset_selection();
                                        world.equip_shop_ui.prev_is_open = false;
                                        world.equip_shop_ui.prev_shop_id = None;
                                    }
                                    equip_shop_panel::EquipShopClickOutcome::PrevPage => {
                                        let cur = world.session.equip_shop_view().page;
                                        if cur > 0 {
                                            let _ = world.session.set_equip_shop_page(cur - 1);
                                            world.equip_shop_ui.reset_selection();
                                        }
                                    }
                                    equip_shop_panel::EquipShopClickOutcome::NextPage => {
                                        let view = world.session.equip_shop_view();
                                        if view.page + 1 < view.page_count {
                                            let _ =
                                                world.session.set_equip_shop_page(view.page + 1);
                                            world.equip_shop_ui.reset_selection();
                                        }
                                    }
                                    equip_shop_panel::EquipShopClickOutcome::Exchange {
                                        good_id,
                                        exchange_id,
                                        count,
                                    } => {
                                        match world.session.equip_shop_exchange(
                                            good_id,
                                            exchange_id,
                                            count,
                                        ) {
                                            Ok(_) => {
                                                world.equip_shop_ui.status_banner = None;
                                            }
                                            Err(err) => {
                                                world.equip_shop_ui.status_banner = Some(
                                                    equip_shop_panel::format_equip_shop_error(err),
                                                );
                                            }
                                        }
                                    }
                                }
                                let view = world.session.equip_shop_view();
                                equip_shop_panel::sync_equip_shop_widgets(
                                    &mut self.shell,
                                    &view,
                                    &mut world.equip_shop_ui,
                                );
                                result.consumed = true;
                                result.redraw = true;
                            } else if let Some(outcome) = {
                                let shop_view = world.session.merchant_shop_view();
                                shop::handle_shop_click(
                                    &self.shell,
                                    &shop_view,
                                    self.last_cursor,
                                    &mut world.shop_ui,
                                )
                            } {
                                match outcome {
                                    shop::ShopClickOutcome::Consumed => {}
                                    shop::ShopClickOutcome::ClosePanel => {
                                        close_shop_with_f4(&mut self.shell, world);
                                    }
                                    shop::ShopClickOutcome::SetMode(mode) => {
                                        world.shop_ui.mode = mode;
                                        world.shop_ui.status_banner = None;
                                    }
                                    shop::ShopClickOutcome::PrevPage => {
                                        let cur = world.session.merchant_shop_view().active_page;
                                        if cur > 0 {
                                            let _ = world.session.set_shop_active_page(cur - 1);
                                            world.shop_ui.status_banner = None;
                                        }
                                    }
                                    shop::ShopClickOutcome::NextPage => {
                                        let view = world.session.merchant_shop_view();
                                        if view.active_page + 1 < view.page_count {
                                            let _ = world
                                                .session
                                                .set_shop_active_page(view.active_page + 1);
                                            world.shop_ui.status_banner = None;
                                        }
                                    }
                                    shop::ShopClickOutcome::OpenBuyModal(buy_idx) => {
                                        let view = world.session.merchant_shop_view();
                                        if let Some(entry) = view.item_by_buy_idx(buy_idx) {
                                            let name = if entry.name.is_empty() {
                                                format!("Goods #{}", entry.goods_id)
                                            } else {
                                                entry.name.clone()
                                            };
                                            world.shop_ui.pending_buy =
                                                Some(shop::PendingShopBuy {
                                                    buy_idx: entry.buy_idx,
                                                    name,
                                                    unit_price_copper: entry.unit_price_copper,
                                                    coin: entry.coin,
                                                    count: SHOP_MIN_BUY_COUNT,
                                                });
                                            world.shop_ui.modal_status_banner = None;
                                            let _ = open_preferred_world_screen(
                                                &mut self.shell,
                                                self.pak_source.as_ref(),
                                                self.audio.as_ref(),
                                                shop::LEGACY_SHOP_BUY_MODAL_HASH,
                                                shop::SHOP_BUY_MODAL_HASH,
                                                true,
                                            );
                                            shop::sync_legacy_shop_widgets(
                                                &mut self.shell,
                                                &view,
                                                &mut world.shop_ui,
                                            );
                                        }
                                    }
                                    shop::ShopClickOutcome::ConfirmBuy => {
                                        if let Some(buy) = world.shop_ui.pending_buy.clone() {
                                            let res = if !self.game_transport.is_connected() {
                                                Err(ShopError::Disconnected)
                                            } else {
                                                world
                                                    .session
                                                    .shop_buy(buy.buy_idx, buy.count)
                                                    .map(|_| ())
                                            };
                                            match res {
                                                Ok(()) => {
                                                    world.shop_ui.pending_buy = None;
                                                    world.shop_ui.modal_status_banner = None;
                                                    world.shop_ui.status_banner = None;
                                                    let _ = close_screen_by_hash(
                                                        &mut self.shell,
                                                        shop::LEGACY_SHOP_BUY_MODAL_HASH,
                                                    );
                                                    let _ = close_screen_by_hash(
                                                        &mut self.shell,
                                                        shop::SHOP_BUY_MODAL_HASH,
                                                    );
                                                }
                                                Err(err) => {
                                                    world.shop_ui.modal_status_banner =
                                                        Some(shop::format_shop_error(err));
                                                }
                                            }
                                        }
                                    }
                                    shop::ShopClickOutcome::CancelBuyModal => {
                                        world.shop_ui.pending_buy = None;
                                        world.shop_ui.modal_status_banner = None;
                                        let _ = close_screen_by_hash(
                                            &mut self.shell,
                                            shop::LEGACY_SHOP_BUY_MODAL_HASH,
                                        );
                                        let _ = close_screen_by_hash(
                                            &mut self.shell,
                                            shop::SHOP_BUY_MODAL_HASH,
                                        );
                                    }
                                    shop::ShopClickOutcome::ConfirmSell => {
                                        if let Some(sell) = world.shop_ui.pending_sell.clone() {
                                            let res = if !self.game_transport.is_connected() {
                                                Err(ShopError::Disconnected)
                                            } else if !sell.quote.sellable {
                                                Err(ShopError::ItemNotSellable)
                                            } else {
                                                world.session.shop_sell(sell.item_id).map(|_| ())
                                            };
                                            match res {
                                                Ok(()) => {
                                                    world.shop_ui.pending_sell = None;
                                                    world.shop_ui.modal_status_banner = None;
                                                    world.shop_ui.status_banner = None;
                                                    let _ = close_screen_by_hash(
                                                        &mut self.shell,
                                                        shop::LEGACY_SHOP_SELL_MODAL_HASH,
                                                    );
                                                    let _ = close_screen_by_hash(
                                                        &mut self.shell,
                                                        shop::SHOP_SELL_MODAL_HASH,
                                                    );
                                                }
                                                Err(err) => {
                                                    world.shop_ui.modal_status_banner =
                                                        Some(shop::format_shop_error(err));
                                                }
                                            }
                                        }
                                    }
                                    shop::ShopClickOutcome::CancelSellModal => {
                                        world.shop_ui.pending_sell = None;
                                        world.shop_ui.modal_status_banner = None;
                                        let _ = close_screen_by_hash(
                                            &mut self.shell,
                                            shop::LEGACY_SHOP_SELL_MODAL_HASH,
                                        );
                                        let _ = close_screen_by_hash(
                                            &mut self.shell,
                                            shop::SHOP_SELL_MODAL_HASH,
                                        );
                                    }
                                    shop::ShopClickOutcome::ConfirmRepair => {
                                        if let Some(repair) = world.shop_ui.pending_repair.clone() {
                                            let res = if !self.game_transport.is_connected() {
                                                Err(ShopError::Disconnected)
                                            } else {
                                                let item_check = world
                                                    .session
                                                    .inventory()
                                                    .ok_or(ShopError::ItemsNotConfigured)
                                                    .and_then(|inv| {
                                                        let room = inv
                                                            .room_view(repair.room)
                                                            .ok_or(ShopError::InvalidLocation)?;
                                                        if repair.x >= room.width
                                                            || repair.y >= room.height
                                                        {
                                                            return Err(ShopError::InvalidLocation);
                                                        }
                                                        let idx = usize::from(repair.y)
                                                            * usize::from(room.width)
                                                            + usize::from(repair.x);
                                                        let matches = room
                                                            .cells
                                                            .get(idx)
                                                            .and_then(|cell| cell.as_ref())
                                                            .is_some_and(|placed| {
                                                                placed.item.id == repair.item_id
                                                            });
                                                        if matches {
                                                            Ok(())
                                                        } else {
                                                            Err(ShopError::ItemNotFound)
                                                        }
                                                    });
                                                match item_check {
                                                    Ok(()) => world
                                                        .session
                                                        .shop_repair(
                                                            repair.room,
                                                            repair.x,
                                                            repair.y,
                                                            repair.mode,
                                                        )
                                                        .map(|_| ()),
                                                    Err(err) => Err(err),
                                                }
                                            };
                                            match res {
                                                Ok(()) => {
                                                    world.shop_ui.pending_repair = None;
                                                    world.shop_ui.pending_repair_cost_copper = None;
                                                    world.shop_ui.modal_status_banner = None;
                                                    world.shop_ui.status_banner = None;
                                                    let _ = close_screen_by_hash(
                                                        &mut self.shell,
                                                        shop::LEGACY_SHOP_REPAIR_MODAL_HASH,
                                                    );
                                                    let _ = close_screen_by_hash(
                                                        &mut self.shell,
                                                        shop::SHOP_REPAIR_MODAL_HASH,
                                                    );
                                                }
                                                Err(err) => {
                                                    world.shop_ui.modal_status_banner =
                                                        Some(shop::format_shop_error(err));
                                                }
                                            }
                                        }
                                    }
                                    shop::ShopClickOutcome::CancelRepairModal => {
                                        world.shop_ui.pending_repair = None;
                                        world.shop_ui.pending_repair_cost_copper = None;
                                        world.shop_ui.modal_status_banner = None;
                                        let _ = close_screen_by_hash(
                                            &mut self.shell,
                                            shop::LEGACY_SHOP_REPAIR_MODAL_HASH,
                                        );
                                        let _ = close_screen_by_hash(
                                            &mut self.shell,
                                            shop::SHOP_REPAIR_MODAL_HASH,
                                        );
                                    }
                                    shop::ShopClickOutcome::OpenHelp => {
                                        let vfs = Self::resolve_world_vfs(
                                            self.world_vfs_override.as_ref(),
                                            self.world_bootstrap.as_ref(),
                                        );
                                        let mut ctx = ParityModuleCtx {
                                            shell: &mut self.shell,
                                            session: &mut world.session,
                                            pak_source: self.pak_source.as_ref(),
                                            vfs,
                                            audio: self.audio.as_ref(),
                                            last_cursor: self.last_cursor,
                                            now_ms,
                                        };
                                        let _ = world.parity.dispatch_ui_action(
                                            &UiAction::RunScript("Open([[help]])".into()),
                                            &mut ctx,
                                        );
                                    }
                                }
                                result.consumed = true;
                                result.redraw = true;
                            } else if let Some(outcome) =
                                handle_f4_sort_modal_click(&self.shell, self.last_cursor)
                            {
                                match outcome {
                                    F4SortModalOutcome::Consumed => {}
                                    F4SortModalOutcome::Confirm => {
                                        if close_screen_by_hash(
                                            &mut self.shell,
                                            F4_SORT_CONFIRM_MODAL_HASH,
                                        ) {
                                            result.closed = Some(F4_SORT_CONFIRM_MODAL_HASH);
                                        }
                                        let _ = world.session.request_bag_sort();
                                    }
                                    F4SortModalOutcome::Cancel => {
                                        if close_screen_by_hash(
                                            &mut self.shell,
                                            F4_SORT_CONFIRM_MODAL_HASH,
                                        ) {
                                            result.closed = Some(F4_SORT_CONFIRM_MODAL_HASH);
                                        }
                                    }
                                }
                                result.consumed = true;
                                result.redraw = true;
                            } else if let Some(outcome) =
                                item_protection::handle_f4_protection_modal_click(
                                    &self.shell,
                                    self.last_cursor,
                                )
                            {
                                match outcome {
                                    item_protection::F4ProtectionModalOutcome::Consumed => {}
                                    item_protection::F4ProtectionModalOutcome::Confirm => {
                                        item_protection::submit_f4_protection_modal(
                                            &mut self.shell,
                                            &mut world.session,
                                            &mut world.protect_ui,
                                        );
                                    }
                                    item_protection::F4ProtectionModalOutcome::Cancel => {
                                        if item_protection::close_f4_protection_modal(
                                            &mut self.shell,
                                            &mut world.protect_ui,
                                        ) {
                                            result.closed =
                                                Some(item_protection::F4_PROTECTION_MODAL_HASH);
                                        }
                                    }
                                }
                                result.consumed = true;
                                result.redraw = true;
                            } else if let Some(outcome) =
                                item_protection::handle_item_lock_op_modal_click(
                                    &self.shell,
                                    self.last_cursor,
                                )
                            {
                                match outcome {
                                    item_protection::F4ProtectionModalOutcome::Consumed => {}
                                    item_protection::F4ProtectionModalOutcome::Confirm => {
                                        if let Some(pkt) =
                                            item_protection::submit_item_lock_op_modal(
                                                &self.shell,
                                                &mut world.lock_op_ext_ui,
                                            )
                                        {
                                            world.session.queue_client_packet(
                                                ClientPacket::ItemLockOp(Box::new(pkt)),
                                            );
                                            if item_protection::close_item_lock_op_modal(
                                                &mut self.shell,
                                                &mut world.lock_op_ext_ui,
                                            ) {
                                                result.closed = Some(
                                                    item_protection::F4_LOCK_OP_EXT_MODAL_HASH,
                                                );
                                            }
                                        }
                                    }
                                    item_protection::F4ProtectionModalOutcome::Cancel => {
                                        if item_protection::close_item_lock_op_modal(
                                            &mut self.shell,
                                            &mut world.lock_op_ext_ui,
                                        ) {
                                            result.closed =
                                                Some(item_protection::F4_LOCK_OP_EXT_MODAL_HASH);
                                        }
                                    }
                                }
                                result.consumed = true;
                                result.redraw = true;
                            } else if !self.shell.has_modal() {
                                if stall::hit_f4_stall_button(&self.shell, self.last_cursor) {
                                    pending_toggle_stall_manage = true;
                                    result.consumed = true;
                                    result.redraw = true;
                                } else if hit_f4_sort_button(&self.shell, self.last_cursor) {
                                    if self.shell.open_modal(F4_SORT_CONFIRM_MODAL_HASH) {
                                        world.skill_ui.hovered_skill = None;
                                        result.opened = Some(F4_SORT_CONFIRM_MODAL_HASH);
                                    }
                                    result.consumed = true;
                                    result.redraw = true;
                                } else if hit_f4_protect_button(&self.shell, self.last_cursor) {
                                    let owner = skill_screen::local_player_dw_id(&world.session);
                                    if item_protection::open_f4_protection_modal(
                                        &mut self.shell,
                                        &mut world.protect_ui,
                                        &world.session,
                                        owner,
                                        now_ms,
                                    ) {
                                        world.skill_ui.hovered_skill = None;
                                        result.opened =
                                            Some(item_protection::F4_PROTECTION_MODAL_HASH);
                                    }
                                    result.consumed = true;
                                    result.redraw = true;
                                } else if chat::hit_guild_toggle_chip(&self.shell, self.last_cursor)
                                {
                                    let _ = toggle_guild_panel_inner(
                                        &mut self.shell,
                                        self.pak_source.as_ref(),
                                        world,
                                        &mut result,
                                    );
                                    if result.opened.is_some_and(guild::is_guild_panel_hash) {
                                        maybe_trigger_initial_guild_sync(
                                            world,
                                            self.game_transport.is_connected(),
                                        );
                                    }
                                } else {
                                    let party_view = world.session.party_view();
                                    if let Some(outcome) = party::handle_party_click(
                                        &self.shell,
                                        &party_view,
                                        self.last_cursor,
                                        &mut world.party_ui,
                                    ) {
                                        match outcome {
                                            party::PartyClickOutcome::Consumed => {}
                                            party::PartyClickOutcome::Action(req) => {
                                                if !self.game_transport.is_connected() {
                                                    world.party_ui.status_banner = Some(
                                                        party::format_party_error(
                                                            jx2_social::PartyActionError::Disconnected,
                                                        ),
                                                    );
                                                } else {
                                                    match world.session.request_party_action(req) {
                                                        Ok(_) => {
                                                            world.party_ui.status_banner = None
                                                        }
                                                        Err(err) => {
                                                            world.party_ui.status_banner = Some(
                                                                party::format_party_error(err),
                                                            );
                                                        }
                                                    }
                                                }
                                            }
                                            party::PartyClickOutcome::InviteTrade(target_dw_id) => {
                                                pending_trade_invite = Some(target_dw_id);
                                            }
                                            party::PartyClickOutcome::InspectStall(
                                                target_dw_id,
                                            ) => {
                                                pending_stall_inspect = Some(target_dw_id);
                                            }
                                        }
                                        result.consumed = true;
                                        result.redraw = true;
                                    } else if let Some(outcome) = {
                                        let trade_view = world.session.trade_view();
                                        trade::handle_trade_invite_click(
                                            &self.shell,
                                            &trade_view,
                                            self.last_cursor,
                                        )
                                        .or_else(|| {
                                            trade::handle_trade_click(
                                                &self.shell,
                                                &trade_view,
                                                self.last_cursor,
                                                &mut world.trade_ui,
                                            )
                                        })
                                    } {
                                        if let trade::TradeClickOutcome::Action(action) = outcome {
                                            if !self.game_transport.is_connected() {
                                                world.trade_ui.status_banner =
                                                    Some(trade::format_trade_error(
                                                        TradeError::Disconnected,
                                                    ));
                                            } else {
                                                let action_res = match action {
                                                    trade::TradeAction::ReplyInvite(accept) => {
                                                        world
                                                            .session
                                                            .reply_trade(accept)
                                                            .map(|_| ())
                                                    }
                                                    trade::TradeAction::OfferBagItem => {
                                                        offer_bag_item_to_trade(&mut world.session)
                                                    }
                                                    trade::TradeAction::GetItem(x, y) => world
                                                        .session
                                                        .trade_get_item(x, y)
                                                        .map(|_| ()),
                                                    trade::TradeAction::SetSilver(amount) => world
                                                        .session
                                                        .trade_set_silver(amount)
                                                        .map(|_| ()),
                                                    trade::TradeAction::SetHighYinpiao(amount) => {
                                                        world
                                                            .session
                                                            .trade_set_high_yinpiao(amount)
                                                            .map(|_| ())
                                                    }
                                                    trade::TradeAction::SetLowYinpiao(amount) => {
                                                        world
                                                            .session
                                                            .trade_set_low_yinpiao(amount)
                                                            .map(|_| ())
                                                    }
                                                    trade::TradeAction::SetSilverThenLock(
                                                        amount,
                                                    ) => world
                                                        .session
                                                        .trade_set_silver(amount)
                                                        .and_then(|_| world.session.trade_lock())
                                                        .map(|_| ()),
                                                    trade::TradeAction::Lock => {
                                                        world.session.trade_lock().map(|_| ())
                                                    }
                                                    trade::TradeAction::Confirm => {
                                                        world.session.trade_confirm().map(|_| ())
                                                    }
                                                    trade::TradeAction::Cancel => {
                                                        world.session.trade_cancel().map(|_| ())
                                                    }
                                                };
                                                match action_res {
                                                    Ok(()) => {
                                                        world.trade_ui.status_banner = None;
                                                        sync_trade_panels_inner(
                                                            &mut self.shell,
                                                            self.pak_source.as_ref(),
                                                            self.audio.as_ref(),
                                                            world,
                                                            true,
                                                        );
                                                    }
                                                    Err(err) => {
                                                        world.trade_ui.status_banner =
                                                            Some(trade::format_trade_error(err));
                                                    }
                                                }
                                            }
                                        }
                                        result.consumed = true;
                                        result.redraw = true;
                                    } else {
                                        if let Some((sub_id, outcome)) =
                                            guild::handle_tong_subscreen_click(
                                                &self.shell,
                                                self.last_cursor,
                                                &mut world.guild_ui,
                                            )
                                        {
                                            self.shell.close(sub_id);
                                            match outcome {
                                                guild::GuildClickOutcome::Consumed => {}
                                                guild::GuildClickOutcome::Action(req) => {
                                                    if let Err(err) =
                                                        world.session.request_guild_action_at(
                                                            req,
                                                            u64::from(now_ms),
                                                        )
                                                    {
                                                        world.guild_ui.status_banner =
                                                            Some(guild::format_guild_error(err));
                                                    }
                                                }
                                                guild::GuildClickOutcome::WhisperMember(_) => {}
                                            }
                                            result.consumed = true;
                                            result.redraw = true;
                                        } else {
                                            let guild_view = world.session.guild_view();
                                            if let Some(outcome) = guild::handle_guild_click(
                                                &self.shell,
                                                &guild_view,
                                                self.last_cursor,
                                                &mut world.guild_ui,
                                            ) {
                                                match outcome {
                                                guild::GuildClickOutcome::Consumed => {
                                                    let in_guild = matches!(
                                                        guild_view,
                                                        jx2_social::GuildPanelView::MemberSummary {
                                                            ..
                                                        }
                                                    );
                                                    guild::sync_guild_edit_visibility(
                                                        &mut self.shell,
                                                        in_guild,
                                                        world.guild_ui.active_tab,
                                                    );
                                                    guild::sync_legacy_online_checkbox(
                                                        &mut self.shell,
                                                        world.guild_ui.online_only,
                                                    );
                                                }
                                                guild::GuildClickOutcome::WhisperMember(name) => {
                                                    let _ = prefill_chat_input(
                                                        &mut self.shell,
                                                        self.pak_source.as_ref(),
                                                        now_ms,
                                                        &format!("/{name} "),
                                                    );
                                                }
                                                guild::GuildClickOutcome::Action(req) => {
                                                    if let jx2_social::GuildActionRequest::Unsupported {
                                                        ..
                                                    } = req
                                                    {
                                                        if let Err(err) = world
                                                            .session
                                                            .request_guild_action_at(
                                                                req,
                                                                u64::from(now_ms),
                                                            )
                                                        {
                                                            world.guild_ui.status_banner = Some(
                                                                guild::format_guild_error(err),
                                                            );
                                                        }
                                                    } else if !self.game_transport.is_connected() {
                                                        world.guild_ui.status_banner = Some(
                                                            guild::format_guild_error(
                                                                jx2_social::GuildActionError::Disconnected,
                                                            ),
                                                        );
                                                    } else {
                                                        let is_leave = matches!(
                                                            req,
                                                            jx2_social::GuildActionRequest::LeaveGuild
                                                        );
                                                        let clear_kind = match &req {
                                                            jx2_social::GuildActionRequest::KickMember {
                                                                ..
                                                            } => Some(0u8),
                                                            jx2_social::GuildActionRequest::UpdateRule {
                                                                ..
                                                            } => Some(1u8),
                                                            jx2_social::GuildActionRequest::PostNotice {
                                                                ..
                                                            } => Some(2u8),
                                                            _ => None,
                                                        };
                                                        match world.session.request_guild_action_at(
                                                            req,
                                                            u64::from(now_ms),
                                                        ) {
                                                            Ok(_) => {
                                                                world.guild_ui.status_banner = None;
                                                                if is_leave {
                                                                    world.guild_ui.initial_sync_sent =
                                                                        false;
                                                                }
                                                                if let Some(kind) = clear_kind {
                                                                    if let Some(screen) = self
                                                                        .shell
                                                                        .screens_mut()
                                                                        .iter_mut()
                                                                        .find(|s| {
                                                                            guild::is_guild_panel_hash(
                                                                                s.hash,
                                                                            )
                                                                        })
                                                                    {
                                                                        let widget_name = match kind {
                                                                            0 => guild::guild_kick_input_name(screen.hash),
                                                                            1 => guild::guild_rule_input_name(screen.hash),
                                                                            _ => guild::guild_notice_input_name(screen.hash),
                                                                        };
                                                                        if let Some(id) =
                                                                            screen.tree.find(widget_name)
                                                                        {
                                                                            screen.clear_edit(id);
                                                                        }
                                                                    }
                                                                }
                                                            }
                                                            Err(err) => {
                                                                world.guild_ui.status_banner = Some(
                                                                    guild::format_guild_error(err),
                                                                );
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                                result.consumed = true;
                                                result.redraw = true;
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    let f4_hit_button = self
                        .shell
                        .screens()
                        .iter()
                        .rev()
                        .find(|s| s.tree.hit_test(self.last_cursor).is_some())
                        .filter(|s| is_f4_screen_hash(s.hash))
                        .and_then(|s| {
                            s.tree
                                .hit_test(self.last_cursor)
                                .and_then(|wid| s.tree.widget(wid))
                        })
                        .is_some_and(|w| {
                            matches!(
                                w.class,
                                jx2_ui::layout::WndClass::WndButton
                                    | jx2_ui::layout::WndClass::WndLabeledBtn
                                    | jx2_ui::layout::WndClass::WndLabeledButton
                            )
                        });
                    if !self.shell.has_modal() && !f4_hit_button {
                        if let Some((bx, by)) = f4_bag_cell_at_for_page(
                            &self.shell,
                            self.last_cursor,
                            world.controller.ext_bag_page(),
                        ) {
                            let clicked_item_id = world.session.inventory().and_then(|inv| {
                                inv.room_view(ROOM_BAG).and_then(|room| {
                                    let idx =
                                        usize::from(by) * usize::from(room.width) + usize::from(bx);
                                    room.cells
                                        .get(idx)
                                        .and_then(|cell| cell.as_ref().map(|p| p.item.id))
                                })
                            });
                            if world.storage_ui.selected_bag_item != clicked_item_id {
                                result.redraw = true;
                            }
                            world.storage_ui.selected_bag_item = clicked_item_id;
                            if let Some(item_id) = clicked_item_id
                                .filter(|_| world.session.storage_panel_view().is_open)
                            {
                                world.storage_ui.pending_drag = Some(storage::PendingStorageDrag {
                                    item_id,
                                    source: InventoryLocation {
                                        room: ROOM_BAG,
                                        x: bx,
                                        y: by,
                                    },
                                    origin: self.last_cursor,
                                });
                                result.redraw = true;
                            }
                        }
                    }
                    let legacy_regional = self
                        .shell
                        .screens()
                        .iter()
                        .find(|s| s.hash == crate::world_map::LEGACY_REGIONAL_MAP_HASH)
                        .and_then(|s| {
                            crate::world_map::legacy_regional_map_rect(s, self.shell.viewport())
                                .map(|panel| (s.id, panel))
                        });
                    let legacy_regional_panel = legacy_regional.map(|(_, panel)| panel);
                    let regional_hit_button = self
                        .shell
                        .screens()
                        .iter()
                        .find(|s| s.hash == crate::world_map::LEGACY_REGIONAL_MAP_HASH)
                        .and_then(|s| {
                            let wid = s.tree.hit_test(pointer)?;
                            s.tree.widget(wid).map(|w| {
                                matches!(
                                    w.class,
                                    jx2_ui::layout::WndClass::WndButton
                                        | jx2_ui::layout::WndClass::WndLabeledBtn
                                        | jx2_ui::layout::WndClass::WndLabeledButton
                                )
                            })
                        })
                        .unwrap_or(false);
                    let allow_regional_click = legacy_regional_panel.is_some()
                        && !regional_hit_button
                        && result.actions.is_empty();
                    let mut handled_map_click = false;
                    if (!result.consumed || allow_regional_click)
                        && !over_map_button
                        && (world.world_map.is_open() || legacy_regional_panel.is_some())
                        && !had_modal
                        && !self.shell.has_modal()
                    {
                        let panel = legacy_regional_panel.unwrap_or_else(|| {
                            crate::world_map::WorldMapOverlay::panel_rect(self.shell.viewport())
                        });
                        let blocked_by_shell = if legacy_regional_panel.is_some() {
                            initial_topmost_hit_screen_hash.is_some_and(|hash| {
                                hash != crate::world_map::LEGACY_REGIONAL_MAP_HASH
                            })
                        } else {
                            initial_topmost_hit_screen_hash.is_some()
                                || self.shell.is_input_consumed_at(pointer)
                        };
                        if !blocked_by_shell && panel.contains(pointer) {
                            if let Some((screen_id, _)) = legacy_regional {
                                if let Some(screen) = self
                                    .shell
                                    .screens_mut()
                                    .iter_mut()
                                    .find(|screen| screen.id == screen_id)
                                {
                                    screen.tree.cancel_drag_and_capture();
                                }
                            }
                            let (jpg_hash, jpg_size) =
                                resolve_radar_meta(self.pak_source.as_ref(), world);
                            let hit_portal = legacy_regional_panel
                                .and(jpg_size)
                                .zip(
                                    u16::try_from(world.session.sim.world.subworld.subworld_id)
                                        .ok(),
                                )
                                .and_then(|(size, cur_map_id)| {
                                    let hotspots = world
                                        .map_links_by_id
                                        .get(&cur_map_id)
                                        .map(Vec::as_slice)
                                        .unwrap_or(&[]);
                                    let traffic = world.search_catalog.traffic_for_map(cur_map_id);
                                    crate::world_map::hit_regional_map_portal(
                                        panel, size, hotspots, traffic, pointer,
                                    )
                                });
                            if let Some(target) = hit_portal {
                                if u32::from(target) != world.session.sim.world.subworld.subworld_id
                                {
                                    let _ = world.session.start_cross_map_auto_move_to_map(target);
                                }
                            } else {
                                let mps_bounds = legacy_regional_panel
                                    .and_then(|_| {
                                        jpg_hash.and(jpg_size).and_then(|size| {
                                            crate::minimap::minimap_jpg_mps_bounds(
                                                world.map_runtime.minimap_lt_region(),
                                                world.map_runtime.active_wor(),
                                                size,
                                            )
                                        })
                                    })
                                    .or_else(|| world.session.active_map_mps_bounds())
                                    .or_else(|| {
                                        world
                                            .map_runtime
                                            .active_wor()
                                            .and_then(crate::minimap::wor_mps_bounds)
                                    });
                                if let Some((mps_min, mps_max)) = mps_bounds {
                                    if let Some(proj) = crate::world_map::WorldMapProjection::new(
                                        panel, mps_min, mps_max,
                                    ) {
                                        if let Some(dest) = proj.screen_to_mps(pointer) {
                                            if let Ok(current_map_id) = u16::try_from(
                                                world.session.sim.world.subworld.subworld_id,
                                            ) {
                                                match world
                                                    .session
                                                    .start_cross_map_auto_move(current_map_id, dest)
                                                {
                                                    Ok(()) => {
                                                        world.world_map.set_last_dest(Some((
                                                            current_map_id,
                                                            dest,
                                                        )));
                                                    }
                                                    Err(err) => {
                                                        tracing::debug!(
                                                            map_id = current_map_id,
                                                            dest = ?dest,
                                                            error = %err,
                                                            "regional map click auto-move failed"
                                                        );
                                                    }
                                                }
                                            } else if matches!(
                                                world.session.request_automove(dest),
                                                Ok(true)
                                            ) {
                                                world.world_map.set_last_dest(None);
                                            }
                                        }
                                    }
                                }
                            }
                            handled_map_click = true;
                            result.consumed = true;
                            result.redraw = true;
                        }
                    }
                    if !handled_map_click
                        && !over_map_button
                        && !had_modal
                        && !self.shell.has_modal()
                        && result.actions.is_empty()
                    {
                        let legacy_minimap = self
                            .shell
                            .screens()
                            .iter()
                            .find(|s| s.hash == crate::minimap::LEGACY_MINIMAP_HASH)
                            .and_then(|s| {
                                let panel = crate::minimap::legacy_minimap_map_rect(
                                    s,
                                    self.shell.viewport(),
                                )?;
                                let hit_button = s
                                    .tree
                                    .hit_test(pointer)
                                    .and_then(|wid| s.tree.widget(wid))
                                    .is_some_and(|w| {
                                        matches!(
                                            w.class,
                                            jx2_ui::layout::WndClass::WndButton
                                                | jx2_ui::layout::WndClass::WndLabeledBtn
                                                | jx2_ui::layout::WndClass::WndLabeledButton
                                        )
                                    });
                                Some((s.id, panel, hit_button))
                            });
                        if let Some((screen_id, panel, false)) = legacy_minimap {
                            let blocked_by_shell = initial_topmost_hit_screen_hash
                                .is_some_and(|hash| hash != crate::minimap::LEGACY_MINIMAP_HASH);
                            if !blocked_by_shell && panel.contains(pointer) {
                                if let Some(screen) = self
                                    .shell
                                    .screens_mut()
                                    .iter_mut()
                                    .find(|screen| screen.id == screen_id)
                                {
                                    screen.tree.cancel_drag_and_capture();
                                }
                                if let (Some((_, local_mps)), Some(wor)) = (
                                    crate::minimap::minimap_player_position(&world.session),
                                    world.map_runtime.active_wor(),
                                ) {
                                    let (_, jpg_size) =
                                        resolve_radar_meta(self.pak_source.as_ref(), world);
                                    let hit_portal =
                                        u16::try_from(world.session.sim.world.subworld.subworld_id)
                                            .ok()
                                            .and_then(|cur_map_id| {
                                                let hotspots = world
                                                    .map_links_by_id
                                                    .get(&cur_map_id)
                                                    .map(Vec::as_slice)
                                                    .unwrap_or(&[]);
                                                let traffic = world
                                                    .search_catalog
                                                    .traffic_for_map(cur_map_id);
                                                crate::minimap::hit_compact_minimap_portal(
                                                    pointer,
                                                    panel,
                                                    local_mps,
                                                    wor,
                                                    world.map_runtime.minimap_lt_region(),
                                                    jpg_size,
                                                    hotspots,
                                                    traffic,
                                                )
                                            });
                                    if let Some(target) = hit_portal {
                                        if u32::from(target)
                                            != world.session.sim.world.subworld.subworld_id
                                        {
                                            let _ = world
                                                .session
                                                .start_cross_map_auto_move_to_map(target);
                                        }
                                    } else if let Some(dest_mps) =
                                        crate::minimap::screen_to_mps_compact_minimap(
                                            pointer,
                                            panel,
                                            local_mps,
                                            wor,
                                            world.map_runtime.minimap_lt_region(),
                                            jpg_size,
                                        )
                                    {
                                        let dest = (dest_mps.x, dest_mps.y);
                                        if let Ok(current_map_id) = u16::try_from(
                                            world.session.sim.world.subworld.subworld_id,
                                        ) {
                                            match world
                                                .session
                                                .start_cross_map_auto_move(current_map_id, dest)
                                            {
                                                Ok(()) => {
                                                    world.world_map.set_last_dest(Some((
                                                        current_map_id,
                                                        dest,
                                                    )));
                                                }
                                                Err(err) => {
                                                    tracing::debug!(
                                                        map_id = current_map_id,
                                                        dest = ?dest,
                                                        error = %err,
                                                        "compact minimap click auto-move failed"
                                                    );
                                                }
                                            }
                                        } else if matches!(
                                            world.session.request_automove(dest),
                                            Ok(true)
                                        ) {
                                            world.world_map.set_last_dest(None);
                                        }
                                    }
                                }
                                result.consumed = true;
                                result.redraw = true;
                            }
                        }
                    }
                    let mut world_map_search_clicked = false;
                    if !self.shell.has_modal() {
                        let topmost_world_map_idx = self
                            .shell
                            .screens()
                            .iter()
                            .enumerate()
                            .rev()
                            .take_while(|(_, s)| self.shell.accepts_input(s.id))
                            .find(|(_, s)| s.tree.hit_test(pointer).is_some())
                            .filter(|(_, s)| s.hash == crate::world_map::LEGACY_WORLD_MAP_HASH)
                            .map(|(idx, _)| idx);
                        if let Some(screen_idx) = topmost_world_map_idx {
                            let pick = {
                                let screen = &self.shell.screens()[screen_idx];
                                crate::world_map::handle_world_map_search_click(
                                    screen,
                                    pointer,
                                    &mut world.world_map_search,
                                    &world.search_catalog,
                                )
                            };
                            if let Some(pick) = pick {
                                if let crate::world_map::WorldMapSearchPick::Npc { map_id, mps } =
                                    pick
                                {
                                    let _ = world
                                        .session
                                        .start_cross_map_auto_move(map_id, (mps.x, mps.y));
                                    world
                                        .world_map
                                        .set_last_dest(Some((map_id, (mps.x, mps.y))));
                                }
                                let screen = &mut self.shell.screens_mut()[screen_idx];
                                crate::world_map::sync_world_map_search_widgets(
                                    screen,
                                    &world.world_map_search,
                                    &world.search_catalog,
                                );
                                world_map_search_clicked = true;
                                result.consumed = true;
                                result.redraw = true;
                            }
                        }
                    }
                    if !world_map_search_clicked
                        && !self.shell.has_modal()
                        && result.actions.is_empty()
                    {
                        let legacy_world_target = self
                            .shell
                            .screens()
                            .iter()
                            .rev()
                            .take_while(|s| self.shell.accepts_input(s.id))
                            .find(|s| s.tree.hit_test(pointer).is_some())
                            .filter(|s| s.hash == crate::world_map::LEGACY_WORLD_MAP_HASH)
                            .and_then(|s| {
                                crate::world_map::hit_legacy_world_map_entry(
                                    s,
                                    world
                                        .map_links_by_id
                                        .get(&0)
                                        .map(Vec::as_slice)
                                        .unwrap_or(&[]),
                                    pointer,
                                )
                                .map(|target_map_id| (s.id, target_map_id))
                            });
                        if let Some((screen_id, target_map_id)) = legacy_world_target {
                            if let Some(screen) = self
                                .shell
                                .screens_mut()
                                .iter_mut()
                                .find(|screen| screen.id == screen_id)
                            {
                                screen.tree.cancel_drag_and_capture();
                            }
                            if u32::from(target_map_id)
                                != world.session.sim.world.subworld.subworld_id
                            {
                                let _ = world
                                    .session
                                    .start_cross_map_auto_move_to_map(target_map_id);
                            }
                            result.consumed = true;
                            result.redraw = true;
                        }
                    }
                    if !self.shell.has_modal() {
                        match world.session.npc_dialog_view() {
                            Some(view @ ActiveNpcDialogView::Say { .. }) => {
                                if let Some(idx) = npc_dialog_panel::hit_msg_sel_row(
                                    &self.shell,
                                    pointer,
                                    &view,
                                    metrics,
                                ) {
                                    let _ = world.session.npc_dialog_confirm_option(idx);
                                    let _ = close_screen_by_hash(
                                        &mut self.shell,
                                        npc_dialog_panel::LEGACY_NPC_MSG_SEL_HASH,
                                    );
                                    let _ = close_screen_by_hash(
                                        &mut self.shell,
                                        npc_dialog_panel::NPC_MSG_SEL_HASH,
                                    );
                                    result.consumed = true;
                                    result.redraw = true;
                                }
                            }
                            Some(ActiveNpcDialogView::Talk { .. })
                                if npc_dialog_panel::hit_talk_info_panel(&self.shell, pointer) =>
                            {
                                if world.session.npc_dialog_advance_talk() {
                                    let dialog_view = world.session.npc_dialog_view();
                                    let input_view = world.session.common_input_view().cloned();
                                    npc_dialog_panel::sync_npc_dialog_widgets(
                                        &mut self.shell,
                                        dialog_view.as_ref(),
                                        input_view.as_ref(),
                                        |hash| sprite_exists_in_pak(self.pak_source.as_ref(), hash),
                                    );
                                    npc_dialog_panel::sync_talk_portrait_widget(
                                        &mut self.shell,
                                        world.session.npc_dialog_talk_portrait_spr(),
                                        world.session.npc_dialog_talk_speaker_npc_id(),
                                        |hash| sprite_exists_in_pak(self.pak_source.as_ref(), hash),
                                    );
                                } else {
                                    let _ = close_screen_by_hash(
                                        &mut self.shell,
                                        npc_dialog_panel::LEGACY_NPC_TALK_INFO_HASH,
                                    );
                                    let _ = close_screen_by_hash(
                                        &mut self.shell,
                                        npc_dialog_panel::LEGACY_NPC_TALK_INFO2_HASH,
                                    );
                                    let _ = close_screen_by_hash(
                                        &mut self.shell,
                                        npc_dialog_panel::NPC_TALK_INFO_HASH,
                                    );
                                }
                                result.consumed = true;
                                result.redraw = true;
                            }
                            _ => {}
                        }
                        if !result.consumed && world.session.countdown_dialog_view().is_some() {
                            let hit_choice = self
                                .shell
                                .screens()
                                .iter()
                                .rev()
                                .find(|s| npc_dialog_panel::is_countdown_dialog_hash(s.hash))
                                .and_then(|s| npc_dialog_panel::hit_countdown_button(s, pointer));
                            if let Some(choice) = hit_choice {
                                let _ = world.session.confirm_countdown_choice(choice);
                                let _ = close_screen_by_hash(
                                    &mut self.shell,
                                    npc_dialog_panel::LEGACY_COUNTDOWN_DIALOG_HASH,
                                );
                                let _ = close_screen_by_hash(
                                    &mut self.shell,
                                    npc_dialog_panel::COUNTDOWN_DIALOG_HASH,
                                );
                                result.consumed = true;
                                result.redraw = true;
                            }
                        }
                    }
                    if !result.consumed && !had_modal && !self.shell.has_modal() {
                        let party_hud_members = world.session.party_hud_members();
                        let local_dw_id = skill_screen::local_player_dw_id(&world.session);
                        if let Some(member) = party::hit_party_hud_member(
                            &self.shell,
                            &party_hud_members,
                            local_dw_id,
                            pointer,
                        ) {
                            if modifiers.control {
                                let _ =
                                    world.session.sim.world.select_entity_by_dw_id(member.dw_id);
                            } else {
                                let _ = prefill_chat_input(
                                    &mut self.shell,
                                    self.pak_source.as_ref(),
                                    now_ms,
                                    &format!("/{} ", member.name),
                                );
                            }
                            result.consumed = true;
                            result.redraw = true;
                        }
                    }
                    if !result.consumed
                        && !had_modal
                        && !over_map_button
                        && !self.shell.has_modal()
                        && !is_pointer_blocked_by_synthetic_map(&self.shell, world, pointer)
                        && !self.shell.is_input_consumed_at(pointer)
                    {
                        if let Some(sk) = mouse_event_to_shortcut(MouseButton::Left, modifiers) {
                            let cmds = match world.shortcuts.trigger_key(sk) {
                                Ok(cmds) => cmds,
                                Err(err) => {
                                    tracing::warn!(
                                        error = %err,
                                        button = ?MouseButton::Left,
                                        "mouse shortcut Lua execution failed"
                                    );
                                    Vec::new()
                                }
                            };
                            if !cmds.is_empty()
                                && !Self::is_direct_viewport_mouse_action(MouseButton::Left, &cmds)
                            {
                                pending_mouse_shortcut_cmds = cmds;
                                result.consumed = true;
                                result.redraw = true;
                            }
                        }
                    }
                    if !result.consumed
                        && !had_modal
                        && !over_map_button
                        && !self.shell.has_modal()
                        && !is_pointer_blocked_by_synthetic_map(&self.shell, world, pointer)
                        && !self.shell.is_input_consumed_at(pointer)
                    {
                        sync_world_camera_to_local_player(world);
                        let stalling_body = player_interact::pick_world_other_player(
                            &world.session,
                            &world.camera,
                            pointer,
                        )
                        .filter(|(_, _, can_inspect_stall)| *can_inspect_stall)
                        .map(|(seller_dw_id, _, _)| seller_dw_id);
                        if let Some(seller_dw_id) = stalling_body.or_else(|| {
                            player_interact::pick_world_stall_banner(
                                &world.session,
                                &world.camera,
                                pointer,
                            )
                        }) {
                            pending_stall_inspect = Some(seller_dw_id);
                            result.consumed = true;
                            result.redraw = true;
                        } else if let Some(dw_id) =
                            world_picking::pick_world_entity(&world.session, &world.camera, pointer)
                        {
                            let is_hostile = is_world_entity_hostile(&world.session, dw_id);
                            let is_friendly_npc =
                                !is_hostile && is_world_entity_dialog_npc(&world.session, dw_id);
                            if is_hostile {
                                let _ = world.session.sim.world.select_entity_by_dw_id(dw_id);
                                if let Some(audio) = self.audio.as_ref() {
                                    audio.play_ui_sfx(8);
                                }
                                let outcome = world.session.handle_combat_action(
                                    CombatAction::MouseAction { logical: *logical },
                                    &world.camera,
                                    Some(dw_id),
                                    None,
                                );
                                push_cast_rejection_notice(world, outcome, now_ms);
                                result.consumed = true;
                                result.redraw = true;
                            } else if is_friendly_npc
                                && world.session.request_talk_to_npc(dw_id).is_ok()
                            {
                                if let Some(audio) = self.audio.as_ref() {
                                    audio.play_ui_sfx(8);
                                }
                                result.consumed = true;
                                result.redraw = true;
                            } else {
                                let _ = world.session.sim.world.select_entity_by_dw_id(dw_id);
                                result.redraw = true;
                            }
                        } else if let Some(obj_id) = world_picking::pick_ground_object(
                            &world.session,
                            &world.camera,
                            pointer,
                        ) {
                            let _ = world.session.request_pick_obj(obj_id);
                            result.consumed = true;
                            result.redraw = true;
                        } else {
                            if world.session.sim.world.local_player.is_some() {
                                world.left_world_move_held = true;
                                world.last_hold_move_ms = now_ms;
                            }
                            let outcome = world.session.handle_combat_action(
                                CombatAction::MouseAction { logical: *logical },
                                &world.camera,
                                None,
                                None,
                            );
                            push_cast_rejection_notice(world, outcome, now_ms);
                            result.redraw = true;
                        }
                    }
                }
                InputEvent::MouseDown {
                    button: MouseButton::Right,
                    logical,
                } => {
                    world.left_world_move_held = false;
                    if clear_pending_skill_drag(&mut self.shell, &mut world.skill_ui) {
                        result.consumed = true;
                        result.redraw = true;
                    }
                    let pointer = PointI::from(*logical);
                    if !result.consumed
                        && !had_modal
                        && !self.shell.has_modal()
                        && !is_pointer_blocked_by_synthetic_map(&self.shell, world, pointer)
                        && !self.shell.is_input_consumed_at(pointer)
                    {
                        if let Some(sk) = mouse_event_to_shortcut(MouseButton::Right, modifiers) {
                            let cmds = match world.shortcuts.trigger_key(sk) {
                                Ok(cmds) => cmds,
                                Err(err) => {
                                    tracing::warn!(
                                        error = %err,
                                        button = ?MouseButton::Right,
                                        "mouse shortcut Lua execution failed"
                                    );
                                    Vec::new()
                                }
                            };
                            if !cmds.is_empty()
                                && !Self::is_direct_viewport_mouse_action(MouseButton::Right, &cmds)
                            {
                                pending_mouse_shortcut_cmds = cmds;
                                result.consumed = true;
                                result.redraw = true;
                            }
                        }
                    }
                    if !result.consumed
                        && !had_modal
                        && !self.shell.has_modal()
                        && !is_pointer_blocked_by_synthetic_map(&self.shell, world, pointer)
                        && !self.shell.is_input_consumed_at(pointer)
                    {
                        sync_world_camera_to_local_player(world);
                        if modifiers.control {
                            if let Some((target_dw_id, target_name, can_inspect_stall)) =
                                player_interact::pick_world_other_player(
                                    &world.session,
                                    &world.camera,
                                    pointer,
                                )
                            {
                                let party_role = world.session.party_view().role;
                                world.player_menu =
                                    Some(player_interact::ExtendedPlayerSocialMenuState {
                                        target_dw_id,
                                        target_name,
                                        anchor: self.last_cursor,
                                        can_inspect_stall,
                                        party_action: player_interact::party_action_for_target(
                                            party_role,
                                            target_dw_id,
                                        ),
                                    });
                                result.consumed = true;
                                result.redraw = true;
                            } else if world.player_menu.take().is_some() {
                                result.redraw = true;
                            }
                        } else if world.player_menu.take().is_some() {
                            result.consumed = true;
                            result.redraw = true;
                        } else {
                            let picked = world_picking::pick_world_entity_for_right_skill(
                                &world.session,
                                &world.camera,
                                pointer,
                            );
                            if let Some(dw_id) = picked {
                                let _ = world.session.sim.world.select_entity_by_dw_id(dw_id);
                            }
                            let action = if modifiers.shift {
                                CombatAction::MouseForce1Continue { logical: *logical }
                            } else {
                                CombatAction::MouseForce1 { logical: *logical }
                            };
                            let outcome = world.session.handle_combat_action(
                                action,
                                &world.camera,
                                picked,
                                None,
                            );
                            push_cast_rejection_notice(world, outcome, now_ms);
                            result.consumed = true;
                            result.redraw = true;
                        }
                    }
                }
                InputEvent::MouseDown {
                    button: MouseButton::Middle,
                    logical,
                } => {
                    let pointer = PointI::from(*logical);
                    if !result.consumed
                        && !had_modal
                        && !self.shell.has_modal()
                        && !is_pointer_blocked_by_synthetic_map(&self.shell, world, pointer)
                        && !self.shell.is_input_consumed_at(pointer)
                    {
                        if let Some(sk) = mouse_event_to_shortcut(MouseButton::Middle, modifiers) {
                            let cmds = match world.shortcuts.trigger_key(sk) {
                                Ok(cmds) => cmds,
                                Err(err) => {
                                    tracing::warn!(
                                        error = %err,
                                        button = ?MouseButton::Middle,
                                        "mouse shortcut Lua execution failed"
                                    );
                                    Vec::new()
                                }
                            };
                            if !cmds.is_empty()
                                && !Self::is_direct_viewport_mouse_action(
                                    MouseButton::Middle,
                                    &cmds,
                                )
                            {
                                pending_mouse_shortcut_cmds = cmds;
                                result.consumed = true;
                                result.redraw = true;
                            }
                        }
                    }
                }
                InputEvent::MouseUp {
                    button: MouseButton::Left,
                    ..
                } => {
                    world.left_world_move_held = false;
                    if let Some(drag) = world.storage_ui.pending_drag.take() {
                        let dragged = (self.last_cursor.x - drag.origin.x).abs() >= DRAG_THRESHOLD
                            || (self.last_cursor.y - drag.origin.y).abs() >= DRAG_THRESHOLD;
                        if dragged
                            && !self.shell.has_modal()
                            && world.session.storage_panel_view().is_open
                        {
                            let storage_view = world.session.storage_panel_view();
                            if let Some((gx, gy)) =
                                storage::storage_cell_at(&self.shell, self.last_cursor)
                            {
                                let target = InventoryLocation {
                                    room: ROOM_STORAGE,
                                    x: gx,
                                    y: storage_view.active_page * STORAGE_GRID_HEIGHT + gy,
                                };
                                if target != drag.source {
                                    if execute_storage_drag_move(
                                        self.game_transport.is_connected(),
                                        world,
                                        drag,
                                        target,
                                    ) {
                                        if let Some(audio) = self.audio.as_ref() {
                                            audio.play_ui_sfx(3);
                                        }
                                    }
                                    result.consumed = true;
                                    result.redraw = true;
                                }
                            } else if drag.source.room == ROOM_STORAGE {
                                if let Some((bx, by)) = f4_bag_cell_at_for_page(
                                    &self.shell,
                                    self.last_cursor,
                                    world.controller.ext_bag_page(),
                                ) {
                                    let target = InventoryLocation {
                                        room: ROOM_BAG,
                                        x: bx,
                                        y: by,
                                    };
                                    if execute_storage_drag_move(
                                        self.game_transport.is_connected(),
                                        world,
                                        drag,
                                        target,
                                    ) {
                                        if let Some(audio) = self.audio.as_ref() {
                                            audio.play_ui_sfx(3);
                                        }
                                    }
                                    result.consumed = true;
                                    result.redraw = true;
                                }
                            }
                        }
                    }
                }
                InputEvent::MouseMove { logical, .. } => {
                    if world.skill_ui.pending_drag.is_some() {
                        result.redraw = true;
                    }
                    let pointer = PointI::from(*logical);
                    let sys_msg_hit = visible_sys_msg_slot(&self.shell, pointer);
                    if world.sys_msg_centre.set_hovered_slot(sys_msg_hit) {
                        if let Some(s) = self
                            .shell
                            .screens_mut()
                            .iter_mut()
                            .find(|s| s.hash == world_huds::LEGACY_SYS_MSG_CENTRE_HASH)
                        {
                            world_huds::sync_sys_msg_centre_hud(s, &world.sys_msg_centre);
                        }
                        result.redraw = true;
                    }

                    let next_panel_item_hover =
                        resolve_hovered_panel_item(&self.shell, world, pointer).map(|(k, _)| k);
                    if world
                        .panel_item_tooltips
                        .update(next_panel_item_hover, now_ms)
                    {
                        result.redraw = true;
                    }
                    let next_wm_hover = if self.shell.has_modal() {
                        None
                    } else {
                        self.shell
                            .screens()
                            .iter()
                            .rev()
                            .take_while(|s| self.shell.accepts_input(s.id))
                            .find(|s| s.tree.hit_test(pointer).is_some())
                            .filter(|s| s.hash == crate::world_map::LEGACY_WORLD_MAP_HASH)
                            .and_then(|s| {
                                let hotspots = world
                                    .map_links_by_id
                                    .get(&0)
                                    .map(Vec::as_slice)
                                    .unwrap_or(&[]);
                                crate::world_map::hit_legacy_world_map_hover_tooltip(
                                    s,
                                    hotspots,
                                    &world.search_catalog,
                                    pointer,
                                )
                                .map(|(id, _)| id)
                            })
                    };
                    if world.world_map_tooltips.update(next_wm_hover, now_ms) {
                        result.redraw = true;
                    }
                    let next_skill_hover = skill_screen::resolve_hovered_skill(
                        &self.shell,
                        &world.session,
                        &world.skill_ui,
                        pointer,
                    );
                    if world.skill_ui.hovered_skill != next_skill_hover
                        || next_skill_hover.is_some()
                    {
                        world.skill_ui.hovered_skill = next_skill_hover;
                        result.redraw = true;
                    }
                    let next_book_hover = skill_screen::resolve_hovered_book_appendix(
                        &self.shell,
                        &world.session,
                        &world.skill_ui,
                        pointer,
                    );
                    if world.skill_ui.hovered_book_appendix != next_book_hover
                        || next_book_hover.is_some()
                    {
                        world.skill_ui.hovered_book_appendix = next_book_hover;
                        result.redraw = true;
                    }
                    if !self.shell.has_modal()
                        && npc_dialog_panel::hover_msg_sel_row(
                            &self.shell,
                            &mut world.session,
                            pointer,
                            metrics,
                        )
                    {
                        result.redraw = true;
                    }
                    if !self.shell.has_modal() {
                        let party_hud_members = world.session.party_hud_members();
                        let local_dw_id = skill_screen::local_player_dw_id(&world.session);
                        if party::hit_party_hud_member(
                            &self.shell,
                            &party_hud_members,
                            local_dw_id,
                            prev_cursor,
                        )
                        .is_some()
                            || party::hit_party_hud_member(
                                &self.shell,
                                &party_hud_members,
                                local_dw_id,
                                self.last_cursor,
                            )
                            .is_some()
                        {
                            result.redraw = true;
                        }
                        let pointer = PointI::from(*logical);
                        let world_unblocked =
                            !is_pointer_blocked_by_synthetic_map(&self.shell, world, pointer)
                                && !self.shell.is_input_consumed_at(pointer);
                        let next_hover = if world_unblocked {
                            sync_world_camera_to_local_player(world);
                            world_picking::pick_world_entity(&world.session, &world.camera, pointer)
                                .map(WorldHoverTarget::Entity)
                                .or_else(|| {
                                    world_picking::pick_ground_object(
                                        &world.session,
                                        &world.camera,
                                        pointer,
                                    )
                                    .map(WorldHoverTarget::GroundObject)
                                })
                        } else {
                            None
                        };
                        if world.hovered_world_target != next_hover {
                            world.hovered_world_target = next_hover;
                            result.redraw = true;
                        }
                        if try_reissue_left_hold_move(
                            &self.shell,
                            world,
                            pointer,
                            ScreenCoord::new(logical.0, logical.1),
                            now_ms,
                        ) {
                            result.redraw = true;
                        }
                    } else {
                        if world.hovered_world_target.take().is_some() {
                            result.redraw = true;
                        }
                        world.left_world_move_held = false;
                    }
                }
                _ => {}
            }

            if self.shell.has_modal() {
                let _ = clear_pending_skill_drag(&mut self.shell, &mut world.skill_ui);
                world.storage_ui.pending_drag = None;
                world.panel_item_tooltips.hide();
                world.world_map_tooltips.hide();
            }
            if self.shell.has_modal()
                || is_pointer_blocked_by_synthetic_map(&self.shell, world, self.last_cursor)
            {
                world.left_world_move_held = false;
                world.hovered_world_target = None;
            }
            guild::sync_legacy_online_checkbox(&mut self.shell, world.guild_ui.online_only);
            let prev_overlay = world.guild_ui.active_overlay;
            if matches!(
                prev_overlay,
                guild::GuildSubOverlay::Create
                    | guild::GuildSubOverlay::Title
                    | guild::GuildSubOverlay::Operation
            ) {
                let sub_hash = match prev_overlay {
                    guild::GuildSubOverlay::Create => guild::LEGACY_TONG_CREATE_SHEET_HASH,
                    guild::GuildSubOverlay::Title => guild::LEGACY_TONG_UPDATE_TITLE_NAME_HASH,
                    _ => guild::LEGACY_TONG_ATTRIBUTES_HASH,
                };
                if open_tong_subscreen_inner(&mut self.shell, sub_hash) {
                    world.guild_ui.active_overlay = guild::GuildSubOverlay::None;
                }
            }
            if let Some(screen) = self
                .shell
                .screens_mut()
                .iter_mut()
                .find(|s| s.hash == crate::world_map::LEGACY_WORLD_MAP_HASH)
            {
                if crate::world_map::poll_world_map_search_edits(
                    screen,
                    &mut world.world_map_search,
                ) {
                    crate::world_map::sync_world_map_search_widgets(
                        screen,
                        &world.world_map_search,
                        &world.search_catalog,
                    );
                    result.redraw = true;
                }
            }
        }

        if !pending_mouse_shortcut_cmds.is_empty() {
            self.apply_script_commands(pending_mouse_shortcut_cmds, &mut result, now_ms);
            self.drain_shortcut_runtime_outputs();
        }

        if pending_toggle_stall_manage {
            let _ = self.open_stall_manage();
        }
        if let Some(seller_dw_id) = pending_stall_inspect {
            let inspect_res = self.inspect_stalling_entity(seller_dw_id);
            if let Some(world) = self.world.as_mut() {
                world.party_ui.status_banner = inspect_res.err().map(stall::format_stall_error);
            }
        }
        if let Some(target_dw_id) = pending_trade_invite {
            let trade_res = self.request_trade_with_target(target_dw_id);
            if let Some(world) = self.world.as_mut() {
                world.party_ui.status_banner = trade_res.err().map(trade::format_trade_error);
            }
        }

        if result
            .closed
            .is_some_and(|h| is_create_role_hash(h) || is_realm_select_hash(h))
        {
            sync_login_background(
                &mut self.shell,
                self.login.as_mut().map(|l| &mut l.active_login_bg),
            );
        }

        if let Some(opt_screen) = self
            .shell
            .screens()
            .iter()
            .find(|s| is_options_hash(s.hash))
        {
            if self.options.sync_volume_from_scrolls(opt_screen) {
                self.sync_options_widgets();
                result.redraw = true;
            }
        }

        self.handle_system_and_options_actions(&mut result);
        self.handle_parity_actions(&mut result, now_ms);

        if self.world.is_some() {
            let pending_scripts = std::mem::take(&mut result.scripts);
            let _ = self.shell.drain_scripts();
            for script in pending_scripts {
                if self.dispatch_rich_text_link_script(&script, &mut result, now_ms) {
                    continue;
                }
                let cmds = match self.world.as_mut().map(|world| {
                    sync_shortcut_runtime_context(world);
                    world.shortcuts.exec_script(&script)
                }) {
                    Some(Ok(cmds)) => cmds,
                    Some(Err(err)) => {
                        tracing::warn!(
                            error = %err,
                            script = %script,
                            "widget RunScript Lua execution failed"
                        );
                        Vec::new()
                    }
                    None => break,
                };
                if !cmds.is_empty() {
                    result.consumed = true;
                    result.redraw = true;
                    self.apply_script_commands(cmds, &mut result, now_ms);
                }
                self.drain_shortcut_runtime_outputs();
            }
        } else {
            let _ = self.shell.drain_scripts();
        }

        if fresh_escape
            && !result.consumed
            && !had_focused_edit
            && !self.shell.has_modal()
            && !self.shell.has_focused_edit()
            && stack_effectively_empty
        {
            self.trigger_system_escape(&mut result, false);
        }
        if let Some(world) = self.world.as_mut() {
            if self.shell.has_modal()
                || is_pointer_blocked_by_synthetic_map(&self.shell, world, self.last_cursor)
            {
                world.left_world_move_held = false;
                world.hovered_world_target = None;
            }
        }
        result
    }

    fn is_stack_effectively_empty(&self) -> bool {
        self.shell.screens().is_empty()
            || (self.world.is_some()
                && self
                    .shell
                    .screens()
                    .iter()
                    .all(|s| is_persistent_world_hud(s.hash)))
    }

    fn open_options_modal(&mut self, result: &mut ShellResult) {
        self.options.open_from(self.settings.as_deref());
        let options_hash = self.active_hash(LEGACY_OPTIONS_HASH, OPTIONS_SCREEN_HASH);
        if self.shell.open_modal(options_hash) {
            if let Some(screen) = self
                .shell
                .screens_mut()
                .iter_mut()
                .find(|s| s.hash == options_hash)
            {
                bind_legacy_screen_widgets(screen);
                self.options.load_resolutions_from_screen(screen);
            }
            if let Some(world) = self.world.as_mut() {
                world.skill_ui.hovered_skill = None;
            }
            result.opened = Some(options_hash);
            result.consumed = true;
            result.redraw = true;
        }
        self.sync_options_widgets();
    }

    fn dismiss_world_transient_escape_state(&mut self) -> bool {
        let Some(world) = self.world.as_mut() else {
            return false;
        };
        if self.shell.has_modal() {
            world.skill_ui.pending_drag = None;
            world.skill_ui.pending_drag_right_cancel = false;
            return false;
        }
        if world.skill_ui.selector.active.is_some() {
            let visible = world
                .skill_ui
                .selector
                .layout_cells(&world.session, self.shell.viewport())
                .is_some();
            world.skill_ui.selector.active = None;
            world.skill_ui.hovered_skill = None;
            if visible {
                return true;
            }
        }
        if world.player_menu.take().is_some() {
            return true;
        }
        if world.chat_ui.action_menu_open {
            world.chat_ui.action_menu_open = false;
            return true;
        }
        if clear_pending_skill_drag(&mut self.shell, &mut world.skill_ui) {
            return true;
        }
        if world.skill_ui.level_picker.is_some()
            && !self
                .shell
                .screens()
                .iter()
                .any(|s| s.hash == skill_screen::LEGACY_SELECT_SKILL_LEVEL_HASH)
        {
            let _ = close_skill_level_picker(&mut self.shell, &mut world.skill_ui);
            return true;
        }
        if world.session.merchant_shop_view().is_open && world.shop_ui.mode != shop::ShopMode::Buy {
            world.shop_ui.mode = shop::ShopMode::Buy;
            world.shop_ui.status_banner = None;
            return true;
        }
        false
    }

    fn dismiss_npc_dialog_escape_state(&mut self) -> Option<u32> {
        let world = self.world.as_mut()?;
        world.session.close_npc_dialog_local();
        let mut closed = None;
        if close_screen_by_hash(&mut self.shell, npc_dialog_panel::LEGACY_NPC_MSG_SEL_HASH) {
            closed = Some(npc_dialog_panel::LEGACY_NPC_MSG_SEL_HASH);
        } else if close_screen_by_hash(&mut self.shell, npc_dialog_panel::NPC_MSG_SEL_HASH) {
            closed = Some(npc_dialog_panel::NPC_MSG_SEL_HASH);
        }
        if close_screen_by_hash(&mut self.shell, npc_dialog_panel::LEGACY_NPC_TALK_INFO_HASH) {
            closed = Some(npc_dialog_panel::LEGACY_NPC_TALK_INFO_HASH);
        } else if close_screen_by_hash(
            &mut self.shell,
            npc_dialog_panel::LEGACY_NPC_TALK_INFO2_HASH,
        ) {
            closed = Some(npc_dialog_panel::LEGACY_NPC_TALK_INFO2_HASH);
        } else if close_screen_by_hash(&mut self.shell, npc_dialog_panel::NPC_TALK_INFO_HASH) {
            closed = Some(npc_dialog_panel::NPC_TALK_INFO_HASH);
        }
        closed
    }

    fn reconcile_closed_world_screen(&mut self, closed_hash: u32) {
        if self.world.is_none() {
            return;
        }
        if closed_hash == chat::LEGACY_FACE_SELECTOR_HASH {
            if let Some(world) = self.world.as_mut() {
                world.chat_ui.face_selector_open = false;
            }
        }
        if closed_hash == item_protection::F4_LOCK_OP_EXT_MODAL_HASH
            || is_f4_primary_hash(closed_hash)
        {
            if let Some(world) = self.world.as_mut() {
                item_protection::close_item_lock_op_modal(
                    &mut self.shell,
                    &mut world.lock_op_ext_ui,
                );
            }
        }
        if closed_hash == item_protection::F4_PROTECTION_MODAL_HASH {
            if let Some(world) = self.world.as_mut() {
                let _ = item_protection::close_f4_protection_modal(
                    &mut self.shell,
                    &mut world.protect_ui,
                );
            }
        } else if npc_dialog_panel::is_get_string_hash(closed_hash) {
            if let Some(world) = self.world.as_mut() {
                world.session.cancel_common_input_local();
                world.last_common_input_prompt = None;
            }
            let _ = close_screen_by_hash(&mut self.shell, npc_dialog_panel::LEGACY_GET_STRING_HASH);
            let _ = close_screen_by_hash(&mut self.shell, npc_dialog_panel::GET_STRING_HASH);
        } else if npc_dialog_panel::is_npc_msg_sel_hash(closed_hash)
            || npc_dialog_panel::is_npc_talk_info_hash(closed_hash)
        {
            let _ = self.dismiss_npc_dialog_escape_state();
        } else if closed_hash == LEGACY_F4_INVENTORY_HASH {
            let _ = close_screen_by_hash(&mut self.shell, LEGACY_F4_EXT_BAG_HASH);
        } else if closed_hash == skill_screen::LEGACY_SELECT_SKILL_LEVEL_HASH {
            if let Some(world) = self.world.as_mut() {
                world.skill_ui.level_picker = None;
                world.skill_ui.hovered_skill = None;
            }
        } else if skill_screen::is_f5_skills_hash(closed_hash) {
            let _ = close_screen_by_hash(&mut self.shell, skill_screen::F5_INFO_HASH);
            let _ = close_screen_by_hash(&mut self.shell, skill_screen::LEGACY_BOOK_APPENDIX_HASH);
            if let Some(world) = self.world.as_mut() {
                world.skill_ui.learn_mode = false;
                world.skill_ui.info_target = None;
                world.skill_ui.scroll_offset = 0;
                world.skill_ui.live_skill_page = 0;
                let _ = close_skill_level_picker(&mut self.shell, &mut world.skill_ui);
            }
        } else if closed_hash == crate::world_map::LEGACY_REGIONAL_MAP_HASH {
            if let Some(world) = self.world.as_mut() {
                world.world_map.set_open(false);
                world.minimap_ctrl.reset_pan();
            }
            sync_legacy_minimap_visibility(&mut self.shell);
        } else if closed_hash == crate::world_map::LEGACY_INPUT_POS_HASH {
            if let Some(world) = self.world.as_mut() {
                world.input_pos_modal.close();
                world.minimap_ctrl.des_pos_input_open = false;
            }
        } else if closed_hash == crate::world_map::LEGACY_WORLD_MAP_HASH {
            if let Some(world) = self.world.as_mut() {
                world.world_map_search = crate::world_map::WorldMapSearchState::default();
                world.world_map_tooltips.hide();
            }
        } else if ib_shop::is_ib_frame_hash(closed_hash)
            || ib_shop::is_ib_child_pad_hash(closed_hash)
        {
            if let Some(world) = self.world.as_mut() {
                world.parity.ib_shop.close_ib_frame(&mut self.shell);
            }
        }
    }

    fn trigger_system_escape(&mut self, result: &mut ShellResult, include_shell_smart_esc: bool) {
        if include_shell_smart_esc {
            if !self.shell.has_focused_edit() && self.dismiss_world_transient_escape_state() {
                result.consumed = true;
                result.redraw = true;
                return;
            }
            if let Some(hash) = self.shell.smart_esc() {
                result.closed = Some(hash);
                self.reconcile_closed_world_screen(hash);
                result.consumed = true;
                result.redraw = true;
                return;
            }
            if !self.shell.has_modal()
                && !self.shell.has_focused_edit()
                && self
                    .world
                    .as_ref()
                    .is_some_and(|world| world.session.npc_dialog_view().is_some())
            {
                if let Some(closed) = self.dismiss_npc_dialog_escape_state() {
                    result.closed = Some(closed);
                }
                result.consumed = true;
                result.redraw = true;
                return;
            }
            if !self.is_stack_effectively_empty() && !self.shell.has_focused_edit() {
                if let Some(id) = self
                    .shell
                    .screens()
                    .iter()
                    .rev()
                    .take_while(|s| self.shell.accepts_input(s.id))
                    .find(|s| s.closable)
                    .map(|s| s.id)
                {
                    let closed = self.shell.close(id);
                    result.closed = closed;
                    if let Some(hash) = closed {
                        self.reconcile_closed_world_screen(hash);
                    }
                    result.consumed = true;
                    result.redraw = true;
                    return;
                }
            }
        }

        if self.shell.has_modal()
            || self.shell.has_focused_edit()
            || !self.is_stack_effectively_empty()
        {
            return;
        }

        if self
            .shell
            .loader()
            .by_hash(crate::world_map::LEGACY_REGIONAL_MAP_HASH)
            .is_none()
        {
            if let Some(world) = self.world.as_mut() {
                if world.world_map.is_open() {
                    world.world_map.set_open(false);
                    result.consumed = true;
                    result.redraw = true;
                    return;
                }
            }
        }

        if let Some(world) = self.world.as_mut() {
            if world.session.has_active_cross_map_plan() {
                world.session.cancel_automove();
                result.consumed = true;
                result.redraw = true;
                return;
            }
        }

        let system_menu_hash = self.active_hash(LEGACY_SYSTEM_MENU_HASH, SYSTEM_MENU_HASH);
        if self.shell.open_modal(system_menu_hash) {
            if let Some(screen) = self
                .shell
                .screens_mut()
                .iter_mut()
                .find(|s| s.hash == system_menu_hash)
            {
                bind_legacy_screen_widgets(screen);
            }
            if let Some(world) = self.world.as_mut() {
                world.skill_ui.hovered_skill = None;
            }
            result.opened = Some(system_menu_hash);
            result.consumed = true;
            result.redraw = true;
        }
    }

    /// Default `autoexec.lua` Left/Right viewport actions already handled richly by `host.rs`
    /// (stalling inspect, ground pick, hold-move, right-skill cast, player context menu).
    fn is_direct_viewport_mouse_action(button: MouseButton, cmds: &[ScriptHostCommand]) -> bool {
        matches!(button, MouseButton::Left | MouseButton::Right)
            && !cmds.is_empty()
            && cmds.iter().all(|c| {
                matches!(
                    c,
                    ScriptHostCommand::MouseAction(
                        MouseBindingKind::Action
                            | MouseBindingKind::Force0
                            | MouseBindingKind::Force1
                            | MouseBindingKind::Menu
                    )
                )
            })
    }

    fn drain_shortcut_runtime_outputs(&mut self) {
        let Some(world) = self.world.as_mut() else {
            return;
        };
        let (say_log, talk_log, local_news, played_sfx) = {
            let mut ws = world.shortcuts.world_state_mut();
            (
                std::mem::take(&mut ws.say_log),
                std::mem::take(&mut ws.talk_log),
                std::mem::take(&mut ws.local_news),
                std::mem::take(&mut ws.played_sfx),
            )
        };
        for msg in say_log {
            world.session.push_system_message(msg);
        }
        for pages in talk_log {
            world.session.push_system_message(pages.join(" | "));
        }
        for news in local_news {
            world.session.push_local_news(news);
        }
        if let Some(audio) = self.audio.as_ref() {
            for ev in played_sfx {
                if let Some(name) = ev.name.as_deref() {
                    let _ = audio.audio().borrow_mut().play_sfx(name);
                } else if ev.sfx_id >= 0 {
                    audio.play_game_sfx(ev.sfx_id as u32);
                }
            }
        }
        world
            .session
            .set_banned_channels(world.shortcuts.registry().banned_channels());
        let ui = world.shortcuts.ui_state();
        world.chat_ui.script_chat_font_size = Some(ui.chat_font_size);
        world.chat_ui.script_channel_colors.clear();
        for (channel_name, (fg, _bg)) in &ui.channel_text_colors {
            if let Some(rgb) = chat::parse_script_rgb(fg) {
                world
                    .chat_ui
                    .script_channel_colors
                    .insert(channel_name.clone(), rgb);
            }
        }
        world.parity.bounty.emote_templates.clear();
        for binding in ui.emotes.values() {
            if !binding.key.trim().is_empty() {
                world.parity.bounty.emote_templates.insert(
                    binding.key.trim().to_ascii_lowercase(),
                    binding.message.clone(),
                );
            }
            if !binding.command.trim().is_empty() {
                world.parity.bounty.emote_templates.insert(
                    binding.command.trim().to_ascii_lowercase(),
                    binding.message.clone(),
                );
            }
        }
    }

    /// Drains queued `S2C 0x28/08` `DoScriptAction::OpenWindow` commands through `apply_script_commands`.
    /// See `docs/evidence/server-driven-ui-and-s2c-multiplexers.md` §1 (`0x008fbba0`).
    fn drain_and_apply_do_script_actions(&mut self, now_ms: u32) {
        let Some(world) = self.world.as_mut() else {
            return;
        };
        let cmds: Vec<ScriptHostCommand> = world
            .session
            .drain_do_script_actions()
            .into_iter()
            .filter_map(|action| match action {
                DoScriptAction::OpenWindow { target } => Some(ScriptHostCommand::OpenWindow {
                    target,
                    args: Vec::new(),
                }),
                _ => None,
            })
            .collect();
        if !cmds.is_empty() {
            let mut result = ShellResult::default();
            self.apply_script_commands(cmds, &mut result, now_ms);
        }
    }

    fn dispatch_rich_text_link_script(
        &mut self,
        script: &str,
        result: &mut ShellResult,
        now_ms: u32,
    ) -> bool {
        let Some(cmd) = parse_rich_text_link_script(script) else {
            return false;
        };
        match cmd {
            RichTextLinkCommand::OpenTarget(target) => {
                self.apply_script_commands(
                    vec![ScriptHostCommand::OpenWindow {
                        target,
                        args: Vec::new(),
                    }],
                    result,
                    now_ms,
                );
            }
            RichTextLinkCommand::ActionPoint { npc_name, action } => {
                if let Some(world) = self.world.as_mut() {
                    let point = jx2_quest::QuestActionPoint {
                        npc_name,
                        action,
                        display_text: String::new(),
                    };
                    let _ = world.session.navigate_to_quest_action_point(&point);
                }
            }
            RichTextLinkCommand::InspectItem {
                genre,
                detail,
                particular,
            } => {
                if let Some(world) = self.world.as_mut() {
                    let key = jx2_item::ItemKey {
                        genre,
                        detail,
                        particular,
                    };
                    if let Some(catalog) = world.session.item_catalog() {
                        if let Some(template) = catalog.get(key) {
                            let lines =
                                jx2_ui::build_item_tooltip_lines(&jx2_ui::ItemTooltipInput {
                                    key,
                                    template: Some(template),
                                    instance: None,
                                    equipped: false,
                                    tables: None,
                                    item_catalog: Some(catalog),
                                    book_appendices: world.session.book_appendix_catalog(),
                                    player: None,
                                    permission_ctx: None,
                                    skill_name: None,
                                    panel_price: None,
                                    book_affinity_bonus: None,
                                    enhance_catalog: world.session.enhance_catalog(),
                                });
                            world.chat_ui.active_item_link_tooltip =
                                Some((self.last_cursor, lines));
                        }
                    }
                }
            }
        }
        result.consumed = true;
        result.redraw = true;
        true
    }

    pub(crate) fn apply_script_commands(
        &mut self,
        cmds: Vec<ScriptHostCommand>,
        result: &mut ShellResult,
        now_ms: u32,
    ) {
        for cmd in cmds {
            match cmd {
                ScriptHostCommand::OpenWindow { target, args } => {
                    match classify_open_target(&target) {
                        OpenTarget::System => {
                            self.trigger_system_escape(result, true);
                        }
                        OpenTarget::Options => {
                            self.open_options_modal(result);
                        }
                        OpenTarget::StatusF3 => {
                            let f3_hash = self.active_hash(LEGACY_F3_FRAME_HASH, F3_EQUIPMENT_HASH);
                            toggle_normal_screen(&mut self.shell, f3_hash, result);
                            if result.opened == Some(f3_hash) {
                                if let Some(screen) = self
                                    .shell
                                    .screens_mut()
                                    .iter_mut()
                                    .find(|s| s.hash == f3_hash)
                                {
                                    bind_legacy_world_screen(screen, self.pak_source.as_ref());
                                    if f3_hash == LEGACY_F3_FRAME_HASH {
                                        if let Some(world) = self.world.as_mut() {
                                            on_legacy_f3_opened(world, screen);
                                        }
                                    }
                                }
                            }
                        }
                        OpenTarget::MasterPrentice => {
                            let f3_hash = self.active_hash(LEGACY_F3_FRAME_HASH, F3_EQUIPMENT_HASH);
                            if !self.shell.screens().iter().any(|s| s.hash == f3_hash)
                                && self.shell.open(f3_hash)
                            {
                                result.opened = Some(f3_hash);
                            }
                            result.consumed = true;
                            result.redraw = true;
                            if let Some(screen) = self
                                .shell
                                .screens_mut()
                                .iter_mut()
                                .find(|s| s.hash == f3_hash)
                            {
                                if result.opened == Some(f3_hash) {
                                    bind_legacy_world_screen(screen, self.pak_source.as_ref());
                                }
                                if f3_hash == LEGACY_F3_FRAME_HASH {
                                    if let Some(world) = self.world.as_mut() {
                                        sync_f3_secondary_tab_gating(world, Some(screen));
                                        if !world.session.is_master_prentice_enabled() {
                                            world.session.request_master_prentice_sync();
                                            world
                                                .controller
                                                .set_f3_master_prentice_enabled(Some(screen), true);
                                        }
                                        world.controller.set_f3_tab(screen, 3);
                                    }
                                }
                            }
                        }
                        OpenTarget::ItemsF4 => {
                            let f4_hash =
                                self.active_hash(LEGACY_F4_INVENTORY_HASH, F4_INVENTORY_HASH);
                            toggle_normal_screen(&mut self.shell, f4_hash, result);
                            if result.opened == Some(f4_hash) {
                                if let Some(screen) = self
                                    .shell
                                    .screens_mut()
                                    .iter_mut()
                                    .find(|s| s.hash == f4_hash)
                                {
                                    bind_legacy_world_screen(screen, self.pak_source.as_ref());
                                }
                            } else if result.closed == Some(LEGACY_F4_INVENTORY_HASH) {
                                let _ =
                                    close_screen_by_hash(&mut self.shell, LEGACY_F4_EXT_BAG_HASH);
                            }
                        }
                        OpenTarget::SkillsF5 => {
                            let f5_hash = self.active_hash(
                                skill_screen::LEGACY_F5_FRAME_HASH,
                                skill_screen::F5_SKILLS_HASH,
                            );
                            if let Some(world) = self.world.as_mut() {
                                sync_legacy_f5_route_layout(
                                    &mut self.shell,
                                    world,
                                    self.legacy_f5_assets.as_ref(),
                                    self.pak_source.as_ref(),
                                );
                                toggle_normal_screen(&mut self.shell, f5_hash, result);
                                if result.opened == Some(f5_hash) {
                                    if let Some(screen) = self
                                        .shell
                                        .screens_mut()
                                        .iter_mut()
                                        .find(|s| s.hash == f5_hash)
                                    {
                                        bind_legacy_world_screen(screen, self.pak_source.as_ref());
                                        skill_screen::set_f5_tab(&mut world.skill_ui, screen, 0);
                                    }
                                    world.skill_ui.scroll_offset = 0;
                                    world.skill_ui.learn_mode = false;
                                    world.skill_ui.live_skill_page = 0;
                                    let _ = close_skill_level_picker(
                                        &mut self.shell,
                                        &mut world.skill_ui,
                                    );
                                } else if result.closed == Some(f5_hash) {
                                    world.skill_ui.scroll_offset = 0;
                                    world.skill_ui.learn_mode = false;
                                    world.skill_ui.live_skill_page = 0;
                                    let _ = close_screen_by_hash(
                                        &mut self.shell,
                                        skill_screen::F5_INFO_HASH,
                                    );
                                    let _ = close_screen_by_hash(
                                        &mut self.shell,
                                        skill_screen::LEGACY_BOOK_APPENDIX_HASH,
                                    );
                                    world.skill_ui.info_target = None;
                                    let _ = close_skill_level_picker(
                                        &mut self.shell,
                                        &mut world.skill_ui,
                                    );
                                }
                            }
                        }
                        open_target @ (OpenTarget::LeftSkill | OpenTarget::RightSkill) => {
                            let target_mode = if matches!(open_target, OpenTarget::LeftSkill) {
                                skill_screen::SkillBarSelectorMode::Left
                            } else {
                                skill_screen::SkillBarSelectorMode::Right
                            };
                            let prev_active = self
                                .world
                                .as_ref()
                                .and_then(|world| world.skill_ui.selector.active);
                            let mut next_selector =
                                self.build_skill_tree_popup_selector(prev_active);
                            if let Some(world) = self.world.as_mut() {
                                let has_candidates =
                                    skill_screen::SkillBarSelectorState::has_candidates(
                                        &world.session,
                                        target_mode,
                                    );
                                next_selector.active =
                                    if !has_candidates || prev_active == Some(target_mode) {
                                        None
                                    } else {
                                        Some(target_mode)
                                    };
                                world.skill_ui.selector = next_selector;
                                world.skill_ui.hovered_skill = None;
                                result.consumed = true;
                                result.redraw = true;
                            }
                        }
                        OpenTarget::TaskNoteF11 => {
                            let quest_hash = self.active_hash(
                                quest_log::LEGACY_F11_QUEST_FRAME_HASH,
                                quest_log::F11_QUEST_LOG_HASH,
                            );
                            if let Some(world) = self.world.as_mut() {
                                toggle_normal_screen(&mut self.shell, quest_hash, result);
                                if result.opened == Some(quest_hash) {
                                    if let Some(screen) = self
                                        .shell
                                        .screens_mut()
                                        .iter_mut()
                                        .find(|s| s.hash == quest_hash)
                                    {
                                        bind_legacy_world_screen(screen, self.pak_source.as_ref());
                                    }
                                    world.quest_ui = quest_log::QuestLogUiState::default();
                                } else if result.closed == Some(quest_hash) {
                                    world.quest_ui = quest_log::QuestLogUiState::default();
                                }
                            }
                        }
                        OpenTarget::TeamParty => {
                            let party_hash = self.active_hash(
                                party::LEGACY_PARTY_PANEL_HASH,
                                party::PARTY_PANEL_HASH,
                            );
                            if let Some(world) = self.world.as_mut() {
                                toggle_normal_screen(&mut self.shell, party_hash, result);
                                if result.opened == Some(party::LEGACY_PARTY_PANEL_HASH) {
                                    if let Some(screen) = self
                                        .shell
                                        .screens_mut()
                                        .iter_mut()
                                        .find(|s| s.hash == party::LEGACY_PARTY_PANEL_HASH)
                                    {
                                        bind_legacy_world_screen(screen, self.pak_source.as_ref());
                                    }
                                    let party_view = world.session.party_view();
                                    party::sync_legacy_party_widgets(&mut self.shell, &party_view);
                                }
                                if result.opened == Some(party_hash)
                                    || result.closed == Some(party_hash)
                                {
                                    world.party_ui = party::PartyUiState::default();
                                }
                            }
                        }
                        OpenTarget::GuildManager => {
                            if let Some(world) = self.world.as_mut() {
                                let _ = toggle_guild_panel_inner(
                                    &mut self.shell,
                                    self.pak_source.as_ref(),
                                    world,
                                    result,
                                );
                                if result.opened.is_some_and(guild::is_guild_panel_hash) {
                                    maybe_trigger_initial_guild_sync(
                                        world,
                                        self.game_transport.is_connected(),
                                    );
                                }
                            }
                        }
                        OpenTarget::WorldMap => {
                            if self
                                .shell
                                .loader()
                                .by_hash(crate::world_map::LEGACY_WORLD_MAP_HASH)
                                .is_some()
                            {
                                if close_screen_by_hash(
                                    &mut self.shell,
                                    crate::world_map::LEGACY_WORLD_MAP_HASH,
                                ) {
                                    if let Some(world) = self.world.as_mut() {
                                        world.world_map_search =
                                            crate::world_map::WorldMapSearchState::default();
                                        world.world_map_tooltips.hide();
                                    }
                                    result.closed = Some(crate::world_map::LEGACY_WORLD_MAP_HASH);
                                } else {
                                    open_legacy_world_map(
                                        &mut self.shell,
                                        self.pak_source.as_ref(),
                                        result,
                                    );
                                }
                                result.consumed = true;
                                result.redraw = true;
                            }
                        }
                        OpenTarget::RegionalMap => {
                            if let Some(world) = self.world.as_mut() {
                                if self
                                    .shell
                                    .loader()
                                    .by_hash(crate::world_map::LEGACY_REGIONAL_MAP_HASH)
                                    .is_some()
                                {
                                    if !close_legacy_regional_map(&mut self.shell, world, result) {
                                        open_legacy_regional_map(
                                            &mut self.shell,
                                            world,
                                            self.pak_source.as_ref(),
                                            result,
                                        );
                                    }
                                } else {
                                    world.world_map.toggle();
                                }
                                result.consumed = true;
                                result.redraw = true;
                            }
                        }
                        OpenTarget::NoopStub | OpenTarget::Unsupported => {
                            tracing::debug!(target = %target, "ignored Open() target");
                        }
                        OpenTarget::Chat => {
                            if focus_chat_edit(&mut self.shell, self.pak_source.as_ref(), now_ms) {
                                result.consumed = true;
                                result.redraw = true;
                            }
                        }
                        OpenTarget::Stall => {
                            if self.open_stall_manage() {
                                result.consumed = true;
                                result.redraw = true;
                            }
                        }
                        OpenTarget::Trade => {
                            if self
                                .shell
                                .screens()
                                .iter()
                                .any(|s| trade::is_trade_panel_hash(s.hash))
                            {
                                let _ = close_screen_by_hash(
                                    &mut self.shell,
                                    trade::LEGACY_TRADE_PANEL_HASH,
                                );
                                let _ =
                                    close_screen_by_hash(&mut self.shell, trade::TRADE_PANEL_HASH);
                                result.consumed = true;
                                result.redraw = true;
                            } else {
                                let target_dw_id = self
                                    .world
                                    .as_ref()
                                    .and_then(|world| world.session.sim.world.selected_entity())
                                    .and_then(|k| self.world.as_ref()?.session.sim.world.get(k))
                                    .map(|e| e.dw_id);
                                match target_dw_id {
                                    Some(dw_id) => {
                                        let _ = self.request_trade_with_target(dw_id);
                                        result.consumed = true;
                                        result.redraw = true;
                                    }
                                    None => {
                                        if let Some(world) = self.world.as_mut() {
                                            world.session.push_system_message(
                                                "Select a player to trade with.",
                                            );
                                            result.consumed = true;
                                            result.redraw = true;
                                        }
                                    }
                                }
                            }
                        }
                        OpenTarget::Storage => {
                            if self
                                .shell
                                .screens()
                                .iter()
                                .any(|s| storage::is_storage_panel_hash(s.hash))
                            {
                                let _ = close_screen_by_hash(
                                    &mut self.shell,
                                    storage::LEGACY_STORAGE_PANEL_HASH,
                                );
                                let _ = close_screen_by_hash(
                                    &mut self.shell,
                                    storage::STORAGE_PANEL_HASH,
                                );
                                result.consumed = true;
                                result.redraw = true;
                            } else {
                                let storage_open = self.world.as_ref().is_some_and(|world| {
                                    world.session.storage_panel_view().is_open
                                });
                                if storage_open {
                                    let _ = open_preferred_world_screen(
                                        &mut self.shell,
                                        self.pak_source.as_ref(),
                                        self.audio.as_ref(),
                                        storage::LEGACY_STORAGE_PANEL_HASH,
                                        storage::STORAGE_PANEL_HASH,
                                        false,
                                    );
                                    result.consumed = true;
                                    result.redraw = true;
                                } else if let Some(world) = self.world.as_mut() {
                                    world.session.push_system_message(
                                        "Storage is only available at a storage NPC.",
                                    );
                                    result.consumed = true;
                                    result.redraw = true;
                                }
                            }
                        }
                        OpenTarget::GmConsole => {
                            let _ = prefill_chat_input(
                                &mut self.shell,
                                self.pak_source.as_ref(),
                                now_ms,
                                "?gm ",
                            );
                            result.consumed = true;
                            result.redraw = true;
                        }
                        other => {
                            if let Some(world) = self.world.as_mut() {
                                let vfs = Self::resolve_world_vfs(
                                    self.world_vfs_override.as_ref(),
                                    self.world_bootstrap.as_ref(),
                                );
                                let mut ctx = ParityModuleCtx {
                                    shell: &mut self.shell,
                                    session: &mut world.session,
                                    pak_source: self.pak_source.as_ref(),
                                    vfs,
                                    audio: self.audio.as_ref(),
                                    last_cursor: self.last_cursor,
                                    now_ms,
                                };
                                if world.parity.dispatch_open_target(other, &target, &mut ctx) {
                                    result.consumed = true;
                                    result.redraw = true;
                                } else {
                                    tracing::debug!(target = %target, "unhandled Open() target");
                                }
                                if other == OpenTarget::Help {
                                    if let Some(first) = args.first() {
                                        world.parity.help.apply_open_arg(first);
                                    }
                                }
                            }
                        }
                    }
                }
                ScriptHostCommand::FocusCommandLine => {
                    if focus_chat_edit(&mut self.shell, self.pak_source.as_ref(), now_ms) {
                        result.consumed = true;
                        result.redraw = true;
                    }
                }
                ScriptHostCommand::SwitchToggle { target, mode } => {
                    if let Some(world) = self.world.as_mut() {
                        let next_bool = |cur: bool| match mode {
                            Some(0) => false,
                            Some(1) => true,
                            _ => !cur,
                        };
                        match classify_switch_target(&target) {
                            SwitchTarget::Pk => {
                                // Legacy 0x006416f8: 1-arg (None or -1) toggles local pk_mode 0 <-> 1 (!cur);
                                // 2-arg sends explicit mode via C2S 0x2b sub 0. See docs/evidence/combat-modifiers-chaining-pk-and-proc-lua-parity.md.
                                let next_mode = match mode {
                                    None | Some(-1) => {
                                        let cur = world
                                            .session
                                            .sim
                                            .world
                                            .local_pk_state()
                                            .normal_pk_mode()
                                            .unwrap_or(0);
                                        u8::from(cur == 0)
                                    }
                                    Some(explicit) => (explicit as u8) & 0x0f,
                                };
                                world
                                    .session
                                    .send_pk_command(jx2_world::build_pk_mode_packet(next_mode, 0));
                                result.redraw = true;
                            }
                            SwitchTarget::Run => {
                                let session = &mut world.session;
                                match mode {
                                    Some(0) => {
                                        let _ = session.set_run_mode_synced(false);
                                    }
                                    Some(1) => {
                                        let _ = session.set_run_mode_synced(true);
                                    }
                                    _ => {
                                        let _ = session.toggle_run_mode();
                                    }
                                }
                                result.redraw = true;
                            }
                            SwitchTarget::Sit => {
                                match mode {
                                    Some(0) => {
                                        let _ = world.session.set_sit_mode(false);
                                    }
                                    Some(1) => {
                                        let _ = world.session.set_sit_mode(true);
                                    }
                                    _ => {
                                        let _ = world.session.toggle_sit();
                                    }
                                }
                                result.redraw = true;
                            }
                            SwitchTarget::Horse => {
                                match mode {
                                    Some(0) => {
                                        let _ = world.session.set_mount_mode(false);
                                    }
                                    Some(1) => {
                                        let _ = world.session.set_mount_mode(true);
                                    }
                                    _ => {
                                        let _ = world.session.toggle_mount();
                                    }
                                }
                                result.redraw = true;
                            }
                            SwitchTarget::TradeAutoReject => {
                                let next = next_bool(world.session.trade_auto_reject());
                                world.session.set_trade_auto_reject(next);
                                result.redraw = true;
                            }
                            SwitchTarget::ShowPlayerName => {
                                let o = &mut world.session.sim.overhead_options;
                                o.show_player_name = next_bool(o.show_player_name);
                                result.redraw = true;
                            }
                            SwitchTarget::ShowPlayerLife => {
                                let o = &mut world.session.sim.overhead_options;
                                o.show_player_life = next_bool(o.show_player_life);
                                result.redraw = true;
                            }
                            SwitchTarget::ShowPlayerMana => {
                                let o = &mut world.session.sim.overhead_options;
                                o.show_player_mana = next_bool(o.show_player_mana);
                                result.redraw = true;
                            }
                            SwitchTarget::ShowPlayerNumber => {
                                let o = &mut world.session.sim.overhead_options;
                                o.show_player_number = next_bool(o.show_player_number);
                                result.redraw = true;
                            }
                            SwitchTarget::SwitchAssist => {
                                world.switch_assist = next_bool(world.switch_assist);
                                result.redraw = true;
                            }
                            SwitchTarget::Combat => {
                                world.combat_stance = next_bool(world.combat_stance);
                                result.redraw = true;
                            }
                            other @ SwitchTarget::Unsupported => {
                                tracing::debug!(target = %target, "unsupported Switch() target");
                                let vfs = Self::resolve_world_vfs(
                                    self.world_vfs_override.as_ref(),
                                    self.world_bootstrap.as_ref(),
                                );
                                let mut ctx = ParityModuleCtx {
                                    shell: &mut self.shell,
                                    session: &mut world.session,
                                    pak_source: self.pak_source.as_ref(),
                                    vfs,
                                    audio: self.audio.as_ref(),
                                    last_cursor: self.last_cursor,
                                    now_ms,
                                };
                                let _ = world
                                    .parity
                                    .dispatch_switch_target(other, &target, &mut ctx);
                            }
                        }
                    }
                }
                ScriptHostCommand::ShortcutSkill(slot) => {
                    if let Some(world) = self.world.as_mut() {
                        let outcome = world.session.handle_combat_action(
                            CombatAction::ShortcutSkill(slot),
                            &world.camera,
                            None,
                            None,
                        );
                        if push_cast_rejection_notice(world, outcome, now_ms) {
                            result.redraw = true;
                        }
                    }
                }
                ScriptHostCommand::DirectShortcutSkill(slot) => {
                    if let Some(world) = self.world.as_mut() {
                        let outcome = world.session.handle_combat_action(
                            CombatAction::DirectShortcutSkill(slot),
                            &world.camera,
                            None,
                            None,
                        );
                        if push_cast_rejection_notice(world, outcome, now_ms) {
                            result.redraw = true;
                        }
                    }
                }
                ScriptHostCommand::ShortcutUseItem(slot) => {
                    if let Some(world) = self.world.as_mut() {
                        if let Some(pending) = world.skill_ui.pending_drag.take() {
                            if !self.shell.has_modal()
                                && self.shell.accepts_input(pending.screen_id)
                                && skill_screen::local_player_dw_id(&world.session)
                                    == Some(pending.local_dw_id)
                                && world
                                    .session
                                    .effective_skill_level(pending.skill_id)
                                    .is_some()
                                && slot < 8
                                && !world.skill_ui.quickbar_locked
                            {
                                let _ = world.session.assign_quickbar(
                                    world.skill_ui.quickbar_page,
                                    slot,
                                    4,
                                    pending.chosen_level,
                                    i32::from(pending.skill_id),
                                );
                            }
                            if let Some(screen) = self
                                .shell
                                .screens_mut()
                                .iter_mut()
                                .find(|s| s.id == pending.screen_id)
                            {
                                screen.tree.cancel_drag_and_capture();
                            }
                            result.redraw = true;
                        } else {
                            let active_page = world.skill_ui.quickbar_page.saturating_add(1);
                            let outcome = world.session.handle_combat_action(
                                CombatAction::ShortcutUseItemByPage {
                                    slot,
                                    page: active_page,
                                },
                                &world.camera,
                                None,
                                None,
                            );
                            if should_play_quickbar_sfx(outcome) {
                                if let Some(audio) = self.audio.as_ref() {
                                    audio.play_game_sfx(13);
                                }
                            }
                            if push_cast_rejection_notice(world, outcome, now_ms) {
                                result.redraw = true;
                            }
                        }
                    }
                }
                ScriptHostCommand::ShortcutUseItemByPage { slot, page } => {
                    if let Some(world) = self.world.as_mut() {
                        let outcome = world.session.handle_combat_action(
                            CombatAction::ShortcutUseItemByPage { slot, page },
                            &world.camera,
                            None,
                            None,
                        );
                        if should_play_quickbar_sfx(outcome) {
                            if let Some(audio) = self.audio.as_ref() {
                                audio.play_game_sfx(13);
                            }
                        }
                        if push_cast_rejection_notice(world, outcome, now_ms) {
                            result.redraw = true;
                        }
                    }
                }
                ScriptHostCommand::TravelChatTab(delta) => {
                    if let Some(world) = self.world.as_mut() {
                        let tabs = ChatTabFilter::ALL;
                        let idx = tabs
                            .iter()
                            .position(|&tab| tab == world.chat_ui.active_tab)
                            .unwrap_or(0);
                        let next_idx = if delta == 0 {
                            (idx + 1) % tabs.len()
                        } else {
                            (idx + tabs.len() - 1) % tabs.len()
                        };
                        world.chat_ui.active_tab = tabs[next_idx];
                        world.chat_ui.scroll_offset = 0;
                        result.redraw = true;
                    }
                }
                ScriptHostCommand::TravelChannel(delta) => {
                    if let Some(world) = self.world.as_mut() {
                        let step = if delta == 0 { 1 } else { -1 };
                        if apply_chat_cycle(
                            &mut self.shell,
                            self.pak_source.as_ref(),
                            world,
                            step,
                            now_ms,
                        ) {
                            result.redraw = true;
                        }
                    }
                }
                ScriptHostCommand::ClearMessage => {
                    if let Some(world) = self.world.as_mut() {
                        world.chat_ui.status_banner = None;
                        world.chat_ui.scroll_offset = 0;
                        result.redraw = true;
                    }
                }
                ScriptHostCommand::ExitGame => {
                    self.disconnect_active_sessions();
                    self.exit_requested = true;
                }
                ScriptHostCommand::ExitToLogin => {
                    self.return_to_login_from_world();
                }
                ScriptHostCommand::PickNearest => {
                    if let Some(world) = self.world.as_mut() {
                        let _ = world.session.request_pick_nearest_obj();
                    }
                }
                ScriptHostCommand::SocialAction { fn_name, target } => {
                    self.apply_social_action(&fn_name, target.as_deref(), result);
                }
                ScriptHostCommand::ZoomIn => {
                    if let Some(world) = self.world.as_mut() {
                        let prev_zoom = world.camera.zoom;
                        world
                            .map_runtime
                            .camera_controller_mut()
                            .zoom_in(&mut world.camera, WORLD_CAMERA_ZOOM_STEP);
                        result.consumed = true;
                        if world.camera.zoom != prev_zoom {
                            result.redraw = true;
                        }
                    }
                }
                ScriptHostCommand::ZoomOut => {
                    if let Some(world) = self.world.as_mut() {
                        let prev_zoom = world.camera.zoom;
                        world
                            .map_runtime
                            .camera_controller_mut()
                            .zoom_out(&mut world.camera, WORLD_CAMERA_ZOOM_STEP);
                        result.consumed = true;
                        if world.camera.zoom != prev_zoom {
                            result.redraw = true;
                        }
                    }
                }
                ScriptHostCommand::SayPhrase(idx) => {
                    let is_connected = self.game_transport.is_connected();
                    if let Some(world) = self.world.as_mut() {
                        if let Some(text) = world
                            .shortcuts
                            .registry()
                            .phrase(usize::from(idx))
                            .map(decode_shortcut_phrase)
                            .filter(|s| !s.trim().is_empty())
                            .map(std::borrow::Cow::into_owned)
                        {
                            let send_result = if !is_connected {
                                Err(ChatSendError::Disconnected)
                            } else {
                                let chat_view = world.session.chat_view();
                                world
                                    .chat_ui
                                    .resolved_channel(&chat_view)
                                    .map(|c| c.channel_id)
                                    .ok_or(ChatSendError::ChannelNotSubscribed)
                                    .and_then(|channel_id| {
                                        world.session.request_chat_send(
                                            &ChatSendRequest::Channel { channel_id, text },
                                            now_ms,
                                        )
                                    })
                            };
                            match send_result {
                                Ok(()) => world.chat_ui.status_banner = None,
                                Err(err) => {
                                    world.chat_ui.status_banner =
                                        Some(chat::ChatUiState::format_error(err));
                                }
                            }
                            result.redraw = true;
                        }
                    }
                }
                other @ (ScriptHostCommand::MoveTo { .. }
                | ScriptHostCommand::TurnTo(_)
                | ScriptHostCommand::SwitchScreen
                | ScriptHostCommand::SetFullWindow(_)
                | ScriptHostCommand::WeaponEffectActive
                | ScriptHostCommand::PrintScreen
                | ScriptHostCommand::HoldCursor
                | ScriptHostCommand::SwitchPrivateMsgMode
                | ScriptHostCommand::SayEmote { .. }
                | ScriptHostCommand::MouseAction(_)
                | ScriptHostCommand::Set3D(_)) => {
                    if let Some(world) = self.world.as_mut() {
                        let vfs = Self::resolve_world_vfs(
                            self.world_vfs_override.as_ref(),
                            self.world_bootstrap.as_ref(),
                        );
                        let mut ctx = ParityModuleCtx {
                            shell: &mut self.shell,
                            session: &mut world.session,
                            pak_source: self.pak_source.as_ref(),
                            vfs,
                            audio: self.audio.as_ref(),
                            last_cursor: self.last_cursor,
                            now_ms,
                        };
                        if world.parity.dispatch_script_command(&other, &mut ctx) {
                            result.consumed = true;
                            result.redraw = true;
                        } else {
                            tracing::debug!(?other, "ignored ScriptHostCommand");
                        }
                    }
                }
            }
        }
        self.drain_shortcut_runtime_outputs();
    }

    fn handle_parity_actions(&mut self, result: &mut ShellResult, now_ms: u32) {
        let Some(world) = self.world.as_mut() else {
            return;
        };
        if result.actions.is_empty() {
            return;
        }
        let actions = std::mem::take(&mut result.actions);
        let mut remaining_actions = Vec::with_capacity(actions.len());
        let mut handled_scripts = Vec::new();
        {
            let vfs = Self::resolve_world_vfs(
                self.world_vfs_override.as_ref(),
                self.world_bootstrap.as_ref(),
            );
            let mut ctx = ParityModuleCtx {
                shell: &mut self.shell,
                session: &mut world.session,
                pak_source: self.pak_source.as_ref(),
                vfs,
                audio: self.audio.as_ref(),
                last_cursor: self.last_cursor,
                now_ms,
            };
            for action in actions {
                if world.parity.dispatch_ui_action(&action, &mut ctx) {
                    result.consumed = true;
                    result.redraw = true;
                    if let UiAction::RunScript(token) = action {
                        handled_scripts.push(token);
                    }
                } else {
                    remaining_actions.push(action);
                }
            }
        }
        result.actions = remaining_actions;
        if !handled_scripts.is_empty() {
            result.scripts.retain(|s| !handled_scripts.contains(s));
        }
    }

    fn apply_social_action(
        &mut self,
        fn_name: &str,
        target: Option<&str>,
        result: &mut ShellResult,
    ) {
        let connected = self.game_transport.is_connected();
        let target_dw_id = {
            let Some(world) = self.world.as_mut() else {
                return;
            };
            target.and_then(|name| {
                world
                    .session
                    .sim
                    .world
                    .active_entities()
                    .into_iter()
                    .find_map(|(_, ent)| {
                        (ent.kind == NpcKind::Player && ent.name.eq_ignore_ascii_case(name))
                            .then_some(ent.dw_id)
                    })
            })
        };

        if fn_name == "Trade" {
            if !connected {
                if let Some(world) = self.world.as_mut() {
                    world.trade_ui.status_banner =
                        Some(trade::format_trade_error(TradeError::Disconnected));
                    result.redraw = true;
                }
                return;
            }
            if let Some(dw_id) = target_dw_id {
                let _ = self.request_trade_with_target(dw_id);
            } else if let Some(world) = self.world.as_mut() {
                world.trade_ui.status_banner =
                    Some(trade::format_trade_error(TradeError::InvalidTarget));
            }
            result.redraw = true;
            return;
        }

        let Some(world) = self.world.as_mut() else {
            return;
        };
        let party_req = match fn_name {
            "CreateTeam" => Some(jx2_social::PartyActionRequest::CreateTeam),
            "InviteTeam" => target_dw_id
                .map(|target_dw_id| jx2_social::PartyActionRequest::InvitePlayer { target_dw_id }),
            "JoinTeam" => target_dw_id
                .map(|leader_dw_id| jx2_social::PartyActionRequest::ApplyJoin { leader_dw_id }),
            _ => {
                tracing::debug!(fn_name = %fn_name, ?target, "unsupported SocialAction");
                return;
            }
        };

        if !connected {
            world.party_ui.status_banner = Some(party::format_party_error(
                jx2_social::PartyActionError::Disconnected,
            ));
            result.redraw = true;
            return;
        }
        match party_req {
            Some(req) => match world.session.request_party_action(req) {
                Ok(_) => world.party_ui.status_banner = None,
                Err(err) => {
                    world.party_ui.status_banner = Some(party::format_party_error(err));
                }
            },
            None => {
                world.party_ui.status_banner = Some(party::format_party_error(
                    jx2_social::PartyActionError::InvalidTarget,
                ));
            }
        }
        result.redraw = true;
    }

    /// Live runtime `KUiOptions` checkbox toggles (see `docs/evidence/core-ui-stage2-integration-closure.md`).
    #[must_use]
    pub fn options_runtime_toggles(&self) -> OptionsRuntimeToggles {
        self.options.runtime_toggles()
    }

    fn sync_options_widgets(&mut self) {
        if let Some(screen) = self
            .shell
            .screens_mut()
            .iter_mut()
            .find(|s| is_options_hash(s.hash))
        {
            self.options.sync_widgets(screen);
        }
    }

    fn close_options_screen(&mut self) -> Option<u32> {
        let id = self
            .shell
            .screens()
            .iter()
            .find(|s| is_options_hash(s.hash))
            .map(|s| s.id)?;
        self.shell.close(id)
    }

    fn handle_world_ui_scripts(
        &mut self,
        result: &mut ShellResult,
        now_ms: u32,
        metrics: &dyn TextMetrics,
        pending_toggle_stall_manage: &mut bool,
        pending_trade_invite: &mut Option<u32>,
        pending_stall_inspect: &mut Option<u32>,
    ) {
        let Some(world) = self.world.as_mut() else {
            return;
        };
        let is_handled = |s: &str| {
            matches!(
                s,
                SCRIPT_F3_CLOSE
                    | SCRIPT_F3_TAB_0
                    | SCRIPT_F3_TAB_1
                    | SCRIPT_F3_TAB_2
                    | SCRIPT_F3_TAB_3
                    | SCRIPT_F3_TAB_4
                    | SCRIPT_F3_TITLE_DROPDOWN
                    | SCRIPT_F3_TURN_LEFT
                    | SCRIPT_F3_TURN_RIGHT
                    | SCRIPT_F3_TOGGLE_COAT
                    | SCRIPT_F4_CLOSE
                    | SCRIPT_F4_EXT_CLOSE
                    | SCRIPT_F4_OPEN_F3
                    | SCRIPT_F4_EX_BAG
                    | SCRIPT_F4_EXT_PREV_PAGE
                    | SCRIPT_F4_EXT_NEXT_PAGE
                    | SCRIPT_F4_SORT
                    | SCRIPT_F4_SORT_CONFIRM
                    | SCRIPT_F4_SEPARATE_ITEM
                    | SCRIPT_F4_SORT_CANCEL
                    | SCRIPT_F4_STALL
                    | SCRIPT_F4_LOCK
                    | SCRIPT_F4_LOCK_OP_CLOSE
                    | SCRIPT_F4_LOCK_OP_UNLOCK
                    | SCRIPT_F3_FORCE_UNLOCK
                    | SCRIPT_F3_ITEM_UNLOCKING
                    | SCRIPT_F4_LOCK_OP_CONFIRM_UNLOCK
                    | SCRIPT_F4_PASSWORD
                    | skill_screen::SCRIPT_F5_CLOSE
                    | skill_screen::SCRIPT_F5_BGBTN_10
                    | skill_screen::SCRIPT_F5_BGBTN_11
                    | skill_screen::SCRIPT_F5_LIVE_CRAFT_BASE
                    | skill_screen::SCRIPT_F5_LIVE_FORWARD
                    | skill_screen::SCRIPT_F5_LIVE_BACK
                    | skill_screen::SCRIPT_F5_BOOK_ADD_POINT
                    | skill_screen::SCRIPT_F5_SUB_BOOK_ADD_POINT
                    | skill_screen::SCRIPT_F5_BOOK_UP
                    | skill_screen::SCRIPT_F5_BOOK_DOWN
                    | skill_screen::SCRIPT_F5_SUB_BOOK_UP
                    | skill_screen::SCRIPT_F5_SUB_BOOK_DOWN
                    | skill_screen::SCRIPT_BOOK_APPENDIX_CLOSE
                    | skill_screen::SCRIPT_BOOK_APPENDIX_ADD_POINT
                    | skill_screen::SCRIPT_BOOK_APPENDIX_EXCHANGE_POINT
                    | skill_screen::SCRIPT_BOOK_APPENDIX_AUTO_READ
                    | skill_screen::SCRIPT_BOOK_APPENDIX_SELECT_NEW
                    | skill_screen::SCRIPT_LEVEL_PICKER_CLOSE
                    | skill_screen::SCRIPT_QB_PREV_PAGE
                    | skill_screen::SCRIPT_QB_NEXT_PAGE
                    | skill_screen::SCRIPT_QB_EXPAND
                    | skill_screen::SCRIPT_QB_LOCK
                    | skill_screen::SCRIPT_QB_UNLOCK
                    | crate::minimap::SCRIPT_MINIMAP_LARGE
                    | crate::minimap::SCRIPT_WORLD_MAP_OPEN
                    | crate::world_map::SCRIPT_MINIMAP_SMALL
                    | crate::world_map::SCRIPT_WORLD_MAP_CLOSE
                    | crate::world_map::SCRIPT_WORLD_MAP_OPTIONS
                    | crate::world_map::SCRIPT_WORLD_MAP_OPTION_1
                    | crate::world_map::SCRIPT_WORLD_MAP_OPTION_2
                    | crate::world_map::SCRIPT_WORLD_MAP_OPTION_3
                    | crate::minimap::SCRIPT_MINIMAP_FLAG
                    | crate::minimap::SCRIPT_MINIMAP_DES_POS
                    | crate::minimap::SCRIPT_MINIMAP_PAN
                    | crate::world_map::SCRIPT_REGIONAL_PAN_UP
                    | crate::world_map::SCRIPT_REGIONAL_PAN_DOWN
                    | crate::world_map::SCRIPT_REGIONAL_PAN_LEFT
                    | crate::world_map::SCRIPT_REGIONAL_PAN_RIGHT
                    | crate::world_map::SCRIPT_WORLD_MAP_INPUT_POS
                    | crate::world_map::SCRIPT_INPUT_POS_OK
                    | quest_log::SCRIPT_QUEST_CLOSE
                    | quest_log::SCRIPT_QUEST_SCROLL_UP
                    | quest_log::SCRIPT_QUEST_SCROLL_DOWN
                    | quest_log::SCRIPT_QUEST_HELP
                    | quest_log::SCRIPT_QUEST_DETAIL_SCROLL_UP
                    | quest_log::SCRIPT_QUEST_DETAIL_SCROLL_DOWN
                    | quest_log::SCRIPT_QUEST_SCROLL_INDEX
                    | quest_log::SCRIPT_QUEST_LIST_SCROLL
                    | quest_log::SCRIPT_QUEST_STEP_SCROLL
                    | quest_log::SCRIPT_QUEST_CANCEL_CONFIRM
                    | quest_log::SCRIPT_QUEST_CANCEL_DISMISS
                    | chat::SCRIPT_CHAT_SEND
                    | chat::SCRIPT_CHAT_CYCLE_CHANNEL
                    | chat::SCRIPT_CHAT_TOGGLE_GUILD
                    | chat::SCRIPT_CHAT_TOGGLE_PARTY
                    | chat::SCRIPT_CHAT_SCROLL_UP
                    | chat::SCRIPT_CHAT_SCROLL_DOWN
                    | chat::SCRIPT_CHAT_SCROLL_BOTTOM
                    | chat::SCRIPT_CHAT_TOGGLE_F3
                    | chat::SCRIPT_CHAT_TOGGLE_F4
                    | chat::SCRIPT_CHAT_TOGGLE_F5
                    | chat::SCRIPT_CHAT_TOGGLE_F11
                    | chat::SCRIPT_CHAT_OPEN_SYSTEM_MENU
                    | chat::SCRIPT_CHAT_TOGGLE_FRIENDS
                    | chat::SCRIPT_CHAT_TOGGLE_MERIDIAN
                    | chat::SCRIPT_CHAT_TOGGLE_SIZE
                    | chat::SCRIPT_CHAT_SCROLL_THUMB
                    | chat::SCRIPT_CHAT_TOGGLE_EMOTES
                    | chat::SCRIPT_CHAT_TOGGLE_MOTIONS
                    | chat::SCRIPT_CHAT_TOGGLE_FIGHT_MODE
                    | chat::SCRIPT_CHAT_TOGGLE_MOTION_STATE
                    | chat::SCRIPT_FACE_PREV_PAGE
                    | chat::SCRIPT_FACE_NEXT_PAGE
                    | chat::SCRIPT_INTERACT_CANCEL
                    | chat::SCRIPT_CHAT_OPEN_BATTLEGROUND
                    | chat::SCRIPT_CHAT_OPEN_COMBAT_BATTLE
                    | chat::SCRIPT_CHAT_OPEN_COMBAT_GEST
                    | chat::SCRIPT_CHAT_OPEN_COMBAT_PVP
                    | chat::SCRIPT_CHAT_OPEN_3V3
                    | chat::SCRIPT_CHAT_MOTION_WALK
                    | chat::SCRIPT_CHAT_MOTION_SIT
                    | party::SCRIPT_PARTY_CLOSE
                    | guild::SCRIPT_GUILD_CLOSE
                    | guild::SCRIPT_GUILD_TAB_0
                    | guild::SCRIPT_GUILD_TAB_1
                    | guild::SCRIPT_GUILD_TAB_2
                    | guild::SCRIPT_GUILD_TAB_3
                    | npc_dialog_panel::SCRIPT_GET_STRING_OK
                    | npc_dialog_panel::SCRIPT_GET_STRING_CANCEL
                    | npc_dialog_panel::SCRIPT_COUNTDOWN_FIRST
                    | npc_dialog_panel::SCRIPT_COUNTDOWN_CLOSE
                    | world_huds::SCRIPT_INTERACTIVE_EXPAND
                    | world_huds::SCRIPT_INTERACTIVE_UNEXPAND
                    | world_huds::SCRIPT_INTERACTIVE_TRADE
                    | world_huds::SCRIPT_INTERACTIVE_PARTY
                    | world_huds::SCRIPT_INTERACTIVE_STALL
                    | world_huds::SCRIPT_INTERACTIVE_WHISPER
                    | stall::SCRIPT_STALL_VIEW_MESSAGE
                    | stall::SCRIPT_STALL_LEFT_MESSAGE
                    | world_huds::SCRIPT_INTERACTIVE_FOLLOW
                    | world_huds::SCRIPT_ANTI_ENTHRALLMENT_CLICK
                    | role_status_hud::SCRIPT_ROLE_STATUS_TOGGLE_TEXT
                    | ib_shop::SCRIPT_IB_LOCK_STORE
                    | SCRIPT_CONNECT_INFO_CONFIRM
                    | SCRIPT_CONNECT_INFO_CANCEL
            ) || SCRIPT_ANTI_PLUG_SELECT.contains(&s)
                || s == SCRIPT_ANTI_PLUG_CONFIRM
                || skill_screen::SCRIPT_F5_TABS.contains(&s)
                || s.starts_with(skill_screen::SCRIPT_BOOK_APPENDIX_SPEED_PREFIX)
                || s.starts_with(skill_screen::SCRIPT_BOOK_APPENDIX_SELECT_PREFIX)
                || s.starts_with(chat::SCRIPT_CHAT_FIGHT_MODE_PREFIX)
                || skill_screen::SCRIPT_F5_LIVE_CRAFT_SLOTS.contains(&s)
        };
        let mut pending_script_cmds: Vec<ScriptHostCommand> = Vec::new();
        fn strip_open_target(name: &str) -> &str {
            name.strip_prefix("[[")
                .and_then(|s| s.strip_suffix("]]"))
                .unwrap_or(name)
        }
        let is_skillbar_open = |action: &UiAction| match action {
            UiAction::OpenScreen(name) => matches!(
                classify_open_target(strip_open_target(name)),
                OpenTarget::LeftSkill
                    | OpenTarget::RightSkill
                    | OpenTarget::Bounty
                    | OpenTarget::Battlefield
                    | OpenTarget::ParadeItem
                    | OpenTarget::Arena
            ),
            _ => false,
        };
        for action in &result.actions {
            if let UiAction::OpenScreen(name) = action {
                let stripped = strip_open_target(name);
                if matches!(
                    classify_open_target(stripped),
                    OpenTarget::LeftSkill
                        | OpenTarget::RightSkill
                        | OpenTarget::Bounty
                        | OpenTarget::Battlefield
                        | OpenTarget::ParadeItem
                        | OpenTarget::Arena
                ) {
                    pending_script_cmds.push(ScriptHostCommand::OpenWindow {
                        target: stripped.to_owned(),
                        args: Vec::new(),
                    });
                }
            }
        }
        if !pending_script_cmds.is_empty() {
            result.actions.retain(|action| !is_skillbar_open(action));
            result.consumed = true;
            result.redraw = true;
        }

        let tokens: Vec<String> = result
            .actions
            .iter()
            .filter_map(|action| match action {
                UiAction::RunScript(s) if is_handled(s) => Some(s.clone()),
                _ => None,
            })
            .collect();
        if tokens.is_empty() {
            if !pending_script_cmds.is_empty() {
                self.apply_script_commands(pending_script_cmds, result, now_ms);
            }
            return;
        }
        result
            .actions
            .retain(|action| !matches!(action, UiAction::RunScript(s) if is_handled(s)));
        result.scripts.retain(|s| !is_handled(s));
        result.consumed = true;
        result.redraw = true;
        let mut pending_anti_plug_select = None;
        let mut pending_anti_plug_confirm = false;
        for token in tokens {
            match token.as_str() {
                SCRIPT_CONNECT_INFO_CONFIRM | SCRIPT_CONNECT_INFO_CANCEL => {
                    pending_script_cmds.push(ScriptHostCommand::ExitToLogin);
                }
                SCRIPT_ANTI_PLUG_CONFIRM => pending_anti_plug_confirm = true,
                s if SCRIPT_ANTI_PLUG_SELECT.contains(&s) => {
                    pending_anti_plug_select = SCRIPT_ANTI_PLUG_SELECT
                        .iter()
                        .position(|&t| t == s)
                        .map(|i| (i + 1) as u8);
                }
                SCRIPT_F3_CLOSE => {
                    if close_screen_by_hash(&mut self.shell, LEGACY_F3_FRAME_HASH) {
                        result.closed = Some(LEGACY_F3_FRAME_HASH);
                    } else if close_screen_by_hash(&mut self.shell, F3_EQUIPMENT_HASH) {
                        result.closed = Some(F3_EQUIPMENT_HASH);
                    }
                }
                SCRIPT_F3_TAB_0 | SCRIPT_F3_TAB_1 | SCRIPT_F3_TAB_2 | SCRIPT_F3_TAB_3
                | SCRIPT_F3_TAB_4 => {
                    let tab = match token.as_str() {
                        SCRIPT_F3_TAB_0 => 0,
                        SCRIPT_F3_TAB_1 => 1,
                        SCRIPT_F3_TAB_2 => 2,
                        SCRIPT_F3_TAB_3 => 3,
                        _ => 4,
                    };
                    if let Some(screen) = self
                        .shell
                        .screens_mut()
                        .iter_mut()
                        .find(|s| s.hash == LEGACY_F3_FRAME_HASH)
                    {
                        world.controller.set_f3_tab(screen, tab);
                        if tab == 1 {
                            world
                                .controller
                                .sync_f3_tab1_edit_nickname(screen, &world.session);
                        }
                    }
                }
                SCRIPT_F3_TITLE_DROPDOWN => {
                    if let Some(screen) = self
                        .shell
                        .screens_mut()
                        .iter_mut()
                        .find(|s| s.hash == LEGACY_F3_FRAME_HASH)
                    {
                        world.controller.toggle_title_dropdown(screen);
                        result.redraw = true;
                    }
                }
                t if skill_screen::SCRIPT_F5_TABS.contains(&t) => {
                    let tab = skill_screen::SCRIPT_F5_TABS
                        .iter()
                        .position(|&s| s == t)
                        .unwrap_or(0) as u8;
                    if let Some(screen) = self
                        .shell
                        .screens_mut()
                        .iter_mut()
                        .find(|s| s.hash == skill_screen::LEGACY_F5_FRAME_HASH)
                    {
                        skill_screen::set_f5_tab(&mut world.skill_ui, screen, tab);
                    }
                    skill_screen::sync_legacy_f5_book_widgets(
                        &mut self.shell,
                        &world.session,
                        &mut world.skill_ui,
                        Some(metrics),
                    );
                    if tab == 2 {
                        if open_legacy_book_appendix(
                            &mut self.shell,
                            self.pak_source.as_ref(),
                            &world.book_appendix_ui,
                        ) {
                            result.opened = Some(skill_screen::LEGACY_BOOK_APPENDIX_HASH);
                        }
                    } else {
                        let _ = close_screen_by_hash(
                            &mut self.shell,
                            skill_screen::LEGACY_BOOK_APPENDIX_HASH,
                        );
                    }
                    let _ = clear_pending_skill_drag(&mut self.shell, &mut world.skill_ui);
                    let _ = close_skill_level_picker(&mut self.shell, &mut world.skill_ui);
                }
                SCRIPT_F3_TURN_LEFT => {
                    world.f3_preview.turn_left(ROLE_PREVIEW_CLICK_TURN_RAD);
                }
                SCRIPT_F3_TURN_RIGHT => {
                    world.f3_preview.turn_right(ROLE_PREVIEW_CLICK_TURN_RAD);
                }
                SCRIPT_F3_TOGGLE_COAT => {
                    world.show_coat = !world.show_coat;
                }
                role_status_hud::SCRIPT_ROLE_STATUS_TOGGLE_TEXT => {
                    world.role_status_show_bar_text = !world.role_status_show_bar_text;
                    if let Some(screen) = self
                        .shell
                        .screens_mut()
                        .iter_mut()
                        .find(|s| s.hash == role_status_hud::LEGACY_ROLE_STATUS_HASH)
                    {
                        role_status_hud::sync_role_status_bar_text_visibility(
                            screen,
                            world.role_status_show_bar_text,
                        );
                    }
                }
                SCRIPT_F4_CLOSE => {
                    let _ = close_screen_by_hash(&mut self.shell, LEGACY_F4_EXT_BAG_HASH);
                    if close_screen_by_hash(&mut self.shell, LEGACY_F4_INVENTORY_HASH) {
                        result.closed = Some(LEGACY_F4_INVENTORY_HASH);
                    } else if close_screen_by_hash(&mut self.shell, F4_INVENTORY_HASH) {
                        result.closed = Some(F4_INVENTORY_HASH);
                    }
                }
                SCRIPT_F4_EXT_CLOSE => {
                    if close_screen_by_hash(&mut self.shell, LEGACY_F4_EXT_BAG_HASH) {
                        result.closed = Some(LEGACY_F4_EXT_BAG_HASH);
                    }
                }
                SCRIPT_F4_OPEN_F3 => {
                    let f3_hash = if self.shell.loader().by_hash(LEGACY_F3_FRAME_HASH).is_some() {
                        LEGACY_F3_FRAME_HASH
                    } else {
                        F3_EQUIPMENT_HASH
                    };
                    toggle_normal_screen(&mut self.shell, f3_hash, result);
                    if result.opened == Some(f3_hash) {
                        if let Some(screen) = self
                            .shell
                            .screens_mut()
                            .iter_mut()
                            .find(|s| s.hash == f3_hash)
                        {
                            bind_legacy_world_screen(screen, self.pak_source.as_ref());
                            if f3_hash == LEGACY_F3_FRAME_HASH {
                                on_legacy_f3_opened(world, screen);
                            }
                        }
                    }
                }
                SCRIPT_F4_EX_BAG => {
                    if self
                        .shell
                        .loader()
                        .by_hash(LEGACY_F4_EXT_BAG_HASH)
                        .is_some()
                    {
                        toggle_normal_screen(&mut self.shell, LEGACY_F4_EXT_BAG_HASH, result);
                        if result.opened == Some(LEGACY_F4_EXT_BAG_HASH) {
                            if let Some(screen) = self
                                .shell
                                .screens_mut()
                                .iter_mut()
                                .find(|s| s.hash == LEGACY_F4_EXT_BAG_HASH)
                            {
                                bind_legacy_world_screen(screen, self.pak_source.as_ref());
                            }
                        }
                    }
                }
                SCRIPT_F4_EXT_PREV_PAGE | SCRIPT_F4_EXT_NEXT_PAGE => {
                    let delta = if token == SCRIPT_F4_EXT_PREV_PAGE {
                        -1
                    } else {
                        1
                    };
                    let visible_rows = self
                        .shell
                        .screens()
                        .iter()
                        .find(|s| s.hash == LEGACY_F4_EXT_BAG_HASH)
                        .and_then(|s| ext_bag_visible_rows(&s.tree))
                        .unwrap_or(6);
                    let pages = world.controller.ext_bag_pages(&world.session, visible_rows);
                    world.controller.step_ext_bag_page(delta, pages);
                }
                SCRIPT_F4_SORT => {
                    if !self.shell.has_modal() {
                        let modal_hash =
                            if self.shell.loader().by_hash(LEGACY_PROMPT_HASH).is_some() {
                                LEGACY_PROMPT_HASH
                            } else {
                                F4_SORT_CONFIRM_MODAL_HASH
                            };
                        if self.shell.open_modal(modal_hash) {
                            if modal_hash == LEGACY_PROMPT_HASH {
                                if let Some(screen) = self
                                    .shell
                                    .screens_mut()
                                    .iter_mut()
                                    .rev()
                                    .find(|s| s.hash == LEGACY_PROMPT_HASH)
                                {
                                    bind_legacy_f4_sort_prompt(screen);
                                }
                            }
                            result.opened = Some(modal_hash);
                            world.skill_ui.hovered_skill = None;
                            world.skill_ui.hovered_book_appendix = None;
                        }
                    }
                }
                SCRIPT_F4_SORT_CONFIRM => {
                    if close_screen_by_hash(&mut self.shell, LEGACY_PROMPT_HASH) {
                        result.closed = Some(LEGACY_PROMPT_HASH);
                    }
                    let _ = world.session.request_bag_sort();
                }
                SCRIPT_F4_SORT_CANCEL => {
                    if close_screen_by_hash(&mut self.shell, LEGACY_PROMPT_HASH) {
                        result.closed = Some(LEGACY_PROMPT_HASH);
                    }
                }
                SCRIPT_F4_SEPARATE_ITEM => {
                    if !self.shell.has_modal() {
                        open_selected_split(&mut self.shell, world, ROOM_BAG, result);
                    }
                }
                SCRIPT_F4_STALL => {
                    *pending_toggle_stall_manage = true;
                }
                SCRIPT_F4_LOCK => {
                    if !self.shell.has_modal() {
                        let protection_enabled = world.session.item_protection_enabled();
                        if protection_enabled == Some(true)
                            && self
                                .shell
                                .loader()
                                .by_hash(LEGACY_F4_LOCK_OP_HASH)
                                .is_some()
                        {
                            if self.shell.open_modal(LEGACY_F4_LOCK_OP_HASH) {
                                if let Some(screen) = self
                                    .shell
                                    .screens_mut()
                                    .iter_mut()
                                    .rev()
                                    .find(|s| s.hash == LEGACY_F4_LOCK_OP_HASH)
                                {
                                    bind_legacy_f4_lock_op_widgets(screen, protection_enabled);
                                }
                                result.opened = Some(LEGACY_F4_LOCK_OP_HASH);
                                world.skill_ui.hovered_skill = None;
                                world.skill_ui.hovered_book_appendix = None;
                            }
                        } else {
                            let owner = skill_screen::local_player_dw_id(&world.session);
                            if item_protection::open_f4_protection_modal(
                                &mut self.shell,
                                &mut world.protect_ui,
                                &world.session,
                                owner,
                                now_ms,
                            ) {
                                result.opened = Some(item_protection::F4_PROTECTION_MODAL_HASH);
                                world.skill_ui.hovered_skill = None;
                                world.skill_ui.hovered_book_appendix = None;
                            }
                        }
                    }
                }
                SCRIPT_F4_LOCK_OP_CLOSE => {
                    if close_screen_by_hash(&mut self.shell, LEGACY_F4_LOCK_OP_HASH) {
                        result.closed = Some(LEGACY_F4_LOCK_OP_HASH);
                    }
                }
                SCRIPT_F4_LOCK_OP_UNLOCK => {
                    let _ = close_screen_by_hash(&mut self.shell, LEGACY_F4_LOCK_OP_HASH);
                    let owner = skill_screen::local_player_dw_id(&world.session);
                    if item_protection::open_f4_protection_modal(
                        &mut self.shell,
                        &mut world.protect_ui,
                        &world.session,
                        owner,
                        now_ms,
                    ) {
                        result.opened = Some(item_protection::F4_PROTECTION_MODAL_HASH);
                        world.skill_ui.hovered_skill = None;
                    }
                }
                SCRIPT_F3_FORCE_UNLOCK
                | SCRIPT_F3_ITEM_UNLOCKING
                | SCRIPT_F4_LOCK_OP_CONFIRM_UNLOCK
                | SCRIPT_F4_PASSWORD
                    if token != SCRIPT_F4_PASSWORD
                        || world.session.item_protection_enabled() == Some(true) =>
                {
                    let action = match token.as_str() {
                        SCRIPT_F3_FORCE_UNLOCK => {
                            item_protection::ItemLockOpAction::StartForceUnlock
                        }
                        SCRIPT_F3_ITEM_UNLOCKING => {
                            item_protection::ItemLockOpAction::CancelForceUnlock
                        }
                        SCRIPT_F4_LOCK_OP_CONFIRM_UNLOCK => {
                            close_screen_by_hash(&mut self.shell, LEGACY_F4_LOCK_OP_HASH);
                            item_protection::ItemLockOpAction::ConfirmPerItemUnlock
                        }
                        _ => item_protection::ItemLockOpAction::ChangePassword,
                    };
                    if !self.shell.has_modal()
                        && item_protection::open_item_lock_op_modal(
                            &mut self.shell,
                            &mut world.lock_op_ext_ui,
                            action,
                            now_ms,
                        )
                    {
                        result.opened = Some(item_protection::F4_LOCK_OP_EXT_MODAL_HASH);
                        world.skill_ui.hovered_skill = None;
                    }
                }
                SCRIPT_F4_PASSWORD => {
                    if !self.shell.has_modal() {
                        let owner = skill_screen::local_player_dw_id(&world.session);
                        if item_protection::open_f4_protection_modal(
                            &mut self.shell,
                            &mut world.protect_ui,
                            &world.session,
                            owner,
                            now_ms,
                        ) {
                            result.opened = Some(item_protection::F4_PROTECTION_MODAL_HASH);
                            world.skill_ui.hovered_skill = None;
                        }
                    }
                }
                skill_screen::SCRIPT_F5_CLOSE => {
                    if close_screen_by_hash(&mut self.shell, skill_screen::LEGACY_F5_FRAME_HASH) {
                        result.closed = Some(skill_screen::LEGACY_F5_FRAME_HASH);
                    } else if close_screen_by_hash(&mut self.shell, skill_screen::F5_SKILLS_HASH) {
                        result.closed = Some(skill_screen::F5_SKILLS_HASH);
                    }
                    if result.closed.is_some() {
                        world.skill_ui.learn_mode = false;
                        world.skill_ui.scroll_offset = 0;
                        world.skill_ui.live_skill_page = 0;
                        world.skill_ui.book_scroll_offset = [0, 0];
                        world.skill_ui.hovered_book_appendix = None;
                        let _ = close_screen_by_hash(&mut self.shell, skill_screen::F5_INFO_HASH);
                        let _ = close_screen_by_hash(
                            &mut self.shell,
                            skill_screen::LEGACY_BOOK_APPENDIX_HASH,
                        );
                        world.skill_ui.info_target = None;
                        let _ = close_skill_level_picker(&mut self.shell, &mut world.skill_ui);
                    }
                }
                skill_screen::SCRIPT_F5_BGBTN_10 | skill_screen::SCRIPT_F5_BGBTN_11 => {
                    let btn_name = if token == skill_screen::SCRIPT_F5_BGBTN_10 {
                        "BGBtn_10"
                    } else {
                        "BGBtn_11"
                    };
                    let resolved = self
                        .shell
                        .screens()
                        .iter()
                        .find(|s| s.hash == skill_screen::LEGACY_F5_FRAME_HASH)
                        .and_then(|s| {
                            skill_screen::resolve_f5_bg_btn_info(
                                s,
                                &world.session.sim.world.skills,
                                btn_name,
                            )
                        });
                    if let (Some(info), Some(local_dw_id)) =
                        (resolved, skill_screen::local_player_dw_id(&world.session))
                    {
                        if self.shell.open_full(skill_screen::F5_INFO_HASH, true, true) {
                            world.skill_ui.hovered_skill = None;
                            world.skill_ui.info_target = Some((local_dw_id, info.skill_id));
                            result.opened = Some(skill_screen::F5_INFO_HASH);
                            result.redraw = true;
                        }
                    }
                }
                t if t == skill_screen::SCRIPT_F5_LIVE_CRAFT_BASE
                    || skill_screen::SCRIPT_F5_LIVE_CRAFT_SLOTS.contains(&t) =>
                {
                    let widget_name = if t == skill_screen::SCRIPT_F5_LIVE_CRAFT_BASE {
                        "TabPage_1_btnBaseSkill1"
                    } else if t == skill_screen::SCRIPT_F5_LIVE_CRAFT_SLOTS[0] {
                        "TabPage_1_btnSkill1"
                    } else if t == skill_screen::SCRIPT_F5_LIVE_CRAFT_SLOTS[1] {
                        "TabPage_1_btnSkill2"
                    } else if t == skill_screen::SCRIPT_F5_LIVE_CRAFT_SLOTS[2] {
                        "TabPage_1_btnSkill3"
                    } else {
                        "TabPage_1_btnSkill4"
                    };
                    if let Some(open) = skill_screen::resolve_live_skill_recipe_open(
                        &world.session,
                        world.skill_ui.live_skill_page,
                        widget_name,
                    ) {
                        let vfs = Self::resolve_world_vfs(
                            self.world_vfs_override.as_ref(),
                            self.world_bootstrap.as_ref(),
                        );
                        let mut parity_ctx = ParityModuleCtx {
                            shell: &mut self.shell,
                            session: &mut world.session,
                            pak_source: self.pak_source.as_ref(),
                            vfs,
                            audio: self.audio.as_ref(),
                            last_cursor: self.last_cursor,
                            now_ms,
                        };
                        if world
                            .parity
                            .crafting
                            .open_live_skill_recipe(&open, &mut parity_ctx)
                        {
                            result.consumed = true;
                            result.redraw = true;
                        }
                    }
                }
                skill_screen::SCRIPT_F5_LIVE_FORWARD => {
                    let max_page = world
                        .session
                        .life_skills()
                        .len()
                        .div_ceil(4)
                        .saturating_sub(1);
                    world.skill_ui.live_skill_page = world
                        .skill_ui
                        .live_skill_page
                        .min(max_page)
                        .saturating_sub(1);
                }
                skill_screen::SCRIPT_F5_LIVE_BACK => {
                    let max_page = world
                        .session
                        .life_skills()
                        .len()
                        .div_ceil(4)
                        .saturating_sub(1);
                    world.skill_ui.live_skill_page = world
                        .skill_ui
                        .live_skill_page
                        .saturating_add(1)
                        .min(max_page);
                }
                skill_screen::SCRIPT_F5_BOOK_ADD_POINT => {
                    let _ = world.session.request_book_add_point(0x0b, 0, 1);
                }
                skill_screen::SCRIPT_F5_SUB_BOOK_ADD_POINT => {
                    let _ = world.session.request_book_add_point(0x09, 0, 1);
                }
                skill_screen::SCRIPT_F5_BOOK_UP => {
                    skill_screen::step_book_scroll(
                        &mut self.shell,
                        &world.session,
                        &mut world.skill_ui,
                        2,
                        false,
                        metrics,
                    );
                }
                skill_screen::SCRIPT_F5_BOOK_DOWN => {
                    skill_screen::step_book_scroll(
                        &mut self.shell,
                        &world.session,
                        &mut world.skill_ui,
                        2,
                        true,
                        metrics,
                    );
                }
                skill_screen::SCRIPT_F5_SUB_BOOK_UP => {
                    skill_screen::step_book_scroll(
                        &mut self.shell,
                        &world.session,
                        &mut world.skill_ui,
                        3,
                        false,
                        metrics,
                    );
                }
                skill_screen::SCRIPT_F5_SUB_BOOK_DOWN => {
                    skill_screen::step_book_scroll(
                        &mut self.shell,
                        &world.session,
                        &mut world.skill_ui,
                        3,
                        true,
                        metrics,
                    );
                }
                skill_screen::SCRIPT_BOOK_APPENDIX_CLOSE => {
                    if close_screen_by_hash(
                        &mut self.shell,
                        skill_screen::LEGACY_BOOK_APPENDIX_HASH,
                    ) {
                        result.closed = Some(skill_screen::LEGACY_BOOK_APPENDIX_HASH);
                        result.redraw = true;
                    }
                }
                t if t == skill_screen::SCRIPT_BOOK_APPENDIX_ADD_POINT
                    || t == skill_screen::SCRIPT_BOOK_APPENDIX_EXCHANGE_POINT
                    || t == skill_screen::SCRIPT_BOOK_APPENDIX_AUTO_READ
                    || t == skill_screen::SCRIPT_BOOK_APPENDIX_SELECT_NEW
                    || t.starts_with(skill_screen::SCRIPT_BOOK_APPENDIX_SPEED_PREFIX)
                    || t.starts_with(skill_screen::SCRIPT_BOOK_APPENDIX_SELECT_PREFIX) =>
                {
                    if let Some(screen) = self
                        .shell
                        .screens_mut()
                        .iter_mut()
                        .find(|s| s.hash == skill_screen::LEGACY_BOOK_APPENDIX_HASH)
                    {
                        if skill_screen::handle_book_appendix_script(
                            &mut world.book_appendix_ui,
                            screen,
                            t,
                        ) {
                            if t == skill_screen::SCRIPT_BOOK_APPENDIX_ADD_POINT {
                                let _ = world.session.request_book_add_point(0x0b, 0, 1);
                            }
                            result.redraw = true;
                        }
                    }
                }
                skill_screen::SCRIPT_LEVEL_PICKER_CLOSE => {
                    if close_skill_level_picker(&mut self.shell, &mut world.skill_ui) {
                        result.closed = Some(skill_screen::LEGACY_SELECT_SKILL_LEVEL_HASH);
                        result.redraw = true;
                    }
                }
                skill_screen::SCRIPT_QB_PREV_PAGE | skill_screen::SCRIPT_QB_NEXT_PAGE => {
                    let pages = (0u8..8)
                        .take_while(|&p| !world.session.quickbar_page_views(p).is_empty())
                        .count()
                        .max(1) as u8;
                    let cur = world.skill_ui.quickbar_page % pages;
                    world.skill_ui.quickbar_page = if token == skill_screen::SCRIPT_QB_NEXT_PAGE {
                        (cur + 1) % pages
                    } else {
                        (cur + pages - 1) % pages
                    };
                    world.skill_ui.hovered_skill = None;
                }
                skill_screen::SCRIPT_QB_EXPAND => {
                    if let Some(screen) = self
                        .shell
                        .screens_mut()
                        .iter_mut()
                        .find(|s| s.hash == skill_screen::LEGACY_QUICKBAR_HASH)
                    {
                        skill_screen::toggle_legacy_quickbar_expand(&mut world.skill_ui, screen);
                        world.skill_ui.hovered_skill = None;
                        result.redraw = true;
                    }
                }
                skill_screen::SCRIPT_QB_LOCK | skill_screen::SCRIPT_QB_UNLOCK => {
                    let locked = token == skill_screen::SCRIPT_QB_LOCK;
                    if let Some(screen) = self
                        .shell
                        .screens_mut()
                        .iter_mut()
                        .find(|s| s.hash == skill_screen::LEGACY_QUICKBAR_HASH)
                    {
                        skill_screen::set_legacy_quickbar_locked(
                            &mut world.skill_ui,
                            screen,
                            locked,
                        );
                        result.redraw = true;
                    }
                }
                crate::minimap::SCRIPT_MINIMAP_LARGE => {
                    open_legacy_regional_map(
                        &mut self.shell,
                        world,
                        self.pak_source.as_ref(),
                        result,
                    );
                }
                crate::world_map::SCRIPT_MINIMAP_SMALL => {
                    let _ = close_legacy_regional_map(&mut self.shell, world, result);
                }
                crate::minimap::SCRIPT_WORLD_MAP_OPEN => {
                    open_legacy_world_map(&mut self.shell, self.pak_source.as_ref(), result);
                }
                crate::world_map::SCRIPT_WORLD_MAP_CLOSE => {
                    if close_screen_by_hash(
                        &mut self.shell,
                        crate::world_map::LEGACY_WORLD_MAP_HASH,
                    ) {
                        world.world_map_search = crate::world_map::WorldMapSearchState::default();
                        world.world_map_tooltips.hide();
                        result.closed = Some(crate::world_map::LEGACY_WORLD_MAP_HASH);
                    }
                }
                crate::world_map::SCRIPT_WORLD_MAP_OPTIONS => {
                    world.world_map_search.toggle_options();
                    if let Some(screen) = self
                        .shell
                        .screens_mut()
                        .iter_mut()
                        .find(|s| s.hash == crate::world_map::LEGACY_WORLD_MAP_HASH)
                    {
                        crate::world_map::sync_world_map_search_widgets(
                            screen,
                            &world.world_map_search,
                            &world.search_catalog,
                        );
                    }
                }
                crate::world_map::SCRIPT_WORLD_MAP_OPTION_1
                | crate::world_map::SCRIPT_WORLD_MAP_OPTION_2
                | crate::world_map::SCRIPT_WORLD_MAP_OPTION_3 => {
                    // TODO(FEAT-15-45-02): wire locus filter options.
                    world.world_map_search.options_open = false;
                    if let Some(screen) = self
                        .shell
                        .screens_mut()
                        .iter_mut()
                        .find(|s| s.hash == crate::world_map::LEGACY_WORLD_MAP_HASH)
                    {
                        crate::world_map::sync_world_map_search_widgets(
                            screen,
                            &world.world_map_search,
                            &world.search_catalog,
                        );
                    }
                }
                crate::minimap::SCRIPT_MINIMAP_FLAG => {
                    world.minimap_ctrl.toggle_flag_mode();
                    let has_flag = world
                        .minimap_ctrl
                        .flag_mps
                        .or_else(|| {
                            world
                                .world_map
                                .last_dest_mps(world.session.sim.world.subworld.subworld_id)
                                .map(|m| (m.x, m.y))
                        })
                        .is_some();
                    for screen in self.shell.screens_mut().iter_mut().filter(|s| {
                        s.hash == crate::minimap::LEGACY_MINIMAP_HASH
                            || s.hash == crate::world_map::LEGACY_REGIONAL_MAP_HASH
                    }) {
                        crate::minimap::sync_minimap_control_chrome(
                            screen,
                            &world.minimap_ctrl,
                            has_flag,
                        );
                    }
                }
                crate::minimap::SCRIPT_MINIMAP_PAN => {
                    world.minimap_ctrl.toggle_pan();
                    let has_flag = world.minimap_ctrl.flag_mps.is_some();
                    for screen in self.shell.screens_mut().iter_mut().filter(|s| {
                        s.hash == crate::minimap::LEGACY_MINIMAP_HASH
                            || s.hash == crate::world_map::LEGACY_REGIONAL_MAP_HASH
                    }) {
                        crate::minimap::sync_minimap_control_chrome(
                            screen,
                            &world.minimap_ctrl,
                            has_flag,
                        );
                    }
                }
                crate::world_map::SCRIPT_REGIONAL_PAN_UP
                | crate::world_map::SCRIPT_REGIONAL_PAN_DOWN
                | crate::world_map::SCRIPT_REGIONAL_PAN_LEFT
                | crate::world_map::SCRIPT_REGIONAL_PAN_RIGHT => {
                    let step = crate::minimap::MINIMAP_PAN_STEP_PX;
                    let (dx, dy) = match token.as_str() {
                        crate::world_map::SCRIPT_REGIONAL_PAN_UP => (0, -step),
                        crate::world_map::SCRIPT_REGIONAL_PAN_DOWN => (0, step),
                        crate::world_map::SCRIPT_REGIONAL_PAN_LEFT => (-step, 0),
                        _ => (step, 0),
                    };
                    world.minimap_ctrl.step_pan(dx, dy);
                }
                crate::minimap::SCRIPT_MINIMAP_DES_POS => {
                    if world.minimap_ctrl.toggle_des_pos() {
                        let cur_map_id =
                            u16::try_from(world.session.sim.world.subworld.subworld_id)
                                .unwrap_or(0);
                        open_legacy_input_pos(
                            &mut self.shell,
                            world,
                            self.pak_source.as_ref(),
                            cur_map_id,
                            result,
                        );
                    } else {
                        close_legacy_input_pos(&mut self.shell, world, result);
                    }
                }
                crate::world_map::SCRIPT_WORLD_MAP_INPUT_POS => {
                    if world.input_pos_modal.open {
                        close_legacy_input_pos(&mut self.shell, world, result);
                    } else {
                        let cur_map_id =
                            u16::try_from(world.session.sim.world.subworld.subworld_id)
                                .unwrap_or(0);
                        let target_map_id =
                            world.world_map_search.selected_map_id.unwrap_or(cur_map_id);
                        open_legacy_input_pos(
                            &mut self.shell,
                            world,
                            self.pak_source.as_ref(),
                            target_map_id,
                            result,
                        );
                    }
                }
                crate::world_map::SCRIPT_INPUT_POS_OK => {
                    if let Some(screen) = self
                        .shell
                        .screens()
                        .iter()
                        .find(|s| s.hash == LEGACY_INPUT_POS_HASH)
                    {
                        crate::world_map::poll_input_pos_edits(screen, &mut world.input_pos_modal);
                    }
                    if let Some((target_map_id, mps)) = world.input_pos_modal.parse_target_mps() {
                        let dest = (mps.x, mps.y);
                        let _ = world.session.start_cross_map_auto_move(target_map_id, dest);
                        world.world_map.set_last_dest(Some((target_map_id, dest)));
                        world.minimap_ctrl.set_flag_mps(Some(dest));
                        close_legacy_input_pos(&mut self.shell, world, result);
                    }
                }
                quest_log::SCRIPT_QUEST_CLOSE => {
                    if close_screen_by_hash(&mut self.shell, quest_log::LEGACY_F11_QUEST_FRAME_HASH)
                    {
                        world.quest_ui = quest_log::QuestLogUiState::default();
                        result.closed = Some(quest_log::LEGACY_F11_QUEST_FRAME_HASH);
                    } else if close_screen_by_hash(&mut self.shell, quest_log::F11_QUEST_LOG_HASH) {
                        world.quest_ui = quest_log::QuestLogUiState::default();
                        result.closed = Some(quest_log::F11_QUEST_LOG_HASH);
                    }
                }
                quest_log::SCRIPT_QUEST_SCROLL_UP => {
                    let quest_view = world.session.quest_log_view();
                    quest_log::step_quest_log_scroll(
                        &self.shell,
                        &quest_view,
                        &mut world.quest_ui.scroll_offset,
                        false,
                    );
                }
                quest_log::SCRIPT_QUEST_SCROLL_DOWN => {
                    let quest_view = world.session.quest_log_view();
                    quest_log::step_quest_log_scroll(
                        &self.shell,
                        &quest_view,
                        &mut world.quest_ui.scroll_offset,
                        true,
                    );
                }
                quest_log::SCRIPT_QUEST_HELP => {
                    world.quest_ui.toggle_help();
                }
                quest_log::SCRIPT_QUEST_DETAIL_SCROLL_UP => {
                    world.quest_ui.step_detail_scroll(false, 8);
                }
                quest_log::SCRIPT_QUEST_DETAIL_SCROLL_DOWN
                | quest_log::SCRIPT_QUEST_STEP_SCROLL => {
                    world.quest_ui.step_detail_scroll(true, 8);
                }
                quest_log::SCRIPT_QUEST_SCROLL_INDEX => {
                    world.quest_ui.toggle_acceptable_tab();
                    world.quest_ui.reset_detail_scroll();
                    let can_view = world.session.acceptable_quests_view();
                    if let Some(screen) = self
                        .shell
                        .screens_mut()
                        .iter_mut()
                        .find(|s| s.hash == quest_log::LEGACY_F11_QUEST_FRAME_HASH)
                    {
                        quest_log::sync_task_can_widgets(
                            screen,
                            &can_view,
                            world.quest_ui.show_acceptable_tab,
                        );
                    }
                }
                quest_log::SCRIPT_QUEST_LIST_SCROLL => {
                    let quest_view = world.session.quest_log_view();
                    quest_log::step_quest_log_scroll(
                        &self.shell,
                        &quest_view,
                        &mut world.quest_ui.scroll_offset,
                        true,
                    );
                }
                quest_log::SCRIPT_QUEST_CANCEL_CONFIRM => {
                    if close_screen_by_hash(&mut self.shell, quest_log::LEGACY_TASK_CANCEL_HASH) {
                        result.closed = Some(quest_log::LEGACY_TASK_CANCEL_HASH);
                    }
                    if let Some(task_id) = world.quest_ui.pending_cancel_task_id.take() {
                        let _ = world.session.request_cancel_quest(task_id);
                    }
                }
                quest_log::SCRIPT_QUEST_CANCEL_DISMISS => {
                    if close_screen_by_hash(&mut self.shell, quest_log::LEGACY_TASK_CANCEL_HASH) {
                        result.closed = Some(quest_log::LEGACY_TASK_CANCEL_HASH);
                    }
                    world.quest_ui.pending_cancel_task_id = None;
                }
                chat::SCRIPT_CHAT_SEND => {
                    if let Some((screen_idx, edit_id)) = find_chat_edit(&self.shell) {
                        let raw_text = self.shell.screens()[screen_idx]
                            .edit_value(edit_id)
                            .to_owned();
                        pending_script_cmds.extend(submit_chat_text(
                            &mut self.shell,
                            world,
                            self.game_transport.is_connected(),
                            screen_idx,
                            edit_id,
                            raw_text,
                            now_ms,
                        ));
                    }
                }
                chat::SCRIPT_CHAT_CYCLE_CHANNEL => {
                    let _ = apply_chat_cycle(
                        &mut self.shell,
                        self.pak_source.as_ref(),
                        world,
                        1,
                        now_ms,
                    );
                }
                chat::SCRIPT_CHAT_TOGGLE_GUILD => {
                    let _ = toggle_guild_panel_inner(
                        &mut self.shell,
                        self.pak_source.as_ref(),
                        world,
                        result,
                    );
                    if result.opened.is_some_and(guild::is_guild_panel_hash) {
                        maybe_trigger_initial_guild_sync(world, self.game_transport.is_connected());
                    }
                }
                guild::SCRIPT_GUILD_CLOSE => {
                    if close_screen_by_hash(&mut self.shell, guild::LEGACY_GUILD_PANEL_HASH) {
                        world.guild_ui.reset_panel_state();
                        result.closed = Some(guild::LEGACY_GUILD_PANEL_HASH);
                    } else if close_screen_by_hash(&mut self.shell, guild::GUILD_PANEL_HASH) {
                        world.guild_ui.reset_panel_state();
                        result.closed = Some(guild::GUILD_PANEL_HASH);
                    }
                }
                guild::SCRIPT_GUILD_TAB_0
                | guild::SCRIPT_GUILD_TAB_1
                | guild::SCRIPT_GUILD_TAB_2
                | guild::SCRIPT_GUILD_TAB_3 => {
                    let tab_idx = match token.as_str() {
                        guild::SCRIPT_GUILD_TAB_0 => 0,
                        guild::SCRIPT_GUILD_TAB_1 => 1,
                        guild::SCRIPT_GUILD_TAB_2 => 2,
                        _ => 3,
                    };
                    world.guild_ui.active_tab = guild::GuildMainTab::from_index(tab_idx);
                    guild::sync_guild_edit_visibility(
                        &mut self.shell,
                        matches!(
                            world.session.guild_view(),
                            jx2_social::GuildPanelView::MemberSummary { .. }
                        ),
                        world.guild_ui.active_tab,
                    );
                    guild::sync_legacy_online_checkbox(&mut self.shell, world.guild_ui.online_only);
                }
                chat::SCRIPT_CHAT_TOGGLE_PARTY => {
                    let party_hash = if self
                        .shell
                        .loader()
                        .by_hash(party::LEGACY_PARTY_PANEL_HASH)
                        .is_some()
                    {
                        party::LEGACY_PARTY_PANEL_HASH
                    } else {
                        party::PARTY_PANEL_HASH
                    };
                    toggle_normal_screen(&mut self.shell, party_hash, result);
                    if result.opened == Some(party::LEGACY_PARTY_PANEL_HASH) {
                        if let Some(screen) = self
                            .shell
                            .screens_mut()
                            .iter_mut()
                            .find(|s| s.hash == party::LEGACY_PARTY_PANEL_HASH)
                        {
                            bind_legacy_world_screen(screen, self.pak_source.as_ref());
                        }
                        let party_view = world.session.party_view();
                        party::sync_legacy_party_widgets(&mut self.shell, &party_view);
                    }
                    if result.closed.is_some_and(party::is_party_panel_hash)
                        || result.opened.is_some_and(party::is_party_panel_hash)
                    {
                        world.party_ui = party::PartyUiState::default();
                    }
                }
                party::SCRIPT_PARTY_CLOSE => {
                    if close_screen_by_hash(&mut self.shell, party::LEGACY_PARTY_PANEL_HASH) {
                        world.party_ui = party::PartyUiState::default();
                        result.closed = Some(party::LEGACY_PARTY_PANEL_HASH);
                    } else if close_screen_by_hash(&mut self.shell, party::PARTY_PANEL_HASH) {
                        world.party_ui = party::PartyUiState::default();
                        result.closed = Some(party::PARTY_PANEL_HASH);
                    }
                }
                chat::SCRIPT_CHAT_SCROLL_UP => {
                    let chat_view = world.session.chat_view();
                    let limit = chat::visible_line_limit(world.chat_ui.status_banner.is_some());
                    let filtered_len =
                        chat::filtered_message_count(&chat_view, world.chat_ui.active_tab);
                    let max_scroll = filtered_len.saturating_sub(limit);
                    world.chat_ui.scroll_offset = world
                        .chat_ui
                        .scroll_offset
                        .saturating_add(1)
                        .min(max_scroll);
                }
                chat::SCRIPT_CHAT_SCROLL_DOWN => {
                    world.chat_ui.scroll_offset = world.chat_ui.scroll_offset.saturating_sub(1);
                }
                chat::SCRIPT_CHAT_SCROLL_BOTTOM => {
                    world.chat_ui.scroll_offset = 0;
                }
                chat::SCRIPT_CHAT_TOGGLE_F3 => {
                    let f3_hash = if self.shell.loader().by_hash(LEGACY_F3_FRAME_HASH).is_some() {
                        LEGACY_F3_FRAME_HASH
                    } else {
                        F3_EQUIPMENT_HASH
                    };
                    toggle_normal_screen(&mut self.shell, f3_hash, result);
                    if result.opened == Some(f3_hash) {
                        if let Some(screen) = self
                            .shell
                            .screens_mut()
                            .iter_mut()
                            .find(|s| s.hash == f3_hash)
                        {
                            bind_legacy_world_screen(screen, self.pak_source.as_ref());
                            if f3_hash == LEGACY_F3_FRAME_HASH {
                                on_legacy_f3_opened(world, screen);
                            }
                        }
                    }
                }
                chat::SCRIPT_CHAT_TOGGLE_F4 => {
                    let f4_hash = if self
                        .shell
                        .loader()
                        .by_hash(LEGACY_F4_INVENTORY_HASH)
                        .is_some()
                    {
                        LEGACY_F4_INVENTORY_HASH
                    } else {
                        F4_INVENTORY_HASH
                    };
                    toggle_normal_screen(&mut self.shell, f4_hash, result);
                    if result.opened == Some(f4_hash) {
                        if let Some(screen) = self
                            .shell
                            .screens_mut()
                            .iter_mut()
                            .find(|s| s.hash == f4_hash)
                        {
                            bind_legacy_world_screen(screen, self.pak_source.as_ref());
                        }
                    }
                }
                chat::SCRIPT_CHAT_TOGGLE_F5 => {
                    sync_legacy_f5_route_layout(
                        &mut self.shell,
                        world,
                        self.legacy_f5_assets.as_ref(),
                        self.pak_source.as_ref(),
                    );
                    let f5_hash = if self
                        .shell
                        .loader()
                        .by_hash(skill_screen::LEGACY_F5_FRAME_HASH)
                        .is_some()
                    {
                        skill_screen::LEGACY_F5_FRAME_HASH
                    } else {
                        skill_screen::F5_SKILLS_HASH
                    };
                    toggle_normal_screen(&mut self.shell, f5_hash, result);
                    if result.opened == Some(f5_hash) {
                        if let Some(screen) = self
                            .shell
                            .screens_mut()
                            .iter_mut()
                            .find(|s| s.hash == f5_hash)
                        {
                            bind_legacy_world_screen(screen, self.pak_source.as_ref());
                            skill_screen::set_f5_tab(&mut world.skill_ui, screen, 0);
                        }
                        world.skill_ui.scroll_offset = 0;
                        world.skill_ui.learn_mode = false;
                        world.skill_ui.live_skill_page = 0;
                        world.skill_ui.book_scroll_offset = [0, 0];
                        world.skill_ui.hovered_book_appendix = None;
                        let _ = close_skill_level_picker(&mut self.shell, &mut world.skill_ui);
                        skill_screen::sync_legacy_f5_book_widgets(
                            &mut self.shell,
                            &world.session,
                            &mut world.skill_ui,
                            Some(metrics),
                        );
                    } else if result.closed == Some(f5_hash) {
                        world.skill_ui.scroll_offset = 0;
                        world.skill_ui.learn_mode = false;
                        world.skill_ui.live_skill_page = 0;
                        world.skill_ui.book_scroll_offset = [0, 0];
                        world.skill_ui.hovered_book_appendix = None;
                        let _ = close_screen_by_hash(&mut self.shell, skill_screen::F5_INFO_HASH);
                        let _ = close_screen_by_hash(
                            &mut self.shell,
                            skill_screen::LEGACY_BOOK_APPENDIX_HASH,
                        );
                        world.skill_ui.info_target = None;
                        let _ = close_skill_level_picker(&mut self.shell, &mut world.skill_ui);
                    }
                }
                chat::SCRIPT_CHAT_TOGGLE_F11 => {
                    let quest_hash = if self
                        .shell
                        .loader()
                        .by_hash(quest_log::LEGACY_F11_QUEST_FRAME_HASH)
                        .is_some()
                    {
                        quest_log::LEGACY_F11_QUEST_FRAME_HASH
                    } else {
                        quest_log::F11_QUEST_LOG_HASH
                    };
                    toggle_normal_screen(&mut self.shell, quest_hash, result);
                    if result.opened == Some(quest_hash) {
                        if let Some(screen) = self
                            .shell
                            .screens_mut()
                            .iter_mut()
                            .find(|s| s.hash == quest_hash)
                        {
                            bind_legacy_world_screen(screen, self.pak_source.as_ref());
                        }
                    }
                }
                chat::SCRIPT_CHAT_OPEN_SYSTEM_MENU => {
                    let system_menu_hash = if self
                        .shell
                        .loader()
                        .by_hash(LEGACY_SYSTEM_MENU_HASH)
                        .is_some()
                    {
                        LEGACY_SYSTEM_MENU_HASH
                    } else {
                        SYSTEM_MENU_HASH
                    };
                    if !self.shell.has_modal() && self.shell.open_modal(system_menu_hash) {
                        if let Some(screen) = self
                            .shell
                            .screens_mut()
                            .iter_mut()
                            .find(|s| s.hash == system_menu_hash)
                        {
                            bind_legacy_screen_widgets(screen);
                        }
                        result.opened = Some(system_menu_hash);
                        world.skill_ui.hovered_skill = None;
                    }
                }
                t if matches!(
                    t,
                    chat::SCRIPT_CHAT_TOGGLE_FRIENDS
                        | chat::SCRIPT_CHAT_TOGGLE_MERIDIAN
                        | chat::SCRIPT_CHAT_TOGGLE_SIZE
                        | chat::SCRIPT_CHAT_SCROLL_THUMB
                        | chat::SCRIPT_CHAT_TOGGLE_EMOTES
                        | chat::SCRIPT_CHAT_TOGGLE_MOTIONS
                        | chat::SCRIPT_CHAT_TOGGLE_FIGHT_MODE
                        | chat::SCRIPT_CHAT_TOGGLE_MOTION_STATE
                        | chat::SCRIPT_FACE_PREV_PAGE
                        | chat::SCRIPT_FACE_NEXT_PAGE
                        | chat::SCRIPT_INTERACT_CANCEL
                        | chat::SCRIPT_CHAT_OPEN_BATTLEGROUND
                        | chat::SCRIPT_CHAT_OPEN_COMBAT_BATTLE
                        | chat::SCRIPT_CHAT_OPEN_COMBAT_GEST
                        | chat::SCRIPT_CHAT_OPEN_COMBAT_PVP
                        | chat::SCRIPT_CHAT_OPEN_3V3
                        | chat::SCRIPT_CHAT_MOTION_WALK
                        | chat::SCRIPT_CHAT_MOTION_SIT
                ) || t.starts_with(chat::SCRIPT_CHAT_FIGHT_MODE_PREFIX) =>
                {
                    let chat_view = world.session.chat_view();
                    let action = chat::handle_chat_script_action(
                        token.as_str(),
                        &mut world.chat_ui,
                        &chat_view,
                        world.session.emote_catalog(),
                    );
                    if let Some(action) = action {
                        match action {
                            chat::ChatButtonAction::OpenTarget(target) => {
                                pending_script_cmds.push(ScriptHostCommand::OpenWindow {
                                    target: target.to_owned(),
                                    args: Vec::new(),
                                });
                            }
                            chat::ChatButtonAction::ToggleFaceSelector(true) => {
                                if self.shell.open(chat::LEGACY_FACE_SELECTOR_HASH) {
                                    if let Some(screen) = self
                                        .shell
                                        .screens_mut()
                                        .iter_mut()
                                        .find(|s| s.hash == chat::LEGACY_FACE_SELECTOR_HASH)
                                    {
                                        chat::bind_legacy_face_selector_widgets(screen, |hash| {
                                            sprite_exists_in_pak(self.pak_source.as_ref(), hash)
                                        });
                                    }
                                    result.opened = Some(chat::LEGACY_FACE_SELECTOR_HASH);
                                } else {
                                    world.chat_ui.face_selector_open = false;
                                }
                            }
                            chat::ChatButtonAction::ToggleFaceSelector(false) => {
                                close_screen_by_hash(
                                    &mut self.shell,
                                    chat::LEGACY_FACE_SELECTOR_HASH,
                                );
                            }
                            chat::ChatButtonAction::SetFightMode(mode) => {
                                pending_script_cmds.push(ScriptHostCommand::SwitchToggle {
                                    target: "pk".to_owned(),
                                    mode,
                                });
                            }
                            chat::ChatButtonAction::ToggleMotionRun => {
                                pending_script_cmds.push(ScriptHostCommand::SwitchToggle {
                                    target: "run".to_owned(),
                                    mode: None,
                                });
                            }
                            chat::ChatButtonAction::ToggleSit => {
                                pending_script_cmds.push(ScriptHostCommand::SwitchToggle {
                                    target: "sit".to_owned(),
                                    mode: None,
                                });
                            }
                            chat::ChatButtonAction::InteractiveCancel => {
                                world
                                    .session
                                    .send_interactive_clean(jx2_protocol::C2sInteractiveClean);
                                close_screen_by_hash(
                                    &mut self.shell,
                                    chat::LEGACY_PLAYER_INTERACT_HASH,
                                );
                            }
                            chat::ChatButtonAction::Consumed => {
                                if !world.chat_ui.face_selector_open {
                                    close_screen_by_hash(
                                        &mut self.shell,
                                        chat::LEGACY_FACE_SELECTOR_HASH,
                                    );
                                }
                            }
                            chat::ChatButtonAction::InsertText(text) => {
                                append_chat_input_link(
                                    &mut self.shell,
                                    self.pak_source.as_ref(),
                                    now_ms,
                                    &text,
                                );
                                if !world.chat_ui.face_selector_open {
                                    close_screen_by_hash(
                                        &mut self.shell,
                                        chat::LEGACY_FACE_SELECTOR_HASH,
                                    );
                                }
                            }
                            chat::ChatButtonAction::InteractiveApply { kind } => {
                                let mut overlay_result = ShellResult::default();
                                apply_chat_button_action(
                                    &mut self.shell,
                                    self.pak_source.as_ref(),
                                    world,
                                    now_ms,
                                    chat::ChatButtonAction::InteractiveApply { kind },
                                    &mut overlay_result,
                                );
                                if overlay_result.opened.is_some() {
                                    result.opened = overlay_result.opened;
                                }
                            }
                        }
                    }
                }
                npc_dialog_panel::SCRIPT_GET_STRING_OK => {
                    let _ = submit_get_string_input(&mut self.shell, world);
                }
                npc_dialog_panel::SCRIPT_GET_STRING_CANCEL => {
                    world.session.cancel_common_input_local();
                    world.last_common_input_prompt = None;
                    let _ = close_screen_by_hash(
                        &mut self.shell,
                        npc_dialog_panel::LEGACY_GET_STRING_HASH,
                    );
                    let _ =
                        close_screen_by_hash(&mut self.shell, npc_dialog_panel::GET_STRING_HASH);
                }
                npc_dialog_panel::SCRIPT_COUNTDOWN_FIRST
                | npc_dialog_panel::SCRIPT_COUNTDOWN_CLOSE => {
                    let choice = u8::from(token == npc_dialog_panel::SCRIPT_COUNTDOWN_FIRST);
                    let _ = world.session.confirm_countdown_choice(choice);
                    let _ = close_screen_by_hash(
                        &mut self.shell,
                        npc_dialog_panel::LEGACY_COUNTDOWN_DIALOG_HASH,
                    );
                    let _ = close_screen_by_hash(
                        &mut self.shell,
                        npc_dialog_panel::COUNTDOWN_DIALOG_HASH,
                    );
                }
                world_huds::SCRIPT_INTERACTIVE_EXPAND | world_huds::SCRIPT_INTERACTIVE_UNEXPAND => {
                    world.interactive_bar_expanded = token == world_huds::SCRIPT_INTERACTIVE_EXPAND;
                    if let Some(screen) = self
                        .shell
                        .screens_mut()
                        .iter_mut()
                        .find(|s| s.hash == world_huds::LEGACY_INTERACTIVE_BAR_HASH)
                    {
                        world_huds::bind_legacy_interactive_bar_widgets(
                            screen,
                            world.interactive_bar_expanded,
                        );
                        world_huds::sync_interactive_bar_battlefield_button(
                            screen,
                            world.parity.battlefield.is_battlefield_active(),
                            world.interactive_bar_expanded,
                        );
                        let show_counter = world_huds::interactive_bar_show_counter(screen);
                        world_huds::sync_interactive_bar_life_energy(
                            screen,
                            world.session.life_energy(),
                            world.interactive_bar_expanded,
                            show_counter,
                        );
                    }
                }
                world_huds::SCRIPT_INTERACTIVE_TRADE => {
                    if let Some(ent) = selected_other_player(world) {
                        *pending_trade_invite = Some(ent.dw_id);
                    }
                }
                world_huds::SCRIPT_INTERACTIVE_PARTY => {
                    if let Some(dw_id) = selected_other_player(world).map(|ent| ent.dw_id) {
                        let party_role = world.session.party_view().role;
                        if let Some(req) =
                            player_interact::party_action_for_target(party_role, dw_id)
                        {
                            if !self.game_transport.is_connected() {
                                world.party_ui.status_banner = Some(party::format_party_error(
                                    jx2_social::PartyActionError::Disconnected,
                                ));
                            } else {
                                match world.session.request_party_action(req) {
                                    Ok(_) => world.party_ui.status_banner = None,
                                    Err(err) => {
                                        world.party_ui.status_banner =
                                            Some(party::format_party_error(err));
                                    }
                                }
                            }
                        }
                    }
                }
                world_huds::SCRIPT_INTERACTIVE_STALL => {
                    if let Some(ent) = selected_other_player(world) {
                        *pending_stall_inspect = Some(ent.dw_id);
                    }
                }
                world_huds::SCRIPT_INTERACTIVE_WHISPER => {
                    if let Some(name) = selected_other_player(world)
                        .map(|ent| ent.name.trim().to_owned())
                        .filter(|name| !name.is_empty())
                    {
                        let _ = prefill_chat_input(
                            &mut self.shell,
                            self.pak_source.as_ref(),
                            now_ms,
                            &format!("/{name} "),
                        );
                    }
                }
                stall::SCRIPT_STALL_VIEW_MESSAGE => {
                    world.stall_ui.status_banner = Some("Stall messages: see chat log".to_owned());
                    let _ = focus_chat_edit(&mut self.shell, self.pak_source.as_ref(), now_ms);
                }
                stall::SCRIPT_STALL_LEFT_MESSAGE => {
                    let seller_name = world
                        .session
                        .buyer_stall_view()
                        .seller_dw_id
                        .and_then(|dw_id| world.session.sim.world.get_by_dw_id(dw_id))
                        .and_then(|key| world.session.sim.world.get(key))
                        .map(|ent| ent.name.trim().to_owned())
                        .filter(|name| !name.is_empty());
                    if let Some(name) = seller_name {
                        let _ = prefill_chat_input(
                            &mut self.shell,
                            self.pak_source.as_ref(),
                            now_ms,
                            &format!("/{name} "),
                        );
                    } else {
                        let _ = focus_chat_edit(&mut self.shell, self.pak_source.as_ref(), now_ms);
                    }
                }
                world_huds::SCRIPT_ANTI_ENTHRALLMENT_CLICK => {
                    let secs = world_huds::local_anti_addiction(&world.session).value_lo;
                    world
                        .session
                        .push_system_message(world_huds::anti_enthrallment_stage_message(secs));
                }
                world_huds::SCRIPT_INTERACTIVE_FOLLOW => {
                    if let Some(dw_id) = selected_other_player(world).map(|ent| ent.dw_id) {
                        let _ = world.session.start_follow_player(dw_id);
                    }
                }
                ib_shop::SCRIPT_IB_LOCK_STORE => {
                    open_storage_lock_modal(
                        &mut self.shell,
                        world,
                        self.pak_source.as_ref(),
                        self.audio.as_ref(),
                    );
                }
                _ => {}
            }
        }
        if let Some(choice) = pending_anti_plug_select {
            self.select_anti_plug_choice(choice);
        }
        if pending_anti_plug_confirm {
            self.confirm_anti_plug();
        }
        if !pending_script_cmds.is_empty() {
            self.apply_script_commands(pending_script_cmds, result, now_ms);
        }
    }

    fn handle_system_and_options_actions(&mut self, result: &mut ShellResult) {
        if result.closed.is_some_and(is_options_hash) {
            self.options.discard();
        }

        let mut tokens = Vec::new();
        for action in &result.actions {
            if let UiAction::RunScript(s) = action {
                if matches!(
                    s.as_str(),
                    SCRIPT_OPEN_OPTIONS
                        | SCRIPT_OPT_MODE_WINDOWED
                        | SCRIPT_OPT_MODE_BORDERLESS
                        | SCRIPT_OPT_VOL_DEC
                        | SCRIPT_OPT_VOL_INC
                        | SCRIPT_OPT_MUSIC_DEC
                        | SCRIPT_OPT_MUSIC_INC
                        | SCRIPT_OPT_SFX_DEC
                        | SCRIPT_OPT_SFX_INC
                        | SCRIPT_OPT_AMBIENT_DEC
                        | SCRIPT_OPT_AMBIENT_INC
                        | SCRIPT_OPT_TOGGLE_HIDE_NEAR
                        | SCRIPT_OPT_TOGGLE_EXCHANGE
                        | SCRIPT_OPT_TOGGLE_LIGHT
                        | SCRIPT_OPT_TOGGLE_OUTFITS
                        | SCRIPT_OPT_TOGGLE_ENHANCE
                        | SCRIPT_OPT_TOGGLE_GAME_HELP
                        | SCRIPT_OPT_POP_MENU
                        | SCRIPT_OPT_RES_NEXT
                        | SCRIPT_OPT_DEFAULT
                        | SCRIPT_OPT_APPLY
                        | SCRIPT_OPT_CANCEL
                        | SCRIPT_EXIT_GAME
                        | SCRIPT_EXIT_TO_SEL_GAME
                        | SCRIPT_CLOSE_SYSTEM_MENU
                ) {
                    tokens.push(s.clone());
                }
            }
        }

        if tokens.is_empty() {
            return;
        }

        let is_handled = |s: &str| {
            matches!(
                s,
                SCRIPT_OPEN_OPTIONS
                    | SCRIPT_OPT_MODE_WINDOWED
                    | SCRIPT_OPT_MODE_BORDERLESS
                    | SCRIPT_OPT_VOL_DEC
                    | SCRIPT_OPT_VOL_INC
                    | SCRIPT_OPT_MUSIC_DEC
                    | SCRIPT_OPT_MUSIC_INC
                    | SCRIPT_OPT_SFX_DEC
                    | SCRIPT_OPT_SFX_INC
                    | SCRIPT_OPT_AMBIENT_DEC
                    | SCRIPT_OPT_AMBIENT_INC
                    | SCRIPT_OPT_TOGGLE_HIDE_NEAR
                    | SCRIPT_OPT_TOGGLE_EXCHANGE
                    | SCRIPT_OPT_TOGGLE_LIGHT
                    | SCRIPT_OPT_TOGGLE_OUTFITS
                    | SCRIPT_OPT_TOGGLE_ENHANCE
                    | SCRIPT_OPT_TOGGLE_GAME_HELP
                    | SCRIPT_OPT_POP_MENU
                    | SCRIPT_OPT_RES_NEXT
                    | SCRIPT_OPT_DEFAULT
                    | SCRIPT_OPT_APPLY
                    | SCRIPT_OPT_CANCEL
                    | SCRIPT_EXIT_GAME
                    | SCRIPT_EXIT_TO_SEL_GAME
                    | SCRIPT_CLOSE_SYSTEM_MENU
            )
        };
        result.actions.retain(|action| match action {
            UiAction::RunScript(s) => !is_handled(s),
            _ => true,
        });
        result.scripts.retain(|s| !is_handled(s));
        result.consumed = true;
        result.redraw = true;

        for token in tokens {
            match token.as_str() {
                SCRIPT_OPEN_OPTIONS => {
                    self.open_options_modal(result);
                }
                SCRIPT_OPT_MODE_WINDOWED => {
                    self.options.set_mode(WindowMode::Windowed);
                    self.sync_options_widgets();
                }
                SCRIPT_OPT_MODE_BORDERLESS => {
                    self.options.set_mode(WindowMode::Borderless);
                    self.sync_options_widgets();
                }
                SCRIPT_OPT_VOL_DEC => {
                    self.options.adjust_volume(-10);
                    self.sync_options_widgets();
                }
                SCRIPT_OPT_VOL_INC => {
                    self.options.adjust_volume(10);
                    self.sync_options_widgets();
                }
                SCRIPT_OPT_APPLY => {
                    let ok = self.options.apply(
                        self.settings
                            .as_mut()
                            .map(|s| s.as_mut() as &mut dyn SettingsSink),
                    );
                    if ok {
                        if let Some(closed) = self.close_options_screen() {
                            result.closed = Some(closed);
                        }
                    } else {
                        self.sync_options_widgets();
                    }
                }
                SCRIPT_OPT_CANCEL => {
                    self.options.discard();
                    if let Some(closed) = self.close_options_screen() {
                        result.closed = Some(closed);
                    }
                }
                SCRIPT_OPT_RES_NEXT => {
                    self.options.cycle_resolution();
                    self.sync_options_widgets();
                }
                SCRIPT_OPT_POP_MENU => {
                    self.options.toggle_resolution_dropdown();
                    self.sync_options_widgets();
                }
                SCRIPT_OPT_DEFAULT => {
                    self.options.reset_defaults();
                    self.sync_options_widgets();
                }
                SCRIPT_EXIT_GAME => {
                    self.disconnect_active_sessions();
                    self.exit_requested = true;
                }
                SCRIPT_EXIT_TO_SEL_GAME => {
                    if self.login.is_some() {
                        self.return_to_login_from_world();
                    } else {
                        if let Some(id) = self
                            .shell
                            .screens()
                            .iter()
                            .find(|s| is_system_menu_hash(s.hash))
                            .map(|s| s.id)
                        {
                            result.closed = self.shell.close(id);
                        }
                        self.disconnect_active_sessions();
                    }
                }
                SCRIPT_CLOSE_SYSTEM_MENU => {
                    if let Some(id) = self
                        .shell
                        .screens()
                        .iter()
                        .find(|s| is_system_menu_hash(s.hash))
                        .map(|s| s.id)
                    {
                        result.closed = self.shell.close(id);
                    }
                }
                other => {
                    if self.options.handle_script_token(other) {
                        if other == SCRIPT_OPT_TOGGLE_OUTFITS {
                            if let Some(world) = self.world.as_mut() {
                                world.show_coat = self.options.runtime_toggles().show_outfits;
                            }
                        }
                        self.sync_options_widgets();
                    }
                }
            }
        }
    }

    pub fn tick(&mut self, now_ms: u32) {
        let fallback_metrics = jx2_ui::widgets::FixedMetrics {
            per_char: jx2_ui::shell::DEFAULT_CHAR_WIDTH,
        };
        self.tick_with(now_ms, &fallback_metrics);
    }

    pub fn tick_with(&mut self, now_ms: u32, metrics: &dyn TextMetrics) {
        let _ = self.shell.tick(now_ms);
        let audio_fallback_dt_ms = match self.last_audio_tick_ms.replace(now_ms) {
            Some(prev) => now_ms.saturating_sub(prev),
            None => 0,
        };
        let logo_timed_out = self.login.as_mut().is_some_and(|l| {
            l.logo_splash_active
                && now_ms.saturating_sub(*l.logo_splash_start_ms.get_or_insert(now_ms))
                    >= LOGO_SPLASH_TIMEOUT_MS
        });
        if logo_timed_out {
            let _ = self.dismiss_logo_splash();
        }
        let mut begin_world_entry_loading = false;
        if let Some(login) = self.login.as_mut() {
            let events = login.bishop.poll();
            if !events.is_empty() {
                for event in events {
                    match event {
                        BishopEvent::DynamicPasswordChallenge { challenge, .. } => {
                            close_connect_info(&mut self.shell, login);
                            if self
                                .shell
                                .loader()
                                .by_hash(LEGACY_DYNAMIC_PASSWORD_HASH)
                                .is_some()
                                && !self
                                    .shell
                                    .screens()
                                    .iter()
                                    .any(|s| s.hash == LEGACY_DYNAMIC_PASSWORD_HASH)
                            {
                                self.shell
                                    .open_full(LEGACY_DYNAMIC_PASSWORD_HASH, true, false);
                            }
                            if let Some(screen) =
                                bind_and_sync_dynamic_password_screen(&mut self.shell, &challenge)
                            {
                                if let Some(id) = screen.tree.find("Input") {
                                    let _ = screen.focus_edit(id, now_ms);
                                }
                            } else {
                                handle_connect_info_cancel(&mut self.shell, login, now_ms);
                            }
                        }
                        BishopEvent::AuthFailed {
                            message,
                            result_code,
                            ..
                        } => {
                            close_screen_by_hash(&mut self.shell, LEGACY_DYNAMIC_PASSWORD_HASH);
                            tracing::warn!(?result_code, %message, "Bishop auth failed");
                            handle_bishop_auth_failed(
                                &mut self.shell,
                                login,
                                &message,
                                result_code,
                            );
                        }
                        BishopEvent::AuthVerified { result, .. } => {
                            close_screen_by_hash(&mut self.shell, LEGACY_DYNAMIC_PASSWORD_HASH);
                            tracing::info!("Bishop auth verified");
                            if let Some(acct) = result.account_str().filter(|s| !s.is_empty()) {
                                login.authenticated_account = Some(acct.to_string());
                            }
                            login.screen.on_auth_verified();
                            let _ = open_connect_info_progress(
                                &mut self.shell,
                                login,
                                ConnectInfoStage::FetchingRoles,
                            );
                        }
                        BishopEvent::RoleList { roles, .. } => {
                            tracing::info!(role_count = roles.len(), "Bishop role list received");
                            login.role_select.set_roles(roles);
                            let _ = close_connect_info(&mut self.shell, login);
                            for hash in [
                                LOGIN_SCREEN_HASH,
                                LEGACY_LOGIN_HASH,
                                LEGACY_REALM_SELECT_HASH,
                            ] {
                                if let Some(login_id) = self
                                    .shell
                                    .screens()
                                    .iter()
                                    .find(|s| s.hash == hash)
                                    .map(|s| s.id)
                                {
                                    let _ = self.shell.close(login_id);
                                }
                            }
                            let role_hash = if self
                                .shell
                                .loader()
                                .by_hash(LEGACY_ROLE_SELECT_HASH)
                                .is_some()
                            {
                                LEGACY_ROLE_SELECT_HASH
                            } else {
                                ROLE_SELECT_HASH
                            };
                            if !self
                                .shell
                                .screens()
                                .iter()
                                .any(|s| is_role_select_hash(s.hash))
                            {
                                let _ = self.shell.open_full(role_hash, false, false);
                                if let Some(screen) = self
                                    .shell
                                    .screens_mut()
                                    .iter_mut()
                                    .find(|s| s.hash == role_hash)
                                {
                                    bind_legacy_screen_widgets(screen);
                                }
                            }
                            sync_login_background(
                                &mut self.shell,
                                Some(&mut login.active_login_bg),
                            );
                        }
                        BishopEvent::RoleCreated { name, .. } => {
                            login.role_select.on_role_created(&name);
                            let _ = close_connect_info(&mut self.shell, login);
                            if let Some(create_id) = self
                                .shell
                                .screens()
                                .iter()
                                .find(|s| is_create_role_hash(s.hash))
                                .map(|s| s.id)
                            {
                                let _ = self.shell.close(create_id);
                            }
                            sync_login_background(
                                &mut self.shell,
                                Some(&mut login.active_login_bg),
                            );
                        }
                        BishopEvent::RoleCreateFailed { message, .. } => {
                            if login.bishop.has_live_link() {
                                login.role_select.on_create_failed(&message);
                                let modal_msg = login.connect_info.strings().get(7).to_string();
                                let _ = open_connect_info_error(
                                    &mut self.shell,
                                    login,
                                    modal_msg,
                                    ConnectReturnTarget::RoleSelect,
                                );
                            } else {
                                return_to_login_on_disconnect(
                                    &mut self.shell,
                                    login,
                                    self.audio.as_mut(),
                                    &message,
                                    now_ms,
                                );
                            }
                        }
                        BishopEvent::RoleDeleted { role_name, .. } => {
                            let target = if role_name.is_empty() {
                                login
                                    .connect_info
                                    .pending_delete_role_name()
                                    .map(str::to_string)
                                    .unwrap_or_default()
                            } else {
                                role_name
                            };
                            login.role_select.on_role_deleted(&target);
                            let _ = close_connect_info(&mut self.shell, login);
                            let _ = restore_connect_return_target(
                                &mut self.shell,
                                login,
                                ConnectReturnTarget::RoleSelect,
                                now_ms,
                            );
                        }
                        BishopEvent::RoleDeleteFailed { error_code, .. } => {
                            if login.bishop.has_live_link() {
                                let info_id = if error_code == 2 { 31 } else { 20 };
                                let modal_msg =
                                    login.connect_info.strings().get(info_id).to_string();
                                login.role_select.on_delete_failed(&modal_msg);
                                let _ = open_connect_info_error(
                                    &mut self.shell,
                                    login,
                                    modal_msg,
                                    ConnectReturnTarget::RoleSelect,
                                );
                            } else {
                                return_to_login_on_disconnect(
                                    &mut self.shell,
                                    login,
                                    self.audio.as_mut(),
                                    "Bishop delete role connection lost",
                                    now_ms,
                                );
                            }
                        }
                        BishopEvent::EnterGameInfo { info, .. } => {
                            tracing::info!(ip = %std::net::Ipv4Addr::from(info.game_ip), port = info.game_port, "Bishop enter-game info; connecting GameServer");
                            login.pending_enter_info = Some(info.clone());
                            if self.world_bootstrap.is_none() {
                                login
                                    .role_select
                                    .on_enter_failed("WORLD DATA NOT CONFIGURED");
                                let modal_msg = login.connect_info.strings().get(2).to_string();
                                let _ = open_connect_info_error(
                                    &mut self.shell,
                                    login,
                                    modal_msg,
                                    ConnectReturnTarget::RoleSelect,
                                );
                            } else if let Err(err) =
                                self.game_transport.connect(login.bishop.runtime(), &info)
                            {
                                tracing::warn!(%err, "GameServer connect rejected");
                                login.role_select.on_enter_failed(&err.to_string());
                                let modal_msg = login.connect_info.strings().get(2).to_string();
                                let _ = open_connect_info_error(
                                    &mut self.shell,
                                    login,
                                    modal_msg,
                                    ConnectReturnTarget::RoleSelect,
                                );
                            } else {
                                begin_world_entry_loading = true;
                            }
                        }
                        BishopEvent::EnterGameFailed { message, .. } => {
                            tracing::warn!(%message, "Bishop enter-game failed");
                            if login.bishop.has_live_link() {
                                login.role_select.on_enter_failed(&message);
                                let modal_msg = login.connect_info.strings().get(4).to_string();
                                let _ = open_connect_info_error(
                                    &mut self.shell,
                                    login,
                                    modal_msg,
                                    ConnectReturnTarget::RoleSelect,
                                );
                            } else {
                                return_to_login_on_disconnect(
                                    &mut self.shell,
                                    login,
                                    self.audio.as_mut(),
                                    &message,
                                    now_ms,
                                );
                            }
                        }
                    }
                }
                if let Some(screen) = self
                    .shell
                    .screens_mut()
                    .iter_mut()
                    .find(|s| is_login_hash(s.hash))
                {
                    login.screen.sync_widgets(screen);
                }
                if let Some(screen) = self
                    .shell
                    .screens_mut()
                    .iter_mut()
                    .find(|s| is_role_select_hash(s.hash))
                {
                    login.role_select.sync_widgets(screen);
                }
                if let Some(screen) = self
                    .shell
                    .screens_mut()
                    .iter_mut()
                    .find(|s| is_create_role_hash(s.hash))
                {
                    login.role_select.sync_create_widgets(screen);
                }
            }
        }

        if begin_world_entry_loading {
            self.world_entry_loading = true;
            self.loading.begin_map_transition(0, "");
            self.open_loading_overlay();
        }

        for event in self.game_transport.poll() {
            match event {
                GameTransportEvent::Failed { message, .. } => {
                    tracing::warn!(%message, "GameServer connection failed");
                    if self.world_entry_loading {
                        self.close_loading_overlay();
                    }
                    if let Some(login) = self.login.as_mut() {
                        login.role_select.on_enter_failed(&message);
                        let modal_msg = login.connect_info.strings().get(2).to_string();
                        let _ = open_connect_info_error(
                            &mut self.shell,
                            login,
                            modal_msg,
                            ConnectReturnTarget::RoleSelect,
                        );
                        if let Some(screen) = self
                            .shell
                            .screens_mut()
                            .iter_mut()
                            .find(|s| is_role_select_hash(s.hash))
                        {
                            login.role_select.sync_widgets(screen);
                        }
                    }
                }
                GameTransportEvent::Connected { initial_frame, .. } => {
                    tracing::info!(initial_len = initial_frame.len(), "GameServer connected");
                    let Some((vfs, tables)) = self
                        .world_bootstrap
                        .as_ref()
                        .map(|b| (Arc::clone(&b.vfs), b.tables.clone()))
                    else {
                        self.game_transport.disconnect();
                        if self.world_entry_loading {
                            self.close_loading_overlay();
                        }
                        if let Some(login) = self.login.as_mut() {
                            login
                                .role_select
                                .on_enter_failed("WORLD DATA NOT CONFIGURED");
                            let modal_msg = login.connect_info.strings().get(2).to_string();
                            let _ = open_connect_info_error(
                                &mut self.shell,
                                login,
                                modal_msg,
                                ConnectReturnTarget::RoleSelect,
                            );
                            if let Some(screen) = self
                                .shell
                                .screens_mut()
                                .iter_mut()
                                .find(|s| is_role_select_hash(s.hash))
                            {
                                login.role_select.sync_widgets(screen);
                            }
                        }
                        continue;
                    };

                    let init_result: Result<(), String> = (|| {
                        let registry = if let Some(existing) = self.shared_npc_res.get() {
                            Arc::clone(existing)
                        } else {
                            let loaded = Arc::new(
                                NpcResRegistry::load_from_vfs(&vfs).map_err(|e| e.to_string())?,
                            );
                            let _ = self.shared_npc_res.set(Arc::clone(&loaded));
                            loaded
                        };
                        let sim = WorldSimulation::with_shared_registry(Arc::clone(&vfs), registry)
                            .map_err(|e| e.to_string())?;
                        let session = GameSession::new(sim);
                        self.attach_world_items(session, &vfs, tables)
                            .map_err(|e| e.to_string())
                    })();

                    if let Err(err) = init_result {
                        tracing::warn!(%err, "world init failed");
                        self.game_transport.disconnect();
                        self.world = None;
                        if self.world_entry_loading {
                            self.close_loading_overlay();
                        }
                        if let Some(login) = self.login.as_mut() {
                            login
                                .role_select
                                .on_enter_failed(&format!("WORLD INIT FAILED: {err}"));
                            let modal_msg = login.connect_info.strings().get(4).to_string();
                            let _ = open_connect_info_error(
                                &mut self.shell,
                                login,
                                modal_msg,
                                ConnectReturnTarget::RoleSelect,
                            );
                            if let Some(screen) = self
                                .shell
                                .screens_mut()
                                .iter_mut()
                                .find(|s| is_role_select_hash(s.hash))
                            {
                                login.role_select.sync_widgets(screen);
                            }
                        }
                        continue;
                    }

                    let mut docs = world_item_layouts();
                    let mut has_legacy_paks = false;
                    let mut legacy_f5_assets = None;
                    if let Some(source) = self.pak_source.as_ref() {
                        has_legacy_paks = true;
                        let borrowed = source.borrow();
                        let archives = borrowed.archives();
                        if let Ok(legacy_loader) = LayoutLoader::from_archive_hashes(
                            &[LEGACY_SYSTEM_MENU_HASH, LEGACY_OPTIONS_HASH],
                            archives,
                        ) {
                            docs.extend(legacy_loader.layouts().iter().cloned());
                        }
                        if let Some(doc) = load_optional_layout(archives, LEGACY_LOADING_HASH) {
                            docs.push(doc);
                        }
                        if let Some(doc) = load_optional_layout(archives, LEGACY_CONNECT_INFO_HASH)
                        {
                            docs.push(prepare_legacy_connect_info_layout(&doc));
                        }
                        let (world_legacy_docs, f5_assets) = load_legacy_world_layouts(archives);
                        docs.extend(world_legacy_docs);
                        legacy_f5_assets = f5_assets;
                    }
                    let mut world_loader = LayoutLoader::from_docs(docs);
                    world_loader.set_exact_width_overrides(has_legacy_paks);
                    let mut world_shell = DawnUiShell::new(
                        world_loader,
                        self.shell.viewport(),
                        Box::new(MemoryClipboard::default()),
                    );
                    if let Some(source) = self.pak_source.as_ref() {
                        world_shell.set_sprite_dimensions(Box::new(Rc::clone(source)));
                    }
                    if let Some(audio) = self.audio.as_ref() {
                        world_shell.set_sfx_sink(audio.ui_sfx_sink());
                    }
                    self.shell = world_shell;
                    self.legacy_f5_assets = legacy_f5_assets;
                    ensure_chat_panel_open(&mut self.shell, self.pak_source.as_ref());
                    ensure_quickbar_open(&mut self.shell, self.pak_source.as_ref());
                    if self.world_entry_loading
                        && self
                            .world
                            .as_ref()
                            .is_some_and(|w| !w.session.sync_end_received())
                    {
                        self.open_loading_overlay();
                    }
                    let prev_active = self
                        .world
                        .as_ref()
                        .and_then(|world| world.skill_ui.selector.active);
                    let next_selector = self.build_skill_tree_popup_selector(prev_active);
                    if let Some(world) = self.world.as_mut() {
                        world.skill_ui.selector = next_selector;
                        let _ = world.session.feed_tcp_frame(&initial_frame);
                        sync_legacy_f5_route_layout(
                            &mut self.shell,
                            world,
                            self.legacy_f5_assets.as_ref(),
                            self.pak_source.as_ref(),
                        );
                        sync_role_button_sprite(&mut self.shell, world);
                    }
                    if let Some(login) = self.login.as_mut() {
                        login.connect_info.hide();
                        login.bishop.disconnect();
                    }
                }
                GameTransportEvent::Frame { payload, .. } => {
                    if let Some(world) = self.world.as_mut() {
                        let _ = world.session.feed_tcp_frame(&payload);
                        sync_legacy_f5_route_layout(
                            &mut self.shell,
                            world,
                            self.legacy_f5_assets.as_ref(),
                            self.pak_source.as_ref(),
                        );
                    }
                }
                GameTransportEvent::Disconnected { reason, .. } => {
                    if self.world_entry_loading {
                        self.close_loading_overlay();
                    }
                    self.on_game_transport_disconnected(&reason);
                }
            }
        }

        if self.world.is_none() {
            if let Some(login) = self.login.as_mut() {
                sync_role_preview_target(&self.shell, login);
                if login.role_preview.target.is_some() {
                    login
                        .role_preview
                        .advance((audio_fallback_dt_ms as f32) / 1000.0);
                    if let Some((screen, _)) = active_preview_screen(&self.shell) {
                        if is_widget_pressed(screen, "btnTurnLeft") {
                            login.role_preview.turn_left(DEFAULT_PREVIEW_TURN_STEP_RAD);
                        }
                        if is_widget_pressed(screen, "btnTurnRight") {
                            login.role_preview.turn_right(DEFAULT_PREVIEW_TURN_STEP_RAD);
                        }
                    }
                }
            }
        }

        let trade_connected = self.game_transport.is_connected();
        let active_vfs = self.active_world_vfs().cloned();
        if let Some(world) = self.world.as_mut() {
            let refresh_epoch = world.session.guild_base_refresh_epoch();
            if refresh_epoch != world.guild_ui.last_base_refresh_epoch {
                world.guild_ui.last_base_refresh_epoch = refresh_epoch;
                world.guild_ui.status_banner = None;
            }
            let dt_ms = world
                .last_tick_ms
                .map_or(0, |prev| now_ms.saturating_sub(prev));
            world.last_tick_ms = Some(now_ms);
            let raw_dt = Duration::from_millis(u64::from(dt_ms));
            let clamped_dt = Duration::from_millis(u64::from(dt_ms.min(250)));

            let vfs_ref = active_vfs.as_deref();
            let subworld_id = world.session.sim.world.subworld.subworld_id;
            if subworld_id != 0 {
                if world.map_runtime.active_map_id() != Some(subworld_id)
                    || world.session.sim.world.obstacle_grid.is_none()
                {
                    let initial_mps =
                        local_player_mps(&world.session)
                            .or_else(|| {
                                world.session.sim.world.subworld.center_region.map(|r| {
                                    WorldMpsCoord::new_2d(r.rx * 512 + 256, r.ry * 1024 + 512)
                                })
                            })
                            .unwrap_or_else(|| WorldMpsCoord::new_2d(0, 0));
                    if !self.world_entry_loading
                        && world.map_runtime.active_map_id() != Some(subworld_id)
                        && vfs_ref.is_some()
                        && !world.map_runtime.has_failed_vfs_load(subworld_id)
                    {
                        self.loading.begin_map_transition(subworld_id, "");
                        if !self
                            .shell
                            .screens()
                            .iter()
                            .any(|s| s.hash == LEGACY_LOADING_HASH)
                            && self.shell.open_full(LEGACY_LOADING_HASH, false, false)
                        {
                            if let Some(screen) = self
                                .shell
                                .screens()
                                .iter()
                                .find(|s| s.hash == LEGACY_LOADING_HASH)
                            {
                                self.loading.load_tips_from_screen(screen);
                            }
                        }
                    }
                    let _ = world.map_runtime.load_map_if_changed(
                        vfs_ref,
                        subworld_id,
                        initial_mps,
                        &mut world.session.sim.world,
                    );
                    world.last_render_frame = None;
                }
                if let Some(audio) = self.audio.as_mut() {
                    if audio.active_map_id() != Some(subworld_id) {
                        audio.stop_world_loops();
                        audio.on_map_changed(subworld_id);
                    }
                }
            }

            world.sim_elapsed_ms = world.sim_elapsed_ms.saturating_add(u64::from(dt_ms));
            let sim_now = world.sim_clock_base + Duration::from_millis(world.sim_elapsed_ms);
            let frame_dt_ms = world.session.step_simulated(raw_dt, sim_now);
            sync_shortcut_runtime_context(world);
            // Sync camera to post-tick focus before snapshot collection so frustum culling and
            // entity overlays are computed once against the final viewport.
            sync_world_camera_to_local_player(world);
            let mut frame = world.last_render_frame.take().unwrap_or_default();
            world
                .session
                .collect_render_frame_into(&world.camera, frame_dt_ms, &mut frame);
            if let Some(audio) = self.audio.as_mut() {
                // Sync the 2D listener to the post-simulation player position before spatial SFX dispatch.
                let listener_mps = local_player_visual_mps(&world.session);
                audio.tick(clamped_dt, listener_mps);
                audio.play_missile_events(&frame.missile_audio_events);
                audio.play_skill_audio_events(&frame.skill_audio_events);
                audio.play_npc_action_audio_events(&frame.npc_action_audio_events);
                audio.on_weather_changed(frame.weather);
                audio.play_game_audio_events(&frame.game_audio_events);
            }

            let outcome = world.session.take_automation_outcome();
            if !outcome.is_empty() {
                world.last_automation_outcome = Some(outcome);
            }

            world.last_render_frame = Some(frame);

            if !self.world_entry_loading && self.loading.active {
                self.loading.tick(dt_ms);
                if let Some(screen) = self
                    .shell
                    .screens_mut()
                    .iter_mut()
                    .find(|s| s.hash == LEGACY_LOADING_HASH)
                {
                    self.loading.sync_widgets(screen);
                }
                let map_ready = world.map_runtime.active_map_id() == Some(subworld_id)
                    && world.map_runtime.region_grid().is_some();
                let map_load_blocked = subworld_id == 0
                    || vfs_ref.is_none()
                    || world.map_runtime.has_failed_vfs_load(subworld_id);
                if map_ready || map_load_blocked {
                    self.loading.complete();
                    if let Some(id) = self
                        .shell
                        .screens()
                        .iter()
                        .find(|s| s.hash == LEGACY_LOADING_HASH)
                        .map(|s| s.id)
                    {
                        let _ = self.shell.close(id);
                    }
                }
            }

            if let Some(local_mps) = local_player_mps(&world.session) {
                let _ = world.map_runtime.update_focus_regions(
                    vfs_ref,
                    local_mps,
                    &mut world.session.sim.world,
                );
            }

            if world.player_menu.as_ref().is_some_and(|menu| {
                world
                    .session
                    .sim
                    .world
                    .get_by_dw_id(menu.target_dw_id)
                    .is_none()
            }) {
                world.player_menu = None;
            }
            sync_legacy_f5_route_layout(
                &mut self.shell,
                world,
                self.legacy_f5_assets.as_ref(),
                self.pak_source.as_ref(),
            );
            sync_skill_ui_panels_inner(&mut self.shell, self.pak_source.as_ref(), world);
            skill_screen::sync_legacy_f5_book_widgets(
                &mut self.shell,
                &world.session,
                &mut world.skill_ui,
                Some(metrics),
            );
            if world.skill_ui.info_target.is_some_and(|(owner_dw_id, _)| {
                skill_screen::local_player_dw_id(&world.session) != Some(owner_dw_id)
            }) {
                let _ = close_screen_by_hash(&mut self.shell, skill_screen::F5_INFO_HASH);
                world.skill_ui.info_target = None;
            }
            sync_trade_panels_inner(
                &mut self.shell,
                self.pak_source.as_ref(),
                self.audio.as_ref(),
                world,
                trade_connected,
            );
            sync_stall_panels_inner(
                &mut self.shell,
                self.pak_source.as_ref(),
                self.audio.as_ref(),
                world,
            );
            sync_storage_panels_inner(
                &mut self.shell,
                self.pak_source.as_ref(),
                self.audio.as_ref(),
                world,
            );
            sync_shop_panels_inner(
                &mut self.shell,
                self.pak_source.as_ref(),
                self.audio.as_ref(),
                world,
            );
            sync_equip_shop_panel_inner(
                &mut self.shell,
                self.pak_source.as_ref(),
                self.audio.as_ref(),
                world,
            );
            sync_offline_trade_panel_inner(&mut self.shell, world);
            sync_npc_dialog_panels_inner(
                &mut self.shell,
                self.pak_source.as_ref(),
                self.audio.as_ref(),
                world,
                now_ms,
            );
            item_protection::sync_f4_protection_modal(
                &mut self.shell,
                &mut world.protect_ui,
                &world.session,
                skill_screen::local_player_dw_id(&world.session),
            );
            {
                let open_ui_events = world.session.drain_open_ui_events();
                let parity_s2c_events = world.session.drain_parity_s2c_events();
                let sysmsg_events = world.session.drain_system_message_events();
                let vfs = Self::resolve_world_vfs(
                    self.world_vfs_override.as_ref(),
                    self.world_bootstrap.as_ref(),
                );
                let mut parity_ctx = ParityModuleCtx {
                    shell: &mut self.shell,
                    session: &mut world.session,
                    pak_source: self.pak_source.as_ref(),
                    vfs,
                    audio: self.audio.as_ref(),
                    last_cursor: self.last_cursor,
                    now_ms,
                };
                for event in open_ui_events {
                    let _ = world.parity.on_open_ui(event, &mut parity_ctx);
                    handle_offline_trade_open_ui_event(
                        event,
                        &mut world.offline_trade_ui,
                        parity_ctx.shell,
                        parity_ctx.session,
                        parity_ctx.pak_source,
                        parity_ctx.audio,
                    );
                }
                for event in &parity_s2c_events {
                    if matches!(
                        event,
                        ParityS2cEvent::InteractiveRequest(_)
                            | ParityS2cEvent::InteractiveResponse(_)
                            | ParityS2cEvent::InteractiveCleanSync(_)
                            | ParityS2cEvent::InteractiveFlagSync(_)
                    ) {
                        tracing::trace!(?event, "interactive parity S2C event");
                    }
                    let _ = world.parity.on_parity_s2c(event, &mut parity_ctx);
                }
                for event in &sysmsg_events {
                    let _ = world.parity.on_system_message(event, &mut parity_ctx);
                }
                world.parity.tick(&mut parity_ctx, metrics);
            }
            let compose_progress_update = world.parity.crafting.sync_compose_progress_snapshot();
            if self.shell.has_modal()
                || is_pointer_blocked_by_synthetic_map(&self.shell, world, self.last_cursor)
            {
                world.left_world_move_held = false;
                world.hovered_world_target = None;
                if self.shell.has_modal() {
                    world.skill_ui.hovered_skill = None;
                }
            } else if let Some(hover) = world.hovered_world_target {
                let stale = match hover {
                    WorldHoverTarget::Entity(dw_id) => world
                        .session
                        .sim
                        .world
                        .get_by_dw_id(dw_id)
                        .is_none_or(|key| {
                            world.session.sim.world.get(key).is_none_or(|ent| {
                                matches!(ent.doing, NpcDoing::Death | NpcDoing::Corpse)
                            }) || !matches!(
                                world.session.sim.world.evaluate_visibility(key),
                                VisibilityOutcome::Decided(EntityVisibility { model: true, .. })
                            )
                        }),
                    WorldHoverTarget::GroundObject(obj_id) => {
                        world.session.sim.world.ground_objects.get(obj_id).is_none()
                    }
                };
                if stale {
                    world.hovered_world_target = None;
                }
            }
            let _ = try_reissue_left_hold_move(
                &self.shell,
                world,
                self.last_cursor,
                ScreenCoord::new(self.last_cursor.x as f32, self.last_cursor.y as f32),
                now_ms,
            );
            let in_guild = world.session.is_in_guild();
            if !in_guild {
                world.guild_ui.initial_sync_sent = false;
            }
            if self
                .shell
                .screens()
                .iter()
                .any(|s| guild::is_guild_panel_hash(s.hash))
            {
                guild::sync_guild_edit_visibility(
                    &mut self.shell,
                    in_guild,
                    world.guild_ui.active_tab,
                );
                guild::sync_legacy_online_checkbox(&mut self.shell, world.guild_ui.online_only);
            }
            if self
                .shell
                .screens()
                .iter()
                .any(|s| s.hash == party::LEGACY_PARTY_PANEL_HASH)
            {
                let party_view = world.session.party_view();
                party::sync_legacy_party_widgets(&mut self.shell, &party_view);
            }
            let shichen_names = self.shichen_names.get_or_insert_with(|| {
                self.pak_source
                    .as_ref()
                    .and_then(|source| {
                        source.borrow().archives().iter().find_map(|pak| {
                            pak.read_file_by_hash(crate::minimap::LEGACY_TIME_SETTING_INI_HASH)
                                .ok()
                        })
                    })
                    .map(|bytes| crate::minimap::parse_shichen_names(&bytes))
                    .unwrap_or_else(crate::minimap::default_shichen_names)
            });
            let map_name = world
                .map_runtime
                .active_map_entry()
                .map(|entry| entry.name_utf8.as_str())
                .unwrap_or("");
            let player_mps = local_player_mps(&world.session);
            let flag_mps = world
                .world_map
                .last_dest_mps(world.session.sim.world.subworld.subworld_id)
                .or_else(|| {
                    world
                        .minimap_ctrl
                        .flag_mps
                        .map(|(x, y)| WorldMpsCoord::new_2d(x, y))
                });
            let shichen_idx = match world.session.server_frame() {
                Some(frame) => ((frame / 12_000) % 12) as usize,
                None => ((world.sim_elapsed_ms / 120_000) % 12) as usize,
            };
            let shichen = shichen_names[shichen_idx].as_str();
            let realm_name = self
                .login
                .as_ref()
                .and_then(|login| login.screen.selected_realm())
                .map(|realm| realm.name.as_str());
            let gather_progress = world.session.gather_progress();
            for screen in self.shell.screens_mut() {
                if screen.hash == crate::minimap::LEGACY_MINIMAP_HASH {
                    crate::minimap::sync_minimap_widgets(
                        screen,
                        map_name,
                        player_mps,
                        flag_mps,
                        Some(shichen),
                    );
                    crate::minimap::sync_minimap_control_chrome(
                        screen,
                        &world.minimap_ctrl,
                        flag_mps.is_some(),
                    );
                } else if screen.hash == crate::world_map::LEGACY_REGIONAL_MAP_HASH {
                    crate::minimap::sync_minimap_widgets(
                        screen, map_name, player_mps, flag_mps, None,
                    );
                    crate::minimap::sync_minimap_control_chrome(
                        screen,
                        &world.minimap_ctrl,
                        flag_mps.is_some(),
                    );
                } else if screen.hash == crate::world_map::LEGACY_WORLD_MAP_HASH {
                    crate::world_map::sync_world_map_search_widgets(
                        screen,
                        &world.world_map_search,
                        &world.search_catalog,
                    );
                } else if screen.hash == role_status_hud::LEGACY_ROLE_STATUS_HASH {
                    let role_blink_on = ((world.sim_elapsed_ms / 250) % 2) == 1;
                    role_status_hud::sync_role_status_hud(screen, &world.session, role_blink_on);
                    role_status_hud::sync_role_status_bar_text_visibility(
                        screen,
                        world.role_status_show_bar_text,
                    );
                } else if screen.hash == quest_log::LEGACY_F11_QUEST_FRAME_HASH {
                    let can_view = world.session.acceptable_quests_view();
                    quest_log::sync_task_can_widgets(
                        screen,
                        &can_view,
                        world.quest_ui.show_acceptable_tab,
                    );
                } else if screen.hash == world_huds::LEGACY_SYSTEM_STATUS_HASH {
                    world_huds::sync_system_status_hud(screen, realm_name);
                } else if screen.hash == world_huds::LEGACY_GATHER_PROGRESS_HASH {
                    if let Some(root) = screen.tree.widget_mut(screen.root) {
                        root.flags
                            .set(WidgetFlags::HIDDEN, gather_progress.is_none());
                    }
                } else if screen.hash == world_huds::LEGACY_ANTI_ENTHRALLMENT_HASH {
                    world_huds::sync_anti_enthrallment_hud(screen, &world.session);
                } else if screen.hash == world_huds::LEGACY_EQUIP_REPAIR_ALERT_HASH {
                    world_huds::sync_equip_repair_alert_hud(screen, &world.session);
                } else if screen.hash == world_huds::LEGACY_CARRY_ALERT_HASH {
                    world_huds::sync_carry_alert_hud(screen, &world.session);
                } else if screen.hash == world_huds::LEGACY_COMPOSE_PROGRESS_HASH {
                    let view = world
                        .compose_progress
                        .as_ref()
                        .map(|(c, m, l)| (*c, *m, l.as_str()));
                    world_huds::sync_compose_progress_hud(screen, view);
                } else if screen.hash == world_huds::LEGACY_NOTICE_FUNC_ZONE_HASH {
                    let map_id = world.session.sim.world.subworld.subworld_id;
                    world_huds::sync_notice_func_zone_hud(screen, map_id);
                } else if screen.hash == world_huds::LEGACY_NEWS_MESSAGE_HASH {
                    world_huds::sync_news_message_hud(
                        screen,
                        world.session.news_marquee_view().as_ref(),
                    );
                } else if screen.hash == world_huds::LEGACY_INTERACTIVE_BAR_HASH {
                    world_huds::sync_interactive_bar_battlefield_button(
                        screen,
                        world.parity.battlefield.is_battlefield_active(),
                        world.interactive_bar_expanded,
                    );
                    let show_counter = world_huds::interactive_bar_show_counter(screen);
                    world_huds::sync_interactive_bar_life_energy(
                        screen,
                        world.session.life_energy(),
                        world.interactive_bar_expanded,
                        show_counter,
                    );
                }
            }
            sync_role_button_sprite(&mut self.shell, world);
            if world.f3_preview.target.is_some() {
                world.f3_preview.advance((dt_ms as f32) / 1000.0);
            }
            if world.f3_pet_preview.target.is_some() {
                world.f3_pet_preview.advance((dt_ms as f32) / 1000.0);
            }
            if world.ib_preview.target.is_some() {
                world.ib_preview.advance((dt_ms as f32) / 1000.0);
            }
            for entry in &mut world.dynamic_views {
                entry.state.advance((dt_ms as f32) / 1000.0);
            }
            let _ = world.chat_view_arc();
            self.drain_and_apply_do_script_actions(now_ms);
            self.sync_legacy_party_hud_visibility();
            self.sync_f3_preview_state();
            self.sync_ib_preview_and_generic_3d_views();
            self.sync_sys_msg_centre(now_ms);
            self.apply_compose_progress_update(compose_progress_update);

            if self.game_transport.is_connected() {
                if let Some(world) = self.world.as_mut() {
                    for packet in world.session.drain_sendable_outbound_packets() {
                        match self.protocol_dispatcher.encode_c2s(&packet) {
                            Ok(bytes) => {
                                let (opcode, len) = (packet.opcode(), bytes.len());
                                if matches!(
                                    packet,
                                    ClientPacket::SyncTime { .. } | ClientPacket::NpcCommandSync(_)
                                ) {
                                    tracing::debug!(opcode, len, "C2S sent");
                                } else {
                                    tracing::info!(opcode, len, "C2S sent");
                                }
                                if !self.game_transport.send_frame(bytes.to_vec()) {
                                    tracing::warn!(
                                        opcode,
                                        "C2S dropped: GameServer channel closed"
                                    );
                                }
                            }
                            Err(err) => {
                                tracing::warn!(opcode = packet.opcode(), ?err, "C2S encode failed")
                            }
                        }
                    }
                    // Keepalive fires 3s after SyncEnd (`z_unpacked.exe` 0x0048a038).
                    // See `docs/evidence/gameserver-s2c-demux-and-handshake.md` §4.
                    if world.session.sync_end_received() {
                        match world.last_ping_sent_ms {
                            None => {
                                world.last_ping_sent_ms = Some(now_ms);
                            }
                            Some(last) if now_ms.saturating_sub(last) >= KEEPALIVE_INTERVAL_MS => {
                                if let Ok(bytes) =
                                    self.protocol_dispatcher
                                        .encode_c2s(&ClientPacket::SyncTime {
                                            client_tick: now_ms,
                                        })
                                {
                                    if self.game_transport.send_frame(bytes.to_vec()) {
                                        world.last_ping_sent_ms = Some(now_ms);
                                    }
                                }
                            }
                            Some(_) => {}
                        }
                    }
                }
            }
        } else if let Some(director) = self.audio.as_mut() {
            director.tick(Duration::from_millis(u64::from(audio_fallback_dt_ms)), None);
        }

        if self.world_entry_loading {
            if self
                .world
                .as_ref()
                .is_some_and(|w| w.session.sync_end_received())
            {
                self.close_loading_overlay();
            } else {
                self.loading.tick(audio_fallback_dt_ms);
                if let Some(screen) = self
                    .shell
                    .screens_mut()
                    .iter_mut()
                    .find(|s| s.hash == LEGACY_LOADING_HASH)
                {
                    self.loading.sync_widgets(screen);
                }
            }
        }
    }

    pub fn draw_list(&self, now_ms: u32, metrics: &dyn TextMetrics) -> DrawList {
        if let Some(world) = self.world.as_ref() {
            let viewport = self.shell.viewport();
            let has_legacy_minimap = has_legacy_minimap_ui(&self.shell);
            let mut list = DrawList::default();
            draw_world_overhead_overlays(&mut list, world, viewport);
            if !has_legacy_minimap {
                list.extend(crate::minimap::draw_minimap(&world.session, viewport));
            }
            let has_legacy_quickbar = self
                .shell
                .screens()
                .iter()
                .any(|s| s.hash == skill_screen::LEGACY_QUICKBAR_HASH);
            if !has_legacy_quickbar {
                list.extend(skill_screen::draw_quickbar_hud(viewport, &world.session));
            }
            if self
                .shell
                .loader()
                .by_hash(crate::world_map::LEGACY_REGIONAL_MAP_HASH)
                .is_none()
            {
                list.extend(world.world_map.draw(&world.session, viewport));
            }
            if !has_legacy_minimap {
                crate::minimap::append_map_button(
                    &mut list,
                    &world.session,
                    viewport,
                    world.world_map.is_open(),
                );
            }
            list.extend(stall::draw_stall_notice_hud(
                viewport,
                world.session.buyer_stall_idle_notice(),
            ));
            let buyer_stall_view = self
                .shell
                .screens()
                .iter()
                .any(|s| stall::is_stall_buy_hash(s.hash))
                .then(|| world.session.buyer_stall_view());
            let quest_view = self
                .shell
                .screens()
                .iter()
                .any(|s| quest_log::is_quest_log_hash(s.hash))
                .then(|| world.session.quest_log_view());
            let quest_can_view = quest_view
                .is_some()
                .then(|| world.session.acceptable_quests_view());
            let chat_view = world.chat_view_arc();
            let local_dw_id = skill_screen::local_player_dw_id(&world.session);
            let has_legacy_party_hud = self
                .shell
                .screens()
                .iter()
                .any(|s| s.hash == party::LEGACY_PARTY_HUD_HASH);
            let has_party_hud_members = world
                .session
                .has_party_hud_members(has_legacy_party_hud.then_some(local_dw_id).flatten());
            let hide_party_hud =
                should_hide_party_hud(&self.shell, &world.parity, has_party_hud_members);
            let party_panel_open = self
                .shell
                .screens()
                .iter()
                .any(|screen| party::is_party_panel_hash(screen.hash));
            let party_hud_members =
                (!party_panel_open && !hide_party_hud).then(|| world.session.party_hud_members());
            let party_view = if party_panel_open {
                Some(world.session.party_view())
            } else {
                if let (false, Some(members)) = (has_legacy_party_hud, party_hud_members.as_ref()) {
                    list.extend(party::draw_party_hud(viewport, members));
                }
                None
            };
            let guild_view = self
                .shell
                .screens()
                .iter()
                .any(|s| {
                    guild::is_guild_panel_hash(s.hash) || guild::is_tong_subscreen_hash(s.hash)
                })
                .then(|| world.session.guild_view());
            let totem_view = guild_view
                .is_some()
                .then(|| world.session.guild_totem_view());
            let trade_view = self
                .shell
                .screens()
                .iter()
                .any(|s| trade::is_trade_panel_hash(s.hash) || trade::is_trade_invite_hash(s.hash))
                .then(|| world.session.trade_view());
            let has_stall_manage = self
                .shell
                .screens()
                .iter()
                .any(|s| stall::is_stall_manage_hash(s.hash));
            let seller_stall_view = has_stall_manage.then(|| world.session.seller_stall_view());
            let storage_view = self
                .shell
                .screens()
                .iter()
                .any(|s| {
                    storage::is_storage_panel_hash(s.hash)
                        || storage::is_storage_silver_modal_hash(s.hash)
                        || storage::is_storage_password_modal_hash(s.hash)
                })
                .then(|| world.session.storage_panel_view());
            let shop_view = self
                .shell
                .screens()
                .iter()
                .any(|s| {
                    shop::is_shop_panel_hash(s.hash)
                        || shop::is_shop_buy_modal_hash(s.hash)
                        || shop::is_shop_sell_modal_hash(s.hash)
                        || shop::is_shop_repair_modal_hash(s.hash)
                })
                .then(|| world.session.merchant_shop_view());
            let equip_shop_view = self
                .shell
                .screens()
                .iter()
                .any(|s| equip_shop_panel::is_equip_shop_hash(s.hash))
                .then(|| world.session.equip_shop_view());
            let sort_modal_open = self
                .shell
                .screens()
                .iter()
                .any(|s| s.hash == F4_SORT_CONFIRM_MODAL_HASH || s.hash == LEGACY_PROMPT_HASH);
            let protect_modal_open = self.shell.screens().iter().any(|s| {
                s.hash == item_protection::F4_PROTECTION_MODAL_HASH
                    || s.hash == LEGACY_F4_LOCK_OP_HASH
            });
            let radar_overlay = {
                let (jpg_hash, jpg_size) = resolve_radar_meta(self.pak_source.as_ref(), world);
                crate::minimap::RadarMapOverlay {
                    jpg_hash,
                    jpg_size,
                    active_wor: world.map_runtime.active_wor(),
                    lt_region: world.map_runtime.minimap_lt_region(),
                    pan_offset_px: world.minimap_ctrl.pan_offset_px,
                }
            };
            let npc_dialog_view = world.session.npc_dialog_view();
            let shell_list = world.controller.draw_list_with_screen_overlay(
                &self.shell,
                &world.session,
                world.tables.as_ref(),
                now_ms,
                metrics,
                |screen, part| {
                    if screen.hash == F4_INVENTORY_HASH {
                        stall::draw_f4_stall_button(screen, part, viewport, has_stall_manage);
                        draw_f4_protection_status(
                            screen,
                            part,
                            viewport,
                            world.session.item_protection_enabled(),
                        );
                        draw_f4_sort_button(
                            screen,
                            part,
                            viewport,
                            world.session.is_bag_sort_active() || sort_modal_open,
                        );
                        draw_f4_protect_button(
                            screen,
                            part,
                            viewport,
                            world.session.item_protection_enabled(),
                            world.session.pending_item_protection().is_some() || protect_modal_open,
                        );
                    } else if screen.hash == F4_SORT_CONFIRM_MODAL_HASH {
                        draw_f4_sort_confirm_modal(screen, part, viewport);
                    } else if screen.hash == item_protection::F4_PROTECTION_MODAL_HASH {
                        item_protection::draw_f4_protection_modal(
                            screen,
                            part,
                            viewport,
                            &world.session,
                            &world.protect_ui,
                        );
                    } else if screen.hash == item_protection::F4_LOCK_OP_EXT_MODAL_HASH {
                        item_protection::draw_item_lock_op_modal(
                            screen,
                            part,
                            viewport,
                            &world.lock_op_ext_ui,
                        );
                    } else if skill_screen::is_f5_skills_hash(screen.hash) {
                        skill_screen::draw_f5_overlay(
                            screen,
                            part,
                            viewport,
                            &world.session,
                            &world.skill_ui,
                            metrics,
                        );
                    } else if screen.hash == skill_screen::LEGACY_SELECT_SKILL_LEVEL_HASH {
                        if let Some(picker) = world.skill_ui.level_picker {
                            skill_screen::draw_f5_level_picker_overlay(
                                screen,
                                part,
                                viewport,
                                &world.session,
                                picker,
                            );
                        }
                    } else if screen.hash == skill_screen::LEGACY_QUICKBAR_HASH {
                        skill_screen::draw_legacy_quickbar_overlay(
                            screen,
                            part,
                            viewport,
                            &world.session,
                            world.skill_ui.quickbar_page,
                        );
                    } else if screen.hash == skill_screen::LEGACY_SKILL_BAR_HASH {
                        skill_screen::draw_legacy_skill_bar_overlay(screen, &world.session, part);
                    } else if screen.hash == world_huds::LEGACY_GATHER_PROGRESS_HASH {
                        if let Some((pct, label)) = world.session.gather_progress() {
                            world_huds::draw_gather_progress_overlay(screen, pct, &label, part);
                        }
                    } else if screen.hash == world_huds::LEGACY_COMPOSE_PROGRESS_HASH {
                        if let Some((cur, max, label)) = world.compose_progress.as_ref() {
                            world_huds::draw_compose_progress_overlay(
                                screen, *cur, *max, label, part,
                            );
                        }
                    } else if screen.hash == world_huds::LEGACY_INTERACTIVE_BAR_HASH {
                        world_huds::draw_interactive_bar_overlay(screen, part);
                    } else if screen.hash == skill_screen::F5_INFO_HASH {
                        if let Some((owner_dw_id, skill_id)) = world.skill_ui.info_target {
                            if skill_screen::local_player_dw_id(&world.session) == Some(owner_dw_id)
                            {
                                skill_screen::draw_f5_info_overlay(
                                    screen,
                                    part,
                                    viewport,
                                    &world.session,
                                    skill_id,
                                );
                            }
                        }
                    } else if screen.hash == skill_screen::LEGACY_BOOK_APPENDIX_HASH {
                        skill_screen::draw_legacy_book_appendix_overlay(
                            screen,
                            part,
                            viewport,
                            &world.book_appendix_ui,
                            &world.session,
                        );
                    } else if screen.hash == crate::minimap::LEGACY_MINIMAP_HASH {
                        let cur_map_id =
                            u16::try_from(world.session.sim.world.subworld.subworld_id)
                                .unwrap_or(0);
                        let traffic = world.search_catalog.traffic_for_map(cur_map_id);
                        let hotspots = world
                            .map_links_by_id
                            .get(&cur_map_id)
                            .map(Vec::as_slice)
                            .unwrap_or(&[]);
                        crate::minimap::draw_legacy_minimap_overlay(
                            screen,
                            part,
                            &world.session,
                            viewport,
                            radar_overlay,
                            traffic,
                            hotspots,
                        );
                    } else if screen.hash == crate::world_map::LEGACY_REGIONAL_MAP_HASH {
                        let cur_map_id =
                            u16::try_from(world.session.sim.world.subworld.subworld_id)
                                .unwrap_or(0);
                        let traffic = world.search_catalog.traffic_for_map(cur_map_id);
                        let hotspots = world
                            .map_links_by_id
                            .get(&cur_map_id)
                            .map(Vec::as_slice)
                            .unwrap_or(&[]);
                        crate::world_map::draw_legacy_regional_map_overlay(
                            screen,
                            part,
                            &world.world_map,
                            &world.session,
                            viewport,
                            radar_overlay,
                            traffic,
                            hotspots,
                        );
                    } else if screen.hash == crate::world_map::LEGACY_WORLD_MAP_HASH {
                        crate::world_map::draw_legacy_world_map_overlay(
                            screen,
                            part,
                            world
                                .map_links_by_id
                                .get(&0)
                                .map(Vec::as_slice)
                                .unwrap_or(&[]),
                            world.search_catalog.traffic_for_map(0),
                        );
                    } else if quest_log::is_quest_log_hash(screen.hash) {
                        if let Some(quest_view) = quest_view.as_ref() {
                            quest_log::draw_quest_log_overlay(
                                screen,
                                part,
                                viewport,
                                quest_view,
                                quest_can_view.as_ref(),
                                &world.quest_ui,
                            );
                        }
                    } else if screen.hash == quest_log::LEGACY_TASK_CANCEL_HASH {
                        quest_log::draw_task_cancel_modal_overlay(screen, part, viewport);
                    } else if chat::is_chat_panel_hash(screen.hash) {
                        chat::draw_chat_overlay(
                            screen,
                            part,
                            viewport,
                            &chat_view,
                            world.session.emote_catalog(),
                            &world.chat_ui,
                            metrics,
                        );
                    } else if screen.hash == chat::LEGACY_FACE_SELECTOR_HASH {
                        chat::draw_face_selector_overlay(
                            screen,
                            part,
                            viewport,
                            world.session.emote_catalog(),
                            &world.chat_ui,
                        );
                    } else if screen.hash == party::LEGACY_PARTY_HUD_HASH {
                        if !hide_party_hud {
                            if let Some(members) = party_hud_members.as_ref() {
                                party::draw_legacy_party_hud_overlay(
                                    screen,
                                    part,
                                    viewport,
                                    members,
                                    local_dw_id,
                                );
                            }
                        }
                    } else if screen.hash == role_status_hud::LEGACY_ROLE_STATUS_HASH {
                        let local_statuses = world
                            .last_render_frame
                            .as_ref()
                            .map(|frame| frame.local_statuses.as_slice())
                            .unwrap_or(&[]);
                        role_status_hud::draw_legacy_role_status_overlay(
                            screen,
                            &world.session,
                            local_statuses,
                            part,
                            viewport,
                            |hash| sprite_exists_in_pak(self.pak_source.as_ref(), hash),
                        );
                    } else if party::is_party_panel_hash(screen.hash) {
                        if let Some(party_view) = party_view.as_ref() {
                            party::draw_party_overlay(
                                screen,
                                part,
                                viewport,
                                party_view,
                                &world.party_ui,
                            );
                        }
                    } else if guild::is_guild_panel_hash(screen.hash) {
                        if let (Some(guild_view), Some(totem_view)) =
                            (guild_view.as_ref(), totem_view.as_ref())
                        {
                            guild::draw_guild_overlay(
                                screen,
                                part,
                                viewport,
                                guild_view,
                                totem_view,
                                &world.guild_ui,
                            );
                        }
                    } else if guild::is_tong_subscreen_hash(screen.hash) {
                        if let (Some(guild_view), Some(totem_view)) =
                            (guild_view.as_ref(), totem_view.as_ref())
                        {
                            guild::draw_tong_subscreen_overlay(
                                screen,
                                part,
                                viewport,
                                guild_view,
                                totem_view,
                                &world.guild_ui,
                            );
                        }
                    } else if trade::is_trade_panel_hash(screen.hash) {
                        if let Some(trade_view) = trade_view.as_ref() {
                            trade::draw_trade_overlay(
                                screen,
                                part,
                                viewport,
                                trade_view,
                                &world.trade_ui,
                                world.session.item_catalog(),
                                |hash| sprite_exists_in_pak(self.pak_source.as_ref(), hash),
                            );
                        }
                    } else if trade::is_trade_invite_hash(screen.hash) {
                        if let Some(trade_view) = trade_view.as_ref() {
                            trade::draw_trade_invite_overlay(
                                screen,
                                part,
                                viewport,
                                trade_view,
                                &world.trade_ui,
                            );
                        }
                    } else if stall::is_stall_manage_hash(screen.hash) {
                        if let Some(seller_view) = seller_stall_view.as_ref() {
                            stall::draw_stall_manage_overlay(
                                screen,
                                part,
                                viewport,
                                seller_view,
                                &world.stall_ui,
                                world.session.item_catalog(),
                                |hash| sprite_exists_in_pak(self.pak_source.as_ref(), hash),
                            );
                        }
                    } else if stall::is_stall_price_modal_hash(screen.hash) {
                        stall::draw_stall_price_modal_overlay(
                            screen,
                            part,
                            viewport,
                            &world.stall_ui,
                        );
                    } else if stall::is_stall_buy_hash(screen.hash) {
                        if let Some(buyer_view) = buyer_stall_view.as_ref() {
                            stall::draw_stall_buy_overlay(
                                screen,
                                part,
                                viewport,
                                buyer_view,
                                &world.stall_ui,
                                world.session.item_catalog(),
                                |hash| sprite_exists_in_pak(self.pak_source.as_ref(), hash),
                            );
                        }
                    } else if stall::is_stall_buy_confirm_hash(screen.hash) {
                        stall::draw_stall_buy_confirm_overlay(
                            screen,
                            part,
                            viewport,
                            &world.stall_ui,
                        );
                    } else if storage::is_storage_panel_hash(screen.hash) {
                        if let Some(storage_view) = storage_view.as_ref() {
                            storage::draw_storage_overlay(
                                screen,
                                part,
                                viewport,
                                storage_view,
                                &world.storage_ui,
                                world.session.item_catalog(),
                                |hash| sprite_exists_in_pak(self.pak_source.as_ref(), hash),
                            );
                        }
                    } else if storage::is_storage_silver_modal_hash(screen.hash) {
                        if let Some(storage_view) = storage_view.as_ref() {
                            storage::draw_silver_modal_overlay(
                                screen,
                                part,
                                viewport,
                                storage_view,
                                &world.storage_ui,
                            );
                        }
                    } else if storage::is_storage_password_modal_hash(screen.hash) {
                        if let Some(storage_view) = storage_view.as_ref() {
                            storage::draw_password_modal_overlay(
                                screen,
                                part,
                                viewport,
                                storage_view,
                                &world.storage_ui,
                            );
                        }
                    } else if screen.hash == storage::STORAGE_SEPARATE_MODAL_HASH {
                        storage::draw_separate_modal_overlay(
                            screen,
                            part,
                            viewport,
                            world.storage_ui.pending_separate.as_ref(),
                        );
                    } else if shop::is_shop_panel_hash(screen.hash) {
                        if let Some(shop_view) = shop_view.as_ref() {
                            shop::draw_shop_overlay(
                                screen,
                                part,
                                viewport,
                                shop_view,
                                &world.shop_ui,
                                world.session.item_catalog(),
                                |hash| sprite_exists_in_pak(self.pak_source.as_ref(), hash),
                            );
                        }
                    } else if shop::is_shop_buy_modal_hash(screen.hash) {
                        if let Some(shop_view) = shop_view.as_ref() {
                            shop::draw_buy_modal_overlay(
                                screen,
                                part,
                                viewport,
                                shop_view,
                                &world.shop_ui,
                            );
                        }
                    } else if shop::is_shop_sell_modal_hash(screen.hash) {
                        shop::draw_sell_modal_overlay(screen, part, viewport, &world.shop_ui);
                    } else if shop::is_shop_repair_modal_hash(screen.hash) {
                        shop::draw_repair_modal_overlay(screen, part, viewport, &world.shop_ui);
                    } else if screen.hash == equip_shop_panel::EQUIP_SHOP_PANEL_HASH {
                        if let Some(view) = equip_shop_view.as_ref() {
                            equip_shop_panel::draw_equip_shop_overlay(
                                screen,
                                part,
                                viewport,
                                view,
                                &world.equip_shop_ui,
                            );
                        }
                    } else if npc_dialog_panel::is_npc_msg_sel_hash(screen.hash) {
                        if let Some(view) = npc_dialog_view.as_ref() {
                            npc_dialog_panel::draw_msg_sel_overlay(
                                screen, part, viewport, view, metrics,
                            );
                        }
                    } else if npc_dialog_panel::is_npc_talk_info_hash(screen.hash) {
                        npc_dialog_panel::draw_talk_info_overlay(screen, part, viewport);
                    } else if npc_dialog_panel::is_get_string_hash(screen.hash) {
                        npc_dialog_panel::draw_get_string_overlay(screen, part, viewport);
                    } else if npc_dialog_panel::is_countdown_dialog_hash(screen.hash) {
                        npc_dialog_panel::draw_countdown_dialog_overlay(screen, part, viewport);
                    } else {
                        self.draw_common_screen_overlay(screen, part, viewport);
                        world.parity.draw_screen_overlay(
                            screen,
                            part,
                            viewport,
                            &world.session,
                            self.last_cursor,
                            metrics,
                        );
                    }
                },
            );
            list.extend(shell_list);
            world.parity.draw_post_shell_overlay(
                &self.shell,
                &world.session,
                self.last_cursor,
                now_ms,
                metrics,
                &mut list,
            );
            if !self.shell.has_modal() && world.skill_ui.selector.active.is_some() {
                skill_screen::draw_skill_tree_popup_overlay(
                    &world.skill_ui.selector,
                    &world.session,
                    viewport,
                    &mut list,
                );
            }
            if !hide_party_hud {
                if let Some(members) = party_hud_members.as_ref() {
                    party::draw_party_hud_tooltip_overlay(
                        &self.shell,
                        &mut list,
                        viewport,
                        members,
                        local_dw_id,
                        self.last_cursor,
                    );
                }
            }
            let role_statuses = world
                .last_render_frame
                .as_ref()
                .map(|f| f.local_statuses.as_slice())
                .unwrap_or(&[]);
            role_status_hud::draw_role_status_tooltip_overlay(
                &self.shell,
                &world.session,
                role_statuses,
                world.role_status_show_bar_text,
                self.last_cursor,
                metrics,
                &mut list,
            );
            if let Some((anchor, lines)) = world.chat_ui.active_item_link_tooltip.as_ref() {
                chat::draw_item_link_tooltip(&mut list, viewport, *anchor, lines, metrics);
            }
            let panel_item_tooltip_drawn = !self.shell.has_modal()
                && world.chat_ui.active_item_link_tooltip.is_none()
                && world.controller.visible_tooltip(now_ms).is_none()
                && draw_panel_item_tooltip_overlay(
                    &self.shell,
                    world,
                    self.last_cursor,
                    now_ms,
                    &mut list,
                    metrics,
                );
            if !self.shell.has_modal() {
                if let Some(hovered_id) = world.world_map_tooltips.visible(now_ms) {
                    if let Some((screen_root, (_, label))) = self
                        .shell
                        .screens()
                        .iter()
                        .rev()
                        .take_while(|s| self.shell.accepts_input(s.id))
                        .find(|s| s.tree.hit_test(self.last_cursor).is_some())
                        .filter(|s| s.hash == crate::world_map::LEGACY_WORLD_MAP_HASH)
                        .and_then(|s| {
                            let hotspots = world
                                .map_links_by_id
                                .get(&0)
                                .map(Vec::as_slice)
                                .unwrap_or(&[]);
                            crate::world_map::hit_legacy_world_map_hover_tooltip(
                                s,
                                hotspots,
                                &world.search_catalog,
                                self.last_cursor,
                            )
                            .filter(|(id, _)| *id == hovered_id)
                            .map(|hit| (s.root, hit))
                        })
                    {
                        let lines = [jx2_ui::TooltipLine::solid(label, [255, 240, 180])];
                        jx2_ui::draw_item_tooltip_lines(
                            &mut list,
                            screen_root,
                            self.last_cursor,
                            viewport,
                            &lines,
                            [130, 140, 160, 255],
                            metrics,
                        );
                    }
                }
            }
            if !self.shell.has_modal()
                && world.chat_ui.active_item_link_tooltip.is_none()
                && world.controller.visible_tooltip(now_ms).is_none()
                && !panel_item_tooltip_drawn
                && world.skill_ui.hovered_skill.is_some()
            {
                if let Some(hovered) = skill_screen::resolve_hovered_skill(
                    &self.shell,
                    &world.session,
                    &world.skill_ui,
                    self.last_cursor,
                ) {
                    let vfs = self.active_world_vfs().map(|v| v.as_ref());
                    skill_screen::draw_skill_tooltip_overlay(
                        &world.session,
                        vfs,
                        hovered,
                        self.last_cursor,
                        viewport,
                        &mut list,
                        metrics,
                    );
                }
            }
            if !self.shell.has_modal()
                && world.chat_ui.active_item_link_tooltip.is_none()
                && world.controller.visible_tooltip(now_ms).is_none()
                && !panel_item_tooltip_drawn
                && world.skill_ui.hovered_skill.is_none()
                && world.skill_ui.hovered_book_appendix.is_some()
            {
                if let Some(hovered) = skill_screen::resolve_hovered_book_appendix(
                    &self.shell,
                    &world.session,
                    &world.skill_ui,
                    self.last_cursor,
                ) {
                    skill_screen::draw_book_appendix_tooltip_overlay(
                        &hovered.description,
                        self.last_cursor,
                        viewport,
                        &mut list,
                        metrics,
                    );
                }
            }
            if !self.shell.has_modal() {
                if let Some(menu) = world.player_menu.as_ref() {
                    player_interact::draw_extended_player_social_menu(&mut list, viewport, menu);
                }
                if let Some(pending) = world.skill_ui.pending_drag {
                    skill_screen::draw_pending_skill_drag_cursor(
                        &mut list,
                        viewport,
                        &world.session,
                        pending,
                        self.last_cursor,
                    );
                }
                if let Some(req) = world.session.interactive_request_view() {
                    let requester = world
                        .session
                        .sim
                        .world
                        .get_by_dw_id(req.requester_id)
                        .and_then(|key| world.session.sim.world.get(key))
                        .map(|entity| entity.name.clone())
                        .filter(|name| !name.is_empty())
                        .unwrap_or_else(|| format!("#{}", req.requester_id));
                    draw_interactive_prompt_overlay(&mut list, viewport, req, &requester);
                }
            }
            list
        } else if let Some(login) = self.login.as_ref() {
            let viewport = self.shell.viewport();
            self.shell
                .draw_list_with_overlays(now_ms, metrics, |screen, part| {
                    if is_role_select_hash(screen.hash) {
                        login.role_select.draw_overlay(screen, part, viewport);
                    } else if is_create_role_hash(screen.hash) {
                        login
                            .role_select
                            .draw_create_overlay(screen, part, viewport);
                    } else {
                        self.draw_common_screen_overlay(screen, part, viewport);
                    }
                })
        } else {
            let viewport = self.shell.viewport();
            self.shell
                .draw_list_with_overlays(now_ms, metrics, |screen, part| {
                    self.draw_common_screen_overlay(screen, part, viewport);
                })
        }
    }

    #[must_use]
    pub fn role_preview_inputs(&self) -> Option<(&RolePreviewState, &VirtualFileSystem, [f32; 4])> {
        if self.world.is_some() {
            return None;
        }
        let login = self.login.as_ref()?;
        let vfs = self.active_world_vfs()?.as_ref();
        let (screen, is_create) = active_preview_screen(&self.shell)?;
        if !is_create && login.role_select.selected_role().is_none() {
            return None;
        }
        login.role_preview.target.as_ref()?;
        let viewport_rect = compute_role_preview_viewport(screen, self.shell.viewport());
        Some((&login.role_preview, vfs, viewport_rect))
    }

    pub fn set_f3_master_prentice_enabled(&mut self, enabled: bool) {
        let Some(world) = self.world.as_mut() else {
            return;
        };
        let screen = self
            .shell
            .screens_mut()
            .iter_mut()
            .find(|s| s.hash == LEGACY_F3_FRAME_HASH);
        world
            .controller
            .set_f3_master_prentice_enabled(screen, enabled);
    }

    pub fn set_f3_marriage_enabled(&mut self, enabled: bool) {
        let Some(world) = self.world.as_mut() else {
            return;
        };
        let screen = self
            .shell
            .screens_mut()
            .iter_mut()
            .find(|s| s.hash == LEGACY_F3_FRAME_HASH);
        world.controller.set_f3_marriage_enabled(screen, enabled);
    }

    #[must_use]
    pub fn f3_paperdoll_inputs(
        &self,
    ) -> Option<(&RolePreviewState, &VirtualFileSystem, (u32, u32))> {
        let world = self.world.as_ref()?;
        if world.controller.active_f3_tab() != 0 {
            return None;
        }
        let vfs = self.active_world_vfs()?.as_ref();
        let screen = self
            .shell
            .screens()
            .iter()
            .rev()
            .find(|s| s.hash == LEGACY_F3_FRAME_HASH && !is_screen_root_hidden(s))?;
        let (_, dst, _) = f3_paperdoll_rect(&screen.tree)?;
        world.f3_preview.target.as_ref()?;
        Some((
            &world.f3_preview,
            vfs,
            (dst.width as u32, dst.height as u32),
        ))
    }

    #[must_use]
    pub fn f3_pet_view_inputs(
        &self,
    ) -> Option<(&RolePreviewState, &VirtualFileSystem, (u32, u32))> {
        let world = self.world.as_ref()?;
        if world.controller.active_f3_tab() != 2 {
            return None;
        }
        let vfs = self.active_world_vfs()?.as_ref();
        let screen = self
            .shell
            .screens()
            .iter()
            .rev()
            .find(|s| s.hash == LEGACY_F3_FRAME_HASH && !is_screen_root_hidden(s))?;
        let (_, dst, _) = f3_pet_view_rect(&screen.tree)?;
        world.f3_pet_preview.target.as_ref()?;
        Some((
            &world.f3_pet_preview,
            vfs,
            (dst.width as u32, dst.height as u32),
        ))
    }

    #[must_use]
    pub fn active_model_and_effect_views(
        &self,
    ) -> Option<(&[DynamicPreviewEntry], &VirtualFileSystem)> {
        let world = self.world.as_ref()?;
        if world.dynamic_views.is_empty() {
            return None;
        }
        Some((&world.dynamic_views, self.active_world_vfs()?.as_ref()))
    }

    #[must_use]
    pub fn ib_preview_inputs(&self) -> Option<(&RolePreviewState, &VirtualFileSystem, (u32, u32))> {
        let world = self.world.as_ref()?;
        let vfs = self.active_world_vfs()?.as_ref();
        let screen = self
            .shell
            .screens()
            .iter()
            .rev()
            .find(|s| s.hash == ib_shop::LEGACY_IB_PREVIEW_HASH && !is_screen_root_hidden(s))?;
        let preview_id = screen.tree.find("PreviewView")?;
        if !screen.tree.is_visible(preview_id) {
            return None;
        }
        let w = screen.tree.widget(preview_id)?;
        if w.absolute.width <= 0 || w.absolute.height <= 0 {
            return None;
        }
        world.ib_preview.target.as_ref()?;
        Some((
            &world.ib_preview,
            vfs,
            (w.absolute.width as u32, w.absolute.height as u32),
        ))
    }

    pub fn draw_login_layers(
        &self,
        now_ms: u32,
        metrics: &dyn TextMetrics,
    ) -> (DrawList, DrawList) {
        let mut bg = DrawList::default();
        let viewport = self.shell.viewport();
        let fg = self
            .shell
            .draw_list_with_overlays(now_ms, metrics, |screen, part| {
                if let Some(login) = self.login.as_ref() {
                    if is_role_select_hash(screen.hash) {
                        login.role_select.draw_overlay(screen, part, viewport);
                    } else if is_create_role_hash(screen.hash) {
                        login
                            .role_select
                            .draw_create_overlay(screen, part, viewport);
                    } else {
                        self.draw_common_screen_overlay(screen, part, viewport);
                    }
                } else {
                    self.draw_common_screen_overlay(screen, part, viewport);
                }
                if screen.hash == LEGACY_LOGIN_BG_HASH {
                    bg.extend(std::mem::take(part));
                } else if screen.hash == LEGACY_ROLE_SELECT_HASH {
                    if let Some(img_bg_id) = screen.tree.find("ImgBg") {
                        let (img_w, img_h) = screen
                            .tree
                            .widget(img_bg_id)
                            .map(|w| {
                                (
                                    w.props.get_i32("ImageWidth").unwrap_or(1280).max(1),
                                    w.props.get_i32("ImageHeight").unwrap_or(800).max(1),
                                )
                            })
                            .unwrap_or((1280, 800));
                        let cover_dst = compute_cover_rect(viewport, img_w, img_h);
                        let vp_scissor = RectI::new(0, 0, viewport.0.max(1), viewport.1.max(1));
                        let show_bg = !is_screen_root_hidden(screen);
                        let mut kept = Vec::with_capacity(part.items.len());
                        for item in std::mem::take(&mut part.items) {
                            match item {
                                DrawItem::Quad(mut q) if q.widget == img_bg_id => {
                                    part.stats.quads = part.stats.quads.saturating_sub(1);
                                    if show_bg {
                                        q.dst = cover_dst;
                                        q.scissor = vp_scissor;
                                        q.stretch = true;
                                        bg.items.push(DrawItem::Quad(q));
                                        bg.stats.quads += 1;
                                    }
                                }
                                other => kept.push(other),
                            }
                        }
                        part.items = kept;
                    }
                }
            });
        (bg, fg)
    }

    pub fn collect_active_sprite_keys(&self, draw_list: &DrawList) -> Vec<SpriteKey> {
        let mut keys = draw_list.sprite_keys();
        for screen in self.shell.screens() {
            keys.extend(collect_sprite_keys(&screen.tree));
        }
        keys.sort_unstable();
        keys.dedup();
        keys
    }

    fn draw_common_screen_overlay(
        &self,
        screen: &OpenScreen,
        part: &mut DrawList,
        viewport: (i32, i32),
    ) {
        if screen.hash == STARTUP_HASH || is_system_menu_hash(screen.hash) {
            if !has_legacy_sprite(screen) {
                prepend_panel_background(
                    screen,
                    part,
                    viewport,
                    [20, 24, 34, 255],
                    [110, 124, 150, 255],
                );
            }
        } else if is_login_hash(screen.hash) {
            if let Some(login) = &self.login {
                login.screen.draw_overlay(screen, part, viewport);
            }
        } else if is_realm_select_hash(screen.hash) {
            if let Some(login) = &self.login {
                login.screen.draw_realm_select_overlay(screen, part);
            }
        } else if screen.hash == LEGACY_CONNECT_INFO_HASH {
            if let Some(login) = &self.login {
                login.connect_info.draw_overlay(screen, part);
            }
        } else if is_options_hash(screen.hash) {
            self.options.draw_overlay(screen, part, viewport);
        }
    }

    pub fn shell(&self) -> &DawnUiShell {
        &self.shell
    }

    /// Returns the focused edit's absolute rect and password flag for OS IME placement.
    /// See docs/evidence/vfs-precedence-config-persistence-ime-and-packaging.md §7.
    #[must_use]
    pub fn ime_state(&self) -> Option<(RectI, bool)> {
        self.shell.ime_state()
    }

    pub fn drain_scripts(&mut self) -> Vec<String> {
        self.shell.drain_scripts()
    }
}

fn draw_f4_protection_status(
    screen: &OpenScreen,
    part: &mut DrawList,
    viewport: (i32, i32),
    enabled: Option<bool>,
) {
    let Some(enabled) = enabled else {
        return;
    };
    let Some(root) = screen.tree.widget(screen.root) else {
        return;
    };
    if root.flags.contains(WidgetFlags::HIDDEN) {
        return;
    }
    let rect = RectI::new(root.absolute.x + 16, root.absolute.y + 324, 118, 16);
    let viewport_rect = RectI::new(0, 0, viewport.0.max(1), viewport.1.max(1));
    let scissor = rect.intersect(&root.clip).intersect(&viewport_rect);
    if scissor.is_empty() {
        return;
    }
    part.items.push(DrawItem::Text(UiTextCmd {
        widget: screen.root,
        text: Arc::from(if enabled {
            "Protection on"
        } else {
            "Protection off"
        }),
        font: 12,
        color: [230, 236, 245],
        border: None,
        rect,
        h_align: 0,
        v_align: 1,
        multiline: false,
        row_space: 0,
        scissor,
    }));
    part.stats.texts += 1;
}

fn f4_sort_clipped_rect(
    root: RectI,
    panel_clip: RectI,
    geom: (i32, i32, i32, i32),
) -> (RectI, RectI) {
    let rect = RectI::new(root.x + geom.0, root.y + geom.1, geom.2, geom.3);
    let scissor = rect.intersect(&panel_clip);
    (rect, scissor)
}

fn push_f4_sort_text(
    part: &mut DrawList,
    widget: jx2_ui::WidgetId,
    label: &str,
    color: [u8; 3],
    rect: RectI,
    scissor: RectI,
    h_align: u8,
) {
    part.items.push(DrawItem::Text(UiTextCmd {
        widget,
        text: Arc::from(label),
        font: 12,
        color,
        border: None,
        rect,
        h_align,
        v_align: 1,
        multiline: false,
        row_space: 0,
        scissor,
    }));
    part.stats.texts += 1;
}

fn draw_f4_control_button(
    screen: &OpenScreen,
    part: &mut DrawList,
    viewport: (i32, i32),
    geom: (i32, i32, i32, i32),
    label: &str,
    active: bool,
) {
    let Some((root, panel_clip)) = panel_clip_rect(screen, viewport) else {
        return;
    };
    let (rect, scissor) = f4_sort_clipped_rect(root, panel_clip, geom);
    if scissor.is_empty() {
        return;
    }
    let (fill, border) = if active {
        ([54, 78, 108, 240], [160, 200, 245, 255])
    } else {
        ([36, 48, 68, 235], [116, 140, 176, 255])
    };
    append_solid_box(part, screen.root, rect, fill, border, scissor);
    push_f4_sort_text(part, screen.root, label, [240, 244, 250], rect, scissor, 1);
}

fn draw_f4_sort_button(
    screen: &OpenScreen,
    part: &mut DrawList,
    viewport: (i32, i32),
    active: bool,
) {
    draw_f4_control_button(screen, part, viewport, F4_SORT_BTN_GEOM, "Sort", active);
}

fn draw_f4_protect_button(
    screen: &OpenScreen,
    part: &mut DrawList,
    viewport: (i32, i32),
    enabled: Option<bool>,
    active: bool,
) {
    draw_f4_control_button(
        screen,
        part,
        viewport,
        item_protection::F4_PROTECT_BTN_GEOM,
        item_protection::f4_protection_button_label(enabled),
        active,
    );
}

fn hit_f4_control_button(shell: &DawnUiShell, cursor: PointI, geom: (i32, i32, i32, i32)) -> bool {
    let Some(screen) = shell
        .screens()
        .iter()
        .rev()
        .find(|s| s.tree.hit_test(cursor).is_some())
    else {
        return false;
    };
    if screen.hash != F4_INVENTORY_HASH || !shell.accepts_input(screen.id) {
        return false;
    }
    let Some((root, panel_clip)) = panel_clip_rect(screen, shell.viewport()) else {
        return false;
    };
    let (_, scissor) = f4_sort_clipped_rect(root, panel_clip, geom);
    !scissor.is_empty() && scissor.contains(cursor)
}

fn hit_f4_sort_button(shell: &DawnUiShell, cursor: PointI) -> bool {
    hit_f4_control_button(shell, cursor, F4_SORT_BTN_GEOM)
}

fn hit_f4_protect_button(shell: &DawnUiShell, cursor: PointI) -> bool {
    hit_f4_control_button(shell, cursor, item_protection::F4_PROTECT_BTN_GEOM)
}

fn draw_f4_sort_confirm_modal(screen: &OpenScreen, part: &mut DrawList, viewport: (i32, i32)) {
    let Some((root, panel_clip)) = prepend_panel_background(
        screen,
        part,
        viewport,
        [20, 24, 36, 255],
        [136, 154, 184, 255],
    ) else {
        return;
    };
    let (prompt_rect, prompt_clip) = f4_sort_clipped_rect(root, panel_clip, (14, 42, 272, 20));
    if !prompt_clip.is_empty() {
        push_f4_sort_text(
            part,
            screen.root,
            "Sort F4 inventory?",
            [236, 240, 248],
            prompt_rect,
            prompt_clip,
            0,
        );
    }
    for (label, geom) in [
        ("Confirm", F4_SORT_CONFIRM_BTN_GEOM),
        ("Cancel", F4_SORT_CANCEL_BTN_GEOM),
    ] {
        let (rect, scissor) = f4_sort_clipped_rect(root, panel_clip, geom);
        if scissor.is_empty() {
            continue;
        }
        append_solid_box(
            part,
            screen.root,
            rect,
            [44, 52, 68, 240],
            [160, 174, 198, 255],
            scissor,
        );
        push_f4_sort_text(part, screen.root, label, [242, 242, 246], rect, scissor, 1);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum F4SortModalOutcome {
    Consumed,
    Confirm,
    Cancel,
}

fn handle_f4_sort_modal_click(shell: &DawnUiShell, cursor: PointI) -> Option<F4SortModalOutcome> {
    let modal = shell
        .screens()
        .iter()
        .rev()
        .find(|s| s.hash == F4_SORT_CONFIRM_MODAL_HASH)?;
    if !shell.accepts_input(modal.id) {
        return None;
    }
    let (root, panel_clip) = panel_clip_rect(modal, shell.viewport())?;
    if !panel_clip.contains(cursor) {
        return None;
    }
    let (_, confirm_clip) = f4_sort_clipped_rect(root, panel_clip, F4_SORT_CONFIRM_BTN_GEOM);
    if !confirm_clip.is_empty() && confirm_clip.contains(cursor) {
        return Some(F4SortModalOutcome::Confirm);
    }
    let (_, cancel_clip) = f4_sort_clipped_rect(root, panel_clip, F4_SORT_CANCEL_BTN_GEOM);
    if !cancel_clip.is_empty() && cancel_clip.contains(cursor) {
        return Some(F4SortModalOutcome::Cancel);
    }
    Some(F4SortModalOutcome::Consumed)
}

impl Drop for ScreenHost {
    fn drop(&mut self) {
        self.disconnect_active_sessions();
    }
}

fn merge_shell_result(dst: &mut ShellResult, src: ShellResult) {
    dst.actions.extend(src.actions);
    dst.redraw |= src.redraw;
    if src.opened.is_some() {
        dst.opened = src.opened;
    }
    if src.closed.is_some() {
        dst.closed = src.closed;
    }
    dst.scripts.extend(src.scripts);
    dst.consumed |= src.consumed;
}

fn glyph_rows(code: u8) -> Option<[u8; 7]> {
    let ch = match code {
        b'a'..=b'z' => code - 32,
        _ => code,
    };
    let rows = match ch {
        b'A' => [14, 17, 17, 31, 17, 17, 17],
        b'B' => [30, 17, 17, 30, 17, 17, 30],
        b'C' => [14, 17, 16, 16, 16, 17, 14],
        b'D' => [30, 17, 17, 17, 17, 17, 30],
        b'E' => [31, 16, 16, 30, 16, 16, 31],
        b'F' => [31, 16, 16, 30, 16, 16, 16],
        b'G' => [14, 17, 16, 23, 17, 17, 15],
        b'H' => [17, 17, 17, 31, 17, 17, 17],
        b'I' => [14, 4, 4, 4, 4, 4, 14],
        b'J' => [7, 2, 2, 2, 2, 18, 12],
        b'K' => [17, 18, 20, 24, 20, 18, 17],
        b'L' => [16, 16, 16, 16, 16, 16, 31],
        b'M' => [17, 27, 21, 21, 17, 17, 17],
        b'N' => [17, 25, 21, 19, 17, 17, 17],
        b'O' => [14, 17, 17, 17, 17, 17, 14],
        b'P' => [30, 17, 17, 30, 16, 16, 16],
        b'Q' => [14, 17, 17, 17, 21, 18, 13],
        b'R' => [30, 17, 17, 30, 20, 18, 17],
        b'S' => [15, 16, 16, 14, 1, 1, 30],
        b'T' => [31, 4, 4, 4, 4, 4, 4],
        b'U' => [17, 17, 17, 17, 17, 17, 14],
        b'V' => [17, 17, 17, 17, 17, 10, 4],
        b'W' => [17, 17, 17, 21, 21, 27, 17],
        b'X' => [17, 17, 10, 4, 10, 17, 17],
        b'Y' => [17, 17, 10, 4, 4, 4, 4],
        b'Z' => [31, 1, 2, 4, 8, 16, 31],
        b'0' => [14, 17, 19, 21, 25, 17, 14],
        b'1' => [4, 12, 4, 4, 4, 4, 14],
        b'2' => [14, 17, 1, 2, 4, 8, 31],
        b'3' => [30, 1, 1, 14, 1, 1, 30],
        b'4' => [2, 6, 10, 18, 31, 2, 2],
        b'5' => [31, 16, 16, 30, 1, 1, 30],
        b'6' => [14, 16, 16, 30, 17, 17, 14],
        b'7' => [31, 1, 2, 4, 8, 8, 8],
        b'8' => [14, 17, 17, 14, 17, 17, 14],
        b'9' => [14, 17, 17, 15, 1, 1, 14],
        b'-' => [0, 0, 0, 31, 0, 0, 0],
        b'+' => [0, 4, 4, 31, 4, 4, 0],
        b'/' => [1, 1, 2, 4, 8, 16, 16],
        b'.' => [0, 0, 0, 0, 0, 12, 12],
        b':' => [0, 12, 12, 0, 12, 12, 0],
        b'%' => [17, 2, 4, 8, 16, 17, 0],
        b'?' => [14, 17, 1, 2, 4, 0, 4],
        b'*' => [0, 21, 14, 31, 14, 21, 0],
        b'<' => [2, 4, 8, 16, 8, 4, 2],
        b'>' => [8, 4, 2, 1, 2, 4, 8],
        _ => return None,
    };
    Some(rows)
}

pub fn load_runtime_fonts(data_dir: Option<&Path>) -> Result<FontSet, TextError> {
    if let Some(dir) = data_dir {
        if let Some(archive) =
            jx2_vfs::resolve_case_insensitive_child(dir, "font.pak").filter(|p| p.is_file())
        {
            let mut vfs = Vfs::new(dir, jx2_vfs::FindFileMode::PakFirst);
            vfs.load_package(&archive)
                .map_err(|err| TextError::AssetSource {
                    message: format!("{}: {err}", archive.display()),
                })?;
            return FontSet::load_from_vfs(&vfs, AsfAlphaMode::Exact);
        }
    }
    startup_fonts()
}

/// Loads runtime fonts through the active VFS first, falling back to `load_runtime_fonts`.
/// See docs/evidence/rich-text-typography-and-cjk-fallback.md §6.
pub fn load_runtime_fonts_from_vfs(
    vfs: Option<&Vfs>,
    data_dir: Option<&Path>,
) -> Result<FontSet, TextError> {
    if let Some(vfs) = vfs {
        if let Ok(fonts) = FontSet::load_from_vfs(vfs, AsfAlphaMode::Exact) {
            return Ok(fonts);
        }
    }
    load_runtime_fonts(data_dir)
}

pub fn startup_fonts() -> Result<FontSet, TextError> {
    const GLYPH_COUNT: usize = 512;
    const CELL_W: u16 = 12;
    const CELL_H: u16 = 12;

    let mut offsets = [0u32; GLYPH_COUNT];
    let mut payload = vec![0u8];

    for code in 37u8..=122 {
        let Some(rows) = glyph_rows(code) else {
            continue;
        };
        offsets[code as usize] = payload.len() as u32;
        for y in 0..CELL_H as usize {
            let row = rows[y * 7 / CELL_H as usize];
            for x in 0..CELL_W as usize {
                let ink = x < 10 && ((row >> (4 - x / 2)) & 1) != 0;
                // 3+5-bit ASF RLE: (7 << 5) | 1 = 0xE1 (1 foreground pixel), 0x01 (1 transparent pixel).
                payload.push(if ink { 0xE1 } else { 0x01 });
            }
        }
    }

    let mut bytes = Vec::with_capacity(16 + GLYPH_COUNT * 4 + payload.len());
    bytes.extend_from_slice(b"ASF\0");
    bytes.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    bytes.extend_from_slice(&(GLYPH_COUNT as u32).to_le_bytes());
    bytes.extend_from_slice(&CELL_W.to_le_bytes());
    bytes.extend_from_slice(&CELL_H.to_le_bytes());
    for offset in offsets {
        bytes.extend_from_slice(&offset.to_le_bytes());
    }
    bytes.extend_from_slice(&payload);

    let font = AsfFont::parse(&bytes, AsfAlphaMode::Binarize)?;
    Ok(FontSet::from_fonts(vec![font]))
}

fn apply_chat_button_action(
    shell: &mut DawnUiShell,
    pak_source: Option<&Rc<RefCell<PakSpriteSource>>>,
    world: &mut WorldItems,
    now_ms: u32,
    action: chat::ChatButtonAction,
    result: &mut ShellResult,
) {
    result.consumed = true;
    result.redraw = true;
    match action {
        chat::ChatButtonAction::InsertText(text) => {
            append_chat_input_link(shell, pak_source, now_ms, &text);
            if !world.chat_ui.face_selector_open {
                close_screen_by_hash(shell, chat::LEGACY_FACE_SELECTOR_HASH);
            }
        }
        chat::ChatButtonAction::InteractiveApply { kind } => {
            let target_id = selected_other_player(world).map(|ent| ent.dw_id);
            if let Some(target_id) = target_id {
                world
                    .session
                    .send_interactive_apply(jx2_protocol::C2sInteractiveApply { kind, target_id });
                if shell.open(chat::LEGACY_PLAYER_INTERACT_HASH) {
                    if let Some(screen) = shell
                        .screens_mut()
                        .iter_mut()
                        .find(|s| s.hash == chat::LEGACY_PLAYER_INTERACT_HASH)
                    {
                        chat::bind_legacy_player_interact_widgets(screen, |hash| {
                            sprite_exists_in_pak(pak_source, hash)
                        });
                    }
                    result.opened = Some(chat::LEGACY_PLAYER_INTERACT_HASH);
                }
            } else {
                world.chat_ui.status_banner = Some("Select a player target first.".to_owned());
            }
        }
        chat::ChatButtonAction::Consumed => {}
        chat::ChatButtonAction::OpenTarget(_)
        | chat::ChatButtonAction::ToggleMotionRun
        | chat::ChatButtonAction::ToggleSit
        | chat::ChatButtonAction::SetFightMode(_)
        | chat::ChatButtonAction::ToggleFaceSelector(_)
        | chat::ChatButtonAction::InteractiveCancel => {}
    }
}

fn close_screen_by_hash(shell: &mut DawnUiShell, hash: u32) -> bool {
    let ids: Vec<_> = shell
        .screens()
        .iter()
        .filter(|s| s.hash == hash)
        .map(|s| s.id)
        .collect();
    let mut closed = false;
    for id in ids {
        closed |= shell.close(id).is_some();
    }
    closed
}

fn sync_skill_ui_panels_inner(
    shell: &mut DawnUiShell,
    pak_source: Option<&Rc<RefCell<PakSpriteSource>>>,
    world: &mut WorldItems,
) {
    let Some(cmd) = world.session.take_pending_skill_ui_sync() else {
        return;
    };
    let f5_hash = if shell
        .loader()
        .by_hash(skill_screen::LEGACY_F5_FRAME_HASH)
        .is_some()
    {
        skill_screen::LEGACY_F5_FRAME_HASH
    } else {
        skill_screen::F5_SKILLS_HASH
    };
    match cmd {
        jx2_app::PendingSkillUiCommand::Close => {
            let _ = close_screen_by_hash(shell, skill_screen::LEGACY_F5_FRAME_HASH);
            let _ = close_screen_by_hash(shell, skill_screen::F5_SKILLS_HASH);
            let _ = close_screen_by_hash(shell, skill_screen::F5_INFO_HASH);
            let _ = close_screen_by_hash(shell, skill_screen::LEGACY_BOOK_APPENDIX_HASH);
            world.skill_ui.learn_mode = false;
            world.skill_ui.scroll_offset = 0;
            world.skill_ui.live_skill_page = 0;
            world.skill_ui.book_scroll_offset = [0, 0];
            world.skill_ui.hovered_book_appendix = None;
            world.skill_ui.info_target = None;
            let _ = clear_pending_skill_drag(shell, &mut world.skill_ui);
            let _ = close_skill_level_picker(shell, &mut world.skill_ui);
        }
        jx2_app::PendingSkillUiCommand::Open { learn_mode } => {
            let was_open = shell.screens().iter().any(|s| s.hash == f5_hash);
            if shell.open(f5_hash) {
                if !was_open {
                    if let Some(screen) = shell.screens_mut().iter_mut().find(|s| s.hash == f5_hash)
                    {
                        bind_legacy_world_screen(screen, pak_source);
                        skill_screen::set_f5_tab(&mut world.skill_ui, screen, 0);
                    }
                    world.skill_ui.scroll_offset = 0;
                    world.skill_ui.live_skill_page = 0;
                    world.skill_ui.book_scroll_offset = [0, 0];
                    world.skill_ui.hovered_book_appendix = None;
                } else if let Some(screen) =
                    shell.screens_mut().iter_mut().find(|s| s.hash == f5_hash)
                {
                    skill_screen::set_f5_tab(&mut world.skill_ui, screen, 0);
                }
                world.skill_ui.learn_mode = learn_mode;
                if learn_mode {
                    let _ = clear_pending_skill_drag(shell, &mut world.skill_ui);
                    let _ = close_skill_level_picker(shell, &mut world.skill_ui);
                }
            }
        }
    }
}

fn sync_trade_panels_inner(
    shell: &mut DawnUiShell,
    pak_source: Option<&Rc<RefCell<PakSpriteSource>>>,
    audio: Option<&WorldAudioDirector>,
    world: &mut WorldItems,
    is_connected: bool,
) {
    if is_connected {
        world.trade_ui.dismissed_screen_hash = None;
    }
    let view = world.session.trade_view();
    let has_invite = shell
        .screens()
        .iter()
        .any(|s| trade::is_trade_invite_hash(s.hash));
    let has_panel = shell
        .screens()
        .iter()
        .any(|s| trade::is_trade_panel_hash(s.hash));
    let preferred_invite_hash = if shell
        .loader()
        .by_hash(trade::LEGACY_TRADE_INVITE_HASH)
        .is_some()
    {
        trade::LEGACY_TRADE_INVITE_HASH
    } else {
        trade::TRADE_INVITE_HASH
    };
    let preferred_panel_hash = if shell
        .loader()
        .by_hash(trade::LEGACY_TRADE_PANEL_HASH)
        .is_some()
    {
        trade::LEGACY_TRADE_PANEL_HASH
    } else {
        trade::TRADE_PANEL_HASH
    };
    match view.stage {
        TradeStage::InvitePrompt { .. } => {
            if has_panel {
                let _ = close_screen_by_hash(shell, trade::LEGACY_TRADE_PANEL_HASH);
                let _ = close_screen_by_hash(shell, trade::TRADE_PANEL_HASH);
            }
            if world
                .trade_ui
                .dismissed_screen_hash
                .is_some_and(trade::is_trade_panel_hash)
            {
                world.trade_ui.dismissed_screen_hash = None;
            }
            if !has_invite
                && !world
                    .trade_ui
                    .dismissed_screen_hash
                    .is_some_and(trade::is_trade_invite_hash)
            {
                let _ = open_preferred_world_screen(
                    shell,
                    pak_source,
                    audio,
                    preferred_invite_hash,
                    trade::TRADE_INVITE_HASH,
                    false,
                );
            }
        }
        TradeStage::Active { .. } => {
            if has_invite {
                let _ = close_screen_by_hash(shell, trade::LEGACY_TRADE_INVITE_HASH);
                let _ = close_screen_by_hash(shell, trade::TRADE_INVITE_HASH);
            }
            if world
                .trade_ui
                .dismissed_screen_hash
                .is_some_and(trade::is_trade_invite_hash)
            {
                world.trade_ui.dismissed_screen_hash = None;
            }
            if !has_panel
                && !world
                    .trade_ui
                    .dismissed_screen_hash
                    .is_some_and(trade::is_trade_panel_hash)
            {
                let _ = open_preferred_world_screen(
                    shell,
                    pak_source,
                    audio,
                    preferred_panel_hash,
                    trade::TRADE_PANEL_HASH,
                    false,
                );
            }
            world.trade_ui.sync_from_view(&view);
        }
        TradeStage::Idle | TradeStage::InviteSent { .. } => {
            if has_invite {
                let _ = close_screen_by_hash(shell, trade::LEGACY_TRADE_INVITE_HASH);
                let _ = close_screen_by_hash(shell, trade::TRADE_INVITE_HASH);
            }
            if has_panel {
                let _ = close_screen_by_hash(shell, trade::LEGACY_TRADE_PANEL_HASH);
                let _ = close_screen_by_hash(shell, trade::TRADE_PANEL_HASH);
            }
            if has_invite || has_panel || world.trade_ui.dismissed_screen_hash.is_some() {
                world.trade_ui = trade::TradeUiState::default();
            }
        }
    }
    let self_name = world
        .session
        .sim
        .world
        .local_player
        .and_then(|key| world.session.sim.world.get(key))
        .map(|entity| entity.name.as_str())
        .unwrap_or("");
    for screen in shell.screens_mut() {
        if screen.hash == trade::LEGACY_TRADE_PANEL_HASH
            || screen.hash == trade::LEGACY_TRADE_INVITE_HASH
        {
            trade::sync_legacy_trade_widgets(screen, &view, &mut world.trade_ui, self_name);
        }
    }
}

fn sync_stall_panels_inner(
    shell: &mut DawnUiShell,
    pak_source: Option<&Rc<RefCell<PakSpriteSource>>>,
    audio: Option<&WorldAudioDirector>,
    world: &mut WorldItems,
) {
    let seller_view = world.session.seller_stall_view();
    if seller_view.stage == SellerStallStage::Stalling
        && shell
            .screens()
            .iter()
            .any(|s| stall::is_stall_price_modal_hash(s.hash))
    {
        let _ = close_screen_by_hash(shell, stall::LEGACY_STALL_PRICE_MODAL_HASH);
        let _ = close_screen_by_hash(shell, stall::STALL_PRICE_MODAL_HASH);
        world.stall_ui.mark_price_target_item_id = None;
        world.stall_ui.mark_price_draft_copper = 0;
        world.stall_ui.price_modal_edits_synced = None;
    }
    stall::sync_manage_banner_edit(shell, &seller_view, &mut world.stall_ui);

    let buyer_view = world.session.buyer_stall_view();
    let has_buy_panel = shell
        .screens()
        .iter()
        .any(|s| stall::is_stall_buy_hash(s.hash));
    let has_buy_confirm = shell
        .screens()
        .iter()
        .any(|s| stall::is_stall_buy_confirm_hash(s.hash));

    match buyer_view.stage {
        BuyerStallStage::Browsing { .. } | BuyerStallStage::Buying { .. } => {
            if !has_buy_panel {
                let _ = open_preferred_world_screen(
                    shell,
                    pak_source,
                    audio,
                    stall::LEGACY_STALL_BUY_PANEL_HASH,
                    stall::STALL_BUY_PANEL_HASH,
                    false,
                );
            }
        }
        BuyerStallStage::Idle => {
            if has_buy_confirm {
                let _ = close_screen_by_hash(shell, stall::LEGACY_STALL_BUY_CONFIRM_HASH);
                let _ = close_screen_by_hash(shell, stall::STALL_BUY_CONFIRM_MODAL_HASH);
                world.stall_ui.buy_confirm_item_id = None;
                world.stall_ui.buy_confirm_price_copper = 0;
            }
            if has_buy_panel {
                let _ = close_screen_by_hash(shell, stall::LEGACY_STALL_BUY_PANEL_HASH);
                let _ = close_screen_by_hash(shell, stall::STALL_BUY_PANEL_HASH);
            }
        }
        BuyerStallStage::Fetching { .. } => {}
    }
    stall::sync_legacy_stall_widgets(shell, &seller_view, &buyer_view, &mut world.stall_ui);
}

fn offer_specific_bag_cell_to_trade(
    session: &mut GameSession,
    bag_x: u8,
    bag_y: u8,
) -> Result<(), TradeError> {
    let view = session.trade_view();
    let inv = session.inventory().ok_or(TradeError::ItemsNotConfigured)?;
    let bag = inv
        .room_view(ROOM_BAG)
        .ok_or(TradeError::ItemsNotConfigured)?;
    let idx = usize::from(bag_y) * usize::from(bag.width) + usize::from(bag_x);
    let placed = bag
        .cells
        .get(idx)
        .and_then(|c| c.as_ref())
        .ok_or(TradeError::ItemNotFound)?;
    if view.self_items.iter().any(|e| e.item.id == placed.item.id) {
        return Err(TradeError::ItemAlreadyOffered);
    }
    let trade_room = inv
        .room_view(ROOM_TRADE_SELF)
        .ok_or(TradeError::ItemsNotConfigured)?;
    let mut free_cell = None;
    'outer: for y in 0..TRADE_GRID_HEIGHT {
        for x in 0..TRADE_GRID_WIDTH {
            let room_free = trade_room
                .cells
                .get(usize::from(y) * usize::from(trade_room.width) + usize::from(x))
                .copied()
                .flatten()
                .is_none();
            let offer_free = !view.self_items.iter().any(|e| e.x == x && e.y == y);
            if room_free && offer_free {
                free_cell = Some((x, y));
                break 'outer;
            }
        }
    }
    let (dst_x, dst_y) = free_cell.ok_or(TradeError::SlotOccupied)?;
    session.trade_put_item(bag_x, bag_y, dst_x, dst_y)?;
    Ok(())
}

fn offer_bag_item_to_trade(session: &mut GameSession) -> Result<(), TradeError> {
    let view = session.trade_view();
    let inv = session.inventory().ok_or(TradeError::ItemsNotConfigured)?;
    let bag = inv
        .room_view(ROOM_BAG)
        .ok_or(TradeError::ItemsNotConfigured)?;
    let (bag_x, bag_y) = bag
        .cells
        .iter()
        .enumerate()
        .find_map(|(idx, cell)| {
            let placed = cell.as_ref()?;
            if view.self_items.iter().any(|e| e.item.id == placed.item.id) {
                return None;
            }
            let x = (idx % usize::from(bag.width)) as u8;
            let y = (idx / usize::from(bag.width)) as u8;
            Some((x, y))
        })
        .ok_or(TradeError::ItemNotFound)?;

    let trade_room = inv
        .room_view(ROOM_TRADE_SELF)
        .ok_or(TradeError::ItemsNotConfigured)?;
    let mut free_cell = None;
    'outer: for y in 0..TRADE_GRID_HEIGHT {
        for x in 0..TRADE_GRID_WIDTH {
            let room_free = trade_room
                .cells
                .get(usize::from(y) * usize::from(trade_room.width) + usize::from(x))
                .copied()
                .flatten()
                .is_none();
            let offer_free = !view.self_items.iter().any(|e| e.x == x && e.y == y);
            if room_free && offer_free {
                free_cell = Some((x, y));
                break 'outer;
            }
        }
    }
    let (dst_x, dst_y) = free_cell.ok_or(TradeError::SlotOccupied)?;
    session.trade_put_item(bag_x, bag_y, dst_x, dst_y)?;
    Ok(())
}

fn close_all_storage_silver_modals(shell: &mut DawnUiShell) {
    let _ = close_screen_by_hash(shell, storage::LEGACY_STORAGE_DEPOSIT_HASH);
    let _ = close_screen_by_hash(shell, storage::LEGACY_STORAGE_WITHDRAW_HASH);
    let _ = close_screen_by_hash(shell, storage::STORAGE_SILVER_MODAL_HASH);
}

fn close_all_storage_password_modals(shell: &mut DawnUiShell) {
    let _ = close_screen_by_hash(shell, storage::LEGACY_STORAGE_PW_ASK_HASH);
    let _ = close_screen_by_hash(shell, storage::LEGACY_STORAGE_PW_SET_HASH);
    let _ = close_screen_by_hash(shell, storage::LEGACY_STORAGE_PW_CHANGE_HASH);
    let _ = close_screen_by_hash(shell, storage::STORAGE_PASSWORD_MODAL_HASH);
}

fn open_selected_split(
    shell: &mut DawnUiShell,
    world: &mut WorldItems,
    room: u8,
    result: &mut ShellResult,
) {
    let selected = if room == ROOM_STORAGE {
        world.storage_ui.selected_storage_item
    } else {
        world.storage_ui.selected_bag_item
    };
    let Some(item_id) = selected else { return };
    let Some(p) = world
        .session
        .inventory()
        .and_then(|i| i.item(item_id))
        .filter(|p| p.location.room == room && p.item.key.genre != 0)
    else {
        return;
    };
    let Some(qty) = p.item.quantity() else { return };
    let name = world
        .session
        .item_catalog()
        .and_then(|c| c.get(p.item.key))
        .map(|t| t.name().to_owned())
        .unwrap_or_else(|| format!("Item #{item_id}"));
    if storage::open_separate_modal(
        shell,
        &mut world.storage_ui.pending_separate,
        item_id,
        name,
        qty.get(),
    ) {
        result.opened = Some(storage::STORAGE_SEPARATE_MODAL_HASH);
    }
}

fn close_all_storage_modals(shell: &mut DawnUiShell) {
    close_all_storage_silver_modals(shell);
    close_all_storage_password_modals(shell);
    let _ = close_screen_by_hash(shell, storage::STORAGE_SEPARATE_MODAL_HASH);
}

fn should_play_quickbar_sfx(outcome: CombatInputOutcome) -> bool {
    matches!(outcome, CombatInputOutcome::QuickBarTriggered(_))
}

fn execute_storage_drag_move(
    connected: bool,
    world: &mut WorldItems,
    drag: storage::PendingStorageDrag,
    target: InventoryLocation,
) -> bool {
    let res = if !connected {
        Err(StorageError::Disconnected)
    } else {
        let req = world
            .session
            .evaluate_equip_requirements(drag.item_id, EquipmentSlot::new(target.y));
        world.session.storage_move_item(drag.item_id, target, req)
    };
    match res {
        Ok(()) => {
            if world.storage_ui.selected_bag_item == Some(drag.item_id) {
                world.storage_ui.selected_bag_item = None;
            }
            if world.storage_ui.selected_storage_item == Some(drag.item_id) {
                world.storage_ui.selected_storage_item = None;
            }
            world.storage_ui.status_banner = None;
            true
        }
        Err(err) => {
            world.storage_ui.status_banner = Some(storage::format_storage_error(err));
            false
        }
    }
}

fn sync_storage_panels_inner(
    shell: &mut DawnUiShell,
    pak_source: Option<&Rc<RefCell<PakSpriteSource>>>,
    audio: Option<&WorldAudioDirector>,
    world: &mut WorldItems,
) {
    let view = world.session.storage_panel_view();
    if view.is_open && !world.storage_ui.prev_is_open {
        if let Some(audio) = audio {
            audio.play_game_sfx(11);
        }
        if !shell.screens().iter().any(|s| is_f4_primary_hash(s.hash)) {
            let f4_hash = if shell.loader().by_hash(LEGACY_F4_INVENTORY_HASH).is_some() {
                LEGACY_F4_INVENTORY_HASH
            } else {
                F4_INVENTORY_HASH
            };
            if shell.open(f4_hash) {
                if let Some(screen) = shell.screens_mut().iter_mut().find(|s| s.hash == f4_hash) {
                    bind_legacy_f4_widgets(screen);
                }
            }
        }
        if !shell
            .screens()
            .iter()
            .any(|s| storage::is_storage_panel_hash(s.hash))
        {
            let _ = open_preferred_world_screen(
                shell,
                pak_source,
                None,
                storage::LEGACY_STORAGE_PANEL_HASH,
                storage::STORAGE_PANEL_HASH,
                false,
            );
        }
    } else if !view.is_open && world.storage_ui.prev_is_open {
        if let Some(audio) = audio {
            audio.play_game_sfx(12);
        }
        close_all_storage_modals(shell);
        let _ = close_screen_by_hash(shell, storage::LEGACY_STORAGE_PANEL_HASH);
        let _ = close_screen_by_hash(shell, storage::STORAGE_PANEL_HASH);
        world.storage_ui.reset_closed();
    }
    world.storage_ui.prev_is_open = view.is_open;
    storage::sync_legacy_storage_widgets(shell, &view);
}

fn close_shop_with_f4(shell: &mut DawnUiShell, world: &mut WorldItems) {
    let _ = close_screen_by_hash(shell, shop::LEGACY_SHOP_BUY_MODAL_HASH);
    let _ = close_screen_by_hash(shell, shop::SHOP_BUY_MODAL_HASH);
    let _ = close_screen_by_hash(shell, shop::LEGACY_SHOP_SELL_MODAL_HASH);
    let _ = close_screen_by_hash(shell, shop::SHOP_SELL_MODAL_HASH);
    let _ = close_screen_by_hash(shell, shop::LEGACY_SHOP_REPAIR_MODAL_HASH);
    let _ = close_screen_by_hash(shell, shop::SHOP_REPAIR_MODAL_HASH);
    let _ = close_screen_by_hash(shell, shop::LEGACY_SHOP_PANEL_HASH);
    let _ = close_screen_by_hash(shell, shop::SHOP_PANEL_HASH);
    if !world.session.storage_panel_view().is_open {
        let _ = close_screen_by_hash(shell, LEGACY_F4_EXT_BAG_HASH);
        let _ = close_screen_by_hash(shell, F4_SORT_CONFIRM_MODAL_HASH);
        let _ = close_screen_by_hash(shell, LEGACY_PROMPT_HASH);
        let _ = item_protection::close_f4_protection_ui(shell, &mut world.protect_ui);
        item_protection::close_item_lock_op_modal(shell, &mut world.lock_op_ext_ui);
        let _ = close_screen_by_hash(shell, LEGACY_F4_INVENTORY_HASH);
        let _ = close_screen_by_hash(shell, F4_INVENTORY_HASH);
    }
    world.session.close_shop_local();
    world.shop_ui.reset_closed();
}

fn sync_shop_panels_inner(
    shell: &mut DawnUiShell,
    pak_source: Option<&Rc<RefCell<PakSpriteSource>>>,
    audio: Option<&WorldAudioDirector>,
    world: &mut WorldItems,
) {
    let any_shop_screen_open = shell.screens().iter().any(|s| {
        shop::is_shop_panel_hash(s.hash)
            || shop::is_shop_buy_modal_hash(s.hash)
            || shop::is_shop_sell_modal_hash(s.hash)
            || shop::is_shop_repair_modal_hash(s.hash)
    });
    if !world.session.is_merchant_shop_open()
        && !world.shop_ui.prev_is_open
        && !any_shop_screen_open
    {
        return;
    }
    let view = world.session.merchant_shop_view();
    let shop_key = view.is_open.then_some((view.shop_id, view.price_rate));
    if view.is_open && !world.shop_ui.prev_is_open {
        if !shell.screens().iter().any(|s| is_f4_primary_hash(s.hash)) {
            let f4_hash = if shell.loader().by_hash(LEGACY_F4_INVENTORY_HASH).is_some() {
                LEGACY_F4_INVENTORY_HASH
            } else {
                F4_INVENTORY_HASH
            };
            if shell.open(f4_hash) {
                if let Some(screen) = shell.screens_mut().iter_mut().find(|s| s.hash == f4_hash) {
                    bind_legacy_f4_widgets(screen);
                }
            }
        }
        if !shell
            .screens()
            .iter()
            .any(|s| shop::is_shop_panel_hash(s.hash))
        {
            let _ = open_preferred_world_screen(
                shell,
                pak_source,
                audio,
                shop::LEGACY_SHOP_PANEL_HASH,
                shop::SHOP_PANEL_HASH,
                false,
            );
        }
    } else if view.is_open && world.shop_ui.prev_shop_key != shop_key {
        let _ = close_screen_by_hash(shell, shop::LEGACY_SHOP_BUY_MODAL_HASH);
        let _ = close_screen_by_hash(shell, shop::SHOP_BUY_MODAL_HASH);
        let _ = close_screen_by_hash(shell, shop::LEGACY_SHOP_SELL_MODAL_HASH);
        let _ = close_screen_by_hash(shell, shop::SHOP_SELL_MODAL_HASH);
        let _ = close_screen_by_hash(shell, shop::LEGACY_SHOP_REPAIR_MODAL_HASH);
        let _ = close_screen_by_hash(shell, shop::SHOP_REPAIR_MODAL_HASH);
        world.shop_ui.clear_modals();
        world.shop_ui.status_banner = None;
    } else if !view.is_open && world.shop_ui.prev_is_open {
        close_shop_with_f4(shell, world);
    }
    world.shop_ui.prev_is_open = view.is_open;
    world.shop_ui.prev_shop_key = shop_key;
    shop::sync_legacy_shop_widgets(shell, &view, &mut world.shop_ui);
}

fn sync_equip_shop_panel_inner(
    shell: &mut DawnUiShell,
    pak_source: Option<&Rc<RefCell<PakSpriteSource>>>,
    audio: Option<&WorldAudioDirector>,
    world: &mut WorldItems,
) {
    let any_equip_shop_screen_open = shell
        .screens()
        .iter()
        .any(|s| equip_shop_panel::is_equip_shop_hash(s.hash));
    if !world.session.is_equip_shop_open()
        && !world.equip_shop_ui.prev_is_open
        && !any_equip_shop_screen_open
    {
        return;
    }
    let view = world.session.equip_shop_view();
    let shop_key = view.is_open.then_some(view.shop_id);
    if view.is_open && !world.equip_shop_ui.prev_is_open {
        world.equip_shop_ui.reset_selection();
        if !shell
            .screens()
            .iter()
            .any(|s| equip_shop_panel::is_equip_shop_hash(s.hash))
        {
            let _ = open_preferred_world_screen(
                shell,
                pak_source,
                audio,
                equip_shop_panel::LEGACY_EQUIP_SHOP_HASH,
                equip_shop_panel::EQUIP_SHOP_PANEL_HASH,
                false,
            );
        }
    } else if view.is_open && world.equip_shop_ui.prev_shop_id != shop_key {
        world.equip_shop_ui.reset_selection();
    } else if !view.is_open && world.equip_shop_ui.prev_is_open {
        let _ = close_screen_by_hash(shell, equip_shop_panel::LEGACY_EQUIP_SHOP_HASH);
        let _ = close_screen_by_hash(shell, equip_shop_panel::EQUIP_SHOP_PANEL_HASH);
        world.equip_shop_ui.reset_selection();
    }
    world.equip_shop_ui.prev_is_open = view.is_open;
    world.equip_shop_ui.prev_shop_id = shop_key;
    equip_shop_panel::sync_equip_shop_widgets(shell, &view, &mut world.equip_shop_ui);
}

fn handle_offline_trade_open_ui_event(
    event: S2cOpenUiSync,
    ui: &mut offline_trade_panel::OfflineTradeUiState,
    shell: &mut DawnUiShell,
    session: &mut GameSession,
    pak_source: Option<&Rc<RefCell<PakSpriteSource>>>,
    audio: Option<&WorldAudioDirector>,
) {
    if event.ui_id != S2cOpenUiSync::UI_ID_OFFLINE_TRADE {
        return;
    }
    if event.param == 1 {
        session.open_offline_trade_local();
        ui.reset();
        let _ = open_preferred_world_screen(
            shell,
            pak_source,
            audio,
            offline_trade_panel::LEGACY_OFFLINE_TRADE_HASH,
            offline_trade_panel::OFFLINE_TRADE_PANEL_HASH,
            false,
        );
        let view = session.offline_trade_view();
        offline_trade_panel::sync_offline_trade_widgets(shell, &view, ui);
    } else {
        session.offline_trade_reset_local();
        let _ = close_screen_by_hash(shell, offline_trade_panel::LEGACY_OFFLINE_TRADE_HASH);
        let _ = close_screen_by_hash(shell, offline_trade_panel::OFFLINE_TRADE_PANEL_HASH);
        ui.reset();
    }
}

fn sync_offline_trade_panel_inner(shell: &mut DawnUiShell, world: &mut WorldItems) {
    let any_offline_trade_screen_open = shell
        .screens()
        .iter()
        .any(|s| offline_trade_panel::is_offline_trade_hash(s.hash));
    if !any_offline_trade_screen_open {
        return;
    }
    let view = world.session.offline_trade_view();
    offline_trade_panel::sync_offline_trade_widgets(shell, &view, &mut world.offline_trade_ui);
}

fn submit_get_string_input(shell: &mut DawnUiShell, world: &mut WorldItems) -> bool {
    let Some((screen_idx, edit_id)) = npc_dialog_panel::get_string_edit_id(shell) else {
        return false;
    };
    let raw_text = shell.screens()[screen_idx].edit_value(edit_id).to_owned();
    let ok = match world.session.common_input_view() {
        Some(CommonInputView::StringPrompt { .. }) => {
            world.session.submit_common_input_string(&raw_text).is_ok()
        }
        Some(CommonInputView::NumberPrompt { .. }) => raw_text
            .trim()
            .parse::<i32>()
            .ok()
            .is_some_and(|val| world.session.submit_common_input_number(val).is_ok()),
        None => false,
    };
    if ok {
        world.last_common_input_prompt = None;
        let _ = close_screen_by_hash(shell, npc_dialog_panel::LEGACY_GET_STRING_HASH);
        let _ = close_screen_by_hash(shell, npc_dialog_panel::GET_STRING_HASH);
    }
    ok
}

fn sync_shortcut_runtime_context(world: &mut WorldItems) {
    let map_id = world.session.sim.world.subworld.subworld_id as i32;
    if let Some(pos) = local_player_mps(&world.session) {
        world.shortcuts.set_player_pos(pos.x, pos.y, map_id);
    }
    world.shortcuts.set_player_map_id(map_id);
    let chat_view = world.session.chat_view();
    if let Some(w) = chat_view.recent_whispers.first() {
        world.shortcuts.set_recent_player_name(w.clone());
    }
    if let Some(ch) = world.chat_ui.resolved_channel(&chat_view) {
        world.shortcuts.set_current_channel_name(ch.name.clone());
    }
}

fn local_player_mps(session: &GameSession) -> Option<WorldMpsCoord> {
    let key = session.sim.world.local_player?;
    let entity = session.sim.world.get(key)?;
    entity.region_slot?;
    Some(entity.mps_pos())
}

fn local_player_role_button_body_type(session: &GameSession) -> Option<u8> {
    let key = session.sim.world.local_player?;
    let entity = session.sim.world.get(key)?;
    // GameSession::local_player_identity omits the player's figure.
    Some(
        match jx2_world::select_player_body(entity.figure, entity.sex).body_type {
            jx2_render::CharacterBodyType::StandardMale => 0,
            jx2_render::CharacterBodyType::MuscularMale => 1,
            jx2_render::CharacterBodyType::SexyFemale => 2,
            jx2_render::CharacterBodyType::PetiteFemale => 3,
        },
    )
}

fn sync_role_button_sprite(shell: &mut DawnUiShell, world: &mut WorldItems) {
    let Some(body_type) = local_player_role_button_body_type(&world.session) else {
        return;
    };
    if world.last_role_button_body_type == Some(body_type) {
        return;
    }
    let sprite_path = world.role_resource.role_button_sprite_path(body_type);
    if let Some(screen) = shell
        .screens_mut()
        .iter_mut()
        .find(|s| s.hash == chat::LEGACY_CHAT_PANEL_HASH)
    {
        if chat::apply_role_button_sprite(screen, sprite_path) {
            world.last_role_button_body_type = Some(body_type);
        }
    }
}

fn local_player_visual_mps(session: &GameSession) -> Option<(f32, f32)> {
    let key = session.sim.world.local_player?;
    let entity = session.sim.world.get(key)?;
    entity.region_slot?;
    session.visual_entity_mps(entity.dw_id).or_else(|| {
        let pos = entity.mps_pos();
        Some((pos.x as f32, pos.y as f32))
    })
}

fn sync_world_camera_to_local_player(world: &mut WorldItems) {
    if let Some(visual_mps) = local_player_visual_mps(&world.session) {
        let local_z = world
            .session
            .sim
            .world
            .local_player
            .and_then(|key| world.session.sim.world.get(key))
            .map_or(0, |local| local.map_z);
        world
            .map_runtime
            .sync_camera(&mut world.camera, visual_mps, local_z);
        return;
    }

    let fallback = world.map_runtime.region_grid().map(|grid| {
        if let Some(r) = world.session.sim.world.subworld.center_region {
            ((r.rx * 512 + 256) as f32, (r.ry * 1024 + 512) as f32)
        } else {
            let wor = grid.wor();
            (
                (((wor.rect_left + wor.rect_right) / 2) * 512 + 256) as f32,
                (((wor.rect_top + wor.rect_bottom) / 2) * 1024 + 512) as f32,
            )
        }
    });
    if let Some(fallback) = fallback {
        world
            .map_runtime
            .sync_camera(&mut world.camera, fallback, 0);
    }
}

fn draw_world_overhead_overlays(list: &mut DrawList, world: &WorldItems, viewport: (i32, i32)) {
    if let Some(frame) = world.last_render_frame.as_ref() {
        world_overlays::emit_world_overhead_overlays(
            list,
            viewport,
            &world.camera,
            &world.session,
            Some(frame),
            world.hovered_world_target,
        );
        return;
    }

    let mut camera = world.camera.clone();
    if let Some(pos) = local_player_mps(&world.session) {
        let local_z = world
            .session
            .sim
            .world
            .local_player
            .and_then(|key| world.session.sim.world.get(key))
            .map_or(0, |local| local.map_z);
        camera.look_at(pos.x, pos.y, None);
        camera.focus_z = local_z;
    }
    world_overlays::emit_world_overhead_overlays(
        list,
        viewport,
        &camera,
        &world.session,
        None,
        world.hovered_world_target,
    );
}

fn is_world_entity_hostile(session: &GameSession, dw_id: u32) -> bool {
    let local_key = session.sim.world.local_player;
    let Some(target_key) = session.sim.world.get_by_dw_id(dw_id) else {
        return false;
    };
    let relation_ctx = RelationContext {
        viewer_peace: Some(false),
        target_peace: Some(false),
        team_shortcut: None,
    };
    matches!(
        session
            .sim
            .world
            .evaluate_relation(local_key, Some(target_key), &relation_ctx),
        RelationOutcome::Raw(RelationRaw(0x8))
    )
}

fn is_world_entity_dialog_npc(session: &GameSession, dw_id: u32) -> bool {
    let Some(target_key) = session.sim.world.get_by_dw_id(dw_id) else {
        return false;
    };
    let Some(entity) = session.sim.world.get(target_key) else {
        return false;
    };
    !matches!(
        entity.kind,
        NpcKind::Player | NpcKind::Monster | NpcKind::MonsterLow
    )
}

fn sync_npc_dialog_panels_inner(
    shell: &mut DawnUiShell,
    pak_source: Option<&Rc<RefCell<PakSpriteSource>>>,
    audio: Option<&WorldAudioDirector>,
    world: &mut WorldItems,
    now_ms: u32,
) {
    let dialog_view = world.session.npc_dialog_view();
    let input_view = world.session.common_input_view().cloned();

    if matches!(dialog_view, Some(ActiveNpcDialogView::Say { .. })) {
        let _ = close_screen_by_hash(shell, npc_dialog_panel::LEGACY_NPC_TALK_INFO_HASH);
        let _ = close_screen_by_hash(shell, npc_dialog_panel::LEGACY_NPC_TALK_INFO2_HASH);
        let _ = close_screen_by_hash(shell, npc_dialog_panel::NPC_TALK_INFO_HASH);
        if !shell
            .screens()
            .iter()
            .any(|s| npc_dialog_panel::is_npc_msg_sel_hash(s.hash))
        {
            let _ = open_preferred_world_screen(
                shell,
                pak_source,
                audio,
                npc_dialog_panel::LEGACY_NPC_MSG_SEL_HASH,
                npc_dialog_panel::NPC_MSG_SEL_HASH,
                false,
            );
        } else {
            npc_dialog_panel::ensure_msg_sel_topmost(shell);
        }
    } else if matches!(dialog_view, Some(ActiveNpcDialogView::Talk { .. })) {
        let _ = close_screen_by_hash(shell, npc_dialog_panel::LEGACY_NPC_MSG_SEL_HASH);
        let _ = close_screen_by_hash(shell, npc_dialog_panel::NPC_MSG_SEL_HASH);
        if !shell
            .screens()
            .iter()
            .any(|s| npc_dialog_panel::is_npc_talk_info_hash(s.hash))
        {
            let preferred_talk_hash = if shell
                .loader()
                .by_hash(npc_dialog_panel::LEGACY_NPC_TALK_INFO2_HASH)
                .is_some()
            {
                npc_dialog_panel::LEGACY_NPC_TALK_INFO2_HASH
            } else {
                npc_dialog_panel::LEGACY_NPC_TALK_INFO_HASH
            };
            let _ = open_preferred_world_screen(
                shell,
                pak_source,
                audio,
                preferred_talk_hash,
                npc_dialog_panel::NPC_TALK_INFO_HASH,
                false,
            );
        }
    } else {
        let _ = close_screen_by_hash(shell, npc_dialog_panel::LEGACY_NPC_MSG_SEL_HASH);
        let _ = close_screen_by_hash(shell, npc_dialog_panel::NPC_MSG_SEL_HASH);
        let _ = close_screen_by_hash(shell, npc_dialog_panel::LEGACY_NPC_TALK_INFO_HASH);
        let _ = close_screen_by_hash(shell, npc_dialog_panel::LEGACY_NPC_TALK_INFO2_HASH);
        let _ = close_screen_by_hash(shell, npc_dialog_panel::NPC_TALK_INFO_HASH);
    }

    if let Some(view) = input_view.as_ref() {
        let was_open = shell
            .screens()
            .iter()
            .any(|s| npc_dialog_panel::is_get_string_hash(s.hash));
        let opened = if !was_open {
            open_preferred_world_screen(
                shell,
                pak_source,
                audio,
                npc_dialog_panel::LEGACY_GET_STRING_HASH,
                npc_dialog_panel::GET_STRING_HASH,
                true,
            )
            .is_some()
        } else {
            false
        };
        let prompt_changed = opened || world.last_common_input_prompt.as_ref() != Some(view);
        if prompt_changed {
            if let Some((idx, id)) = npc_dialog_panel::get_string_edit_id(shell) {
                let max_len = npc_dialog_panel::get_string_max_len(view);
                let screen = &mut shell.screens_mut()[idx];
                if let Some(w) = screen.tree.widget_mut(id) {
                    w.props
                        .insert("MaxLen", RawValue::text(max_len.to_string()));
                }
                screen.clear_edit(id);
                let _ = screen.focus_edit(id, now_ms);
            }
        }
        world.last_common_input_prompt = Some(view.clone());
    } else {
        let _ = close_screen_by_hash(shell, npc_dialog_panel::LEGACY_GET_STRING_HASH);
        let _ = close_screen_by_hash(shell, npc_dialog_panel::GET_STRING_HASH);
        world.last_common_input_prompt = None;
    }

    let countdown_view = world.session.countdown_dialog_view().cloned();
    if countdown_view.is_some() {
        if !shell
            .screens()
            .iter()
            .any(|s| npc_dialog_panel::is_countdown_dialog_hash(s.hash))
        {
            let _ = open_preferred_world_screen(
                shell,
                pak_source,
                audio,
                npc_dialog_panel::LEGACY_COUNTDOWN_DIALOG_HASH,
                npc_dialog_panel::COUNTDOWN_DIALOG_HASH,
                false,
            );
        }
    } else {
        let _ = close_screen_by_hash(shell, npc_dialog_panel::LEGACY_COUNTDOWN_DIALOG_HASH);
        let _ = close_screen_by_hash(shell, npc_dialog_panel::COUNTDOWN_DIALOG_HASH);
    }
    npc_dialog_panel::sync_countdown_dialog_widgets(
        shell,
        countdown_view.as_ref(),
        world.session.countdown_dialog_remaining_ms(),
    );
    npc_dialog_panel::sync_npc_dialog_widgets(
        shell,
        dialog_view.as_ref(),
        input_view.as_ref(),
        |hash| sprite_exists_in_pak(pak_source, hash),
    );
    npc_dialog_panel::sync_talk_portrait_widget(
        shell,
        world.session.npc_dialog_talk_portrait_spr(),
        world.session.npc_dialog_talk_speaker_npc_id(),
        |hash| sprite_exists_in_pak(pak_source, hash),
    );
}

fn merge_script_auto_section(existing: &[u8], script_auto_bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(existing.len() + script_auto_bytes.len());
    let mut in_script_auto = false;
    let mut replaced = false;

    for raw_line in existing.split_inclusive(|&b| b == b'\n') {
        if let Some(sec_name) = parse_ini_section_header(raw_line) {
            if sec_name.eq_ignore_ascii_case(b"ScriptAuto") {
                in_script_auto = true;
                if !replaced {
                    out.extend_from_slice(script_auto_bytes);
                    replaced = true;
                }
                continue;
            }
            if in_script_auto {
                in_script_auto = false;
                if !out.is_empty() && !out.ends_with(b"\n\n") && !out.ends_with(b"\r\n\r\n") {
                    out.push(b'\n');
                }
            }
            out.extend_from_slice(raw_line);
        } else if !in_script_auto {
            out.extend_from_slice(raw_line);
        }
    }

    if !replaced {
        if !out.is_empty() {
            if !out.ends_with(b"\n") {
                out.push(b'\n');
            }
            if !out.ends_with(b"\n\n") && !out.ends_with(b"\r\n\r\n") {
                out.push(b'\n');
            }
        }
        out.extend_from_slice(script_auto_bytes);
    }

    out
}

fn parse_ini_section_header(line: &[u8]) -> Option<&[u8]> {
    let mut trimmed = trim_ascii_bytes(line);
    while let Some(rest) = trimmed.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        trimmed = trim_ascii_bytes(rest);
    }
    let inner = trimmed.strip_prefix(b"[")?.strip_suffix(b"]")?;
    Some(trim_ascii_bytes(inner))
}

fn trim_ascii_bytes(mut bytes: &[u8]) -> &[u8] {
    while let Some((&first, rest)) = bytes.split_first() {
        if first.is_ascii_whitespace() {
            bytes = rest;
        } else {
            break;
        }
    }
    while let Some((&last, rest)) = bytes.split_last() {
        if last.is_ascii_whitespace() {
            bytes = rest;
        } else {
            break;
        }
    }
    bytes
}

pub const INTERACTIVE_PROMPT_DRAW_TAG: WidgetId = WidgetId::new(u32::MAX, 17);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum InteractivePromptButton {
    Accept,
    Decline,
    Cancel,
}

/// Returns `(panel, accept, decline, cancel)` rects for the incoming `S2C 0x52` prompt.
#[must_use]
pub fn interactive_prompt_rects(viewport: (i32, i32)) -> (RectI, RectI, RectI, RectI) {
    let x = (viewport.0 - 320).max(0) / 2;
    let y = 140.min((viewport.1 - 112).max(0));
    (
        RectI::new(x, y, 320, 112),
        RectI::new(x + 16, y + 72, 88, 26),
        RectI::new(x + 116, y + 72, 88, 26),
        RectI::new(x + 216, y + 72, 88, 26),
    )
}

fn hit_interactive_prompt(viewport: (i32, i32), cursor: PointI) -> Option<InteractivePromptButton> {
    let (_, accept, decline, cancel) = interactive_prompt_rects(viewport);
    if accept.contains(cursor) {
        Some(InteractivePromptButton::Accept)
    } else if decline.contains(cursor) {
        Some(InteractivePromptButton::Decline)
    } else if cancel.contains(cursor) {
        Some(InteractivePromptButton::Cancel)
    } else {
        None
    }
}

fn draw_interactive_prompt_overlay(
    list: &mut DrawList,
    viewport: (i32, i32),
    req: IncomingInteractiveRequest,
    requester_label: &str,
) {
    let (panel, accept, decline, cancel) = interactive_prompt_rects(viewport);
    let viewport_rect = RectI::new(0, 0, viewport.0.max(1), viewport.1.max(1));
    let panel_clip = panel.intersect(&viewport_rect);
    if panel_clip.is_empty() {
        return;
    }

    append_solid_box(
        list,
        INTERACTIVE_PROMPT_DRAW_TAG,
        panel,
        [18, 22, 32, 240],
        [184, 152, 92, 240],
        panel_clip,
    );

    let push_text = |list: &mut DrawList, text: String, rect: RectI, color: [u8; 3]| {
        let scissor = rect.intersect(&panel_clip);
        if scissor.is_empty() {
            return;
        }
        list.items.push(DrawItem::Text(UiTextCmd {
            widget: INTERACTIVE_PROMPT_DRAW_TAG,
            text: Arc::from(text),
            font: 12,
            color,
            border: Some([0, 0, 0]),
            rect,
            h_align: 1,
            v_align: 1,
            multiline: false,
            row_space: 0,
            scissor,
        }));
        list.stats.texts += 1;
    };

    push_text(
        list,
        format!("Interactive #{}: {requester_label}", req.action_id),
        RectI::new(panel.x + 12, panel.y + 14, panel.width - 24, 24),
        [255, 224, 128],
    );

    for (label, rect) in [("Đồng ý", accept), ("Từ chối", decline), ("Hủy", cancel)] {
        append_solid_box(
            list,
            INTERACTIVE_PROMPT_DRAW_TAG,
            rect,
            [36, 48, 68, 235],
            [120, 140, 170, 240],
            panel_clip,
        );
        push_text(list, label.to_owned(), rect, [238, 238, 238]);
    }
}

fn on_legacy_f3_opened(world: &mut WorldItems, screen: &mut OpenScreen) {
    sync_f3_secondary_tab_gating(world, Some(screen));
    if !world.session.is_master_prentice_enabled() {
        world.session.request_master_prentice_sync();
    }
    world.controller.set_f3_tab(screen, 0);
}

fn sync_f3_secondary_tab_gating(world: &mut WorldItems, mut screen: Option<&mut OpenScreen>) {
    let mp_epoch = world.session.master_prentice_epoch();
    if world.session.has_master_prentice_sync() || world.last_master_prentice_epoch != mp_epoch {
        let mp_enabled = world.session.is_master_prentice_enabled();
        world
            .controller
            .set_f3_master_prentice_enabled(screen.as_deref_mut(), mp_enabled);
        world.last_master_prentice_epoch = mp_epoch;
    }
    let rel_epoch = world.session.friend_relation_epoch();
    if world.session.has_friend_relation_sync() || world.last_friend_relation_epoch != rel_epoch {
        let marriage_enabled = world.session.marriage_info().is_some();
        world
            .controller
            .set_f3_marriage_enabled(screen, marriage_enabled);
        world.last_friend_relation_epoch = rel_epoch;
    }
}

fn reset_world_on_disconnect(world: &mut WorldItems, mut f3_screen: Option<&mut OpenScreen>) {
    world.guild_ui.initial_sync_sent = false;
    world.parity.reset();
    world.session.reset_parity_state();
    world.last_ping_sent_ms = None;
    world.session.reset_movement_state();
    world.session.clear_friend_relations();
    world.session.clear_master_prentice();
    world.last_friend_relation_epoch = world.session.friend_relation_epoch();
    world.last_master_prentice_epoch = world.session.master_prentice_epoch();
    world
        .controller
        .set_f3_master_prentice_enabled(f3_screen.as_deref_mut(), false);
    world.controller.set_f3_marriage_enabled(f3_screen, false);
}

#[cfg(test)]
mod tests {
    use super::*;
    use jx2_ui::widgets::MemoryClipboard;
    use jx2_ui::{parse_layout, LayoutLoader};

    #[test]
    fn options_stage2_wiring() {
        use jx2_ui::widgets::FixedMetrics;
        use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};

        let client_path = std::env::var_os("JX2_CLIENT_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(r"D:\Games\Volam\Client-2021-Offline-Original"));
        if !client_path.is_dir() {
            return;
        }
        let data_dir = jx2_vfs::resolve_or_default_child(&client_path, "data");
        let mut vfs = VirtualFileSystem::new(&client_path, FindFileMode::PakFirst);
        for pak in ["update_c.pak"]
            .into_iter()
            .chain(jx2_world::NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied())
        {
            vfs.add_package(
                PakArchive::open(jx2_vfs::resolve_or_default_child(&data_dir, pak)).expect("pak"),
            );
        }
        let vfs = Arc::new(vfs);
        let opt_doc = parse_layout(
            b"[Main]\n._WndType=WndWindow\nLeft=0\nTop=0\nWidth=600\nHeight=400\n\
              [BtnHideNearPlayer]\n._WndType=WndButton\n._Parent=Main\nLeft=10\nTop=10\nWidth=60\nHeight=20\n\
              [BtnAllowExchange]\n._WndType=WndButton\n._Parent=Main\nLeft=80\nTop=10\nWidth=60\nHeight=20\n\
              [BtnLightSwitch]\n._WndType=WndButton\n._Parent=Main\nLeft=150\nTop=10\nWidth=60\nHeight=20\n\
              [BtnShowOutfits]\n._WndType=WndButton\n._Parent=Main\nLeft=220\nTop=10\nWidth=60\nHeight=20\n\
              [BtnShowEnhance]\n._WndType=WndButton\n._Parent=Main\nLeft=290\nTop=10\nWidth=60\nHeight=20\n\
              [BtnGameHelp]\n._WndType=WndButton\n._Parent=Main\nLeft=360\nTop=10\nWidth=60\nHeight=20\n\
              [BtnHelp]\n._WndType=WndButton\n._Parent=Main\nLeft=430\nTop=10\nWidth=60\nHeight=20\n\
              [BtnResolution]\n._WndType=WndPureTextBtn\n._Parent=Main\nLeft=10\nTop=50\nWidth=140\nHeight=24\n\
              [BtnPopMenu]\n._WndType=WndButton\n._Parent=Main\nLeft=160\nTop=50\nWidth=24\nHeight=24\n",
            LEGACY_OPTIONS_HASH,
        );
        let mut docs = world_item_layouts();
        docs.push(opt_doc);
        let help_archives: Vec<PakArchive> = ["update_c.pak", "ui.pak"]
            .into_iter()
            .map(|name| PakArchive::open(data_dir.join(name)).expect("help archive"))
            .collect();
        ParityHostStates::load_layouts(&help_archives, &mut docs);
        let shell = DawnUiShell::new(
            LayoutLoader::from_docs(docs),
            (800, 600),
            Box::new(MemoryClipboard::default()),
        );
        let mut host = ScreenHost::new((800, 600), shell);
        let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation");
        host.attach_world_items(GameSession::new(sim), &vfs, None)
            .expect("attach");
        host.open_options_modal(&mut ShellResult::default());
        let metrics = FixedMetrics { per_char: 8 };
        let click = |h: &mut ScreenHost, name: &str, t: u32| -> ShellResult {
            let r = h
                .shell
                .screens()
                .iter()
                .find(|s| s.hash == LEGACY_OPTIONS_HASH)
                .and_then(|s| s.tree.find(name).and_then(|id| s.tree.widget(id)))
                .unwrap()
                .absolute;
            let pt = ((r.x + r.width / 2) as f32, (r.y + r.height / 2) as f32);
            let _ = h.handle_input(
                &InputEvent::MouseDown {
                    button: MouseButton::Left,
                    logical: pt,
                },
                t,
                &metrics,
            );
            h.handle_input(
                &InputEvent::MouseUp {
                    button: MouseButton::Left,
                    logical: pt,
                },
                t + 1,
                &metrics,
            )
        };
        for (i, btn) in [
            "BtnHideNearPlayer",
            "BtnAllowExchange",
            "BtnLightSwitch",
            "BtnShowOutfits",
            "BtnShowEnhance",
            "BtnGameHelp",
        ]
        .iter()
        .enumerate()
        {
            let _ = click(&mut host, btn, 10 + (i as u32) * 10);
        }
        assert_eq!(
            host.options_runtime_toggles(),
            OptionsRuntimeToggles {
                hide_near_player: true,
                allow_exchange: false,
                light_switch: false,
                show_outfits: false,
                show_enhance: false,
                game_help: false,
            }
        );
        assert!(!host.world.as_ref().unwrap().show_coat);
        host.world.as_mut().unwrap().show_coat = true;
        let _ = click(&mut host, "BtnHideNearPlayer", 80); // unrelated toggle must not overwrite F3 show_coat
        assert!(host.world.as_ref().unwrap().show_coat);
        let _ = click(&mut host, "BtnHelp", 90);
        assert!(host
            .shell
            .screens()
            .iter()
            .any(|s| s.hash == help::LEGACY_HELPER_HASH));
        assert_eq!(host.shell.close_top(), Some(help::LEGACY_HELPER_HASH));
        let _ = click(&mut host, "BtnPopMenu", 100);
        assert!(host.options.is_resolution_dropdown_open());
        let drop_res = host.handle_input(
            &InputEvent::MouseDown {
                button: MouseButton::Left,
                logical: (20.0, 84.0),
            },
            110,
            &metrics,
        );
        assert!(drop_res.consumed && !host.options.is_resolution_dropdown_open());
        let btn_res = host
            .shell
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_OPTIONS_HASH)
            .and_then(|s| {
                s.tree
                    .find("BtnResolution")
                    .and_then(|id| s.tree.widget(id))
            })
            .unwrap();
        assert!(btn_res
            .props
            .get_text("$Text")
            .unwrap_or_default()
            .contains("800x600"));
    }

    #[test]
    fn chat_input_helpers_blur_edits_on_other_screens() {
        let other_hash = 0x4A58_9999;
        let other_doc = parse_layout(
            b"[Main]\n._WndType=WndWindow\nLeft=10\nTop=10\nWidth=200\nHeight=100\n\
              [OtherEdit]\n._WndType=WndEdit\n._Parent=Main\nLeft=10\nTop=10\nWidth=150\nHeight=20\n",
            other_hash,
        );
        let mut shell = DawnUiShell::new(
            LayoutLoader::from_docs(vec![other_doc, chat::chat_panel_layout()]),
            (800, 600),
            Box::new(MemoryClipboard::default()),
        );
        assert!(shell.open(other_hash));
        assert!(shell.open(chat::CHAT_PANEL_HASH));

        let other_edit = shell
            .screens()
            .iter()
            .find(|s| s.hash == other_hash)
            .and_then(|s| s.tree.find("OtherEdit"))
            .expect("OtherEdit");

        // Focus other screen's edit, then prefill_chat_input must blur it.
        assert!(shell.screens_mut()[0].focus_edit(other_edit, 10));
        assert!(prefill_chat_input(&mut shell, None, 20, "/Alice "));
        assert_eq!(shell.screens()[0].edits().focused(), None);
        assert_eq!(
            shell
                .screens()
                .iter()
                .filter(|s| s.edits().focused().is_some())
                .count(),
            1
        );

        // Re-focus other screen's edit, then append_chat_input_link must blur it.
        assert!(shell.screens_mut()[0].focus_edit(other_edit, 30));
        assert!(append_chat_input_link(
            &mut shell,
            None,
            40,
            "<item=0,0,1>[Sword]</item>",
        ));
        assert_eq!(shell.screens()[0].edits().focused(), None);
        assert_eq!(
            shell
                .screens()
                .iter()
                .filter(|s| s.edits().focused().is_some())
                .count(),
            1
        );
    }

    #[test]
    fn chat_fight_mode_prefix_script_dispatches_pk_packet() {
        use jx2_protocol::C2sPkCommand;
        use jx2_ui::widgets::FixedMetrics;
        use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
        use jx2_world::NPC_FIXTURE_ARCHIVE_PRECEDENCE;

        let client_path = std::env::var_os("JX2_CLIENT_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(r"D:\Games\Volam\Client-2021-Offline-Original"));
        if !client_path.is_dir() {
            return;
        }
        let data_dir = jx2_vfs::resolve_or_default_child(&client_path, "data");
        let mut vfs = VirtualFileSystem::new(&client_path, FindFileMode::PakFirst);
        for pak_name in ["update_c.pak"]
            .into_iter()
            .chain(NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied())
        {
            let pak_path = jx2_vfs::resolve_or_default_child(&data_dir, pak_name);
            let archive = PakArchive::open(pak_path).expect("open pak");
            vfs.add_package(archive);
        }
        let vfs = Arc::new(vfs);

        let archives = ["update_c.pak", "ui.pak"]
            .into_iter()
            .filter_map(|name| PakArchive::open(data_dir.join(name)).ok())
            .collect::<Vec<_>>();
        let (legacy_docs, _) = load_legacy_world_layouts(&archives);
        let has_legacy_chat = legacy_docs
            .iter()
            .any(|d| d.hash == chat::LEGACY_CHAT_PANEL_HASH);
        let mut docs = world_item_layouts();
        docs.retain(|d| d.hash != chat::CHAT_PANEL_HASH);
        docs.extend(legacy_docs);

        let mut shell = DawnUiShell::new(
            LayoutLoader::from_docs(docs),
            (800, 600),
            Box::new(MemoryClipboard::default()),
        );
        assert!(shell.open(chat::LEGACY_CHAT_PANEL_HASH));
        let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation");
        let mut host = ScreenHost::new((800, 600), shell);
        host.attach_world_items(GameSession::new(sim), &vfs, None)
            .expect("attach_world_items");
        if let Some(screen) = host
            .shell
            .screens_mut()
            .iter_mut()
            .find(|s| s.hash == chat::LEGACY_CHAT_PANEL_HASH)
        {
            bind_legacy_world_screen(screen, None);
        }

        let expected_script = format!("{}4", chat::SCRIPT_CHAT_FIGHT_MODE_PREFIX);
        if has_legacy_chat {
            let screen = host
                .shell
                .screens()
                .iter()
                .find(|s| s.hash == chat::LEGACY_CHAT_PANEL_HASH)
                .expect("legacy chat screen");
            let id = screen
                .tree
                .find("BtnFightMode_Death")
                .expect("BtnFightMode_Death widget");
            let script = screen
                .tree
                .widget(id)
                .and_then(|w| w.props.get_text("Script"))
                .map(|s| s.to_string());
            assert_eq!(script.as_deref(), Some(expected_script.as_str()));
        }

        let metrics = FixedMetrics { per_char: 8 };
        for (token, mode) in [
            (expected_script, 4u8),
            (format!("{}5", chat::SCRIPT_CHAT_FIGHT_MODE_PREFIX), 5u8),
        ] {
            let mut result = ShellResult::default();
            result.actions.push(UiAction::RunScript(token.clone()));
            result.scripts.push(token.clone());
            let mut pending_stall = false;
            let mut pending_trade = None;
            let mut pending_inspect = None;
            host.handle_world_ui_scripts(
                &mut result,
                100,
                &metrics,
                &mut pending_stall,
                &mut pending_trade,
                &mut pending_inspect,
            );

            assert!(
                result.actions.is_empty() && result.scripts.is_empty(),
                "ChatFightMode script must be consumed by handle_world_ui_scripts: {:?}",
                result
            );
            let pk_packets: Vec<ClientPacket> = host
                .world_session_mut()
                .expect("world session")
                .drain_outbound_packets()
                .into_iter()
                .filter(|pkt| matches!(pkt, ClientPacket::Pk(_)))
                .collect();
            assert_eq!(
                pk_packets,
                vec![ClientPacket::Pk(C2sPkCommand::switch_mode(mode, 0))],
                "{token} must emit C2S PK switch_mode({mode}, 0)"
            );
        }
    }

    #[test]
    fn draw_list_emits_chat_bubble_primitives_on_nearby_message() {
        use jx2_protocol::npc::{
            NpcNormalEquipRaw, PackedNpcPosition, S2cNpcNormalSync, S2cSyncWorld,
        };
        use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
        use jx2_protocol::{S2cChatChannel, ServerPacket};
        use jx2_render::RegionCoord;
        use jx2_ui::widgets::FixedMetrics;
        use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
        use jx2_world::NPC_FIXTURE_ARCHIVE_PRECEDENCE;

        let client_path = std::env::var_os("JX2_CLIENT_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(r"D:\Games\Volam\Client-2021-Offline-Original"));
        if !client_path.is_dir() {
            return;
        }
        let data_dir = jx2_vfs::resolve_or_default_child(&client_path, "data");
        let mut vfs = VirtualFileSystem::new(&client_path, FindFileMode::PakFirst);
        for pak_name in ["update_c.pak"]
            .into_iter()
            .chain(NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied())
        {
            let pak_path = jx2_vfs::resolve_or_default_child(&data_dir, pak_name);
            let archive = PakArchive::open(pak_path).expect("open pak");
            vfs.add_package(archive);
        }
        let vfs = Arc::new(vfs);

        let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation");
        let session = GameSession::new(sim);
        let shell = DawnUiShell::new(
            LayoutLoader::from_docs(world_item_layouts()),
            (800, 600),
            Box::new(MemoryClipboard::default()),
        );
        let mut host = ScreenHost::new((800, 600), shell);
        host.attach_world_items(session, &vfs, None)
            .expect("attach_world_items");

        let mut dispatcher = ProtocolDispatcher::new();
        let mut feed = |h: &mut ScreenHost, pkt: &ServerPacket| {
            let bytes = dispatcher.encode_s2c(pkt).expect("encode").to_vec();
            assert!(h.world_session_mut().unwrap().feed_network_frame(&bytes));
        };

        feed(
            &mut host,
            &ServerPacket::SyncWorld(S2cSyncWorld {
                subworld_id: 1,
                region_id: RegionCoord::new(0, 0).region_id(),
                weather: 0,
                reserved: [0; 4],
            }),
        );
        feed(
            &mut host,
            &ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
                player_id: 1001,
                sex: u8::from(RoleSex::Male),
                figure: 1,
                level: 42,
                camp: 2,
                raw_0b: 0,
                aux_0c: 0,
                exp_low: 0,
                exp_high: 0,
                stat_15: 0,
                stat_17: 0,
                stat_19: 0,
                stat_1b: 0,
                stat_1d: 0,
                field_1f: 100,
                life: 100,
                field_27: 0,
                mana: 0,
                field_2f: 0,
                attr_11_raw: 0,
                field_33: 0,
                map_x: 0,
                map_y: 0,
                state_flags: 0x0001,
                bag_silver: 0,
                storage_silver: 0,
                tong_name: String::new(),
                tong_title: String::new(),
                tong_field: 0,
                tong_flag: 0,
                stall_name: String::new(),
                name: "Hero".to_string(),
                secondary_name: String::new(),
                feature_flags: 0,
                player_word_ee: 0,
                anti_addiction: AntiAddictionState::default(),
                stat_f9: 0,
                stat_fd: 0,
                stat_101: 0,
                stat_105: 0,
                stat_109: 0,
                tong_name_id: 0,
            })),
        );
        feed(
            &mut host,
            &ServerPacket::NpcNormalSync(Box::new(S2cNpcNormalSync {
                id: 2002,
                position: PackedNpcPosition {
                    mps_x: 32,
                    mps_y: 32,
                    life_percent: 100,
                    dir: 0,
                    flag_bit30: false,
                },
                npc_setting_idx: 1,
                kind: NpcKind::Player.to_raw() as u8,
                series: 0,
                equipment: NpcNormalEquipRaw::default(),
                state_flags: 0,
                state_byte: 0,
                stats_3d_41: [0; 5],
                camp: 1,
                command_params: [0; 5],
                aux_flags_57_5d: [0; 7],
                linked_npc_ids: [0; 5],
                master_id: 0,
                tong_banner_raw: 0,
                tong_name_id: 0,
                tong_name: String::new(),
                tong_title: String::new(),
                tong_figure: 0,
                tong_flag: 0,
                mount_aura_byte_c3: 0,
                mount_aura_flag_c4: 0,
                mount_aura_word_c5: 0,
                aux_c7: 0,
                secondary_name: String::new(),
                stall_name: String::new(),
                title: String::new(),
                name: "Lệnh Hồ Xung".to_string(),
            })),
        );
        feed(
            &mut host,
            &ServerPacket::ChatChannel(S2cChatChannel::NotifyChannelId {
                channel_name: "Cận".to_string(),
                channel_id: 1,
                cost: 0,
                flag: 0,
            }),
        );
        feed(
            &mut host,
            &ServerPacket::ChatChannel(S2cChatChannel::ChannelMessage {
                sender: "Lệnh Hồ Xung".to_string(),
                channel_id: 1,
                message: "Chào mọi người".to_string(),
            }),
        );

        let metrics = FixedMetrics { per_char: 7 };
        let list = host.draw_list(0, &metrics);
        let bubble_quads = list
            .quads()
            .filter(|q| q.widget == CHAT_BUBBLE_DRAW_TAG)
            .count();
        let bubble_texts: Vec<_> = list
            .texts()
            .filter(|t| t.widget == CHAT_BUBBLE_DRAW_TAG)
            .collect();
        assert_eq!(bubble_quads, 5, "1 backdrop + 4 border quads expected");
        assert_eq!(bubble_texts.len(), 1);
        assert_eq!(bubble_texts[0].text.as_ref(), "Chào mọi người");
        assert_eq!(bubble_texts[0].font, 12);
        assert_eq!(bubble_texts[0].color, [255, 255, 255]);
    }

    #[test]
    fn format_cycled_whisper_input_preserves_draft_body_across_switches() {
        assert_eq!(format_cycled_whisper_input("", None, "/Alice "), "/Alice ");
        assert_eq!(
            format_cycled_whisper_input("hello party", None, "/Alice "),
            "/Alice hello party"
        );
        assert_eq!(
            format_cycled_whisper_input("/Alice ", Some("/Alice "), "/Bob "),
            "/Bob "
        );
        assert_eq!(
            format_cycled_whisper_input("/Alice hello", Some("/Alice "), "/Bob "),
            "/Bob hello"
        );
        assert_eq!(
            format_cycled_whisper_input("/Alice hello", None, "/Bob "),
            "/Bob hello"
        );
        assert_eq!(
            format_cycled_whisper_input("/Alice", None, "/Bob "),
            "/Bob "
        );
    }

    #[test]
    fn clear_untouched_cycled_whisper_prefix_only_clears_exact_match() {
        let mut shell = DawnUiShell::new(
            LayoutLoader::from_docs(vec![chat::chat_panel_layout()]),
            (800, 600),
            Box::new(MemoryClipboard::default()),
        );
        assert!(shell.open(chat::CHAT_PANEL_HASH));
        let (idx, edit_id) = find_chat_edit(&shell).expect("chat edit");

        let mut chat_ui = chat::ChatUiState {
            last_cycled_whisper_prefix: Some("/Alice ".to_string()),
            ..Default::default()
        };
        shell.screens_mut()[idx].set_edit_text(edit_id, "/Alice ");
        clear_untouched_cycled_whisper_prefix(&mut shell, &mut chat_ui);
        assert_eq!(shell.screens()[idx].edit_value(edit_id), "");
        assert_eq!(chat_ui.last_cycled_whisper_prefix, None);

        chat_ui.last_cycled_whisper_prefix = Some("/Alice ".to_string());
        shell.screens_mut()[idx].set_edit_text(edit_id, "/Alice hello");
        clear_untouched_cycled_whisper_prefix(&mut shell, &mut chat_ui);
        assert_eq!(shell.screens()[idx].edit_value(edit_id), "/Alice hello");
        assert_eq!(chat_ui.last_cycled_whisper_prefix, None);
    }

    #[test]
    fn quickbar_sfx_gates_only_on_quick_bar_triggered() {
        assert!(should_play_quickbar_sfx(
            CombatInputOutcome::QuickBarTriggered(0)
        ));
        assert!(should_play_quickbar_sfx(
            CombatInputOutcome::QuickBarTriggered(7)
        ));
        assert!(!should_play_quickbar_sfx(CombatInputOutcome::None));
        assert!(!should_play_quickbar_sfx(
            CombatInputOutcome::SelectedSkill(1, 1)
        ));
        assert!(!should_play_quickbar_sfx(
            CombatInputOutcome::BoundShortcut {
                slot: 0,
                skill_id: 1,
            }
        ));
        assert!(!should_play_quickbar_sfx(CombatInputOutcome::Moved(true)));
        assert!(!should_play_quickbar_sfx(
            CombatInputOutcome::ScreenRequested(5)
        ));
    }

    #[test]
    fn world_render_inputs_reflects_world_presence_and_attack_state() {
        use jx2_protocol::npc::S2cSyncWorld;
        use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
        use jx2_protocol::ServerPacket;
        use jx2_render::RegionCoord;
        use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
        use jx2_world::NPC_FIXTURE_ARCHIVE_PRECEDENCE;

        let shell = DawnUiShell::new(
            LayoutLoader::from_docs(world_item_layouts()),
            (800, 600),
            Box::new(MemoryClipboard::default()),
        );
        let mut host = ScreenHost::new((800, 600), shell);
        assert!(!host.is_in_world());
        assert!(host.world_render_inputs().is_none());

        let client_path = std::env::var_os("JX2_CLIENT_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(r"D:\Games\Volam\Client-2021-Offline-Original"));
        if !client_path.is_dir() {
            return;
        }
        let data_dir = jx2_vfs::resolve_or_default_child(&client_path, "data");
        let mut vfs = VirtualFileSystem::new(&client_path, FindFileMode::PakFirst);
        for pak_name in ["update_c.pak"]
            .into_iter()
            .chain(NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied())
        {
            let pak_path = jx2_vfs::resolve_or_default_child(&data_dir, pak_name);
            let archive = PakArchive::open(pak_path).expect("open pak");
            vfs.add_package(archive);
        }
        let vfs = Arc::new(vfs);

        let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation");
        let session = GameSession::new(sim);
        host.attach_world_items(session, &vfs, None)
            .expect("attach_world_items");
        host.set_world_vfs(Arc::clone(&vfs));

        let mut dispatcher = ProtocolDispatcher::new();
        let mut feed = |h: &mut ScreenHost, pkt: &ServerPacket| {
            let bytes = dispatcher.encode_s2c(pkt).expect("encode").to_vec();
            assert!(h.world_session_mut().unwrap().feed_network_frame(&bytes));
        };
        feed(
            &mut host,
            &ServerPacket::SyncWorld(S2cSyncWorld {
                subworld_id: 1,
                region_id: RegionCoord::new(0, 0).region_id(),
                weather: 0,
                reserved: [0; 4],
            }),
        );
        feed(
            &mut host,
            &ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
                player_id: 2001,
                sex: u8::from(RoleSex::Male),
                figure: 1,
                level: 10,
                camp: 2,
                raw_0b: 0,
                aux_0c: 0,
                exp_low: 0,
                exp_high: 0,
                stat_15: 0,
                stat_17: 0,
                stat_19: 0,
                stat_1b: 0,
                stat_1d: 0,
                field_1f: 100,
                life: 100,
                field_27: 0,
                mana: 0,
                field_2f: 0,
                attr_11_raw: 0,
                field_33: 0,
                map_x: 0,
                map_y: 0,
                state_flags: 0x0001,
                bag_silver: 0,
                storage_silver: 0,
                tong_name: String::new(),
                tong_title: String::new(),
                tong_field: 0,
                tong_flag: 0,
                stall_name: String::new(),
                name: "Tester".to_string(),
                secondary_name: String::new(),
                feature_flags: 0,
                player_word_ee: 0,
                anti_addiction: AntiAddictionState::default(),
                stat_f9: 0,
                stat_fd: 0,
                stat_101: 0,
                stat_105: 0,
                stat_109: 0,
                tong_name_id: 0,
            })),
        );

        assert!(host.is_in_world());
        {
            let inputs = host.world_render_inputs().expect("world_render_inputs");
            assert!(inputs.vfs.is_some());
            assert!(inputs.local_pos_mps.is_some());
            assert!(!inputs.local_attacking);
            assert_eq!(inputs.camera.viewport_width, 800);
            assert_eq!(inputs.camera.viewport_height, 600);
        }

        let local_key = host
            .world_session()
            .unwrap()
            .sim
            .world
            .local_player
            .expect("local player");
        host.world_session_mut()
            .unwrap()
            .sim
            .world
            .get_mut(local_key)
            .unwrap()
            .doing = NpcDoing::Attack;
        assert!(
            host.world_render_inputs()
                .expect("world_render_inputs")
                .local_attacking
        );
    }

    #[test]
    fn game_transport_disconnected_clears_mount_channel_and_hides_gather_progress() {
        use jx2_item::{default_profile_rooms, EquipmentSlot, ItemKey, ROOM_EQUIP};
        use jx2_protocol::item::{ItemGridCoord, S2cItemSync};
        use jx2_protocol::npc::S2cSyncWorld;
        use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
        use jx2_protocol::{ProtocolDispatcher, ServerPacket};
        use jx2_render::RegionCoord;
        use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
        use jx2_world::NPC_FIXTURE_ARCHIVE_PRECEDENCE;

        let client_path = std::env::var_os("JX2_CLIENT_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(r"D:\Games\Volam\Client-2021-Offline-Original"));
        if !client_path.is_dir() {
            return;
        }
        let data_dir = jx2_vfs::resolve_or_default_child(&client_path, "data");
        let mut vfs = VirtualFileSystem::new(&client_path, FindFileMode::PakFirst);
        for pak_name in NPC_FIXTURE_ARCHIVE_PRECEDENCE {
            let pak_path = jx2_vfs::resolve_or_default_child(&data_dir, pak_name);
            let archive = PakArchive::open(pak_path).expect("open pak");
            vfs.add_package(archive);
        }
        let vfs = Arc::new(vfs);

        let gather_ini = br"
[Main]
._WndType=WndWindow
Left=280
Top=420
Width=240
Height=40
[ProgressBar]
._Parent=Main
._WndType=WndImage
Left=10
Top=8
Width=200
Height=12
[TxtDiscrib]
._Parent=Main
._WndType=WndWindow
Left=10
Top=22
Width=200
Height=16
";
        let mut docs = world_item_layouts();
        let mut gather_doc = parse_layout(gather_ini, world_huds::LEGACY_GATHER_PROGRESS_HASH);
        world_huds::prepare_legacy_gather_progress_layout(&mut gather_doc);
        docs.push(gather_doc);

        let mut shell = DawnUiShell::new(
            LayoutLoader::from_docs(docs),
            (800, 600),
            Box::new(MemoryClipboard::default()),
        );
        assert!(shell.open_full(world_huds::LEGACY_GATHER_PROGRESS_HASH, false, false));
        let gather_screen = shell
            .screens_mut()
            .iter_mut()
            .find(|s| s.hash == world_huds::LEGACY_GATHER_PROGRESS_HASH)
            .expect("gather screen");
        world_huds::bind_legacy_gather_progress_widgets(gather_screen);

        let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation");
        let mut session = GameSession::new(sim);
        session
            .configure_items(&vfs, &default_profile_rooms(), &[EquipmentSlot::new(0xa)])
            .expect("configure_items");
        let mut host = ScreenHost::new((800, 600), shell);
        host.attach_world_items(session, &vfs, None)
            .expect("attach_world_items");

        let mut dispatcher = ProtocolDispatcher::new();
        for pkt in [
            ServerPacket::SyncWorld(S2cSyncWorld {
                subworld_id: 100,
                region_id: RegionCoord::new(3, 3).region_id(),
                weather: 0,
                reserved: [0; 4],
            }),
            ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
                player_id: 0x1001,
                sex: u8::from(RoleSex::Male),
                figure: 0,
                level: 10,
                camp: 1,
                raw_0b: 0,
                aux_0c: 0,
                exp_low: 0,
                exp_high: 0,
                stat_15: 10,
                stat_17: 10,
                stat_19: 10,
                stat_1b: 10,
                stat_1d: 10,
                field_1f: 100,
                life: 100,
                field_27: 100,
                mana: 100,
                field_2f: 0,
                attr_11_raw: 0,
                field_33: 0,
                map_x: 3 * 512 + 128,
                map_y: 3 * 1024 + 128,
                state_flags: 0x0001,
                bag_silver: 0,
                storage_silver: 0,
                tong_name: String::new(),
                tong_title: String::new(),
                tong_field: 0,
                tong_flag: 0,
                stall_name: String::new(),
                name: "Tester".to_string(),
                secondary_name: String::new(),
                feature_flags: 0,
                player_word_ee: 0,
                anti_addiction: AntiAddictionState::default(),
                stat_f9: 0,
                stat_fd: 0,
                stat_101: 0,
                stat_105: 0,
                stat_109: 0,
                tong_name_id: 0,
            })),
        ] {
            let bytes = dispatcher.encode_s2c(&pkt).expect("encode");
            assert!(host.world_session_mut().unwrap().feed_network_frame(&bytes));
        }

        let horse = {
            let catalog = host.world_session().unwrap().item_catalog().unwrap();
            (1..=100u16)
                .map(|particular| ItemKey {
                    genre: 0,
                    detail: 105,
                    particular,
                })
                .find(|&key| catalog.get(key).is_some())
                .expect("horse item")
        };
        let item_bytes = dispatcher
            .encode_s2c(&ServerPacket::ItemSync(Box::new(S2cItemSync::new(
                9001,
                horse.genre,
                horse.detail,
                horse.particular,
                1,
                0,
                ItemGridCoord::new(ROOM_EQUIP, 0, 0xa),
            ))))
            .expect("encode item");
        assert!(host
            .world_session_mut()
            .unwrap()
            .feed_network_frame(&item_bytes));

        assert_eq!(host.world_session_mut().unwrap().toggle_mount(), Some(true));
        host.tick(100);
        assert!(host.world_session().unwrap().gather_progress().is_some());

        host.on_game_transport_disconnected("EOF");
        assert_eq!(host.world_session().unwrap().gather_progress(), None);
        host.tick(116);
        let gather_screen = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == world_huds::LEGACY_GATHER_PROGRESS_HASH)
            .expect("gather screen");
        assert!(gather_screen
            .tree
            .widget(gather_screen.root)
            .unwrap()
            .flags
            .contains(WidgetFlags::HIDDEN));
    }

    #[test]
    fn cast_rejection_surfaces_legacy_system_notice_with_cooldown() {
        use jx2_protocol::npc::{S2cNpcTagValueSync, S2cSyncWorld};
        use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
        use jx2_protocol::{ProtocolDispatcher, ServerPacket};
        use jx2_render::RegionCoord;
        use jx2_ui::widgets::FixedMetrics;
        use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
        use jx2_world::NPC_FIXTURE_ARCHIVE_PRECEDENCE;

        let client_path = std::env::var_os("JX2_CLIENT_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(r"D:\Games\Volam\Client-2021-Offline-Original"));
        if !client_path.is_dir() {
            return;
        }
        let data_dir = jx2_vfs::resolve_or_default_child(&client_path, "data");
        let mut vfs = VirtualFileSystem::new(&client_path, FindFileMode::PakFirst);
        for pak_name in NPC_FIXTURE_ARCHIVE_PRECEDENCE {
            let pak_path = jx2_vfs::resolve_or_default_child(&data_dir, pak_name);
            let archive = PakArchive::open(pak_path).expect("open pak");
            vfs.add_package(archive);
        }
        let vfs = Arc::new(vfs);

        let shell = DawnUiShell::new(
            LayoutLoader::from_docs(Vec::new()),
            (800, 600),
            Box::new(MemoryClipboard::default()),
        );
        let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation");
        let session = GameSession::new(sim);
        let mut host = ScreenHost::new((800, 600), shell);
        host.attach_world_items(session, &vfs, None)
            .expect("attach_world_items");

        let mut dispatcher = ProtocolDispatcher::new();
        for pkt in [
            ServerPacket::SyncWorld(S2cSyncWorld {
                subworld_id: 100,
                region_id: RegionCoord::new(3, 3).region_id(),
                weather: 0,
                reserved: [0; 4],
            }),
            ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
                player_id: 0x1001,
                sex: u8::from(RoleSex::Male),
                figure: 0,
                level: 10,
                camp: 1,
                raw_0b: 0,
                aux_0c: 0,
                exp_low: 0,
                exp_high: 0,
                stat_15: 10,
                stat_17: 10,
                stat_19: 10,
                stat_1b: 10,
                stat_1d: 10,
                field_1f: 100,
                life: 100,
                field_27: 100,
                mana: 100,
                field_2f: 0,
                attr_11_raw: 0,
                field_33: 0,
                map_x: 3 * 512 + 128,
                map_y: 3 * 1024 + 128,
                state_flags: 0x0001,
                bag_silver: 0,
                storage_silver: 0,
                tong_name: String::new(),
                tong_title: String::new(),
                tong_field: 0,
                tong_flag: 0,
                stall_name: String::new(),
                name: "Tester".to_string(),
                secondary_name: String::new(),
                feature_flags: 0,
                player_word_ee: 0,
                anti_addiction: AntiAddictionState::default(),
                stat_f9: 0,
                stat_fd: 0,
                stat_101: 0,
                stat_105: 0,
                stat_109: 0,
                tong_name_id: 0,
            })),
            ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
                npc_id: 0x1001,
                pairs: vec![(0x1e, 0x0008)],
            }),
        ] {
            let bytes = dispatcher.encode_s2c(&pkt).expect("encode");
            assert!(host.world_session_mut().unwrap().feed_network_frame(&bytes));
        }

        let session = host.world_session_mut().unwrap();
        session.sim.world.local_skills.apply_learned_level(1, 1);
        assert!(session.select_skill(1));

        let metrics = FixedMetrics { per_char: 7 };
        let right_click = InputEvent::MouseDown {
            button: MouseButton::Right,
            logical: (400.0, 300.0),
        };
        let _ = host.handle_input(&right_click, 100, &metrics);
        let msgs = host.world_session().unwrap().chat_view().messages;
        assert_eq!(msgs.len(), 1);
        assert_eq!(msgs[0].text, "Không thể cưỡi ngựa khi sử dụng võ công này!");

        // Same rejection within cooldown window is deduplicated.
        let _ = host.handle_input(&right_click, 200, &metrics);
        assert_eq!(host.world_session().unwrap().chat_view().messages.len(), 1);

        // Different rejection emits immediately; same rejection emits again after cooldown.
        let session = host.world_session_mut().unwrap();
        let local_key = session.sim.world.local_player.unwrap();
        session.sim.world.get_mut(local_key).unwrap().entity_flags |= 0x8;
        let _ = host.handle_input(&right_click, 250, &metrics);
        let msgs = host.world_session().unwrap().chat_view().messages;
        assert_eq!(msgs.len(), 2);
        assert_eq!(msgs[1].text, "Võ công này không thể sử dụng tại đây!");

        let _ = host.handle_input(&right_click, 1250, &metrics);
        assert_eq!(host.world_session().unwrap().chat_view().messages.len(), 3);
    }

    #[test]
    fn parity_fan_out_visits_all_modules_even_when_earlier_returns_true() {
        struct SpyModule {
            return_value: bool,
            calls: usize,
        }
        impl ParityScreenModule for SpyModule {
            fn on_open_ui(
                &mut self,
                _event: S2cOpenUiSync,
                _ctx: &mut ParityModuleCtx<'_>,
            ) -> bool {
                self.calls += 1;
                self.return_value
            }
        }

        let client_path = PathBuf::from(r"D:\Games\Volam\Client-2021-Offline-Original");
        if !client_path.is_dir() {
            return;
        }
        let data_dir = jx2_vfs::resolve_or_default_child(&client_path, "data");
        let mut vfs = VirtualFileSystem::new(&client_path, jx2_vfs::FindFileMode::PakFirst);
        for pak_name in ["update_c.pak"]
            .into_iter()
            .chain(jx2_world::NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied())
        {
            let pak_path = jx2_vfs::resolve_or_default_child(&data_dir, pak_name);
            let archive = PakArchive::open(pak_path).expect("open pak");
            vfs.add_package(archive);
        }
        let vfs = Arc::new(vfs);
        let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation");
        let mut session = GameSession::new(sim);
        let mut shell = DawnUiShell::new(
            LayoutLoader::from_docs(Vec::new()),
            (800, 600),
            Box::new(MemoryClipboard::default()),
        );
        let mut ctx = ParityModuleCtx {
            shell: &mut shell,
            session: &mut session,
            pak_source: None,
            vfs: Some(&vfs),
            audio: None,
            last_cursor: PointI::new(12, 34),
            now_ms: 99,
        };
        assert_eq!(ctx._touch_context_fields().4, PointI::new(12, 34));
        assert!(ctx._touch_context_fields().2);

        let mut spies: [SpyModule; 14] = std::array::from_fn(|idx| SpyModule {
            return_value: idx == 0,
            calls: 0,
        });
        let [s0, s1, s2, s3, s4, s5, s6, s7, s8, s9, s10, s11, s12, s13] = &mut spies;
        let arr: [&mut dyn ParityScreenModule; 14] =
            [s0, s1, s2, s3, s4, s5, s6, s7, s8, s9, s10, s11, s12, s13];
        let sync = S2cOpenUiSync::new(0x0015, 1);
        assert!(ParityHostStates::fan_out_all(arr, |m| {
            m.on_open_ui(sync, &mut ctx)
        }));
        assert!(spies.iter().all(|spy| spy.calls == 1));
    }

    #[test]
    fn draw_login_layers_routes_role_select_img_bg_to_bg_cover_rect() {
        use jx2_protocol::bishop::{BishopRoleEntry, BISHOP_ROLE_ENTRY_SIZE};
        use jx2_ui::widgets::FixedMetrics;

        let login_bg_doc = parse_layout(
            b"[Login3]\n._WndType=WndImage\nLeft=0\nTop=0\nWidth=1024\nHeight=768\n\
              Image=\\UImage\\login3.jpg\n",
            LEGACY_LOGIN_BG_HASH,
        );
        let role_sel_doc = parse_layout(
            b"[SelRole]\n._WndType=WndWindow\nLeft=224\nTop=166\nWidth=800\nHeight=1024\n\
              Image=\\UImage\\frame.spr\n\
              [ImgBg]\n._WndType=WndImage\nLeft=0\nTop=0\nWidth=1280\nHeight=800\n\
              ImageWidth=1280\nImageHeight=800\n",
            LEGACY_ROLE_SELECT_HASH,
        );

        let mut shell = DawnUiShell::new(
            LayoutLoader::from_docs(vec![login_bg_doc, role_sel_doc]),
            (1024, 768),
            Box::new(MemoryClipboard::default()),
        );
        assert!(shell.open_full(LEGACY_LOGIN_BG_HASH, false, false));
        assert!(shell.open_full(LEGACY_ROLE_SELECT_HASH, false, false));
        for screen in shell.screens_mut() {
            bind_legacy_screen_widgets(screen);
        }

        let mut role_select = RoleSelectScreen::new();
        let mut raw = [0u8; BISHOP_ROLE_ENTRY_SIZE];
        raw[..4].copy_from_slice(b"Hero");
        raw[0x22] = 5;
        role_select.set_roles(vec![BishopRoleEntry {
            name: *b"Hero\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0",
            raw,
        }]);
        let img_bg_id;
        {
            let role_screen = shell
                .screens_mut()
                .iter_mut()
                .find(|s| s.hash == LEGACY_ROLE_SELECT_HASH)
                .expect("role_screen");
            role_select.sync_widgets(role_screen);
            img_bg_id = role_screen.tree.find("ImgBg").expect("ImgBg");
        }

        let mut host = ScreenHost::new((1024, 768), shell);
        let metrics = FixedMetrics { per_char: 8 };
        let (bg, fg) = host.draw_login_layers(0, &metrics);

        let bg_img_quads: Vec<_> = bg.quads().filter(|q| q.widget == img_bg_id).collect();
        assert_eq!(bg_img_quads.len(), 1);
        assert_eq!(bg_img_quads[0].dst, RectI::new(-102, 0, 1229, 768));
        assert_eq!(bg_img_quads[0].scissor, RectI::new(0, 0, 1024, 768));
        assert!(bg_img_quads[0].stretch);
        assert_eq!(fg.quads().filter(|q| q.widget == img_bg_id).count(), 0);

        {
            let role_screen = host
                .shell
                .screens_mut()
                .iter_mut()
                .find(|s| s.hash == LEGACY_ROLE_SELECT_HASH)
                .expect("role_screen");
            if let Some(root) = role_screen.tree.widget_mut(role_screen.root) {
                root.flags.set(WidgetFlags::HIDDEN, true);
            }
        }
        let (bg_hidden, fg_hidden) = host.draw_login_layers(0, &metrics);
        assert_eq!(
            bg_hidden.quads().filter(|q| q.widget == img_bg_id).count(),
            0
        );
        assert_eq!(
            fg_hidden.quads().filter(|q| q.widget == img_bg_id).count(),
            0
        );
    }

    #[test]
    fn login_realm_paging_and_mini_keyboard() {
        use jx2_ui::widgets::FixedMetrics;
        let addr: std::net::SocketAddr = "127.0.0.1:5622".parse().unwrap();
        let realms: Vec<RealmEntry> = (0..6)
            .map(|i| RealmEntry {
                id: format!("r{i}"),
                name: format!("Realm {i}"),
                addr: addr.into(),
            })
            .collect();
        let mut host =
            ScreenHost::with_login_catalog((800, 600), RealmCatalog::from_flat(realms), None)
                .expect("host");
        let sel_doc = parse_layout(
            b"[Main]\n._WndType=WndWindow\nLeft=0\nTop=0\nWidth=800\nHeight=600\n\
              [ServerList]\n._WndType=WndList\n._Parent=Main\nLeft=10\nTop=10\nWidth=200\nHeight=60\nFont=12\n\
              [BtnNextPage]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=10\nTop=80\nWidth=80\nHeight=24\n",
            LEGACY_REALM_SELECT_HASH,
        );
        let login_doc = parse_layout(
            b"[Main]\n._WndType=WndWindow\nLeft=0\nTop=0\nWidth=800\nHeight=600\n\
              [Password]\n._WndType=WndEdit\n._Parent=Main\nLeft=10\nTop=10\nWidth=160\nHeight=24\nMaxLen=32\n",
            LEGACY_LOGIN_HASH,
        );
        host.shell.loader_mut().upsert(sel_doc);
        host.shell.loader_mut().upsert(login_doc);
        assert!(host.shell.open(LEGACY_REALM_SELECT_HASH));
        let screen = host
            .shell
            .screens_mut()
            .iter_mut()
            .find(|s| s.hash == LEGACY_REALM_SELECT_HASH)
            .unwrap();
        bind_legacy_screen_widgets(screen);
        let page_size = server_list_page_size(screen);
        assert!(page_size > 1);
        let metrics = FixedMetrics { per_char: 8 };
        let _ = host.handle_input(
            &InputEvent::MouseDown {
                button: MouseButton::Left,
                logical: (50.0, 92.0),
            },
            10,
            &metrics,
        );
        let _ = host.handle_input(
            &InputEvent::MouseUp {
                button: MouseButton::Left,
                logical: (50.0, 92.0),
            },
            11,
            &metrics,
        );
        assert_eq!(
            host.login
                .as_ref()
                .unwrap()
                .screen
                .selected_realm()
                .unwrap()
                .id,
            format!("r{page_size}")
        );
        let _ = host.handle_input(
            &InputEvent::KeyDown {
                code: KeyCode::ArrowDown,
                is_repeat: false,
            },
            20,
            &metrics,
        );
        assert_eq!(
            host.login
                .as_ref()
                .unwrap()
                .screen
                .selected_realm()
                .unwrap()
                .id,
            format!("r{}", (page_size + 1) % 6)
        );

        assert!(host.shell.open(LEGACY_LOGIN_HASH));
        let login_s = host
            .shell
            .screens_mut()
            .iter_mut()
            .find(|s| s.hash == LEGACY_LOGIN_HASH)
            .unwrap();
        bind_legacy_screen_widgets(login_s);
        host.login.as_mut().unwrap().screen.toggle_mini_keyboard();
        let k1 = host.handle_input(
            &InputEvent::MouseDown {
                button: MouseButton::Left,
                logical: (270.0, 440.0),
            },
            30,
            &metrics,
        );
        assert!(k1.consumed);
        let pw = host
            .shell
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_LOGIN_HASH)
            .and_then(|s| s.tree.find("Password").map(|id| s.edit_value(id)))
            .unwrap();
        assert_eq!(pw, "1");
        let kx = host.handle_input(
            &InputEvent::MouseDown {
                button: MouseButton::Left,
                logical: (531.0, 527.0),
            },
            40,
            &metrics,
        );
        assert!(kx.consumed && !host.login.as_ref().unwrap().screen.is_mini_keyboard_open());
    }

    #[test]
    fn role_select_transfer_hover_and_create_params() {
        use jx2_protocol::bishop::{BishopRoleEntry, BISHOP_ROLE_ENTRY_SIZE};
        use jx2_ui::widgets::FixedMetrics;
        let mut host = ScreenHost::with_login_catalog((800, 600), RealmCatalog::default(), None)
            .expect("host");
        let rs_doc = parse_layout(
            b"[SelRole]\n._WndType=WndWindow\nLeft=0\nTop=0\nWidth=800\nHeight=600\n\
              [Player0]\n._WndType=WndButton\n._Parent=SelRole\nLeft=20\nTop=20\nWidth=100\nHeight=40\n\
              [ImgHover]\n._WndType=WndImage\n._Parent=SelRole\nLeft=0\nTop=0\nWidth=10\nHeight=10\n\
              [Transfer]\n._WndType=WndButton\n._Parent=SelRole\nLeft=20\nTop=80\nWidth=80\nHeight=24\n",
            LEGACY_ROLE_SELECT_HASH,
        );
        host.shell.loader_mut().upsert(rs_doc);
        assert!(host.shell.open(LEGACY_ROLE_SELECT_HASH));
        let mut raw = [0u8; BISHOP_ROLE_ENTRY_SIZE];
        raw[..4].copy_from_slice(b"Hero");
        let login = host.login.as_mut().unwrap();
        login.role_select.set_roles(vec![BishopRoleEntry {
            name: *b"Hero\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0",
            raw,
        }]);
        let screen = host
            .shell
            .screens_mut()
            .iter_mut()
            .find(|s| s.hash == LEGACY_ROLE_SELECT_HASH)
            .unwrap();
        bind_legacy_screen_widgets(screen);
        login.role_select.sync_widgets(screen);
        let metrics = FixedMetrics { per_char: 8 };
        let _ = host.handle_input(
            &InputEvent::MouseMove {
                physical: (60.0, 40.0),
                logical: (60.0, 40.0),
            },
            10,
            &metrics,
        );
        let rs = host
            .shell
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_ROLE_SELECT_HASH)
            .unwrap();
        let p0 = rs
            .tree
            .widget(rs.tree.find("Player0").unwrap())
            .unwrap()
            .local;
        let hov = rs.tree.widget(rs.tree.find("ImgHover").unwrap()).unwrap();
        assert!(!hov.flags.contains(WidgetFlags::HIDDEN) && hov.local == p0);
        let _ = host.handle_input(
            &InputEvent::MouseDown {
                button: MouseButton::Left,
                logical: (60.0, 92.0),
            },
            20,
            &metrics,
        );
        let res = host.handle_input(
            &InputEvent::MouseUp {
                button: MouseButton::Left,
                logical: (60.0, 92.0),
            },
            21,
            &metrics,
        );
        assert!(res.consumed && res.scripts.is_empty());
        assert_eq!(
            host.login.as_ref().unwrap().role_select.status(),
            "ROLE TRANSFER NOT AVAILABLE"
        );
    }

    #[test]
    fn connect_info_account_action() {
        use jx2_ui::widgets::FixedMetrics;
        let mut modal = ConnectInfoModal::default();
        modal.show_account_action("locked", "https://example.invalid/unlock");
        assert_eq!(modal.active_message(), "locked");
        assert!(
            matches!(modal.stage(), ConnectInfoStage::AccountAction { url, .. } if url == "https://example.invalid/unlock")
        );

        let mut host = ScreenHost::with_login_catalog((800, 600), RealmCatalog::default(), None)
            .expect("host");
        let ci_doc = parse_layout(
            b"[Main]\n._WndType=WndWindow\nLeft=0\nTop=0\nWidth=400\nHeight=200\n\
              [ContinueBtn]\n._WndType=WndButton\n._Parent=Main\nLeft=10\nTop=10\nWidth=80\nHeight=24\n\
              [BtnActive]\n._WndType=WndButton\n._Parent=Main\nLeft=100\nTop=10\nWidth=80\nHeight=24\n\
              [BtnUnlock]\n._WndType=WndButton\n._Parent=Main\nLeft=190\nTop=10\nWidth=80\nHeight=24\n\
              [WebBtn]\n._WndType=WndButton\n._Parent=Main\nLeft=280\nTop=10\nWidth=80\nHeight=24\n",
            LEGACY_CONNECT_INFO_HASH,
        );
        let login_doc = parse_layout(
            b"[Main]\n._WndType=WndWindow\nLeft=0\nTop=0\nWidth=800\nHeight=600\n",
            LEGACY_LOGIN_HASH,
        );
        host.shell.loader_mut().upsert(ci_doc);
        host.shell.loader_mut().upsert(login_doc);
        let metrics = FixedMetrics { per_char: 8 };
        let click = |h: &mut ScreenHost, x: f32, t: u32| -> ShellResult {
            let _ = h.handle_input(
                &InputEvent::MouseDown {
                    button: MouseButton::Left,
                    logical: (x, 22.0),
                },
                t,
                &metrics,
            );
            h.handle_input(
                &InputEvent::MouseUp {
                    button: MouseButton::Left,
                    logical: (x, 22.0),
                },
                t + 1,
                &metrics,
            )
        };
        for code in [Some(0x0a), Some(0x0b)] {
            handle_bishop_auth_failed(&mut host.shell, host.login.as_mut().unwrap(), "lock", code);
            assert!(matches!(
                host.login.as_ref().unwrap().connect_info.stage(),
                ConnectInfoStage::AccountAction { .. }
            ));
        }
        handle_bishop_auth_failed(
            &mut host.shell,
            host.login.as_mut().unwrap(),
            "err",
            Some(0x03),
        );
        assert!(matches!(
            host.login.as_ref().unwrap().connect_info.stage(),
            ConnectInfoStage::Error { .. }
        ));

        assert!(open_connect_info_account_action(
            &mut host.shell,
            host.login.as_mut().unwrap(),
            "act",
            ""
        )
        .is_some());
        let r_cont = click(&mut host, 50.0, 10);
        assert!(r_cont.consumed && r_cont.closed == Some(LEGACY_CONNECT_INFO_HASH));
        assert!(open_connect_info_account_action(
            &mut host.shell,
            host.login.as_mut().unwrap(),
            "act",
            ""
        )
        .is_some());
        let r_empty = click(&mut host, 140.0, 20);
        assert!(r_empty.consumed && r_empty.closed == Some(LEGACY_CONNECT_INFO_HASH));
        assert!(open_connect_info_account_action(
            &mut host.shell,
            host.login.as_mut().unwrap(),
            "act",
            "https://example.invalid/unlock"
        )
        .is_some());
        for (x, t) in [(230.0, 30), (320.0, 40)] {
            let r = click(&mut host, x, t);
            assert!(r.consumed && r.closed.is_none());
            assert!(host
                .shell
                .screens()
                .iter()
                .any(|s| s.hash == LEGACY_CONNECT_INFO_HASH));
        }
    }
}
