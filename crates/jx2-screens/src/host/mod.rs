mod alerts;
mod arena;
mod battlefield;
mod bounty;
mod charm;
mod chat;
mod collection;
mod crafting;
mod draw;
mod enhance;
mod fair;
mod friends;
mod guild;
mod help;
mod ib_shop;
mod input_post_shell;
mod input_pre_shell;
mod input_shop_f4_clicks;
mod input_social_skill_clicks;
mod input_storage_stall_clicks;
mod input_viewport;
mod item_protection;
mod layouts;
mod left_pearl;
mod login_flow;
mod login_input;
mod mail;
mod meridian;
mod momentum;
mod options_menu;
mod parade_item;
mod parity_registry;
mod party;
mod pet_book;
mod pet_compose;
mod player_interact;
mod pop_large_msg;
mod previews;
mod quest_log;
mod role_status_hud;
mod script_commands;
mod shop;
mod skill_screen;
mod stall;
mod storage;
mod tooltips_and_f4_draw;
mod trade;
pub(crate) mod ui_helpers;
mod world_huds;
mod world_lifecycle;
mod world_panel_openers;
mod world_panel_sync;
mod world_social_scripts;
mod world_ui_scripts;

use login_flow::*;
use world_lifecycle::*;
use world_panel_openers::*;
use world_panel_sync::*;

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

pub(crate) use layouts::system_menu_layout;
use layouts::*;
pub use layouts::{startup_shell, world_item_layouts};
use parity_registry::make_parity_ctx;
pub(crate) use parity_registry::{ParityHostStates, ParityModuleCtx, ParityScreenModule};
pub use previews::DynamicPreviewEntry;
use previews::{active_preview_screen, sync_role_preview_target};
use tooltips_and_f4_draw::*;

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

const CLOSE_STARTUP_SCRIPT: &str = "CloseStartup()";
const SCRIPT_OPEN_OPTIONS: &str = "OpenOptions()";
const SCRIPT_EXIT_GAME: &str = "ExitGame()";
const SCRIPT_EXIT_TO_SEL_GAME: &str = "ExitToSelGame()";
const SCRIPT_CLOSE_SYSTEM_MENU: &str = "CloseSystemMenu()";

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
    let raw_jpg_hash = world.map.map_runtime.minimap_jpg_hash();
    let key = RadarMetaKey {
        map_generation: world.map.map_runtime.map_generation(),
        active_map_id: world.map.map_runtime.active_map_id(),
        jpg_hash: raw_jpg_hash,
        pak_source_ptr: pak_source.map_or(0, |src| Rc::as_ptr(src) as usize),
    };
    let mut cache = world.map.cached_radar_meta.borrow_mut();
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

struct WorldItems {
    sim: WorldSimState,
    map: WorldMapState,
    preview: WorldPreviewState,
    shortcut: WorldShortcutState,
    viewport: WorldViewportState,
    hud: WorldHudMiscState,
    economy: WorldEconomyUi,
    social: WorldSocialSkillUi,
    parity: ParityHostStates,
}

struct WorldSimState {
    sys_msg_centre: SysMsgCentreState,
    anti_plug: Option<AntiPlugState>,
    session: GameSession,
    router: CombatInputRouter,
    camera: IsometricCamera,
    tables: Option<ItemAttributeTables>,
    last_tick_ms: Option<u32>,
    last_ping_sent_ms: Option<u32>,
    last_render_frame: Option<RenderFrame>,
    sim_clock_base: Instant,
    sim_elapsed_ms: u64,
    last_common_input_prompt: Option<CommonInputView>,
}

struct WorldMapState {
    map_runtime: WorldMapRuntime,
    world_map: crate::world_map::WorldMapOverlay,
    map_links_by_id: std::collections::BTreeMap<u16, Vec<crate::world_map::WorldMapHotspot>>,
    search_catalog: jx2_nav::WorldSearchCatalog,
    pub(crate) minimap_ctrl: crate::minimap::MinimapControlState,
    input_pos_modal: crate::world_map::InputPosModalState,
    world_map_search: crate::world_map::WorldMapSearchState,
    world_map_tooltips: jx2_ui::TooltipManager<u16>,
    cached_radar_meta: RefCell<Option<CachedRadarMeta>>,
}

struct WorldPreviewState {
    f3_preview: RolePreviewState,
    f3_pet_preview: RolePreviewState,
    ib_preview: RolePreviewState,
    dynamic_views: Vec<DynamicPreviewEntry>,
    role_resource: crate::role_preview::RoleResourceConfig,
    last_role_button_body_type: Option<u8>,
    show_coat: bool,
}

struct WorldShortcutState {
    shortcuts: ShortcutRuntime,
    shortcuts_modified: bool,
    initial_shortcut_bytes: Option<Vec<u8>>,
    last_automation_outcome: Option<AutomationOutcome>,
}

struct WorldViewportState {
    left_world_move_held: bool,
    last_hold_move_ms: u32,
    last_cast_rejection_notice: Option<(&'static str, u32)>,
    hovered_world_target: Option<WorldHoverTarget>,
    panel_item_tooltips: jx2_ui::TooltipManager<PanelItemHoverKey>,
}

struct WorldHudMiscState {
    interactive_bar_expanded: bool,
    role_status_show_bar_text: bool,
    compose_progress: Option<(i32, i32, String)>,
    switch_assist: bool,
    combat_stance: bool,
    last_friend_relation_epoch: u64,
    last_master_prentice_epoch: u64,
}

struct WorldEconomyUi {
    controller: ItemScreenController,
    trade_ui: trade::TradeUiState,
    stall_ui: stall::StallUiState,
    storage_ui: storage::StorageUiState,
    shop_ui: shop::ShopUiState,
    equip_shop_ui: equip_shop_panel::EquipShopUiState,
    offline_trade_ui: offline_trade_panel::OfflineTradeUiState,
    protect_ui: item_protection::F4ProtectionUiState,
    lock_op_ext_ui: item_protection::ItemLockOpModalState,
}

struct WorldSocialSkillUi {
    skill_ui: skill_screen::SkillUiState,
    book_appendix_ui: skill_screen::BookAppendixUiState,
    quest_ui: quest_log::QuestLogUiState,
    chat_ui: chat::ChatUiState,
    party_ui: party::PartyUiState,
    guild_ui: guild::GuildUiState,
    pub(crate) player_menu: Option<player_interact::ExtendedPlayerSocialMenuState>,
    cached_chat_view: RefCell<Option<(u64, Arc<jx2_social::ChatPanelView>)>>,
}

impl WorldItems {
    fn chat_view_arc(&self) -> Arc<jx2_social::ChatPanelView> {
        let rev = self.sim.session.chat_revision();
        let mut guard = self.social.cached_chat_view.borrow_mut();
        if let Some((cached_rev, cached_view)) = guard.as_ref() {
            if *cached_rev == rev {
                return Arc::clone(cached_view);
            }
        }
        let fresh = Arc::new(self.sim.session.chat_view());
        *guard = Some((rev, Arc::clone(&fresh)));
        fresh
    }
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
    let sim_world = &world.sim.session.sim.world;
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
    if let Some((last_msg, last_ms)) = world.viewport.last_cast_rejection_notice {
        if last_msg == msg && now_ms.saturating_sub(last_ms) < CAST_REJECTION_NOTICE_COOLDOWN_MS {
            return false;
        }
    }
    world.viewport.last_cast_rejection_notice = Some((msg, now_ms));
    world.sim.session.push_system_message(msg);
    true
}

fn is_pointer_blocked_by_synthetic_map(
    shell: &DawnUiShell,
    world: &WorldItems,
    pointer: PointI,
) -> bool {
    world.map.world_map.is_open()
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
    if world.viewport.left_world_move_held
        && !shell.has_modal()
        && !is_pointer_blocked_by_synthetic_map(shell, world, cursor)
        && world.social.player_menu.is_none()
        && !shell.is_input_consumed_at(cursor)
        && now_ms.saturating_sub(world.viewport.last_hold_move_ms) >= LEFT_HOLD_MOVE_DEBOUNCE_MS
    {
        world.viewport.last_hold_move_ms = now_ms;
        let _ = world
            .sim
            .session
            .request_click_move(&world.sim.camera, screen_coord);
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
    let chat_view = world.sim.session.chat_view();
    let Some(target) = world.social.chat_ui.cycle_channel(&chat_view, delta) else {
        return false;
    };
    match target {
        chat::ChatCycleTarget::Whisper(peer) => {
            let prefix = format!("/{peer} ");
            let prev_prefix = world.social.chat_ui.last_cycled_whisper_prefix.take();
            let existing = find_chat_edit(shell)
                .map(|(screen_idx, edit_id)| shell.screens()[screen_idx].edit_value(edit_id))
                .unwrap_or_default();
            let updated = format_cycled_whisper_input(&existing, prev_prefix.as_deref(), &prefix);
            world.social.chat_ui.last_cycled_whisper_prefix = Some(prefix);
            world.social.chat_ui.status_banner = None;
            let _ = prefill_chat_input(shell, pak_source, now_ms, &updated);
        }
        chat::ChatCycleTarget::Channel(_) => {
            world.social.chat_ui.status_banner = None;
            clear_untouched_cycled_whisper_prefix(shell, &mut world.social.chat_ui);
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
        world.social.chat_ui.status_banner = None;
        world.social.chat_ui.recall_cursor = None;
        let _ = shell.screens_mut()[screen_idx].blur_edit();
        return Vec::new();
    }
    sync_shortcut_runtime_context(world);
    match try_handle_slash_or_auto_command(
        &raw_text,
        &mut world.shortcut.shortcuts,
        &mut world.sim.session,
    ) {
        SlashCommandOutcome::Handled { commands, banner } => {
            world.social.chat_ui.push_recall(raw_text);
            world.social.chat_ui.status_banner = banner;
            world.social.chat_ui.cycle_whisper_index = None;
            world.social.chat_ui.last_cycled_whisper_prefix = None;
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
        let chat_view = world.sim.session.chat_view();
        let active_channel_id = world
            .social
            .chat_ui
            .resolved_channel(&chat_view)
            .map(|c| c.channel_id);
        jx2_social::parse_chat_input(&raw_text, &chat_view.channels, active_channel_id)
            .and_then(|req| world.sim.session.request_chat_send(&req, now_ms))
    };
    match send_result {
        Ok(()) => {
            world.social.chat_ui.push_recall(raw_text);
            world.social.chat_ui.status_banner = None;
            world.social.chat_ui.cycle_whisper_index = None;
            world.social.chat_ui.last_cycled_whisper_prefix = None;
            let screen = &mut shell.screens_mut()[screen_idx];
            screen.clear_edit(edit_id);
            let _ = screen.blur_edit();
        }
        Err(err) => {
            world.social.chat_ui.status_banner = Some(chat::ChatUiState::format_error(err));
            shell.screens_mut()[screen_idx].set_edit_text(edit_id, &raw_text);
        }
    }
    Vec::new()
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

pub const LEGACY_DYNAMIC_PASSWORD_HASH: u32 = 0xedfa_442b;
const SCRIPT_DYN_PW_CONFIRM: &str = "host:dyn_pw_confirm";
const SCRIPT_DYN_PW_RESEND: &str = "host:dyn_pw_resend";
const SCRIPT_DYN_PW_CANCEL: &str = "host:dyn_pw_cancel";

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

struct InputSnapshot {
    stack_effectively_empty: bool,
    had_modal: bool,
    had_focused_edit: bool,
    chat_edit_was_focused: bool,
    chat_edit_was_composing: bool,
    lock_op_ext_was_open_with_preedit: bool,
    protect_modal_was_open_with_preedit: bool,
    get_string_was_open_with_preedit: bool,
    is_fresh_enter: bool,
    fresh_escape: bool,
    prev_cursor: PointI,
    modifiers: jx2_app::input::Modifiers,
    lock_op_ext_edit_ids: [Option<WidgetId>; 3],
    protect_edit_ids: [Option<WidgetId>; 2],
    get_string_edit_id: Option<WidgetId>,
}

#[derive(Default)]
struct PendingInput {
    trade_invite: Option<u32>,
    stall_inspect: Option<u32>,
    toggle_stall_manage: bool,
    mouse_shortcut_cmds: Vec<ScriptHostCommand>,
}

struct LeftClick {
    logical: (f32, f32),
    pointer: PointI,
    initial_topmost_hit_screen_hash: Option<u32>,
    over_map_button: bool,
}

impl ScreenHost {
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

    /// Returns the session-wide shared `NpcResRegistry`, loading it from `vfs` at most once.
    /// See docs/evidence/cosmetics-dds-spr-and-3d-ui-preview-contract.md §5.1.
    #[must_use]
    pub fn shared_npc_res(&self, vfs: &VirtualFileSystem) -> Arc<NpcResRegistry> {
        Arc::clone(
            self.shared_npc_res
                .get_or_init(|| Arc::new(NpcResRegistry::load_from_vfs(vfs).unwrap_or_default())),
        )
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

    pub fn set_world_bootstrap(&mut self, bootstrap: WorldBootstrap) {
        self.world_bootstrap = Some(bootstrap);
    }

    pub fn set_world_vfs(&mut self, vfs: Arc<Vfs>) {
        if let Some(world) = self.world.as_mut() {
            world.shortcut.shortcuts.bind_vfs(Arc::clone(&vfs));
            world.map.map_runtime.clear();
            world.sim.last_render_frame = None;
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

    pub fn can_open_ib_shop(&self) -> bool {
        self.world
            .as_ref()
            .is_some_and(|w| ib_shop::can_open_ib_shop(&self.shell, &w.sim.session))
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
        let mut ctx = make_parity_ctx(
            &mut self.shell,
            &mut world.sim.session,
            self.pak_source.as_ref(),
            vfs,
            self.audio.as_ref(),
            self.last_cursor,
            0,
        );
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
            .add_to_cart(&world.sim.session, sort, page, pos, buy_count)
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
            let mut ctx = make_parity_ctx(
                &mut self.shell,
                &mut world.sim.session,
                self.pak_source.as_ref(),
                vfs,
                self.audio.as_ref(),
                self.last_cursor,
                0,
            );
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

    pub fn attach_legacy_f5_assets(&mut self, archives: &[PakArchive]) {
        if let Some((_, assets)) = load_legacy_f5_assets(archives, None, None) {
            self.legacy_f5_assets = Some(assets);
        }
    }

    pub fn take_last_automation_outcome(&mut self) -> Option<AutomationOutcome> {
        self.world
            .as_mut()
            .and_then(|world| world.shortcut.last_automation_outcome.take())
    }

    pub fn overhead_display_options(&self) -> Option<&OverheadDisplayOptions> {
        self.world
            .as_ref()
            .map(|world| &world.sim.session.sim.overhead_options)
    }

    #[must_use]
    pub fn switch_assist_enabled(&self) -> bool {
        self.world.as_ref().is_some_and(|w| w.hud.switch_assist)
    }

    #[must_use]
    pub fn combat_stance_enabled(&self) -> bool {
        self.world.as_ref().is_some_and(|w| w.hud.combat_stance)
    }

    pub fn set_ui_common_ini_path(&mut self, path: PathBuf) {
        self.options.set_ui_common_ini_path(path.clone());
        if let Some(login) = self.login.as_mut() {
            login.screen.set_ui_common_path(path);
        }
    }

    #[must_use]
    pub fn is_in_world(&self) -> bool {
        self.world.is_some()
    }

    #[must_use]
    pub fn world_session(&self) -> Option<&GameSession> {
        self.world.as_ref().map(|world| &world.sim.session)
    }

    pub fn world_session_mut(&mut self) -> Option<&mut GameSession> {
        self.world.as_mut().map(|world| &mut world.sim.session)
    }

    pub fn set_compose_progress(&mut self, cur: i32, max: i32, label: &str) {
        let next = (max > 0 && cur > 0 && cur <= max).then(|| (cur, max, label.to_owned()));
        if let Some(world) = self.world.as_mut() {
            world.hud.compose_progress = next;
        }
        let view = self.world.as_ref().and_then(|w| {
            w.hud
                .compose_progress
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
        self.world.as_ref().map(|world| &world.sim.camera)
    }

    #[must_use]
    pub fn hovered_world_target(&self) -> Option<WorldHoverTarget> {
        self.world
            .as_ref()
            .and_then(|world| world.viewport.hovered_world_target)
    }

    #[must_use]
    pub fn world_map_runtime(&self) -> Option<&WorldMapRuntime> {
        self.world.as_ref().map(|world| &world.map.map_runtime)
    }

    #[must_use]
    pub fn world_search_catalog(&self) -> Option<&jx2_nav::WorldSearchCatalog> {
        self.world.as_ref().map(|world| &world.map.search_catalog)
    }

    #[must_use]
    pub fn map_links_section_count(&self) -> usize {
        self.world
            .as_ref()
            .map_or(0, |world| world.map.map_links_by_id.len())
    }

    #[must_use]
    pub fn last_render_frame(&self) -> Option<&RenderFrame> {
        self.world
            .as_ref()
            .and_then(|world| world.sim.last_render_frame.as_ref())
    }

    #[must_use]
    pub fn world_render_inputs(&self) -> Option<WorldRenderInputs<'_>> {
        let world = self.world.as_ref()?;
        let local_attacking = world
            .sim
            .session
            .sim
            .world
            .local_player
            .and_then(|key| world.sim.session.sim.world.get(key))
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
            map_generation: world.map.map_runtime.map_generation(),
            camera: &world.sim.camera,
            region_grid: world.map.map_runtime.region_grid(),
            render_frame: world.sim.last_render_frame.as_ref(),
            vfs: self.active_world_vfs(),
            sim: &world.sim.session.sim,
            local_pos_mps: local_player_visual_mps(&world.sim.session),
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
                world.sim.camera.set_viewport(size.width, size.height);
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
            .sim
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
            sync_sys_msg_centre_hud(s, &world.sim.sys_msg_centre);
        }
        true
    }

    fn handle_input_inner(
        &mut self,
        event: &InputEvent,
        now_ms: u32,
        metrics: &dyn TextMetrics,
        equip_requirements: Option<EquipRequirements>,
    ) -> ShellResult {
        let prev_cursor = self.last_cursor;
        let fresh_escape = matches!(
            event,
            InputEvent::KeyDown {
                code: KeyCode::Escape,
                is_repeat: false
            }
        );
        if let Some(result) = self.input_pre_shell(event, now_ms, metrics, fresh_escape) {
            return result;
        }
        let before = self.input_snapshot(event, prev_cursor, fresh_escape);
        if let Some(result) = self.intercept_dialog_keys(event, metrics, before.is_fresh_enter) {
            return result;
        }
        let modifiers = before.modifiers;
        let mut result = if let Some(world) = self.world.as_mut() {
            sync_world_camera_to_local_player(world);
            let mut shell_result = world.economy.controller.handle_input(
                &mut self.shell,
                &mut world.sim.session,
                &world.sim.router,
                &world.sim.camera,
                metrics,
                ItemScreenInput {
                    event,
                    modifiers,
                    cursor: self.last_cursor,
                    now_ms,
                    equip_requirements,
                },
            );
            self.apply_world_shell_result(&before, &mut shell_result);
            shell_result
        } else {
            let ui_event = match self.login_pre_shell(event, now_ms, modifiers) {
                Ok(event) => event,
                Err(result) => return result,
            };
            self.handle_login_input(event, now_ms, metrics, ui_event)
        };
        let mut pending = PendingInput::default();
        self.input_post_shell(event, now_ms, metrics, &before, &mut result, &mut pending);
        if let Some(world) = self.world.as_mut() {
            if let InputEvent::MouseDown {
                button: MouseButton::Left,
                logical,
            } = event
            {
                world.viewport.left_world_move_held = false;
                world.economy.storage_ui.pending_drag = None;
                if clear_pending_skill_drag(&mut self.shell, &mut world.social.skill_ui) {
                    result.redraw = true;
                }
                if world
                    .social
                    .chat_ui
                    .active_item_link_tooltip
                    .take()
                    .is_some()
                {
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
                    && crate::minimap::map_button_rect(&world.sim.session, self.shell.viewport())
                        .is_some_and(|rect| rect.contains(pointer));
                let left = LeftClick {
                    logical: *logical,
                    pointer,
                    initial_topmost_hit_screen_hash,
                    over_map_button,
                };
                if self.handle_map_and_skill_clicks(&before, &left, &mut result) {
                    return self.finish_handle_input(now_ms, before, result, pending);
                }
                if self.world.as_ref().is_some_and(|world| {
                    world.social.skill_ui.pending_drag.is_none()
                        && world.social.skill_ui.level_picker.is_none()
                }) {
                    let _handled =
                        self.input_social_skill_clicks(&mut result, now_ms, metrics, modifiers)
                            || self.input_storage_stall_clicks(&mut result)
                            || self.input_shop_f4_clicks(&mut result, now_ms, &mut pending)
                            || (!self.shell.has_modal()
                                && (self.handle_party_clicks(&mut result, &mut pending)
                                    || self.handle_trade_clicks(&mut result)
                                    || self.handle_guild_clicks(&mut result, now_ms)));
                }
                self.handle_bag_cell_click(&mut result);
                self.input_left_viewport(left, now_ms, metrics, &before, &mut result, &mut pending);
            } else {
                self.input_viewport(event, now_ms, metrics, &before, &mut result, &mut pending);
            }
        }
        self.finish_handle_input(now_ms, before, result, pending)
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
        self.poll_bishop_events(now_ms);
        self.poll_game_transport();

        if self.world.is_some() {
            self.tick_world_simulation_and_outbound(now_ms, |host, dt_ms| {
                host.tick_world_panel_and_hud_syncs(now_ms, dt_ms, metrics);
            });
        } else {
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
            if let Some(director) = self.audio.as_mut() {
                director.tick(Duration::from_millis(u64::from(audio_fallback_dt_ms)), None);
            }
        }

        if self.world_entry_loading {
            if self
                .world
                .as_ref()
                .is_some_and(|w| w.sim.session.sync_end_received())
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
            .economy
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
        world
            .economy
            .controller
            .set_f3_marriage_enabled(screen, enabled);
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
        b' ' => [0; 7],
        b'!' => [4, 4, 4, 4, 4, 0, 4],
        b'"' => [10, 10, 10, 0, 0, 0, 0],
        b'#' => [10, 10, 31, 10, 31, 10, 10],
        b'$' => [4, 15, 20, 14, 5, 30, 4],
        b'&' => [12, 18, 20, 8, 21, 18, 13],
        b'\'' => [4, 4, 8, 0, 0, 0, 0],
        b'(' => [2, 4, 8, 8, 8, 4, 2],
        b')' => [8, 4, 2, 2, 2, 4, 8],
        b',' => [0, 0, 0, 0, 0, 4, 8],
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
        b';' => [0, 4, 4, 0, 4, 4, 8],
        b'=' => [0, 0, 31, 0, 31, 0, 0],
        b'@' => [14, 17, 23, 21, 23, 16, 14],
        b'[' => [12, 8, 8, 8, 8, 8, 12],
        b'\\' => [16, 16, 8, 4, 2, 1, 1],
        b']' => [12, 4, 4, 4, 4, 4, 12],
        b'^' => [4, 10, 17, 0, 0, 0, 0],
        b'_' => [0, 0, 0, 0, 0, 0, 31],
        b'`' => [8, 4, 2, 0, 0, 0, 0],
        b'{' => [6, 8, 8, 16, 8, 8, 6],
        b'|' => [4, 4, 4, 4, 4, 4, 4],
        b'}' => [12, 2, 2, 1, 2, 2, 12],
        b'~' => [0, 0, 9, 22, 0, 0, 0],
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

    for code in 32u8..=126 {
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
            if !world.social.chat_ui.face_selector_open {
                close_screen_by_hash(shell, chat::LEGACY_FACE_SELECTOR_HASH);
            }
        }
        chat::ChatButtonAction::InteractiveApply { kind } => {
            let target_id = selected_other_player(world).map(|ent| ent.dw_id);
            if let Some(target_id) = target_id {
                world
                    .sim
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
                world.social.chat_ui.status_banner =
                    Some("Select a player target first.".to_owned());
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
        world.economy.storage_ui.selected_storage_item
    } else {
        world.economy.storage_ui.selected_bag_item
    };
    let Some(item_id) = selected else { return };
    let Some(p) = world
        .sim
        .session
        .inventory()
        .and_then(|i| i.item(item_id))
        .filter(|p| p.location.room == room && p.item.key.genre != 0)
    else {
        return;
    };
    let Some(qty) = p.item.quantity() else { return };
    let name = world
        .sim
        .session
        .item_catalog()
        .and_then(|c| c.get(p.item.key))
        .map(|t| t.name().to_owned())
        .unwrap_or_else(|| format!("Item #{item_id}"));
    if storage::open_separate_modal(
        shell,
        &mut world.economy.storage_ui.pending_separate,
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

fn close_shop_with_f4(shell: &mut DawnUiShell, world: &mut WorldItems) {
    let _ = close_screen_by_hash(shell, shop::LEGACY_SHOP_BUY_MODAL_HASH);
    let _ = close_screen_by_hash(shell, shop::SHOP_BUY_MODAL_HASH);
    let _ = close_screen_by_hash(shell, shop::LEGACY_SHOP_SELL_MODAL_HASH);
    let _ = close_screen_by_hash(shell, shop::SHOP_SELL_MODAL_HASH);
    let _ = close_screen_by_hash(shell, shop::LEGACY_SHOP_REPAIR_MODAL_HASH);
    let _ = close_screen_by_hash(shell, shop::SHOP_REPAIR_MODAL_HASH);
    let _ = close_screen_by_hash(shell, shop::LEGACY_SHOP_PANEL_HASH);
    let _ = close_screen_by_hash(shell, shop::SHOP_PANEL_HASH);
    if !world.sim.session.storage_panel_view().is_open {
        let _ = close_screen_by_hash(shell, LEGACY_F4_EXT_BAG_HASH);
        let _ = close_screen_by_hash(shell, F4_SORT_CONFIRM_MODAL_HASH);
        let _ = close_screen_by_hash(shell, LEGACY_PROMPT_HASH);
        let _ = item_protection::close_f4_protection_ui(shell, &mut world.economy.protect_ui);
        item_protection::close_item_lock_op_modal(shell, &mut world.economy.lock_op_ext_ui);
        let _ = close_screen_by_hash(shell, LEGACY_F4_INVENTORY_HASH);
        let _ = close_screen_by_hash(shell, F4_INVENTORY_HASH);
    }
    world.sim.session.close_shop_local();
    world.economy.shop_ui.reset_closed();
}

fn submit_get_string_input(shell: &mut DawnUiShell, world: &mut WorldItems) -> bool {
    let Some((screen_idx, edit_id)) = npc_dialog_panel::get_string_edit_id(shell) else {
        return false;
    };
    let raw_text = shell.screens()[screen_idx].edit_value(edit_id).to_owned();
    let ok = match world.sim.session.common_input_view() {
        Some(CommonInputView::StringPrompt { .. }) => world
            .sim
            .session
            .submit_common_input_string(&raw_text)
            .is_ok(),
        Some(CommonInputView::NumberPrompt { .. }) => raw_text
            .trim()
            .parse::<i32>()
            .ok()
            .is_some_and(|val| world.sim.session.submit_common_input_number(val).is_ok()),
        None => false,
    };
    if ok {
        world.sim.last_common_input_prompt = None;
        let _ = close_screen_by_hash(shell, npc_dialog_panel::LEGACY_GET_STRING_HASH);
        let _ = close_screen_by_hash(shell, npc_dialog_panel::GET_STRING_HASH);
    }
    ok
}

fn local_player_mps(session: &GameSession) -> Option<WorldMpsCoord> {
    let key = session.sim.world.local_player?;
    let entity = session.sim.world.get(key)?;
    entity.region_slot?;
    Some(entity.mps_pos())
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

fn on_legacy_f3_opened(world: &mut WorldItems, screen: &mut OpenScreen) {
    sync_f3_secondary_tab_gating(world, Some(screen));
    if !world.sim.session.is_master_prentice_enabled() {
        world.sim.session.request_master_prentice_sync();
    }
    world.economy.controller.set_f3_tab(screen, 0);
}

fn sync_f3_secondary_tab_gating(world: &mut WorldItems, mut screen: Option<&mut OpenScreen>) {
    let mp_epoch = world.sim.session.master_prentice_epoch();
    if world.sim.session.has_master_prentice_sync()
        || world.hud.last_master_prentice_epoch != mp_epoch
    {
        let mp_enabled = world.sim.session.is_master_prentice_enabled();
        world
            .economy
            .controller
            .set_f3_master_prentice_enabled(screen.as_deref_mut(), mp_enabled);
        world.hud.last_master_prentice_epoch = mp_epoch;
    }
    let rel_epoch = world.sim.session.friend_relation_epoch();
    if world.sim.session.has_friend_relation_sync()
        || world.hud.last_friend_relation_epoch != rel_epoch
    {
        let marriage_enabled = world.sim.session.marriage_info().is_some();
        world
            .economy
            .controller
            .set_f3_marriage_enabled(screen, marriage_enabled);
        world.hud.last_friend_relation_epoch = rel_epoch;
    }
}

#[cfg(test)]
mod tests;
