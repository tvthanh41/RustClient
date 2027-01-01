use super::*;

struct SceneUploads {
    has_lit_mesh: bool,
    has_unlit_mesh: bool,
    has_trail: bool,
    max_sprite_batch_quads: usize,
    sprite_quad_count: usize,
}
impl EntityRenderPipeline {
    fn record_scene_clear_only_pass(
        encoder: &mut wgpu::CommandEncoder,
        target_view: &wgpu::TextureView,
        depth_view: Option<&wgpu::TextureView>,
        color_load_op: wgpu::LoadOp<wgpu::Color>,
        depth_load_op: wgpu::LoadOp<f32>,
    ) {
        if !matches!(color_load_op, wgpu::LoadOp::Clear(_)) {
            return;
        }
        let depth_stencil_attachment =
            depth_view.map(|dv| wgpu::RenderPassDepthStencilAttachment {
                view: dv,
                depth_ops: Some(wgpu::Operations {
                    load: depth_load_op,
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            });
        let _rpass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("jx2_scene_queue_clear_pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target_view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: color_load_op,
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
    }

    /// Stages per-frame GPU buffer writes and records the sorted `SceneQueue` + optional
    /// 3D weapon `BladeTrail` render pass onto a caller-supplied `CommandEncoder` without submitting.
    #[allow(clippy::too_many_arguments)]
    pub fn record_scene_queue(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        target_view: &wgpu::TextureView,
        depth_view: Option<&wgpu::TextureView>,
        color_load_op: wgpu::LoadOp<wgpu::Color>,
        viewport_size: (u32, u32),
        scene_uniforms: &SkinnedSceneUniforms,
        tex_cache: &EntityTextureCache,
        scene: &SceneQueue,
        trail_vertices: &[BladeRibbonVertex],
    ) {
        self.record_scene_queues(
            device,
            queue,
            encoder,
            target_view,
            depth_view,
            color_load_op,
            viewport_size,
            scene_uniforms,
            tex_cache,
            &[scene],
            trail_vertices,
        );
    }

    /// Stages per-frame GPU buffer writes and records one or more `SceneQueue`s merged in
    /// deterministic draw order (plus optional 3D weapon `BladeTrail`) onto `encoder` without
    /// cloning queue items or `SkeletalPose`s.
    #[allow(clippy::too_many_arguments)]
    pub fn record_scene_queues(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        target_view: &wgpu::TextureView,
        depth_view: Option<&wgpu::TextureView>,
        color_load_op: wgpu::LoadOp<wgpu::Color>,
        viewport_size: (u32, u32),
        scene_uniforms: &SkinnedSceneUniforms,
        tex_cache: &EntityTextureCache,
        scenes: &[&SceneQueue],
        trail_vertices: &[BladeRibbonVertex],
    ) {
        let single_trail = (!trail_vertices.is_empty()).then_some(BladeTrailDraw {
            vertices: trail_vertices,
            texture_key: None,
            screen_blend: false,
        });
        self.record_scene_queues_with_trails(
            device,
            queue,
            encoder,
            target_view,
            depth_view,
            color_load_op,
            viewport_size,
            scene_uniforms,
            tex_cache,
            scenes,
            single_trail.as_slice(),
        );
    }

    /// Stages per-frame GPU buffer writes and records one or more `SceneQueue`s together with
    /// textured, unlit double-sided `BladeTrailDraw` ribbons using persistent growable buffers.
    #[allow(clippy::too_many_arguments)]
    pub fn record_scene_queues_with_trails(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        target_view: &wgpu::TextureView,
        depth_view: Option<&wgpu::TextureView>,
        color_load_op: wgpu::LoadOp<wgpu::Color>,
        viewport_size: (u32, u32),
        scene_uniforms: &SkinnedSceneUniforms,
        tex_cache: &EntityTextureCache,
        scenes: &[&SceneQueue],
        trails: &[BladeTrailDraw<'_>],
    ) {
        self.record_scene_queues_in_viewport(
            device,
            queue,
            encoder,
            target_view,
            depth_view,
            color_load_op,
            viewport_size,
            scene_uniforms,
            tex_cache,
            scenes,
            trails,
            None,
            None,
            wgpu::LoadOp::Clear(1.0),
        );
    }

    #[allow(clippy::too_many_arguments)]
    pub fn record_scene_queues_in_viewport(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        target_view: &wgpu::TextureView,
        depth_view: Option<&wgpu::TextureView>,
        color_load_op: wgpu::LoadOp<wgpu::Color>,
        viewport_size: (u32, u32),
        scene_uniforms: &SkinnedSceneUniforms,
        tex_cache: &EntityTextureCache,
        scenes: &[&SceneQueue],
        trails: &[BladeTrailDraw<'_>],
        viewport: Option<[f32; 4]>,
        scissor: Option<[u32; 4]>,
        depth_load_op: wgpu::LoadOp<f32>,
    ) {
        let degenerate_rect = viewport.is_some_and(|[_, _, w, h]| w <= 0.0 || h <= 0.0)
            || scissor.is_some_and(|[_, _, w, h]| w == 0 || h == 0);
        if degenerate_rect
            || (scenes.iter().all(|s| s.is_empty()) && trails.iter().all(|t| t.vertices.is_empty()))
        {
            self.last_sprite_batch_count = 0;
            self.last_sprite_quad_count = 0;
            self.bone_storage.last_uploaded_matrices = 0;
            self.last_morph_vertices_uploaded = 0;
            self.reset_last_frame_dispatch_stats();
            self.prepared_draws_scratch.clear();
            self.prepared_subsets_scratch.clear();
            self.resolved_subset_bind_groups_scratch.clear();
            for bucket in &mut self.phase_draws_scratch {
                bucket.clear();
            }
            Self::record_scene_clear_only_pass(
                encoder,
                target_view,
                depth_view,
                color_load_op,
                depth_load_op,
            );
            return;
        }

        self.sort_scene_indices(scenes);
        let uploads = self.stage_scene_draws(device, tex_cache, scenes, trails);
        if self.prepared_draws_scratch.is_empty() && !uploads.has_trail {
            self.last_morph_vertices_uploaded = 0;
            self.reset_last_frame_dispatch_stats();
            self.prepared_draws_scratch.clear();
            self.prepared_subsets_scratch.clear();
            self.resolved_subset_bind_groups_scratch.clear();
            for bucket in &mut self.phase_draws_scratch {
                bucket.clear();
            }
            Self::record_scene_clear_only_pass(
                encoder,
                target_view,
                depth_view,
                color_load_op,
                depth_load_op,
            );
            return;
        }

        self.upload_scene_buffers(device, queue, viewport_size, scene_uniforms, uploads);
        let phase_classifications = self.prepare_scene_phases(device, tex_cache);
        let depth_stencil_attachment =
            depth_view.map(|dv| wgpu::RenderPassDepthStencilAttachment {
                view: dv,
                depth_ops: Some(wgpu::Operations {
                    load: depth_load_op,
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            });

        let mut rpass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("jx2_scene_queue_render_pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target_view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: color_load_op,
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });

        if let Some([x, y, w, h]) = viewport {
            rpass.set_viewport(x, y, w, h, 0.0, 1.0);
        }
        if let Some([x, y, w, h]) = scissor {
            rpass.set_scissor_rect(x, y, w, h);
        }
        self.record_scene_phases(rpass, tex_cache, phase_classifications);
    }
    fn sort_scene_indices(&mut self, scenes: &[&SceneQueue]) {
        let mut non_empty_count = 0usize;
        let mut single_non_empty_sorted = true;
        self.sorted_indices_scratch.clear();
        for (q_idx, scene) in scenes.iter().enumerate() {
            if !scene.is_empty() {
                non_empty_count += 1;
                if !scene.is_sorted() {
                    single_non_empty_sorted = false;
                }
                for item_idx in 0..scene.items().len() {
                    self.sorted_indices_scratch.push((q_idx, item_idx));
                }
            }
        }
        if !(non_empty_count <= 1 && single_non_empty_sorted) {
            // Break equal-entity ties by queue index before per-queue insert_order to match compose_scene_queue.
            self.sorted_indices_scratch.sort_by(|&(qa, ia), &(qb, ib)| {
                let a = &scenes[qa].items()[ia];
                let b = &scenes[qb].items()[ib];
                a.layer
                    .cmp(&b.layer)
                    .then_with(|| a.sort_key.total_cmp(&b.sort_key))
                    .then_with(|| a.entity_id.cmp(&b.entity_id))
                    .then_with(|| qa.cmp(&qb))
                    .then_with(|| a.insert_order.cmp(&b.insert_order))
            });
        }
    }
    fn stage_scene_draws(
        &mut self,
        device: &wgpu::Device,
        tex_cache: &EntityTextureCache,
        scenes: &[&SceneQueue],
        trails: &[BladeTrailDraw<'_>],
    ) -> SceneUploads {
        self.mesh_cache.begin_frame();
        self.model_slab.begin_frame();
        self.bone_storage.begin_frame();
        self.sprite_vertices_staging.clear();
        self.morph_vertices_staging.clear();
        self.trail_vertices_staging.clear();
        self.prepared_draws_scratch.clear();
        self.prepared_subsets_scratch.clear();

        let mut has_lit_mesh = false;
        let mut has_unlit_mesh = false;
        let mut max_sprite_batch_quads: usize = 0;
        let mut sprite_batch_count: usize = 0;
        let mut sprite_quad_count: usize = 0;

        for idx in 0..self.sorted_indices_scratch.len() {
            let (q_idx, item_idx) = self.sorted_indices_scratch[idx];
            let sort_item = &scenes[q_idx].items()[item_idx];
            match &sort_item.item {
                SceneItem::Mesh(m) => {
                    if m.mesh.vertices.is_empty() || m.mesh.indices.is_empty() {
                        continue;
                    }

                    let (bone_offset, bone_count) = self.bone_storage.push_pose(&m.pose);
                    let model_uniform = ModelUniforms {
                        world_transform: m.world_transform,
                        tint_color: m.tint,
                        bone_offset,
                        bone_count,
                        _pad: [0; 2],
                    };
                    let model_offset = self
                        .model_slab
                        .push_bytes(bytemuck::bytes_of(&model_uniform));

                    let (subset_start, subset_end) = Self::push_subset_draws(
                        &mut self.prepared_subsets_scratch,
                        tex_cache,
                        SubsetDrawInputs {
                            mesh: &m.mesh,
                            material: m.material.as_deref(),
                            subset_texture_hashes: &m.subset_texture_hashes,
                            fallback_hash: m.texture_hash,
                            fallback_blend: m.blend_mode,
                            model_offset,
                            wrap_mode: m.wrap_mode,
                        },
                    );
                    if subset_start == subset_end {
                        continue;
                    }

                    let (static_vb, index_buffer) = self.mesh_cache.get_or_upload(device, &m.mesh);
                    let (vertex_buffer, base_vertex) = if m.morph_overrides.is_empty() {
                        (Some(static_vb), 0)
                    } else {
                        let base = self.append_morph_vertices(&m.mesh, &m.morph_overrides);
                        (None, base)
                    };

                    if m.unlit {
                        has_unlit_mesh = true;
                    } else {
                        has_lit_mesh = true;
                    }

                    let split = subset_start
                        + self.prepared_subsets_scratch[subset_start..subset_end]
                            .partition_point(|s| !is_transparent_blend(s.blend_mode));
                    if subset_start < split {
                        self.prepared_draws_scratch
                            .push(PreparedSceneDraw::Skinned {
                                vertex_buffer: vertex_buffer.clone(),
                                index_buffer: index_buffer.clone(),
                                base_vertex,
                                subset_start,
                                subset_end: split,
                                depth_test: m.depth_test,
                                unlit: m.unlit,
                                layer: sort_item.layer,
                                is_transparent: false,
                            });
                    }
                    if split < subset_end {
                        self.prepared_draws_scratch
                            .push(PreparedSceneDraw::Skinned {
                                vertex_buffer,
                                index_buffer,
                                base_vertex,
                                subset_start: split,
                                subset_end,
                                depth_test: m.depth_test,
                                unlit: m.unlit,
                                layer: sort_item.layer,
                                is_transparent: true,
                            });
                    }
                }
                SceneItem::Sprite(s) => {
                    let quad_verts =
                        GpuSpriteVertex::from_sprite_quad_with_depth(&s.quad, s.depth_z);
                    let first_quad = (self.sprite_vertices_staging.len() / 4) as u32;
                    self.sprite_vertices_staging.extend_from_slice(&quad_verts);
                    sprite_quad_count += 1;

                    let effective_tex_key = u32::try_from(s.texture_id)
                        .ok()
                        .filter(|&h| h != 0 && tex_cache.get_view(h).is_some());

                    let blend_mode = s.blend_mode;

                    if let Some(PreparedSceneDraw::SpriteBatch {
                        quad_count,
                        effective_tex_key: prev_tex,
                        blend_mode: prev_blend,
                        depth_test: prev_depth,
                        layer: prev_layer,
                        ..
                    }) = self.prepared_draws_scratch.last_mut()
                    {
                        if *prev_tex == effective_tex_key
                            && *prev_blend == blend_mode
                            && *prev_depth == s.depth_test
                            && *prev_layer == sort_item.layer
                        {
                            *quad_count += 1;
                            max_sprite_batch_quads =
                                max_sprite_batch_quads.max(*quad_count as usize);
                            continue;
                        }
                    }

                    sprite_batch_count += 1;
                    max_sprite_batch_quads = max_sprite_batch_quads.max(1);
                    self.prepared_draws_scratch
                        .push(PreparedSceneDraw::SpriteBatch {
                            first_quad,
                            quad_count: 1,
                            effective_tex_key,
                            blend_mode,
                            depth_test: s.depth_test,
                            layer: sort_item.layer,
                        });
                }
            }
        }

        let staged_trail_count = self.stage_trail_draws(tex_cache, trails);
        let has_trail = staged_trail_count > 0;

        self.last_sprite_batch_count = sprite_batch_count;
        self.last_sprite_quad_count = sprite_quad_count;
        SceneUploads {
            has_lit_mesh,
            has_unlit_mesh,
            has_trail,
            max_sprite_batch_quads,
            sprite_quad_count,
        }
    }
    fn upload_scene_buffers(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        viewport_size: (u32, u32),
        scene_uniforms: &SkinnedSceneUniforms,
        uploads: SceneUploads,
    ) {
        let SceneUploads {
            has_lit_mesh,
            has_unlit_mesh,
            has_trail,
            max_sprite_batch_quads,
            sprite_quad_count,
        } = uploads;
        if has_lit_mesh || has_trail {
            queue.write_buffer(&self.scene_buffer, 0, bytemuck::bytes_of(scene_uniforms));
        }
        if has_trail {
            self.flush_trail_vertex_buffer(device, queue);
        }
        if has_unlit_mesh {
            let unlit_scene_uniforms = SkinnedSceneUniforms {
                view_proj: scene_uniforms.view_proj,
                light_dir: [0.0; 4],
                ambient_color: [1.0, 1.0, 1.0, 1.0],
                diffuse_color: [0.0, 0.0, 0.0, 1.0],
            };
            queue.write_buffer(
                &self.unlit_scene_buffer,
                0,
                bytemuck::bytes_of(&unlit_scene_uniforms),
            );
        }

        if has_lit_mesh || has_unlit_mesh {
            self.model_slab.flush(device, queue);
            self.bone_storage.flush(device, queue);
            self.flush_morph_vertex_slab(device, queue);
            self.sync_model_bind_group_cache_generations();
        } else {
            self.last_morph_vertices_uploaded = 0;
        }

        if sprite_quad_count > 0 {
            let sprite_camera = CameraUniform {
                viewport_size: [viewport_size.0.max(1) as f32, viewport_size.1.max(1) as f32],
                _padding: [0.0, 0.0],
                ambient_rgba: [1.0, 1.0, 1.0, 1.0],
            };
            queue.write_buffer(
                &self.sprite_camera_buffer,
                0,
                bytemuck::bytes_of(&sprite_camera),
            );

            if sprite_quad_count > self.sprite_vertex_quad_capacity {
                while self.sprite_vertex_quad_capacity < sprite_quad_count {
                    self.sprite_vertex_quad_capacity =
                        self.sprite_vertex_quad_capacity.saturating_mul(2).max(1);
                }
                self.sprite_vertex_buffer = device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("jx2_sprite_quad_vb"),
                    size: (self.sprite_vertex_quad_capacity
                        * 4
                        * std::mem::size_of::<GpuSpriteVertex>()) as u64,
                    usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
            }
            queue.write_buffer(
                &self.sprite_vertex_buffer,
                0,
                bytemuck::cast_slice(&self.sprite_vertices_staging),
            );

            if max_sprite_batch_quads > self.sprite_index_quad_capacity {
                while self.sprite_index_quad_capacity < max_sprite_batch_quads {
                    self.sprite_index_quad_capacity =
                        self.sprite_index_quad_capacity.saturating_mul(2).max(1);
                }
                let quad_indices = build_sprite_quad_indices(self.sprite_index_quad_capacity);
                self.sprite_index_buffer =
                    device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                        label: Some("jx2_sprite_quad_ib"),
                        contents: bytemuck::cast_slice(&quad_indices),
                        usage: wgpu::BufferUsages::INDEX,
                    });
            }
        }
    }
    fn prepare_scene_phases(
        &mut self,
        device: &wgpu::Device,
        tex_cache: &EntityTextureCache,
    ) -> usize {
        self.resolved_subset_bind_groups_scratch.clear();
        self.resolved_subset_bind_groups_scratch
            .reserve(self.prepared_subsets_scratch.len());
        for i in 0..self.prepared_subsets_scratch.len() {
            let effective_tex_key = self.prepared_subsets_scratch[i].effective_tex_key;
            let wrap_mode = self.prepared_subsets_scratch[i].wrap_mode;
            self.ensure_model_bind_group(device, tex_cache, effective_tex_key, wrap_mode);
            let bg = self
                .model_bind_groups
                .get(&(tex_cache.cache_id, effective_tex_key, wrap_mode))
                .expect("ensure_model_bind_group must populate key")
                .clone();
            self.resolved_subset_bind_groups_scratch.push(bg);
        }

        // Partition draws once into [Ground, WorldEntity(opaque), WorldEntity(transparent), SkyOverlay, NoDepth].
        for bucket in &mut self.phase_draws_scratch {
            bucket.clear();
        }
        let mut phase_classifications = 0usize;
        for (draw_idx, draw) in self.prepared_draws_scratch.iter().enumerate() {
            let phase_idx = if !draw.depth_test() {
                4
            } else {
                match draw.layer() {
                    SceneLayer::Ground => 0,
                    SceneLayer::WorldEntity => {
                        if draw.is_transparent() {
                            2
                        } else {
                            1
                        }
                    }
                    SceneLayer::SkyOverlay => 3,
                }
            };
            self.phase_draws_scratch[phase_idx].push(draw_idx);
            phase_classifications += 1;
        }

        for i in 0..self.prepared_draws_scratch.len() {
            match self.prepared_draws_scratch[i] {
                PreparedSceneDraw::SpriteBatch {
                    effective_tex_key, ..
                } => {
                    self.ensure_sprite_bind_group(device, tex_cache, effective_tex_key);
                }
                PreparedSceneDraw::Trail {
                    effective_tex_key, ..
                } => {
                    self.ensure_trail_bind_group(device, tex_cache, effective_tex_key);
                }
                PreparedSceneDraw::Skinned { .. } => {}
            }
        }

        phase_classifications
    }
    fn record_scene_phases(
        &mut self,
        mut rpass: wgpu::RenderPass<'_>,
        tex_cache: &EntityTextureCache,
        phase_classifications: usize,
    ) {
        let mut last_pipeline: Option<BoundPipelineKey> = None;
        let mut last_group0: Option<BoundGroup0Key> = None;
        let mut last_group1: Option<(u64, Option<u32>, TextureWrapMode, u32)> = None;
        let mut last_vb: Option<BoundVertexBuffer> = None;
        let mut last_ib: Option<BoundIndexBuffer> = None;
        let mut pipeline_binds = 0usize;
        let mut group0_binds = 0usize;
        let mut group1_binds = 0usize;
        let mut vb_binds = 0usize;
        let mut ib_binds = 0usize;

        for phase_bucket in &self.phase_draws_scratch {
            for &draw_idx in phase_bucket {
                match &self.prepared_draws_scratch[draw_idx] {
                    PreparedSceneDraw::Skinned {
                        vertex_buffer,
                        index_buffer,
                        base_vertex,
                        subset_start,
                        subset_end,
                        depth_test,
                        unlit,
                        ..
                    } => {
                        match vertex_buffer {
                            Some(static_vb) => {
                                if !matches!(
                                    &last_vb,
                                    Some(BoundVertexBuffer::Static(bound)) if bound == static_vb
                                ) {
                                    rpass.set_vertex_buffer(0, static_vb.slice(..));
                                    last_vb = Some(BoundVertexBuffer::Static(static_vb.clone()));
                                    vb_binds += 1;
                                }
                            }
                            None => {
                                if !matches!(&last_vb, Some(BoundVertexBuffer::Morph)) {
                                    rpass.set_vertex_buffer(0, self.morph_vertex_buffer.slice(..));
                                    last_vb = Some(BoundVertexBuffer::Morph);
                                    vb_binds += 1;
                                }
                            }
                        }
                        if !matches!(
                            &last_ib,
                            Some(BoundIndexBuffer::Static(bound)) if bound == index_buffer
                        ) {
                            rpass.set_index_buffer(
                                index_buffer.slice(..),
                                wgpu::IndexFormat::Uint32,
                            );
                            last_ib = Some(BoundIndexBuffer::Static(index_buffer.clone()));
                            ib_binds += 1;
                        }
                        let g0_key = if *unlit {
                            BoundGroup0Key::SceneUnlit
                        } else {
                            BoundGroup0Key::SceneLit
                        };
                        for subset_idx in *subset_start..*subset_end {
                            let subset = &self.prepared_subsets_scratch[subset_idx];
                            let pipe_key = BoundPipelineKey::Skinned {
                                blend_mode: subset.blend_mode,
                                depth_test: *depth_test,
                            };
                            if last_pipeline != Some(pipe_key) {
                                rpass.set_pipeline(self.get_skinned_pipeline_with_depth(
                                    subset.blend_mode,
                                    *depth_test,
                                ));
                                last_pipeline = Some(pipe_key);
                                pipeline_binds += 1;
                            }
                            if last_group0 != Some(g0_key) {
                                let bg = if *unlit {
                                    &self.unlit_scene_bind_group
                                } else {
                                    &self.scene_bind_group
                                };
                                rpass.set_bind_group(0, bg, &[]);
                                last_group0 = Some(g0_key);
                                group0_binds += 1;
                            }
                            let g1_key = (
                                tex_cache.cache_id,
                                subset.effective_tex_key,
                                subset.wrap_mode,
                                subset.model_offset,
                            );
                            if last_group1 != Some(g1_key) {
                                let bg = &self.resolved_subset_bind_groups_scratch[subset_idx];
                                rpass.set_bind_group(1, bg, &[subset.model_offset]);
                                last_group1 = Some(g1_key);
                                group1_binds += 1;
                            }
                            rpass.draw_indexed(
                                subset.index_start..subset.index_start + subset.index_count,
                                *base_vertex,
                                0..1,
                            );
                        }
                    }
                    PreparedSceneDraw::SpriteBatch {
                        first_quad,
                        quad_count,
                        effective_tex_key,
                        blend_mode,
                        depth_test,
                        ..
                    } => {
                        let pipe_key = BoundPipelineKey::Sprite {
                            blend_mode: *blend_mode,
                            depth_test: *depth_test,
                        };
                        if last_pipeline != Some(pipe_key) {
                            rpass.set_pipeline(
                                self.get_sprite_pipeline_with_depth(*blend_mode, *depth_test),
                            );
                            last_pipeline = Some(pipe_key);
                            pipeline_binds += 1;
                        }
                        // Sprite group 0 layout is incompatible with skinned group 0 and disturbs group 1.
                        last_group1 = None;
                        let g0_key = BoundGroup0Key::SpriteTex(*effective_tex_key);
                        if last_group0 != Some(g0_key) {
                            let bg =
                                &self.sprite_bind_groups[&(tex_cache.cache_id, *effective_tex_key)];
                            rpass.set_bind_group(0, bg, &[]);
                            last_group0 = Some(g0_key);
                            group0_binds += 1;
                        }
                        if !matches!(&last_vb, Some(BoundVertexBuffer::Sprite)) {
                            rpass.set_vertex_buffer(0, self.sprite_vertex_buffer.slice(..));
                            last_vb = Some(BoundVertexBuffer::Sprite);
                            vb_binds += 1;
                        }
                        if !matches!(&last_ib, Some(BoundIndexBuffer::Sprite)) {
                            rpass.set_index_buffer(
                                self.sprite_index_buffer.slice(..),
                                wgpu::IndexFormat::Uint32,
                            );
                            last_ib = Some(BoundIndexBuffer::Sprite);
                            ib_binds += 1;
                        }
                        rpass.draw_indexed(0..(*quad_count * 6), (*first_quad * 4) as i32, 0..1);
                    }
                    PreparedSceneDraw::Trail {
                        vertex_start,
                        vertex_end,
                        effective_tex_key,
                        screen_blend,
                    } => {
                        let pipe_key = BoundPipelineKey::Trail {
                            screen_blend: *screen_blend,
                        };
                        if last_pipeline != Some(pipe_key) {
                            let pipe = if *screen_blend {
                                &self.trail_screen_blend
                            } else {
                                &self.trail_alpha_blend
                            };
                            rpass.set_pipeline(pipe);
                            last_pipeline = Some(pipe_key);
                            pipeline_binds += 1;
                        }
                        if last_group0 != Some(BoundGroup0Key::SceneLit) {
                            rpass.set_bind_group(0, &self.scene_bind_group, &[]);
                            last_group0 = Some(BoundGroup0Key::SceneLit);
                            group0_binds += 1;
                        }
                        // Trail group 1 layout differs from skinned model group 1.
                        last_group1 = None;
                        let bg = &self.trail_bind_groups[&(tex_cache.cache_id, *effective_tex_key)];
                        rpass.set_bind_group(1, bg, &[]);
                        group1_binds += 1;
                        if !matches!(&last_vb, Some(BoundVertexBuffer::Trail)) {
                            rpass.set_vertex_buffer(0, self.trail_vertex_buffer.slice(..));
                            last_vb = Some(BoundVertexBuffer::Trail);
                            vb_binds += 1;
                        }
                        rpass.draw(*vertex_start..*vertex_end, 0..1);
                    }
                }
            }
        }
        drop(rpass);
        self.resolved_subset_bind_groups_scratch.clear();
        for bucket in &mut self.phase_draws_scratch {
            bucket.clear();
        }
        self.prepared_draws_scratch.clear();
        self.prepared_subsets_scratch.clear();
        self.last_frame_phase_classifications = phase_classifications;
        self.last_frame_pipeline_binds = pipeline_binds;
        self.last_frame_group0_binds = group0_binds;
        self.last_frame_group1_binds = group1_binds;
        self.last_frame_vb_binds = vb_binds;
        self.last_frame_ib_binds = ib_binds;
    }

    /// Executes a GPU render pass drawing all sorted `SceneQueue` meshes/sprites and an optional
    /// 3D weapon `BladeTrail` ribbon over an already-rendered color target (`LoadOp::Load`).
    #[allow(clippy::too_many_arguments)]
    pub fn render_scene_queue(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        target_view: &wgpu::TextureView,
        depth_view: Option<&wgpu::TextureView>,
        viewport_size: (u32, u32),
        scene_uniforms: &SkinnedSceneUniforms,
        tex_cache: &EntityTextureCache,
        scene: &SceneQueue,
        trail_vertices: &[BladeRibbonVertex],
    ) {
        if scene.is_empty() && trail_vertices.is_empty() {
            self.last_sprite_batch_count = 0;
            self.last_sprite_quad_count = 0;
            self.bone_storage.last_uploaded_matrices = 0;
            self.last_morph_vertices_uploaded = 0;
            self.reset_last_frame_dispatch_stats();
            return;
        }
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("jx2_scene_queue_render_encoder"),
        });
        self.record_scene_queue(
            device,
            queue,
            &mut encoder,
            target_view,
            depth_view,
            wgpu::LoadOp::Load,
            viewport_size,
            scene_uniforms,
            tex_cache,
            scene,
            trail_vertices,
        );
        queue.submit(std::iter::once(encoder.finish()));
        self.prepared_draws_scratch.clear();
        self.prepared_subsets_scratch.clear();
    }

    pub(super) fn append_morph_vertices(
        &mut self,
        mesh: &MeshFile,
        overrides: &[(u32, [f32; 3])],
    ) -> i32 {
        let base = self.morph_vertices_staging.len();
        self.morph_vertices_staging
            .extend(mesh.vertices.iter().map(GpuSkinnedVertex::from_mesh_vertex));
        for &(vert_idx, new_pos) in overrides {
            if let Some(gv) = self
                .morph_vertices_staging
                .get_mut(base + vert_idx as usize)
            {
                gv.pos = new_pos;
                gv.bone_weights = [0.0; 4];
            }
        }
        base as i32
    }

    pub(super) fn flush_morph_vertex_slab(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        let count = self.morph_vertices_staging.len();
        self.last_morph_vertices_uploaded = count;
        if count == 0 {
            return;
        }
        if count > self.morph_vertex_capacity {
            while self.morph_vertex_capacity < count {
                self.morph_vertex_capacity = self.morph_vertex_capacity.saturating_mul(2).max(1);
            }
            self.morph_vertex_buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("jx2_morph_slab_vb"),
                size: (self.morph_vertex_capacity * std::mem::size_of::<GpuSkinnedVertex>()) as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            self.morph_slab_generation = self.morph_slab_generation.wrapping_add(1);
        }
        queue.write_buffer(
            &self.morph_vertex_buffer,
            0,
            bytemuck::cast_slice(&self.morph_vertices_staging),
        );
    }

    pub(super) fn push_subset_draws(
        out: &mut Vec<SubsetDraw>,
        tex_cache: &EntityTextureCache,
        inputs: SubsetDrawInputs<'_>,
    ) -> (usize, usize) {
        let start = out.len();
        let total_indices = inputs.mesh.indices.len() as u32;
        let slot_count = inputs
            .subset_texture_hashes
            .len()
            .max(inputs.material.map_or(0, |m| m.subsets.len()));

        let push_entry =
            |out: &mut Vec<SubsetDraw>, index_start: u32, index_count: u32, mat_idx: usize| {
                let tex_hash = inputs
                    .subset_texture_hashes
                    .get(mat_idx)
                    .copied()
                    .flatten()
                    .or(inputs.fallback_hash);
                let effective_tex_key = tex_hash.filter(|&h| tex_cache.get_view(h).is_some());
                let blend_mode = if inputs.fallback_blend == BlendMode::AlphaBlend {
                    BlendMode::AlphaBlend
                } else {
                    inputs
                        .material
                        .and_then(|m| m.subsets.get(mat_idx))
                        .map(resolve_subset_blend_mode)
                        .unwrap_or(inputs.fallback_blend)
                };
                out.push(SubsetDraw {
                    index_start,
                    index_count,
                    effective_tex_key,
                    blend_mode,
                    model_offset: inputs.model_offset,
                    wrap_mode: inputs.wrap_mode,
                });
            };

        if inputs.mesh.subsets.is_empty() {
            if total_indices > 0 {
                push_entry(out, 0, total_indices, 0);
            }
        } else {
            for (mat_idx, subset) in inputs.mesh.subsets.iter().enumerate() {
                if subset.index_count == 0 || subset.index_start >= total_indices {
                    continue;
                }
                let end = subset
                    .index_start
                    .saturating_add(subset.index_count)
                    .min(total_indices);
                let count = end - subset.index_start;
                if count > 0 {
                    let slot = resolve_material_slot(subset.material_id, mat_idx, slot_count);
                    push_entry(out, subset.index_start, count, slot);
                }
            }
        }

        let end = out.len();
        // Draw opaque and alpha-tested subsets before transparent ones so depth writes settle first.
        out[start..end].sort_by_key(|s| match s.blend_mode {
            BlendMode::Opaque | BlendMode::AlphaTest => 0u8,
            BlendMode::AlphaBlend | BlendMode::Additive => 1u8,
        });
        (start, end)
    }

    pub(super) fn stage_trail_draws(
        &mut self,
        tex_cache: &EntityTextureCache,
        trails: &[BladeTrailDraw<'_>],
    ) -> usize {
        let mut count = 0usize;
        for trail in trails {
            if trail.vertices.is_empty() {
                continue;
            }
            let vertex_start = self.trail_vertices_staging.len() as u32;
            self.trail_vertices_staging
                .extend_from_slice(trail.vertices);
            let vertex_end = self.trail_vertices_staging.len() as u32;
            let effective_tex_key = trail
                .texture_key
                .filter(|&h| h != 0 && tex_cache.get_view(h).is_some());
            self.prepared_draws_scratch.push(PreparedSceneDraw::Trail {
                vertex_start,
                vertex_end,
                effective_tex_key,
                screen_blend: trail.screen_blend,
            });
            count += 1;
        }
        count
    }

    pub(super) fn flush_trail_vertex_buffer(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        let needed = self.trail_vertices_staging.len();
        if needed == 0 {
            return;
        }
        if needed > self.trail_vertex_capacity {
            let new_capacity = needed.max(INITIAL_TRAIL_VERTICES).next_power_of_two();
            self.trail_vertex_capacity = new_capacity;
            self.trail_vertex_buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("jx2_trail_persistent_vb"),
                size: (new_capacity * std::mem::size_of::<BladeRibbonVertex>()) as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            self.trail_vertex_allocs = self.trail_vertex_allocs.wrapping_add(1);
        }
        queue.write_buffer(
            &self.trail_vertex_buffer,
            0,
            bytemuck::cast_slice(&self.trail_vertices_staging),
        );
    }
}
