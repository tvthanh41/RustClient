//! PAK-backed `KUiPopFrame` (`0x3c63_d8e0`) and `KUiLargeMsg` (`0x75dd_6f86`) table consumers.

use std::cell::RefCell;
use std::rc::Rc;

use jx2_ui::layout::{RawValue, WndClass};
use jx2_ui::render::PakSpriteSource;
use jx2_ui::widgets::TextMetrics;
use jx2_ui::{parse_layout, DrawList, LayoutDoc, OpenScreen, PointI, RectI, UiAction};
use jx2_vfs::PakArchive;

use crate::host::enhance::push_overlay_text;
use crate::host::trade::{set_text_prop, set_widget_enabled};
use crate::host::{
    close_screen_by_hash, open_preferred_world_screen, sprite_exists_in_pak, ParityModuleCtx,
    ParityScreenModule,
};
use crate::minimap::{
    hide_widget, reparent_unlinked_to_root, set_widget_button, strip_missing_sprites,
};
use crate::script_bridge::OpenTarget;

pub const LEGACY_POP_FRAME_HASH: u32 = 0x3c63_d8e0;
pub const LEGACY_LARGE_MSG_HASH: u32 = 0x75dd_6f86;

const POP_FALLBACK_HASH: u32 = 0x4A58_3748;
const LARGE_MSG_FALLBACK_HASH: u32 = 0x4A58_3749;

const SCRIPT_POP_CLOSE: &str = "__jx2_pop_close()";
const SCRIPT_POP_SCROLL_UP: &str = "__jx2_pop_scroll_up()";
const SCRIPT_POP_SCROLL_DOWN: &str = "__jx2_pop_scroll_down()";
const SCRIPT_LARGE_MSG_CLOSE: &str = "__jx2_large_msg_close()";
const SCRIPT_LARGE_MSG_PREV: &str = "__jx2_large_msg_prev()";
const SCRIPT_LARGE_MSG_NEXT: &str = "__jx2_large_msg_next()";
const SCRIPT_LARGE_MSG_HELP: &str = "Open(\"help\")";

const POP_FALLBACK_INI: &[u8] = b"\
[main]\n._WndType=WndImage\nLeft=20\nTop=30\nWidth=262\nHeight=423\n\
[btnListScrollUp]\n._WndType=WndButton\n._Parent=main\nLeft=257\nTop=25\nWidth=15\nHeight=15\n\
[btnListScrollDown]\n._WndType=WndButton\n._Parent=main\nLeft=257\nTop=317\nWidth=15\nHeight=15\n\
[popListScroll]\n._WndType=WndScrollBar\n._Parent=main\nLeft=257\nTop=40\nWidth=15\nHeight=277\n\
[BtnClose]\n._WndType=WndButton\n._Parent=main\nLeft=230\nTop=6\nWidth=22\nHeight=20\n";

const LARGE_MSG_FALLBACK_INI: &[u8] = b"\
[Main]\n._WndType=WndImage\nLeft=200\nTop=50\nWidth=339\nHeight=444\n\
[m_txtTitle]\n._WndType=WndText\n._Parent=Main\nLeft=0\nTop=8\nWidth=294\nHeight=15\n\
[m_msgDetailInfo]\n._WndType=WndText\n._Parent=Main\nLeft=10\nTop=40\nWidth=300\nHeight=365\nMultiLine=1\n\
[m_btnPreMsg]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=85\nTop=410\nWidth=67\nHeight=21\n$Label=Truoc\n\
[m_btnNextMsg]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=188\nTop=410\nWidth=67\nHeight=21\n$Label=Sau\n\
[m_btnHelp]\n._WndType=WndButton\n._Parent=Main\nLeft=294\nTop=5\nWidth=17\nHeight=17\n\
[m_btnClose]\n._WndType=WndButton\n._Parent=Main\nLeft=313\nTop=5\nWidth=23\nHeight=19\n";

fn set_section_class(doc: &mut LayoutDoc, name: &str, class: WndClass) {
    if let Some(sec) = doc
        .sections
        .iter_mut()
        .find(|s| s.name.eq_ignore_ascii_case(name))
    {
        sec.class = class;
    }
}

fn set_section_prop(doc: &mut LayoutDoc, name: &str, key: &str, value: &str) {
    if let Some(sec) = doc
        .sections
        .iter_mut()
        .find(|s| s.name.eq_ignore_ascii_case(name))
    {
        sec.explicit.insert(key, RawValue::text(value));
        if let Some(resolved) = sec.resolved.as_mut() {
            resolved.insert(key, RawValue::text(value));
        }
    }
}

pub fn prepare_legacy_pop_frame_layout(archive_doc: &LayoutDoc) -> LayoutDoc {
    let mut sections = Vec::with_capacity(archive_doc.sections.len());
    let mut old_to_new = Vec::with_capacity(archive_doc.sections.len());
    for sec in &archive_doc.sections {
        if sec.name.eq_ignore_ascii_case("intTable") || sec.name.eq_ignore_ascii_case("strTable") {
            old_to_new.push(None);
            continue;
        }
        old_to_new.push(Some(sections.len()));
        sections.push(sec.clone());
    }
    for sec in &mut sections {
        sec.parent_index = sec
            .parent_index
            .and_then(|idx| old_to_new.get(idx).copied().flatten());
    }
    let mut doc = LayoutDoc {
        hash: LEGACY_POP_FRAME_HASH,
        sections,
        root: archive_doc
            .root
            .and_then(|idx| old_to_new.get(idx).copied().flatten()),
        warnings: archive_doc.warnings.clone(),
    };
    reparent_unlinked_to_root(&mut doc, "main");
    for name in ["bigTitle", "popTitle", "popValue"] {
        set_section_class(&mut doc, name, WndClass::WndText);
    }
    for name in ["bigBtn", "popBtnPrize"] {
        set_section_class(&mut doc, name, WndClass::WndButton);
    }
    doc
}

pub fn prepare_legacy_large_msg_layout(archive_doc: &LayoutDoc) -> LayoutDoc {
    let mut doc = archive_doc.clone();
    doc.hash = LEGACY_LARGE_MSG_HASH;
    reparent_unlinked_to_root(&mut doc, "Main");
    for name in ["m_txtTitle", "m_msgDetailInfo"] {
        set_section_class(&mut doc, name, WndClass::WndText);
    }
    set_section_prop(&mut doc, "m_msgDetailInfo", "MultiLine", "1");
    for name in ["m_btnPreMsg", "m_btnNextMsg"] {
        set_section_class(&mut doc, name, WndClass::WndLabeledBtn);
    }
    for name in ["Main", "m_MainBg"] {
        let has_image = doc
            .section(name)
            .and_then(|sec| sec.get_bytes("Image"))
            .is_some_and(|img| !img.is_empty());
        if has_image {
            set_section_class(&mut doc, name, WndClass::WndImage);
        }
    }
    doc
}

pub(crate) fn collect_pop_rows(pop: &jx2_quest::PopTable) -> Vec<String> {
    let mut families: Vec<(u32, &str)> = Vec::with_capacity(pop.family_count().min(64));
    for id in 1..=64u32 {
        if let Some(f) = pop.family(id) {
            families.push((f.id, f.name.as_str()));
            if families.len() >= pop.family_count() {
                break;
            }
        }
    }
    let mut rows = Vec::with_capacity(pop.entry_count().min(256));
    for id in 1..=256u32 {
        if rows.len() >= pop.entry_count() {
            break;
        }
        let Some(entry) = pop.entry(id) else {
            continue;
        };
        let family_name = families
            .iter()
            .find(|(fid, _)| *fid == entry.mother_id)
            .map(|(_, name)| *name)
            .or_else(|| pop.family(entry.mother_id).map(|f| f.name.as_str()))
            .unwrap_or("");
        let mut line = if family_name.is_empty() {
            entry.name.clone()
        } else {
            format!("{family_name} - {}", entry.name)
        };
        line.push_str(&format!(" (#{})", entry.task_id));
        if !entry.script_key.is_empty() {
            line.push_str(&format!(" [{}]", entry.script_key));
        }
        rows.push(line);
    }
    rows
}

pub(crate) fn select_initial_msg_id(table: &jx2_quest::LargeMsgTable) -> Option<u32> {
    let max_probe = u32::try_from(table.len().saturating_add(64)).unwrap_or(64);
    let mut first_present = None;
    for id in 1..=max_probe {
        if let Some(entry) = table.get(id) {
            if first_present.is_none() {
                first_present = Some(entry.msg_id);
            }
            if entry.pre_msg_id == 0 && entry.next_msg_id != 0 {
                return Some(entry.msg_id);
            }
        }
    }
    first_present
}

pub(crate) fn format_large_msg_body(raw: &str) -> String {
    let replaced = raw.replace("<enter/>", "\n");
    let mut out = String::with_capacity(replaced.len());
    let mut rest = replaced.as_str();
    while let Some(start) = rest.find('<') {
        out.push_str(&rest[..start]);
        let tail = &rest[start..];
        let lower = tail.to_ascii_lowercase();
        let is_color_tag = lower.starts_with("<color") || lower.starts_with("</color>");
        if let Some(end) = tail.find('>') {
            if is_color_tag {
                rest = &tail[end + 1..];
                continue;
            }
            out.push_str(&tail[..=end]);
            rest = &tail[end + 1..];
        } else {
            out.push_str(tail);
            rest = "";
        }
    }
    out.push_str(rest);
    out
}

#[derive(Debug, Default)]
pub(crate) struct PopLargeMsgUiState {
    pop_scroll_offset: usize,
    active_msg_id: Option<u32>,
}

impl PopLargeMsgUiState {
    fn is_pop_hash(hash: u32) -> bool {
        matches!(hash, LEGACY_POP_FRAME_HASH | POP_FALLBACK_HASH)
    }

    fn is_large_msg_hash(hash: u32) -> bool {
        matches!(hash, LEGACY_LARGE_MSG_HASH | LARGE_MSG_FALLBACK_HASH)
    }

    fn is_own_hash(hash: u32) -> bool {
        Self::is_pop_hash(hash) || Self::is_large_msg_hash(hash)
    }

    fn ensure_legacy_loaded(ctx: &mut ParityModuleCtx<'_>, hash: u32) {
        if ctx.shell.loader().by_hash(hash).is_some() {
            return;
        }
        let Some(source) = ctx.pak_source else {
            return;
        };
        let borrowed = source.borrow();
        let Some(archive) = borrowed
            .archives()
            .iter()
            .find(|pak| pak.contains_hash(hash))
        else {
            return;
        };
        if let Ok(doc) = jx2_ui::load_layout_from_pak(archive, hash) {
            let prepared = if hash == LEGACY_POP_FRAME_HASH {
                prepare_legacy_pop_frame_layout(&doc)
            } else {
                prepare_legacy_large_msg_layout(&doc)
            };
            ctx.shell.loader_mut().upsert(prepared);
        }
    }

    fn normalize_image_paths(screen: &mut OpenScreen) {
        let updates: Vec<(jx2_ui::WidgetId, Vec<u8>)> = screen
            .tree
            .arena()
            .iter()
            .filter_map(|w| {
                let path = w.props.get_bytes("Image")?;
                if path.is_empty() || path.starts_with(b"\\") || path.starts_with(b"/") {
                    return None;
                }
                let mut rooted = Vec::with_capacity(path.len() + 1);
                rooted.push(b'\\');
                rooted.extend_from_slice(path);
                Some((w.id, rooted))
            })
            .collect();
        for (id, path) in updates {
            if let Some(w) = screen.tree.widget_mut(id) {
                w.props.insert("Image", RawValue::raw(path));
            }
        }
    }

    fn bind_pop_widgets(
        screen: &mut OpenScreen,
        pak_source: Option<&Rc<RefCell<PakSpriteSource>>>,
    ) {
        for proto in [
            "bigBtn",
            "bigTitle",
            "popTitle",
            "popValue",
            "popBtnPrize",
            "popProgressBack",
            "popProgress",
        ] {
            hide_widget(screen, proto);
        }
        if let Some(w) = screen
            .tree
            .find("popListScroll")
            .and_then(|id| screen.tree.widget_mut(id))
        {
            w.local.y = 40;
            w.local.height = 277;
        }
        screen.tree.reflow();
        set_widget_button(screen, "btnListScrollUp", Some(SCRIPT_POP_SCROLL_UP));
        set_widget_button(screen, "btnListScrollDown", Some(SCRIPT_POP_SCROLL_DOWN));
        for close in ["BtnClose", "btnClose", "Close", "m_btnClose"] {
            if screen.tree.find(close).is_some() {
                set_widget_button(screen, close, Some(SCRIPT_POP_CLOSE));
            }
        }
        Self::normalize_image_paths(screen);
        strip_missing_sprites(screen, |h| sprite_exists_in_pak(pak_source, h));
    }

    fn bind_large_msg_widgets(
        screen: &mut OpenScreen,
        pak_source: Option<&Rc<RefCell<PakSpriteSource>>>,
    ) {
        set_widget_button(screen, "m_btnClose", Some(SCRIPT_LARGE_MSG_CLOSE));
        set_widget_button(screen, "m_btnPreMsg", Some(SCRIPT_LARGE_MSG_PREV));
        set_widget_button(screen, "m_btnNextMsg", Some(SCRIPT_LARGE_MSG_NEXT));
        for labeled in ["m_btnPreMsg", "m_btnNextMsg"] {
            if let Some(w) = screen
                .tree
                .find(labeled)
                .and_then(|id| screen.tree.widget_mut(id))
            {
                w.class = WndClass::WndLabeledBtn;
            }
        }
        set_widget_button(screen, "m_btnHelp", Some(SCRIPT_LARGE_MSG_HELP));
        Self::normalize_image_paths(screen);
        strip_missing_sprites(screen, |h| sprite_exists_in_pak(pak_source, h));
    }

    fn sync_large_msg_screen(&self, screen: &mut OpenScreen, table: &jx2_quest::LargeMsgTable) {
        if let Some(entry) = self.active_msg_id.and_then(|id| table.get(id)) {
            set_text_prop(
                screen,
                "m_txtTitle",
                &format!("Thông báo #{}", entry.msg_id),
            );
            set_text_prop(
                screen,
                "m_msgDetailInfo",
                &format_large_msg_body(&entry.msg_info),
            );
            set_widget_enabled(
                screen,
                "m_btnPreMsg",
                entry.pre_msg_id != 0 && table.get(entry.pre_msg_id).is_some(),
            );
            set_widget_enabled(
                screen,
                "m_btnNextMsg",
                entry.next_msg_id != 0 && table.get(entry.next_msg_id).is_some(),
            );
        } else {
            set_text_prop(screen, "m_txtTitle", "Thông báo");
            set_text_prop(screen, "m_msgDetailInfo", "");
            set_widget_enabled(screen, "m_btnPreMsg", false);
            set_widget_enabled(screen, "m_btnNextMsg", false);
        }
    }

    fn sync_open_large_msg_screens(&self, ctx: &mut ParityModuleCtx<'_>) {
        let table = ctx.session.large_msg_info();
        for screen in ctx
            .shell
            .screens_mut()
            .iter_mut()
            .filter(|s| Self::is_large_msg_hash(s.hash))
        {
            self.sync_large_msg_screen(screen, table);
        }
    }
}

impl ParityScreenModule for PopLargeMsgUiState {
    fn default_layouts(&self, docs: &mut Vec<LayoutDoc>) {
        docs.push(parse_layout(POP_FALLBACK_INI, POP_FALLBACK_HASH));
        docs.push(parse_layout(
            LARGE_MSG_FALLBACK_INI,
            LARGE_MSG_FALLBACK_HASH,
        ));
    }

    fn load_layouts(&self, archives: &[PakArchive], docs: &mut Vec<LayoutDoc>) {
        if let Some(doc) = archives
            .iter()
            .find(|pak| pak.contains_hash(LEGACY_POP_FRAME_HASH))
            .and_then(|pak| jx2_ui::load_layout_from_pak(pak, LEGACY_POP_FRAME_HASH).ok())
        {
            docs.push(prepare_legacy_pop_frame_layout(&doc));
        }
        if let Some(doc) = archives
            .iter()
            .find(|pak| pak.contains_hash(LEGACY_LARGE_MSG_HASH))
            .and_then(|pak| jx2_ui::load_layout_from_pak(pak, LEGACY_LARGE_MSG_HASH).ok())
        {
            docs.push(prepare_legacy_large_msg_layout(&doc));
        }
    }

    fn bind_widgets(
        &self,
        screen: &mut OpenScreen,
        pak_source: Option<&Rc<RefCell<PakSpriteSource>>>,
    ) {
        if Self::is_pop_hash(screen.hash) {
            Self::bind_pop_widgets(screen, pak_source);
        } else if Self::is_large_msg_hash(screen.hash) {
            Self::bind_large_msg_widgets(screen, pak_source);
        }
    }

    fn hides_party_hud(&self, screen: &OpenScreen) -> bool {
        Self::is_own_hash(screen.hash)
    }

    fn handle_open_target(
        &mut self,
        target: OpenTarget,
        raw_target: &str,
        ctx: &mut ParityModuleCtx<'_>,
    ) -> bool {
        if target != OpenTarget::Alerts {
            return false;
        }
        match raw_target.trim().to_ascii_lowercase().as_str() {
            "pop" => {
                if ctx
                    .shell
                    .screens()
                    .iter()
                    .any(|s| Self::is_pop_hash(s.hash))
                {
                    for hash in [LEGACY_POP_FRAME_HASH, POP_FALLBACK_HASH] {
                        close_screen_by_hash(ctx.shell, hash);
                    }
                    self.pop_scroll_offset = 0;
                    return true;
                }
                Self::ensure_legacy_loaded(ctx, LEGACY_POP_FRAME_HASH);
                self.pop_scroll_offset = 0;
                open_preferred_world_screen(
                    ctx.shell,
                    ctx.pak_source,
                    ctx.audio,
                    LEGACY_POP_FRAME_HASH,
                    POP_FALLBACK_HASH,
                    false,
                );
                true
            }
            "largemsg" => {
                if ctx
                    .shell
                    .screens()
                    .iter()
                    .any(|s| Self::is_large_msg_hash(s.hash))
                {
                    for hash in [LEGACY_LARGE_MSG_HASH, LARGE_MSG_FALLBACK_HASH] {
                        close_screen_by_hash(ctx.shell, hash);
                    }
                    return true;
                }
                Self::ensure_legacy_loaded(ctx, LEGACY_LARGE_MSG_HASH);
                self.active_msg_id = select_initial_msg_id(ctx.session.large_msg_info());
                open_preferred_world_screen(
                    ctx.shell,
                    ctx.pak_source,
                    ctx.audio,
                    LEGACY_LARGE_MSG_HASH,
                    LARGE_MSG_FALLBACK_HASH,
                    false,
                );
                self.sync_open_large_msg_screens(ctx);
                true
            }
            _ => false,
        }
    }

    fn handle_ui_action(&mut self, action: &UiAction, ctx: &mut ParityModuleCtx<'_>) -> bool {
        let UiAction::RunScript(token) = action else {
            return false;
        };
        match token.as_str() {
            SCRIPT_POP_CLOSE => {
                for hash in [LEGACY_POP_FRAME_HASH, POP_FALLBACK_HASH] {
                    close_screen_by_hash(ctx.shell, hash);
                }
                self.pop_scroll_offset = 0;
                true
            }
            SCRIPT_POP_SCROLL_UP => {
                self.pop_scroll_offset = self.pop_scroll_offset.saturating_sub(1);
                true
            }
            SCRIPT_POP_SCROLL_DOWN => {
                let max_offset = collect_pop_rows(ctx.session.pop_tables())
                    .len()
                    .saturating_sub(1);
                self.pop_scroll_offset = self.pop_scroll_offset.saturating_add(1).min(max_offset);
                true
            }
            SCRIPT_LARGE_MSG_CLOSE => {
                for hash in [LEGACY_LARGE_MSG_HASH, LARGE_MSG_FALLBACK_HASH] {
                    close_screen_by_hash(ctx.shell, hash);
                }
                true
            }
            SCRIPT_LARGE_MSG_PREV | SCRIPT_LARGE_MSG_NEXT => {
                let table = ctx.session.large_msg_info();
                if let Some(entry) = self.active_msg_id.and_then(|id| table.get(id)) {
                    let next_id = if token.as_str() == SCRIPT_LARGE_MSG_PREV {
                        entry.pre_msg_id
                    } else {
                        entry.next_msg_id
                    };
                    if next_id != 0 && table.get(next_id).is_some() {
                        self.active_msg_id = Some(next_id);
                    }
                }
                self.sync_open_large_msg_screens(ctx);
                true
            }
            _ => false,
        }
    }

    fn draw_screen_overlay(
        &self,
        screen: &OpenScreen,
        part: &mut DrawList,
        _viewport: (i32, i32),
        session: &jx2_app::GameSession,
        _last_cursor: PointI,
        _metrics: &dyn TextMetrics,
    ) {
        if !Self::is_pop_hash(screen.hash) {
            return;
        }
        let main_rect = screen
            .tree
            .find("main")
            .and_then(|id| screen.tree.widget(id))
            .map(|w| w.absolute)
            .or_else(|| screen.tree.widget(screen.root).map(|w| w.absolute));
        let Some(main_rect) = main_rect else {
            return;
        };
        let scroll_right = screen
            .tree
            .find("popListScroll")
            .and_then(|id| screen.tree.widget(id))
            .map(|w| w.absolute.x)
            .unwrap_or(main_rect.x + 257);
        let clip_width = (scroll_right - main_rect.x - 4).max(0);
        let clip = RectI::new(main_rect.x, main_rect.y + 40, clip_width, 277);
        let rows = collect_pop_rows(session.pop_tables());
        let max_visible = ((clip.height - 18) / 20).max(1) as usize;
        for (row_idx, row) in rows
            .iter()
            .skip(self.pop_scroll_offset)
            .take(max_visible)
            .enumerate()
        {
            let rect = RectI::new(
                main_rect.x + 12,
                main_rect.y + 58 + (row_idx as i32) * 20,
                (main_rect.width - 24).max(0),
                20,
            );
            push_overlay_text(part, screen, clip, rect, row, [255, 232, 160]);
        }
    }

    fn reset(&mut self) {
        self.pop_scroll_offset = 0;
        self.active_msg_id = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_layouts_use_fallback_hashes_not_legacy_hashes() {
        let mut docs = Vec::new();
        PopLargeMsgUiState::default().default_layouts(&mut docs);
        let hashes: Vec<u32> = docs.iter().map(|d| d.hash).collect();
        assert_eq!(hashes, vec![POP_FALLBACK_HASH, LARGE_MSG_FALLBACK_HASH]);
        assert!(!hashes.contains(&LEGACY_POP_FRAME_HASH));
        assert!(!hashes.contains(&LEGACY_LARGE_MSG_HASH));
    }
}
