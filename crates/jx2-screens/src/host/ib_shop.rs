//! Imperial Bureau (IB) shop (`KUiIbFrame`), main button (`KUiIbMainButton`), and preview UI state (`FEAT-23`).

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::rc::Rc;
use std::time::{SystemTime, UNIX_EPOCH};

use jx2_app::input::InputEvent;
use jx2_app::keycodes::KeyCode;
use jx2_app::{GameSession, ParityS2cEvent};
use jx2_item::{IbShopItem, ItemCatalog, ItemKey, ItemTemplate};
use jx2_ui::layout::RawValue;
use jx2_ui::render::PakSpriteSource;
use jx2_ui::widgets::TextMetrics;
use jx2_ui::{
    parse_layout, DawnUiShell, LayoutDoc, OpenScreen, PointI, ShellResult, UiAction, WidgetFlags,
    WndClass,
};
use jx2_vfs::PakArchive;

use super::ui_helpers::{set_text_prop, set_widget_visible};
use crate::host::ui_helpers::prepare_legacy_parity_doc;
use crate::host::{ParityModuleCtx, ParityScreenModule};
use crate::minimap::{set_widget_button, strip_missing_sprites};
use crate::script_bridge::OpenTarget;

pub const LEGACY_IB_MAIN_BUTTON_HASH: u32 = 0xafbd_6ec0; // \ui\第三版\IB_主界面按钮.ini
pub const LEGACY_IB_NAV_HASH: u32 = 0xe5a4_fab7; // \ui\第三版\IB_导航.ini
pub const LEGACY_IB_FRAME_HASH: u32 = 0x7049_267f; // \ui\第三版\IB_信息分页.ini
pub const LEGACY_IB_OTHER_TYPE_HASH: u32 = 0x17d5_67eb; // \ui\第三版\IB_其他类型.ini
pub const LEGACY_IB_PREVIEW_HASH: u32 = 0xe497_f5d8; // \ui\第三版\IB_试衣间.ini
pub const LEGACY_IB_SILVER_HASH: u32 = 0x8a8b_42ee; // \ui\第三版\IB_碎银.ini
pub const LEGACY_IB_RESULT_HASH: u32 = 0x0af7_e814; // \ui\第三版\IB_交易结果.ini

pub(crate) const IB_FRAME_PANEL_HASH: u32 = 0x4A58_3620;
pub(crate) const IB_MAIN_BUTTON_PANEL_HASH: u32 = 0x4A58_3621;

const SCRIPT_IB_OPEN: &str = "__jx2_ib_open()";
pub(crate) const SCRIPT_IB_LOCK_STORE: &str = "__jx2_ib_lock_store()";
const SCRIPT_IB_CLOSE: &str = "__jx2_ib_close()";
const SCRIPT_IB_CONFIRM: &str = "__jx2_ib_confirm()";
const SCRIPT_IB_SELECT_SLOT_PREFIX: &str = "__jx2_ib_select_slot:";
const SCRIPT_IB_PREVIEW_SLOT_PREFIX: &str = "__jx2_ib_preview_slot:";
const SCRIPT_IB_SLOT_INC_PREFIX: &str = "__jx2_ib_slot_inc:";
const SCRIPT_IB_SLOT_DEC_PREFIX: &str = "__jx2_ib_slot_dec:";
const SCRIPT_IB_SILVER_INC_PREFIX: &str = "__jx2_ib_silver_inc:";
const SCRIPT_IB_SILVER_DEC_PREFIX: &str = "__jx2_ib_silver_dec:";
type SlotTarget = (u8, u8, u16);
const SCRIPT_IB_PREV_PAGE: &str = "__jx2_ib_prev_page()";
const SCRIPT_IB_NEXT_PAGE: &str = "__jx2_ib_next_page()";
const SCRIPT_IB_DEC_COUNT: &str = "__jx2_ib_dec_count()";
const SCRIPT_IB_INC_COUNT: &str = "__jx2_ib_inc_count()";
const SCRIPT_IB_NEXT_SORT: &str = "__jx2_ib_next_sort()";
const SCRIPT_IB_NEXT_ITEM: &str = "__jx2_ib_next_item()";
const SCRIPT_IB_TAB_SCROLL_PREV: &str = "__jx2_ib_tab_scroll_prev()";
const SCRIPT_IB_TAB_SCROLL_NEXT: &str = "__jx2_ib_tab_scroll_next()";
const SCRIPT_IB_TAB_NAV: &str = "__jx2_ib_tab_nav()";
const SCRIPT_IB_TAB_SILVER: &str = "__jx2_ib_tab_silver()";
const SCRIPT_IB_TAB_CUR_PAY: &str = "__jx2_ib_tab_cur_pay()";
const SCRIPT_IB_TAB_LAST_PAY: &str = "__jx2_ib_tab_last_pay()";
const SCRIPT_IB_TAB_SORT_PREFIX: &str = "__jx2_ib_tab_sort:";
const SCRIPT_IB_PREVIEW_OPEN: &str = "__jx2_ib_preview_open()";
const SCRIPT_IB_PREVIEW_CLOSE: &str = "__jx2_ib_preview_close()";
const SCRIPT_IB_PREVIEW_LEFT: &str = "__jx2_ib_preview_left()";
const SCRIPT_IB_PREVIEW_RIGHT: &str = "__jx2_ib_preview_right()";
const SCRIPT_IB_PREVIEW_TOGGLE_ACTION: &str = "__jx2_ib_preview_toggle_action()";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum IbShopTab {
    #[default]
    Navigation,
    Silver,
    OtherType(u8),
    CurPay,
    LastPay,
    Result,
}

impl IbShopTab {
    pub const fn pad_hash(self) -> u32 {
        match self {
            Self::Navigation => LEGACY_IB_NAV_HASH,
            Self::Silver => LEGACY_IB_SILVER_HASH,
            Self::OtherType(_) | Self::CurPay | Self::LastPay => LEGACY_IB_OTHER_TYPE_HASH,
            Self::Result => LEGACY_IB_RESULT_HASH,
        }
    }
}

fn hide_layout_sections(doc: &mut LayoutDoc, names: &[&str]) {
    for name in names {
        super::ui_helpers::hide_section(doc, name);
    }
}

fn promote_text_sections(doc: &mut LayoutDoc, names: &[&str]) {
    for name in names {
        promote_section(doc, name, WndClass::WndText);
    }
}

const NAV_SLOTS: usize = 14;
const DEFAULT_TABS: usize = 6;

fn promote_section(doc: &mut LayoutDoc, name: &str, class: WndClass) {
    if let Some(idx) = doc.index_of(name) {
        let sec = &mut doc.sections[idx];
        sec.class = class;
        for props in std::iter::once(&mut sec.explicit).chain(sec.resolved.iter_mut()) {
            props.insert("._WndType", RawValue::text(sec.class.name()));
        }
    }
}

fn clone_layout_section(
    doc: &mut LayoutDoc,
    template_name: &str,
    new_name: &str,
    dx: i32,
    dy: i32,
    hidden: bool,
) -> bool {
    let Some(mut sec) = doc.section(template_name).cloned() else {
        return false;
    };
    sec.name = new_name.into();
    for props in std::iter::once(&mut sec.explicit).chain(sec.resolved.iter_mut()) {
        for (key, delta) in [("Left", dx), ("Top", dy)] {
            let value = props.get_i32(key).unwrap_or_default().saturating_add(delta);
            props.insert(key, RawValue::text(value.to_string()));
        }
        if hidden {
            props.insert("Hide", RawValue::text("1"));
        } else if props.contains("Hide") {
            let old = std::mem::take(props);
            for entry in old.iter().filter(|e| !e.key.eq_ignore_ascii_case("Hide")) {
                props.insert(entry.key.clone(), entry.value.clone());
            }
        }
    }
    doc.sections.push(sec);
    true
}

pub fn extract_ib_frame_tab_capacity(doc: &LayoutDoc) -> usize {
    doc.section("BtnPadInfo")
        .and_then(|s| s.get_i32("MaxCount"))
        .unwrap_or(DEFAULT_TABS as i32)
        .clamp(1, 12) as usize
}

pub fn extract_ib_nav_icons(doc: &LayoutDoc) -> BTreeMap<u8, Vec<u8>> {
    let base = doc
        .section("ImgInterval")
        .and_then(|s| s.get_bytes("Path"))
        .unwrap_or_default();
    let Some(conversion) = doc.section("Conversion") else {
        return BTreeMap::new();
    };
    conversion
        .props()
        .iter()
        .filter_map(|entry| {
            let id = entry.key.strip_prefix("shop_icon_")?.parse().ok()?;
            let path = entry.value.as_bytes();
            if path.is_empty() {
                return None;
            }
            let mut full = Vec::new();
            if !base.is_empty() && !matches!(path[0], b'\\' | b'/') {
                full.extend_from_slice(base);
                if !matches!(base.last(), Some(b'\\' | b'/')) {
                    full.push(b'\\');
                }
            }
            full.extend_from_slice(path);
            Some((id, full))
        })
        .collect()
}

pub(crate) fn prepare_ib_frame_doc(archive_doc: &LayoutDoc) -> LayoutDoc {
    let mut doc = archive_doc.clone();
    doc.hash = LEGACY_IB_FRAME_HASH;
    let root_name = if doc.index_of("MainHead").is_some() {
        "MainHead"
    } else {
        "Main"
    };
    crate::minimap::reparent_unlinked_to_root(&mut doc, root_name);
    hide_layout_sections(
        &mut doc,
        &[
            "BtnInfoPad",
            "BtnTop1",
            "BtnUnLock",
            "MainHead_01",
            "VipLevelToExp",
            "OutputResult",
            "OperationTips",
            "BtnPadInfo",
        ],
    );
    let interval = doc
        .section("BtnPadInfo")
        .and_then(|s| s.get_i32("IntervalX"))
        .unwrap_or(81);
    for i in 0..extract_ib_frame_tab_capacity(&doc) {
        clone_layout_section(
            &mut doc,
            "BtnInfoPad",
            &format!("BtnInfoPad_{i}"),
            interval.saturating_mul(i as i32),
            0,
            true,
        );
    }
    promote_section(&mut doc, "txtResult", WndClass::WndRichText);
    promote_text_sections(&mut doc, &["WndTitle", "TxtVipLevel", "TxtVipExp"]);
    doc
}

pub(crate) fn prepare_ib_nav_doc(archive_doc: &LayoutDoc) -> LayoutDoc {
    let mut doc = prepare_legacy_parity_doc(archive_doc, LEGACY_IB_NAV_HASH);
    let interval = |key| doc.section("ImgInterval").and_then(|s| s.get_i32(key));
    let width = interval("Width").unwrap_or(205);
    let height = interval("Height").unwrap_or(82);
    let cols = interval("RowItemCount").unwrap_or(3).max(1);
    for i in 0..NAV_SLOTS as i32 {
        clone_layout_section(
            &mut doc,
            "BtnShop",
            &format!("BtnShop_{i}"),
            width.saturating_mul(i % cols),
            height.saturating_mul(i / cols),
            true,
        );
    }
    hide_layout_sections(
        &mut doc,
        &["BtnShop", "BtnHalo", "ImgInterval", "Conversion"],
    );
    doc
}

const IB_CARD_TEMPLATES: &[&str] = &[
    "imgTrade",
    "txtItemType",
    "ItemImg",
    "txtPrice",
    "txtExpMp",
    "txtJJMp",
    "btnDecCount",
    "btnInsCount",
    "editSrcCount",
    "txtDesCount",
];
const CARD_COUNT: usize = 12;

pub(crate) fn prepare_ib_other_type_doc(archive_doc: &LayoutDoc) -> LayoutDoc {
    let mut doc = prepare_legacy_parity_doc(archive_doc, LEGACY_IB_OTHER_TYPE_HASH);
    let interval = doc.section("ImgTradeInterval");
    let width = interval.and_then(|s| s.get_i32("Width")).unwrap_or(200);
    let height = interval.and_then(|s| s.get_i32("Height")).unwrap_or(82);
    let cols = interval
        .and_then(|s| s.get_i32("RowItemCount"))
        .unwrap_or(3)
        .max(1);
    for slot in 0..CARD_COUNT as i32 {
        for &name in IB_CARD_TEMPLATES {
            let id = format!("{name}_{slot}");
            clone_layout_section(
                &mut doc,
                name,
                &id,
                (slot % cols) * width,
                (slot / cols) * height,
                true,
            );
            match name {
                "txtPrice" => promote_section(&mut doc, &id, WndClass::WndRichText),
                "txtItemType" | "txtExpMp" | "txtJJMp" | "txtDesCount" | "editSrcCount" => {
                    promote_section(&mut doc, &id, WndClass::WndText)
                }
                _ => {}
            }
        }
    }
    hide_layout_sections(&mut doc, IB_CARD_TEMPLATES);
    hide_layout_sections(&mut doc, &["ImgTradeInterval", "CommonString"]);
    promote_text_sections(
        &mut doc,
        &[
            "ItemName",
            "NoItemMsg",
            "txtCaption",
            "BigExpMp",
            "BigJJMp",
            "txtPage",
        ],
    );
    doc
}

pub(crate) fn prepare_ib_silver_doc(archive_doc: &LayoutDoc) -> LayoutDoc {
    let mut doc = prepare_legacy_parity_doc(archive_doc, LEGACY_IB_SILVER_HASH);
    promote_text_sections(
        &mut doc,
        &[
            "ItemName",
            "txtCaption",
            "txtResult",
            "txtItemInfo_00",
            "txtItemInfo_01",
            "editSrcCount_00",
            "editSrcCount_01",
            "txtDecCount_00",
            "txtDecCount_01",
        ],
    );
    doc
}

pub(crate) fn prepare_ib_result_doc(archive_doc: &LayoutDoc) -> LayoutDoc {
    let mut doc = prepare_legacy_parity_doc(archive_doc, LEGACY_IB_RESULT_HASH);
    if doc.index_of("OutputResult").is_none() {
        let extra = parse_layout(
            b"[OutputResult]\n._WndType=WndText\nLeft=16\nTop=16\nWidth=578\nHeight=318\nFont=12\nColor=255,255,255\nMultiLine=1\n$Text=\n",
            0,
        );
        if let Some(mut sec) = extra.sections.into_iter().next() {
            sec.parent_index = doc.root;
            sec.implicit_parent = false;
            doc.sections.push(sec);
        }
    }
    doc
}

/// Synthesizes `[PreviewView]` (`WndNpcView`, `35,30,160,320`) behind `[BtnVirtual]` in `0xe497f5d8`.
/// See docs/evidence/cosmetics-dds-spr-and-3d-ui-preview-contract.md §6.
pub fn prepare_ib_preview_doc(archive_doc: &LayoutDoc) -> LayoutDoc {
    let mut doc = prepare_legacy_parity_doc(archive_doc, LEGACY_IB_PREVIEW_HASH);
    if doc.index_of("PreviewView").is_none() {
        let extra = parse_layout(
            b"[PreviewView]\n._WndType=WndNpcView\nLeft=35\nTop=30\nWidth=160\nHeight=320\n",
            0,
        );
        if let Some(mut sec) = extra.sections.into_iter().next() {
            let insert_idx = doc.index_of("BtnVirtual").unwrap_or(doc.sections.len());
            if let Some(r) = doc.root.as_mut() {
                if *r >= insert_idx {
                    *r += 1;
                }
            }
            for s in &mut doc.sections {
                if let Some(p) = s.parent_index.as_mut() {
                    if *p >= insert_idx {
                        *p += 1;
                    }
                }
            }
            sec.parent_index = doc.root;
            sec.implicit_parent = false;
            doc.sections.insert(insert_idx, sec);
        }
    }
    doc
}

pub fn extract_vip_level_thresholds(doc: &LayoutDoc) -> Vec<(u8, i32)> {
    let Some(vip_idx) = doc.index_of("VipLevelToExp") else {
        return Vec::new();
    };
    let sec = &doc.sections[vip_idx];
    (1u8..=10)
        .filter_map(|lvl| sec.get_i32(&format!("VIP_{lvl}")).map(|exp| (lvl, exp)))
        .collect()
}

pub(crate) fn is_ib_frame_hash(hash: u32) -> bool {
    matches!(hash, LEGACY_IB_FRAME_HASH | IB_FRAME_PANEL_HASH)
}

pub(crate) fn is_ib_child_pad_hash(hash: u32) -> bool {
    matches!(
        hash,
        LEGACY_IB_NAV_HASH
            | LEGACY_IB_OTHER_TYPE_HASH
            | LEGACY_IB_SILVER_HASH
            | LEGACY_IB_RESULT_HASH
    )
}

fn position_child_pad(shell: &mut DawnUiShell, target_hash: u32) {
    let Some((frame_x, frame_y)) = shell
        .screens()
        .iter()
        .find(|s| is_ib_frame_hash(s.hash))
        .and_then(|s| s.tree.widget(s.root).map(|w| (w.absolute.x, w.absolute.y)))
    else {
        return;
    };
    let (authored_left, authored_top) = shell
        .loader()
        .by_hash(target_hash)
        .and_then(|d| d.root.and_then(|r| d.sections.get(r)))
        .map_or((0, 0), |s| {
            (
                s.get_i32("Left").unwrap_or(0),
                s.get_i32("Top").unwrap_or(0),
            )
        });
    let target_pos = PointI::new(frame_x + authored_left, frame_y + authored_top);
    let already_positioned = shell
        .screens()
        .iter()
        .find(|s| s.hash == target_hash)
        .and_then(|s| s.tree.widget(s.root).map(|w| (w.local.x, w.local.y)))
        == Some((target_pos.x, target_pos.y));
    if !already_positioned {
        shell.set_screen_position(target_hash, target_pos);
    }
}

const IB_FRAME_INI: &[u8] = b"\
[Main]\n._WndType=WndWindow\nLeft=160\nTop=48\nWidth=480\nHeight=380\n\
[WndTitle]\n._WndType=WndText\n._Parent=Main\nLeft=16\nTop=10\nWidth=300\nHeight=22\nFont=14\nColor=255,232,160\n$Text=IMPERIAL BUREAU SHOP\n\
[BtnClose]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=408\nTop=8\nWidth=56\nHeight=24\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Close\n\
[BtnNavigation]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=16\nTop=42\nWidth=110\nHeight=24\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Next Category\n\
[BtnNextItem]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=136\nTop=42\nWidth=92\nHeight=24\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Next Item\n\
[BtnPreviousPage]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=16\nTop=338\nWidth=72\nHeight=24\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Prev\n\
[BtnNextPage]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=96\nTop=338\nWidth=72\nHeight=24\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Next\n\
[btnDecCount]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=210\nTop=338\nWidth=36\nHeight=24\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=-\n\
[btnInsCount]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=254\nTop=338\nWidth=36\nHeight=24\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=+\n\
[BtnConfirm]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=354\nTop=338\nWidth=110\nHeight=26\nFont=12\nColor=255,255,255\nOverColor=255,216,128\n$Label=Buy\n";

const IB_MAIN_BUTTON_INI: &[u8] = b"\
[Main]\n._WndType=WndWindow\nLeft=720\nTop=12\nWidth=64\nHeight=32\n\
[BtnOpen]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=2\nTop=2\nWidth=60\nHeight=28\nFont=12\nColor=255,232,160\nOverColor=255,255,255\n$Label=IB\n";

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct IbCartEntry {
    pub sort: u8,
    pub page: u8,
    pub pos: u16,
    pub buy_count: u32,
    pub want_count: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IbLastPayEntry {
    pub index: u16,
    pub page: u8,
    pub class_no: u8,
    pub buy_count: u32,
    pub want_count: u32,
}

/// Formats `[IbLastPay]` INI entries matching legacy `KUiIbFrame` persistence.
/// See `docs/evidence/ibshop-end-to-end-parity.md` §3.2.
pub fn format_ib_last_pay_ini(entries: &[IbLastPayEntry]) -> String {
    let mut out = String::from("[IbLastPay]\n");
    for (idx, entry) in entries.iter().enumerate() {
        let _ = writeln!(out, "{idx:02}_Index={}", entry.index);
        let _ = writeln!(out, "{idx:02}_Page={}", entry.page);
        let _ = writeln!(out, "{idx:02}_ClassNo={}", entry.class_no);
        let _ = writeln!(out, "{idx:02}_BuyCount={}", entry.buy_count);
        let _ = writeln!(out, "{idx:02}_WantCount={}", entry.want_count);
    }
    out
}

/// Parses `[IbLastPay]` INI entries (case-insensitive section), filtering `buy_count > 0`.
pub fn parse_ib_last_pay_ini(ini: &str) -> Vec<IbLastPayEntry> {
    let mut in_section = false;
    let mut by_idx: BTreeMap<usize, IbLastPayEntry> = BTreeMap::new();
    for raw_line in ini.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with(';') || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            let section = &line[1..line.len() - 1];
            in_section = section.eq_ignore_ascii_case("IbLastPay");
            continue;
        }
        if !in_section {
            continue;
        }
        let Some((key, val)) = line.split_once('=') else {
            continue;
        };
        let Some((idx_str, field)) = key.trim().split_once('_') else {
            continue;
        };
        let Ok(idx) = idx_str.parse::<usize>() else {
            continue;
        };
        let val = val.trim();
        let entry = by_idx.entry(idx).or_insert(IbLastPayEntry {
            index: 0,
            page: 0,
            class_no: 0,
            buy_count: 0,
            want_count: 0,
        });
        match field.trim() {
            "Index" => {
                if let Ok(v) = val.parse::<u16>() {
                    entry.index = v;
                }
            }
            "Page" => {
                if let Ok(v) = val.parse::<u8>() {
                    entry.page = v;
                }
            }
            "ClassNo" => {
                if let Ok(v) = val.parse::<u8>() {
                    entry.class_no = v;
                }
            }
            "BuyCount" => {
                if let Ok(v) = val.parse::<u32>() {
                    entry.buy_count = v;
                }
            }
            "WantCount" => {
                if let Ok(v) = val.parse::<u32>() {
                    entry.want_count = v;
                }
            }
            _ => {}
        }
    }
    by_idx
        .into_values()
        .filter(|entry| entry.buy_count > 0)
        .collect()
}

fn format_vip_display(vip_level: i32, vip_exp: i32, thresholds: &[(u8, i32)]) -> (String, String) {
    let lvl = vip_level.max(0);
    let exp = vip_exp.max(0);
    let next_lvl = u8::try_from(lvl).ok().and_then(|l| l.checked_add(1));
    let next_exp =
        next_lvl.and_then(|nl| thresholds.iter().find(|&&(l, _)| l == nl).map(|&(_, e)| e));
    let exp_text = match next_exp {
        Some(target) => format!("{exp}/{target}"),
        None => format!("{exp}"),
    };
    (format!("VIP {lvl}"), exp_text)
}

fn set_label_prop(screen: &mut OpenScreen, name: &str, value: &str) {
    let Some(id) = screen.tree.find(name) else {
        return;
    };
    if let Some(w) = screen.tree.widget_mut(id) {
        w.props
            .insert("$Label", jx2_ui::layout::RawValue::text(value));
    }
}

#[derive(Debug)]
pub(crate) struct IbShopUiState {
    is_open: bool,
    active_sort: u8,
    active_page: u8,
    selected_pos: u16,
    selected_pay_target: Option<SlotTarget>,
    cur_pay_page: usize,
    last_pay_page: usize,
    slot_targets: [Option<SlotTarget>; CARD_COUNT],
    silver_counts: [u32; 2],
    quantity: u32,
    status_banner: Option<String>,
    tab_scroll_offset: usize,
    max_visible_tabs: usize,
    nav_icon_paths: BTreeMap<u8, Vec<u8>>,
    active_tab: IbShopTab,
    cart: Vec<IbCartEntry>,
    last_pay: Vec<IbLastPayEntry>,
    last_result_text: String,
    vip_thresholds: Vec<(u8, i32)>,
    preview_yaw_step: i32,
    preview_try_on: Option<ItemKey>,
    preview_action_selected: bool,
}

impl Default for IbShopUiState {
    fn default() -> Self {
        Self {
            is_open: false,
            active_sort: 1,
            active_page: 1,
            selected_pos: 0,
            selected_pay_target: None,
            cur_pay_page: 0,
            last_pay_page: 0,
            slot_targets: [None; CARD_COUNT],
            silver_counts: [0; 2],
            quantity: 1,
            status_banner: None,
            tab_scroll_offset: 0,
            max_visible_tabs: DEFAULT_TABS,
            nav_icon_paths: BTreeMap::new(),
            active_tab: IbShopTab::default(),
            cart: Vec::new(),
            last_pay: Vec::new(),
            last_result_text: String::new(),
            vip_thresholds: Vec::new(),
            preview_yaw_step: 0,
            preview_try_on: None,
            preview_action_selected: false,
        }
    }
}

/// Legacy `CanOpenIbShop` (`z_unpacked.exe 0x0066c0c0..0x0066c127`).
/// See `docs/evidence/ibshop-end-to-end-parity.md` §3.1 and the 2027-01-01 addendum.
pub(crate) fn can_open_ib_shop(shell: &DawnUiShell, session: &GameSession) -> bool {
    let blocked_by_screen = shell.screens().iter().any(|s| {
        jx2_ui::is_f4_screen_hash(s.hash)
            || crate::host::shop::is_shop_panel_hash(s.hash)
            || crate::host::storage::is_storage_panel_hash(s.hash)
            || crate::host::stall::is_stall_manage_hash(s.hash)
            || crate::host::stall::is_stall_buy_hash(s.hash)
            || crate::npc_dialog_panel::is_npc_msg_sel_hash(s.hash)
            || s.hash == crate::npc_dialog_panel::LEGACY_NPC_TALK_INFO2_HASH
            || matches!(
                s.hash,
                crate::host::bounty::LEGACY_DICE_HASH | crate::host::bounty::LEGACY_DICE_FRAME_HASH
            )
    });
    if blocked_by_screen {
        return false;
    }
    let blocked_by_player = session
        .sim
        .world
        .local_player
        .and_then(|key| session.sim.world.get(key))
        .is_some_and(|ent| {
            matches!(
                ent.doing,
                jx2_world::NpcDoing::Death
                    | jx2_world::NpcDoing::Corpse
                    | jx2_world::NpcDoing::Stall
            )
        });
    !blocked_by_player
}

impl IbShopUiState {
    pub(crate) fn is_open(&self) -> bool {
        self.is_open
    }

    pub(crate) const fn active_tab(&self) -> IbShopTab {
        self.active_tab
    }

    pub(crate) const fn preview_yaw_step(&self) -> i32 {
        self.preview_yaw_step
    }

    pub(crate) const fn preview_try_on(&self) -> Option<ItemKey> {
        self.preview_try_on
    }

    pub(crate) const fn preview_action_selected(&self) -> bool {
        self.preview_action_selected
    }

    pub(crate) fn set_preview_try_on(
        &mut self,
        item: Option<ItemKey>,
        ctx: &mut ParityModuleCtx<'_>,
    ) {
        self.preview_try_on = item;
        if item.is_some() {
            self.open_preview_shell(ctx);
        }
    }

    fn project_active_view(&self, session: &GameSession) -> jx2_app::IbShopView {
        let mut tmp = session.ib_shop_state().clone();
        tmp.set_sort(self.active_sort);
        tmp.set_page(self.active_page);
        tmp.project_view(session.ib_shop_catalog(), session.inventory())
    }

    pub(crate) fn add_to_cart(
        &mut self,
        session: &GameSession,
        sort: u8,
        page: u8,
        pos: u16,
        buy_count: u32,
    ) -> bool {
        if buy_count == 0 {
            return false;
        }
        let want_count = session
            .ib_shop_state()
            .resolve_item(session.ib_shop_catalog(), sort, page, pos)
            .map_or(0, |i| i.want_count);
        if let Some(existing) = self
            .cart
            .iter_mut()
            .find(|e| e.sort == sort && e.page == page && e.pos == pos)
        {
            existing.buy_count = existing.buy_count.saturating_add(buy_count).min(99);
            existing.want_count = want_count;
        } else {
            self.cart.push(IbCartEntry {
                sort,
                page,
                pos,
                buy_count: buy_count.min(99),
                want_count,
            });
        }
        true
    }

    fn reconcile_cart_for_page(
        &mut self,
        session: &GameSession,
        pkt: &jx2_protocol::S2cIbShopPageSync,
    ) {
        let (sort, page) = (pkt.sort, pkt.page);
        self.cart.retain_mut(|entry| {
            if entry.sort != sort || entry.page != page {
                return true;
            }
            // A replacement page invalidates removed positions even if the local catalog still has them.
            if !pkt.is_append && usize::from(entry.pos) >= pkt.entries.len() {
                return false;
            }
            if let Some(item) = session.ib_shop_state().resolve_item(
                session.ib_shop_catalog(),
                sort,
                page,
                entry.pos,
            ) {
                entry.want_count = item.want_count;
                true
            } else {
                false
            }
        });
    }

    pub(crate) fn export_last_pay_ini(&self) -> String {
        format_ib_last_pay_ini(&self.last_pay)
    }

    pub(crate) fn load_last_pay_ini(&mut self, ini: &str) {
        self.last_pay = parse_ib_last_pay_ini(ini);
    }

    fn is_frame_hash(hash: u32) -> bool {
        is_ib_frame_hash(hash)
    }

    fn is_own_screen_hash(hash: u32) -> bool {
        matches!(
            hash,
            LEGACY_IB_MAIN_BUTTON_HASH
                | LEGACY_IB_NAV_HASH
                | LEGACY_IB_FRAME_HASH
                | LEGACY_IB_OTHER_TYPE_HASH
                | LEGACY_IB_SILVER_HASH
                | LEGACY_IB_RESULT_HASH
                | LEGACY_IB_PREVIEW_HASH
                | IB_FRAME_PANEL_HASH
                | IB_MAIN_BUTTON_PANEL_HASH
        )
    }

    fn reconcile_open_state(&mut self, shell: &mut DawnUiShell) {
        if self.is_open && !shell.screens().iter().any(|s| Self::is_frame_hash(s.hash)) {
            self.close_ib_frame(shell);
        }
    }

    pub(crate) fn close_ib_frame(&mut self, shell: &mut DawnUiShell) {
        let ids: Vec<_> = shell
            .screens()
            .iter()
            .filter(|s| {
                Self::is_frame_hash(s.hash)
                    || is_ib_child_pad_hash(s.hash)
                    || s.hash == LEGACY_IB_PREVIEW_HASH
            })
            .map(|s| s.id)
            .collect();
        for id in ids {
            let _ = shell.close(id);
        }
        self.is_open = false;
        self.active_tab = IbShopTab::default();
        self.preview_yaw_step = 0;
        self.preview_try_on = None;
        self.preview_action_selected = false;
    }

    pub(crate) fn switch_tab(&mut self, tab: IbShopTab, ctx: &mut ParityModuleCtx<'_>) {
        let target_hash = tab.pad_hash();
        let stale_ids: Vec<_> = ctx
            .shell
            .screens()
            .iter()
            .filter(|s| is_ib_child_pad_hash(s.hash) && s.hash != target_hash)
            .map(|s| s.id)
            .collect();
        for id in stale_ids {
            let _ = ctx.shell.close(id);
        }
        if ctx.shell.open(target_hash) {
            if let Some(screen) = ctx
                .shell
                .screens_mut()
                .iter_mut()
                .find(|s| s.hash == target_hash)
            {
                bind_ib_buttons(screen, ctx.pak_source);
            }
            position_child_pad(ctx.shell, target_hash);
        }
        if ctx
            .shell
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_IB_PREVIEW_HASH)
        {
            let _ = ctx.shell.open(LEGACY_IB_PREVIEW_HASH);
        }
        self.active_tab = tab;
        self.selected_pay_target = None;
        self.slot_targets.fill(None);
        match tab {
            IbShopTab::Silver => {
                self.active_sort = 0;
                self.active_page = 0;
                self.selected_pos = 0;
                ctx.session.request_ib_shop_page(0, 0);
            }
            IbShopTab::OtherType(sort) => {
                let s = sort.max(1);
                if self.active_sort != s {
                    self.active_sort = s;
                    self.active_page = 1;
                }
                self.selected_pos = 0;
                ctx.session.request_ib_shop_page(s, self.active_page);
            }
            _ => {}
        }
    }

    fn selected_target(&self) -> Option<SlotTarget> {
        let selected = match self.active_tab {
            IbShopTab::CurPay | IbShopTab::LastPay => self.selected_pay_target,
            _ => Some((self.active_sort, self.active_page, self.selected_pos)),
        };
        selected
            .filter(|t| self.slot_targets.contains(&Some(*t)))
            .or_else(|| self.slot_targets.iter().flatten().next().copied())
    }

    fn preview_target(&mut self, (sort, page, pos): SlotTarget, ctx: &mut ParityModuleCtx<'_>) {
        self.preview_try_on = ctx
            .session
            .ib_shop_state()
            .resolve_item(ctx.session.ib_shop_catalog(), sort, page, pos)
            .map(|item| item.give_item);
        self.open_preview_shell(ctx);
    }

    fn handle_slot_script(&mut self, script: &str, ctx: &mut ParityModuleCtx<'_>) -> bool {
        let Some((prefix, index)) = script.rsplit_once(':') else {
            return false;
        };
        let Ok(slot) = index.parse::<usize>() else {
            return false;
        };
        let prefix = &script[..=prefix.len()];
        if matches!(
            prefix,
            SCRIPT_IB_SILVER_INC_PREFIX | SCRIPT_IB_SILVER_DEC_PREFIX
        ) {
            let Some(count) = self.silver_counts.get_mut(slot) else {
                return false;
            };
            *count = if prefix == SCRIPT_IB_SILVER_INC_PREFIX {
                (*count + 1).min(99)
            } else {
                count.saturating_sub(1)
            };
            self.selected_pos = slot as u16;
            return true;
        }
        let Some(&Some(target @ (sort, page, pos))) = self.slot_targets.get(slot) else {
            return false;
        };
        match prefix {
            SCRIPT_IB_SELECT_SLOT_PREFIX | SCRIPT_IB_PREVIEW_SLOT_PREFIX => {
                self.selected_pos = pos;
                self.selected_pay_target = Some(target);
                if prefix == SCRIPT_IB_PREVIEW_SLOT_PREFIX {
                    self.preview_target(target, ctx);
                }
            }
            SCRIPT_IB_SLOT_INC_PREFIX => return self.add_to_cart(ctx.session, sort, page, pos, 1),
            SCRIPT_IB_SLOT_DEC_PREFIX => {
                self.cart.retain_mut(|entry| {
                    if (entry.sort, entry.page, entry.pos) == target {
                        entry.buy_count = entry.buy_count.saturating_sub(1);
                    }
                    entry.buy_count > 0
                });
            }
            _ => return false,
        }
        true
    }

    fn open_preview_shell(&mut self, ctx: &mut ParityModuleCtx<'_>) {
        self.preview_yaw_step = 0;
        self.preview_action_selected = false;
        if ctx.shell.open(LEGACY_IB_PREVIEW_HASH) {
            if let Some(screen) = ctx
                .shell
                .screens_mut()
                .iter_mut()
                .find(|s| s.hash == LEGACY_IB_PREVIEW_HASH)
            {
                bind_ib_buttons(screen, ctx.pak_source);
            }
        }
    }

    fn close_preview_shell(&mut self, shell: &mut DawnUiShell) {
        let ids: Vec<_> = shell
            .screens()
            .iter()
            .filter(|s| s.hash == LEGACY_IB_PREVIEW_HASH)
            .map(|s| s.id)
            .collect();
        for id in ids {
            let _ = shell.close(id);
        }
        self.preview_yaw_step = 0;
        self.preview_try_on = None;
        self.preview_action_selected = false;
    }

    fn open_ib_frame(&mut self, ctx: &mut ParityModuleCtx<'_>) {
        if !can_open_ib_shop(ctx.shell, ctx.session) {
            return;
        }
        if self.vip_thresholds.is_empty() {
            self.vip_thresholds = ctx
                .shell
                .loader()
                .by_hash(LEGACY_IB_FRAME_HASH)
                .map(extract_vip_level_thresholds)
                .unwrap_or_default();
        }
        self.tab_scroll_offset = 0;
        self.max_visible_tabs = ctx
            .shell
            .loader()
            .by_hash(LEGACY_IB_FRAME_HASH)
            .map(extract_ib_frame_tab_capacity)
            .unwrap_or(DEFAULT_TABS);
        self.nav_icon_paths = ctx
            .shell
            .loader()
            .by_hash(LEGACY_IB_NAV_HASH)
            .map(extract_ib_nav_icons)
            .unwrap_or_default();
        ctx.session.open_ib_shop(0x64);
        self.is_open = true;
        self.active_sort = self.active_sort.max(1);
        self.active_page = 1;
        self.selected_pos = 0;
        self.quantity = 1;
        if let Some(open_hash) = crate::host::open_preferred_world_screen(
            ctx.shell,
            ctx.pak_source,
            ctx.audio,
            LEGACY_IB_FRAME_HASH,
            IB_FRAME_PANEL_HASH,
            false,
        ) {
            if let Some(screen) = ctx
                .shell
                .screens_mut()
                .iter_mut()
                .find(|s| s.hash == open_hash)
            {
                bind_ib_buttons(screen, ctx.pak_source);
            }
            self.switch_tab(IbShopTab::Navigation, ctx);
        }
    }

    fn step_page(&mut self, session: &mut GameSession, delta: i32) {
        let pay = match self.active_tab {
            IbShopTab::CurPay => Some((&mut self.cur_pay_page, self.cart.len())),
            IbShopTab::LastPay => Some((&mut self.last_pay_page, self.last_pay.len())),
            _ => None,
        };
        if let Some((page, len)) = pay {
            *page = page
                .saturating_add_signed(delta as isize)
                .min(len.saturating_sub(1) / CARD_COUNT);
            self.selected_pay_target = None;
            return;
        }
        let pages = self.project_active_view(session).available_pages;
        let cur = self.active_page;
        let next = if pages.is_empty() {
            if delta < 0 {
                cur.saturating_sub(1).max(1)
            } else {
                cur.saturating_add(1)
            }
        } else if let Some(idx) = pages.iter().position(|&p| p == cur) {
            let next_idx = if delta < 0 {
                idx.saturating_sub(1)
            } else {
                (idx + 1).min(pages.len() - 1)
            };
            pages[next_idx]
        } else if delta < 0 {
            pages
                .iter()
                .copied()
                .rfind(|&p| p < cur)
                .unwrap_or(pages[0])
        } else {
            pages
                .iter()
                .copied()
                .find(|&p| p > cur)
                .unwrap_or(*pages.last().unwrap_or(&1))
        };
        self.active_page = next;
        self.selected_pos = 0;
        session.request_ib_shop_page(self.active_sort, next);
    }

    fn step_selection(&mut self, session: &GameSession, delta: i32) -> bool {
        let view = self.project_active_view(session);
        if view.page_items.is_empty() {
            self.selected_pos = 0;
            return false;
        }
        let len = view.page_items.len();
        let cur_idx = view
            .page_items
            .iter()
            .position(|item| item.pos == self.selected_pos)
            .unwrap_or(0);
        let next_idx = if delta < 0 {
            (cur_idx + len - 1) % len
        } else {
            (cur_idx + 1) % len
        };
        self.selected_pos = view.page_items[next_idx].pos;
        true
    }

    fn checkout_selected(&mut self, ctx: &mut ParityModuleCtx<'_>) -> bool {
        let unix_now_secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX));
        if matches!(self.active_tab, IbShopTab::OtherType(_) | IbShopTab::CurPay)
            && !self.cart.is_empty()
        {
            let drained = std::mem::take(&mut self.cart);
            let mut failed = Vec::new();
            let mut succeeded = Vec::new();
            let mut last_err = None;
            for entry in drained {
                match ctx.session.ib_shop_checkout(
                    entry.sort,
                    entry.page,
                    entry.pos,
                    entry.buy_count,
                    unix_now_secs,
                ) {
                    Ok(pkts) => {
                        let unit_price = pkts.first().map_or(entry.want_count, |p| p.param2);
                        succeeded.push(IbLastPayEntry {
                            index: entry.pos,
                            page: entry.page,
                            class_no: entry.sort,
                            buy_count: entry.buy_count,
                            want_count: unit_price,
                        });
                    }
                    Err(err) => {
                        last_err = Some(err.to_string());
                        failed.push(entry);
                    }
                }
            }
            self.cart = failed;
            if !succeeded.is_empty() {
                self.last_pay = succeeded;
                let msg = format_ib_purchase_result(
                    ctx.session,
                    &self.last_pay,
                    self.cart.len(),
                    last_err.as_deref(),
                );
                self.last_result_text = msg.clone();
                self.status_banner = Some(msg);
                self.switch_tab(IbShopTab::Result, ctx);
            } else if let Some(err) = last_err {
                let msg = format!("Purchase failed: {err}");
                self.last_result_text = msg.clone();
                self.status_banner = Some(msg);
            }
            return true;
        }
        if matches!(self.active_tab, IbShopTab::OtherType(_) | IbShopTab::Silver) {
            match ctx.session.ib_shop_checkout(
                self.active_sort,
                self.active_page,
                self.selected_pos,
                self.quantity,
                unix_now_secs,
            ) {
                Ok(pkts) => {
                    let unit_price = pkts.first().map_or(0, |p| p.param2);
                    self.last_pay = vec![IbLastPayEntry {
                        index: self.selected_pos,
                        page: self.active_page,
                        class_no: self.active_sort,
                        buy_count: self.quantity,
                        want_count: unit_price,
                    }];
                    let msg = format_ib_purchase_result(ctx.session, &self.last_pay, 0, None);
                    self.last_result_text = msg.clone();
                    self.status_banner = Some(msg);
                    self.switch_tab(IbShopTab::Result, ctx);
                }
                Err(err) => {
                    let msg = format!("Purchase failed: {err}");
                    self.last_result_text = msg.clone();
                    self.status_banner = Some(msg);
                }
            }
            return true;
        }
        false
    }
}

fn ib_currency_label(item: Option<&IbShopItem>) -> &'static str {
    match item.map(|i| i.want_type) {
        Some(7) => "Silver",
        Some(8) => "Little Yinpiao",
        Some(9) => "Big Yinpiao",
        _ => "Xu",
    }
}

fn format_ib_purchase_line(session: &GameSession, entry: &IbLastPayEntry) -> String {
    let item = session.ib_shop_state().resolve_item(
        session.ib_shop_catalog(),
        entry.class_no,
        entry.page,
        entry.index,
    );
    let total = u64::from(entry.buy_count).saturating_mul(u64::from(entry.want_count));
    let unit = ib_currency_label(item);
    let name = item.map(|i| i.name.trim()).filter(|n| !n.is_empty());
    match (name, total > 0) {
        (Some(name), true) => format!("{name} x{} ({total} {unit})", entry.buy_count),
        (Some(name), false) => format!("{name} x{}", entry.buy_count),
        (None, true) => format!("{} item(s) ({total} {unit})", entry.buy_count),
        (None, false) => format!("{} item(s)", entry.buy_count),
    }
}

fn format_ib_purchase_result(
    session: &GameSession,
    purchased: &[IbLastPayEntry],
    failed_count: usize,
    last_err: Option<&str>,
) -> String {
    let mut msg = if let [single] = purchased {
        format!("Purchased {}", format_ib_purchase_line(session, single))
    } else {
        let mut out = format!("Purchased {} items:", purchased.len());
        for entry in purchased {
            let _ = write!(out, "\n- {}", format_ib_purchase_line(session, entry));
        }
        out
    };
    if failed_count > 0 {
        if let Some(err) = last_err {
            let _ = write!(msg, "\n{failed_count} item(s) failed: {err}");
        } else {
            let _ = write!(msg, "\n{failed_count} item(s) failed");
        }
    }
    msg
}

fn category_tab(id: u8) -> IbShopTab {
    if id == 0 {
        IbShopTab::Silver
    } else {
        IbShopTab::OtherType(id)
    }
}

fn sync_categories(
    screen: &mut OpenScreen,
    sorts: &[jx2_item::IbSortCategory],
    state: &IbShopUiState,
    pak_source: Option<&Rc<RefCell<PakSpriteSource>>>,
) {
    let nav = screen.hash == LEGACY_IB_NAV_HASH;
    let (prefix, count, offset) = if nav {
        const CAPTION: &str = "Ngự các — Chọn cửa hàng";
        if let Some(id) = screen.tree.find("txtCaption") {
            if let Some(w) = screen.tree.widget_mut(id) {
                if w.props.get_text("$Text").as_deref() != Some(CAPTION) {
                    w.props.insert("$Text", RawValue::text(CAPTION));
                }
            }
        }
        ("BtnShop", NAV_SLOTS, 0)
    } else {
        for (name, flag, on) in [
            (
                "BtnNavigation",
                WidgetFlags::CHECKED,
                state.active_tab == IbShopTab::Navigation,
            ),
            (
                "BtnCurPay",
                WidgetFlags::CHECKED,
                state.active_tab == IbShopTab::CurPay,
            ),
            (
                "BtnLastPay",
                WidgetFlags::CHECKED,
                state.active_tab == IbShopTab::LastPay,
            ),
            (
                "BtnForward",
                WidgetFlags::DISABLED,
                state.tab_scroll_offset == 0,
            ),
            (
                "BtnBack",
                WidgetFlags::DISABLED,
                state.tab_scroll_offset >= sorts.len().saturating_sub(state.max_visible_tabs),
            ),
        ] {
            if let Some(id) = screen.tree.find(name) {
                if let Some(w) = screen.tree.widget_mut(id) {
                    w.flags.set(flag, on);
                }
            }
        }
        (
            "BtnInfoPad",
            state.max_visible_tabs,
            state.tab_scroll_offset,
        )
    };
    let template = screen
        .tree
        .find(prefix)
        .and_then(|id| screen.tree.widget(id))
        .and_then(|w| w.props.get("Image"))
        .cloned();
    for i in 0..count {
        let name = format!("{prefix}_{i}");
        let sort = sorts.get(offset + i);
        set_widget_visible(screen, &name, sort.is_some());
        let Some(sort) = sort else { continue };
        let script = if sort.sort_id == 0 {
            SCRIPT_IB_TAB_SILVER.to_owned()
        } else {
            format!("{SCRIPT_IB_TAB_SORT_PREFIX}{}", sort.sort_id)
        };
        set_widget_button(screen, &name, Some(&script));
        let Some(id) = screen.tree.find(&name) else {
            continue;
        };
        let Some(w) = screen.tree.widget_mut(id) else {
            continue;
        };
        let mut label = sort.name.as_str();
        if nav {
            if let Some(path) = state.nav_icon_paths.get(&sort.sort_id).filter(|path| {
                crate::host::sprite_exists_in_pak(pak_source, jx2_vfs::hash_bytes(path))
            }) {
                w.props.insert("Image", RawValue::raw(path.as_slice()));
                w.props.insert("Frame", RawValue::text("0"));
                label = "";
            } else if let Some(image) = template.clone() {
                w.props.insert("Image", image);
            }
        } else {
            w.flags.set(
                WidgetFlags::CHECKED,
                state.active_tab == category_tab(sort.sort_id),
            );
        }
        w.props.insert("$Label", RawValue::text(label));
        w.props
            .insert("$Tip", RawValue::text(sort.description.as_str()));
    }
}

fn place_items_in_grid(items: &[IbShopItem]) -> [Option<&IbShopItem>; CARD_COUNT] {
    let mut slots = [None; CARD_COUNT];
    for item in items.iter().take(CARD_COUNT) {
        let preferred = match (item.x, item.y) {
            (1..=3, 1..=4) => Some(usize::from((item.y - 1) * 3 + item.x - 1)),
            _ => None,
        };
        if let Some(i) = preferred
            .filter(|&i| slots[i].is_none())
            .or_else(|| slots.iter().position(Option::is_none))
        {
            slots[i] = Some(item);
        }
    }
    slots
}

fn set_item_icon(
    screen: &mut OpenScreen,
    name: &str,
    key: ItemKey,
    catalog: Option<&ItemCatalog>,
    pak_source: Option<&Rc<RefCell<PakSpriteSource>>>,
) {
    let path = catalog
        .and_then(|c| c.get(key))
        .and_then(ItemTemplate::resource_path)
        .filter(|path| {
            !path.is_empty()
                && (pak_source.is_none()
                    || crate::host::sprite_exists_in_pak(pak_source, jx2_vfs::hash_bytes(path)))
        });
    set_widget_visible(screen, name, path.is_some());
    if let (Some(path), Some(id)) = (path, screen.tree.find(name)) {
        if let Some(w) = screen.tree.widget_mut(id) {
            w.props.insert("Image", RawValue::raw(path));
            w.props.insert("Frame", RawValue::text("0"));
        }
    }
}

fn set_multiplier(screen: &mut OpenScreen, name: &str, prefix: &str, value: u32) {
    set_widget_visible(screen, name, value > 0);
    if value > 0 {
        set_text_prop(screen, name, &format!("{prefix}{value}"));
    }
}

impl IbShopUiState {
    fn render_grid(
        &mut self,
        screen: &mut OpenScreen,
        view: &jx2_app::IbShopView,
        session: &GameSession,
        pak_source: Option<&Rc<RefCell<PakSpriteSource>>>,
    ) {
        self.slot_targets.fill(None);
        let mut prices = [0; CARD_COUNT];
        let (caption, page, total) = match self.active_tab {
            IbShopTab::CurPay | IbShopTab::LastPay => {
                let current = self.active_tab == IbShopTab::CurPay;
                let (index, len, caption) = if current {
                    (
                        &mut self.cur_pay_page,
                        self.cart.len(),
                        "Vật phẩm mua lần này ",
                    )
                } else {
                    (
                        &mut self.last_pay_page,
                        self.last_pay.len(),
                        "Vật phẩm mua lần trước",
                    )
                };
                let pages = len.div_ceil(CARD_COUNT);
                *index = (*index).min(pages.saturating_sub(1));
                let offset = *index * CARD_COUNT;
                for (i, price) in prices.iter_mut().enumerate().take(len - offset) {
                    let (target, cost) = if current {
                        let e = &self.cart[offset + i];
                        ((e.sort, e.page, e.pos), e.want_count)
                    } else {
                        let e = &self.last_pay[offset + i];
                        ((e.class_no, e.page, e.index), e.want_count)
                    };
                    self.slot_targets[i] = Some(target);
                    *price = cost;
                }
                (caption, (*index + 1).min(pages), pages)
            }
            _ => {
                self.slot_targets = place_items_in_grid(&view.page_items)
                    .map(|item| item.map(|i| (i.sort, i.page, i.pos)));
                let caption = view
                    .sorts
                    .iter()
                    .find(|s| s.sort_id == self.active_sort)
                    .map_or("", |s| s.description.as_str());
                (
                    caption,
                    usize::from(view.active_page),
                    view.available_pages.len().max(1),
                )
            }
        };
        set_text_prop(screen, "txtCaption", caption);
        set_text_prop(screen, "txtPage", &format!("{page}/{total}"));
        let selected = self.selected_target();
        set_widget_visible(screen, "NoItemMsg", selected.is_none());
        set_widget_visible(screen, "ImgBig", false);
        set_widget_visible(screen, "ImgSmall", false);
        set_text_prop(screen, "ItemName", "");
        set_widget_visible(screen, "BigExpMp", false);
        set_widget_visible(screen, "BigJJMp", false);
        for (slot, &target) in self.slot_targets.iter().enumerate() {
            for name in IB_CARD_TEMPLATES {
                set_widget_visible(screen, &format!("{name}_{slot}"), target.is_some());
            }
            let Some((sort, page, pos)) = target else {
                continue;
            };
            let item =
                session
                    .ib_shop_state()
                    .resolve_item(session.ib_shop_catalog(), sort, page, pos);
            let name = item.map_or_else(|| format!("Item #{pos}"), |i| i.name.clone());
            let qty = self
                .cart
                .iter()
                .find(|e| (e.sort, e.page, e.pos) == (sort, page, pos))
                .map_or(0, |e| e.buy_count);
            let price = item.map_or(prices[slot], |i| i.want_count);
            let info = item
                .filter(|i| !i.info.is_empty())
                .map_or_else(|| format!("{price} Xu"), |i| i.info.clone());
            let exp = item.map_or(0, |i| i.exp_multiple);
            let coin = item.map_or(0, |i| i.jinjuan_multiple);
            set_text_prop(screen, &format!("txtItemType_{slot}"), &name);
            set_text_prop(screen, &format!("txtPrice_{slot}"), &info);
            set_text_prop(screen, &format!("editSrcCount_{slot}"), &qty.to_string());
            set_text_prop(
                screen,
                &format!("txtDesCount_{slot}"),
                &(u64::from(qty) * u64::from(price)).to_string(),
            );
            set_multiplier(screen, &format!("txtExpMp_{slot}"), "E", exp);
            set_multiplier(screen, &format!("txtJJMp_{slot}"), "C", coin);
            let icon = format!("ItemImg_{slot}");
            if let Some(i) = item {
                set_item_icon(
                    screen,
                    &icon,
                    i.give_item,
                    session.item_catalog(),
                    pak_source,
                );
            } else {
                set_widget_visible(screen, &icon, false);
            }
            if selected == target {
                set_text_prop(screen, "ItemName", &name);
                set_multiplier(screen, "BigExpMp", "Exp x ", exp);
                set_multiplier(screen, "BigJJMp", "Coin x ", coin);
                if let Some(i) = item {
                    set_item_icon(
                        screen,
                        "ImgSmall",
                        i.give_item,
                        session.item_catalog(),
                        pak_source,
                    );
                }
            }
        }
    }
}
fn expand_rich_text(
    screen: &OpenScreen,
    name: &str,
    part: &mut jx2_ui::DrawList,
    metrics: &dyn TextMetrics,
) {
    use jx2_ui::DrawItem;
    let Some(id) = screen.tree.find(name) else {
        return;
    };
    let Some((index, cmd)) = part
        .items
        .iter()
        .enumerate()
        .find_map(|(i, item)| match item {
            DrawItem::Text(cmd) if cmd.widget == id => Some((i, cmd.clone())),
            _ => None,
        })
    else {
        return;
    };
    // The shared emitter defers markup parsing until rendering.
    let rich = jx2_ui::render::renderer::styled_rich_text(&cmd, &jx2_text::TextContext::default());
    let width: i32 = rich
        .spans
        .iter()
        .map(|s| metrics.advance(&s.text, cmd.font))
        .sum();
    let remaining = (cmd.rect.width - width).max(0);
    let mut x = cmd.rect.x
        + match cmd.h_align {
            1 => remaining / 2,
            2 => remaining,
            _ => 0,
        };
    part.stats.texts += rich.spans.len().saturating_sub(1);
    part.items.splice(
        index..=index,
        rich.spans.into_iter().map(|span| {
            let mut run = cmd.clone();
            let color = span.style.color;
            run.color = [color.r, color.g, color.b];
            run.h_align = 0;
            run.rect.x = x;
            x += metrics.advance(&span.text, cmd.font);
            run.text = span.text.into();
            DrawItem::Text(run)
        }),
    );
}

fn bind_ib_buttons(screen: &mut OpenScreen, pak_source: Option<&Rc<RefCell<PakSpriteSource>>>) {
    if let Some(w) = screen.tree.widget_mut(screen.root) {
        if w.class == WndClass::WndWindow
            && w.props.get_bytes("Image").is_some_and(|b| !b.is_empty())
        {
            w.class = WndClass::WndImage;
        }
        w.flags.remove(WidgetFlags::DUMMY);
        if is_ib_child_pad_hash(screen.hash) {
            w.flags.insert(WidgetFlags::PENETRABLE);
        }
    }
    if screen.hash == LEGACY_IB_PREVIEW_HASH {
        if screen.tree.find("BtnClose").is_some() {
            set_widget_button(screen, "BtnClose", Some(SCRIPT_IB_PREVIEW_CLOSE));
        }
        if screen.tree.find("BtnTurnLeft").is_some() {
            set_widget_button(screen, "BtnTurnLeft", Some(SCRIPT_IB_PREVIEW_LEFT));
        }
        if screen.tree.find("BtnTurnRight").is_some() {
            set_widget_button(screen, "BtnTurnRight", Some(SCRIPT_IB_PREVIEW_RIGHT));
        }
        set_widget_button(screen, "BtnVirtual", Some(SCRIPT_IB_PREVIEW_TOGGLE_ACTION));
        strip_missing_sprites(screen, |hash| {
            crate::host::sprite_exists_in_pak(pak_source, hash)
        });
        return;
    }
    if screen.tree.find("BtnOpen").is_some() {
        set_widget_button(screen, "BtnOpen", Some(SCRIPT_IB_OPEN));
    }
    if screen.tree.find("BtnLockStore").is_some() {
        set_widget_button(screen, "BtnLockStore", Some(SCRIPT_IB_LOCK_STORE));
    }
    super::ui_helpers::set_widget_visible(screen, "BtnNewServ", false);
    if screen.tree.find("BtnClose").is_some() {
        set_widget_button(screen, "BtnClose", Some(SCRIPT_IB_CLOSE));
    }
    if screen.hash == LEGACY_IB_FRAME_HASH {
        if screen.tree.find("BtnNavigation").is_some() {
            set_widget_button(screen, "BtnNavigation", Some(SCRIPT_IB_TAB_NAV));
        }
        set_widget_button(screen, "BtnForward", Some(SCRIPT_IB_TAB_SCROLL_PREV));
        set_widget_button(screen, "BtnBack", Some(SCRIPT_IB_TAB_SCROLL_NEXT));
        if screen.tree.find("BtnCurPay").is_some() {
            set_widget_button(screen, "BtnCurPay", Some(SCRIPT_IB_TAB_CUR_PAY));
        }
        if screen.tree.find("BtnLastPay").is_some() {
            set_widget_button(screen, "BtnLastPay", Some(SCRIPT_IB_TAB_LAST_PAY));
        }
    } else if screen.hash == IB_FRAME_PANEL_HASH && screen.tree.find("BtnNavigation").is_some() {
        set_widget_button(screen, "BtnNavigation", Some(SCRIPT_IB_NEXT_SORT));
    } else if screen.hash == LEGACY_IB_OTHER_TYPE_HASH {
        for slot in 0..CARD_COUNT {
            for (name, prefix) in [
                ("imgTrade", SCRIPT_IB_SELECT_SLOT_PREFIX),
                ("ItemImg", SCRIPT_IB_PREVIEW_SLOT_PREFIX),
                ("btnInsCount", SCRIPT_IB_SLOT_INC_PREFIX),
                ("btnDecCount", SCRIPT_IB_SLOT_DEC_PREFIX),
            ] {
                set_widget_button(
                    screen,
                    &format!("{name}_{slot}"),
                    Some(&format!("{prefix}{slot}")),
                );
            }
        }
        for name in ["ImgSmall", "ImgBig"] {
            if screen.tree.find(name).is_some() {
                set_widget_button(screen, name, Some(SCRIPT_IB_PREVIEW_OPEN));
            }
        }
    } else if screen.hash == LEGACY_IB_SILVER_HASH {
        for idx in 0..2 {
            for (name, prefix) in [
                ("btnDecCount", SCRIPT_IB_SILVER_DEC_PREFIX),
                ("btnInsCount", SCRIPT_IB_SILVER_INC_PREFIX),
            ] {
                set_widget_button(
                    screen,
                    &format!("{name}_{idx:02}"),
                    Some(&format!("{prefix}{idx}")),
                );
            }
        }
    }
    if screen.tree.find("BtnConfirm").is_some() {
        set_widget_button(screen, "BtnConfirm", Some(SCRIPT_IB_CONFIRM));
    }
    if screen.hash != LEGACY_IB_OTHER_TYPE_HASH && screen.tree.find("imgTrade").is_some() {
        set_widget_button(screen, "imgTrade", Some(SCRIPT_IB_CONFIRM));
    }
    if screen.tree.find("BtnPreviousPage").is_some() {
        set_widget_button(screen, "BtnPreviousPage", Some(SCRIPT_IB_PREV_PAGE));
    }
    if screen.tree.find("BtnNextPage").is_some() {
        set_widget_button(screen, "BtnNextPage", Some(SCRIPT_IB_NEXT_PAGE));
    }
    if screen.tree.find("btnDecCount").is_some() {
        set_widget_button(screen, "btnDecCount", Some(SCRIPT_IB_DEC_COUNT));
    }
    if screen.tree.find("btnInsCount").is_some() {
        set_widget_button(screen, "btnInsCount", Some(SCRIPT_IB_INC_COUNT));
    }
    if screen.tree.find("BtnNextItem").is_some() {
        set_widget_button(screen, "BtnNextItem", Some(SCRIPT_IB_NEXT_ITEM));
    }
    strip_missing_sprites(screen, |hash| {
        crate::host::sprite_exists_in_pak(pak_source, hash)
    });
}

impl ParityScreenModule for IbShopUiState {
    fn default_layouts(&self, docs: &mut Vec<LayoutDoc>) {
        docs.push(parse_layout(IB_FRAME_INI, IB_FRAME_PANEL_HASH));
        docs.push(parse_layout(IB_MAIN_BUTTON_INI, IB_MAIN_BUTTON_PANEL_HASH));
    }

    fn load_layouts(&self, archives: &[PakArchive], docs: &mut Vec<LayoutDoc>) {
        for hash in [
            LEGACY_IB_MAIN_BUTTON_HASH,
            LEGACY_IB_NAV_HASH,
            LEGACY_IB_FRAME_HASH,
            LEGACY_IB_OTHER_TYPE_HASH,
            LEGACY_IB_SILVER_HASH,
            LEGACY_IB_RESULT_HASH,
            LEGACY_IB_PREVIEW_HASH,
        ] {
            if let Some(archive) = archives.iter().find(|pak| pak.contains_hash(hash)) {
                if let Ok(doc) = jx2_ui::load_layout_from_pak(archive, hash) {
                    let prepared = match hash {
                        LEGACY_IB_FRAME_HASH => prepare_ib_frame_doc(&doc),
                        LEGACY_IB_NAV_HASH => prepare_ib_nav_doc(&doc),
                        LEGACY_IB_OTHER_TYPE_HASH => prepare_ib_other_type_doc(&doc),
                        LEGACY_IB_SILVER_HASH => prepare_ib_silver_doc(&doc),
                        LEGACY_IB_RESULT_HASH => prepare_ib_result_doc(&doc),
                        LEGACY_IB_PREVIEW_HASH => prepare_ib_preview_doc(&doc),
                        _ => prepare_legacy_parity_doc(&doc, hash),
                    };
                    docs.push(prepared);
                }
            }
        }
    }

    fn bind_widgets(
        &self,
        screen: &mut OpenScreen,
        pak_source: Option<&Rc<RefCell<PakSpriteSource>>>,
    ) {
        if Self::is_own_screen_hash(screen.hash) {
            bind_ib_buttons(screen, pak_source);
        }
    }

    fn hides_party_hud(&self, screen: &OpenScreen) -> bool {
        Self::is_frame_hash(screen.hash)
    }

    fn handle_open_target(
        &mut self,
        target: OpenTarget,
        _raw_target: &str,
        ctx: &mut ParityModuleCtx<'_>,
    ) -> bool {
        if target != OpenTarget::IbShop {
            return false;
        }
        self.reconcile_open_state(ctx.shell);
        if self.is_open {
            self.close_ib_frame(ctx.shell);
        } else {
            self.open_ib_frame(ctx);
        }
        true
    }

    fn handle_ui_action(&mut self, action: &UiAction, ctx: &mut ParityModuleCtx<'_>) -> bool {
        self.reconcile_open_state(ctx.shell);
        let UiAction::RunScript(script) = action else {
            return false;
        };
        match script.as_str() {
            SCRIPT_IB_OPEN => {
                if self.is_open {
                    self.close_ib_frame(ctx.shell);
                } else {
                    self.open_ib_frame(ctx);
                }
                true
            }
            SCRIPT_IB_CLOSE => {
                self.close_ib_frame(ctx.shell);
                true
            }
            SCRIPT_IB_CONFIRM => self.checkout_selected(ctx),

            SCRIPT_IB_PREV_PAGE => {
                self.step_page(ctx.session, -1);
                true
            }
            SCRIPT_IB_NEXT_PAGE => {
                self.step_page(ctx.session, 1);
                true
            }
            SCRIPT_IB_DEC_COUNT => {
                self.quantity = self.quantity.saturating_sub(1).max(1);
                true
            }
            SCRIPT_IB_INC_COUNT => {
                self.quantity = self.quantity.saturating_add(1).min(999);
                true
            }
            SCRIPT_IB_TAB_SCROLL_PREV => {
                self.tab_scroll_offset = self.tab_scroll_offset.saturating_sub(1);
                true
            }
            SCRIPT_IB_TAB_SCROLL_NEXT => {
                let len = self.project_active_view(ctx.session).sorts.len();
                self.tab_scroll_offset =
                    (self.tab_scroll_offset + 1).min(len.saturating_sub(self.max_visible_tabs));
                true
            }
            SCRIPT_IB_TAB_NAV => {
                self.switch_tab(IbShopTab::Navigation, ctx);
                true
            }
            SCRIPT_IB_TAB_SILVER => {
                self.switch_tab(IbShopTab::Silver, ctx);
                true
            }
            SCRIPT_IB_TAB_CUR_PAY => {
                self.switch_tab(IbShopTab::CurPay, ctx);
                true
            }
            SCRIPT_IB_TAB_LAST_PAY => {
                self.switch_tab(IbShopTab::LastPay, ctx);
                true
            }
            SCRIPT_IB_PREVIEW_OPEN => {
                if let Some(target) = self.selected_target() {
                    self.preview_target(target, ctx);
                }
                true
            }
            SCRIPT_IB_PREVIEW_TOGGLE_ACTION => {
                self.preview_action_selected = !self.preview_action_selected;
                true
            }
            SCRIPT_IB_PREVIEW_CLOSE => {
                self.close_preview_shell(ctx.shell);
                true
            }
            SCRIPT_IB_PREVIEW_LEFT => {
                self.preview_yaw_step = self.preview_yaw_step.wrapping_sub(1);
                true
            }
            SCRIPT_IB_PREVIEW_RIGHT => {
                self.preview_yaw_step = self.preview_yaw_step.wrapping_add(1);
                true
            }
            SCRIPT_IB_NEXT_SORT => {
                let sorts = self.project_active_view(ctx.session).sorts;
                let cur = self.active_sort;
                let next = sorts
                    .iter()
                    .filter(|s| s.sort_id >= 1)
                    .find(|s| s.sort_id > cur)
                    .or_else(|| sorts.iter().find(|s| s.sort_id >= 1))
                    .map_or(cur.saturating_add(1).max(1), |s| s.sort_id);
                self.switch_tab(IbShopTab::OtherType(next), ctx);
                true
            }
            SCRIPT_IB_NEXT_ITEM => {
                self.step_selection(ctx.session, 1);
                true
            }
            other => {
                if let Some(rest) = other.strip_prefix(SCRIPT_IB_TAB_SORT_PREFIX) {
                    let sort = rest.parse::<u8>().unwrap_or(1).max(1);
                    self.switch_tab(IbShopTab::OtherType(sort), ctx);
                    true
                } else {
                    self.handle_slot_script(other, ctx)
                }
            }
        }
    }

    fn on_input(
        &mut self,
        event: &InputEvent,
        ctx: &mut ParityModuleCtx<'_>,
        _result: &mut ShellResult,
    ) -> bool {
        self.reconcile_open_state(ctx.shell);
        if !self.is_open || ctx.shell.has_modal() || ctx.shell.has_focused_edit() {
            return false;
        }
        let has_active_frame = ctx
            .shell
            .screens()
            .iter()
            .rev()
            .any(|s| Self::is_frame_hash(s.hash) && ctx.shell.accepts_input(s.id));
        if !has_active_frame {
            return false;
        }
        match event {
            InputEvent::KeyDown {
                code: KeyCode::ArrowUp,
                is_repeat: false,
            } => self.step_selection(ctx.session, -1),
            InputEvent::KeyDown {
                code: KeyCode::ArrowDown,
                is_repeat: false,
            } => self.step_selection(ctx.session, 1),
            _ => false,
        }
    }

    fn on_parity_s2c(&mut self, event: &ParityS2cEvent, ctx: &mut ParityModuleCtx<'_>) -> bool {
        match event {
            ParityS2cEvent::OpenIbShop(_) => {
                if can_open_ib_shop(ctx.shell, ctx.session) {
                    self.open_ib_frame(ctx);
                }
                true
            }
            ParityS2cEvent::IbShopSortListSync(_) => {
                let view = self.project_active_view(ctx.session);
                self.tab_scroll_offset = self
                    .tab_scroll_offset
                    .min(view.sorts.len().saturating_sub(self.max_visible_tabs));
                if self.is_open
                    && matches!(self.active_tab,IbShopTab::OtherType(id) if !view.sorts.iter().any(|s|s.sort_id==id))
                {
                    self.switch_tab(
                        view.sorts
                            .first()
                            .map_or(IbShopTab::Navigation, |s| category_tab(s.sort_id)),
                        ctx,
                    );
                }
                true
            }
            ParityS2cEvent::IbShopPageSync(pkt) => {
                self.reconcile_cart_for_page(ctx.session, pkt);
                true
            }
            _ => false,
        }
    }

    fn tick(&mut self, ctx: &mut ParityModuleCtx<'_>, _metrics: &dyn TextMetrics) {
        self.reconcile_open_state(ctx.shell);
        let can_open = can_open_ib_shop(ctx.shell, ctx.session);
        if !can_open && self.is_open {
            self.close_ib_frame(ctx.shell);
        }
        let secs = ctx.session.quest_store().task_value(0x339).max(0);
        let plus = ctx.session.quest_store().task_value(0x33b) != 0;
        let (h, m, s) = (secs / 3600, (secs % 3600) / 60, secs % 60);
        let lock_text = if plus {
            format!("+{h:02}:{m:02}:{s:02}")
        } else {
            format!("{h:02}:{m:02}:{s:02}")
        };
        for screen in ctx.shell.screens_mut() {
            if matches!(
                screen.hash,
                LEGACY_IB_MAIN_BUTTON_HASH | IB_MAIN_BUTTON_PANEL_HASH
            ) {
                super::ui_helpers::set_widget_enabled(screen, "BtnOpen", can_open);
                set_widget_visible(screen, "BtnNewServ", false);
                set_text_prop(screen, "txtLockRemainTime", &lock_text);
            }
        }
        if !self.is_open {
            return;
        }
        let child_hash = self.active_tab.pad_hash();
        position_child_pad(ctx.shell, child_hash);
        if let (Some(f_idx), Some(c_idx)) = (
            ctx.shell
                .screens()
                .iter()
                .position(|s| is_ib_frame_hash(s.hash)),
            ctx.shell
                .screens()
                .iter()
                .position(|s| s.hash == child_hash),
        ) {
            if f_idx > c_idx {
                let _ = ctx.shell.open(child_hash);
            }
        }
        if let Some(preview_idx) = ctx
            .shell
            .screens()
            .iter()
            .position(|s| s.hash == LEGACY_IB_PREVIEW_HASH)
        {
            let top_ib_idx = ctx
                .shell
                .screens()
                .iter()
                .rposition(|s| is_ib_frame_hash(s.hash) || s.hash == child_hash);
            if top_ib_idx.is_some_and(|top| preview_idx < top) {
                let _ = ctx.shell.open(LEGACY_IB_PREVIEW_HASH);
            }
        }

        let vip_level = ctx.session.quest_store().task_value(0xc3f);
        let vip_exp = ctx.session.quest_store().task_value(0xc40);
        let (vip_lvl_text, vip_exp_text) =
            format_vip_display(vip_level, vip_exp, &self.vip_thresholds);
        let gold_coin = ctx.session.local_ib_gold_coin();
        let cart_cost: u64 = self
            .cart
            .iter()
            .map(|e| u64::from(e.want_count).saturating_mul(u64::from(e.buy_count)))
            .sum();
        let frame_balance_text = format!("<color=cyan>{gold_coin}(<color=red>-{cart_cost}<color>)");

        let bag_silver = ctx.session.silver_ledger().bag_silver();
        let little_yinpiao = 0; // TODO(U-IB-1): wire Little Yinpiao S2C balance sync
        let big_yinpiao = 0; // TODO(U-IB-1): wire Big Yinpiao S2C balance sync
        let silver_balance_text =
            format!("Silver: {bag_silver} | Yinpiao: {little_yinpiao}/{big_yinpiao}");

        let view = self.project_active_view(ctx.session);
        self.tab_scroll_offset = self
            .tab_scroll_offset
            .min(view.sorts.len().saturating_sub(self.max_visible_tabs));
        let result_text = if !self.last_result_text.is_empty() {
            self.last_result_text.clone()
        } else {
            self.status_banner.clone().unwrap_or_default()
        };

        for screen in ctx.shell.screens_mut() {
            match screen.hash {
                LEGACY_IB_FRAME_HASH | IB_FRAME_PANEL_HASH => {
                    if screen.hash == LEGACY_IB_FRAME_HASH {
                        sync_categories(screen, &view.sorts, self, ctx.pak_source);
                    }
                    set_text_prop(screen, "TxtVipLevel", &vip_lvl_text);
                    set_text_prop(screen, "TxtVipExp", &vip_exp_text);
                    set_text_prop(screen, "txtResult", &frame_balance_text);
                }
                LEGACY_IB_NAV_HASH => sync_categories(screen, &view.sorts, self, ctx.pak_source),
                LEGACY_IB_OTHER_TYPE_HASH => {
                    self.render_grid(screen, &view, ctx.session, ctx.pak_source)
                }
                LEGACY_IB_SILVER_HASH => {
                    let caption = view
                        .sorts
                        .iter()
                        .find(|s| s.sort_id == 0)
                        .map_or("", |s| s.description.as_str());
                    set_text_prop(screen, "txtCaption", caption);
                    for (idx, count) in self.silver_counts.iter().enumerate() {
                        let item = view.page_items.get(idx);
                        let name = item.map_or("", |i| i.name.as_str());
                        set_label_prop(screen, &format!("txtItem_{idx:02}"), name);
                        set_text_prop(screen, &format!("txtItem_{idx:02}"), name);
                        set_text_prop(
                            screen,
                            &format!("txtItemInfo_{idx:02}"),
                            item.map_or("", |i| i.info.as_str()),
                        );
                        set_text_prop(
                            screen,
                            &format!("editSrcCount_{idx:02}"),
                            &count.to_string(),
                        );
                        let subtotal =
                            u64::from(*count) * u64::from(item.map_or(0, |i| i.want_count));
                        set_text_prop(
                            screen,
                            &format!("txtDecCount_{idx:02}"),
                            &subtotal.to_string(),
                        );
                    }
                    set_text_prop(screen, "txtResult", &silver_balance_text);
                }
                LEGACY_IB_RESULT_HASH => {
                    set_text_prop(screen, "OutputResult", &result_text);
                }
                _ => {}
            }
        }
    }

    fn draw_screen_overlay(
        &self,
        screen: &OpenScreen,
        part: &mut jx2_ui::DrawList,
        _viewport: (i32, i32),
        _session: &GameSession,
        _last_cursor: PointI,
        metrics: &dyn TextMetrics,
    ) {
        match screen.hash {
            LEGACY_IB_FRAME_HASH => expand_rich_text(screen, "txtResult", part, metrics),
            LEGACY_IB_OTHER_TYPE_HASH => {
                for slot in 0..CARD_COUNT {
                    expand_rich_text(screen, &format!("txtPrice_{slot}"), part, metrics);
                }
            }
            _ => {}
        }
    }
    fn reset(&mut self) {
        self.selected_pay_target = None;
        self.cur_pay_page = 0;
        self.last_pay_page = 0;
        self.slot_targets.fill(None);
        self.silver_counts = [0; 2];
        self.is_open = false;
        self.active_sort = 1;
        self.active_page = 1;
        self.selected_pos = 0;
        self.quantity = 1;
        self.status_banner = None;
        self.active_tab = IbShopTab::Navigation;
        self.cart.clear();
        self.last_pay.clear();
        self.last_result_text.clear();
        self.vip_thresholds.clear();
        self.tab_scroll_offset = 0;
        self.max_visible_tabs = DEFAULT_TABS;
        self.nav_icon_paths.clear();
        self.preview_yaw_step = 0;
        self.preview_try_on = None;
        self.preview_action_selected = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jx2_item::{default_profile_rooms, EquipmentSlot, EQUIP_SLOT_COUNT};
    use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
    use jx2_protocol::{
        C2sNotifyBig, C2sNotifyEnvelope, ClientPacket, IbShopWireComponent, ProtocolDispatcher,
        S2cIbShopPageEntry, S2cIbShopPageSync, S2cIbShopSortEntry, S2cIbShopSortListSync,
        S2cNpcTagValueSync, ServerPacket,
    };
    use jx2_ui::widgets::MemoryClipboard;
    use jx2_ui::LayoutLoader;
    use jx2_vfs::{FindFileMode, VirtualFileSystem};
    use jx2_world::WorldSimulation;
    use std::path::PathBuf;
    use std::sync::Arc;

    fn seed_ib_gold_coin(session: &mut GameSession, player_id: u32, amount: u32) {
        let mut d = ProtocolDispatcher::new();
        let sync_player = ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
            player_id,
            sex: u8::from(RoleSex::Male),
            figure: 1,
            level: 45,
            camp: 1,
            raw_0b: 0,
            aux_0c: 0,
            exp_low: 0,
            exp_high: 0,
            stat_15: 0,
            stat_17: 0,
            stat_19: 0,
            stat_1b: 0,
            stat_1d: 0,
            field_1f: 0,
            life: 100,
            field_27: 0,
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
            name: "IbTester".to_string(),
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
        }));
        let bytes = d.encode_s2c(&sync_player).unwrap().to_vec();
        assert!(session.feed_network_frame(&bytes));

        let coin_sync = ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
            npc_id: player_id,
            pairs: vec![
                (0x59, (amount & 0xffff) as u16),
                (0x5a, (amount >> 16) as u16),
            ],
        });
        let bytes = d.encode_s2c(&coin_sync).unwrap().to_vec();
        assert!(session.feed_network_frame(&bytes));
        assert_eq!(session.local_ib_gold_coin(), amount);
        let _ = session.drain_outbound_packets();
    }

    #[test]
    fn can_open_ib_shop_blocked_when_information2_or_msg_sel_open() {
        use crate::npc_dialog_panel::{
            LEGACY_NPC_MSG_SEL_HASH, LEGACY_NPC_TALK_INFO2_HASH, NPC_MSG_SEL_HASH,
        };

        let client_path = PathBuf::from(r"D:\Games\Volam\Client-2021-Offline-Original");
        if !client_path.is_dir() {
            return;
        }
        let data_dir = jx2_vfs::resolve_or_default_child(&client_path, "data");
        let mut vfs = VirtualFileSystem::new(&client_path, FindFileMode::PakFirst);
        for pak_name in ["update_c.pak"]
            .into_iter()
            .chain(jx2_world::NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied())
        {
            let pak_path = jx2_vfs::resolve_or_default_child(&data_dir, pak_name);
            vfs.add_package(PakArchive::open(pak_path).expect("open pak"));
        }
        let session = GameSession::new(WorldSimulation::new(Arc::new(vfs)).expect("sim"));

        let hashes = [
            LEGACY_NPC_TALK_INFO2_HASH,
            LEGACY_NPC_MSG_SEL_HASH,
            NPC_MSG_SEL_HASH,
        ];
        let docs = hashes
            .into_iter()
            .map(|hash| {
                parse_layout(
                    b"[Main]\n._WndType=WndWindow\nWidth=100\nHeight=100\n",
                    hash,
                )
            })
            .collect();
        let mut shell = DawnUiShell::new(
            LayoutLoader::from_docs(docs),
            (800, 600),
            Box::new(MemoryClipboard::default()),
        );

        assert!(can_open_ib_shop(&shell, &session));
        for hash in hashes {
            assert!(shell.open_modal(hash), "failed to open {hash:#010x}");
            assert!(
                !can_open_ib_shop(&shell, &session),
                "{hash:#010x} must block IBShop"
            );
            assert_eq!(shell.close_top(), Some(hash));
            assert!(can_open_ib_shop(&shell, &session));
        }
    }

    #[test]
    fn ibshop_checkout_reads_bag_coins_and_emits_c2s_0x55_sub_0x00() {
        let client_path = PathBuf::from(r"D:\Games\Volam\Client-2021-Offline-Original");
        if !client_path.is_dir() {
            return;
        }
        let data_dir = jx2_vfs::resolve_or_default_child(&client_path, "data");
        let mut vfs = VirtualFileSystem::new(&client_path, FindFileMode::PakFirst);
        for pak_name in ["update_c.pak"]
            .into_iter()
            .chain(jx2_world::NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied())
        {
            let pak_path = jx2_vfs::resolve_or_default_child(&data_dir, pak_name);
            let archive = PakArchive::open(pak_path).expect("open pak");
            vfs.add_package(archive);
        }
        let vfs = Arc::new(vfs);

        let mut state = IbShopUiState::default();

        let mut docs = Vec::new();
        state.default_layouts(&mut docs);
        let mut shell = DawnUiShell::new(
            LayoutLoader::from_docs(docs),
            (800, 600),
            Box::new(MemoryClipboard::default()),
        );
        let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("sim");
        let mut session = GameSession::new(sim);
        let slots: Vec<_> = (0..EQUIP_SLOT_COUNT as u8)
            .map(EquipmentSlot::new)
            .collect();
        session
            .configure_items(&vfs, &default_profile_rooms(), &slots)
            .expect("configure items");

        seed_ib_gold_coin(&mut session, 901, 120);
        {
            let mut d = ProtocolDispatcher::new();
            let sorts = ServerPacket::IbShopSortListSync(S2cIbShopSortListSync {
                sorts: vec![
                    S2cIbShopSortEntry {
                        page_count: 1,
                        name: "Silver".into(),
                        desc: String::new(),
                    },
                    S2cIbShopSortEntry {
                        page_count: 2,
                        name: "General".into(),
                        desc: String::new(),
                    },
                ],
            });
            let bytes = d.encode_s2c(&sorts).unwrap().to_vec();
            assert!(session.feed_network_frame(&bytes));

            let page = ServerPacket::IbShopPageSync(S2cIbShopPageSync {
                is_append: false,
                page: 1,
                sort: 1,
                entries: vec![S2cIbShopPageEntry {
                    label_type: 0,
                    flag_b: 0,
                    name: "TestScroll".into(),
                    desc: "50 Xu".into(),
                    wants: vec![IbShopWireComponent::Currency {
                        kind: 10,
                        count: 50,
                    }],
                    gives: vec![IbShopWireComponent::Item {
                        genre: 2,
                        detail: 1,
                        particular: 50001,
                        count: 1,
                        param: 0,
                        time_limit: 0,
                        exp_mul: 0,
                        jinjuan_mul: 0,
                    }],
                }],
            });
            let bytes = d.encode_s2c(&page).unwrap().to_vec();
            assert!(session.feed_network_frame(&bytes));
            let _ = session.drain_outbound_packets();
        }

        let mut ctx = ParityModuleCtx {
            shell: &mut shell,
            session: &mut session,
            pak_source: None,
            vfs: None,
            audio: None,
            last_cursor: PointI::new(0, 0),
            now_ms: 100,
        };

        assert!(state.handle_open_target(OpenTarget::IbShop, "ibshop", &mut ctx));
        assert!(ctx.session.drain_outbound_packets().is_empty());
        state.switch_tab(IbShopTab::OtherType(1), &mut ctx);
        assert!(state.handle_ui_action(&UiAction::RunScript(SCRIPT_IB_INC_COUNT.into()), &mut ctx));
        assert!(state.handle_ui_action(&UiAction::RunScript(SCRIPT_IB_CONFIRM.into()), &mut ctx));

        let sent = ctx.session.drain_outbound_packets();
        assert_eq!(
            sent,
            vec![
                ClientPacket::Notify(C2sNotifyEnvelope::Big(C2sNotifyBig::new(
                    0x00,
                    u32::from_le_bytes([1, 1, 0, 0]),
                    50
                ))),
                ClientPacket::Notify(C2sNotifyEnvelope::Big(C2sNotifyBig::new(
                    0x00,
                    u32::from_le_bytes([1, 1, 0, 0]),
                    50
                ))),
            ]
        );

        assert_eq!(state.last_result_text, "Purchased TestScroll x2 (100 Xu)");
        assert!(!state.last_result_text.contains("C2S"));
        assert!(!state.last_result_text.contains("0x55"));
        assert!(!state.last_result_text.contains("sort="));

        // First confirm switches to Result tab; switch back to OtherType(1) before next checkout.
        state.switch_tab(IbShopTab::OtherType(1), &mut ctx);
        // Next checkout (2 * 50 = 100; note client inventory still has 120 until server sync,
        // so increment qty to 3 -> 150 > 120 -> blocked with InsufficientCoins, 0 packets).
        assert!(state.handle_ui_action(&UiAction::RunScript(SCRIPT_IB_INC_COUNT.into()), &mut ctx));
        assert!(state.handle_ui_action(&UiAction::RunScript(SCRIPT_IB_CONFIRM.into()), &mut ctx));
        assert!(ctx.session.drain_outbound_packets().is_empty());
        assert!(state
            .status_banner
            .as_deref()
            .is_some_and(|s| s.contains("insufficient bag coins")));
    }

    #[test]
    fn ibshop_clamps_pages_selects_rows_via_input_and_reopens_after_smart_esc() {
        let client_path = PathBuf::from(r"D:\Games\Volam\Client-2021-Offline-Original");
        if !client_path.is_dir() {
            return;
        }
        let data_dir = jx2_vfs::resolve_or_default_child(&client_path, "data");
        let mut vfs = VirtualFileSystem::new(&client_path, FindFileMode::PakFirst);
        for pak_name in ["update_c.pak"]
            .into_iter()
            .chain(jx2_world::NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied())
        {
            let pak_path = jx2_vfs::resolve_or_default_child(&data_dir, pak_name);
            let archive = PakArchive::open(pak_path).expect("open pak");
            vfs.add_package(archive);
        }
        let vfs = Arc::new(vfs);

        let mut state = IbShopUiState::default();

        let mut docs = Vec::new();
        state.default_layouts(&mut docs);
        let mut shell = DawnUiShell::new(
            LayoutLoader::from_docs(docs),
            (800, 600),
            Box::new(MemoryClipboard::default()),
        );
        let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("sim");
        let mut session = GameSession::new(sim);
        let slots: Vec<_> = (0..EQUIP_SLOT_COUNT as u8)
            .map(EquipmentSlot::new)
            .collect();
        session
            .configure_items(&vfs, &default_profile_rooms(), &slots)
            .expect("configure items");

        seed_ib_gold_coin(&mut session, 902, 500);
        {
            let make_item = |name: &str, particular: u16, cost: u32| S2cIbShopPageEntry {
                label_type: 0,
                flag_b: 0,
                name: name.into(),
                desc: format!("{cost} Xu"),
                wants: vec![IbShopWireComponent::Currency {
                    kind: 10,
                    count: cost,
                }],
                gives: vec![IbShopWireComponent::Item {
                    genre: 2,
                    detail: 1,
                    particular,
                    count: 1,
                    param: 0,
                    time_limit: 0,
                    exp_mul: 0,
                    jinjuan_mul: 0,
                }],
            };
            let mut d = ProtocolDispatcher::new();
            let sorts = ServerPacket::IbShopSortListSync(S2cIbShopSortListSync {
                sorts: vec![
                    S2cIbShopSortEntry {
                        page_count: 1,
                        name: "Silver".into(),
                        desc: String::new(),
                    },
                    S2cIbShopSortEntry {
                        page_count: 3,
                        name: "General".into(),
                        desc: String::new(),
                    },
                ],
            });
            let bytes = d.encode_s2c(&sorts).unwrap().to_vec();
            assert!(session.feed_network_frame(&bytes));

            let page1 = ServerPacket::IbShopPageSync(S2cIbShopPageSync {
                is_append: false,
                page: 1,
                sort: 1,
                entries: vec![
                    make_item("ItemA", 50001, 10),
                    make_item("ItemB", 50002, 20),
                    make_item("ItemC", 50003, 30),
                ],
            });
            let bytes = d.encode_s2c(&page1).unwrap().to_vec();
            assert!(session.feed_network_frame(&bytes));

            let page2 = ServerPacket::IbShopPageSync(S2cIbShopPageSync {
                is_append: false,
                page: 2,
                sort: 1,
                entries: vec![make_item("ItemD", 50004, 40), make_item("ItemE", 50005, 50)],
            });
            let bytes = d.encode_s2c(&page2).unwrap().to_vec();
            assert!(session.feed_network_frame(&bytes));
            let _ = session.drain_outbound_packets();
        }

        let mut ctx = ParityModuleCtx {
            shell: &mut shell,
            session: &mut session,
            pak_source: None,
            vfs: None,
            audio: None,
            last_cursor: PointI::new(0, 0),
            now_ms: 100,
        };

        assert!(state.handle_open_target(OpenTarget::IbShop, "ibshop", &mut ctx));
        assert!(ctx.session.drain_outbound_packets().is_empty());
        state.switch_tab(IbShopTab::OtherType(1), &mut ctx);

        // Stepping NEXT_PAGE moves 1 -> 2 and clamps at 2.
        assert!(state.handle_ui_action(&UiAction::RunScript(SCRIPT_IB_NEXT_PAGE.into()), &mut ctx));
        assert_eq!(state.active_page, 2);
        assert!(state.handle_ui_action(&UiAction::RunScript(SCRIPT_IB_NEXT_PAGE.into()), &mut ctx));
        assert_eq!(state.active_page, 2);

        let mut dummy_res = ShellResult::default();
        assert!(state.on_input(
            &InputEvent::KeyDown {
                code: KeyCode::ArrowDown,
                is_repeat: false,
            },
            &mut ctx,
            &mut dummy_res,
        ));
        assert_eq!(state.selected_pos, 1);
        assert!(state.handle_ui_action(&UiAction::RunScript(SCRIPT_IB_CONFIRM.into()), &mut ctx));

        // First confirm switches to Result tab; switch back to OtherType(1) (retains active_page = 2).
        state.switch_tab(IbShopTab::OtherType(1), &mut ctx);

        // Step back to page 1, test keyboard ArrowDown & button selection -> pos 2, checkout.
        assert!(state.handle_ui_action(&UiAction::RunScript(SCRIPT_IB_PREV_PAGE.into()), &mut ctx));
        assert_eq!(state.active_page, 1);
        assert!(state.handle_ui_action(&UiAction::RunScript(SCRIPT_IB_PREV_PAGE.into()), &mut ctx));
        assert_eq!(state.active_page, 1);
        assert!(state.on_input(
            &InputEvent::KeyDown {
                code: KeyCode::ArrowDown,
                is_repeat: false,
            },
            &mut ctx,
            &mut dummy_res,
        ));
        assert_eq!(state.selected_pos, 1);
        assert!(state.handle_ui_action(&UiAction::RunScript(SCRIPT_IB_NEXT_ITEM.into()), &mut ctx));
        assert_eq!(state.selected_pos, 2);
        assert!(state.handle_ui_action(&UiAction::RunScript(SCRIPT_IB_CONFIRM.into()), &mut ctx));

        let sent = ctx.session.drain_outbound_packets();
        assert_eq!(
            sent,
            vec![
                ClientPacket::Notify(C2sNotifyEnvelope::Big(C2sNotifyBig::new(
                    0x00,
                    u32::from_le_bytes([1, 2, 1, 0]),
                    50
                ))),
                ClientPacket::Notify(C2sNotifyEnvelope::Big(C2sNotifyBig::new(
                    0x00,
                    u32::from_le_bytes([1, 1, 2, 0]),
                    30
                ))),
            ]
        );

        // SmartEsc closes IB frame; pressing open again reopens on the first press.
        assert!(ctx.shell.smart_esc().is_some());
        assert!(!ctx
            .shell
            .screens()
            .iter()
            .any(|s| IbShopUiState::is_frame_hash(s.hash)));
        assert!(state.handle_open_target(OpenTarget::IbShop, "ibshop", &mut ctx));
        assert!(
            ctx.shell
                .screens()
                .iter()
                .any(|s| IbShopUiState::is_frame_hash(s.hash)),
            "IBShop must reopen on the first press after SmartEsc"
        );
    }

    struct ZeroTextMetrics;

    impl TextMetrics for ZeroTextMetrics {
        fn advance(&self, _text: &str, _font: u16) -> i32 {
            0
        }
    }

    #[test]
    fn ib_tick_re_raises_preview_above_reordered_child_pad() {
        let client_path = PathBuf::from(r"D:\Games\Volam\Client-2021-Offline-Original");
        if !client_path.is_dir() {
            return;
        }
        let data_dir = jx2_vfs::resolve_or_default_child(&client_path, "data");
        let mut vfs = VirtualFileSystem::new(&client_path, FindFileMode::PakFirst);
        for pak_name in ["update_c.pak"]
            .into_iter()
            .chain(jx2_world::NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied())
        {
            let pak_path = jx2_vfs::resolve_or_default_child(&data_dir, pak_name);
            let archive = PakArchive::open(pak_path).expect("open pak");
            vfs.add_package(archive);
        }
        let vfs = Arc::new(vfs);

        let frame_doc = parse_layout(
            b"[MainHead]\n._WndType=WndWindow\nLeft=5\nTop=55\nWidth=600\nHeight=400\n",
            LEGACY_IB_FRAME_HASH,
        );
        let nav_doc = parse_layout(
            b"[Main]\n._WndType=WndWindow\nLeft=177\nTop=78\nWidth=400\nHeight=300\n",
            LEGACY_IB_NAV_HASH,
        );
        let preview_doc = parse_layout(
            b"[Main]\n._WndType=WndWindow\nLeft=100\nTop=100\nWidth=200\nHeight=200\n",
            LEGACY_IB_PREVIEW_HASH,
        );
        let mut shell = DawnUiShell::new(
            LayoutLoader::from_docs(vec![frame_doc, nav_doc, preview_doc]),
            (800, 600),
            Box::new(MemoryClipboard::default()),
        );
        let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("sim");
        let mut session = GameSession::new(sim);

        let mut state = IbShopUiState::default();
        let mut ctx = ParityModuleCtx {
            shell: &mut shell,
            session: &mut session,
            pak_source: None,
            vfs: None,
            audio: None,
            last_cursor: PointI::new(0, 0),
            now_ms: 100,
        };
        state.open_ib_frame(&mut ctx);
        assert!(ctx.shell.open(LEGACY_IB_PREVIEW_HASH));
        // Arrange pre-tick order as [..., child_pad, frame, preview].
        assert!(ctx.shell.open(LEGACY_IB_FRAME_HASH));
        assert!(ctx.shell.open(LEGACY_IB_PREVIEW_HASH));

        let pos = |shell: &DawnUiShell, hash: u32| {
            shell
                .screens()
                .iter()
                .position(|s| s.hash == hash)
                .expect("screen must be open")
        };
        let pre_child = pos(ctx.shell, LEGACY_IB_NAV_HASH);
        let pre_frame = pos(ctx.shell, LEGACY_IB_FRAME_HASH);
        let pre_preview = pos(ctx.shell, LEGACY_IB_PREVIEW_HASH);
        assert!(pre_child < pre_frame && pre_frame < pre_preview);

        state.tick(&mut ctx, &ZeroTextMetrics);

        let post_frame = pos(ctx.shell, LEGACY_IB_FRAME_HASH);
        let post_child = pos(ctx.shell, LEGACY_IB_NAV_HASH);
        let post_preview = pos(ctx.shell, LEGACY_IB_PREVIEW_HASH);
        assert!(
            post_frame < post_child && post_child < post_preview,
            "expected frame < child < preview, got frame={post_frame}, child={post_child}, preview={post_preview}"
        );
    }

    #[test]
    fn ibshop_purchase_result_omits_protocol_details_for_single_and_multi_item_cart() {
        let client_path = PathBuf::from(r"D:\Games\Volam\Client-2021-Offline-Original");
        if !client_path.is_dir() {
            return;
        }
        let data_dir = jx2_vfs::resolve_or_default_child(&client_path, "data");
        let mut vfs = VirtualFileSystem::new(&client_path, FindFileMode::PakFirst);
        for pak_name in ["update_c.pak"]
            .into_iter()
            .chain(jx2_world::NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied())
        {
            let pak_path = jx2_vfs::resolve_or_default_child(&data_dir, pak_name);
            let archive = PakArchive::open(pak_path).expect("open pak");
            vfs.add_package(archive);
        }
        let vfs = Arc::new(vfs);
        let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("sim");
        let mut session = GameSession::new(sim);
        let mut d = ProtocolDispatcher::new();
        let page = ServerPacket::IbShopPageSync(S2cIbShopPageSync {
            is_append: false,
            page: 1,
            sort: 1,
            entries: vec![
                S2cIbShopPageEntry {
                    label_type: 1,
                    flag_b: 1,
                    name: "AlphaScroll".into(),
                    desc: "25 Xu".into(),
                    wants: vec![IbShopWireComponent::Currency {
                        kind: 10,
                        count: 25,
                    }],
                    gives: vec![IbShopWireComponent::Item {
                        genre: 2,
                        detail: 1,
                        particular: 50001,
                        count: 1,
                        param: 0,
                        time_limit: 0,
                        exp_mul: 0,
                        jinjuan_mul: 0,
                    }],
                },
                S2cIbShopPageEntry {
                    label_type: 2,
                    flag_b: 1,
                    name: "BetaCharm".into(),
                    desc: "40 Xu".into(),
                    wants: vec![IbShopWireComponent::Currency {
                        kind: 10,
                        count: 40,
                    }],
                    gives: vec![IbShopWireComponent::Item {
                        genre: 2,
                        detail: 1,
                        particular: 50002,
                        count: 1,
                        param: 0,
                        time_limit: 0,
                        exp_mul: 0,
                        jinjuan_mul: 0,
                    }],
                },
            ],
        });
        let bytes = d.encode_s2c(&page).unwrap().to_vec();
        assert!(session.feed_network_frame(&bytes));

        let multi = vec![
            IbLastPayEntry {
                index: 0,
                page: 1,
                class_no: 1,
                buy_count: 2,
                want_count: 25,
            },
            IbLastPayEntry {
                index: 1,
                page: 1,
                class_no: 1,
                buy_count: 1,
                want_count: 40,
            },
        ];
        let multi_msg = format_ib_purchase_result(&session, &multi, 0, None);
        assert_eq!(
            multi_msg,
            "Purchased 2 items:\n- AlphaScroll x2 (50 Xu)\n- BetaCharm x1 (40 Xu)"
        );

        let partial_msg =
            format_ib_purchase_result(&session, &multi[..1], 1, Some("insufficient bag coins"));
        assert_eq!(
            partial_msg,
            "Purchased AlphaScroll x2 (50 Xu)\n1 item(s) failed: insufficient bag coins"
        );

        let missing = [IbLastPayEntry {
            index: 99,
            page: 3,
            class_no: 2,
            buy_count: 2,
            want_count: 15,
        }];
        let fallback_msg = format_ib_purchase_result(&session, &missing, 0, None);
        assert_eq!(fallback_msg, "Purchased 2 item(s) (30 Xu)");

        for msg in [&multi_msg, &partial_msg, &fallback_msg] {
            for forbidden in ["C2S", "0x55", "sub 0x", "sort=", "page=", "pos="] {
                assert!(
                    !msg.contains(forbidden),
                    "unexpected {forbidden:?} in purchase message: {msg}"
                );
            }
        }
    }
}
