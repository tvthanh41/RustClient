//! Normal-NPC CPU resource loading.
//!
//! Loads one standalone monster/dummy model (`Model3D`) through
//! `NpcResRegistry::resolve_normal_npc` plus VFS `mesh`/`mtl`/`ani` parsing.
//! Registry-initialization failure surfaces as `WorldError::Render`; every
//! per-entity missing/corrupt/unknown-clip/empty-geometry/non-finite failure
//! surfaces as the typed `NpcVisualError` so a valid sibling still loads.
//!
//! No GPU device is required. Playback ownership stays in `Model3D`
//! (`elapsed_ms`); this module never stores a mirror clip time.
//!
//! Ownership notes:
//! - The validated-model boundary rejects empty **and** non-finite geometry
//!   (`InvalidGeometry`); only finite models reach `SceneQueue` consumers.
//! - [`NpcVisualCache`] shares immutable parsed mesh/material/animation sets
//!   by exact resolved path **within one VFS context**. It is not a global
//!   cache: a different `VirtualFileSystem` (disk overlay, another pack set)
//!   must use a different cache instance, otherwise stale bytes alias.
//!   Per-entity playback (`active_clip`, `elapsed_ms`) stays on each
//!   `Model3D`; the cache never shares playback state.
//! - Fixture provenance is fully observed VFS facts ([`VfsProvenance`]:
//!   find mode, package count and package load order); the manifest never
//!   presents an assumed package list for an arbitrary runtime load.

use std::collections::HashMap;
use std::sync::Arc;

use jx2_render::{
    hash_gbk_path, read_vfs_gbk, AnimationSetFile, LogicalAction, MaterialFile, MeshFile, Model3D,
    NormalNpcResolvedRes, NpcResRegistry,
};
use jx2_vfs::{normalize_virtual_path, FindFileMode, VirtualFileSystem};

use crate::error::{NpcResourceKind, NpcVisualError, WorldError};

/// VFS package load order expected by the checked-in NPC fixture
/// (`settings_c.pak` wins).
///
/// This is the **expected** fixture configuration asserted by
/// [`wooden_dummy_expectation`], not a property of an arbitrary runtime
/// `VirtualFileSystem`: loader manifests always record the observed package
/// order from [`describe_vfs_provenance`].
pub const NPC_FIXTURE_ARCHIVE_PRECEDENCE: &[&str] =
    &["settings_c.pak", "settings.pak", "image.pak"];

/// Observed VFS configuration backing one load.
///
/// `find_mode` is `"DiskFirst"` or `"PakFirst"` as reported by
/// `VirtualFileSystem::find_mode`; `package_count` is the number of loaded
/// packages; `packages` is their observed load order (priority order), so a
/// reordered package set is recorded as-is instead of the fixture order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VfsProvenance {
    pub find_mode: String,
    pub package_count: usize,
    pub packages: Vec<String>,
}

/// Reads the observed configuration of one VFS context.
pub fn describe_vfs_provenance(vfs: &VirtualFileSystem) -> VfsProvenance {
    let find_mode = match vfs.find_mode() {
        FindFileMode::DiskFirst => "DiskFirst",
        FindFileMode::PakFirst => "PakFirst",
    }
    .to_string();
    VfsProvenance {
        package_count: vfs.package_count(),
        packages: vfs.package_names(),
        find_mode,
    }
}

/// Recorded real-resource identity plus independently checked geometry facts.
///
/// Built by [`build_fixture_manifest`] from one validated load. Integration
/// tests compare fresh loads against [`wooden_dummy_expectation`] instead of
/// re-asserting freshly built values. `archive_precedence` is the observed
/// package load order from [`describe_vfs_provenance`]; `vfs_find_mode` and
/// `package_count` are the remaining observed VFS facts.
#[derive(Debug, Clone, PartialEq)]
pub struct NpcFixtureManifest {
    pub display_type: String,
    pub mesh_path: String,
    pub mtl_path: String,
    pub ani_path: String,
    pub mesh_hash: u32,
    pub mtl_hash: u32,
    pub ani_hash: u32,
    pub clip_name: String,
    pub scale: f32,
    pub height: f32,
    pub speed_percent: u32,
    pub vertices: usize,
    pub faces: usize,
    pub bones: usize,
    pub clip_duration_ms: f32,
    pub archive_precedence: Vec<String>,
    pub vfs_find_mode: String,
    pub package_count: usize,
}

/// Independent checked-in expectations for the `木人桩` fixture.
///
/// Values were recorded from the real `settings_c.pak`/`settings.pak`/
/// `image.pak` assets and are compared against fresh loads by
/// [`NpcFixtureExpectation::check_validated`]. Changing the real geometry
/// counts or clip duration fails the comparison; the test suite asserts that
/// property explicitly. Hash fields are GBK-encoded normalized-path hashes
/// matching the PAK index (see [`hash_gbk_path`]), not file-content digests.
#[derive(Debug, Clone, PartialEq)]
pub struct NpcFixtureExpectation {
    pub display_type: &'static str,
    pub mesh_path: &'static str,
    pub mtl_path: &'static str,
    pub ani_path: &'static str,
    pub clip_name: &'static str,
    pub scale: f32,
    pub height: f32,
    pub speed_percent: u32,
    pub vertices: usize,
    pub faces: usize,
    pub bones: usize,
    pub clip_duration_ms: f32,
    pub clip_duration_eps_ms: f32,
    pub archive_precedence: &'static [&'static str],
    pub vfs_find_mode: &'static str,
    pub package_count: usize,
    /// Tolerance for the frame-0 bind-pose identity check (diagonal ~1,
    /// translation ~0).
    pub bind_pose_eps: f32,
}

/// Returns the independent `木人桩` fixture expectations.
pub fn wooden_dummy_expectation() -> NpcFixtureExpectation {
    NpcFixtureExpectation {
        display_type: "木人桩",
        mesh_path: r"\image\enemy\001\001.mesh",
        mtl_path: r"\image\enemy\001\001a.Mtl",
        ani_path: r"\image\enemy\001\001a.Ani",
        clip_name: "站立01",
        scale: 50.0,
        height: 130.0,
        speed_percent: 100,
        vertices: 176,
        faces: 156,
        bones: 4,
        clip_duration_ms: 320.0,
        clip_duration_eps_ms: 0.5,
        archive_precedence: NPC_FIXTURE_ARCHIVE_PRECEDENCE,
        vfs_find_mode: "PakFirst",
        package_count: 3,
        bind_pose_eps: 1e-2,
    }
}

impl NpcFixtureExpectation {
    /// Compares one validated load (manifest plus frame-0 pose) against these
    /// independent expectations. Returns `Err(reason)` on any mismatch.
    pub fn check_validated(&self, validated: &ValidatedNpcModel) -> Result<(), String> {
        let m = &validated.manifest;
        let r = &validated.resolved;
        let mut mismatches = Vec::new();

        if m.display_type != self.display_type {
            mismatches.push(format!(
                "display_type '{}' != expected '{}'",
                m.display_type, self.display_type
            ));
        }
        if m.mesh_path != self.mesh_path || r.mesh_path != self.mesh_path {
            mismatches.push(format!(
                "mesh_path '{}'/'{}' != expected '{}'",
                m.mesh_path, r.mesh_path, self.mesh_path
            ));
        }
        if m.mtl_path != self.mtl_path || r.mtl_path != self.mtl_path {
            mismatches.push(format!(
                "mtl_path '{}'/'{}' != expected '{}'",
                m.mtl_path, r.mtl_path, self.mtl_path
            ));
        }
        if m.ani_path != self.ani_path || r.ani_path != self.ani_path {
            mismatches.push(format!(
                "ani_path '{}'/'{}' != expected '{}'",
                m.ani_path, r.ani_path, self.ani_path
            ));
        }
        if m.clip_name != self.clip_name || r.clip_name != self.clip_name {
            mismatches.push(format!(
                "clip_name '{}'/'{}' != expected '{}'",
                m.clip_name, r.clip_name, self.clip_name
            ));
        }
        // Hash semantics: GBK-encoded normalized-path hash matching the PAK
        // index. Both the manifest hash and a fresh recomputation must agree
        // with the expected path.
        for (label, got, path) in [
            ("mesh_hash", m.mesh_hash, self.mesh_path),
            ("mtl_hash", m.mtl_hash, self.mtl_path),
            ("ani_hash", m.ani_hash, self.ani_path),
        ] {
            let recomputed = hash_gbk_path(path);
            if got != recomputed {
                mismatches.push(format!(
                    "{label} 0x{got:08x} != recomputed GBK path hash 0x{recomputed:08x} for '{path}'"
                ));
            }
        }
        if (r.scale - self.scale).abs() > f32::EPSILON {
            mismatches.push(format!("scale {} != expected {}", r.scale, self.scale));
        }
        if (r.height - self.height).abs() > f32::EPSILON {
            mismatches.push(format!("height {} != expected {}", r.height, self.height));
        }
        if r.speed_percent != self.speed_percent {
            mismatches.push(format!(
                "speed_percent {} != expected {}",
                r.speed_percent, self.speed_percent
            ));
        }
        if m.vertices != self.vertices {
            mismatches.push(format!(
                "vertices {} != expected {}",
                m.vertices, self.vertices
            ));
        }
        if m.faces != self.faces {
            mismatches.push(format!("faces {} != expected {}", m.faces, self.faces));
        }
        if m.bones != self.bones {
            mismatches.push(format!("bones {} != expected {}", m.bones, self.bones));
        }
        if (m.clip_duration_ms - self.clip_duration_ms).abs() > self.clip_duration_eps_ms {
            mismatches.push(format!(
                "clip_duration_ms {} != expected {} (eps {})",
                m.clip_duration_ms, self.clip_duration_ms, self.clip_duration_eps_ms
            ));
        }
        let expected_precedence: Vec<String> = self
            .archive_precedence
            .iter()
            .map(|s| s.to_string())
            .collect();
        if m.archive_precedence != expected_precedence {
            mismatches.push(format!(
                "archive_precedence {:?} != expected {:?}",
                m.archive_precedence, expected_precedence
            ));
        }
        if m.vfs_find_mode != self.vfs_find_mode {
            mismatches.push(format!(
                "vfs_find_mode '{}' != expected '{}'",
                m.vfs_find_mode, self.vfs_find_mode
            ));
        }
        if m.package_count != self.package_count {
            mismatches.push(format!(
                "package_count {} != expected {}",
                m.package_count, self.package_count
            ));
        }

        // Checked pose facts: frame 0 of the idle clip is the bind pose
        // (near-identity), and every evaluated value is finite.
        let pose = validated.model.evaluate_pose();
        if pose.bone_palette.len() != self.bones {
            mismatches.push(format!(
                "pose bone_palette {} != expected bones {}",
                pose.bone_palette.len(),
                self.bones
            ));
        }
        for (i, mat) in pose.bone_palette.iter().enumerate() {
            for (d, row) in [(0, 0), (1, 1), (2, 2), (3, 3)] {
                if (mat[row][d] - 1.0).abs() >= self.bind_pose_eps {
                    mismatches.push(format!(
                        "bone {i} diag[{row}][{d}] = {} (eps {})",
                        mat[row][d], self.bind_pose_eps
                    ));
                }
            }
            for (axis, v) in [mat[3][0], mat[3][1], mat[3][2]].iter().enumerate() {
                if v.abs() >= self.bind_pose_eps {
                    mismatches.push(format!(
                        "bone {i} translation[{axis}] = {v} (eps {})",
                        self.bind_pose_eps
                    ));
                }
            }
            for (rr, row) in mat.iter().enumerate() {
                for (cc, v) in row.iter().enumerate() {
                    if !v.is_finite() {
                        mismatches.push(format!("bone {i} pose [{rr}][{cc}] is non-finite: {v}"));
                    }
                }
            }
        }

        if mismatches.is_empty() {
            Ok(())
        } else {
            Err(mismatches.join("; "))
        }
    }
}

/// Diffuse path plus optional separate `*MAP_OPACITY` path for one `.mtl` subset.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedTextureSource {
    pub diffuse_path: String,
    pub opacity_path: Option<String>,
}

/// One normal-NPC weapon model bound to a body socket (`0x005f0670`).
#[derive(Debug, Clone)]
pub struct NormalNpcWeaponModel {
    pub socket_name: String,
    pub model: Model3D,
}

/// One validated CPU model with its resolved metadata and fixture manifest.
#[derive(Debug, Clone)]
pub struct ValidatedNpcModel {
    pub model: Model3D,
    pub weapons: Vec<NormalNpcWeaponModel>,
    pub mount: Option<Model3D>,
    pub resolved: NormalNpcResolvedRes,
    pub manifest: NpcFixtureManifest,
    pub resolved_textures: Vec<(u32, ResolvedTextureSource)>,
}

fn resolve_first_existing_texture_path(
    vfs: &VirtualFileSystem,
    mtl_path: &str,
    stage: &jx2_render::MaterialTextureStage,
) -> Option<String> {
    // Avoid OS `fs::read_dir` walks on PAK misses when no disk override root is active.
    let check_disk = vfs.find_mode() == FindFileMode::DiskFirst || vfs.package_count() == 0;
    for candidate in jx2_render::candidate_texture_virtual_paths(mtl_path, stage) {
        let hash = hash_gbk_path(&candidate);
        if vfs.contains_hash(hash) || (check_disk && vfs.exists(&candidate)) {
            return Some(candidate);
        }
    }
    None
}

/// One entry per `.mtl` subset in order; `None` when the subset has no named texture stage.
pub fn resolve_subset_textures_from_mtl(
    vfs: &VirtualFileSystem,
    mtl_path: &str,
    material: &MaterialFile,
) -> Vec<Option<ResolvedTextureSource>> {
    material
        .subsets
        .iter()
        .map(|subset| {
            let diffuse_stage = subset.primary_texture_stage()?;
            let diffuse_path = resolve_first_existing_texture_path(vfs, mtl_path, diffuse_stage)?;

            // Separate opacity TGAs are merged only when they name a different file than diffuse.
            let opacity_path = subset.stages.iter().find_map(|stage| {
                if stage.texture_filename.is_empty()
                    || !stage.map_type.to_ascii_uppercase().ends_with("MAP_OPACITY")
                    || stage
                        .texture_filename
                        .eq_ignore_ascii_case(&diffuse_stage.texture_filename)
                {
                    return None;
                }
                resolve_first_existing_texture_path(vfs, mtl_path, stage)
                    .filter(|path| !path.eq_ignore_ascii_case(&diffuse_path))
            });

            Some(ResolvedTextureSource {
                diffuse_path,
                opacity_path,
            })
        })
        .collect()
}

/// Computes the cache key for one resolved texture source, matching `RolePreviewRenderer`.
pub(crate) fn resolved_texture_source_hash(source: &ResolvedTextureSource) -> u32 {
    match &source.opacity_path {
        Some(opacity_path) => hash_gbk_path(&format!("{}|{opacity_path}", source.diffuse_path)),
        None => hash_gbk_path(&source.diffuse_path),
    }
}

/// Resolves per-subset texture hashes and `(hash, source)` registration entries.
pub(crate) fn resolve_subset_texture_entries(
    vfs: &VirtualFileSystem,
    mtl_path: &str,
    material: &MaterialFile,
) -> (Vec<Option<u32>>, Vec<(u32, ResolvedTextureSource)>) {
    let resolved_subsets = resolve_subset_textures_from_mtl(vfs, mtl_path, material);
    let mut subset_hashes = Vec::with_capacity(resolved_subsets.len());
    let mut entries = Vec::new();
    for subset in resolved_subsets {
        match subset {
            Some(source) => {
                let hash = resolved_texture_source_hash(&source);
                subset_hashes.push(Some(hash));
                entries.push((hash, source));
            }
            None => subset_hashes.push(None),
        }
    }
    (subset_hashes, entries)
}

/// Raw asset-load error returned by the shared [`VisualAssetCache`] so NPC and player
/// loaders map failures to their own typed error variants without duplicating VFS/parse logic.
#[derive(Debug)]
pub(crate) enum AssetLoadError {
    Missing(jx2_render::RenderError),
    Corrupt(jx2_render::RenderError),
    NonFiniteGeometry(String),
}

#[derive(Debug, Clone)]
struct CachedMtlTextures {
    subset_hashes: Vec<Option<u32>>,
    entries: Vec<(u32, ResolvedTextureSource)>,
}

/// Shared parsed `.mesh`, `.mtl`, `.ani`, and resolved `.mtl` texture cache keyed by
/// normalized virtual path within one VFS context.
#[derive(Debug, Default)]
struct VisualAssetCache {
    meshes: HashMap<String, Arc<MeshFile>>,
    materials: HashMap<String, Arc<MaterialFile>>,
    animations: HashMap<String, Arc<AnimationSetFile>>,
    mtl_textures: HashMap<String, CachedMtlTextures>,
}

impl VisualAssetCache {
    fn mesh(
        &mut self,
        vfs: &VirtualFileSystem,
        path: &str,
    ) -> Result<Arc<MeshFile>, AssetLoadError> {
        let key = normalize_virtual_path(path);
        if let Some(hit) = self.meshes.get(&key) {
            return Ok(Arc::clone(hit));
        }
        let bytes = read_vfs_gbk(vfs, path).map_err(AssetLoadError::Missing)?;
        let parsed = Arc::new(MeshFile::parse(&bytes).map_err(AssetLoadError::Corrupt)?);
        // Reject before insertion: a mesh with non-finite geometry must never become a
        // cache hit, otherwise repaired bytes at this path are never re-read on retry.
        // EmptyGeometry is validated by callers so NPC cache-warming and error precedence stay intact.
        if let Some(reason) = crate::visual_validation::mesh_nonfinite_reason(&parsed) {
            return Err(AssetLoadError::NonFiniteGeometry(reason));
        }
        self.meshes.insert(key, Arc::clone(&parsed));
        Ok(parsed)
    }

    fn material(
        &mut self,
        vfs: &VirtualFileSystem,
        path: &str,
    ) -> Result<Arc<MaterialFile>, AssetLoadError> {
        let key = normalize_virtual_path(path);
        if let Some(hit) = self.materials.get(&key) {
            return Ok(Arc::clone(hit));
        }
        let bytes = read_vfs_gbk(vfs, path).map_err(AssetLoadError::Missing)?;
        let parsed = Arc::new(MaterialFile::parse(&bytes).map_err(AssetLoadError::Corrupt)?);
        self.materials.insert(key, Arc::clone(&parsed));
        Ok(parsed)
    }

    fn animation(
        &mut self,
        vfs: &VirtualFileSystem,
        path: &str,
    ) -> Result<Arc<AnimationSetFile>, AssetLoadError> {
        let key = normalize_virtual_path(path);
        if let Some(hit) = self.animations.get(&key) {
            return Ok(Arc::clone(hit));
        }
        let bytes = read_vfs_gbk(vfs, path).map_err(AssetLoadError::Missing)?;
        let parsed = Arc::new(AnimationSetFile::parse(&bytes).map_err(AssetLoadError::Corrupt)?);
        self.animations.insert(key, Arc::clone(&parsed));
        Ok(parsed)
    }

    fn mtl_textures(
        &mut self,
        vfs: &VirtualFileSystem,
        mtl_path: &str,
        material: &MaterialFile,
    ) -> (Vec<Option<u32>>, Vec<(u32, ResolvedTextureSource)>) {
        let key = normalize_virtual_path(mtl_path);
        if let Some(hit) = self.mtl_textures.get(&key) {
            return (hit.subset_hashes.clone(), hit.entries.clone());
        }
        let (subset_hashes, entries) = resolve_subset_texture_entries(vfs, mtl_path, material);
        self.mtl_textures.insert(
            key,
            CachedMtlTextures {
                subset_hashes: subset_hashes.clone(),
                entries: entries.clone(),
            },
        );
        (subset_hashes, entries)
    }

    fn evict_mesh(&mut self, path: &str) {
        self.meshes.remove(&normalize_virtual_path(path));
    }

    fn evict_animation(&mut self, path: &str) {
        self.animations.remove(&normalize_virtual_path(path));
    }

    fn has_animation(&self, path: &str) -> bool {
        self.animations.contains_key(&normalize_virtual_path(path))
    }
}

/// Shares immutable parsed mesh/material/animation/texture-resolution resources by normalized
/// virtual path within one VFS context across both normal-NPC and player paperdoll loaders.
///
/// Insert on success only: a failed parse never poisons the cache, geometry
/// is validated before a mesh is inserted, and any resource proven invalid
/// by a later validation is evicted no matter which load introduced it —
/// a retry after repairing the underlying bytes re-reads and re-parses.
/// Eviction is attributed precisely (mesh for geometry, animation for pose)
/// so unrelated healthy resources stay shared. Cloned `Model3D` values share
/// the same `Arc` allocations while keeping their own `active_clip`/`elapsed_ms`
/// playback state.
///
/// Scope rule: one cache per `VirtualFileSystem` (plus the registry built
/// from it). Never share an instance across VFS contexts with different
/// bytes for the same path (disk overlays, different pack sets); create a
/// fresh cache instead.
#[derive(Debug, Default)]
pub struct NpcVisualCache {
    assets: VisualAssetCache,
}

impl NpcVisualCache {
    /// Creates an empty cache for one VFS context.
    pub fn new() -> Self {
        Self::default()
    }

    /// Number of cached mesh resources.
    pub fn mesh_count(&self) -> usize {
        self.assets.meshes.len()
    }

    /// Number of cached material resources.
    pub fn material_count(&self) -> usize {
        self.assets.materials.len()
    }

    /// Number of cached animation resources.
    pub fn animation_count(&self) -> usize {
        self.assets.animations.len()
    }

    pub(crate) fn load_mesh_raw(
        &mut self,
        vfs: &VirtualFileSystem,
        path: &str,
    ) -> Result<Arc<MeshFile>, AssetLoadError> {
        self.assets.mesh(vfs, path)
    }

    pub(crate) fn load_material_raw(
        &mut self,
        vfs: &VirtualFileSystem,
        path: &str,
    ) -> Result<Arc<MaterialFile>, AssetLoadError> {
        self.assets.material(vfs, path)
    }

    pub(crate) fn load_animation_raw(
        &mut self,
        vfs: &VirtualFileSystem,
        path: &str,
    ) -> Result<Arc<AnimationSetFile>, AssetLoadError> {
        self.assets.animation(vfs, path)
    }

    pub(crate) fn resolve_mtl_textures(
        &mut self,
        vfs: &VirtualFileSystem,
        mtl_path: &str,
        material: &MaterialFile,
    ) -> (Vec<Option<u32>>, Vec<(u32, ResolvedTextureSource)>) {
        self.assets.mtl_textures(vfs, mtl_path, material)
    }

    pub(crate) fn evict_mesh(&mut self, path: &str) {
        self.assets.evict_mesh(path);
    }

    pub(crate) fn evict_animation(&mut self, path: &str) {
        self.assets.evict_animation(path);
    }

    pub(crate) fn has_animation(&self, path: &str) -> bool {
        self.assets.has_animation(path)
    }

    /// Loads and validates one normal-NPC CPU model, reusing cached parses.
    ///
    /// A resource proven invalid by model validation is evicted no matter
    /// when it was inserted: validation is deterministic over the cached
    /// contents, so insertion age cannot prove validity and a retained
    /// invalid entry must not survive the failure that exposes it.
    /// Attribution is precise — empty/non-finite geometry evicts the mesh,
    /// an invalid pose evicts the animation (cached meshes are finite by the
    /// insertion gate, so a non-finite pose or a non-positive duration
    /// implicates animation data), and unrelated healthy resources
    /// (materials, and meshes on pose failures) stay shared.
    /// `UnknownClip` does not establish resource validity, so it retains
    /// cached parses; a later validation failure can still evict them.
    pub fn load_model(
        &mut self,
        vfs: &VirtualFileSystem,
        registry: &NpcResRegistry,
        display_type: &str,
        action: LogicalAction,
    ) -> Result<ValidatedNpcModel, WorldError> {
        let resolved = resolve_for_action(registry, display_type, action)?;
        let mesh = self.mesh(vfs, display_type, &resolved.mesh_path)?;
        let material = self.material(vfs, display_type, &resolved.mtl_path)?;
        let anim_set = self.animation(vfs, display_type, &resolved.ani_path)?;
        let (subset_texture_hashes, resolved_textures) =
            self.assets.mtl_textures(vfs, &resolved.mtl_path, &material);
        let result = assemble_validated_model(
            vfs,
            display_type,
            action,
            &resolved,
            mesh,
            material,
            anim_set,
            subset_texture_hashes,
            resolved_textures,
        );
        if let Err(e) = &result {
            let evict_mesh = matches!(
                e,
                WorldError::NpcVisual(
                    NpcVisualError::EmptyGeometry { .. } | NpcVisualError::InvalidGeometry { .. }
                )
            );
            let evict_animation =
                matches!(e, WorldError::NpcVisual(NpcVisualError::InvalidPose { .. }));
            if evict_mesh {
                self.assets.evict_mesh(&resolved.mesh_path);
            }
            if evict_animation {
                self.assets.evict_animation(&resolved.ani_path);
            }
        }
        let mut validated = result?;
        attach_optional_parts(vfs, display_type, action, &mut validated, self);
        Ok(validated)
    }

    fn mesh(
        &mut self,
        vfs: &VirtualFileSystem,
        display_type: &str,
        path: &str,
    ) -> Result<Arc<MeshFile>, WorldError> {
        self.assets.mesh(vfs, path).map_err(|e| match e {
            AssetLoadError::Missing(err) => missing(display_type, NpcResourceKind::Mesh, path, err),
            AssetLoadError::Corrupt(err) => corrupt(display_type, NpcResourceKind::Mesh, path, err),
            AssetLoadError::NonFiniteGeometry(reason) => {
                WorldError::NpcVisual(NpcVisualError::InvalidGeometry {
                    display_type: display_type.to_string(),
                    reason,
                })
            }
        })
    }

    fn material(
        &mut self,
        vfs: &VirtualFileSystem,
        display_type: &str,
        path: &str,
    ) -> Result<Arc<MaterialFile>, WorldError> {
        self.assets.material(vfs, path).map_err(|e| match e {
            AssetLoadError::Missing(err) => {
                missing(display_type, NpcResourceKind::Material, path, err)
            }
            AssetLoadError::Corrupt(err) => {
                corrupt(display_type, NpcResourceKind::Material, path, err)
            }
            AssetLoadError::NonFiniteGeometry(_) => {
                unreachable!("material load never produces geometry errors")
            }
        })
    }

    fn animation(
        &mut self,
        vfs: &VirtualFileSystem,
        display_type: &str,
        path: &str,
    ) -> Result<Arc<AnimationSetFile>, WorldError> {
        self.assets.animation(vfs, path).map_err(|e| match e {
            AssetLoadError::Missing(err) => {
                missing(display_type, NpcResourceKind::Animation, path, err)
            }
            AssetLoadError::Corrupt(err) => {
                corrupt(display_type, NpcResourceKind::Animation, path, err)
            }
            AssetLoadError::NonFiniteGeometry(_) => {
                unreachable!("animation load never produces geometry errors")
            }
        })
    }
}

/// Loads `NpcResRegistry` tables from VFS.
///
/// Failure here is a registry-initialization failure (`WorldError::Render`),
/// distinct from any per-entity resource failure below.
pub fn load_npc_registry(vfs: &VirtualFileSystem) -> Result<NpcResRegistry, WorldError> {
    Ok(NpcResRegistry::load_from_vfs(vfs)?)
}

/// Builds the fixture manifest for one validated load.
///
/// `provenance` carries the observed VFS facts from
/// [`describe_vfs_provenance`]; the manifest's `archive_precedence` is always
/// that observed package order, never an assumed fixture constant.
pub fn build_fixture_manifest(
    display_type: &str,
    resolved: &NormalNpcResolvedRes,
    model: &Model3D,
    provenance: &VfsProvenance,
) -> NpcFixtureManifest {
    let clip_duration_ms = model
        .get_active_clip()
        .map(|c| c.total_duration_ms())
        .unwrap_or(0.0);
    NpcFixtureManifest {
        display_type: display_type.to_string(),
        mesh_path: resolved.mesh_path.clone(),
        mtl_path: resolved.mtl_path.clone(),
        ani_path: resolved.ani_path.clone(),
        mesh_hash: hash_gbk_path(&resolved.mesh_path),
        mtl_hash: hash_gbk_path(&resolved.mtl_path),
        ani_hash: hash_gbk_path(&resolved.ani_path),
        clip_name: resolved.clip_name.clone(),
        scale: resolved.scale,
        height: resolved.height,
        speed_percent: resolved.speed_percent,
        vertices: model.mesh.vertex_count(),
        faces: model.mesh.face_count(),
        bones: model.mesh.bone_count(),
        clip_duration_ms,
        archive_precedence: provenance.packages.clone(),
        vfs_find_mode: provenance.find_mode.clone(),
        package_count: provenance.package_count,
    }
}

fn missing(
    display_type: &str,
    kind: NpcResourceKind,
    path: &str,
    source: jx2_render::RenderError,
) -> WorldError {
    WorldError::NpcVisual(NpcVisualError::Missing {
        display_type: display_type.to_string(),
        kind,
        path: path.to_string(),
        source,
    })
}

fn corrupt(
    display_type: &str,
    kind: NpcResourceKind,
    path: &str,
    source: jx2_render::RenderError,
) -> WorldError {
    WorldError::NpcVisual(NpcVisualError::Corrupt {
        display_type: display_type.to_string(),
        kind,
        path: path.to_string(),
        source,
    })
}

fn resolve_for_action(
    registry: &NpcResRegistry,
    display_type: &str,
    action: LogicalAction,
) -> Result<NormalNpcResolvedRes, WorldError> {
    registry
        .resolve_normal_npc(display_type, action)
        .map_err(|e| {
            WorldError::NpcVisual(NpcVisualError::Missing {
                display_type: display_type.to_string(),
                kind: NpcResourceKind::RegistryEntry,
                path: display_type.to_string(),
                source: e,
            })
        })
}

/// Rejects non-finite renderer-consumed mesh data.
///
/// Checks vertex positions, normals, texture coordinates and bone weights,
/// plus bone offset/base matrices. The per-float scan lives in the shared
/// [`crate::visual_validation`] module so the player boundary
/// cannot drift from this one; only the error mapping is
/// NPC-specific. Counts and bone-palette checks happen in
/// [`assemble_validated_model`].
fn validate_geometry_finite(display_type: &str, mesh: &MeshFile) -> Result<(), WorldError> {
    match crate::visual_validation::mesh_nonfinite_reason(mesh) {
        Some(reason) => Err(WorldError::NpcVisual(NpcVisualError::InvalidGeometry {
            display_type: display_type.to_string(),
            reason,
        })),
        None => Ok(()),
    }
}

#[allow(clippy::too_many_arguments)]
fn assemble_validated_model(
    vfs: &VirtualFileSystem,
    display_type: &str,
    action: LogicalAction,
    resolved: &NormalNpcResolvedRes,
    mesh: Arc<MeshFile>,
    material: Arc<MaterialFile>,
    anim_set: Arc<AnimationSetFile>,
    subset_texture_hashes: Vec<Option<u32>>,
    resolved_textures: Vec<(u32, ResolvedTextureSource)>,
) -> Result<ValidatedNpcModel, WorldError> {
    validate_geometry_finite(display_type, &mesh)?;

    let texture_hash = subset_texture_hashes.iter().copied().flatten().next();
    let available = anim_set.clip_count();
    let effective_clip =
        resolve_available_clip(&anim_set, &resolved.clip_name, resolved.mount.is_some())
            .ok_or_else(|| {
                WorldError::NpcVisual(NpcVisualError::UnknownClip {
                    display_type: display_type.to_string(),
                    clip: resolved.clip_name.clone(),
                    available,
                })
            })?
            .to_string();
    let mut model = Model3D::new(mesh, Some(material), Some(anim_set))
        .with_texture_hash(texture_hash)
        .with_subset_texture_hashes(subset_texture_hashes);
    model.speed_percent = resolved.speed_percent as f32;
    model.set_clip(&effective_clip);
    model.set_looping(action.is_looping());
    let clip = model.get_active_clip().ok_or_else(|| {
        WorldError::NpcVisual(NpcVisualError::UnknownClip {
            display_type: display_type.to_string(),
            clip: effective_clip.clone(),
            available,
        })
    })?;

    let vertices = model.mesh.vertex_count();
    let faces = model.mesh.face_count();
    if vertices == 0 || faces == 0 {
        return Err(WorldError::NpcVisual(NpcVisualError::EmptyGeometry {
            display_type: display_type.to_string(),
            vertices,
            faces,
        }));
    }

    let total_duration = clip.total_duration_ms();
    if !total_duration.is_finite() || total_duration <= 0.0 {
        return Err(WorldError::NpcVisual(NpcVisualError::InvalidPose {
            display_type: display_type.to_string(),
            reason: format!(
                "clip '{}' has non-positive duration {total_duration}",
                clip.name
            ),
        }));
    }

    let pose = model.evaluate_pose();
    if pose.bone_palette.len() != model.mesh.bone_count() {
        return Err(WorldError::NpcVisual(NpcVisualError::InvalidPose {
            display_type: display_type.to_string(),
            reason: format!(
                "bone palette {} != mesh bones {}",
                pose.bone_palette.len(),
                model.mesh.bone_count()
            ),
        }));
    }
    if let Some(reason) = crate::visual_validation::pose_nonfinite_reason(&pose) {
        return Err(WorldError::NpcVisual(NpcVisualError::InvalidPose {
            display_type: display_type.to_string(),
            reason,
        }));
    }

    let mut resolved_effective = resolved.clone();
    resolved_effective.clip_name = effective_clip;
    let provenance = describe_vfs_provenance(vfs);
    let manifest = build_fixture_manifest(display_type, &resolved_effective, &model, &provenance);
    Ok(ValidatedNpcModel {
        model,
        weapons: Vec::new(),
        mount: None,
        resolved: resolved_effective,
        manifest,
        resolved_textures,
    })
}

trait NpcAssetLoader {
    fn load_mesh(
        &mut self,
        vfs: &VirtualFileSystem,
        display_type: &str,
        path: &str,
    ) -> Result<Arc<MeshFile>, WorldError>;
    fn load_material(
        &mut self,
        vfs: &VirtualFileSystem,
        display_type: &str,
        path: &str,
    ) -> Result<Arc<MaterialFile>, WorldError>;
    fn load_anim(
        &mut self,
        vfs: &VirtualFileSystem,
        display_type: &str,
        path: &str,
    ) -> Result<Arc<AnimationSetFile>, WorldError>;
    fn resolve_mtl_textures(
        &mut self,
        vfs: &VirtualFileSystem,
        mtl_path: &str,
        material: &MaterialFile,
    ) -> (Vec<Option<u32>>, Vec<(u32, ResolvedTextureSource)>);
}

impl NpcAssetLoader for NpcVisualCache {
    fn load_mesh(
        &mut self,
        vfs: &VirtualFileSystem,
        display_type: &str,
        path: &str,
    ) -> Result<Arc<MeshFile>, WorldError> {
        self.mesh(vfs, display_type, path)
    }

    fn load_material(
        &mut self,
        vfs: &VirtualFileSystem,
        display_type: &str,
        path: &str,
    ) -> Result<Arc<MaterialFile>, WorldError> {
        self.material(vfs, display_type, path)
    }

    fn load_anim(
        &mut self,
        vfs: &VirtualFileSystem,
        display_type: &str,
        path: &str,
    ) -> Result<Arc<AnimationSetFile>, WorldError> {
        self.animation(vfs, display_type, path)
    }

    fn resolve_mtl_textures(
        &mut self,
        vfs: &VirtualFileSystem,
        mtl_path: &str,
        material: &MaterialFile,
    ) -> (Vec<Option<u32>>, Vec<(u32, ResolvedTextureSource)>) {
        self.assets.mtl_textures(vfs, mtl_path, material)
    }
}

struct DirectVfsLoader;

impl NpcAssetLoader for DirectVfsLoader {
    fn load_mesh(
        &mut self,
        vfs: &VirtualFileSystem,
        display_type: &str,
        path: &str,
    ) -> Result<Arc<MeshFile>, WorldError> {
        read_mesh_direct(vfs, display_type, path)
    }

    fn load_material(
        &mut self,
        vfs: &VirtualFileSystem,
        display_type: &str,
        path: &str,
    ) -> Result<Arc<MaterialFile>, WorldError> {
        read_material_direct(vfs, display_type, path)
    }

    fn load_anim(
        &mut self,
        vfs: &VirtualFileSystem,
        display_type: &str,
        path: &str,
    ) -> Result<Arc<AnimationSetFile>, WorldError> {
        read_anim_direct(vfs, display_type, path)
    }

    fn resolve_mtl_textures(
        &mut self,
        vfs: &VirtualFileSystem,
        mtl_path: &str,
        material: &MaterialFile,
    ) -> (Vec<Option<u32>>, Vec<(u32, ResolvedTextureSource)>) {
        resolve_subset_texture_entries(vfs, mtl_path, material)
    }
}

fn is_valid_optional_mesh(part: &str, path: &str, mesh: &MeshFile) -> bool {
    let vertices = mesh.vertex_count();
    let faces = mesh.face_count();
    if vertices == 0 || faces == 0 {
        tracing::debug!(
            part,
            path,
            vertices,
            faces,
            "skipping normal-NPC optional mesh with empty geometry"
        );
        return false;
    }
    if let Some(reason) = crate::visual_validation::mesh_nonfinite_reason(mesh) {
        tracing::debug!(
            part,
            path,
            %reason,
            "skipping normal-NPC optional mesh with non-finite geometry"
        );
        return false;
    }
    true
}

fn attach_optional_parts(
    vfs: &VirtualFileSystem,
    display_type: &str,
    action: LogicalAction,
    validated: &mut ValidatedNpcModel,
    loader: &mut impl NpcAssetLoader,
) {
    let mounted = validated.resolved.mount.is_some();
    for weapon_ref in &validated.resolved.weapons {
        let mesh = match loader.load_mesh(vfs, display_type, &weapon_ref.mesh_path) {
            Ok(m) => m,
            Err(err) => {
                tracing::debug!(path = %weapon_ref.mesh_path, %err, "skipping normal-NPC weapon mesh");
                continue;
            }
        };
        if !is_valid_optional_mesh("weapon", &weapon_ref.mesh_path, &mesh) {
            continue;
        }
        let material = match loader.load_material(vfs, display_type, &weapon_ref.mtl_path) {
            Ok(m) => m,
            Err(err) => {
                tracing::debug!(path = %weapon_ref.mtl_path, %err, "skipping normal-NPC weapon mtl");
                continue;
            }
        };
        let anim_set = weapon_ref.ani_path.as_deref().and_then(|ani_path| {
            loader
                .load_anim(vfs, display_type, ani_path)
                .map_err(|err| {
                    tracing::debug!(path = %ani_path, %err, "normal-NPC weapon ani unavailable");
                })
                .ok()
        });
        let (subset_hashes, entries) =
            loader.resolve_mtl_textures(vfs, &weapon_ref.mtl_path, &material);
        let texture_hash = subset_hashes.iter().copied().flatten().next();
        validated.resolved_textures.extend(entries);
        let clip_name = anim_set.as_ref().and_then(|anim| {
            resolve_available_clip(anim, &validated.resolved.clip_name, mounted).map(str::to_string)
        });
        let mut weapon_model = Model3D::new(mesh, Some(material), anim_set)
            .with_texture_hash(texture_hash)
            .with_subset_texture_hashes(subset_hashes);
        if let Some(clip) = clip_name {
            weapon_model.set_clip(&clip);
        }
        weapon_model.set_looping(action.is_looping());
        validated.weapons.push(NormalNpcWeaponModel {
            socket_name: weapon_ref.socket_name.clone(),
            model: weapon_model,
        });
    }

    if let Some(mount_ref) = &validated.resolved.mount {
        let mesh = match loader.load_mesh(vfs, display_type, &mount_ref.mesh_path) {
            Ok(m) => m,
            Err(err) => {
                tracing::debug!(path = %mount_ref.mesh_path, %err, "skipping normal-NPC mount mesh");
                return;
            }
        };
        if !is_valid_optional_mesh("mount", &mount_ref.mesh_path, &mesh) {
            return;
        }
        let material = match loader.load_material(vfs, display_type, &mount_ref.mtl_path) {
            Ok(m) => m,
            Err(err) => {
                tracing::debug!(path = %mount_ref.mtl_path, %err, "skipping normal-NPC mount mtl");
                return;
            }
        };
        let anim_set = match loader.load_anim(vfs, display_type, &mount_ref.ani_path) {
            Ok(anim) => Some(anim),
            Err(_) => {
                let fallback = format!(
                    r"{}\骑马空手站立.Ani",
                    mount_ref.ani_dir.trim_end_matches(['\\', '/'])
                );
                loader
                    .load_anim(vfs, display_type, &fallback)
                    .map_err(|err| {
                        tracing::debug!(path = %fallback, %err, "normal-NPC mount fallback ani unavailable");
                    })
                    .ok()
            }
        };
        let (subset_hashes, entries) =
            loader.resolve_mtl_textures(vfs, &mount_ref.mtl_path, &material);
        let texture_hash = subset_hashes.iter().copied().flatten().next();
        validated.resolved_textures.extend(entries);
        let clip_name = anim_set.as_ref().and_then(|anim| {
            resolve_available_clip(anim, &mount_ref.clip_name, true).map(str::to_string)
        });
        let mut mount_model = Model3D::new(mesh, Some(material), anim_set)
            .with_texture_hash(texture_hash)
            .with_subset_texture_hashes(subset_hashes);
        mount_model.speed_percent = validated.resolved.speed_percent as f32;
        if let Some(clip) = clip_name {
            mount_model.set_clip(&clip);
        }
        mount_model.set_looping(action.is_looping());
        validated.mount = Some(mount_model);
    }
}

/// Returns `requested` when present, else the first available of the mounted/unmounted fallback chain,
/// else the first clip; `None` only for an empty set. See docs/evidence/npc-actions-weapons-mounts-audit.md §2.2.
#[must_use]
pub fn resolve_available_clip<'a>(
    anim_set: &'a AnimationSetFile,
    requested: &str,
    mounted: bool,
) -> Option<&'a str> {
    const MOUNTED_CHAIN: &[&str] = &["骑马空手奔跑", "骑马空手行走", "骑马空手站立"];
    const UNMOUNTED_CHAIN: &[&str] = &[
        "行走02",
        "行走01",
        "站立01",
        "站立02",
        "待机",
        "Animation01",
    ];
    if let Some(clip) = anim_set.find_clip(requested) {
        return Some(clip.name.as_str());
    }
    let mounted_chain: &[&str] = if mounted { MOUNTED_CHAIN } else { &[] };
    for cand in mounted_chain.iter().chain(UNMOUNTED_CHAIN) {
        if let Some(clip) = anim_set.find_clip(cand) {
            return Some(clip.name.as_str());
        }
    }
    anim_set.clips.first().map(|c| c.name.as_str())
}

fn read_mesh_direct(
    vfs: &VirtualFileSystem,
    display_type: &str,
    path: &str,
) -> Result<Arc<MeshFile>, WorldError> {
    let bytes = read_vfs_gbk(vfs, path)
        .map_err(|e| missing(display_type, NpcResourceKind::Mesh, path, e))?;
    Ok(Arc::new(MeshFile::parse(&bytes).map_err(|e| {
        corrupt(display_type, NpcResourceKind::Mesh, path, e)
    })?))
}

fn read_material_direct(
    vfs: &VirtualFileSystem,
    display_type: &str,
    path: &str,
) -> Result<Arc<MaterialFile>, WorldError> {
    let bytes = read_vfs_gbk(vfs, path)
        .map_err(|e| missing(display_type, NpcResourceKind::Material, path, e))?;
    Ok(Arc::new(MaterialFile::parse(&bytes).map_err(|e| {
        corrupt(display_type, NpcResourceKind::Material, path, e)
    })?))
}

fn read_anim_direct(
    vfs: &VirtualFileSystem,
    display_type: &str,
    path: &str,
) -> Result<Arc<AnimationSetFile>, WorldError> {
    let bytes = read_vfs_gbk(vfs, path)
        .map_err(|e| missing(display_type, NpcResourceKind::Animation, path, e))?;
    Ok(Arc::new(AnimationSetFile::parse(&bytes).map_err(|e| {
        corrupt(display_type, NpcResourceKind::Animation, path, e)
    })?))
}

/// Resolves and validates one normal-NPC CPU model.
///
/// Steps: registry resolve, VFS `mesh`/`mtl`/`ani` reads, binary parses,
/// non-finite geometry gate, `Model3D` build, `set_clip`, then validated-clip
/// plus geometry/pose checks. `set_clip` returning `true` is insufficient on
/// its own because the current `Model3D::set_clip` always stores the name;
/// the clip must actually resolve through `get_active_clip`. A single-shot
/// load parses every file; use [`NpcVisualCache::load_model`] to share
/// immutable parses across loads in the same VFS context.
pub fn load_normal_npc_model(
    vfs: &VirtualFileSystem,
    registry: &NpcResRegistry,
    display_type: &str,
    action: LogicalAction,
) -> Result<ValidatedNpcModel, WorldError> {
    let resolved = resolve_for_action(registry, display_type, action)?;
    let mesh = read_mesh_direct(vfs, display_type, &resolved.mesh_path)?;
    let material = read_material_direct(vfs, display_type, &resolved.mtl_path)?;
    let anim_set = read_anim_direct(vfs, display_type, &resolved.ani_path)?;

    let (subset_texture_hashes, resolved_textures) =
        resolve_subset_texture_entries(vfs, &resolved.mtl_path, &material);
    let mut validated = assemble_validated_model(
        vfs,
        display_type,
        action,
        &resolved,
        mesh,
        material,
        anim_set,
        subset_texture_hashes,
        resolved_textures,
    )?;
    let mut loader = DirectVfsLoader;
    attach_optional_parts(vfs, display_type, action, &mut validated, &mut loader);
    Ok(validated)
}

/// Explicit support classification for one `\settings\npcs.txt` template entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NpcCorpusStatus {
    /// Normal NPC resolved and validated through `NpcVisualCache::load_model`.
    Supported {
        mesh_path: String,
        mtl_path: String,
        ani_path: String,
        clip_name: String,
        vertices: usize,
        faces: usize,
        bones: usize,
    },
    /// Template references a player paperdoll body type (`人物显示类型`), handled by `player_visual`.
    PlayerBodyType {
        body_type: jx2_render::CharacterBodyType,
    },
    /// Template has an empty `npc_res_type` cell.
    EmptyResType,
    /// `npc_res_type` is absent from `NpcResRegistry` (`普通npc资源.txt` / `人物类型.txt`).
    MissingRegistryEntry,
    /// One required `.mesh`/`.mtl`/`.ani` file is missing from VFS.
    MissingAsset { kind: NpcResourceKind, path: String },
    /// One required `.mesh`/`.mtl`/`.ani` file failed binary parsing.
    CorruptAsset { kind: NpcResourceKind, path: String },
    /// Resolved `.ani` has zero clips (any non-empty `.ani` falls back via [`resolve_available_clip`]).
    UnknownClip { clip: String, available: usize },
    /// Mesh geometry or evaluated frame-0 pose failed validation.
    InvalidGeometryOrPose { reason: String },
    /// Any other unexpected load error.
    OtherError { reason: String },
}

/// Classification record for one template row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NpcCorpusEntry {
    pub template_id: u16,
    pub name: String,
    pub npc_res_type: String,
    pub status: NpcCorpusStatus,
}

/// Complete corpus classification report for one `NpcTemplateTable` + VFS snapshot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NpcCorpusReport {
    pub provenance: VfsProvenance,
    pub action: LogicalAction,
    pub entries: Vec<NpcCorpusEntry>,
    pub supported: usize,
    pub player_body_types: usize,
    pub empty_res_type: usize,
    pub missing_registry_entry: usize,
    pub missing_asset: usize,
    pub corrupt_asset: usize,
    pub unknown_clip: usize,
    pub invalid_geometry_or_pose: usize,
    pub other_error: usize,
}

impl NpcCorpusReport {
    #[must_use]
    pub fn total_classified(&self) -> usize {
        self.supported
            + self.player_body_types
            + self.empty_res_type
            + self.missing_registry_entry
            + self.missing_asset
            + self.corrupt_asset
            + self.unknown_clip
            + self.invalid_geometry_or_pose
            + self.other_error
    }
}

/// Classifies every template in `templates` against `vfs` and `registry` for `action`.
///
/// Caches both parsed VFS assets (`NpcVisualCache`) and per-`npc_res_type` outcomes so
/// templates sharing one `npc_res_type` are validated once deterministically.
pub fn classify_npc_resource_corpus(
    vfs: &VirtualFileSystem,
    registry: &NpcResRegistry,
    templates: &crate::template::NpcTemplateTable,
    action: LogicalAction,
) -> NpcCorpusReport {
    let provenance = describe_vfs_provenance(vfs);
    let mut cache = NpcVisualCache::new();
    let mut memo: HashMap<String, NpcCorpusStatus> = HashMap::new();
    let mut report = NpcCorpusReport {
        provenance,
        action,
        entries: Vec::with_capacity(templates.len()),
        supported: 0,
        player_body_types: 0,
        empty_res_type: 0,
        missing_registry_entry: 0,
        missing_asset: 0,
        corrupt_asset: 0,
        unknown_clip: 0,
        invalid_geometry_or_pose: 0,
        other_error: 0,
    };

    for tpl in templates.iter() {
        let status = if tpl.npc_res_type.is_empty() {
            NpcCorpusStatus::EmptyResType
        } else if let Some(body_type) = jx2_render::CharacterBodyType::from_name(&tpl.npc_res_type)
        {
            NpcCorpusStatus::PlayerBodyType { body_type }
        } else if let Some(cached) = memo.get(&tpl.npc_res_type) {
            cached.clone()
        } else {
            let evaluated = match cache.load_model(vfs, registry, &tpl.npc_res_type, action) {
                Ok(validated) => NpcCorpusStatus::Supported {
                    mesh_path: validated.resolved.mesh_path,
                    mtl_path: validated.resolved.mtl_path,
                    ani_path: validated.resolved.ani_path,
                    clip_name: validated.resolved.clip_name,
                    vertices: validated.manifest.vertices,
                    faces: validated.manifest.faces,
                    bones: validated.manifest.bones,
                },
                Err(WorldError::NpcVisual(NpcVisualError::Missing {
                    kind: NpcResourceKind::RegistryEntry,
                    ..
                })) => NpcCorpusStatus::MissingRegistryEntry,
                Err(WorldError::NpcVisual(NpcVisualError::Missing { kind, path, .. })) => {
                    NpcCorpusStatus::MissingAsset { kind, path }
                }
                Err(WorldError::NpcVisual(NpcVisualError::Corrupt { kind, path, .. })) => {
                    NpcCorpusStatus::CorruptAsset { kind, path }
                }
                Err(WorldError::NpcVisual(NpcVisualError::UnknownClip {
                    clip, available, ..
                })) => NpcCorpusStatus::UnknownClip { clip, available },
                Err(WorldError::NpcVisual(
                    NpcVisualError::EmptyGeometry { .. }
                    | NpcVisualError::InvalidGeometry { .. }
                    | NpcVisualError::InvalidPose { .. },
                )) => NpcCorpusStatus::InvalidGeometryOrPose {
                    reason: format!("invalid geometry or pose for '{}'", tpl.npc_res_type),
                },
                Err(other) => NpcCorpusStatus::OtherError {
                    reason: other.to_string(),
                },
            };
            memo.insert(tpl.npc_res_type.clone(), evaluated.clone());
            evaluated
        };

        match &status {
            NpcCorpusStatus::Supported { .. } => report.supported += 1,
            NpcCorpusStatus::PlayerBodyType { .. } => report.player_body_types += 1,
            NpcCorpusStatus::EmptyResType => report.empty_res_type += 1,
            NpcCorpusStatus::MissingRegistryEntry => report.missing_registry_entry += 1,
            NpcCorpusStatus::MissingAsset { .. } => report.missing_asset += 1,
            NpcCorpusStatus::CorruptAsset { .. } => report.corrupt_asset += 1,
            NpcCorpusStatus::UnknownClip { .. } => report.unknown_clip += 1,
            NpcCorpusStatus::InvalidGeometryOrPose { .. } => report.invalid_geometry_or_pose += 1,
            NpcCorpusStatus::OtherError { .. } => report.other_error += 1,
        }

        report.entries.push(NpcCorpusEntry {
            template_id: tpl.template_id,
            name: tpl.name.clone(),
            npc_res_type: tpl.npc_res_type.clone(),
            status,
        });
    }

    report
}

#[cfg(test)]
mod tests {
    use super::is_valid_optional_mesh;
    use jx2_render::{MeshFile, MeshVertex};

    #[test]
    fn optional_mesh_gate_rejects_empty_and_non_finite_geometry() {
        let valid_vertex = MeshVertex::default();
        let valid_mesh = MeshFile {
            id: jx2_render::MeshId::next(),
            vertices: vec![valid_vertex, valid_vertex, valid_vertex],
            indices: vec![0, 1, 2],
            subsets: Vec::new(),
            bones: Vec::new(),
            sockets: Vec::new(),
            max_blend_weights_per_vertex: 0,
        };
        assert!(is_valid_optional_mesh("weapon", "valid.mesh", &valid_mesh));

        let empty_vertices = MeshFile {
            id: jx2_render::MeshId::next(),
            vertices: Vec::new(),
            indices: vec![0, 1, 2],
            subsets: Vec::new(),
            bones: Vec::new(),
            sockets: Vec::new(),
            max_blend_weights_per_vertex: 0,
        };
        assert!(!is_valid_optional_mesh(
            "weapon",
            "empty_verts.mesh",
            &empty_vertices
        ));

        let empty_faces = MeshFile {
            id: jx2_render::MeshId::next(),
            vertices: vec![valid_vertex, valid_vertex, valid_vertex],
            indices: Vec::new(),
            subsets: Vec::new(),
            bones: Vec::new(),
            sockets: Vec::new(),
            max_blend_weights_per_vertex: 0,
        };
        assert!(!is_valid_optional_mesh(
            "mount",
            "empty_faces.mesh",
            &empty_faces
        ));

        let non_finite = MeshFile {
            id: jx2_render::MeshId::next(),
            vertices: vec![
                MeshVertex {
                    position: [f32::NAN, 0.0, 0.0],
                    ..valid_vertex
                },
                valid_vertex,
                valid_vertex,
            ],
            indices: vec![0, 1, 2],
            subsets: Vec::new(),
            bones: Vec::new(),
            sockets: Vec::new(),
            max_blend_weights_per_vertex: 0,
        };
        assert!(!is_valid_optional_mesh("mount", "nan.mesh", &non_finite));
    }

    #[test]
    fn mesh_nonfinite_reason_rejects_in_memory_nonfinite_normal_uv_and_weights() {
        use super::validate_geometry_finite;
        use crate::error::{NpcVisualError, WorldError};
        use crate::visual_validation::mesh_nonfinite_reason;

        let valid_vertex = MeshVertex::default();
        let make_mesh = |v0: MeshVertex| MeshFile {
            id: jx2_render::MeshId::next(),
            vertices: vec![v0, valid_vertex, valid_vertex],
            indices: vec![0, 1, 2],
            subsets: Vec::new(),
            bones: Vec::new(),
            sockets: Vec::new(),
            max_blend_weights_per_vertex: 0,
        };

        assert!(mesh_nonfinite_reason(&make_mesh(valid_vertex)).is_none());
        assert!(validate_geometry_finite("test_npc", &make_mesh(valid_vertex)).is_ok());

        for (tag, v0, expected_fragment) in [
            (
                "in_memory_nan_normal",
                MeshVertex {
                    normal: [f32::NAN, 1.0, 0.0],
                    ..valid_vertex
                },
                "non-finite normal at vertex 0 lane 0",
            ),
            (
                "in_memory_inf_uv",
                MeshVertex {
                    uv: [f32::INFINITY, 0.0],
                    ..valid_vertex
                },
                "non-finite uv at vertex 0 lane 0",
            ),
            (
                "in_memory_nan_bone_weight",
                MeshVertex {
                    bone_weights: [1.0, f32::NAN, 0.0, 0.0],
                    ..valid_vertex
                },
                "non-finite bone weight at vertex 0 slot 1",
            ),
        ] {
            let mesh = make_mesh(v0);
            let reason = mesh_nonfinite_reason(&mesh)
                .unwrap_or_else(|| panic!("{tag}: expected rejection reason"));
            assert!(
                reason.contains(expected_fragment),
                "{tag}: reason '{reason}' must mention '{expected_fragment}'"
            );
            match validate_geometry_finite("test_npc", &mesh) {
                Err(WorldError::NpcVisual(NpcVisualError::InvalidGeometry { reason, .. })) => {
                    assert!(
                        reason.contains(expected_fragment),
                        "{tag}: validate_geometry_finite reason '{reason}' must mention '{expected_fragment}'"
                    );
                }
                other => panic!("{tag}: expected InvalidGeometry, got {other:?}"),
            }
        }
    }

    #[test]
    fn resolve_subset_textures_checks_pak_index_without_decompressing_tga() {
        use super::{resolve_subset_textures_from_mtl, ResolvedTextureSource};
        use jx2_render::{
            hash_gbk_path, D3dMaterial, MaterialFile, MaterialSubset, MaterialSubsetFlags,
            MaterialTextureStage,
        };
        use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem, MAGIC_PACK, PAK_HEADER_SIZE};
        use std::path::Path;

        // Build a synthetic PAK where the TGA entry is flagged as NRV2B-compressed with
        // invalid payload bytes so `read_file_by_hash` fails decompression while `contains_hash`
        // succeeds purely from the PAK index.
        let tga_path = r"\image\enemy\001\texture\dummy.tga";
        let tga_hash = hash_gbk_path(tga_path);
        let corrupt_compressed = vec![0xFFu8; 16];
        let data_offset = PAK_HEADER_SIZE as u32;
        let index_offset = data_offset + corrupt_compressed.len() as u32;
        let compressed_flag_nrv2b = 0x2000_0000u32;
        let c_size_flagged = compressed_flag_nrv2b | (corrupt_compressed.len() as u32);

        let mut buf = Vec::new();
        buf.extend_from_slice(&MAGIC_PACK.to_le_bytes());
        buf.extend_from_slice(&1u32.to_le_bytes()); // count
        buf.extend_from_slice(&index_offset.to_le_bytes());
        buf.extend_from_slice(&data_offset.to_le_bytes());
        buf.extend_from_slice(&0u32.to_le_bytes());
        buf.extend_from_slice(&[0u8; 12]);
        buf.extend_from_slice(&corrupt_compressed);
        buf.extend_from_slice(&tga_hash.to_le_bytes());
        buf.extend_from_slice(&data_offset.to_le_bytes());
        buf.extend_from_slice(&64u32.to_le_bytes()); // uncompressed_size
        buf.extend_from_slice(&c_size_flagged.to_le_bytes());

        let pak = PakArchive::from_bytes(buf).expect("build synthetic PAK");
        let mut vfs = VirtualFileSystem::new(Path::new("."), FindFileMode::PakFirst);
        vfs.add_package(pak);

        // Precondition: decompression fails, index lookup succeeds.
        assert!(vfs.read_file_by_hash(tga_hash).is_err());
        assert!(vfs.contains_hash(tga_hash));

        let mtl = MaterialFile {
            subsets: vec![
                MaterialSubset {
                    material: D3dMaterial::default(),
                    flags: MaterialSubsetFlags(MaterialSubsetFlags::LIGHTING),
                    stages: vec![MaterialTextureStage {
                        blend_weight: 1.0,
                        map_type: "*MAP_DIFFUSE".to_string(),
                        raw_texture_path: r"D:\Work\enemy\001\texture\dummy.tga".to_string(),
                        texture_filename: "dummy.tga".to_string(),
                    }],
                },
                MaterialSubset {
                    material: D3dMaterial::default(),
                    flags: MaterialSubsetFlags(MaterialSubsetFlags::LIGHTING),
                    stages: vec![MaterialTextureStage {
                        blend_weight: 1.0,
                        map_type: "*MAP_DIFFUSE".to_string(),
                        raw_texture_path: r"D:\Work\enemy\001\texture\absent.tga".to_string(),
                        texture_filename: "absent.tga".to_string(),
                    }],
                },
            ],
        };

        let resolved = resolve_subset_textures_from_mtl(&vfs, r"\image\enemy\001\001a.Mtl", &mtl);
        assert_eq!(
            resolved,
            vec![
                Some(ResolvedTextureSource {
                    diffuse_path: tga_path.to_string(),
                    opacity_path: None,
                }),
                None,
            ]
        );
    }
}
