use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use jx2_render::spr::SPR_MAGIC;
use jx2_vfs::{MAGIC_PACK, PAK_HEADER_SIZE, PAK_INDEX_ENTRY_SIZE};

static NEXT_DIR: AtomicUsize = AtomicUsize::new(0);

pub struct ProjectUiFixture(PathBuf);

impl ProjectUiFixture {
    pub fn new() -> Self {
        let id = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("jx2-project-ui-{}-{id}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        Self(dir)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    pub fn write_archive(&self, name: &str, entries: &[(u32, &[u8])]) {
        let mut entries = entries.to_vec();
        entries.sort_unstable_by_key(|(hash, _)| *hash);
        let mut pak = vec![0; PAK_HEADER_SIZE];
        let mut index = Vec::with_capacity(entries.len() * PAK_INDEX_ENTRY_SIZE);
        for (hash, payload) in &entries {
            let offset = pak.len() as u32;
            let size = payload.len() as u32;
            pak.extend_from_slice(payload);
            for field in [*hash, offset, size, size] {
                index.extend_from_slice(&field.to_le_bytes());
            }
        }
        let index_offset = pak.len() as u32;
        for (slot, field) in pak[..16].as_chunks_mut::<4>().0.iter_mut().zip([
            MAGIC_PACK,
            entries.len() as u32,
            index_offset,
            PAK_HEADER_SIZE as u32,
        ]) {
            *slot = field.to_le_bytes();
        }
        pak.extend_from_slice(&index);
        fs::write(self.0.join(name), pak).unwrap();
    }
}

impl Drop for ProjectUiFixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub fn solid_sprite(side: u8, color: [u8; 3]) -> Vec<u8> {
    let mut bytes = SPR_MAGIC.to_vec();
    let size = u16::from(side);
    for field in [size, size, 0, 0, 1, 1, 1, 1] {
        bytes.extend_from_slice(&field.to_le_bytes());
    }
    bytes.extend_from_slice(&[0; 12]);
    bytes.extend_from_slice(&color);

    let frame_size = 8 + u32::from(side) * (2 + u32::from(side));
    bytes.extend_from_slice(&0u32.to_le_bytes());
    bytes.extend_from_slice(&frame_size.to_le_bytes());
    for field in [size, size, 0, 0] {
        bytes.extend_from_slice(&field.to_le_bytes());
    }
    for _ in 0..side {
        bytes.extend_from_slice(&[side, 255]);
        bytes.extend(std::iter::repeat_n(0, usize::from(side)));
    }
    bytes
}
