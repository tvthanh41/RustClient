//! `jx2-render`: 2.5D Isometric World Projection, Map Tile Streaming & WGPU Terrain Renderer.
//!
//! Rebuilt for modern cross-platform architectures (Vulkan / Metal / DirectX 12) via WebGPU (`wgpu`).

pub mod animation;
pub mod atlas;
pub mod camera_controller;
pub mod context;
pub mod coords;
pub mod entity_pipeline;
pub mod error;
pub mod fx;
pub mod map_data;
pub mod material;
pub mod mesh;
pub mod model;
pub mod npcres;
pub mod region_grid;
pub mod scene;
pub mod scene_queue;
pub mod spr;
pub mod spr_anim;
pub mod terrain;
pub mod text;
pub mod tga;

pub use animation::{
    AnimationClip, AnimationSetFile, AnimationTrackData, AuxiliaryTrack, SkeletalTrack,
    VertexMorphTrack, ANI_EOF_SENTINEL, ANI_MAGIC, MIN_ANI_HEADER_SIZE,
};
pub use atlas::{AtlasAllocation, ShelfAtlasPacker, TerrainTextureAtlas, TileAtlasKey, UvRect};
pub use camera_controller::{CameraController, CameraMode, MapPickResult, MAX_ZOOM, MIN_ZOOM};
pub use context::{GraphicsContext, RenderConfig};
pub use coords::{
    build_entity_world_transform, map_to_mps, mps_to_map, IsometricCamera, MapCellCoord,
    RegionCoord, ScreenCoord, WorldMpsCoord, BASE_ZOOM_DIVISOR, BASE_ZOOM_OFFSET, CELL_MPS_SIZE,
    DEFAULT_CAMERA_ZOOM, LOOKAT_Y_OFFSET, REGION_CELL_HEIGHT, REGION_CELL_WIDTH, REGION_MPS_HEIGHT,
    REGION_MPS_WIDTH, SUBCELL_FIXED_SCALE, SUBCELL_FIXED_SHIFT, Z_ELEVATION_FACTOR,
    Z_ELEVATION_SCREEN_FACTOR, Z_ELEVATION_SHIFT,
};
pub use entity_pipeline::{
    build_preview_ortho_view_proj, build_preview_view_proj, build_preview_world_transform,
    resolve_material_slot, resolve_subset_blend_mode, BladeTrailDraw, EntityPipelineCacheStats,
    EntityRenderPipeline, EntityTextureCache, GpuPointLight, GpuSkinnedVertex, GpuSpriteVertex,
    MeshGpuCache, ModelUniforms, PointLightsUniform, SkinnedSceneUniforms, BLADE_TRAIL_SHADER_WGSL,
    DEFAULT_MESH_GPU_CACHE_CAPACITY, MAX_BONES_PER_PALETTE, MAX_POINT_LIGHTS,
    SKINNED_MESH_SHADER_WGSL, SPRITE_SHADER_WGSL,
};
pub use error::RenderError;
pub use fx::{
    catmull_rom_midpoint, resolve_blade_ani_path, resolve_blade_mtl_path, resolve_blade_path,
    AfterimageSnapshot, AfterimageTrail, BladeBinaryFile, BladeBinaryFrame, BladeRibbonVertex,
    BladeSample, BladeTrail, BladeTrailConfig, Effect3eFile, EffectEmitterDef, EffectKeyTracks,
    WeatherConfig, WeatherKind, WeatherTable, BLADE_ANI_DIR_PREFIX, BLADE_BINARY_MAGIC,
    BLADE_DIR_PREFIX, BLADE_MTL_DIR_PREFIX, EFFECT_3E_MAGIC_3DE, EFFECT_3E_MAGIC_A3DE,
    EXTENDED_3E_HEADER_SIZE, MIN_3E_HEADER_SIZE, WEATHER_INI_PATH,
};
pub use map_data::{
    decode_raw_obstacle_at_subcell, BuildinObjectRef, GroundObjectRef, GroundTileRef, MapList,
    MapListEntry, ObstacleKind, ObstacleShape, RegionData, TrapCell, WorFile,
};
pub use material::{
    apply_opacity_mask_if_opaque, candidate_texture_virtual_paths, decode_subset_texture_rgba,
    extract_filename, resolve_subset_texture_paths, resolve_texture_virtual_path,
    subset_texture_cache_key, D3dMaterial, MaterialFile, MaterialSubset, MaterialSubsetFlags,
    MaterialTextureStage, MIN_MTL_HEADER_SIZE, MTL_MAGIC,
};
pub use mesh::{
    derive_local_bind_matrices, BoneKind, MeshBone, MeshFile, MeshId, MeshSocket, MeshSubset,
    MeshVertex, MESH_MAGIC, MIN_MESH_HEADER_SIZE,
};
pub use model::{
    mat4_invert, mat4_lerp, mat4_mul, Model3D, PaperdollCharacter, PoseEvalScratch, SkeletalPose,
    SocketAttachment, MAT4_IDENTITY,
};
pub use npcres::{
    decode_gbk_text, decorate_trans_matrix, encode_gbk_bytes, hash_gbk_path,
    parse_blood_pop_configs, parse_decorate_effect_info_ini, parse_decorate_model_info_ini,
    parse_portrait_ini, parse_weapon_effect_active_info, read_vfs_gbk, shadow_ini_path_for_size,
    BloodPopConfig, CharacterBodyType, CharacterTypeEntry, ColorAdjustmentTable,
    DecorateEffectEntry, DecorateModelEntry, LogicalAction, NormalNpcEntry, NormalNpcMountEntry,
    NormalNpcMountRef, NormalNpcResolvedRes, NormalNpcWeaponRef, NpcResRegistry, NpcWuxingEntry,
    PartMeshRef, PlayerActionResolvedRes, PlayerEquipmentIds, PlayerEquipmentQuery,
    PlayerPaperdollResolvedRes, PlayerPartKind, PlayerWeaponRes, PortraitConfig, ShadowConfig,
    StallModelEntry, StatusTintKind, WeaponEffectActiveEntry, WeaponEntry,
    COLOR_ADJUSTMENT_INI_PATH, DECORATE_EFFECT_INFO_INI_PATH, DECORATE_MODEL_INFO_INI_PATH,
    NPC_ACTION_ID_TABLE_PATH, NPC_BLOOD_TABLE_PATH, NPC_COMMON_ANIM_TABLE_PATH,
    NPC_STALL_MODEL_LEVEL_TABLE_PATH, NPC_TRANSFORM_ACTION_TABLE_PATH, NPC_WUXING_TABLE_PATH,
    PORTRAIT_INI_PATH, WEAPON_EFFECT_ACTIVE_INFO_PATH,
};
pub use region_grid::{ActiveRegionGrid, RegionUpdateDiff, DEFAULT_GRID_CACHE_CAPACITY};
pub use scene::{
    clear_color_target, sync_region_textures_to_atlas, TerrainDecodeWorker, TerrainDrainSummary,
    WorldMapScene,
};
pub use scene_queue::{
    calculate_isometric_sort_key, calculate_isometric_sort_key_mps, BlendMode, SceneItem,
    SceneLayer, SceneMeshItem, SceneQueue, SceneSortItem, SceneSpriteItem, TextureWrapMode,
};
pub use spr::{
    decode_dds, DecodedSprFrame, SprDdsFrameMeta, SprFile, SprFrameHeader, SprFrameOffset,
    SprHeader, SprPaletteColor, DDS_HEADER_SIZE, DDS_MAGIC, SPR_MAGIC,
};
pub use spr_anim::{
    ClipRect, PlaybackMode, SpriteAnchorMode, SpriteAnimator, SpriteQuad, SpriteQuadOptions,
    DEFAULT_TICK_MS,
};
pub use terrain::{
    CameraUniform, TerrainBatchBuilder, TerrainQuadVertex, TerrainRenderer, TimeAmbientTable,
    DEFAULT_MAX_BATCHED_QUAD_COUNT,
};
pub use text::{
    build_glyph_atlas, build_text_vertices, emit_text_vertices, GlyphAtlas, GlyphKey, GlyphSlot,
    GpuTextVertex, TextRenderer,
};
pub use tga::{decode_png, decode_tga, DecodedImage, TGA_HEADER_SIZE};
