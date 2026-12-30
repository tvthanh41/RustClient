use super::*;

pub(super) const F4_SORT_CONFIRM_MODAL_HASH: u32 = 0x4A58_3525;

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

pub(super) fn item_equipment_slots() -> Vec<EquipmentSlot> {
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

#[derive(Clone)]
pub(super) struct LegacyF5Assets {
    frame: LayoutDoc,
    jump: Option<LayoutDoc>,
    branches: HashMap<u32, LayoutDoc>,
    live_skill: Option<LayoutDoc>,
    book: Option<LayoutDoc>,
    pub(super) skill_tree_popup: Option<LayoutDoc>,
    pub(super) select_skill_level: Option<LayoutDoc>,
}

pub(super) fn load_optional_layout(archives: &[PakArchive], hash: u32) -> Option<LayoutDoc> {
    let archive = archives.iter().find(|pak| pak.contains_hash(hash))?;
    let doc = load_layout_from_pak(archive, hash).ok()?;
    (!doc.sections.is_empty()).then_some(doc)
}

pub(super) fn load_legacy_f5_assets(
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

pub(super) fn load_legacy_world_layouts(
    archives: &[PakArchive],
) -> (Vec<LayoutDoc>, Option<LegacyF5Assets>) {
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

pub(super) fn sprite_exists_in_pak(
    pak_source: Option<&Rc<RefCell<PakSpriteSource>>>,
    hash: u32,
) -> bool {
    let Some(source) = pak_source else {
        return true;
    };
    source
        .borrow()
        .archives()
        .iter()
        .any(|pak| pak.contains_hash(hash))
}

pub(super) fn bind_legacy_world_screen(
    screen: &mut OpenScreen,
    pak_source: Option<&Rc<RefCell<PakSpriteSource>>>,
) {
    bind_legacy_f3_widgets(screen, |hash| sprite_exists_in_pak(pak_source, hash));
    bind_legacy_f4_widgets(screen);
    let native_f5_frame_width = if screen.hash == skill_screen::LEGACY_F5_FRAME_HASH {
        screen
            .tree
            .widget(screen.root)
            .and_then(jx2_ui::widgets::image_spec)
            .filter(|spec| !spec.stretch)
            .and_then(|spec| pak_source?.borrow_mut().canvas_size(spec.key.hash))
            .map(|(width, _)| width)
            .filter(|&width| width > 0)
    } else {
        None
    };
    skill_screen::bind_legacy_f5_widgets(
        screen,
        |hash| sprite_exists_in_pak(pak_source, hash),
        native_f5_frame_width,
    );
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

pub(super) fn open_preferred_world_screen(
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

pub(super) fn ensure_persistent_hud_open(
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

pub(super) fn open_storage_lock_modal(
    shell: &mut DawnUiShell,
    world: &mut WorldItems,
    pak_source: Option<&Rc<RefCell<PakSpriteSource>>>,
    audio: Option<&WorldAudioDirector>,
) {
    world.economy.storage_ui.modal_status_banner = None;
    let storage_view = world.sim.session.storage_panel_view();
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

pub(super) fn ensure_quickbar_open(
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

pub(super) fn should_hide_party_hud(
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

pub(super) fn has_legacy_minimap_ui(shell: &DawnUiShell) -> bool {
    shell.screens().iter().any(|s| {
        s.hash == crate::minimap::LEGACY_MINIMAP_HASH
            || s.hash == crate::world_map::LEGACY_REGIONAL_MAP_HASH
    })
}

pub(super) fn sync_legacy_minimap_visibility(shell: &mut DawnUiShell) {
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

pub(super) fn open_legacy_regional_map(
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
        world.map.world_map.set_open(true);
        sync_legacy_minimap_visibility(shell);
        result.opened = Some(crate::world_map::LEGACY_REGIONAL_MAP_HASH);
    }
}

pub(super) fn close_legacy_regional_map(
    shell: &mut DawnUiShell,
    world: &mut WorldItems,
    result: &mut ShellResult,
) -> bool {
    world.map.minimap_ctrl.reset_pan();
    if close_screen_by_hash(shell, crate::world_map::LEGACY_REGIONAL_MAP_HASH) {
        world.map.world_map.set_open(false);
        sync_legacy_minimap_visibility(shell);
        result.closed = Some(crate::world_map::LEGACY_REGIONAL_MAP_HASH);
        true
    } else {
        false
    }
}

pub(super) fn open_legacy_input_pos(
    shell: &mut DawnUiShell,
    world: &mut WorldItems,
    pak_source: Option<&Rc<RefCell<PakSpriteSource>>>,
    map_id: u16,
    result: &mut ShellResult,
) {
    if shell.open_full(LEGACY_INPUT_POS_HASH, true, true) {
        world.map.input_pos_modal.open_for_map(map_id);
        world.map.minimap_ctrl.des_pos_input_open = true;
        if let Some(screen) = shell
            .screens_mut()
            .iter_mut()
            .find(|s| s.hash == LEGACY_INPUT_POS_HASH)
        {
            bind_legacy_world_screen(screen, pak_source);
            crate::world_map::sync_input_pos_widgets(screen, &world.map.input_pos_modal);
        }
        result.opened = Some(LEGACY_INPUT_POS_HASH);
    }
}

pub(super) fn close_legacy_input_pos(
    shell: &mut DawnUiShell,
    world: &mut WorldItems,
    result: &mut ShellResult,
) {
    if close_screen_by_hash(shell, LEGACY_INPUT_POS_HASH) {
        world.map.input_pos_modal.close();
        world.map.minimap_ctrl.des_pos_input_open = false;
        result.closed = Some(LEGACY_INPUT_POS_HASH);
    }
}

pub(super) fn open_legacy_world_map(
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

pub(super) fn open_legacy_book_appendix(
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

pub(super) fn sync_legacy_f5_route_layout(
    shell: &mut DawnUiShell,
    world: &mut WorldItems,
    assets: Option<&LegacyF5Assets>,
    pak_source: Option<&Rc<RefCell<PakSpriteSource>>>,
) {
    let Some(assets) = assets else {
        return;
    };
    let route = world
        .sim
        .session
        .sim
        .world
        .local_equip_context()
        .map(|ctx| ctx.route)
        .unwrap_or(0);
    if world.social.skill_ui.active_f5_route == Some(route) {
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
    world.social.skill_ui.active_f5_route = Some(route);
    if shell.reload_open_screen(skill_screen::LEGACY_F5_FRAME_HASH) {
        let _ = clear_pending_skill_drag(shell, &mut world.social.skill_ui);
        let _ = close_skill_level_picker(shell, &mut world.social.skill_ui);
        if let Some(screen) = shell
            .screens_mut()
            .iter_mut()
            .find(|s| s.hash == skill_screen::LEGACY_F5_FRAME_HASH)
        {
            bind_legacy_world_screen(screen, pak_source);
            let active_tab = world.social.skill_ui.active_tab;
            skill_screen::set_f5_tab(&mut world.social.skill_ui, screen, active_tab);
        }
    }
}

pub(super) fn close_screen_by_hash(shell: &mut DawnUiShell, hash: u32) -> bool {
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
