use crate::error::UiError;
use crate::event::{MouseButton, UiAction, UiEvent};
use crate::geometry::PointI;
use crate::layout::LayoutDoc;
use crate::tree::WidgetFlags;
use crate::widgets::MemoryClipboard;

use super::{DawnUiShell, LayoutLoader, ScreenLayer, ShellResult};

fn doc(hash: u32) -> LayoutDoc {
    crate::parse_layout(b"[Main]\nLeft=0\nTop=0\nWidth=100\nHeight=80\n", hash)
}

fn shell_with(hashes: &[u32]) -> DawnUiShell {
    let docs = hashes.iter().map(|hash| doc(*hash)).collect();
    DawnUiShell::new(
        LayoutLoader::from_docs(docs),
        (800, 600),
        Box::new(MemoryClipboard::default()),
    )
}

fn order(shell: &DawnUiShell) -> Vec<u32> {
    shell.screens.iter().map(|screen| screen.hash).collect()
}

#[test]
fn move_to_top_never_splits_two_modals() {
    let mut shell = shell_with(&[0xA1, 0xB2, 0xC3, 0xD4]);
    assert!(shell.open(0xA1));
    assert!(shell.open(0xB2));
    assert!(shell.open_modal(0xC3));
    assert!(shell.open_modal(0xD4));
    assert_eq!(order(&shell), vec![0xA1, 0xB2, 0xC3, 0xD4]);

    let moved = shell.move_to_top(0);
    assert_eq!(moved, 1);
    assert_eq!(
        order(&shell),
        vec![0xB2, 0xA1, 0xC3, 0xD4],
        "non-modal A chỉ được lên đỉnh phân đoạn, không chui vào giữa 2 modal"
    );
    // Modal giữ nguyên thứ tự trong nhóm modal.
    assert_eq!(shell.move_to_top(2), 2);
    assert_eq!(order(&shell), vec![0xB2, 0xA1, 0xC3, 0xD4]);
}

#[test]
fn move_to_top_reorders_non_modal_above_modal() {
    let mut shell = shell_with(&[0xA1, 0xB2, 0xC3]);
    assert!(shell.open_modal(0xC3));
    assert!(shell.open(0xA1));
    assert!(shell.open(0xB2));
    assert_eq!(order(&shell), vec![0xC3, 0xA1, 0xB2]);
    let moved = shell.move_to_top(1);
    assert_eq!(moved, 2);
    assert_eq!(order(&shell), vec![0xC3, 0xB2, 0xA1]);
}

#[test]
fn hud_layer_stays_strictly_below_normal_and_modal() {
    let mut shell = shell_with(&[0x01, 0x02, 0xA1, 0xC3]);
    assert!(shell.open(0xA1));
    assert!(shell.open_modal(0xC3));
    assert!(shell.open_in_layer(0x01, ScreenLayer::Hud, false).is_ok());
    assert!(shell.open_in_layer(0x02, ScreenLayer::Hud, false).is_ok());
    assert_eq!(order(&shell), vec![0x01, 0x02, 0xA1, 0xC3]);
    assert_eq!(shell.screens()[0].layer, ScreenLayer::Hud);
    assert!(!shell.screens()[0].modal);
    assert_eq!(shell.screens()[2].layer, ScreenLayer::Normal);
    assert!(!shell.screens()[2].modal);
    assert_eq!(shell.screens()[3].layer, ScreenLayer::Modal);
    assert!(shell.screens()[3].modal);

    assert_eq!(shell.move_to_top(0), 1);
    assert_eq!(order(&shell), vec![0x02, 0x01, 0xA1, 0xC3]);
    assert_eq!(shell.move_to_top(1), 1);
    assert_eq!(order(&shell), vec![0x02, 0x01, 0xA1, 0xC3]);
}

#[test]
fn open_in_layer_relocates_without_duplicating_and_errors_on_missing() {
    let mut shell = shell_with(&[0x01, 0x02, 0xA1]);
    assert!(matches!(
        shell.open_in_layer(0xDEAD_BEEF, ScreenLayer::Hud, false),
        Err(UiError::EntryNotFound { hash: 0xDEAD_BEEF })
    ));
    assert!(shell.open_in_layer(0x01, ScreenLayer::Hud, false).is_ok());
    assert!(shell.open_in_layer(0x02, ScreenLayer::Hud, false).is_ok());
    assert!(shell.open(0xA1));
    assert_eq!(order(&shell), vec![0x01, 0x02, 0xA1]);

    // Re-opening a HUD relocates it within the HUD prefix, still below Normal.
    assert!(shell.open_in_layer(0x01, ScreenLayer::Hud, false).is_ok());
    assert_eq!(order(&shell), vec![0x02, 0x01, 0xA1]);

    // Promoting HUD -> Normal moves it above the HUD prefix.
    assert!(shell.open_in_layer(0x02, ScreenLayer::Normal, true).is_ok());
    assert_eq!(order(&shell), vec![0x01, 0xA1, 0x02]);
    assert_eq!(shell.screens()[2].layer, ScreenLayer::Normal);
    assert!(shell.screens()[2].closable);

    // Moving Normal -> Hud relocates it strictly into the HUD prefix.
    assert!(shell.open_in_layer(0x02, ScreenLayer::Hud, false).is_ok());
    assert_eq!(order(&shell), vec![0x01, 0x02, 0xA1]);
    assert_eq!(shell.screens()[1].layer, ScreenLayer::Hud);
    assert!(!shell.screens()[1].modal);
    assert!(!shell.screens()[1].closable);
}

#[test]
fn set_sfx_sink_routes_button_hover_and_click() {
    use std::cell::RefCell;
    use std::rc::Rc;

    use crate::audio::{RecordingSfx, SfxName, SfxSink};

    struct SharedRecordingSfx(Rc<RefCell<RecordingSfx>>);
    impl SfxSink for SharedRecordingSfx {
        fn play(&mut self, name: &SfxName) {
            self.0.borrow_mut().play(name);
        }
    }

    let layout = crate::parse_layout(
        b"[Main]\nLeft=0\nTop=0\nWidth=200\nHeight=120\n\
          [OkBtn]\n._WndType=WndButton\n._Parent=Main\nLeft=10\nTop=10\nWidth=80\nHeight=30\n",
        0x5150,
    );
    let mut shell = DawnUiShell::new(
        LayoutLoader::from_docs(vec![layout]),
        (800, 600),
        Box::new(MemoryClipboard::default()),
    );
    let recorded = Rc::new(RefCell::new(RecordingSfx::default()));
    shell.set_sfx_sink(Box::new(SharedRecordingSfx(Rc::clone(&recorded))));
    assert!(shell.open(0x5150));

    let pos = PointI::new(30, 20);
    shell.handle(&UiEvent::MouseMove { pos }, 10);
    shell.handle(
        &UiEvent::MouseDown {
            pos,
            button: MouseButton::Left,
        },
        20,
    );
    shell.handle(
        &UiEvent::MouseUp {
            pos,
            button: MouseButton::Left,
        },
        30,
    );

    assert_eq!(recorded.borrow().hovers(), 1);
    assert_eq!(recorded.borrow().clicks(), 1);
}

#[test]
fn route_actions_toggles_registered_pages_on_page_changed() {
    let layout = crate::parse_layout(
        b"[Main]\nWidth=200\nHeight=120\n\
          [Tabs]\n._WndType=WndPageSet\n._Parent=Main\nWidth=200\nHeight=100\n\
          [P0]\n._WndType=WndPage\n._Parent=Tabs\nWidth=200\nHeight=100\n\
          [P1]\n._WndType=WndPage\n._Parent=Tabs\nWidth=200\nHeight=100\n",
        0x5151,
    );
    let mut shell = DawnUiShell::new(
        LayoutLoader::from_docs(vec![layout]),
        (800, 600),
        Box::new(MemoryClipboard::default()),
    );
    assert!(shell.open(0x5151));
    let p0 = shell.screens()[0].tree.find("P0").unwrap();
    let p1 = shell.screens()[0].tree.find("P1").unwrap();
    assert!(!shell.screens()[0]
        .tree
        .widget(p0)
        .unwrap()
        .flags
        .contains(WidgetFlags::HIDDEN));
    assert!(shell.screens()[0]
        .tree
        .widget(p1)
        .unwrap()
        .flags
        .contains(WidgetFlags::HIDDEN));

    let mut res = ShellResult {
        actions: vec![UiAction::PageChanged(1)],
        ..ShellResult::default()
    };
    shell.route_actions(&mut res);
    assert!(res.redraw);
    assert!(shell.screens()[0]
        .tree
        .widget(p0)
        .unwrap()
        .flags
        .contains(WidgetFlags::HIDDEN));
    assert!(!shell.screens()[0]
        .tree
        .widget(p1)
        .unwrap()
        .flags
        .contains(WidgetFlags::HIDDEN));
}
