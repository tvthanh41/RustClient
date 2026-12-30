use super::*;

impl EntityRenderPipeline {
    /// Initializes all 2D sprite and 3D skinned mesh render pipelines on the given GPU device.
    pub fn new(
        device: &wgpu::Device,
        surface_format: wgpu::TextureFormat,
        depth_format: Option<wgpu::TextureFormat>,
    ) -> Self {
        let sprite_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("jx2_sprite_shader"),
            source: wgpu::ShaderSource::Wgsl(SPRITE_SHADER_WGSL.into()),
        });

        let skinned_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("jx2_skinned_mesh_shader"),
            source: wgpu::ShaderSource::Wgsl(SKINNED_MESH_SHADER_WGSL.into()),
        });

        let blade_trail_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("jx2_blade_trail_shader"),
            source: wgpu::ShaderSource::Wgsl(BLADE_TRAIL_SHADER_WGSL.into()),
        });

        let BindGroupLayouts {
            sprite_bind_group_layout,
            scene_bind_group_layout,
            model_bind_group_layout,
            trail_bind_group_layout,
        } = create_bind_group_layouts(device);
        let sprite_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("jx2_sprite_pipeline_layout"),
                bind_group_layouts: &[Some(&sprite_bind_group_layout)],
                immediate_size: 0,
            });

        let skinned_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("jx2_skinned_pipeline_layout"),
                bind_group_layouts: &[
                    Some(&scene_bind_group_layout),
                    Some(&model_bind_group_layout),
                ],
                immediate_size: 0,
            });

        let trail_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("jx2_trail_pipeline_layout"),
                bind_group_layouts: &[
                    Some(&scene_bind_group_layout),
                    Some(&trail_bind_group_layout),
                ],
                immediate_size: 0,
            });

        let SpritePipelines {
            sprite_opaque,
            sprite_alpha_test,
            sprite_alpha_blend,
            sprite_additive,
            sprite_no_depth,
        } = create_sprite_pipelines(
            device,
            surface_format,
            depth_format,
            sprite_pipeline_layout,
            sprite_shader,
        );
        let SkinnedPipelines {
            skinned_opaque,
            skinned_alpha_test,
            skinned_alpha_blend,
            skinned_additive,
            skinned_no_depth,
        } = create_skinned_pipelines(
            device,
            surface_format,
            depth_format,
            skinned_pipeline_layout,
            skinned_shader,
        );
        let TrailPipelines {
            trail_alpha_blend,
            trail_screen_blend,
        } = create_trail_pipelines(
            device,
            surface_format,
            depth_format,
            trail_pipeline_layout,
            blade_trail_shader,
        );
        let uniform_align = (device.limits().min_uniform_buffer_offset_alignment as usize).max(256);
        let model_slab =
            DynamicUniformSlab::new_model(device, uniform_align, INITIAL_MODEL_SLAB_SLOTS);
        let bone_storage = BoneStorageBuffer::new(device, INITIAL_BONE_STORAGE_MATRICES);
        let cached_slab_generations = (model_slab.generation, bone_storage.generation);

        let SceneBuffers {
            scene_buffer,
            point_lights_buffer,
            unlit_scene_buffer,
            scene_bind_group,
            unlit_scene_bind_group,
        } = create_scene_buffers(device, &scene_bind_group_layout);
        let GeometryBuffers {
            sprite_camera_buffer,
            sprite_index_buffer,
            sprite_vertex_buffer,
            morph_vertex_buffer,
            trail_vertex_buffer,
        } = create_geometry_buffers(device);
        Self {
            sprite_bind_group_layout,
            scene_bind_group_layout,
            model_bind_group_layout,
            trail_bind_group_layout,
            sprite_opaque,
            sprite_alpha_test,
            sprite_alpha_blend,
            sprite_additive,
            skinned_opaque,
            skinned_alpha_test,
            skinned_alpha_blend,
            skinned_additive,
            trail_alpha_blend,
            trail_screen_blend,
            sprite_no_depth,
            skinned_no_depth,
            mesh_cache: MeshGpuCache::new(DEFAULT_MESH_GPU_CACHE_CAPACITY),
            model_slab,
            bone_storage,
            model_bind_groups: HashMap::new(),
            cached_slab_generations,
            model_bind_group_creates: 0,
            scene_buffer,
            point_lights_buffer,
            scene_bind_group,
            unlit_scene_buffer,
            unlit_scene_bind_group,
            sprite_camera_buffer,
            sprite_index_buffer,
            sprite_index_quad_capacity: INITIAL_SPRITE_INDEX_QUADS,
            sprite_vertex_buffer,
            sprite_vertex_quad_capacity: INITIAL_SPRITE_VERTEX_QUADS,
            sprite_vertices_staging: Vec::with_capacity(INITIAL_SPRITE_VERTEX_QUADS * 4),
            sprite_bind_groups: HashMap::new(),
            last_sprite_batch_count: 0,
            last_sprite_quad_count: 0,
            morph_vertex_buffer,
            morph_vertex_capacity: INITIAL_MORPH_VERTICES,
            morph_slab_generation: 1,
            morph_vertices_staging: Vec::with_capacity(INITIAL_MORPH_VERTICES),
            last_morph_vertices_uploaded: 0,
            trail_vertex_buffer,
            trail_vertex_capacity: 0,
            trail_vertex_allocs: 0,
            trail_vertices_staging: Vec::new(),
            trail_bind_groups: HashMap::new(),
            sorted_indices_scratch: Vec::new(),
            prepared_draws_scratch: Vec::new(),
            prepared_subsets_scratch: Vec::new(),
            phase_draws_scratch: std::array::from_fn(|_| Vec::new()),
            resolved_subset_bind_groups_scratch: Vec::new(),
            last_frame_phase_classifications: 0,
            last_frame_pipeline_binds: 0,
            last_frame_group0_binds: 0,
            last_frame_group1_binds: 0,
            last_frame_vb_binds: 0,
            last_frame_ib_binds: 0,
        }
    }
}
const ADDITIVE_BLEND: wgpu::BlendState = wgpu::BlendState {
    color: wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::SrcAlpha,
        dst_factor: wgpu::BlendFactor::One,
        operation: wgpu::BlendOperation::Add,
    },
    alpha: wgpu::BlendComponent::OVER,
};

struct BindGroupLayouts {
    sprite_bind_group_layout: wgpu::BindGroupLayout,
    scene_bind_group_layout: wgpu::BindGroupLayout,
    model_bind_group_layout: wgpu::BindGroupLayout,
    trail_bind_group_layout: wgpu::BindGroupLayout,
}

fn create_bind_group_layouts(device: &wgpu::Device) -> BindGroupLayouts {
    let sprite_bind_group_layout =
        device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("jx2_sprite_bind_group_layout"),
            entries: &[
                // binding 0: CameraUniform
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                // binding 1: Texture
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                // binding 2: Sampler
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });

    let scene_bind_group_layout =
        device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("jx2_skinned_scene_bind_group_layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });

    let model_bind_group_layout =
        device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("jx2_skinned_model_bind_group_layout"),
            entries: &[
                // binding 0: ModelUniforms (dynamic offset)
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: true,
                        min_binding_size: NonZeroU64::new(
                            std::mem::size_of::<ModelUniforms>() as u64
                        ),
                    },
                    count: None,
                },
                // binding 1: Bone matrices storage buffer
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: NonZeroU64::new(
                            std::mem::size_of::<[[f32; 4]; 4]>() as u64
                        ),
                    },
                    count: None,
                },
                // binding 2: Texture
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                // binding 3: Sampler
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });

    let trail_bind_group_layout =
        device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("jx2_trail_bind_group_layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });

    BindGroupLayouts {
        sprite_bind_group_layout,
        scene_bind_group_layout,
        model_bind_group_layout,
        trail_bind_group_layout,
    }
}

struct SpritePipelines {
    sprite_opaque: wgpu::RenderPipeline,
    sprite_alpha_test: wgpu::RenderPipeline,
    sprite_alpha_blend: wgpu::RenderPipeline,
    sprite_additive: wgpu::RenderPipeline,
    sprite_no_depth: [wgpu::RenderPipeline; 4],
}

fn create_sprite_pipelines(
    device: &wgpu::Device,
    surface_format: wgpu::TextureFormat,
    depth_format: Option<wgpu::TextureFormat>,
    sprite_pipeline_layout: wgpu::PipelineLayout,
    sprite_shader: wgpu::ShaderModule,
) -> SpritePipelines {
    let build_sprite_pipeline = |label: &'static str,
                                 entry_point: &'static str,
                                 blend: Option<wgpu::BlendState>,
                                 depth_write: bool,
                                 depth_compare: wgpu::CompareFunction|
     -> wgpu::RenderPipeline {
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(label),
            layout: Some(&sprite_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &sprite_shader,
                entry_point: Some("vs_main"),
                buffers: &[Some(GpuSpriteVertex::desc())],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &sprite_shader,
                entry_point: Some(entry_point),
                targets: &[Some(wgpu::ColorTargetState {
                    format: surface_format,
                    blend,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: None,
                unclipped_depth: false,
                polygon_mode: wgpu::PolygonMode::Fill,
                conservative: false,
            },
            depth_stencil: depth_format.map(|fmt| wgpu::DepthStencilState {
                format: fmt,
                depth_write_enabled: Some(depth_write),
                depth_compare: Some(depth_compare),
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        })
    };

    let le = wgpu::CompareFunction::LessEqual;
    let always = wgpu::CompareFunction::Always;

    // 2D billboard sprites never write depth so closer 3D meshes occlude behind-entity sprites.
    let sprite_opaque = build_sprite_pipeline("jx2_sprite_opaque", "fs_main", None, false, le);
    let sprite_alpha_test =
        build_sprite_pipeline("jx2_sprite_alpha_test", "fs_alpha_test", None, false, le);
    let sprite_alpha_blend = build_sprite_pipeline(
        "jx2_sprite_alpha_blend",
        "fs_main",
        Some(wgpu::BlendState::ALPHA_BLENDING),
        false,
        le,
    );
    let sprite_additive = build_sprite_pipeline(
        "jx2_sprite_additive",
        "fs_main",
        Some(ADDITIVE_BLEND),
        false,
        le,
    );

    let sprite_no_depth = [
        build_sprite_pipeline("jx2_sprite_no_depth_opaque", "fs_main", None, false, always),
        build_sprite_pipeline(
            "jx2_sprite_no_depth_alpha_test",
            "fs_alpha_test",
            None,
            false,
            always,
        ),
        build_sprite_pipeline(
            "jx2_sprite_no_depth_alpha_blend",
            "fs_main",
            Some(wgpu::BlendState::ALPHA_BLENDING),
            false,
            always,
        ),
        build_sprite_pipeline(
            "jx2_sprite_no_depth_additive",
            "fs_main",
            Some(ADDITIVE_BLEND),
            false,
            always,
        ),
    ];

    SpritePipelines {
        sprite_opaque,
        sprite_alpha_test,
        sprite_alpha_blend,
        sprite_additive,
        sprite_no_depth,
    }
}

struct SkinnedPipelines {
    skinned_opaque: wgpu::RenderPipeline,
    skinned_alpha_test: wgpu::RenderPipeline,
    skinned_alpha_blend: wgpu::RenderPipeline,
    skinned_additive: wgpu::RenderPipeline,
    skinned_no_depth: [wgpu::RenderPipeline; 4],
}

fn create_skinned_pipelines(
    device: &wgpu::Device,
    surface_format: wgpu::TextureFormat,
    depth_format: Option<wgpu::TextureFormat>,
    skinned_pipeline_layout: wgpu::PipelineLayout,
    skinned_shader: wgpu::ShaderModule,
) -> SkinnedPipelines {
    let build_skinned_pipeline = |label: &'static str,
                                  entry_point: &'static str,
                                  blend: Option<wgpu::BlendState>,
                                  depth_write: bool,
                                  depth_compare: wgpu::CompareFunction|
     -> wgpu::RenderPipeline {
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(label),
            layout: Some(&skinned_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &skinned_shader,
                entry_point: Some("vs_main"),
                buffers: &[Some(GpuSkinnedVertex::desc())],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &skinned_shader,
                entry_point: Some(entry_point),
                targets: &[Some(wgpu::ColorTargetState {
                    format: surface_format,
                    blend,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: None,
                unclipped_depth: false,
                polygon_mode: wgpu::PolygonMode::Fill,
                conservative: false,
            },
            depth_stencil: depth_format.map(|fmt| wgpu::DepthStencilState {
                format: fmt,
                depth_write_enabled: Some(depth_write),
                depth_compare: Some(depth_compare),
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        })
    };

    let le = wgpu::CompareFunction::LessEqual;
    let always = wgpu::CompareFunction::Always;

    let skinned_opaque = build_skinned_pipeline("jx2_skinned_opaque", "fs_main", None, true, le);
    let skinned_alpha_test =
        build_skinned_pipeline("jx2_skinned_alpha_test", "fs_alpha_test", None, true, le);
    let skinned_alpha_blend = build_skinned_pipeline(
        "jx2_skinned_alpha_blend",
        "fs_main",
        Some(wgpu::BlendState::ALPHA_BLENDING),
        false,
        le,
    );
    let skinned_additive = build_skinned_pipeline(
        "jx2_skinned_additive",
        "fs_main",
        Some(ADDITIVE_BLEND),
        false,
        le,
    );

    let skinned_no_depth = [
        build_skinned_pipeline(
            "jx2_skinned_no_depth_opaque",
            "fs_main",
            None,
            false,
            always,
        ),
        build_skinned_pipeline(
            "jx2_skinned_no_depth_alpha_test",
            "fs_alpha_test",
            None,
            false,
            always,
        ),
        build_skinned_pipeline(
            "jx2_skinned_no_depth_alpha_blend",
            "fs_main",
            Some(wgpu::BlendState::ALPHA_BLENDING),
            false,
            always,
        ),
        build_skinned_pipeline(
            "jx2_skinned_no_depth_additive",
            "fs_main",
            Some(ADDITIVE_BLEND),
            false,
            always,
        ),
    ];
    SkinnedPipelines {
        skinned_opaque,
        skinned_alpha_test,
        skinned_alpha_blend,
        skinned_additive,
        skinned_no_depth,
    }
}

struct TrailPipelines {
    trail_alpha_blend: wgpu::RenderPipeline,
    trail_screen_blend: wgpu::RenderPipeline,
}

fn create_trail_pipelines(
    device: &wgpu::Device,
    surface_format: wgpu::TextureFormat,
    depth_format: Option<wgpu::TextureFormat>,
    trail_pipeline_layout: wgpu::PipelineLayout,
    blade_trail_shader: wgpu::ShaderModule,
) -> TrailPipelines {
    let build_trail_pipeline =
        |label: &'static str, blend: wgpu::BlendState| -> wgpu::RenderPipeline {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&trail_pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &blade_trail_shader,
                    entry_point: Some("vs_main"),
                    buffers: &[Some(BladeRibbonVertex::desc())],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &blade_trail_shader,
                    entry_point: Some("fs_main"),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: surface_format,
                        blend: Some(blend),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                }),
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    strip_index_format: None,
                    front_face: wgpu::FrontFace::Ccw,
                    cull_mode: None,
                    unclipped_depth: false,
                    polygon_mode: wgpu::PolygonMode::Fill,
                    conservative: false,
                },
                depth_stencil: depth_format.map(|fmt| wgpu::DepthStencilState {
                    format: fmt,
                    depth_write_enabled: Some(false),
                    depth_compare: Some(wgpu::CompareFunction::LessEqual),
                    stencil: wgpu::StencilState::default(),
                    bias: wgpu::DepthBiasState::default(),
                }),
                multisample: wgpu::MultisampleState::default(),
                multiview_mask: None,
                cache: None,
            })
        };

    let screen_blend = wgpu::BlendState {
        color: wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::OneMinusSrc,
            operation: wgpu::BlendOperation::Add,
        },
        alpha: wgpu::BlendComponent::OVER,
    };
    let trail_alpha_blend =
        build_trail_pipeline("jx2_trail_alpha_blend", wgpu::BlendState::ALPHA_BLENDING);
    let trail_screen_blend = build_trail_pipeline("jx2_trail_screen_blend", screen_blend);

    TrailPipelines {
        trail_alpha_blend,
        trail_screen_blend,
    }
}

struct SceneBuffers {
    scene_buffer: wgpu::Buffer,
    point_lights_buffer: wgpu::Buffer,
    unlit_scene_buffer: wgpu::Buffer,
    scene_bind_group: wgpu::BindGroup,
    unlit_scene_bind_group: wgpu::BindGroup,
}

fn create_scene_buffers(
    device: &wgpu::Device,
    scene_bind_group_layout: &wgpu::BindGroupLayout,
) -> SceneBuffers {
    let default_scene = SkinnedSceneUniforms::default();
    let default_lights = PointLightsUniform::default();
    let scene_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("jx2_skinned_scene_uniform_buf"),
        contents: bytemuck::bytes_of(&default_scene),
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
    });
    let point_lights_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("jx2_skinned_point_lights_uniform_buf"),
        contents: bytemuck::bytes_of(&default_lights),
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
    });
    let scene_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("jx2_skinned_scene_bg"),
        layout: scene_bind_group_layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: scene_buffer.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: point_lights_buffer.as_entire_binding(),
            },
        ],
    });

    let unlit_scene_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("jx2_skinned_unlit_scene_uniform_buf"),
        contents: bytemuck::bytes_of(&default_scene),
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
    });
    let unlit_point_lights_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("jx2_skinned_unlit_point_lights_uniform_buf"),
        contents: bytemuck::bytes_of(&default_lights),
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
    });
    let unlit_scene_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("jx2_skinned_unlit_scene_bg"),
        layout: scene_bind_group_layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: unlit_scene_buffer.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: unlit_point_lights_buffer.as_entire_binding(),
            },
        ],
    });

    SceneBuffers {
        scene_buffer,
        point_lights_buffer,
        unlit_scene_buffer,
        scene_bind_group,
        unlit_scene_bind_group,
    }
}

struct GeometryBuffers {
    sprite_camera_buffer: wgpu::Buffer,
    sprite_index_buffer: wgpu::Buffer,
    sprite_vertex_buffer: wgpu::Buffer,
    morph_vertex_buffer: wgpu::Buffer,
    trail_vertex_buffer: wgpu::Buffer,
}

fn create_geometry_buffers(device: &wgpu::Device) -> GeometryBuffers {
    let default_camera = CameraUniform {
        viewport_size: [1.0, 1.0],
        _padding: [0.0, 0.0],
        ambient_rgba: [1.0, 1.0, 1.0, 1.0],
    };
    let sprite_camera_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("jx2_sprite_camera_uniform_buf"),
        contents: bytemuck::bytes_of(&default_camera),
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
    });

    let sprite_quad_indices = build_sprite_quad_indices(INITIAL_SPRITE_INDEX_QUADS);
    let sprite_index_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("jx2_sprite_quad_ib"),
        contents: bytemuck::cast_slice(&sprite_quad_indices),
        usage: wgpu::BufferUsages::INDEX,
    });
    let sprite_vertex_buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("jx2_sprite_quad_vb"),
        size: (INITIAL_SPRITE_VERTEX_QUADS * 4 * std::mem::size_of::<GpuSpriteVertex>()) as u64,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let morph_vertex_buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("jx2_morph_slab_vb"),
        size: (INITIAL_MORPH_VERTICES * std::mem::size_of::<GpuSkinnedVertex>()) as u64,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let trail_vertex_buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("jx2_trail_persistent_vb"),
        size: std::mem::size_of::<BladeRibbonVertex>() as u64,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });

    GeometryBuffers {
        sprite_camera_buffer,
        sprite_index_buffer,
        sprite_vertex_buffer,
        morph_vertex_buffer,
        trail_vertex_buffer,
    }
}
