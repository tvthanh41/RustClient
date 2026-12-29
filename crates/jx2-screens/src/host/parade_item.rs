//! Parade / inspect other player's equipment UI (`KUiParadeItem`, `C2S 0x3a`) (`FEAT-23`).

use std::cell::RefCell;
use std::rc::Rc;

use jx2_app::{GameSession, GameSessionParityExt};
use jx2_item::ROOM_PARADE_EQUIP;
use jx2_protocol::C2sViewEquip;
use jx2_ui::render::PakSpriteSource;
use jx2_ui::widgets::TextMetrics;
use jx2_ui::{parse_layout, LayoutDoc, OpenScreen, RawValue, UiAction, WidgetFlags, WndClass};
use jx2_vfs::PakArchive;
use jx2_world::NpcKind;

use super::ui_helpers::set_text_prop;
use crate::host::ui_helpers::prepare_legacy_parity_doc;
use crate::host::{ParityModuleCtx, ParityScreenModule};
use crate::minimap::{set_widget_button, strip_missing_sprites};
use crate::script_bridge::OpenTarget;

pub const LEGACY_PARADE_ITEM_HASH: u32 = 0x6900_0935; // \ui\第三版\看对方玩家装备.ini
pub(crate) const PARADE_ITEM_PANEL_HASH: u32 = 0x4A58_3703;

const SCRIPT_PARADE_CLOSE: &str = "__jx2_parade_close()";
const SCRIPT_PARADE_REQUEST: &str = "__jx2_parade_request()";
const SCRIPT_PARADE_NEXT_TARGET: &str = "__jx2_parade_next_target()";
const SCRIPT_PARADE_TURN_LEFT: &str = "__jx2_parade_turn_left()";
const SCRIPT_PARADE_TURN_RIGHT: &str = "__jx2_parade_turn_right()";

const PARADE_ITEM_PANEL_INI: &[u8] = b"\
[MainHead]\n._WndType=WndWindow\nLeft=160\nTop=60\nWidth=380\nHeight=450\n\
[Title]\n._WndType=WndText\n._Parent=MainHead\nLeft=16\nTop=10\nWidth=240\nHeight=22\nFont=14\nColor=255,232,160\n$Text=PARADE EQUIP\n\
[Close]\n._WndType=WndLabeledBtn\n._Parent=MainHead\nLeft=310\nTop=8\nWidth=56\nHeight=24\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Close\n\
[BtnNextTarget]\n._WndType=WndLabeledBtn\n._Parent=MainHead\nLeft=16\nTop=412\nWidth=140\nHeight=26\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Next Player\n\
[BtnInspect]\n._WndType=WndLabeledBtn\n._Parent=MainHead\nLeft=170\nTop=412\nWidth=140\nHeight=26\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=View Equip\n";

// Real `0x6900_0935` maps 19 main slots (`WndWindow` in INI) + 5 underwear slots (`obj_24..obj_28`).
const PARADE_EQUIP_SLOTS: &[(usize, &str)] = &[
    (0, "head"),
    (1, "body"),
    (2, "weapon"),
    (3, "foot"),
    (4, "ring1"),
    (5, "ring2"),
    (6, "headgear"),
    (7, "cloth"),
    (8, "pants"),
    (9, "book"),
    (10, "horse"),
    (11, "great_book"),
    (17, "cape"),
    (18, "badge"),
    (19, "shoe"),
    (20, "tokens"),
    (21, "ornament_cap"),
    (22, "ornament_cloth"),
    (23, "ornament_foot"),
    (24, "obj_24"),
    (25, "obj_25"),
    (26, "obj_26"),
    (27, "obj_27"),
    (28, "obj_28"),
];

// `0x6900_0935` omits `._WndType` on these label sections, so DawnUI defaults them to `WndWindow`.
const PARADE_TEXT_FIELDS: &[&str] = &[
    "Name",
    "Level",
    "Reputation",
    "Faction",
    "MateName",
    "WinRate",
    "PKValue",
    "WorldRank",
    "Title",
];

#[derive(Debug, Default)]
pub(crate) struct ParadeItemUiState {
    target_npc_id: Option<u32>,
    preview_yaw_step: u8,
    status_banner: Option<String>,
}

impl ParadeItemUiState {
    fn is_own_screen_hash(hash: u32) -> bool {
        matches!(hash, LEGACY_PARADE_ITEM_HASH | PARADE_ITEM_PANEL_HASH)
    }

    fn close_screens(&self, shell: &mut jx2_ui::DawnUiShell) {
        let ids: Vec<_> = shell
            .screens()
            .iter()
            .filter(|s| Self::is_own_screen_hash(s.hash))
            .map(|s| s.id)
            .collect();
        for id in ids {
            let _ = shell.close(id);
        }
    }

    fn remote_player_ids(session: &GameSession) -> Vec<u32> {
        let local_key = session.sim.world.local_player;
        let mut ids: Vec<u32> = session
            .sim
            .world
            .active_entities()
            .into_iter()
            .filter_map(|(key, entity)| {
                (Some(key) != local_key && entity.kind == NpcKind::Player).then_some(entity.dw_id)
            })
            .collect();
        ids.sort_unstable();
        ids
    }

    fn selected_remote_player_id(session: &GameSession) -> Option<u32> {
        let world = &session.sim.world;
        let selected = world.selected_entity()?;
        if Some(selected) == world.local_player {
            return None;
        }
        world
            .get(selected)
            .filter(|entity| entity.kind == NpcKind::Player && entity.dw_id > 0)
            .map(|entity| entity.dw_id)
    }

    fn resolve_target_npc_id(&self, session: &GameSession) -> Option<u32> {
        Self::selected_remote_player_id(session).or_else(|| self.target_npc_id.filter(|id| *id > 0))
    }

    fn bind_parade_widgets(
        &self,
        screen: &mut OpenScreen,
        pak_source: Option<&Rc<RefCell<PakSpriteSource>>>,
    ) {
        for close_name in ["Close", "BtnClose", "btnClose"] {
            if screen.tree.find(close_name).is_some() {
                set_widget_button(screen, close_name, Some(SCRIPT_PARADE_CLOSE));
            }
        }
        if screen.tree.find("BtnInspect").is_some() {
            set_widget_button(screen, "BtnInspect", Some(SCRIPT_PARADE_REQUEST));
        }
        if screen.tree.find("BtnNextTarget").is_some() {
            set_widget_button(screen, "BtnNextTarget", Some(SCRIPT_PARADE_NEXT_TARGET));
        }
        if screen.tree.find("eft").is_some() {
            set_widget_button(screen, "eft", Some(SCRIPT_PARADE_TURN_LEFT));
        }
        if screen.tree.find("left").is_some() {
            set_widget_button(screen, "left", Some(SCRIPT_PARADE_TURN_RIGHT));
        }
        for &(_, slot_name) in PARADE_EQUIP_SLOTS {
            if let Some(id) = screen.tree.find(slot_name) {
                if let Some(w) = screen.tree.widget_mut(id) {
                    w.class = WndClass::WndObjectBox;
                    w.flags.insert(WidgetFlags::INTERACTIVE);
                    w.flags.remove(WidgetFlags::DUMMY);
                }
            }
        }
        for &field in PARADE_TEXT_FIELDS {
            if let Some(id) = screen.tree.find(field) {
                if let Some(w) = screen.tree.widget_mut(id) {
                    w.class = WndClass::WndText;
                }
            }
        }
        strip_missing_sprites(screen, |hash| {
            crate::host::sprite_exists_in_pak(pak_source, hash)
        });
    }

    fn sync_target_labels(&self, screen: &mut OpenScreen, session: &GameSession) {
        let target_id = self.resolve_target_npc_id(session);
        let entity = target_id.and_then(|dw_id| {
            session
                .sim
                .world
                .get_by_dw_id(dw_id)
                .and_then(|key| session.sim.world.get(key))
        });
        let name = entity.map_or("-", |e| e.name.as_str());
        let level = entity.map_or_else(|| "-".to_owned(), |e| e.level.to_string());
        let rep = entity.map_or_else(|| "0".to_owned(), |e| e.reputation.to_string());
        set_text_prop(screen, "Name", name);
        set_text_prop(screen, "Level", &level);
        set_text_prop(screen, "Reputation", &rep);
        if let Some(id) = screen.tree.find("RoleImg") {
            if let Some(w) = screen.tree.widget_mut(id) {
                w.props.insert(
                    "_PreviewYaw",
                    RawValue::text(self.preview_yaw_step.to_string()),
                );
            }
        }
        if let Some(id) = screen.tree.find("Title") {
            if let Some(w) = screen.tree.widget_mut(id) {
                w.props.insert(
                    "$Tip",
                    RawValue::text(self.status_banner.as_deref().unwrap_or("")),
                );
            }
        }
    }

    /// Populates real `0x6900_0935` `WndObjectBox` slots with `.spr` icons and `$Tip` names from `ROOM_PARADE_EQUIP`.
    fn sync_equip_slots(
        &self,
        screen: &mut OpenScreen,
        session: &GameSession,
        pak_source: Option<&Rc<RefCell<PakSpriteSource>>>,
    ) {
        let view = session
            .inventory()
            .and_then(|inv| inv.room_view(ROOM_PARADE_EQUIP));
        for &(slot_idx, slot_name) in PARADE_EQUIP_SLOTS {
            let Some(slot_id) = screen.tree.find(slot_name) else {
                continue;
            };
            let placed = view
                .as_ref()
                .and_then(|v| v.cells.get(slot_idx).copied().flatten());
            let Some(w) = screen.tree.widget_mut(slot_id) else {
                continue;
            };
            let Some(placed) = placed else {
                w.props.insert("Image", RawValue::text(""));
                w.props.insert("$Tip", RawValue::text(""));
                continue;
            };
            let template = session.item_catalog().and_then(|c| c.get(placed.item.key));
            let name = template
                .map(|t| t.name().to_owned())
                .unwrap_or_else(|| format!("Item #{}", placed.item.id));
            w.props.insert("$Tip", RawValue::text(name));
            // `WndObjectBox` renders `Image` via `is_sprite_class`; skip missing PAK sprites to avoid magenta quads.
            if let Some(path) = template
                .and_then(|t| t.resource_path())
                .filter(|p| !p.is_empty())
                .filter(|p| crate::host::sprite_exists_in_pak(pak_source, jx2_vfs::hash_bytes(p)))
            {
                w.props.insert("Image", RawValue::raw(path.to_vec()));
                w.props.insert("Strentch", RawValue::text("1"));
            } else {
                w.props.insert("Image", RawValue::text(""));
            }
        }
    }
}

impl ParityScreenModule for ParadeItemUiState {
    fn default_layouts(&self, docs: &mut Vec<LayoutDoc>) {
        docs.push(parse_layout(PARADE_ITEM_PANEL_INI, PARADE_ITEM_PANEL_HASH));
    }

    fn load_layouts(&self, archives: &[PakArchive], docs: &mut Vec<LayoutDoc>) {
        if let Some(archive) = archives
            .iter()
            .find(|pak| pak.contains_hash(LEGACY_PARADE_ITEM_HASH))
        {
            if let Ok(doc) = jx2_ui::load_layout_from_pak(archive, LEGACY_PARADE_ITEM_HASH) {
                docs.push(prepare_legacy_parity_doc(&doc, LEGACY_PARADE_ITEM_HASH));
            }
        }
    }

    fn bind_widgets(
        &self,
        screen: &mut OpenScreen,
        pak_source: Option<&Rc<RefCell<PakSpriteSource>>>,
    ) {
        if Self::is_own_screen_hash(screen.hash) {
            self.bind_parade_widgets(screen, pak_source);
        }
    }

    fn hides_party_hud(&self, screen: &OpenScreen) -> bool {
        Self::is_own_screen_hash(screen.hash)
    }

    fn handle_open_target(
        &mut self,
        target: OpenTarget,
        raw_target: &str,
        ctx: &mut ParityModuleCtx<'_>,
    ) -> bool {
        if target != OpenTarget::ParadeItem {
            return false;
        }
        let explicit_id = raw_target.trim().parse::<u32>().ok().filter(|&id| id > 0);
        if ctx
            .shell
            .screens()
            .iter()
            .any(|s| Self::is_own_screen_hash(s.hash))
        {
            if let Some(new_id) = explicit_id.filter(|&id| self.target_npc_id != Some(id)) {
                self.target_npc_id = Some(new_id);
                ctx.session.send_view_equip(C2sViewEquip {
                    target_npc_id: new_id,
                });
                self.status_banner = Some(format!("Requested ViewEquip #{new_id} (C2S 0x3a)"));
                if let Some(screen) = ctx
                    .shell
                    .screens_mut()
                    .iter_mut()
                    .find(|s| Self::is_own_screen_hash(s.hash))
                {
                    self.sync_target_labels(screen, ctx.session);
                    self.sync_equip_slots(screen, ctx.session, ctx.pak_source);
                }
                return true;
            }
            self.close_screens(ctx.shell);
            return true;
        }
        let Some(target_npc_id) =
            explicit_id.or_else(|| Self::selected_remote_player_id(ctx.session))
        else {
            self.target_npc_id = None;
            self.status_banner = Some("Select a nearby player first".to_owned());
            return true;
        };
        self.target_npc_id = Some(target_npc_id);
        ctx.session.send_view_equip(C2sViewEquip { target_npc_id });
        self.status_banner = Some(format!("Requested ViewEquip #{target_npc_id} (C2S 0x3a)"));
        if let Some(open_hash) = crate::host::open_preferred_world_screen(
            ctx.shell,
            ctx.pak_source,
            ctx.audio,
            LEGACY_PARADE_ITEM_HASH,
            PARADE_ITEM_PANEL_HASH,
            false,
        ) {
            if let Some(screen) = ctx
                .shell
                .screens_mut()
                .iter_mut()
                .find(|s| s.hash == open_hash)
            {
                self.bind_parade_widgets(screen, ctx.pak_source);
                self.sync_target_labels(screen, ctx.session);
                self.sync_equip_slots(screen, ctx.session, ctx.pak_source);
            }
        }
        true
    }

    fn handle_ui_action(&mut self, action: &UiAction, ctx: &mut ParityModuleCtx<'_>) -> bool {
        let UiAction::RunScript(script) = action else {
            return false;
        };
        match script.as_str() {
            SCRIPT_PARADE_CLOSE => {
                self.close_screens(ctx.shell);
                true
            }
            SCRIPT_PARADE_TURN_LEFT => {
                self.preview_yaw_step = self.preview_yaw_step.wrapping_sub(1) % 8;
                for screen in ctx
                    .shell
                    .screens_mut()
                    .iter_mut()
                    .filter(|s| Self::is_own_screen_hash(s.hash))
                {
                    if let Some(id) = screen.tree.find("RoleImg") {
                        if let Some(w) = screen.tree.widget_mut(id) {
                            w.props.insert(
                                "_PreviewYaw",
                                RawValue::text(self.preview_yaw_step.to_string()),
                            );
                        }
                    }
                }
                true
            }
            SCRIPT_PARADE_TURN_RIGHT => {
                self.preview_yaw_step = self.preview_yaw_step.wrapping_add(1) % 8;
                for screen in ctx
                    .shell
                    .screens_mut()
                    .iter_mut()
                    .filter(|s| Self::is_own_screen_hash(s.hash))
                {
                    if let Some(id) = screen.tree.find("RoleImg") {
                        if let Some(w) = screen.tree.widget_mut(id) {
                            w.props.insert(
                                "_PreviewYaw",
                                RawValue::text(self.preview_yaw_step.to_string()),
                            );
                        }
                    }
                }
                true
            }
            SCRIPT_PARADE_NEXT_TARGET => {
                let ids = Self::remote_player_ids(ctx.session);
                if !ids.is_empty() {
                    let next = self
                        .target_npc_id
                        .and_then(|cur| ids.iter().position(|&id| id == cur))
                        .map_or(0, |idx| (idx + 1) % ids.len());
                    self.target_npc_id = Some(ids[next]);
                }
                true
            }
            SCRIPT_PARADE_REQUEST => {
                if let Some(target_npc_id) = self.resolve_target_npc_id(ctx.session) {
                    self.target_npc_id = Some(target_npc_id);
                    ctx.session.send_view_equip(C2sViewEquip { target_npc_id });
                    self.status_banner =
                        Some(format!("Requested ViewEquip #{target_npc_id} (C2S 0x3a)"));
                } else {
                    self.status_banner = Some("No target player selected".to_owned());
                }
                true
            }
            _ => false,
        }
    }

    fn tick(&mut self, ctx: &mut ParityModuleCtx<'_>, _metrics: &dyn TextMetrics) {
        if let Some(screen) = ctx
            .shell
            .screens_mut()
            .iter_mut()
            .find(|s| Self::is_own_screen_hash(s.hash))
        {
            self.sync_target_labels(screen, ctx.session);
            self.sync_equip_slots(screen, ctx.session, ctx.pak_source);
        }
    }

    fn reset(&mut self) {
        self.target_npc_id = None;
        self.preview_yaw_step = 0;
        self.status_banner = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jx2_protocol::{
        ClientPacket, ItemGridCoord, ProtocolDispatcher, S2cItemSync, ServerPacket,
    };
    use jx2_ui::widgets::{FixedMetrics, MemoryClipboard};
    use jx2_ui::{DawnUiShell, DrawList, LayoutLoader, PointI};
    use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
    use jx2_world::{WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};
    use std::path::PathBuf;
    use std::sync::Arc;

    #[test]
    fn handle_open_target_resends_view_equip_for_new_explicit_target_without_closing() {
        let client_path = PathBuf::from(r"D:\Games\Volam\Client-2021-Offline-Original");
        if !client_path.is_dir() {
            return;
        }
        let data_dir = client_path.join("data");
        let mut vfs = VirtualFileSystem::new(&client_path, FindFileMode::PakFirst);
        for pak_name in ["update_c.pak"]
            .into_iter()
            .chain(NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied())
        {
            let archive = PakArchive::open(data_dir.join(pak_name)).expect("open pak");
            vfs.add_package(archive);
        }
        let vfs = Arc::new(vfs);
        let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation");
        let mut session = GameSession::new(sim);
        let mut state = ParadeItemUiState::default();
        let mut docs = Vec::new();
        state.default_layouts(&mut docs);
        let mut shell = DawnUiShell::new(
            LayoutLoader::from_docs(docs),
            (800, 600),
            Box::new(MemoryClipboard::default()),
        );
        let mut ctx = ParityModuleCtx {
            shell: &mut shell,
            session: &mut session,
            pak_source: None,
            vfs: Some(&vfs),
            audio: None,
            last_cursor: PointI::default(),
            now_ms: 10,
        };

        assert!(state.handle_open_target(OpenTarget::ParadeItem, "9002", &mut ctx));
        assert!(ctx
            .shell
            .screens()
            .iter()
            .any(|s| s.hash == PARADE_ITEM_PANEL_HASH));
        let pkts1 = ctx.session.drain_outbound_packets();
        assert!(pkts1
            .iter()
            .any(|p| matches!(p, ClientPacket::ViewEquip(v) if v.target_npc_id == 9002)));

        // Calling handle_open_target with a different explicit target ID stays open and re-sends ViewEquip.
        assert!(state.handle_open_target(OpenTarget::ParadeItem, "9005", &mut ctx));
        assert!(ctx
            .shell
            .screens()
            .iter()
            .any(|s| s.hash == PARADE_ITEM_PANEL_HASH));
        let pkts2 = ctx.session.drain_outbound_packets();
        assert!(pkts2
            .iter()
            .any(|p| matches!(p, ClientPacket::ViewEquip(v) if v.target_npc_id == 9005)));

        // Calling without a new target toggles the screen closed.
        assert!(state.handle_open_target(OpenTarget::ParadeItem, "paradeitem", &mut ctx));
        assert!(!ctx
            .shell
            .screens()
            .iter()
            .any(|s| s.hash == PARADE_ITEM_PANEL_HASH));
    }

    #[test]
    fn real_pak_parade_item_binds_equip_slots_and_emits_zero_overlay() {
        let data_dir = PathBuf::from(r"D:\Games\Volam\Client-2021-Offline-Original\data");
        if !data_dir.is_dir() {
            return;
        }
        let pak_source =
            crate::host::open_legacy_sprite_source(&data_dir).expect("open_legacy_sprite_source");
        let client_path = data_dir
            .parent()
            .expect("client root directory")
            .to_path_buf();
        let mut vfs = VirtualFileSystem::new(&client_path, FindFileMode::PakFirst);
        for pak_name in ["update_c.pak"]
            .into_iter()
            .chain(NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied())
        {
            let archive = PakArchive::open(data_dir.join(pak_name)).expect("open pak");
            vfs.add_package(archive);
        }
        let vfs = Arc::new(vfs);
        let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation");
        let mut session = GameSession::new(sim);
        session
            .configure_items(&vfs, &jx2_item::default_profile_rooms(), &[])
            .expect("configure_items");

        let mut key = None;
        for particular in 1..=200u16 {
            let candidate = jx2_item::ItemKey {
                genre: 0,
                detail: 103,
                particular,
            };
            if session
                .item_catalog()
                .and_then(|c| c.get(candidate))
                .is_some()
            {
                key = Some(candidate);
                break;
            }
        }
        let key = key.expect("head template in catalog");
        let bytes = ProtocolDispatcher::new()
            .encode_s2c(&ServerPacket::ItemSync(Box::new(S2cItemSync::new(
                9101,
                key.genre,
                key.detail,
                key.particular,
                1,
                0,
                ItemGridCoord::new(ROOM_PARADE_EQUIP, 0, 0),
            ))))
            .expect("encode ItemSync");
        assert!(session.feed_network_frame(&bytes));

        let mut state = ParadeItemUiState::default();
        let mut docs = Vec::new();
        state.default_layouts(&mut docs);
        if let Some(source) = &pak_source {
            state.load_layouts(source.borrow().archives(), &mut docs);
        }
        let mut shell = DawnUiShell::new(
            LayoutLoader::from_docs(docs),
            (800, 600),
            Box::new(MemoryClipboard::default()),
        );
        if let Some(source) = &pak_source {
            shell.set_sprite_dimensions(Box::new(Rc::clone(source)));
        }
        let mut ctx = ParityModuleCtx {
            shell: &mut shell,
            session: &mut session,
            pak_source: pak_source.as_ref(),
            vfs: Some(&vfs),
            audio: None,
            last_cursor: PointI::default(),
            now_ms: 10,
        };

        assert!(state.handle_open_target(OpenTarget::ParadeItem, "9002", &mut ctx));
        let metrics = FixedMetrics { per_char: 7 };
        state.tick(&mut ctx, &metrics);

        let screen = ctx
            .shell
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_PARADE_ITEM_HASH)
            .expect("0x6900_0935 screen open");
        let head = screen
            .tree
            .widget(screen.tree.find("head").expect("head widget"))
            .expect("head widget data");
        assert_eq!(head.class, WndClass::WndObjectBox);
        let head_tip = head.props.get_text("$Tip").unwrap_or_default();
        assert!(!head_tip.is_empty(), "head $Tip must be populated");
        let expected_image_in_pak = ctx
            .session
            .item_catalog()
            .and_then(|c| c.get(key))
            .and_then(|t| t.resource_path())
            .filter(|p| !p.is_empty())
            .is_some_and(|p| {
                crate::host::sprite_exists_in_pak(pak_source.as_ref(), jx2_vfs::hash_bytes(p))
            });
        if expected_image_in_pak {
            assert!(
                !head.props.get_bytes("Image").unwrap_or_default().is_empty(),
                "head Image must be populated when sprite exists in PAK"
            );
        }
        let body = screen
            .tree
            .widget(screen.tree.find("body").expect("body widget"))
            .expect("body widget data");
        assert_eq!(body.props.get_text("$Tip").as_deref(), Some(""));
        let name = screen
            .tree
            .widget(screen.tree.find("Name").expect("Name widget"))
            .expect("Name widget data");
        assert_eq!(name.class, WndClass::WndText);
        assert!(screen.tree.find("RoleImg").is_some());

        let mut overlay = DrawList::default();
        state.draw_screen_overlay(
            screen,
            &mut overlay,
            (800, 600),
            ctx.session,
            PointI::default(),
            &metrics,
        );
        assert_eq!(overlay.quads().count(), 0);
        assert_eq!(overlay.texts().count(), 0);
    }
}
