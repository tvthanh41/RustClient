#[allow(dead_code)]
mod economy_legacy_common;

use economy_legacy_common::{
    click_widget, enter_legacy_economy_world, legacy_data_dir, wait_for_c2s,
};
use jx2_protocol::{ClientPacket, ProtocolDispatcher};
use jx2_screens::host::LEGACY_ANTI_PLUG_HASH;
use jx2_ui::{render::FontMetrics, tree::WidgetFlags};

#[test]
fn anti_plug_select_radio_and_qure_sends_c2s_0x49_and_closes() {
    let Some(data_dir) = legacy_data_dir() else {
        return;
    };
    let mut h = enter_legacy_economy_world(&data_dir);
    let metrics = FontMetrics::new(&h.fonts);
    h.host.open_anti_plug(0x0122, 0x3344);
    let hash = LEGACY_ANTI_PLUG_HASH;
    assert!(h.host.shell().screens().iter().any(|s| s.hash == hash));
    click_widget(&mut h.host, hash, "Qure", &mut h.now_ms, &metrics);
    assert!(h.host.shell().screens().iter().any(|s| s.hash == hash));
    assert!(!h
        .c2s_rx
        .try_iter()
        .any(|p| matches!(p, ClientPacket::C2sGamePlugAnti { .. })));
    for choice in [3, 5, 3] {
        click_widget(
            &mut h.host,
            hash,
            &format!("Select{choice}"),
            &mut h.now_ms,
            &metrics,
        );
        let screen = h
            .host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == hash)
            .unwrap();
        for index in 1..=8 {
            let id = screen.tree.find(&format!("Select{index}")).unwrap();
            assert_eq!(
                screen
                    .tree
                    .widget(id)
                    .unwrap()
                    .flags
                    .contains(WidgetFlags::CHECKED),
                index == choice
            );
        }
    }
    click_widget(&mut h.host, hash, "Qure", &mut h.now_ms, &metrics);
    let packet = wait_for_c2s(&mut h.host, &h.c2s_rx, &mut h.now_ms, |p| {
        matches!(p, ClientPacket::C2sGamePlugAnti { .. })
    })
    .expect("AntiPlug answer");
    assert!(matches!(
        packet,
        ClientPacket::C2sGamePlugAnti {
            param0: 0x0122,
            answer_index: 3,
            param2: 0x3344
        }
    ));
    assert_eq!(
        ProtocolDispatcher::new().encode_c2s(&packet).unwrap().len(),
        8
    );
    assert!(!h.host.shell().screens().iter().any(|s| s.hash == hash));
}
