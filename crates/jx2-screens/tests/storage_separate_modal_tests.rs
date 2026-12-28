#[allow(dead_code)]
mod economy_legacy_common;

use economy_legacy_common::{
    click_point_no_tick, click_widget, enter_legacy_economy_world, feed_world_s2c, legacy_data_dir,
    press_key, wait_for_c2s, LegacyEconomyHarness,
};
use jx2_app::keycodes::KeyCode;
use jx2_item::{ROOM_BAG, ROOM_STORAGE};
use jx2_protocol::{
    ClientPacket, ItemGridCoord, S2cItemCountSync, S2cItemSync, S2cOpenStoreBoxSync, ServerPacket,
};
use jx2_screens::host::LEGACY_STORAGE_PANEL_HASH;
use jx2_ui::{render::FontMetrics, WidgetFlags, LEGACY_F4_EXT_BAG_HASH, LEGACY_F4_INVENTORY_HASH};
use std::time::Duration;

const STORAGE_SEPARATE_MODAL_HASH: u32 = 0x4A58_3518;
const LEGACY_HELPER_HASH: u32 = 0xba19_49a7;

impl LegacyEconomyHarness {
    fn sync_item(&mut self, id: u32, genre: u8, qty: u16, room: u8, x: u8, y: u8) {
        let mut pkt = S2cItemSync::new(id, genre, 250, 250, 1, 0, ItemGridCoord::new(room, x, y));
        pkt.cur_durability = qty;
        feed_world_s2c(&mut self.host, &ServerPacket::ItemSync(Box::new(pkt)));
    }

    fn open_storage(&mut self) {
        feed_world_s2c(
            &mut self.host,
            &ServerPacket::OpenStoreBoxSync(S2cOpenStoreBoxSync { box_state: 2 }),
        );
        self.now_ms += 16;
        self.host.tick(self.now_ms);
        assert!(self.open(LEGACY_STORAGE_PANEL_HASH));
    }

    fn open(&self, hash: u32) -> bool {
        self.host.shell().screens().iter().any(|s| s.hash == hash)
    }

    fn button(&mut self, hash: u32, name: &str) {
        click_widget(
            &mut self.host,
            hash,
            name,
            &mut self.now_ms,
            &FontMetrics::new(&self.fonts),
        );
    }

    fn click(&mut self, x: i32, y: i32) {
        click_point_no_tick(
            &mut self.host,
            x,
            y,
            &mut self.now_ms,
            &FontMetrics::new(&self.fonts),
        );
        self.host.tick(self.now_ms);
    }

    fn select_first_row(&mut self, hash: u32, col: i32) {
        let s = self
            .host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == hash)
            .unwrap();
        let grid = s
            .tree
            .widget(s.tree.find("ItemBox").unwrap())
            .unwrap()
            .absolute;
        self.click(grid.x + col * grid.width / 5 + 15, grid.y + 15);
    }

    fn modal_click(&mut self, x: i32, y: i32) {
        let s = self
            .host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == STORAGE_SEPARATE_MODAL_HASH)
            .expect("split modal");
        let root = s.tree.widget(s.root).unwrap().absolute;
        self.click(root.x + x, root.y + y);
    }

    fn assert_count(&mut self, expected: &str) {
        assert!(self.open(STORAGE_SEPARATE_MODAL_HASH));
        let draw = self
            .host
            .draw_list(self.now_ms, &FontMetrics::new(&self.fonts));
        assert!(
            draw.texts().any(|t| t.text.as_ref() == expected),
            "missing {expected}"
        );
    }

    fn confirm(&mut self, room: u8, x: u8, y: u8, count: u16) {
        self.modal_click(75, 116);
        assert!(!self.open(STORAGE_SEPARATE_MODAL_HASH));
        let packet = wait_for_c2s(&mut self.host, &self.c2s_rx, &mut self.now_ms, |p| {
            matches!(p, ClientPacket::SeparateItem(_))
        });
        let Some(ClientPacket::SeparateItem(split)) = packet else {
            panic!("missing C2S 0x40")
        };
        assert_eq!(split.source, ItemGridCoord::new(room, x, y));
        assert_eq!(split.split_count, count);
    }

    fn assert_no_packets(&self) {
        assert!(matches!(
            self.c2s_rx.recv_timeout(Duration::from_millis(100)),
            Err(std::sync::mpsc::RecvTimeoutError::Timeout)
        ));
    }
}

#[test]
fn storage_btn_separate_opens_modal_and_confirms_c2s_0x40() {
    let Some(dir) = legacy_data_dir() else { return };
    let mut h = enter_legacy_economy_world(&dir);
    h.sync_item(7001, 2, 5, ROOM_STORAGE, 0, 0);
    h.open_storage();
    h.select_first_row(LEGACY_STORAGE_PANEL_HASH, 0);
    h.button(LEGACY_STORAGE_PANEL_HASH, "BtnSeparate");
    h.assert_count("Split: 1");
    h.modal_click(244, 80);
    h.modal_click(244, 80);
    h.assert_count("Split: 3");
    h.confirm(ROOM_STORAGE, 0, 0, 3);
    h.button(LEGACY_STORAGE_PANEL_HASH, "BtnSeparate");
    h.assert_count("Split: 1");
    h.modal_click(200, 116);
    assert!(!h.open(STORAGE_SEPARATE_MODAL_HASH));
    h.assert_no_packets();
}

#[test]
fn f4_and_ext_bag_separate_item_splits_with_storage_closed() {
    let Some(dir) = legacy_data_dir() else { return };
    let mut h = enter_legacy_economy_world(&dir);
    h.sync_item(7002, 2, 6, ROOM_BAG, 0, 0);
    h.sync_item(7003, 0, 1, ROOM_BAG, 1, 0);
    h.sync_item(7004, 2, 4, ROOM_BAG, 4, 6);
    press_key(
        &mut h.host,
        KeyCode::F4,
        &mut h.now_ms,
        &FontMetrics::new(&h.fonts),
    );
    h.select_first_row(LEGACY_F4_INVENTORY_HASH, 1);
    h.button(LEGACY_F4_INVENTORY_HASH, "BtnSeparateItem");
    assert!(!h.open(STORAGE_SEPARATE_MODAL_HASH));
    h.select_first_row(LEGACY_F4_INVENTORY_HASH, 0);
    h.button(LEGACY_F4_INVENTORY_HASH, "BtnSeparateItem");
    h.modal_click(244, 80);
    h.assert_count("Split: 2");
    h.confirm(ROOM_BAG, 0, 0, 2);
    feed_world_s2c(
        &mut h.host,
        &ServerPacket::ItemCountSync(S2cItemCountSync::new(7002, 4)),
    );
    h.button(LEGACY_F4_INVENTORY_HASH, "BtnExBag");
    h.select_first_row(LEGACY_F4_EXT_BAG_HASH, 4);
    h.button(LEGACY_F4_EXT_BAG_HASH, "BtnSeparateItem");
    h.assert_count("Split: 1");
    h.confirm(ROOM_BAG, 4, 6, 1);
}

#[test]
fn storage_btn_help_opens_help_and_btn_sort_out_stays_disabled() {
    let Some(dir) = legacy_data_dir() else { return };
    let mut h = enter_legacy_economy_world(&dir);
    h.open_storage();
    let s = h
        .host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_STORAGE_PANEL_HASH)
        .unwrap();
    assert!(s
        .tree
        .widget(s.tree.find("BtnSortOut").unwrap())
        .unwrap()
        .flags
        .contains(WidgetFlags::DISABLED));
    h.c2s_rx.try_iter().for_each(drop);
    h.button(LEGACY_STORAGE_PANEL_HASH, "BtnSortOut");
    h.assert_no_packets();
    assert!(!h.open(LEGACY_HELPER_HASH));
    h.button(LEGACY_STORAGE_PANEL_HASH, "BtnHelp");
    assert!(h.open(LEGACY_HELPER_HASH));
}
