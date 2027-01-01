use super::*;
use crate::world_renderer::{
    cache::{spr_frame_index, CachedSprFrame},
    vfx_3e::{emitter_size, evaluate_type6_mesh, sample_emitter, PrimitiveMeshes},
    vfx_math::{
        build_3e_local_srt_with_pivot, build_3e_socket_world_transform_with_pivot, empty_pose,
        evaluate_track_time_ms, push_centered_sprite_quad, spr_frame_tex_key,
    },
};
use jx2_render::{mat4_mul, Effect3eFile, EffectEmitterDef, SceneLayer, SceneQueue, SprFile};

type Matrix = [[f32; 4]; 4];

pub(super) struct PreviewFrame<'a> {
    pub device: &'a wgpu::Device,
    pub queue: &'a wgpu::Queue,
    pub vfs: &'a VirtualFileSystem,
    pub textures: &'a mut EntityTextureCache,
    pub elapsed_ms: f32,
    pub view_proj: Matrix,
    pub viewport_size: (u32, u32),
    pub ortho_world_height: f32,
}

pub(super) struct PreviewEffects {
    files: HashMap<u32, Option<Arc<Effect3eFile>>>,
    sprites: HashMap<u32, Option<SprFile>>,
    frames: HashMap<(u32, usize), CachedSprFrame>,
    models: HashMap<(u32, u32), Option<Model3D>>,
    primitives: PrimitiveMeshes,
}

impl PreviewEffects {
    pub(super) fn new() -> Self {
        Self {
            files: HashMap::new(),
            sprites: HashMap::new(),
            frames: HashMap::new(),
            models: HashMap::new(),
            primitives: PrimitiveMeshes::new(),
        }
    }

    fn sprite(
        &mut self,
        frame: &mut PreviewFrame<'_>,
        emitter: &EffectEmitterDef,
        duration: u32,
    ) -> Option<CachedSprFrame> {
        let path = emitter.spr_path.as_deref()?.trim();
        if path.is_empty() {
            return None;
        }
        let hash = hash_gbk_path(path);
        let spr = self
            .sprites
            .entry(hash)
            .or_insert_with(|| {
                SprFile::parse(&read_vfs_gbk(frame.vfs, path).ok()?)
                    .ok()
                    .filter(|s| s.frame_count() > 0)
            })
            .as_ref()?;
        let index = spr_frame_index(
            spr,
            frame.elapsed_ms,
            Some(emitter.tex_fps),
            emitter.tex_loop,
            duration,
        );
        if let Some(cached) = self.frames.get(&(hash, index)) {
            return Some(*cached);
        }
        let image = spr
            .decode_frame_with_vfs(frame.vfs, index, Some(path))
            .ok()?;
        if image.width == 0 || image.height == 0 || image.rgba.is_empty() {
            return None;
        }
        let tex_key = spr_frame_tex_key(hash, index);
        frame.textures.upload_rgba8(
            frame.device,
            frame.queue,
            tex_key,
            image.width.into(),
            image.height.into(),
            &image.rgba,
        );
        let sprite = CachedSprFrame {
            tex_key,
            width: image.width.into(),
            height: image.height.into(),
        };
        self.frames.insert((hash, index), sprite);
        Some(sprite)
    }

    fn model(
        &mut self,
        vfs: &VirtualFileSystem,
        emitter: &EffectEmitterDef,
    ) -> Option<&mut Model3D> {
        let path = emitter.mesh_path.as_deref()?.trim();
        let ani = emitter
            .ani_path
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty());
        self.models
            .entry((hash_gbk_path(path), ani.map_or(0, hash_gbk_path)))
            .or_insert_with(|| {
                let mesh = MeshFile::parse(&read_vfs_gbk(vfs, path).ok()?).ok()?;
                let animation = ani
                    .and_then(|p| AnimationSetFile::parse(&read_vfs_gbk(vfs, p).ok()?).ok())
                    .map(Arc::new);
                let mut model = Model3D::new(Arc::new(mesh), None, animation);
                if let Some(clip) = model.anim_set.as_ref().and_then(|a| a.clips.first()) {
                    model.set_clip(&clip.name.clone());
                }
                Some(model)
            })
            .as_mut()
    }

    pub(super) fn append(
        &mut self,
        frame: &mut PreviewFrame<'_>,
        scene: &mut SceneQueue,
        id: u64,
        descriptor: &PreviewEffectDescriptor,
        socket: Option<Matrix>,
        root: Matrix,
    ) {
        let Some(resolved) = crate::world_renderer::resolve_sfx_virtual_path(
            descriptor.effect_path.trim().as_bytes(),
            false,
        ) else {
            return;
        };
        let Ok(path) = std::str::from_utf8(&resolved) else {
            return;
        };
        let Some(effect) = self
            .files
            .entry(hash_gbk_path(path))
            .or_insert_with(|| {
                Effect3eFile::parse(&read_vfs_gbk(frame.vfs, path).ok()?)
                    .ok()
                    .map(Arc::new)
            })
            .clone()
        else {
            return;
        };
        let parent = mat4_mul(&descriptor.local_transform, &socket.unwrap_or(root));
        let time = evaluate_track_time_ms(frame.elapsed_ms, effect.duration_ms, true);
        for emitter in &effect.emitters {
            let Some(sample) = sample_emitter(emitter, time) else {
                continue;
            };
            let sprite = self.sprite(frame, emitter, effect.duration_ms);
            if sprite.is_none() && emitter.emitter_type != 6 {
                continue;
            }
            let size = emitter_size(emitter, sprite);
            let transform = |pitch, scale, pivot| {
                if socket.is_some() {
                    build_3e_socket_world_transform_with_pivot(
                        parent,
                        sample.pos,
                        sample.rot_y,
                        pitch,
                        scale,
                        pivot,
                    )
                } else {
                    let local = build_3e_local_srt_with_pivot(
                        sample.pos,
                        sample.rot_y,
                        pitch,
                        scale,
                        pivot,
                    );
                    mat4_mul(&local, &parent)
                }
            };
            let [sx, sy, _] = sample.scale_xyz;
            let tex = sprite.map(|s| s.tex_key);
            let layer = SceneLayer::WorldEntity;
            let blend = emitter.blend_mode();
            let depth = emitter.depth_test_enabled();
            let sort = |world: &Matrix| -f64::from(mat4_mul(world, &frame.view_proj)[3][2]);
            match emitter.emitter_type {
                1..=4 => {
                    if let Some((mesh, world)) = self.primitives.primitive_mesh(
                        emitter,
                        sample.scale_xyz,
                        size,
                        time,
                        transform,
                    ) {
                        scene.push_vfx_mesh(
                            layer,
                            sort(&world),
                            id,
                            mesh,
                            empty_pose(),
                            tex,
                            world,
                            blend,
                            sample.color,
                            depth,
                        );
                    }
                }
                5 if sx.abs() > 1e-6 && sy.abs() > 1e-6 => {
                    let Some(sprite) = sprite else { continue };
                    let center = transform(0.0, [1.0; 3], [0.0; 3]);
                    let [x, y, z, _] = mat4_mul(&center, &frame.view_proj)[3];
                    if !(0.0..=1.0).contains(&z) {
                        continue;
                    }
                    let (w, h) = (frame.viewport_size.0 as f32, frame.viewport_size.1 as f32);
                    let pixels = |axis: usize| {
                        parent[axis][..3].iter().map(|v| v * v).sum::<f32>().sqrt() * h
                            / frame.ortho_world_height
                    };
                    push_centered_sprite_quad(
                        scene,
                        layer,
                        -f64::from(z),
                        id,
                        (x + 1.0) * w * 0.5,
                        (1.0 - y) * h * 0.5,
                        size.0 * sx * pixels(0),
                        size.1 * sy * pixels(1),
                        sample.color,
                        sprite.tex_key,
                        blend,
                        depth,
                        z,
                    );
                }
                6 if sx.abs() > 1e-6 && sy.abs() > 1e-6 => {
                    let Some(model) = self.model(frame.vfs, emitter) else {
                        continue;
                    };
                    let evaluated = evaluate_type6_mesh(model, time, effect.duration_ms, true);
                    let world = transform(0.0, [sx, sy, sx], [0.0; 3]);
                    scene.push_vfx_morphed_mesh(
                        layer,
                        sort(&world),
                        id,
                        evaluated.mesh,
                        evaluated.pose,
                        evaluated.morph_overrides,
                        tex,
                        world,
                        blend,
                        sample.color,
                        depth,
                    );
                }
                _ => {}
            }
        }
    }
}
