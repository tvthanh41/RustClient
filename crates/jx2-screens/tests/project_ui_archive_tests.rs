#[path = "support/project_ui.rs"]
mod project_ui;

use jx2_render::{GraphicsContext, RenderConfig};
use jx2_screens::host::{startup_fonts, ScreenHost};
use jx2_screens::login::LOGIN_SCREEN_HASH;
use jx2_screens::options::OPTIONS_SCREEN_HASH;
use jx2_screens::role_select::ROLE_SELECT_HASH;
use jx2_ui::render::{FontMetrics, SpriteKey, UiRenderer, UiSpriteAtlas, DEFAULT_ATLAS_SIZE};
use jx2_ui::RectI;

use project_ui::{solid_sprite, ProjectUiFixture};

const VIEWPORT: (u32, u32) = (320, 240);
const BADGE_PATH: &str = r"\project-ui\badge.spr";
const PATCH_LAYOUT: &[u8] = br"
[Main]
Left=10
Top=10
Width=150
Height=100

[ProjectBadge]
._WndType=WndImage
._Parent=Main
Left=20
Top=20
Image=\project-ui\badge.spr
";

#[test]
fn patch_layout_and_sprite_reach_the_renderer() {
    let fixture = ProjectUiFixture::new();
    let base_sprite = solid_sprite(3, [180, 45, 70]);
    let patch_sprite = solid_sprite(2, [35, 180, 90]);
    let key = SpriteKey::from_path(BADGE_PATH, 0);
    fixture.write_archive(
        "screen-ui.pak",
        &[
            (LOGIN_SCREEN_HASH, b"[Main]\nWidth=200\nHeight=200\n"),
            (OPTIONS_SCREEN_HASH, b"[Main]\nWidth=175\nHeight=125\n"),
            (key.hash, &base_sprite),
        ],
    );
    fixture.write_archive(
        "screen-ui-patch.pak",
        &[(LOGIN_SCREEN_HASH, PATCH_LAYOUT), (key.hash, &patch_sprite)],
    );

    let host =
        ScreenHost::with_project_ui(VIEWPORT, Vec::new(), None, Some(fixture.path())).unwrap();
    let loader = host.shell().loader();
    assert_eq!(
        loader
            .by_hash(OPTIONS_SCREEN_HASH)
            .unwrap()
            .section("Main")
            .unwrap()
            .explicit
            .get_i32("Width"),
        Some(175)
    );
    assert!(loader
        .by_hash(ROLE_SELECT_HASH)
        .unwrap()
        .section("EnterBtn")
        .is_some());

    let fonts = startup_fonts().unwrap();
    let metrics = FontMetrics::new(&fonts);
    let draw_list = host.draw_list(0, &metrics);
    let quad = draw_list.quads().find(|quad| quad.key == key).unwrap();
    assert_eq!(quad.dst, RectI::new(30, 30, 2, 2));

    let mut atlas = UiSpriteAtlas::new(DEFAULT_ATLAS_SIZE);
    let graphics = GraphicsContext::new_headless(VIEWPORT.0, VIEWPORT.1, RenderConfig::default());
    let mut renderer = graphics.as_ref().ok().map(|context| {
        UiRenderer::new(
            context.device(),
            context.queue(),
            context.texture_format,
            &atlas,
            &fonts,
            VIEWPORT,
        )
        .unwrap()
    });

    assert!(host.fill_sprite_atlas(&mut atlas, &draw_list).unwrap());
    let entry = atlas.entry(key).unwrap();
    let x = (entry.uv[0] * atlas.size() as f32) as usize;
    let y = (entry.uv[1] * atlas.size() as f32) as usize;
    let pixel = (y * atlas.size() as usize + x) * 4;
    assert_eq!(&atlas.pixels()[pixel..pixel + 4], &[35, 180, 90, 255]);
    assert!(!host.fill_sprite_atlas(&mut atlas, &draw_list).unwrap());

    let context = match graphics {
        Ok(context) => context,
        Err(err) => {
            eprintln!("Skipping GPU readback because no headless adapter is available: {err}");
            return;
        }
    };
    let renderer = renderer.as_mut().unwrap();
    renderer.update_sprite_atlas(context.queue(), &atlas);
    let stats = renderer.draw(
        context.device(),
        context.queue(),
        context.offscreen_view.as_ref().unwrap(),
        &draw_list,
        &atlas,
        Some(wgpu::Color::BLACK),
    );
    assert_eq!(stats.quads_missing, 0);
    assert_eq!(read_pixel(&context, 31, 31), [35, 180, 90, 255]);
}

#[test]
fn missing_archives_use_the_inline_login_layout() {
    let fixture = ProjectUiFixture::new();
    let host =
        ScreenHost::with_project_ui(VIEWPORT, Vec::new(), None, Some(fixture.path())).unwrap();
    let login = &host.shell().screens()[0];
    assert_eq!(login.hash, LOGIN_SCREEN_HASH);
    assert!(login.tree.find("AccountEdit").is_some());

    let fonts = startup_fonts().unwrap();
    let draw_list = host.draw_list(0, &FontMetrics::new(&fonts));
    let mut atlas = UiSpriteAtlas::new(DEFAULT_ATLAS_SIZE);
    assert!(!host.fill_sprite_atlas(&mut atlas, &draw_list).unwrap());
}

#[test]
fn malformed_patch_layout_reports_the_archive_and_hash() {
    let fixture = ProjectUiFixture::new();
    fixture.write_archive("screen-ui-patch.pak", &[(LOGIN_SCREEN_HASH, b"invalid")]);
    let Err(error) = ScreenHost::with_project_ui(VIEWPORT, Vec::new(), None, Some(fixture.path()))
    else {
        panic!("expected invalid layout to fail startup");
    };
    assert_eq!(error.kind(), std::io::ErrorKind::InvalidData);
    assert!(error.to_string().contains("screen-ui-patch.pak"));
    assert!(error.to_string().contains("0x4a583507"));
}

#[test]
fn atlas_overflow_reports_the_frame_that_did_not_fit() {
    let fixture = ProjectUiFixture::new();
    let key = SpriteKey::from_path(BADGE_PATH, 0);
    fixture.write_archive(
        "screen-ui.pak",
        &[
            (LOGIN_SCREEN_HASH, PATCH_LAYOUT),
            (key.hash, &solid_sprite(64, [35, 180, 90])),
        ],
    );
    let host =
        ScreenHost::with_project_ui(VIEWPORT, Vec::new(), None, Some(fixture.path())).unwrap();
    let fonts = startup_fonts().unwrap();
    let draw_list = host.draw_list(0, &FontMetrics::new(&fonts));
    let mut atlas = UiSpriteAtlas::new(64);
    let error = host.fill_sprite_atlas(&mut atlas, &draw_list).unwrap_err();
    assert!(error.to_string().contains("64 px"));
    assert_eq!(atlas.overflow(), &[key]);
}

fn read_pixel(context: &GraphicsContext, x: u32, y: u32) -> [u8; 4] {
    let buffer = context.device().create_buffer(&wgpu::BufferDescriptor {
        label: Some("project_ui_pixel"),
        size: 4,
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut copy = context.device().create_command_encoder(&Default::default());
    copy.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture: context.offscreen_target.as_ref().unwrap(),
            mip_level: 0,
            origin: wgpu::Origin3d { x, y, z: 0 },
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout::default(),
        },
        wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
    );
    context.queue().submit([copy.finish()]);

    let slice = buffer.slice(..);
    let (tx, rx) = std::sync::mpsc::channel();
    slice.map_async(wgpu::MapMode::Read, move |result| tx.send(result).unwrap());
    context.instance.poll_all(true);
    rx.recv().unwrap().unwrap();
    slice.get_mapped_range().unwrap()[..4].try_into().unwrap()
}
