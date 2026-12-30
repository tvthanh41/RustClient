use super::*;

/// Default maximum number of static meshes retained in `MeshGpuCache`.
pub const DEFAULT_MESH_GPU_CACHE_CAPACITY: usize = 512;

pub(super) const INITIAL_MODEL_SLAB_SLOTS: usize = 64;
pub(super) const INITIAL_BONE_STORAGE_MATRICES: usize = 16;
pub(super) const INITIAL_SPRITE_VERTEX_QUADS: usize = 64;
pub(super) const INITIAL_SPRITE_INDEX_QUADS: usize = 256;
pub(super) const INITIAL_MORPH_VERTICES: usize = 256;
pub(super) const INITIAL_TRAIL_VERTICES: usize = 64;

#[inline]
const fn align_up(size: usize, align: usize) -> usize {
    let rem = size % align;
    if rem == 0 {
        size
    } else {
        size + (align - rem)
    }
}

fn upload_mesh_buffers(
    device: &wgpu::Device,
    mesh: &MeshFile,
    label: &'static str,
) -> (wgpu::Buffer, wgpu::Buffer) {
    let gpu_vertices: Vec<GpuSkinnedVertex> = mesh
        .vertices
        .iter()
        .map(GpuSkinnedVertex::from_mesh_vertex)
        .collect();
    let vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some(label),
        contents: bytemuck::cast_slice(&gpu_vertices),
        usage: wgpu::BufferUsages::VERTEX,
    });
    let index_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some(label),
        contents: bytemuck::cast_slice(&mesh.indices),
        usage: wgpu::BufferUsages::INDEX,
    });
    (vertex_buffer, index_buffer)
}

pub(super) fn build_sprite_quad_indices(quad_count: usize) -> Vec<u32> {
    let mut indices = Vec::with_capacity(quad_count * 6);
    for q in 0..quad_count as u32 {
        let base = q * 4;
        indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    indices
}

struct CachedMeshBuffers {
    vertex_buffer: wgpu::Buffer,
    index_buffer: wgpu::Buffer,
    last_used_frame: u64,
}

/// Bounded LRU cache of immutable GPU vertex/index buffers keyed by `MeshId`.
pub struct MeshGpuCache {
    entries: HashMap<MeshId, CachedMeshBuffers>,
    capacity: usize,
    frame_counter: u64,
    total_uploads: u64,
}

impl MeshGpuCache {
    /// Creates a new cache with the given maximum entry count (clamped to at least `1`).
    pub fn new(capacity: usize) -> Self {
        Self {
            entries: HashMap::new(),
            capacity: capacity.max(1),
            frame_counter: 0,
            total_uploads: 0,
        }
    }

    pub(super) fn begin_frame(&mut self) {
        self.frame_counter = self.frame_counter.wrapping_add(1);
    }

    /// Returns cached `(vertex_buffer, index_buffer)` for `mesh.id`, uploading on miss.
    /// Meshes with `MeshId::UNCACHED` bypass the cache and return transient buffers.
    pub fn get_or_upload(
        &mut self,
        device: &wgpu::Device,
        mesh: &MeshFile,
    ) -> (wgpu::Buffer, wgpu::Buffer) {
        if !mesh.id.is_cacheable() {
            return upload_mesh_buffers(device, mesh, "jx2_transient_mesh");
        }
        let frame = self.frame_counter;
        if let Some(entry) = self.entries.get_mut(&mesh.id) {
            entry.last_used_frame = frame;
            return (entry.vertex_buffer.clone(), entry.index_buffer.clone());
        }
        if self.entries.len() >= self.capacity {
            if let Some(evict_id) = self
                .entries
                .iter()
                .min_by_key(|(_, entry)| entry.last_used_frame)
                .map(|(&id, _)| id)
            {
                self.entries.remove(&evict_id);
            }
        }
        let (vertex_buffer, index_buffer) = upload_mesh_buffers(device, mesh, "jx2_cached_mesh");
        self.total_uploads += 1;
        self.entries.insert(
            mesh.id,
            CachedMeshBuffers {
                vertex_buffer: vertex_buffer.clone(),
                index_buffer: index_buffer.clone(),
                last_used_frame: frame,
            },
        );
        (vertex_buffer, index_buffer)
    }

    /// Number of meshes currently cached on the GPU.
    #[inline]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns `true` if no meshes are cached.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Total number of GPU mesh uploads performed since creation.
    #[inline]
    pub fn total_uploads(&self) -> u64 {
        self.total_uploads
    }

    /// Updates the maximum cached mesh capacity, immediately evicting LRU entries if needed.
    pub fn set_capacity(&mut self, capacity: usize) {
        self.capacity = capacity.max(1);
        while self.entries.len() > self.capacity {
            if let Some(evict_id) = self
                .entries
                .iter()
                .min_by_key(|(_, entry)| entry.last_used_frame)
                .map(|(&id, _)| id)
            {
                self.entries.remove(&evict_id);
            } else {
                break;
            }
        }
    }
}

pub(super) struct DynamicUniformSlab {
    label: &'static str,
    pub(super) buffer: wgpu::Buffer,
    stride: usize,
    pub(super) capacity_slots: usize,
    pub(super) generation: u64,
    staging: Vec<u8>,
    used_slots: usize,
}

impl DynamicUniformSlab {
    pub(super) fn new_model(device: &wgpu::Device, align: usize, initial_slots: usize) -> Self {
        let stride = align_up(std::mem::size_of::<ModelUniforms>(), align);
        let capacity_slots = initial_slots.max(1);
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("jx2_model_uniform_slab"),
            size: (capacity_slots * stride) as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            label: "jx2_model_uniform_slab",
            buffer,
            stride,
            capacity_slots,
            generation: 1,
            staging: Vec::with_capacity(capacity_slots * stride),
            used_slots: 0,
        }
    }

    pub(super) fn begin_frame(&mut self) {
        self.staging.clear();
        self.used_slots = 0;
    }

    pub(super) fn push_bytes(&mut self, data: &[u8]) -> u32 {
        let slot = self.used_slots;
        let start = self.staging.len();
        self.staging.resize(start + self.stride, 0);
        self.staging[start..start + data.len()].copy_from_slice(data);
        self.used_slots += 1;
        (slot * self.stride) as u32
    }

    pub(super) fn flush(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        if self.used_slots > self.capacity_slots {
            while self.capacity_slots < self.used_slots {
                self.capacity_slots = self.capacity_slots.saturating_mul(2).max(1);
            }
            self.buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(self.label),
                size: (self.capacity_slots * self.stride) as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            self.generation += 1;
        }
        if !self.staging.is_empty() {
            queue.write_buffer(&self.buffer, 0, &self.staging);
        }
    }
}

pub(super) struct BoneStorageBuffer {
    pub(super) buffer: wgpu::Buffer,
    pub(super) capacity_matrices: usize,
    pub(super) generation: u64,
    staging: Vec<[[f32; 4]; 4]>,
    pub(super) last_uploaded_matrices: usize,
}

impl BoneStorageBuffer {
    pub(super) fn new(device: &wgpu::Device, initial_matrices: usize) -> Self {
        let capacity_matrices = initial_matrices.max(1);
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("jx2_bone_storage_buf"),
            size: (capacity_matrices * std::mem::size_of::<[[f32; 4]; 4]>()) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            buffer,
            capacity_matrices,
            generation: 1,
            staging: Vec::with_capacity(capacity_matrices),
            last_uploaded_matrices: 0,
        }
    }

    pub(super) fn begin_frame(&mut self) {
        self.staging.clear();
        self.last_uploaded_matrices = 0;
    }

    pub(super) fn push_pose(&mut self, pose: &SkeletalPose) -> (u32, u32) {
        if pose.bone_palette.is_empty() {
            return (0, 0);
        }
        let offset = self.staging.len() as u32;
        let count = pose.bone_palette.len() as u32;
        self.staging.extend_from_slice(&pose.bone_palette);
        (offset, count)
    }

    pub(super) fn flush(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        self.last_uploaded_matrices = self.staging.len();
        if self.staging.len() > self.capacity_matrices {
            while self.capacity_matrices < self.staging.len() {
                self.capacity_matrices = self.capacity_matrices.saturating_mul(2).max(1);
            }
            self.buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("jx2_bone_storage_buf"),
                size: (self.capacity_matrices * std::mem::size_of::<[[f32; 4]; 4]>()) as u64,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            self.generation += 1;
        }
        if !self.staging.is_empty() {
            queue.write_buffer(&self.buffer, 0, bytemuck::cast_slice(&self.staging));
        }
    }
}
