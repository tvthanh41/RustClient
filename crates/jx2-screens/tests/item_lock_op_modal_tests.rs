use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;

use jx2_app::input::{InputEvent, MouseButton};
use jx2_app::keycodes::KeyCode;
use jx2_app::GameSession;
use jx2_protocol::{C2sItemLockOp, ClientPacket};
use jx2_screens::host::{open_legacy_sprite_source, world_item_layouts, ScreenHost};
use jx2_ui::widgets::{FixedMetrics, MemoryClipboard};
use jx2_ui::{
    compose_legacy_f3_layout, load_layout_from_pak, prepare_legacy_f4_layout, DawnUiShell,
    LayoutLoader, WidgetFlags, LEGACY_F3_EQUIP_HASH, LEGACY_F3_FRAME_HASH,
    LEGACY_F4_INVENTORY_HASH, LEGACY_F4_LOCK_OP_HASH,
};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const VIEWPORT: (u32, u32) = (800, 600);

const F4_LOCK_OP_EXT_MODAL_HASH: u32 = 0x4A58_3527;
const OLD: &str = "InputOldProtectPassword";
const PW: &str = "InputProtectPassword";
const CONFIRM: &str = "InputProtectConfirm";
const METRICS: FixedMetrics = FixedMetrics { per_char: 7 };

fn open_real_paks() -> Vec<PakArchive> {
    let data_dir = Path::new(REAL_CLIENT_DIR).join("data");
    ["update_c.pak", "shiina.pak", "ui.pak"]
        .iter()
        .filter_map(|name| PakArchive::open(data_dir.join(name)).ok())
        .collect()
}

fn load_pak_layout(paks: &[PakArchive], hash: u32) -> jx2_ui::LayoutDoc {
    paks.iter()
        .find(|pak| pak.contains_hash(hash))
        .and_then(|pak| load_layout_from_pak(pak, hash).ok())
        .unwrap_or_else(|| panic!("missing legacy layout 0x{hash:08x}"))
}

fn real_vfs() -> Arc<VirtualFileSystem> {
    let client_path = Path::new(REAL_CLIENT_DIR);
    let data_dir = client_path.join("data");
    let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
    for pak_name in ["update_c.pak"]
        .into_iter()
        .chain(NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied())
    {
        let archive = PakArchive::open(data_dir.join(pak_name))
            .unwrap_or_else(|e| panic!("cannot open {pak_name}: {e}"));
        vfs.add_package(archive);
    }
    Arc::new(vfs)
}

struct Fixture {
    host: ScreenHost,
    now: u32,
}

impl Fixture {
    fn new(key: KeyCode) -> Self {
        let vfs = real_vfs();
        let data_dir = Path::new(REAL_CLIENT_DIR).join("data");
        let paks = open_real_paks();

        let frame = load_pak_layout(&paks, LEGACY_F3_FRAME_HASH);
        let equip = load_pak_layout(&paks, LEGACY_F3_EQUIP_HASH);

        let mut docs = world_item_layouts();
        docs.push(compose_legacy_f3_layout(&frame, &equip, [None; 4]));
        docs.push(prepare_legacy_f4_layout(&load_pak_layout(
            &paks,
            LEGACY_F4_INVENTORY_HASH,
        )));
        docs.push(load_pak_layout(&paks, LEGACY_F4_LOCK_OP_HASH));
        let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation init");
        let session = GameSession::new(sim);
        let pak_source = open_legacy_sprite_source(&data_dir)
            .expect("open_legacy_sprite_source")
            .expect("pak sprite source");

        let mut shell = DawnUiShell::new(
            LayoutLoader::from_docs(docs),
            (VIEWPORT.0 as i32, VIEWPORT.1 as i32),
            Box::new(MemoryClipboard::default()),
        );
        shell.set_sprite_dimensions(Box::new(Rc::clone(&pak_source)));

        let mut host = ScreenHost::new(VIEWPORT, shell);
        host.attach_world_items(session, &vfs, None)
            .expect("attach_world_items");
        host.set_world_vfs(Arc::clone(&vfs));

        let session = host.world_session_mut().unwrap();
        assert!(session.feed_network_frame(&[0x32, 0x2b, 0, 0, 1, 0]));
        assert_eq!(session.item_protection_enabled(), Some(true));
        let mut f = Self { host, now: 0 };
        f.key(key);
        f
    }

    fn event(&mut self, event: InputEvent) {
        self.now += 10;
        let result = self.host.handle_input(&event, self.now, &METRICS);
        assert!(!result
            .actions
            .iter()
            .any(|action| matches!(action, jx2_ui::UiAction::TextCommitted { .. })));
    }

    fn key(&mut self, code: KeyCode) {
        self.event(InputEvent::KeyDown {
            code,
            is_repeat: false,
        });
    }

    fn type_text(&mut self, text: &str) {
        for c in text.chars() {
            self.event(InputEvent::CharReceived(c));
        }
    }

    fn open(&self, hash: u32) -> bool {
        self.host.shell().screens().iter().any(|s| s.hash == hash)
    }

    fn widget(&self, hash: u32, name: &str) -> (WidgetFlags, jx2_ui::PointI) {
        let screen = self
            .host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == hash)
            .unwrap_or_else(|| panic!("missing screen {hash:x} for {name}"));
        let w = screen.tree.widget(screen.tree.find(name).unwrap()).unwrap();
        (w.flags, w.absolute.center())
    }

    fn click(&mut self, hash: u32, name: &str) {
        let p = self.widget(hash, name).1;
        let logical = (p.x as f32, p.y as f32);
        self.event(InputEvent::MouseMove {
            logical,
            physical: (p.x.into(), p.y.into()),
        });
        self.event(InputEvent::MouseDown {
            button: MouseButton::Left,
            logical,
        });
        self.event(InputEvent::MouseUp {
            button: MouseButton::Left,
            logical,
        });
    }

    fn modal(&mut self, name: &str) {
        self.click(F4_LOCK_OP_EXT_MODAL_HASH, name);
    }

    fn fields(&self, visible: [bool; 3]) {
        for (name, shown) in [OLD, PW, CONFIRM].into_iter().zip(visible) {
            assert_eq!(
                !self
                    .widget(F4_LOCK_OP_EXT_MODAL_HASH, name)
                    .0
                    .contains(WidgetFlags::HIDDEN),
                shown,
                "{name}"
            );
        }
    }

    fn packets(&mut self) -> Vec<C2sItemLockOp> {
        self.host
            .world_session_mut()
            .unwrap()
            .drain_outbound_packets()
            .into_iter()
            .filter_map(|p| match p {
                ClientPacket::ItemLockOp(pkt) => Some(*pkt),
                _ => None,
            })
            .collect()
    }

    fn submitted(&mut self, op: u8) -> C2sItemLockOp {
        assert!(!self.open(F4_LOCK_OP_EXT_MODAL_HASH));
        let mut packets = self.packets();
        assert_eq!(packets.len(), 1);
        let pkt = packets.pop().unwrap();
        assert_eq!(pkt.operation, op);
        pkt
    }
}

#[test]
fn f4_password_change_validates_mismatch_and_submits_op_0x02() {
    let mut f = Fixture::new(KeyCode::F4);
    f.click(LEGACY_F4_INVENTORY_HASH, "BtnPassword");
    f.fields([true; 3]);
    f.type_text("temp");
    f.key(KeyCode::Escape);
    assert!(!f.open(F4_LOCK_OP_EXT_MODAL_HASH));
    assert!(f.packets().is_empty());
    f.click(LEGACY_F4_INVENTORY_HASH, "BtnPassword");
    f.type_text("old1");
    f.modal(PW);
    f.type_text("new2");
    f.modal(CONFIRM);
    f.type_text("bad");
    f.modal("BtnOK");
    assert!(f.open(F4_LOCK_OP_EXT_MODAL_HASH));
    assert!(f
        .host
        .draw_list(f.now, &METRICS)
        .texts()
        .any(|t| t.text.as_ref() == "Passwords do not match"));
    assert!(f.packets().is_empty());
    f.modal(CONFIRM);
    for _ in 0..3 {
        f.key(KeyCode::Backspace);
    }
    f.type_text("new2");
    f.key(KeyCode::Enter);
    let p = f.submitted(C2sItemLockOp::OP_CHANGE_PASSWORD);
    assert_eq!(&p.field_a[..32], b"120BC18F0FEDEB6D40768C19C8C5EA47");
    assert_eq!(&p.field_b[..32], b"82F2EC5F5ED4DFED2B55C68496D7BAC4");
}

#[test]
fn f3_force_unlock_and_item_unlocking_submit_ops_0x03_and_0x04() {
    let mut f = Fixture::new(KeyCode::F3);
    for name in ["BtnForceUnlock", "BtnItemUnlocking"] {
        assert!(!f
            .widget(LEGACY_F3_FRAME_HASH, name)
            .0
            .intersects(WidgetFlags::HIDDEN | WidgetFlags::DISABLED));
    }
    f.click(LEGACY_F3_FRAME_HASH, "BtnForceUnlock");
    f.fields([false; 3]);
    f.modal("BtnCancel");
    assert!(!f.open(F4_LOCK_OP_EXT_MODAL_HASH));
    assert!(f.packets().is_empty());
    f.click(LEGACY_F3_FRAME_HASH, "BtnForceUnlock");
    f.modal("BtnOK");
    f.submitted(C2sItemLockOp::OP_FORCE_UNLOCK_START);
    f.click(LEGACY_F3_FRAME_HASH, "BtnItemUnlocking");
    f.key(KeyCode::Enter);
    f.submitted(C2sItemLockOp::OP_FORCE_UNLOCK_CANCEL);
}

#[test]
fn f4_lock_op_confirm_unlock_submits_op_0x0b_and_deferred_buttons_stay_disabled() {
    let mut f = Fixture::new(KeyCode::F4);
    f.click(LEGACY_F4_INVENTORY_HASH, "BtnLock");
    assert!(f
        .host
        .draw_list(f.now, &METRICS)
        .texts()
        .any(|t| t.text.as_ref() == "Protection on"));
    f.click(LEGACY_F4_LOCK_OP_HASH, "BtnUnlock");
    assert!(!f.open(LEGACY_F4_LOCK_OP_HASH));
    assert!(f.open(0x4A58_3526));
    assert!(!f.open(F4_LOCK_OP_EXT_MODAL_HASH));
    f.key(KeyCode::Escape);
    f.click(LEGACY_F4_INVENTORY_HASH, "BtnLock");
    f.click(LEGACY_F4_LOCK_OP_HASH, "BtnClose");
    assert!(!f.open(LEGACY_F4_LOCK_OP_HASH));
    assert!(f.packets().is_empty());
    f.click(LEGACY_F4_INVENTORY_HASH, "BtnLock");
    for name in ["BtnLock", "BtnViewLockItem"] {
        assert!(f
            .widget(LEGACY_F4_LOCK_OP_HASH, name)
            .0
            .contains(WidgetFlags::DISABLED));
    }
    assert!(!f
        .widget(LEGACY_F4_LOCK_OP_HASH, "BtnConfirmUnlock")
        .0
        .contains(WidgetFlags::DISABLED));
    f.click(LEGACY_F4_LOCK_OP_HASH, "BtnViewLockItem");
    assert!(f.packets().is_empty());
    f.click(LEGACY_F4_LOCK_OP_HASH, "BtnConfirmUnlock");
    assert!(!f.open(LEGACY_F4_LOCK_OP_HASH));
    f.fields([false, true, false]);
    f.modal("BtnOK");
    assert!(f.open(F4_LOCK_OP_EXT_MODAL_HASH));
    assert!(f.packets().is_empty());
    f.modal(PW);
    f.type_text("pw123");
    f.event(InputEvent::ImePreedit("a".into(), Some((1, 1))));
    f.key(KeyCode::Enter);
    assert!(f.open(F4_LOCK_OP_EXT_MODAL_HASH));
    assert!(f.packets().is_empty());
    f.event(InputEvent::ImePreedit(String::new(), None));
    f.modal("BtnOK");
    let p = f.submitted(C2sItemLockOp::OP_CONFIRM_ITEM_UNLOCK);
    assert_eq!(&p.field_a[..32], b"8FC83302C44FCB68B793CECA1D376996");
}
