use jx2_screens::host::ScreenHost;
use jx2_ui::render::UiSpriteAtlas;
use jx2_ui::widgets::TextMetrics;
use jx2_ui::{DrawItem, SpriteKey};

use super::project_ui::{solid_sprite, ProjectUiFixture};

const ART_PATH: &str = r"\project-ui\front-panel.spr";

pub fn write_front_end_skin(
    fixture: &ProjectUiFixture,
    layouts: &[(u32, &[u8])],
    extra_entries: &[(u32, &[u8])],
) {
    let sprite = solid_sprite(2, [25, 56, 80]);
    let key = SpriteKey::from_path(ART_PATH, 0);
    let skinned_layouts: Vec<_> = layouts
        .iter()
        .map(|(hash, ini)| {
            let properties = ini
                .strip_prefix(b"[Main]\n")
                .or_else(|| ini.strip_prefix(b"[Main]\r\n"))
                .expect("project layout root");
            let root = format!("[Main]\nImage={ART_PATH}\nStretch=1\n");
            let mut payload = root.into_bytes();
            payload.extend_from_slice(properties);
            (*hash, payload)
        })
        .collect();
    let mut entries: Vec<_> = skinned_layouts
        .iter()
        .map(|(hash, ini)| (*hash, ini.as_slice()))
        .collect();
    entries.push((key.hash, &sprite));
    entries.extend_from_slice(extra_entries);
    fixture.write_archive("screen-ui.pak", &entries);
}

pub fn assert_archived_panel(
    host: &ScreenHost,
    now_ms: u32,
    metrics: &dyn TextMetrics,
    hash: u32,
    title: &str,
) {
    let screen = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == hash)
        .unwrap();
    let root = screen.tree.widget(screen.root).unwrap();
    let title_widget = screen
        .tree
        .widget(screen.tree.find("Title").unwrap())
        .unwrap();
    let draw = host.draw_list(now_ms, metrics);
    let key = SpriteKey::from_path(ART_PATH, 0);
    let title = draw
        .items
        .iter()
        .position(|item| {
            matches!(item, DrawItem::Text(text) if text.text.as_ref() == title
                && text.widget == title_widget.id && text.rect == title_widget.absolute)
        })
        .unwrap();
    assert!(draw.items[..title].iter().any(|item| {
        matches!(item, DrawItem::Quad(quad) if quad.widget == root.id
            && quad.dst == root.absolute && quad.key == key && quad.stretch)
    }));
    assert!(!draw.quads().any(|quad| {
        quad.widget == root.id && quad.dst == root.absolute && quad.key == SpriteKey::SOLID
    }));

    let mut atlas = UiSpriteAtlas::new(64);
    assert!(host.fill_sprite_atlas(&mut atlas, &draw).unwrap());
    assert!(draw
        .sprite_keys()
        .into_iter()
        .all(|key| atlas.entry(key).is_some()));
}
