//! Quét **bất biến trên toàn bộ dữ liệu thật** `ui.pak` (Task-10-12).
//!
//! Vì sao cần lớp test này: các bug B1/B2a/B7c của Task-10-12 chỉ lộ ra trên **một vài**
//! section thật (56 nút `Width=0`, các cửa sổ `Jigsaw2`, 11 thanh cuộn có nút `_Btn`).
//! Test dựng fixture tay không bao giờ chạm tới các hình dạng dữ liệu đó. Ở đây ta
//! duyệt **toàn bộ 221 layout** và khẳng định bất biến; chỉ cần một section vi phạm là
//! test đỏ, kèm hash + tên widget.

mod common;

use common::{open_ui_pak, CLIENT_DATA_DIR};
use jx2_ui::render::PakSpriteSource;
use jx2_ui::{
    load_all_layouts_from_pak, LayoutDoc, PointI, UiTree, WidgetFlags, WidgetId, WndClass,
};
use std::path::Path;

/// Toàn bộ layout thật + nguồn kích thước `.spr` dùng chung.
fn real_layouts() -> Option<(Vec<LayoutDoc>, PakSpriteSource)> {
    let pak = open_ui_pak()?;
    let layouts = load_all_layouts_from_pak(&pak);
    let dimensions = PakSpriteSource::from_data_dir(Path::new(CLIENT_DATA_DIR)).ok()?;
    Some((layouts, dimensions))
}

/// Dựng cây như production: điền kích thước tự nhiên → layout → toạ độ tuyệt đối.
fn build_tree(doc: &LayoutDoc, dimensions: &mut PakSpriteSource) -> Option<UiTree> {
    let mut tree = UiTree::from_layout(doc);
    let root = tree.root()?;
    tree.resolve_natural_sizes(dimensions);
    let natural = tree.widget(root)?.local;
    tree.set_local_rect(root, natural);
    tree.apply_layout(jx2_ui::LayoutViewport::new(1280, 720));
    Some(tree)
}

/// Chỉ chạy bước **điền kích thước tự nhiên** (B1), không qua `apply_layout`.
///
/// Tách riêng để bất biến B1 không bị lẫn với lỗi engine `LayOut_Type=Dock` (B8) — B8
/// ghi đè `local` sau đó nên không thể quy cho bước điền kích thước.
fn resolve_only_tree(doc: &LayoutDoc, dimensions: &mut PakSpriteSource) -> UiTree {
    let mut tree = UiTree::from_layout(doc);
    tree.resolve_natural_sizes(dimensions);
    tree
}

/// B1: mọi widget **tương tác có `Image=` và khai báo `Width=0`/`Height=0`** phải có
/// diện tích bấm thật sau khi đồng bộ kích thước tự nhiên (khớp `KWndImage::Init` điền
/// `m_Width`/`m_Height` trên CPU).
///
/// Phạm vi: bỏ qua widget nằm trong một tổ tiên bị layout thu về 0 kích thước — đó là
/// lỗi **B8** (engine `LayOut_Type=Dock` chưa đo con theo nội dung), không phải B1;
/// `Task-10-13` theo dõi riêng. Ghi nhận số lượng để không "quên" B8.
#[test]
fn every_zero_axis_button_gets_a_real_hit_area() {
    let Some((layouts, mut dimensions)) = real_layouts() else {
        return;
    };
    let mut checked = 0usize;
    let mut collapsed = 0usize;
    let mut failures = Vec::new();
    for doc in &layouts {
        let Some(tree) = build_tree(doc, &mut dimensions) else {
            continue;
        };
        for section in &doc.sections {
            let has_image = section
                .get_bytes("Image")
                .is_some_and(|path| !path.is_empty());
            let zero_axis = section.get_i32("Width").unwrap_or(0) <= 0
                || section.get_i32("Height").unwrap_or(0) <= 0;
            let interactive = jx2_ui::widgets::registry::is_interactive_class(&section.class);
            if !has_image || !zero_axis || !interactive {
                continue;
            }
            let Some(id) = tree.find(&section.name) else {
                continue;
            };
            let Some(widget) = tree.widget(id) else {
                continue;
            };
            if ancestor_collapsed(&tree, id) {
                collapsed += 1;
                continue;
            }
            checked += 1;
            let area = widget.local.width > 0 && widget.local.height > 0;
            let hittable = tree.hit_test(widget.absolute.center()).is_some();
            if !area || !hittable {
                failures.push(format!(
                    "0x{:08X} [{}] {:?} local={:?}",
                    doc.hash, section.name, section.class, widget.local
                ));
            }
        }
    }
    println!("B1 cohort: {checked} kiểm tra, {collapsed} nằm trong container bị thu về 0 (B8)");
    assert!(
        checked > 20,
        "phải kiểm tra được nhiều nút thật, nhận {checked}"
    );
    assert!(
        failures.is_empty(),
        "{} nút khai báo 0 trục vẫn không bấm được: {:#?}",
        failures.len(),
        failures
    );
}

/// Một tổ tiên (không tính chính nó) đang có kích thước 0 ⇒ layout đã thu cả nhánh về 0.
fn ancestor_collapsed(tree: &UiTree, id: WidgetId) -> bool {
    let mut current = tree.widget(id).and_then(|widget| widget.parent);
    while let Some(parent) = current {
        let Some(widget) = tree.widget(parent) else {
            return true;
        };
        if widget.local.width <= 0 || widget.local.height <= 0 {
            return true;
        }
        current = widget.parent;
    }
    false
}

/// B2a: mọi cửa sổ gốc `Moveable=1` (gồm các cửa sổ `Jigsaw2`) phải bắt đầu kéo được
/// khi nhấn lên vùng nền không có control.
#[test]
fn every_moveable_window_can_start_a_drag_from_its_background() {
    let Some((layouts, mut dimensions)) = real_layouts() else {
        return;
    };
    let (mut draggable, mut skipped) = (0usize, 0usize);
    let mut failures = Vec::new();
    for doc in &layouts {
        let Some(mut tree) = build_tree(doc, &mut dimensions) else {
            continue;
        };
        let Some(root) = tree.root() else { continue };
        let Some(root_widget) = tree.widget(root) else {
            continue;
        };
        if !root_widget.flags.contains(WidgetFlags::MOVEABLE) {
            continue;
        }
        let root_class = root_widget.class.clone();
        let Some(background) = find_background_point(&tree, root) else {
            // Cửa sổ bị control phủ kín ⇒ không còn "nền" để kéo; ghi nhận, không fail.
            skipped += 1;
            continue;
        };
        tree.dispatch(&jx2_ui::UiEvent::MouseDown {
            pos: background,
            button: jx2_app::input::MouseButton::Left,
        });
        if tree.is_dragging() {
            draggable += 1;
        } else {
            failures.push(format!(
                "0x{:08X} [{root_class:?}] không kéo được tại {background:?}",
                doc.hash
            ));
        }
        tree.dispatch(&jx2_ui::UiEvent::MouseUp {
            pos: background,
            button: jx2_app::input::MouseButton::Left,
        });
    }
    println!("Moveable: {draggable} kéo được, {skipped} bị phủ kín");
    assert!(
        draggable + skipped >= 8,
        "phải có ≥8 cửa sổ Moveable thật, nhận {}",
        draggable + skipped
    );
    assert!(
        failures.is_empty(),
        "{} cửa sổ Moveable không kéo được: {:#?}",
        failures.len(),
        failures
    );
}

fn find_background_point(tree: &UiTree, root: WidgetId) -> Option<PointI> {
    let rect = tree.widget(root)?.absolute;
    for y in (rect.y + 3..rect.bottom() - 3).step_by(4) {
        for x in (rect.x + 3..rect.right() - 3).step_by(4) {
            let point = PointI::new(x, y);
            let Some(hit) = tree.hit_test(point) else {
                continue;
            };
            // Chỉ nhận điểm thuộc **chính** cửa sổ này: layout nhiều gốc có thể có
            // cửa sổ con nổi lên trên, khi đó `drag_candidate` sẽ chọn gốc khác.
            if tree.root_of(hit) != Some(root) {
                continue;
            }
            if tree.hit_test_interactive(point).is_none() {
                return Some(point);
            }
        }
    }
    None
}

/// S1 (Task-10-14): trên **toàn bộ** 221 layout, mọi nút `<bar>_Btn` đi cặp với một
/// thanh cuộn phải là **con của thanh cuộn đó** trên cây CPU (khớp
/// `this->AddChild(&m_SlideBtn)`, `VA 0x00717180`) — và **không** được dời vào trong các
/// widget chỉ *tình cờ* có tên `<X>_Btn` như `[Card_1] + [Card_1_btn]` (thẻ vật phẩm).
#[test]
fn every_scroll_thumb_button_is_a_child_of_its_bar() {
    let Some((layouts, _dimensions)) = real_layouts() else {
        return;
    };
    let mut checked = 0usize;
    let mut card_pairs = 0usize;
    let mut failures = Vec::new();
    for doc in &layouts {
        let tree = UiTree::from_layout(doc);
        for widget in tree.arena().iter() {
            let name = widget.name.to_string();
            let Some(bar_name) = jx2_ui::widgets::scroll::thumb_parent_name(&name) else {
                continue;
            };
            let Some(bar) = tree.find(bar_name) else {
                continue;
            };
            if !jx2_ui::widgets::scroll::is_scroll_bar(&tree, bar) {
                card_pairs += 1;
                if widget.parent == Some(bar) {
                    failures.push(format!(
                        "0x{:08X} [{name}] bị gắn nhầm vào [{}] (không phải thanh cuộn)",
                        doc.hash, bar_name
                    ));
                }
                continue;
            }
            checked += 1;
            if widget.parent != Some(bar) {
                failures.push(format!(
                    "0x{:08X} [{name}] chưa là con của [{bar_name}] (parent={:?})",
                    doc.hash,
                    widget
                        .parent
                        .and_then(|id| tree.widget(id))
                        .map(|w| w.name.to_string())
                ));
            }
        }
    }
    println!("nút `<bar>_Btn` của thanh cuộn: {checked}; cặp không phải thanh cuộn: {card_pairs}");
    assert!(
        checked >= 50,
        "phải thấy ≥50 cặp thanh cuộn thật, nhận {checked}"
    );
    assert!(
        card_pairs > 0,
        "phải thấy cặp `[Card_N] + [Card_N_btn]` để chắc phép lọc chạy"
    );
    assert!(
        failures.is_empty(),
        "{} cặp sai quan hệ cha–con: {:#?}",
        failures.len(),
        failures
    );
}

/// S1 (Task-10-14): sau khi mở qua `DawnUiShell`, **mọi quad** của nút con chạy phải nằm
/// trong thanh cuộn của nó — không còn "nút ma" ở gốc toạ độ cửa sổ. Đây là bất biến
/// CPU ↔ GPU ở mức quan sát được (`UiQuad.dst` lấy từ `widget.absolute`).
#[test]
fn no_scroll_thumb_quad_is_drawn_outside_its_bar() {
    let Some((layouts, dimensions)) = real_layouts() else {
        return;
    };
    let loader = jx2_ui::shell::loader::LayoutLoader::from_docs(layouts.clone());
    let mut shell = jx2_ui::DawnUiShell::new(
        loader,
        (1280, 720),
        Box::new(jx2_ui::widgets::MemoryClipboard::default()),
    );
    shell.set_sprite_dimensions(Box::new(dimensions));
    let mut checked = 0usize;
    let mut failures = Vec::new();
    for doc in &layouts {
        if !shell.open(doc.hash) {
            continue;
        }
        let list = shell.draw_list(0);
        let tree = &shell.screens().last().unwrap().tree;
        let bars: Vec<(jx2_ui::WidgetId, jx2_ui::RectI)> = tree
            .arena()
            .iter()
            .filter(|widget| jx2_ui::widgets::scroll::is_scroll_bar(tree, widget.id))
            .map(|widget| (widget.id, widget.absolute))
            .collect();
        for quad in list.quads() {
            let Some(widget) = tree.widget(quad.widget) else {
                continue;
            };
            let name = widget.name.to_string();
            let Some(bar_name) = jx2_ui::widgets::scroll::thumb_parent_name(&name) else {
                continue;
            };
            let Some((_bar, bar_rect)) = bars
                .iter()
                .find(|(id, _)| {
                    tree.widget(*id)
                        .map(|w| w.name.eq_ignore_ascii_case(bar_name))
                        .unwrap_or(false)
                })
                .copied()
            else {
                continue;
            };
            checked += 1;
            // Bất biến theo RE `SetSlideBtnPos` (`VA 0x00717020`): nút được đặt **canh
            // TÂM** tại `slide_begin + pos*span/range` (pos = 0 lúc mở màn hình), nên
            // kiểm **tâm** chứ không kiểm khung — khung có thể nhô ra nửa chiều cao khi
            // `slide_begin < height/2`, đúng như bản gốc.
            let vertical = bar_rect.height >= bar_rect.width;
            let (centre_along, along_begin, along_end) = if vertical {
                (
                    quad.dst.y + quad.dst.height / 2,
                    bar_rect.y,
                    bar_rect.bottom(),
                )
            } else {
                (
                    quad.dst.x + quad.dst.width / 2,
                    bar_rect.x,
                    bar_rect.right(),
                )
            };
            let (centre_cross, cross_begin, cross_end) = if vertical {
                (
                    quad.dst.x + quad.dst.width / 2,
                    bar_rect.x,
                    bar_rect.right(),
                )
            } else {
                (
                    quad.dst.y + quad.dst.height / 2,
                    bar_rect.y,
                    bar_rect.bottom(),
                )
            };
            let along_ok = centre_along >= along_begin - 1 && centre_along <= along_end + 1;
            let cross_ok = centre_cross >= cross_begin - 1 && centre_cross <= cross_end + 1;
            if !(along_ok && cross_ok) {
                failures.push(format!(
                    "0x{:08X} nút [{name}] tâm ({centre_along}, {centre_cross}) ngoài rãnh \
                     (thanh {bar_rect:?}, quad {:?})",
                    doc.hash, quad.dst
                ));
            }
        }
        shell.close_top();
    }
    println!("quad nút con chạy đã kiểm: {checked}");
    assert!(
        checked > 0,
        "phải có nút con chạy được vẽ trên dữ liệu thật"
    );
    assert!(
        failures.is_empty(),
        "{} quad nút con chạy nằm ngoài thanh cuộn: {:#?}",
        failures.len(),
        failures
    );
}

/// B6: `ui.pak` có >250 section `$Tip=` **ngoài** họ button; `tip_text` phải đọc được
/// cho mọi lớp (trước đây chỉ `button_spec().tip` nên nhóm này không bao giờ có tooltip).
#[test]
fn every_tip_property_is_readable_for_any_class() {
    let Some(pak) = open_ui_pak() else { return };
    let layouts = load_all_layouts_from_pak(&pak);
    let (mut total, mut non_button) = (0usize, 0usize);
    let mut failures = Vec::new();
    for doc in &layouts {
        for section in &doc.sections {
            let Some(tip) = section.get_text("$Tip") else {
                continue;
            };
            if tip.trim().is_empty() {
                continue;
            }
            total += 1;
            let is_button = jx2_ui::widgets::registry::is_button_class(&section.class);
            if !is_button {
                non_button += 1;
            }
            // `tip_text` chỉ phụ thuộc `$Tip`, nhưng dựng `Widget` thật của **đúng lớp**
            // để chắc chắn không có nhánh nào theo lớp bị bỏ sót.
            let mut props = jx2_ui::PropertyBag::new();
            props.insert("$Tip", jx2_ui::RawValue::text(tip.to_string()));
            let widget = jx2_ui::Widget::new(
                "Target",
                section.class.clone(),
                0,
                jx2_ui::RectI::new(0, 0, 10, 10),
                props,
            );
            if jx2_ui::widgets::tooltip::tip_text(&widget).is_none() {
                failures.push(format!(
                    "0x{:08X} [{}] {:?} đọc $Tip thất bại",
                    doc.hash, section.name, section.class
                ));
            }
        }
    }
    println!("$Tip: tổng {total}, ngoài họ button {non_button}");
    assert!(total > 700, "$Tip thật phải >700, nhận {total}");
    assert!(
        non_button > 200,
        "phải có >200 $Tip ngoài họ button, nhận {non_button}"
    );
    assert!(
        failures.is_empty(),
        "{} $Tip không đọc được: {:#?}",
        failures.len(),
        failures
    );
}

/// B2a: các widget `Jigsaw`/`Jigsaw2` thật không còn bị đánh dấu `INTERACTIVE`.
#[test]
fn real_jigsaw_widgets_are_not_interactive() {
    let Some((layouts, mut dimensions)) = real_layouts() else {
        return;
    };
    let mut found = 0usize;
    for doc in &layouts {
        let Some(tree) = build_tree(doc, &mut dimensions) else {
            continue;
        };
        for widget in tree.arena().iter() {
            if matches!(widget.class, WndClass::Jigsaw | WndClass::Jigsaw2) {
                found += 1;
                assert!(
                    !widget.flags.contains(WidgetFlags::INTERACTIVE),
                    "0x{:08X} [{}] Jigsaw vẫn INTERACTIVE",
                    doc.hash,
                    widget.name
                );
            }
        }
    }
    assert!(found > 0, "phải có widget Jigsaw thật để kiểm tra");
}

/// B1: sau khi đồng bộ kích thước, không còn widget có `Image=` mà vẫn 0 trục (trừ
/// `Jigsaw2` có `Segment` và trừ nhánh nằm trong container bị thu về 0 — B8). Một sprite
/// thiếu trong PAK cũng làm test đỏ để không âm thầm quay lại trạng thái "vẽ được nhưng
/// không bấm được".
#[test]
fn no_image_widget_keeps_a_zero_axis_after_resolving() {
    let Some((layouts, mut dimensions)) = real_layouts() else {
        return;
    };
    let mut unresolved = Vec::new();
    let (mut segmented, mut non_spr) = (0usize, 0usize);
    for doc in &layouts {
        let tree = resolve_only_tree(doc, &mut dimensions);
        for widget in tree.arena().iter() {
            let Some(image) = widget.props.get_text("Image") else {
                continue;
            };
            if image.is_empty() || (widget.local.width > 0 && widget.local.height > 0) {
                continue;
            }
            // `resolve_natural_sizes` chỉ tra `.spr` trong các PAK UI; ảnh nền bản đồ
            // `.jpg` (vd `0xF1A61D4B [Main_01]` trỏ `...c成都1024.jpg`) do tầng khác nạp.
            if !image.to_ascii_lowercase().ends_with(".spr") {
                non_spr += 1;
                continue;
            }
            let segmented_jigsaw = matches!(widget.class, WndClass::Jigsaw | WndClass::Jigsaw2)
                && widget.props.get_text("Segment").is_some();
            if segmented_jigsaw {
                segmented += 1;
                continue;
            }
            unresolved.push(format!(
                "0x{:08X} [{}] {:?} local={:?} image={image}",
                doc.hash, widget.name, widget.class, widget.local
            ));
        }
    }
    println!("Jigsaw2 có Segment giữ khung khai báo: {segmented}; ảnh không phải .spr: {non_spr}");
    assert!(
        unresolved.is_empty(),
        "{} widget có Image `.spr` vẫn 0 trục sau khi điền kích thước: {:#?}",
        unresolved.len(),
        unresolved
    );
}
