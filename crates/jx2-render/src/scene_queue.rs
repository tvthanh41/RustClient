//! 3-Tier Isometric Scene Depth Queue (`SceneQueue`) & Depth Sorting.
//!
//! Reconstructs the scene rendering queue from Kingsoft's `represent3.dll`
//! (`scene_t` vtable `0x1011ef2c`, `VA 0x10025a00..0x10028200`).
//!
//! Architecture:
//! - **3-Tier Depth Layers:**
//!   1. `Ground`: shadows (`shadow_m.ini`), ground auras, blood/traps (rendered below entities).
//!   2. `WorldEntity`: Obstacles from `.wor` maps, 2D sprites, 3D NPC/monsters, player Paperdoll.
//!      Sorted ascending by isometric depth: `sort_key = Y_world + Z_alt * 0.5`.
//!   3. `SkyOverlay`: flying particles, combat text, nameplates and healthbars (rendered on top).
//! - **Deterministic Stable Sorting:**
//!   Secondary tie-breaking by `entity_id` and monotonic `insert_order` guarantees zero z-fighting flicker.

use std::sync::Arc;

use crate::coords::WorldMpsCoord;
use crate::material::MaterialFile;
use crate::mesh::MeshFile;
use crate::model::{
    empty_subset_texture_hashes, Model3D, PaperdollCharacter, PoseEvalScratch, SkeletalPose,
};
use crate::spr_anim::SpriteQuad;

/// Three-tier depth layer partitioning matching Kingsoft `scene_t`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum SceneLayer {
    /// 1. Ground Layer: shadows, ground auras, blood/traps (rendered first, below entities).
    #[default]
    Ground = 0,
    /// 2. World Entity Layer: obstacles, 2D sprites, 3D NPC/monsters, player Paperdoll
    ///    (sorted ascending by isometric depth key: `sort_key = Y_world + Z_alt * 0.5`).
    WorldEntity = 1,
    /// 3. Sky Overlay Layer: floating combat text, skill flying particles, nameplates/healthbars.
    SkyOverlay = 2,
}

/// Blending and alpha transparency mode for rendering a scene item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum BlendMode {
    /// Opaque geometry with full depth testing and writing.
    #[default]
    Opaque = 0,
    /// Alpha-tested geometry (fragments with alpha <= 5/255 are discarded).
    AlphaTest = 1,
    /// Standard alpha blending (`SrcAlpha, OneMinusSrcAlpha`) with depth write disabled.
    AlphaBlend = 2,
    /// Additive blending (`SrcAlpha, One`) for glowing magic effects and particles.
    Additive = 3,
}

/// Texture coordinate wrapping mode for sampled 2D textures.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum TextureWrapMode {
    /// Wrap UVs modulo 1.0 (default for 3D character/NPC/mesh `.tga` textures).
    #[default]
    Repeat,
    /// Clamp UVs to `[0.0, 1.0]` edges (for `.spr` and non-tiling `.3e` VFX quads).
    ClampToEdge,
}

/// 2D Sprite quad renderable item in the scene queue.
#[derive(Debug, Clone, PartialEq)]
pub struct SceneSpriteItem {
    /// Calculated 2D quad geometry and UV coordinates.
    pub quad: SpriteQuad,
    /// Alpha blending mode.
    pub blend_mode: BlendMode,
    /// Unique texture or atlas key identifier.
    pub texture_id: u64,
    /// Whether depth testing is enabled (default `true`).
    pub depth_test: bool,
    /// Projected NDC depth Z (`0.0` by default; world sprites pass `project_isometric_depth`).
    pub depth_z: f32,
}

/// 3D Hardware-Skinned or Static Mesh renderable item in the scene queue.
#[derive(Debug, Clone)]
pub struct SceneMeshItem {
    /// 3D Mesh asset.
    pub mesh: Arc<MeshFile>,
    /// Skeletal pose holding bone transformation matrices.
    pub pose: SkeletalPose,
    /// Material properties and texture stages.
    pub material: Option<Arc<MaterialFile>>,
    /// Resolved diffuse texture VFS path hash, if available.
    pub texture_hash: Option<u32>,
    /// Per-subset resolved diffuse texture VFS path hashes (indexed by material subset).
    pub subset_texture_hashes: Arc<[Option<u32>]>,
    /// Model-to-world transformation matrix.
    pub world_transform: [[f32; 4]; 4],
    /// Alpha blending mode.
    pub blend_mode: BlendMode,
    /// Vertex color tint multiplier `[R, G, B, A]`.
    pub tint: [f32; 4],
    /// Whether depth testing is enabled (default `true`).
    pub depth_test: bool,
    /// Disables directional lighting (`D3DRS_LIGHTING = FALSE` for `.3e` VFX emitters).
    pub unlit: bool,
    /// Optional `(mesh_vertex_index, position)` overrides for vertex-morph `.3e` VFX.
    pub morph_overrides: Vec<(u32, [f32; 3])>,
    /// Texture coordinate wrap mode for this mesh's bind groups.
    pub wrap_mode: TextureWrapMode,
}

/// Generic renderable scene item (either 2D sprite or 3D mesh).
#[derive(Debug, Clone)]
pub enum SceneItem {
    /// 2D Sprite item.
    Sprite(SceneSpriteItem),
    /// 3D Skinned/Static mesh item.
    Mesh(SceneMeshItem),
}

/// An entry in the depth-sorted scene queue.
#[derive(Debug, Clone)]
pub struct SceneSortItem {
    /// Depth layer (Ground, WorldEntity, SkyOverlay).
    pub layer: SceneLayer,
    /// Isometric depth sort key: `Y_world + Z_alt * 0.5`.
    pub sort_key: f64,
    /// Entity identifier for secondary stable tie-breaking.
    pub entity_id: u64,
    /// Monotonic insertion order for tertiary tie-breaking.
    pub insert_order: u64,
    /// Renderable item payload.
    pub item: SceneItem,
}

impl PartialEq for SceneSortItem {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.layer == other.layer
            && self.sort_key.total_cmp(&other.sort_key).is_eq()
            && self.entity_id == other.entity_id
            && self.insert_order == other.insert_order
    }
}

impl Eq for SceneSortItem {}

impl PartialOrd for SceneSortItem {
    #[inline]
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for SceneSortItem {
    #[inline]
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.layer
            .cmp(&other.layer)
            .then_with(|| self.sort_key.total_cmp(&other.sort_key))
            .then_with(|| self.entity_id.cmp(&other.entity_id))
            .then_with(|| self.insert_order.cmp(&other.insert_order))
    }
}

/// Computes the standard isometric depth sort key from continuous world coordinates:
/// `sort_key = Y_world + Z_alt * 0.5`.
#[inline]
pub fn calculate_isometric_sort_key(world_y: f64, world_z: f64) -> f64 {
    world_y + world_z * 0.5
}

/// Computes the standard isometric depth sort key from a `WorldMpsCoord`.
#[inline]
pub fn calculate_isometric_sort_key_mps(mps: WorldMpsCoord) -> f64 {
    mps.y as f64 + mps.z as f64 * 0.5
}

/// Central scene depth sorting queue (`scene_t`).
///
/// Collects all visual scene elements (2D sprites, 3D meshes, shadows, paperdoll parts),
/// sorts them according to layer and isometric depth, and provides ordered draw iterations.
#[derive(Debug, Clone, Default)]
pub struct SceneQueue {
    items: Vec<SceneSortItem>,
    next_insert_order: u64,
    is_sorted: bool,
}

impl SceneQueue {
    /// Creates a new empty `SceneQueue`.
    pub fn new() -> Self {
        Self {
            items: Vec::new(),
            next_insert_order: 0,
            is_sorted: true,
        }
    }

    /// Creates a `SceneQueue` with pre-allocated item capacity.
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            items: Vec::with_capacity(capacity),
            next_insert_order: 0,
            is_sorted: true,
        }
    }

    /// Clears all queued items and resets insertion tracking.
    pub fn clear(&mut self) {
        self.items.clear();
        self.next_insert_order = 0;
        self.is_sorted = true;
    }

    /// Drains queued mesh `SkeletalPose` buffers into `pool` in reverse item order
    /// (so subsequent `pool.pop()` calls match part capacities in FIFO order) and resets the queue.
    pub fn drain_poses_into(&mut self, pool: &mut Vec<SkeletalPose>) {
        for sort_item in self.items.drain(..).rev() {
            if let SceneItem::Mesh(mesh_item) = sort_item.item {
                pool.push(mesh_item.pose);
            }
        }
        self.next_insert_order = 0;
        self.is_sorted = true;
    }

    /// Returns the total number of queued items.
    #[inline]
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Returns true if the queue contains no items.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Returns true if the queued items are currently in sorted draw order.
    #[inline]
    pub fn is_sorted(&self) -> bool {
        self.is_sorted
    }

    /// Pushes a generic scene item into the queue.
    pub fn push(&mut self, layer: SceneLayer, sort_key: f64, entity_id: u64, item: SceneItem) {
        let insert_order = self.next_insert_order;
        self.next_insert_order += 1;
        self.items.push(SceneSortItem {
            layer,
            sort_key,
            entity_id,
            insert_order,
            item,
        });
        self.is_sorted = false;
    }

    /// Queues a 2D Sprite quad for rendering.
    pub fn push_sprite(
        &mut self,
        layer: SceneLayer,
        sort_key: f64,
        entity_id: u64,
        quad: SpriteQuad,
        blend_mode: BlendMode,
        texture_id: u64,
    ) {
        self.push_sprite_with_depth_z(
            layer, sort_key, entity_id, quad, blend_mode, texture_id, true, 0.0,
        );
    }

    /// Queues a 2D Sprite quad for rendering with explicit `depth_test`.
    #[allow(clippy::too_many_arguments)]
    pub fn push_sprite_with_depth(
        &mut self,
        layer: SceneLayer,
        sort_key: f64,
        entity_id: u64,
        quad: SpriteQuad,
        blend_mode: BlendMode,
        texture_id: u64,
        depth_test: bool,
    ) {
        self.push_sprite_with_depth_z(
            layer, sort_key, entity_id, quad, blend_mode, texture_id, depth_test, 0.0,
        );
    }

    /// Queues a 2D Sprite quad for rendering with explicit `depth_test` and NDC `depth_z`.
    #[allow(clippy::too_many_arguments)]
    pub fn push_sprite_with_depth_z(
        &mut self,
        layer: SceneLayer,
        sort_key: f64,
        entity_id: u64,
        quad: SpriteQuad,
        blend_mode: BlendMode,
        texture_id: u64,
        depth_test: bool,
        depth_z: f32,
    ) {
        self.push(
            layer,
            sort_key,
            entity_id,
            SceneItem::Sprite(SceneSpriteItem {
                quad,
                blend_mode,
                texture_id,
                depth_test,
                depth_z,
            }),
        );
    }

    /// Queues a 3D Mesh for rendering with explicit pose and transform.
    #[allow(clippy::too_many_arguments)]
    pub fn push_mesh(
        &mut self,
        layer: SceneLayer,
        sort_key: f64,
        entity_id: u64,
        mesh: Arc<MeshFile>,
        pose: SkeletalPose,
        material: Option<Arc<MaterialFile>>,
        world_transform: [[f32; 4]; 4],
        blend_mode: BlendMode,
        tint: [f32; 4],
    ) {
        self.push_mesh_textured(
            layer,
            sort_key,
            entity_id,
            mesh,
            pose,
            material,
            None,
            world_transform,
            blend_mode,
            tint,
        );
    }

    /// Queues a 3D Mesh for rendering with explicit pose, transform, and optional diffuse texture hash.
    #[allow(clippy::too_many_arguments)]
    pub fn push_mesh_textured(
        &mut self,
        layer: SceneLayer,
        sort_key: f64,
        entity_id: u64,
        mesh: Arc<MeshFile>,
        pose: SkeletalPose,
        material: Option<Arc<MaterialFile>>,
        texture_hash: Option<u32>,
        world_transform: [[f32; 4]; 4],
        blend_mode: BlendMode,
        tint: [f32; 4],
    ) {
        self.push_mesh_textured_with_depth(
            layer,
            sort_key,
            entity_id,
            mesh,
            pose,
            material,
            texture_hash,
            world_transform,
            blend_mode,
            tint,
            true,
        );
    }

    /// Queues a 3D Mesh for rendering with explicit pose, transform, texture hash, and `depth_test`.
    #[allow(clippy::too_many_arguments)]
    pub fn push_mesh_textured_with_depth(
        &mut self,
        layer: SceneLayer,
        sort_key: f64,
        entity_id: u64,
        mesh: Arc<MeshFile>,
        pose: SkeletalPose,
        material: Option<Arc<MaterialFile>>,
        texture_hash: Option<u32>,
        world_transform: [[f32; 4]; 4],
        blend_mode: BlendMode,
        tint: [f32; 4],
        depth_test: bool,
    ) {
        self.push_mesh_with_flags(
            layer,
            sort_key,
            entity_id,
            mesh,
            pose,
            material,
            texture_hash,
            world_transform,
            blend_mode,
            tint,
            depth_test,
            false,
            Vec::new(),
            TextureWrapMode::Repeat,
        );
    }

    /// Queues an unlit 3D VFX mesh (`.3e` emitters with `D3DRS_LIGHTING = FALSE`).
    #[allow(clippy::too_many_arguments)]
    pub fn push_vfx_mesh(
        &mut self,
        layer: SceneLayer,
        sort_key: f64,
        entity_id: u64,
        mesh: Arc<MeshFile>,
        pose: SkeletalPose,
        texture_hash: Option<u32>,
        world_transform: [[f32; 4]; 4],
        blend_mode: BlendMode,
        tint: [f32; 4],
        depth_test: bool,
    ) {
        self.push_mesh_with_flags(
            layer,
            sort_key,
            entity_id,
            mesh,
            pose,
            None,
            texture_hash,
            world_transform,
            blend_mode,
            tint,
            depth_test,
            true,
            Vec::new(),
            TextureWrapMode::ClampToEdge,
        );
    }

    /// Queues an unlit 3D VFX mesh with per-vertex morph overrides (zero `MeshFile` clone).
    #[allow(clippy::too_many_arguments)]
    pub fn push_vfx_morphed_mesh(
        &mut self,
        layer: SceneLayer,
        sort_key: f64,
        entity_id: u64,
        mesh: Arc<MeshFile>,
        pose: SkeletalPose,
        morph_overrides: Vec<(u32, [f32; 3])>,
        texture_hash: Option<u32>,
        world_transform: [[f32; 4]; 4],
        blend_mode: BlendMode,
        tint: [f32; 4],
        depth_test: bool,
    ) {
        self.push_mesh_with_flags(
            layer,
            sort_key,
            entity_id,
            mesh,
            pose,
            None,
            texture_hash,
            world_transform,
            blend_mode,
            tint,
            depth_test,
            true,
            morph_overrides,
            TextureWrapMode::Repeat,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn push_mesh_with_flags(
        &mut self,
        layer: SceneLayer,
        sort_key: f64,
        entity_id: u64,
        mesh: Arc<MeshFile>,
        pose: SkeletalPose,
        material: Option<Arc<MaterialFile>>,
        texture_hash: Option<u32>,
        world_transform: [[f32; 4]; 4],
        blend_mode: BlendMode,
        tint: [f32; 4],
        depth_test: bool,
        unlit: bool,
        morph_overrides: Vec<(u32, [f32; 3])>,
        wrap_mode: TextureWrapMode,
    ) {
        self.push(
            layer,
            sort_key,
            entity_id,
            SceneItem::Mesh(SceneMeshItem {
                mesh,
                pose,
                material,
                texture_hash,
                subset_texture_hashes: empty_subset_texture_hashes(),
                world_transform,
                blend_mode,
                tint,
                depth_test,
                unlit,
                morph_overrides,
                wrap_mode,
            }),
        );
    }

    /// Queues an evaluated `Model3D` entity.
    pub fn push_model(
        &mut self,
        layer: SceneLayer,
        sort_key: f64,
        entity_id: u64,
        model: &Model3D,
        blend_mode: BlendMode,
        tint: [f32; 4],
    ) {
        let pose = model.evaluate_pose();
        self.push_model_with_pose(layer, sort_key, entity_id, model, pose, (blend_mode, tint));
    }

    /// Queues a `Model3D` entity using a pre-evaluated `SkeletalPose`.
    pub fn push_model_with_pose(
        &mut self,
        layer: SceneLayer,
        sort_key: f64,
        entity_id: u64,
        model: &Model3D,
        pose: SkeletalPose,
        style: (BlendMode, [f32; 4]),
    ) {
        let (blend_mode, tint) = style;
        self.push(
            layer,
            sort_key,
            entity_id,
            SceneItem::Mesh(SceneMeshItem {
                mesh: Arc::clone(&model.mesh),
                pose,
                material: model.material.clone(),
                texture_hash: model.texture_hash,
                subset_texture_hashes: Arc::clone(&model.subset_texture_hashes),
                world_transform: model.world_transform,
                blend_mode,
                tint,
                depth_test: true,
                unlit: false,
                morph_overrides: Vec::new(),
                wrap_mode: TextureWrapMode::Repeat,
            }),
        );
    }

    /// Queues a `Model3D` entity by evaluating its pose into a recycled `SkeletalPose` from `pose_pool`.
    pub fn push_model_pooled(
        &mut self,
        layer: SceneLayer,
        sort_key: f64,
        entity_id: u64,
        model: &Model3D,
        style: (BlendMode, [f32; 4]),
        buffers: (&mut PoseEvalScratch, &mut Vec<SkeletalPose>),
    ) {
        let (scratch, pose_pool) = buffers;
        let mut pose = pose_pool.pop().unwrap_or_default();
        model.evaluate_current_pose_into(scratch, &mut pose);
        self.push_model_with_pose(layer, sort_key, entity_id, model, pose, style);
    }

    /// Queues all active parts of an assembled `PaperdollCharacter` (head, body, legs, weapons, mount).
    pub fn push_paperdoll(
        &mut self,
        layer: SceneLayer,
        sort_key: f64,
        entity_id: u64,
        paperdoll: &PaperdollCharacter,
        blend_mode: BlendMode,
        tint: [f32; 4],
    ) {
        self.push_paperdoll_with_poses(
            layer,
            sort_key,
            entity_id,
            paperdoll,
            (None, None),
            (blend_mode, tint),
        );
    }

    /// Queues all active parts of a `PaperdollCharacter`, reusing pre-evaluated `(mount, body)` poses.
    pub fn push_paperdoll_with_poses(
        &mut self,
        layer: SceneLayer,
        sort_key: f64,
        entity_id: u64,
        paperdoll: &PaperdollCharacter,
        pre_evaluated: (Option<SkeletalPose>, Option<SkeletalPose>),
        style: (BlendMode, [f32; 4]),
    ) {
        let (mount_pose, body_pose) = pre_evaluated;
        let (blend_mode, tint) = style;
        // Mount is rendered under character if present
        if let Some(mount) = &paperdoll.mount {
            match mount_pose {
                Some(pose) => {
                    self.push_model_with_pose(layer, sort_key, entity_id, mount, pose, style)
                }
                None => self.push_model(layer, sort_key, entity_id, mount, blend_mode, tint),
            }
        }
        if let Some(leg) = &paperdoll.leg {
            self.push_model(layer, sort_key, entity_id, leg, blend_mode, tint);
        }
        if let Some(body) = &paperdoll.body {
            match body_pose {
                Some(pose) => {
                    self.push_model_with_pose(layer, sort_key, entity_id, body, pose, style)
                }
                None => self.push_model(layer, sort_key, entity_id, body, blend_mode, tint),
            }
        }
        if let Some(head) = &paperdoll.head {
            self.push_model(layer, sort_key, entity_id, head, blend_mode, tint);
        }
        if let Some(weapon_r) = &paperdoll.right_weapon {
            self.push_model(layer, sort_key, entity_id, weapon_r, blend_mode, tint);
        }
        if let Some(weapon_l) = &paperdoll.left_weapon {
            self.push_model(layer, sort_key, entity_id, weapon_l, blend_mode, tint);
        }
    }

    /// Queues all active parts of a `PaperdollCharacter`, reusing pre-evaluated `(mount, body)` poses
    /// and evaluating remaining parts into recycled `SkeletalPose` buffers from the pool.
    pub fn push_paperdoll_with_poses_pooled(
        &mut self,
        sort: (SceneLayer, f64, u64),
        paperdoll: &PaperdollCharacter,
        pre_evaluated: (Option<SkeletalPose>, Option<SkeletalPose>),
        style: (BlendMode, [f32; 4]),
        buffers: (&mut PoseEvalScratch, &mut Vec<SkeletalPose>),
    ) {
        let (layer, sort_key, entity_id) = sort;
        let (mount_pose, body_pose) = pre_evaluated;
        let (scratch, pose_pool) = buffers;
        if let Some(mount) = &paperdoll.mount {
            match mount_pose {
                Some(pose) => {
                    self.push_model_with_pose(layer, sort_key, entity_id, mount, pose, style)
                }
                None => self.push_model_pooled(
                    layer,
                    sort_key,
                    entity_id,
                    mount,
                    style,
                    (scratch, pose_pool),
                ),
            }
        }
        if let Some(leg) = &paperdoll.leg {
            self.push_model_pooled(layer, sort_key, entity_id, leg, style, (scratch, pose_pool));
        }
        if let Some(body) = &paperdoll.body {
            match body_pose {
                Some(pose) => {
                    self.push_model_with_pose(layer, sort_key, entity_id, body, pose, style)
                }
                None => self.push_model_pooled(
                    layer,
                    sort_key,
                    entity_id,
                    body,
                    style,
                    (scratch, pose_pool),
                ),
            }
        }
        if let Some(head) = &paperdoll.head {
            self.push_model_pooled(
                layer,
                sort_key,
                entity_id,
                head,
                style,
                (scratch, pose_pool),
            );
        }
        if let Some(weapon_r) = &paperdoll.right_weapon {
            self.push_model_pooled(
                layer,
                sort_key,
                entity_id,
                weapon_r,
                style,
                (scratch, pose_pool),
            );
        }
        if let Some(weapon_l) = &paperdoll.left_weapon {
            self.push_model_pooled(
                layer,
                sort_key,
                entity_id,
                weapon_l,
                style,
                (scratch, pose_pool),
            );
        }
    }

    /// Sorts all queued items deterministically by layer, isometric depth sort key,
    /// entity ID, and insertion order.
    pub fn sort(&mut self) {
        if !self.is_sorted {
            self.items.sort();
            self.is_sorted = true;
        }
    }

    /// Sorts and returns a slice of all queued items in final draw order.
    pub fn iter_sorted(&mut self) -> &[SceneSortItem] {
        self.sort();
        &self.items
    }

    /// Returns a slice of queued items without ensuring sorted order.
    #[inline]
    pub fn items(&self) -> &[SceneSortItem] {
        &self.items
    }

    /// Returns an iterator over items belonging to a specific `SceneLayer` in sorted order.
    pub fn iter_layer(&mut self, layer: SceneLayer) -> impl Iterator<Item = &SceneSortItem> {
        self.sort();
        self.items.iter().filter(move |item| item.layer == layer)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dummy_sprite_quad() -> SpriteQuad {
        SpriteQuad {
            x0: 0.0,
            y0: 0.0,
            x1: 64.0,
            y1: 64.0,
            u0: 0.0,
            v0: 0.0,
            u1: 1.0,
            v1: 1.0,
            color: [1.0, 1.0, 1.0, 1.0],
        }
    }

    #[test]
    fn test_three_layer_ordering() {
        let mut queue = SceneQueue::new();
        // Insert in reverse order: SkyOverlay, WorldEntity, Ground
        queue.push_sprite(
            SceneLayer::SkyOverlay,
            100.0,
            1,
            dummy_sprite_quad(),
            BlendMode::AlphaBlend,
            10,
        );
        queue.push_sprite(
            SceneLayer::WorldEntity,
            50.0,
            2,
            dummy_sprite_quad(),
            BlendMode::Opaque,
            20,
        );
        queue.push_sprite(
            SceneLayer::Ground,
            150.0,
            3,
            dummy_sprite_quad(),
            BlendMode::AlphaBlend,
            30,
        );

        let sorted = queue.iter_sorted();
        assert_eq!(sorted.len(), 3);
        assert_eq!(sorted[0].layer, SceneLayer::Ground);
        assert_eq!(sorted[0].entity_id, 3);
        assert_eq!(sorted[1].layer, SceneLayer::WorldEntity);
        assert_eq!(sorted[1].entity_id, 2);
        assert_eq!(sorted[2].layer, SceneLayer::SkyOverlay);
        assert_eq!(sorted[2].entity_id, 1);
    }

    #[test]
    fn test_world_entity_isometric_depth_sorting() {
        let mut queue = SceneQueue::new();
        // Entity A: Y = 200, Z = 0 -> sort_key = 200.0
        // Entity B: Y = 100, Z = 100 -> sort_key = 150.0
        // Entity C: Y = 50, Z = 0 -> sort_key = 50.0
        let key_a = calculate_isometric_sort_key(200.0, 0.0);
        let key_b = calculate_isometric_sort_key(100.0, 100.0);
        let key_c = calculate_isometric_sort_key(50.0, 0.0);

        queue.push_sprite(
            SceneLayer::WorldEntity,
            key_a,
            101,
            dummy_sprite_quad(),
            BlendMode::Opaque,
            1,
        );
        queue.push_sprite(
            SceneLayer::WorldEntity,
            key_b,
            102,
            dummy_sprite_quad(),
            BlendMode::Opaque,
            2,
        );
        queue.push_sprite(
            SceneLayer::WorldEntity,
            key_c,
            103,
            dummy_sprite_quad(),
            BlendMode::Opaque,
            3,
        );

        let sorted = queue.iter_sorted();
        assert_eq!(sorted.len(), 3);
        assert_eq!(sorted[0].entity_id, 103); // key = 50.0
        assert_eq!(sorted[1].entity_id, 102); // key = 150.0
        assert_eq!(sorted[2].entity_id, 101); // key = 200.0
    }

    #[test]
    fn test_stable_tie_breaking_order() {
        let mut queue = SceneQueue::new();
        // Two different entities with EXACT same depth sort key
        queue.push_sprite(
            SceneLayer::WorldEntity,
            100.0,
            50,
            dummy_sprite_quad(),
            BlendMode::Opaque,
            1,
        );
        queue.push_sprite(
            SceneLayer::WorldEntity,
            100.0,
            20,
            dummy_sprite_quad(),
            BlendMode::Opaque,
            2,
        );

        // Same entity with multiple sub-parts (same entity_id and same sort_key)
        queue.push_sprite(
            SceneLayer::WorldEntity,
            100.0,
            20,
            dummy_sprite_quad(),
            BlendMode::Opaque,
            3,
        );

        let sorted = queue.iter_sorted();
        assert_eq!(sorted.len(), 3);
        // Entity 20 comes before 50
        assert_eq!(sorted[0].entity_id, 20);
        assert_eq!(sorted[0].insert_order, 1);
        assert_eq!(sorted[1].entity_id, 20);
        assert_eq!(sorted[1].insert_order, 2);
        assert_eq!(sorted[2].entity_id, 50);
        assert_eq!(sorted[2].insert_order, 0);
    }

    #[test]
    fn test_mps_sort_key_helper() {
        let mps = WorldMpsCoord::new(100, 500, 40);
        let key = calculate_isometric_sort_key_mps(mps);
        assert_eq!(key, 500.0 + 40.0 * 0.5);
        assert_eq!(key, 520.0);
    }
}
