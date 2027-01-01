use std::path::Path;
use std::sync::{Arc, OnceLock};

use jx2_app::GameSession;
use jx2_render::{
    GraphicsContext, IsometricCamera, MeshId, RenderConfig, SceneItem, ANI_EOF_SENTINEL, ANI_MAGIC,
    EFFECT_3E_MAGIC_3DE, MESH_MAGIC, MIN_MESH_HEADER_SIZE, SPR_MAGIC,
};
use jx2_screens::host::{startup_fonts, world_item_layouts, ScreenHost};
use jx2_screens::{WorldGpuRenderer, WorldRenderInputs};
use jx2_ui::render::{append_solid_box, UiRenderer, UiSpriteAtlas, UiTextCmd};
use jx2_ui::widgets::{FixedMetrics, MemoryClipboard};
use jx2_ui::{DawnUiShell, DrawItem, DrawList, LayoutLoader, RectI, WidgetId};
use jx2_vfs::{resolve_package_ini, FindFileMode, VfsConfig, VirtualFileSystem};
use jx2_world::{RenderFrame, SkillEffectRenderDescriptor, WorldSimulation};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const CLEAR_COLOR: wgpu::Color = wgpu::Color {
    r: 0.04,
    g: 0.07,
    b: 0.10,
    a: 1.0,
};

fn base_client_vfs() -> Option<Arc<VirtualFileSystem>> {
    static VFS: OnceLock<Option<Arc<VirtualFileSystem>>> = OnceLock::new();
    VFS.get_or_init(|| {
        let client_path = std::env::var_os("JX2_CLIENT_DIR")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| Path::new(REAL_CLIENT_DIR).to_path_buf());
        if !client_path.exists() {
            return None;
        }
        let (_ini_path, package_ini_name) = resolve_package_ini(&client_path)?;
        let vfs = VirtualFileSystem::init_strict(VfsConfig {
            root_dir: client_path,
            package_ini_name: package_ini_name.clone(),
            find_mode: FindFileMode::PakFirst,
        })
        .unwrap_or_else(|e| panic!("cannot initialize VFS from {package_ini_name}: {e}"));
        if vfs.package_count() == 0 {
            return None;
        }
        Some(Arc::new(vfs))
    })
    .clone()
}

fn create_offscreen_target(
    ctx: &GraphicsContext,
    width: u32,
    height: u32,
) -> (wgpu::Texture, wgpu::TextureView) {
    let texture = ctx.device().create_texture(&wgpu::TextureDescriptor {
        label: Some("frame_alloc_morph_offscreen_target"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: ctx.texture_format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    (texture, view)
}

fn readback_rgba8(
    ctx: &GraphicsContext,
    texture: &wgpu::Texture,
    width: u32,
    height: u32,
) -> Vec<u8> {
    let unpadded_bytes_per_row = width * 4;
    let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let padded_bytes_per_row = unpadded_bytes_per_row.div_ceil(align) * align;

    let staging = ctx.device().create_buffer(&wgpu::BufferDescriptor {
        label: Some("frame_alloc_morph_readback_staging"),
        size: u64::from(padded_bytes_per_row) * u64::from(height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });

    let mut encoder = ctx
        .device()
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("frame_alloc_morph_readback_encoder"),
        });
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &staging,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded_bytes_per_row),
                rows_per_image: Some(height),
            },
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
    ctx.queue().submit(std::iter::once(encoder.finish()));

    let slice = staging.slice(..);
    let (tx, rx) = std::sync::mpsc::channel();
    slice.map_async(wgpu::MapMode::Read, move |res| {
        let _ = tx.send(res);
    });
    let _ = ctx.device().poll(wgpu::PollType::wait_indefinitely());
    rx.recv()
        .expect("readback channel closed")
        .expect("readback map_async failed");

    let mapped = slice.get_mapped_range().expect("get_mapped_range failed");
    let mut out = Vec::with_capacity((unpadded_bytes_per_row * height) as usize);
    for row in 0..height as usize {
        let start = row * padded_bytes_per_row as usize;
        out.extend_from_slice(&mapped[start..start + unpadded_bytes_per_row as usize]);
    }
    drop(mapped);
    staging.unmap();
    out
}

fn build_solid_red_spr() -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&SPR_MAGIC);
    out.extend_from_slice(&4u16.to_le_bytes());
    out.extend_from_slice(&4u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&256u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&[0u8; 12]);

    let mut palette = vec![0u8; 256 * 3];
    palette[3] = 255;
    palette[4] = 0;
    palette[5] = 0;
    out.extend_from_slice(&palette);

    let mut frame_bytes = Vec::new();
    frame_bytes.extend_from_slice(&4u16.to_le_bytes());
    frame_bytes.extend_from_slice(&4u16.to_le_bytes());
    frame_bytes.extend_from_slice(&0i16.to_le_bytes());
    frame_bytes.extend_from_slice(&0i16.to_le_bytes());
    for _ in 0..4 {
        frame_bytes.extend_from_slice(&[4, 255, 1, 1, 1, 1]);
    }
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&(frame_bytes.len() as u32).to_le_bytes());
    out.extend_from_slice(&frame_bytes);
    out
}

fn build_morph_base_mesh_bytes() -> Vec<u8> {
    let num_v = 3usize;
    let num_f = 1usize;
    let mut out = vec![0u8; MIN_MESH_HEADER_SIZE];
    out[0x54..0x58].copy_from_slice(&MESH_MAGIC.to_le_bytes());
    out[0x90..0x94].copy_from_slice(&(num_v as u32).to_le_bytes());
    out[0x94..0x98].copy_from_slice(&(num_f as u32).to_le_bytes());

    let pos_off = MIN_MESH_HEADER_SIZE as u32;
    let norm_off = pos_off + (num_v * 12) as u32;
    let uv_off = norm_off + (num_v * 12) as u32;
    let idx_off = uv_off + (num_v * 12) as u32;
    let attr_off = idx_off + (num_f * 12) as u32;
    let total = attr_off + (num_f * 4) as u32;

    out[0x9c..0xa0].copy_from_slice(&pos_off.to_le_bytes());
    out[0xa0..0xa4].copy_from_slice(&norm_off.to_le_bytes());
    out[0xa8..0xac].copy_from_slice(&uv_off.to_le_bytes());
    out[0xb4..0xb8].copy_from_slice(&idx_off.to_le_bytes());
    out[0xb8..0xbc].copy_from_slice(&attr_off.to_le_bytes());
    out[0xbc..0xc0].copy_from_slice(&0u32.to_le_bytes());
    out.resize(total as usize, 0);

    let verts = [[-5.0f32, 0.0, 5.0], [5.0, 0.0, 5.0], [0.0, 0.0, -5.0]];
    for (i, v) in verts.iter().enumerate() {
        let base = pos_off as usize + i * 12;
        out[base..base + 4].copy_from_slice(&v[0].to_le_bytes());
        out[base + 4..base + 8].copy_from_slice(&v[1].to_le_bytes());
        out[base + 8..base + 12].copy_from_slice(&v[2].to_le_bytes());

        let nbase = norm_off as usize + i * 12;
        out[nbase + 8..nbase + 12].copy_from_slice(&1.0f32.to_le_bytes());
    }
    let idx_base = idx_off as usize;
    out[idx_base..idx_base + 4].copy_from_slice(&0u32.to_le_bytes());
    out[idx_base + 4..idx_base + 8].copy_from_slice(&1u32.to_le_bytes());
    out[idx_base + 8..idx_base + 12].copy_from_slice(&2u32.to_le_bytes());
    out
}

fn build_morph_ani_bytes() -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&ANI_MAGIC.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&1u32.to_le_bytes()); // num_anims = 1

    // Clip header: anim_type = 1 (VertexMorph) + 30-byte name
    out.extend_from_slice(&1u32.to_le_bytes());
    let mut name = [0u8; 30];
    name[..5].copy_from_slice(b"morph");
    out.extend_from_slice(&name);

    // 4 bytes padding + (num_verts=3, num_frames=2, frame_interval=500.0)
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&3u32.to_le_bytes());
    out.extend_from_slice(&2u32.to_le_bytes());
    out.extend_from_slice(&500.0f32.to_le_bytes());

    // vertex_indices: [0, 1, 2]
    for idx in 0..3u32 {
        out.extend_from_slice(&idx.to_le_bytes());
    }

    // Frame 0 places the triangle on the LEFT (x in [-45, -10]); Frame 1 places it on the RIGHT (x in [10, 45]).
    let frame_verts: [[f32; 3]; 6] = [
        [-45.0, 20.0, 0.0],  // v0 f0
        [10.0, 20.0, 0.0],   // v0 f1
        [-10.0, 20.0, 0.0],  // v1 f0
        [45.0, 20.0, 0.0],   // v1 f1
        [-28.0, -20.0, 0.0], // v2 f0
        [28.0, -20.0, 0.0],  // v2 f1
    ];
    for p in frame_verts {
        for coord in p {
            out.extend_from_slice(&coord.to_le_bytes());
        }
    }
    out.extend_from_slice(&ANI_EOF_SENTINEL.to_le_bytes());
    out
}

fn build_type6_morph_3e(spr_path: &[u8], mesh_path: &[u8], ani_path: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(EFFECT_3E_MAGIC_3DE);
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&1u32.to_le_bytes());
    out.extend_from_slice(&1000u32.to_le_bytes());
    out.extend_from_slice(&18.0f32.to_le_bytes());
    out.extend_from_slice(&[0u8; 12]);

    let mut def = vec![0u8; 440];
    def[0x00] = 6;
    def[0x04..0x09].copy_from_slice(b"emit6");
    def[0x30..0x34].copy_from_slice(&1.0f32.to_le_bytes());
    def[0x34..0x38].copy_from_slice(&1.0f32.to_le_bytes());
    def[0x38..0x3c].copy_from_slice(&1.0f32.to_le_bytes());
    def[0x3c..0x40].copy_from_slice(&1u32.to_le_bytes());
    def[0x40..0x44].copy_from_slice(&1u32.to_le_bytes());
    def[0x44..0x44 + spr_path.len().min(63)].copy_from_slice(&spr_path[..spr_path.len().min(63)]);
    // flags = 0x0001_0000 (depth_test = false, AlphaBlend)
    def[0x84..0x88].copy_from_slice(&0x0001_0000u32.to_le_bytes());
    def[0x88..0x8c].copy_from_slice(&1.0f32.to_le_bytes());
    def[0x90..0x90 + mesh_path.len().min(159)]
        .copy_from_slice(&mesh_path[..mesh_path.len().min(159)]);
    def[0x130..0x130 + ani_path.len().min(135)]
        .copy_from_slice(&ani_path[..ani_path.len().min(135)]);
    out.extend_from_slice(&def);
    out.extend_from_slice(&[0u8; 24]);
    out
}

fn make_descriptor(raw_sfx_path: Vec<u8>, elapsed_ms: f32) -> SkillEffectRenderDescriptor {
    SkillEffectRenderDescriptor {
        raw_sfx_path,
        world_mps: (500, 420),
        height: 0,
        elapsed_ms,
        looping: false,
        crit: false,
        socket_world_transform: None,
        dir: 0,
        rotate_by_dir: false,
        render_below_entity: false,
    }
}

fn has_red_pixel_in_x_range(pixels: &[u8], width: u32, height: u32, x0: u32, x1: u32) -> bool {
    for y in 0..height {
        for x in x0..x1 {
            let idx = ((y * width + x) * 4) as usize;
            if pixels[idx] >= 180 && pixels[idx + 1] <= 40 && pixels[idx + 2] <= 40 {
                return true;
            }
        }
    }
    false
}

#[test]
fn concurrent_type6_morph_instances_render_distinct_vertices_with_zero_gpu_buffer_churn() {
    let Some(client_vfs) = base_client_vfs() else {
        eprintln!("Skipping: real PAK client not present");
        return;
    };
    let temp = std::env::temp_dir().join("jx2_frame_alloc_and_morph_tests");
    let _ = std::fs::remove_dir_all(&temp);
    std::fs::create_dir_all(temp.join(r"spr\vfx3d")).unwrap();
    std::fs::create_dir_all(temp.join(r"image\effect\sfx")).unwrap();

    std::fs::write(temp.join(r"spr\vfx3d\red.spr"), build_solid_red_spr()).unwrap();
    std::fs::write(
        temp.join(r"image\effect\sfx\morph_tri.mesh"),
        build_morph_base_mesh_bytes(),
    )
    .unwrap();
    std::fs::write(
        temp.join(r"image\effect\sfx\morph_tri.ani"),
        build_morph_ani_bytes(),
    )
    .unwrap();
    std::fs::write(
        temp.join(r"image\effect\sfx\morph_twin.3e"),
        build_type6_morph_3e(
            br"\spr\vfx3d\red.spr",
            br"\image\effect\sfx\morph_tri.mesh",
            br"\image\effect\sfx\morph_tri.ani",
        ),
    )
    .unwrap();

    let vfs = Arc::new(VirtualFileSystem::new(&temp, FindFileMode::DiskFirst));
    let sim = WorldSimulation::new(client_vfs).expect("WorldSimulation");
    let mut camera = IsometricCamera::new(128, 128);
    camera.look_at(500, 500, Some(5500));

    let ctx = GraphicsContext::new_headless(128, 128, RenderConfig::default())
        .expect("headless GraphicsContext");
    let (target_tex, target_view) = create_offscreen_target(&ctx, 128, 128);
    let mut renderer = WorldGpuRenderer::new(&ctx, (128, 128));

    let mut frame_both = RenderFrame::default();
    frame_both
        .skill_effects
        .push(make_descriptor(b"morph_twin.3e".to_vec(), 0.0));
    frame_both
        .skill_effects
        .push(make_descriptor(b"morph_twin.3e".to_vec(), 500.0));

    let inputs_both = WorldRenderInputs {
        map_generation: 1,
        camera: &camera,
        region_grid: None,
        render_frame: Some(&frame_both),
        vfs: Some(&vfs),
        sim: &sim,
        local_pos_mps: None,
        local_attacking: false,
    };

    // Compose check: both concurrent draws share the original MeshId Arc without cloning MeshFile.
    let composed = renderer.compose_scene_queue(&ctx, &inputs_both, &frame_both);
    assert_eq!(composed.len(), 2);
    let (SceneItem::Mesh(m0), SceneItem::Mesh(m1)) =
        (&composed.items()[0].item, &composed.items()[1].item)
    else {
        panic!("expected two SceneItem::Mesh items");
    };
    assert_ne!(m0.mesh.id, MeshId::UNCACHED);
    assert!(Arc::ptr_eq(&m0.mesh, &m1.mesh));
    assert_ne!(m0.morph_overrides, m1.morph_overrides);

    // Warmup frame uploads base mesh IB/VB once into MeshGpuCache.
    renderer.render_world(&ctx, &target_view, CLEAR_COLOR, &inputs_both, 10);
    let stats_warmup = renderer.entity_pipeline_cache_stats();
    assert_eq!(stats_warmup.last_morph_vertices_uploaded, 6);

    // Subsequent frames with two concurrent morph draws incur 0 GPU VB/IB allocations.
    renderer.render_world(&ctx, &target_view, CLEAR_COLOR, &inputs_both, 20);
    let stats_f2 = renderer.entity_pipeline_cache_stats();
    renderer.render_world(&ctx, &target_view, CLEAR_COLOR, &inputs_both, 30);
    let stats_f3 = renderer.entity_pipeline_cache_stats();

    assert_eq!(stats_f2.mesh_cache_uploads, stats_warmup.mesh_cache_uploads);
    assert_eq!(stats_f3.mesh_cache_uploads, stats_warmup.mesh_cache_uploads);
    assert_eq!(
        stats_f2.morph_slab_generation,
        stats_warmup.morph_slab_generation
    );
    assert_eq!(
        stats_f3.morph_slab_generation,
        stats_warmup.morph_slab_generation
    );
    assert_eq!(stats_f3.last_morph_vertices_uploaded, 6);

    let px_both = readback_rgba8(&ctx, &target_tex, 128, 128);
    assert!(
        has_red_pixel_in_x_range(&px_both, 128, 128, 0, 64),
        "t=0 morph instance must render red pixels in left half"
    );
    assert!(
        has_red_pixel_in_x_range(&px_both, 128, 128, 64, 128),
        "t=500 morph instance must render red pixels in right half"
    );

    // Verify single-instance frames only light their respective side (proves non-aliasing per-frame updates).
    let mut frame_left = RenderFrame::default();
    frame_left
        .skill_effects
        .push(make_descriptor(b"morph_twin.3e".to_vec(), 0.0));
    let inputs_left = WorldRenderInputs {
        render_frame: Some(&frame_left),
        ..inputs_both
    };
    renderer.render_world(&ctx, &target_view, CLEAR_COLOR, &inputs_left, 40);
    let px_left = readback_rgba8(&ctx, &target_tex, 128, 128);
    assert!(has_red_pixel_in_x_range(&px_left, 128, 128, 0, 64));
    assert!(!has_red_pixel_in_x_range(&px_left, 128, 128, 64, 128));

    let _ = std::fs::remove_dir_all(&temp);
}

#[test]
fn ui_renderer_record_draw_reuses_scratch_buffers_and_matches_draw() {
    let ctx = GraphicsContext::new_headless(128, 128, RenderConfig::default())
        .expect("headless GraphicsContext");
    let (_, target_view) = create_offscreen_target(&ctx, 128, 128);
    let atlas = UiSpriteAtlas::new(64);
    let fonts = startup_fonts().expect("startup_fonts");
    let mut renderer = UiRenderer::new(
        ctx.device(),
        ctx.queue(),
        ctx.texture_format,
        &atlas,
        &fonts,
        (128, 128),
    )
    .expect("UiRenderer");

    let mut list = DrawList::default();
    append_solid_box(
        &mut list,
        WidgetId::new(1, 1),
        RectI::new(10, 10, 48, 32),
        [30, 160, 220, 255],
        [255, 255, 255, 255],
        RectI::new(0, 0, 128, 128),
    );
    list.items.push(DrawItem::Text(UiTextCmd {
        widget: WidgetId::new(1, 2),
        text: Arc::from("JX2"),
        font: 12,
        color: [255, 220, 120],
        border: Some([0, 0, 0]),
        rect: RectI::new(12, 16, 44, 16),
        h_align: 0,
        v_align: 0,
        multiline: false,
        row_space: 0,
        scissor: RectI::new(0, 0, 128, 128),
    }));

    let mut enc = ctx
        .device()
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("ui_scratch_warmup"),
        });
    let stats_1 = renderer.record_draw(
        ctx.device(),
        ctx.queue(),
        &mut enc,
        &target_view,
        &list,
        &atlas,
        Some(wgpu::Color::BLACK),
    );
    ctx.queue().submit(std::iter::once(enc.finish()));
    let cap_after_first = renderer.scratch_capacities();
    assert!(cap_after_first.0 >= stats_1.vertices && stats_1.vertices > 0);
    assert!(cap_after_first.1 >= stats_1.batches && stats_1.batches > 0);

    for _ in 0..3 {
        let mut enc_repeat = ctx
            .device()
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("ui_scratch_repeat"),
            });
        let stats_n = renderer.record_draw(
            ctx.device(),
            ctx.queue(),
            &mut enc_repeat,
            &target_view,
            &list,
            &atlas,
            Some(wgpu::Color::BLACK),
        );
        ctx.queue().submit(std::iter::once(enc_repeat.finish()));
        assert_eq!(stats_n, stats_1);
        assert_eq!(renderer.scratch_capacities(), cap_after_first);
    }

    let stats_draw = renderer.draw(
        ctx.device(),
        ctx.queue(),
        &target_view,
        &list,
        &atlas,
        Some(wgpu::Color::BLACK),
    );
    assert_eq!(stats_draw, stats_1);
    assert_eq!(renderer.scratch_capacities(), cap_after_first);
}

#[test]
fn screen_host_chat_view_arc_reuses_across_unchanged_ticks_and_gates_idle_views() {
    let Some(vfs) = base_client_vfs() else {
        eprintln!("Skipping: real PAK client not present");
        return;
    };
    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation");
    let session = GameSession::new(sim);
    let mut shell = DawnUiShell::new(
        LayoutLoader::from_docs(world_item_layouts()),
        (800, 600),
        Box::new(MemoryClipboard::default()),
    );
    assert!(shell.open(0x4A58_350C));
    let mut host = ScreenHost::new((800, 600), shell);
    host.attach_world_items(session, &vfs, None)
        .expect("attach_world_items");

    let metrics = FixedMetrics { per_char: 8 };
    host.tick_with(100, &metrics);
    let _ = host.draw_list(100, &metrics);
    let arc_1 = host
        .cached_chat_view_arc()
        .expect("world attached => cached chat view");

    // Idle gates must not require party HUD members or stall notice when inactive.
    {
        let session_ref = host.world_session().expect("world session");
        assert!(!session_ref.has_party_hud_members(None));
        assert!(session_ref.buyer_stall_idle_notice().is_none());
    }

    // Unchanged tick + draw_list reuses the exact same Arc<ChatPanelView> allocation.
    host.tick_with(116, &metrics);
    let _ = host.draw_list(116, &metrics);
    let arc_2 = host.cached_chat_view_arc().unwrap();
    assert!(
        Arc::ptr_eq(&arc_1, &arc_2),
        "unchanged chat revision must reuse cached Arc<ChatPanelView>"
    );

    // Direct session chat mutation invalidates via revision and shows in draw_list even without tick_with.
    host.world_session_mut()
        .unwrap()
        .push_system_message("cache invalidation test");
    let dl = host.draw_list(116, &metrics);
    assert!(dl
        .texts()
        .any(|t| t.text.contains("cache invalidation test")));
    let arc_3 = host.cached_chat_view_arc().unwrap();
    assert!(!Arc::ptr_eq(&arc_1, &arc_3));
    assert_eq!(arc_3.messages.len(), arc_1.messages.len() + 1);
}

#[test]
fn ui_text_appends_without_temporary_vertices() {
    let ctx = GraphicsContext::new_headless(160, 128, RenderConfig::default())
        .expect("headless GraphicsContext");
    let (_, target_view) = create_offscreen_target(&ctx, 160, 128);
    let atlas = UiSpriteAtlas::new(64);
    let fonts = startup_fonts().expect("startup_fonts");
    let mut renderer = UiRenderer::new(
        ctx.device(),
        ctx.queue(),
        ctx.texture_format,
        &atlas,
        &fonts,
        (160, 128),
    )
    .expect("UiRenderer");

    // Verify direct emit_text_vertices matches build_text_vertices bit-for-bit, including
    // decorations, KeyHint key-caps, and missing glyph counts, without reallocating the target Vec.
    let font12 = fonts.by_height(12).expect("12px startup font");
    let rich = jx2_text::RichText::parse(
        "<color=yellow>JX2</color> <F3> 漢字",
        &jx2_text::TextContext::default(),
    );
    let measurer = jx2_text::AsfMeasurer::new(font12, jx2_text::AdvanceMode::InkFit);
    let laid_out = jx2_text::layout(&rich, &measurer, &jx2_text::LayoutOptions::default());
    let (expected_verts, expected_missing) =
        jx2_render::build_text_vertices(renderer.glyph_atlas(), &rich, &laid_out, [8.0, 12.0], 12);
    assert!(!expected_verts.is_empty());
    assert_eq!(
        expected_missing, 2,
        "two CJK glyphs absent from TCVN3 atlas"
    );

    let mut streamed = Vec::with_capacity(expected_verts.len() + 16);
    let initial_ptr = streamed.as_ptr();
    let initial_cap = streamed.capacity();
    let streamed_missing = jx2_render::emit_text_vertices(
        renderer.glyph_atlas(),
        &rich,
        &laid_out,
        [8.0, 12.0],
        12,
        |v| streamed.push(v),
    );
    assert_eq!(streamed_missing, expected_missing);
    assert_eq!(streamed, expected_verts);
    assert_eq!(streamed.as_ptr(), initial_ptr);
    assert_eq!(streamed.capacity(), initial_cap);

    // Exercise production caller: UiRenderer::record_draw -> build_batches_into -> text_vertices.
    let mut list = DrawList::default();
    append_solid_box(
        &mut list,
        WidgetId::new(1, 1),
        RectI::new(4, 4, 152, 120),
        [20, 40, 60, 255],
        [255, 255, 255, 255],
        RectI::new(0, 0, 160, 128),
    );
    list.items.push(DrawItem::Text(UiTextCmd {
        widget: WidgetId::new(1, 2),
        text: Arc::from("HP 500/1000"),
        font: 12,
        color: [255, 220, 120],
        border: Some([0, 0, 0]),
        rect: RectI::new(10, 12, 140, 18),
        h_align: 0,
        v_align: 0,
        multiline: false,
        row_space: 0,
        scissor: RectI::new(0, 0, 160, 128),
    }));
    list.items.push(DrawItem::Text(UiTextCmd {
        widget: WidgetId::new(1, 3),
        text: Arc::from("MP 120/400 漢字"),
        font: 12,
        color: [120, 200, 255],
        border: None,
        rect: RectI::new(10, 36, 140, 18),
        h_align: 1,
        v_align: 1,
        multiline: false,
        row_space: 0,
        scissor: RectI::new(8, 30, 144, 30),
    }));

    let prepared_before = renderer.build_batches(&list, &atlas);
    assert_eq!(prepared_before.stats.texts_drawn, 2);
    let fallback = jx2_text::SystemFallbackFont::default_or_none();
    let missing_cjk = "漢字"
        .chars()
        .filter(|&ch| fallback.glyph_at_height(u32::from(ch), 12).is_none())
        .count();
    assert_eq!(prepared_before.stats.glyphs_missing as usize, missing_cjk);
    assert!(prepared_before.batches.len() >= 3);

    let mut enc_warm = ctx
        .device()
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("ui_text_stream_warmup"),
        });
    let stats_warm = renderer.record_draw(
        ctx.device(),
        ctx.queue(),
        &mut enc_warm,
        &target_view,
        &list,
        &atlas,
        Some(wgpu::Color::BLACK),
    );
    ctx.queue().submit(std::iter::once(enc_warm.finish()));
    let cap_warm = renderer.scratch_capacities();
    let (hits_warm, misses_warm) = renderer.layout_cache_stats();

    let mut enc_repeat = ctx
        .device()
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("ui_text_stream_repeat"),
        });
    let stats_repeat = renderer.record_draw(
        ctx.device(),
        ctx.queue(),
        &mut enc_repeat,
        &target_view,
        &list,
        &atlas,
        Some(wgpu::Color::BLACK),
    );
    ctx.queue().submit(std::iter::once(enc_repeat.finish()));

    assert_eq!(stats_repeat, stats_warm);
    assert_eq!(stats_repeat, prepared_before.stats);
    assert_eq!(renderer.scratch_capacities(), cap_warm);
    assert_eq!(renderer.layout_cache_stats(), (hits_warm + 2, misses_warm));

    let prepared_after = renderer.build_batches(&list, &atlas);
    assert_eq!(prepared_after.vertices, prepared_before.vertices);
    assert_eq!(prepared_after.batches, prepared_before.batches);
}
