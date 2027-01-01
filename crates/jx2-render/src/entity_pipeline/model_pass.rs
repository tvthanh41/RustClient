use super::*;

impl EntityRenderPipeline {
    /// Executes a GPU render pass drawing 3D hardware-skinned models (Paperdoll parts & NPCs)
    /// and an optional 3D weapon `BladeTrail` ribbon over an already-rendered terrain target view.
    #[allow(clippy::too_many_arguments)]
    pub fn render_models_and_trail(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        target_view: &wgpu::TextureView,
        depth_view: Option<&wgpu::TextureView>,
        scene_uniforms: &SkinnedSceneUniforms,
        tex_cache: &EntityTextureCache,
        models: &[(&Model3D, Option<u32>, [f32; 4])],
        trail_vertices: &[BladeRibbonVertex],
    ) {
        self.render_models_inner(
            device,
            queue,
            target_view,
            depth_view,
            scene_uniforms,
            tex_cache,
            models,
            trail_vertices,
            None,
            None,
            None,
        );
    }

    /// Executes a GPU render pass drawing 3D hardware-skinned models scoped to an optional
    /// viewport (`[x, y, w, h]`), scissor rect (`[x, y, w, h]`), and color clear value.
    #[allow(clippy::too_many_arguments)]
    pub fn render_models_in_viewport(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        target_view: &wgpu::TextureView,
        depth_view: Option<&wgpu::TextureView>,
        scene_uniforms: &SkinnedSceneUniforms,
        tex_cache: &EntityTextureCache,
        models: &[(&Model3D, Option<u32>, [f32; 4])],
        viewport: Option<[f32; 4]>,
        scissor: Option<[u32; 4]>,
        clear_color: Option<wgpu::Color>,
    ) {
        self.render_models_inner(
            device,
            queue,
            target_view,
            depth_view,
            scene_uniforms,
            tex_cache,
            models,
            &[],
            viewport,
            scissor,
            clear_color,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn render_models_inner(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        target_view: &wgpu::TextureView,
        depth_view: Option<&wgpu::TextureView>,
        scene_uniforms: &SkinnedSceneUniforms,
        tex_cache: &EntityTextureCache,
        models: &[(&Model3D, Option<u32>, [f32; 4])],
        trail_vertices: &[BladeRibbonVertex],
        viewport: Option<[f32; 4]>,
        scissor: Option<[u32; 4]>,
        clear_color: Option<wgpu::Color>,
    ) {
        // A following viewport effect pass loads this depth attachment even without models.
        let can_skip_empty = clear_color.is_none() && (viewport.is_none() || depth_view.is_none());
        if models.is_empty() && trail_vertices.is_empty() && can_skip_empty {
            self.bone_storage.last_uploaded_matrices = 0;
            self.last_morph_vertices_uploaded = 0;
            self.prepared_draws_scratch.clear();
            self.prepared_subsets_scratch.clear();
            return;
        }

        self.mesh_cache.begin_frame();
        self.model_slab.begin_frame();
        self.bone_storage.begin_frame();
        self.morph_vertices_staging.clear();
        self.trail_vertices_staging.clear();
        self.prepared_draws_scratch.clear();
        self.prepared_subsets_scratch.clear();

        for &(model, tex_hash, tint_color) in models {
            if model.mesh.vertices.is_empty() || model.mesh.indices.is_empty() {
                continue;
            }

            let pose = model.evaluate_pose();
            let (bone_offset, bone_count) = self.bone_storage.push_pose(&pose);
            let model_uniform = ModelUniforms {
                world_transform: model.world_transform,
                tint_color,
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
                    mesh: &model.mesh,
                    material: model.material.as_deref(),
                    subset_texture_hashes: &model.subset_texture_hashes,
                    fallback_hash: tex_hash.or(model.texture_hash),
                    fallback_blend: BlendMode::Opaque,
                    model_offset,
                    wrap_mode: TextureWrapMode::Repeat,
                },
            );
            if subset_start == subset_end {
                continue;
            }

            let (static_vb, index_buffer) = self.mesh_cache.get_or_upload(device, &model.mesh);
            let (vertex_buffer, base_vertex) =
                if let Some(morph_overrides) = model.evaluate_morph_overrides() {
                    let base = self.append_morph_vertices(&model.mesh, &morph_overrides);
                    (None, base)
                } else {
                    (Some(static_vb), 0)
                };

            self.prepared_draws_scratch
                .push(PreparedSceneDraw::Skinned {
                    vertex_buffer,
                    index_buffer,
                    base_vertex,
                    subset_start,
                    subset_end,
                    depth_test: true,
                    unlit: false,
                    layer: SceneLayer::WorldEntity,
                    is_transparent: false,
                });
        }

        // Optional 3D BladeTrail ribbon draw
        let single_trail = (!trail_vertices.is_empty()).then_some(BladeTrailDraw {
            vertices: trail_vertices,
            texture_key: None,
            screen_blend: false,
        });
        let has_trail = self.stage_trail_draws(tex_cache, single_trail.as_slice()) > 0;

        if self.prepared_draws_scratch.is_empty() && can_skip_empty {
            self.last_morph_vertices_uploaded = 0;
            self.prepared_draws_scratch.clear();
            self.prepared_subsets_scratch.clear();
            return;
        }

        if !self.prepared_draws_scratch.is_empty() {
            queue.write_buffer(&self.scene_buffer, 0, bytemuck::bytes_of(scene_uniforms));
            self.model_slab.flush(device, queue);
            self.bone_storage.flush(device, queue);
            self.flush_morph_vertex_slab(device, queue);
            if has_trail {
                self.flush_trail_vertex_buffer(device, queue);
            }
            self.sync_model_bind_group_cache_generations();
            for i in 0..self.prepared_subsets_scratch.len() {
                let effective_tex_key = self.prepared_subsets_scratch[i].effective_tex_key;
                let wrap_mode = self.prepared_subsets_scratch[i].wrap_mode;
                self.ensure_model_bind_group(device, tex_cache, effective_tex_key, wrap_mode);
            }
            for i in 0..self.prepared_draws_scratch.len() {
                if let PreparedSceneDraw::Trail {
                    effective_tex_key, ..
                } = self.prepared_draws_scratch[i]
                {
                    self.ensure_trail_bind_group(device, tex_cache, effective_tex_key);
                }
            }
        } else {
            self.last_morph_vertices_uploaded = 0;
        }

        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("jx2_entity_render_encoder"),
        });

        {
            let depth_stencil_attachment =
                depth_view.map(|dv| wgpu::RenderPassDepthStencilAttachment {
                    view: dv,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                });

            let color_load = match clear_color {
                Some(color) => wgpu::LoadOp::Clear(color),
                None => wgpu::LoadOp::Load,
            };

            let mut rpass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("jx2_entity_render_pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: color_load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });

            let degenerate_rect = viewport.is_some_and(|[_, _, w, h]| w <= 0.0 || h <= 0.0)
                || scissor.is_some_and(|[_, _, w, h]| w == 0 || h == 0);
            if !degenerate_rect {
                if let Some([x, y, w, h]) = viewport {
                    rpass.set_viewport(x, y, w, h, 0.0, 1.0);
                }
                if let Some([x, y, w, h]) = scissor {
                    rpass.set_scissor_rect(x, y, w, h);
                }

                let mut last_pipeline: Option<BoundPipelineKey> = None;
                let mut scene_bg_bound = false;
                for draw in &self.prepared_draws_scratch {
                    match draw {
                        PreparedSceneDraw::Skinned {
                            vertex_buffer,
                            index_buffer,
                            base_vertex,
                            subset_start,
                            subset_end,
                            ..
                        } => {
                            let vb = vertex_buffer.as_ref().unwrap_or(&self.morph_vertex_buffer);
                            rpass.set_vertex_buffer(0, vb.slice(..));
                            rpass.set_index_buffer(
                                index_buffer.slice(..),
                                wgpu::IndexFormat::Uint32,
                            );
                            for subset in &self.prepared_subsets_scratch[*subset_start..*subset_end]
                            {
                                let pipe_key = BoundPipelineKey::Skinned {
                                    blend_mode: subset.blend_mode,
                                    depth_test: true,
                                };
                                if last_pipeline != Some(pipe_key) {
                                    rpass
                                        .set_pipeline(self.get_skinned_pipeline(subset.blend_mode));
                                    last_pipeline = Some(pipe_key);
                                }
                                if !scene_bg_bound {
                                    rpass.set_bind_group(0, &self.scene_bind_group, &[]);
                                    scene_bg_bound = true;
                                }
                                let bg = &self.model_bind_groups[&(
                                    tex_cache.cache_id,
                                    subset.effective_tex_key,
                                    subset.wrap_mode,
                                )];
                                rpass.set_bind_group(1, bg, &[subset.model_offset]);
                                rpass.draw_indexed(
                                    subset.index_start..subset.index_start + subset.index_count,
                                    *base_vertex,
                                    0..1,
                                );
                            }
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
                            }
                            if !scene_bg_bound {
                                rpass.set_bind_group(0, &self.scene_bind_group, &[]);
                                scene_bg_bound = true;
                            }
                            let bg =
                                &self.trail_bind_groups[&(tex_cache.cache_id, *effective_tex_key)];
                            rpass.set_bind_group(1, bg, &[]);
                            rpass.set_vertex_buffer(0, self.trail_vertex_buffer.slice(..));
                            rpass.draw(*vertex_start..*vertex_end, 0..1);
                        }
                        PreparedSceneDraw::SpriteBatch { .. } => {}
                    }
                }
            }
        }

        queue.submit(std::iter::once(encoder.finish()));
        self.prepared_draws_scratch.clear();
        self.prepared_subsets_scratch.clear();
    }
}
