use std::sync::Arc;

use jx2_social::PartyMemberView;
use jx2_ui::render::append_solid_box;
use jx2_ui::{
    DawnUiShell, DrawItem, DrawList, OpenScreen, PointI, RectI, SpriteKey, UiQuad, WidgetFlags,
    WidgetId,
};

use super::super::ui_helpers::push_text;
use super::{LEGACY_PARTY_HUD_HASH, MAX_VISIBLE_MEMBERS, PARTY_HUD_TOOLTIP_DRAW_TAG, ROW_HEIGHT};

const LEGACY_HUD_FLAG_SPR_HASH: u32 = 0x21e0_5fac;
const LEGACY_HUD_IMAGE_BACK_SPR_HASH: u32 = 0x7aa8_b025;
const PARTY_HUD_DRAW_TAG: WidgetId = WidgetId::new(u32::MAX, 4);
pub(crate) fn draw_party_hud(viewport: (i32, i32), members: &[PartyMemberView]) -> DrawList {
    let mut list = DrawList::default();
    let members = &members[..members.len().min(MAX_VISIBLE_MEMBERS)];
    if members.is_empty() {
        return list;
    }

    let panel = RectI::new(16, 44, 216, 12 + members.len() as i32 * ROW_HEIGHT);
    let panel_clip = panel.intersect(&RectI::new(0, 0, viewport.0, viewport.1));
    if panel_clip.is_empty() {
        return list;
    }

    append_solid_box(
        &mut list,
        PARTY_HUD_DRAW_TAG,
        panel_clip,
        [24, 28, 40, 230],
        [81, 102, 128, 255],
        panel_clip,
    );
    for (index, member) in members.iter().enumerate() {
        let row = RectI::new(
            panel.x + 6,
            panel.y + 6 + index as i32 * ROW_HEIGHT,
            204,
            ROW_HEIGHT,
        );
        let scissor = row.intersect(&panel_clip);
        if scissor.is_empty() {
            continue;
        }

        let leader = if member.is_leader { " [Leader]" } else { "" };
        let (status, color) = if member.online {
            ("[Online]", [240, 244, 250])
        } else {
            ("[Offline]", [165, 178, 192])
        };
        push_text(
            &mut list,
            PARTY_HUD_DRAW_TAG,
            format!("{}{leader} {status}", member.name).into(),
            color,
            row,
            scissor,
        );
    }
    list
}

fn legacy_hud_image_back_hash(screen: &OpenScreen) -> Option<u32> {
    if let Some(id) = screen.tree.find("ImageBack") {
        let bytes = screen.tree.widget(id)?.props.get_bytes("Name")?;
        return (!bytes.is_empty()).then(|| jx2_vfs::hash_bytes(bytes));
    }
    Some(LEGACY_HUD_IMAGE_BACK_SPR_HASH)
}

fn legacy_hud_route_hash(screen: &OpenScreen, route: u8) -> Option<u32> {
    let img_list = screen
        .tree
        .find("ImgList")
        .and_then(|id| screen.tree.widget(id))?;
    let key = format!("Image_{route}");
    let bytes = img_list
        .props
        .get_bytes(&key)
        .filter(|b| !b.is_empty())
        .or_else(|| {
            img_list
                .props
                .get_bytes("Image_0")
                .filter(|b| !b.is_empty())
        })?;
    Some(jx2_vfs::hash_bytes(bytes))
}

/// Computes filled bar width in pixels for a 0..=15 vital step (`0x0067d0b0`).
pub(crate) const fn team_vital_fill_width(step: u8, full_width: u32) -> u32 {
    let clamped = if step > 15 { 15 } else { step as u32 };
    (clamped * full_width) / 15
}

fn ordered_party_hud_members<'a>(
    members: &'a [PartyMemberView],
    local_dw_id: Option<u32>,
) -> Vec<&'a PartyMemberView> {
    let mut filtered: Vec<&'a PartyMemberView> = members
        .iter()
        .filter(|m| local_dw_id != Some(m.dw_id))
        .collect();
    filtered.sort_by_key(|m| !m.is_leader);
    filtered.truncate(7);
    filtered
}

fn legacy_hud_panel_clip(
    screen: &OpenScreen,
    viewport: (i32, i32),
) -> Option<(RectI, RectI, RectI)> {
    let root = screen.tree.widget(screen.root)?;
    if root.flags.contains(WidgetFlags::HIDDEN) {
        return None;
    }
    let viewport_rect = RectI::new(0, 0, viewport.0.max(1), viewport.1.max(1));
    let panel_clip = root
        .absolute
        .intersect(&root.clip)
        .intersect(&viewport_rect);
    (!panel_clip.is_empty()).then_some((root.absolute, viewport_rect, panel_clip))
}

fn legacy_hud_role_rect(screen: &OpenScreen, root_abs: RectI, idx: usize) -> RectI {
    screen
        .tree
        .find(&format!("imgRole{}", idx + 1))
        .and_then(|id| screen.tree.widget(id))
        .map(|w| w.absolute)
        .unwrap_or_else(|| RectI::new(root_abs.x, root_abs.y + 6 + (idx as i32) * 32, 97, 26))
}

fn push_solid_rect(
    part: &mut DrawList,
    widget: WidgetId,
    rect: RectI,
    tint: [u8; 4],
    scissor: RectI,
) {
    if rect.is_empty() || rect.intersect(&scissor).is_empty() {
        return;
    }
    part.items.push(DrawItem::Quad(UiQuad {
        widget,
        key: SpriteKey::SOLID,
        dst: rect,
        src: None,
        stretch: true,
        tint,
        scissor,
    }));
    part.stats.quads += 1;
}

fn party_route_label(route: u8) -> &'static str {
    match route {
        2 => "Thiếu Lâm Tục Gia",
        3 => "Thiếu Lâm Thiền Tông",
        4 => "Thiếu Lâm Vũ Tông",
        6 => "Đường Môn",
        8 => "Nga My Phật Gia",
        9 => "Nga My Tục Gia",
        11 => "Cái Bang Tịnh Y",
        12 => "Cái Bang Ô Y",
        14 => "Võ Đang Đạo Gia",
        15 => "Võ Đang Tục Gia",
        17 => "Dương Môn Thương Kỵ",
        18 => "Dương Môn Cung Kỵ",
        20 => "Ngũ Độc Tà Hiệp",
        21 => "Ngũ Độc Cổ Sư",
        23 => "Côn Lôn Thiên Sư",
        25 => "Minh Giáo Thánh Chiến",
        26 => "Minh Giáo Trận Binh",
        27 => "Minh Giáo Huyết Nhân",
        29 => "Thúy Yên Vũ Tiên",
        30 => "Thúy Yên Linh Nữ",
        31 => "Đường Môn Nhậm Hiệp",
        32 => "Côn Lôn Kiếm Tôn",
        _ => "Vô Môn Phái",
    }
}

fn draw_party_hud_tooltip(
    part: &mut DrawList,
    viewport_rect: RectI,
    cursor: PointI,
    member: &PartyMemberView,
) {
    let route_line = party_route_label(member.route);
    let status_line = match (member.level, member.online) {
        (Some(lv), true) => format!("Lv.{lv} (Online)"),
        (Some(lv), false) => format!("Lv.{lv} (Offline)"),
        (None, true) => "Online".to_owned(),
        (None, false) => "Offline".to_owned(),
    };
    let lines: [(&str, [u8; 3]); 3] = [
        (member.name.as_str(), [120, 240, 120]),
        (route_line, [255, 224, 96]),
        (
            status_line.as_str(),
            if member.online {
                [255, 224, 96]
            } else {
                [165, 178, 192]
            },
        ),
    ];
    let max_chars = lines
        .iter()
        .map(|(text, _)| text.chars().count())
        .max()
        .unwrap_or(0);
    let pad_x = 8;
    let pad_y = 4;
    let line_h = 14;
    let width = ((max_chars as i32) * 7 + pad_x * 2)
        .max(140)
        .min(viewport_rect.width)
        .max(1);
    let height = ((lines.len() as i32) * line_h + pad_y * 2)
        .min(viewport_rect.height)
        .max(1);
    let x = (cursor.x + 12)
        .min(viewport_rect.x + viewport_rect.width - width)
        .max(viewport_rect.x);
    let y = (cursor.y + 12)
        .min(viewport_rect.y + viewport_rect.height - height)
        .max(viewport_rect.y);
    let rect = RectI::new(x, y, width, height);
    let scissor = rect.intersect(&viewport_rect);
    if scissor.is_empty() {
        return;
    }
    append_solid_box(
        part,
        PARTY_HUD_TOOLTIP_DRAW_TAG,
        rect,
        [18, 20, 28, 235],
        [180, 156, 72, 255],
        scissor,
    );
    let text_w = (rect.width - pad_x * 2).max(0);
    for (row_idx, (text, color)) in lines.iter().enumerate() {
        let row_rect = RectI::new(
            rect.x + pad_x,
            rect.y + pad_y + (row_idx as i32) * line_h,
            text_w,
            line_h,
        );
        let row_clip = row_rect.intersect(&scissor);
        if !row_clip.is_empty() {
            push_text(
                part,
                PARTY_HUD_TOOLTIP_DRAW_TAG,
                Arc::from(*text),
                *color,
                row_rect,
                row_clip,
            );
        }
    }
}

/// Hit-tests `0x0fd376e4` teammate slots `[imgRole1..7]` under non-self leader-first ordering.
pub(crate) fn hit_party_hud_member(
    shell: &DawnUiShell,
    members: &[PartyMemberView],
    local_dw_id: Option<u32>,
    cursor: PointI,
) -> Option<PartyMemberView> {
    if shell.is_input_consumed_at(cursor) {
        return None;
    }
    let screen = shell
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_PARTY_HUD_HASH)?;
    if !shell.accepts_input(screen.id) {
        return None;
    }
    let (root_abs, _, panel_clip) = legacy_hud_panel_clip(screen, shell.viewport())?;
    if !panel_clip.contains(cursor) {
        return None;
    }
    for (idx, member) in ordered_party_hud_members(members, local_dw_id)
        .into_iter()
        .enumerate()
    {
        let role_clip = legacy_hud_role_rect(screen, root_abs, idx).intersect(&panel_clip);
        if role_clip.contains(cursor) {
            return Some((*member).clone());
        }
    }
    None
}

/// Draws the hovered `KUiTeamOverview` `[MateTips]` tooltip topmost when `cursor` hits a teammate slot.
pub(crate) fn draw_party_hud_tooltip_overlay(
    shell: &DawnUiShell,
    list: &mut DrawList,
    viewport: (i32, i32),
    members: &[PartyMemberView],
    local_dw_id: Option<u32>,
    cursor: PointI,
) {
    if shell.has_modal() {
        return;
    }
    let Some(member) = hit_party_hud_member(shell, members, local_dw_id, cursor) else {
        return;
    };
    let viewport_rect = RectI::new(0, 0, viewport.0.max(1), viewport.1.max(1));
    draw_party_hud_tooltip(list, viewport_rect, cursor, &member);
}

/// Draws the legacy `0x0fd376e4` (`KUiTeamOverview`) Party HUD overlay from `party_hud_members()`.
pub(crate) fn draw_legacy_party_hud_overlay(
    screen: &OpenScreen,
    part: &mut DrawList,
    viewport: (i32, i32),
    members: &[PartyMemberView],
    local_dw_id: Option<u32>,
) {
    let ordered = ordered_party_hud_members(members, local_dw_id);
    if ordered.is_empty() {
        return;
    }
    let Some((root_abs, _, panel_clip)) = legacy_hud_panel_clip(screen, viewport) else {
        return;
    };

    let back_hash = legacy_hud_image_back_hash(screen);
    let head_base = screen
        .tree
        .find("HeadImgPos")
        .and_then(|id| screen.tree.widget(id))
        .map(|w| {
            RectI::new(
                w.local.x,
                w.local.y,
                w.local.width.max(24),
                w.local.height.max(24),
            )
        })
        .unwrap_or_else(|| RectI::new(0, 2, 25, 25));

    for (idx, member) in ordered.into_iter().enumerate() {
        let slot = idx + 1;
        let role_rect = legacy_hud_role_rect(screen, root_abs, idx);
        let role_clip = role_rect.intersect(&panel_clip);
        if !role_clip.is_empty() {
            if let Some(hash) = back_hash {
                part.items.push(DrawItem::Quad(UiQuad {
                    widget: screen.root,
                    key: SpriteKey::new(hash, 0),
                    dst: role_rect,
                    src: None,
                    stretch: false,
                    tint: [255, 255, 255, 255],
                    scissor: panel_clip,
                }));
                part.stats.quads += 1;
            } else {
                append_solid_box(
                    part,
                    screen.root,
                    role_rect,
                    [20, 26, 38, 185],
                    [80, 96, 120, 220],
                    role_clip,
                );
            }
        }
        if let Some(route_hash) = legacy_hud_route_hash(screen, member.route) {
            let head_rect = RectI::new(
                root_abs.x + head_base.x,
                root_abs.y + head_base.y + (idx as i32) * 32,
                head_base.width,
                head_base.height,
            );
            let head_clip = head_rect.intersect(&panel_clip);
            if !head_clip.is_empty() {
                part.items.push(DrawItem::Quad(UiQuad {
                    widget: screen.root,
                    key: SpriteKey::new(route_hash, 0),
                    dst: head_rect,
                    src: None,
                    stretch: false,
                    tint: [255, 255, 255, 255],
                    scissor: head_clip,
                }));
                part.stats.quads += 1;
            }
        }
        if member.is_leader {
            let flag_rect = screen
                .tree
                .find(&format!("Flag{slot}"))
                .and_then(|id| screen.tree.widget(id))
                .map(|w| w.absolute)
                .unwrap_or_else(|| {
                    RectI::new(root_abs.x + 15, root_abs.y + 3 + (idx as i32) * 32, 13, 17)
                });
            let flag_clip = flag_rect.intersect(&panel_clip);
            if !flag_clip.is_empty() {
                part.items.push(DrawItem::Quad(UiQuad {
                    widget: screen.root,
                    key: SpriteKey::new(LEGACY_HUD_FLAG_SPR_HASH, 0),
                    dst: flag_rect,
                    src: None,
                    stretch: false,
                    tint: [255, 255, 255, 255],
                    scissor: flag_clip,
                }));
                part.stats.quads += 1;
            }
        }
        let name_rect = screen
            .tree
            .find(&format!("Name{slot}"))
            .and_then(|id| screen.tree.widget(id))
            .map(|w| w.absolute)
            .unwrap_or_else(|| {
                RectI::new(root_abs.x + 28, root_abs.y + 9 + (idx as i32) * 32, 100, 12)
            });
        let name_clip = name_rect.intersect(&panel_clip);
        if !name_clip.is_empty() {
            let color = if member.online {
                [240, 244, 250]
            } else {
                [165, 178, 192]
            };
            push_text(
                part,
                screen.root,
                Arc::from(member.name.as_str()),
                color,
                name_rect,
                name_clip,
            );
        }

        let (slot_x, slot_y) = (role_rect.x, role_rect.y);
        let blood_rect = RectI::new(slot_x + 27, slot_y + 19, 58, 5);
        push_solid_rect(part, screen.root, blood_rect, [24, 12, 12, 255], panel_clip);
        let blood_w = team_vital_fill_width(member.blood_step, 58) as i32;
        if blood_w > 0 {
            let blood_fill_tint = if member.online {
                [220, 44, 44, 255]
            } else {
                [96, 96, 96, 255]
            };
            push_solid_rect(
                part,
                screen.root,
                RectI::new(slot_x + 27, slot_y + 19, blood_w, 5),
                blood_fill_tint,
                panel_clip,
            );
        }

        let mana_rect = RectI::new(slot_x + 27, slot_y + 25, 58, 2);
        push_solid_rect(part, screen.root, mana_rect, [12, 16, 28, 255], panel_clip);
        let mana_w = team_vital_fill_width(member.mana_step, 58) as i32;
        if mana_w > 0 {
            push_solid_rect(
                part,
                screen.root,
                RectI::new(slot_x + 27, slot_y + 25, mana_w, 2),
                [56, 136, 240, 255],
                panel_clip,
            );
        }

        if let Some(lv) = member.level {
            let lv_rect = RectI::new(slot_x + 16, slot_y + 18, 24, 12);
            let lv_clip = lv_rect.intersect(&panel_clip);
            if !lv_clip.is_empty() {
                push_text(
                    part,
                    screen.root,
                    Arc::from(lv.to_string()),
                    [255, 255, 0],
                    lv_rect,
                    lv_clip,
                );
            }
        }
    }
}
